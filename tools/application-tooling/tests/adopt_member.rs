#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
use halcyon_application_tooling::{AdoptOptions, ErrorKind, plan_adoption};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn cargo(root: &Path, args: &[&str]) -> Output {
    Command::new(std::env::var_os("CARGO").unwrap()).current_dir(root).args(args).output().unwrap()
}
fn success(output: &Output) {
    assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}
fn fixture(root: &Path, glob: bool) {
    fs::create_dir_all(root.join("crates/ordinary-cli/src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        format!("# preserved root\n[workspace]\nresolver=\"3\"\nmembers=[\"{}\"]\n", if glob { "crates/*" } else { "crates/ordinary-cli" }),
    )
    .unwrap();
    fs::write(
        root.join("crates/ordinary-cli/Cargo.toml"),
        format!(
            "[package]\nname=\"ordinary-cli\"\nversion=\"0.1.0\"\nedition=\"2024\"\n{}\n[dependencies]\nautocfg=\"1.5\"\n",
            if glob { "default-run=\"ordinary-cli\"" } else { "" }
        ),
    )
    .unwrap();
    fs::write(root.join("crates/ordinary-cli/src/main.rs"), "fn main(){println!(\"ordinary workspace startup\");}\n").unwrap();
    fs::write(root.join("rust-toolchain.toml"), "[toolchain]\nchannel=\"stable\"\n").unwrap();
    fs::write(root.join("unrelated.txt"), "application-owned bytes\n").unwrap();
    success(&cargo(root, &["generate-lockfile", "--offline"]));
    success(&cargo(root, &["update", "--offline", "-p", "autocfg", "--precise", "1.5.0"]));
}
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().unwrap() == "target" {
                continue;
            }
            if path.is_dir() {
                out.insert(path.strip_prefix(root).unwrap().to_path_buf(), b"directory".to_vec());
                walk(root, &path, out);
            } else {
                out.insert(path.strip_prefix(root).unwrap().to_path_buf(), fs::read(path).unwrap());
            }
        }
    }
    let mut result = BTreeMap::new();
    walk(root, root, &mut result);
    result
}
fn cli(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_halcyon-application-tooling"));
    command.arg("adopt").arg(root).args([
        "--placement",
        "member",
        "--package",
        "audit-adopt-member",
        "--member",
        "crates/audit-adopt-member",
        "--offline",
    ]);
    command
}

#[test]
fn explicit_membership_refuses_changed_root_launch_then_preserves_the_requested_defaults() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    fixture(root.path(), false);
    let original = snapshot(root.path());
    let refused = cli(root.path()).arg("--plan").output().unwrap();
    assert!(!refused.status.success());
    let error = String::from_utf8_lossy(&refused.stderr);
    assert!(error.contains("original Unique") && error.contains("candidate Unavailable") && error.contains("--default-member"), "{error}");
    assert_eq!(snapshot(root.path()), original);
    success(&cli(root.path()).args(["--default-member", "crates/ordinary-cli", "--plan"]).output().unwrap());
    assert_eq!(snapshot(root.path()), original);
    success(&cli(root.path()).args(["--default-member", "crates/ordinary-cli"]).output().unwrap());
    let metadata: serde_json::Value =
        serde_json::from_slice(&cargo(root.path(), &["metadata", "--locked", "--offline", "--format-version", "1"]).stdout).unwrap();
    assert_eq!(metadata["workspace_members"].as_array().unwrap().len(), 2);
    assert_eq!(metadata["workspace_default_members"].as_array().unwrap().len(), 1);
    let manifest = fs::read_to_string(root.path().join("Cargo.toml")).unwrap();
    assert!(manifest.contains("# preserved root") && manifest.contains("crates/audit-adopt-member") && manifest.contains("default-members"));
    for path in [
        "crates/ordinary-cli/Cargo.toml",
        "crates/ordinary-cli/src/main.rs",
        "rust-toolchain.toml",
        "unrelated.txt",
    ] {
        assert_eq!(fs::read(root.path().join(path)).unwrap(), original[Path::new(path)]);
    }
    let member = root.path().join("crates/audit-adopt-member");
    assert_eq!(fs::read(member.join("src/app.rs")).unwrap(), include_bytes!("../templates/desktop/src/app.rs"));
    assert!(!fs::read_to_string(member.join("Cargo.toml")).unwrap().contains("[workspace]"));
    for path in ["Cargo.lock", ".git", "rust-toolchain.toml"] {
        assert!(!member.join(path).exists());
    }
    assert!(
        fs::read_to_string(root.path().join("Cargo.lock"))
            .unwrap()
            .contains("name = \"autocfg\"\nversion = \"1.5.0\"")
    );
}

#[test]
fn glob_member_needs_no_manifest_edit_and_edited_reapply_validates_the_real_source() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    fixture(root.path(), true);
    let before = snapshot(root.path());
    success(&cli(root.path()).arg("--plan").output().unwrap());
    assert_eq!(snapshot(root.path()), before);
    success(&cli(root.path()).output().unwrap());
    assert_eq!(fs::read(root.path().join("Cargo.toml")).unwrap(), before[Path::new("Cargo.toml")]);
    let app = root.path().join("crates/audit-adopt-member/src/app.rs");
    fs::write(&app, "// owner's replacement source\n").unwrap();
    let edited = snapshot(root.path());
    let no_op = cli(root.path()).output().unwrap();
    success(&no_op);
    assert!(String::from_utf8_lossy(&no_op.stdout).contains("no-op"));
    assert_eq!(snapshot(root.path()), edited);
    let replacement = root.path().join("replacement");
    fs::create_dir_all(replacement.join("src")).unwrap();
    fs::write(
        replacement.join("Cargo.toml"),
        "[package]\nname=\"halcyon-rs\"\nversion=\"0.280.0-beta\"\nedition=\"2024\"\n[workspace]\n[lib]\nname=\"halcyon\"\n",
    )
    .unwrap();
    fs::write(replacement.join("src/lib.rs"), "").unwrap();
    let path = root.path().join("Cargo.toml");
    let mut manifest = fs::read_to_string(&path).unwrap();
    manifest.push_str("\n[patch.crates-io]\nhalcyon-rs={path=\"replacement\"}\n");
    fs::write(path, manifest).unwrap();
    success(&cargo(root.path(), &["metadata", "--offline", "--format-version", "1"]));
    let replaced = snapshot(root.path());
    let refusal = cli(root.path()).output().unwrap();
    assert!(!refusal.status.success());
    assert!(String::from_utf8_lossy(&refusal.stderr).contains("canonical Halcyon"), "{}", String::from_utf8_lossy(&refusal.stderr));
    assert_eq!(snapshot(root.path()), replaced);
}

#[test]
fn web_member_and_absent_lock_use_one_workspace_owner_and_stale_plan_applies_nothing() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    fixture(root.path(), true);
    fs::remove_file(root.path().join("Cargo.lock")).unwrap();
    let original = snapshot(root.path());
    success(&cli(root.path()).args(["--profile", "web", "--plan"]).output().unwrap());
    assert_eq!(snapshot(root.path()), original);
    let mut options = AdoptOptions::member(root.path().into(), "audit-adopt-member".into(), "crates/audit-adopt-member".into());
    options.offline = true;
    options.rust = Some("1.100.1".into());
    options.profile = halcyon_application_tooling::Profile::Web;
    let plan = plan_adoption(options).unwrap();
    fs::write(root.path().join("Cargo.lock"), "foreign lock").unwrap();
    assert_eq!(plan.apply().unwrap_err().kind, ErrorKind::ChangedInput);
    assert!(!root.path().join("crates/audit-adopt-member").exists());
    assert_eq!(fs::read(root.path().join("Cargo.lock")).unwrap(), b"foreign lock");
    fs::remove_file(root.path().join("Cargo.lock")).unwrap();
    success(&cli(root.path()).args(["--profile", "web"]).output().unwrap());
    let member = root.path().join("crates/audit-adopt-member");
    assert_eq!(fs::read(member.join("src/app.rs")).unwrap(), include_bytes!("../templates/desktop/src/app.rs"));
    assert_eq!(fs::read(member.join("src/lib.rs")).unwrap(), include_bytes!("../templates/web/src/lib.rs"));
    let html = fs::read_to_string(member.join("index.html")).unwrap();
    assert!(html.contains("audit_adopt_member.js"));
    let manifest = fs::read_to_string(member.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("name = \"audit_adopt_member\""));
    assert!(!manifest.contains("[workspace]"));
    assert!(!member.join("Cargo.lock").exists());
}

#[test]
fn collisions_exclusions_wrong_workspace_and_path_aliases_refuse_without_writes() {
    for mode in [
        "occupied",
        "symlink",
        "traversal",
        "absolute",
        "name-collision",
        "registry-name-collision",
        "excluded",
        "wrong-workspace",
        "new-default",
        "wrong-profile",
    ] {
        let root = tempfile::tempdir_in("/private/tmp").unwrap();
        fixture(root.path(), true);
        let mut command = cli(root.path());
        match mode {
            "occupied" => fs::create_dir(root.path().join("crates/audit-adopt-member")).unwrap(),
            "symlink" => std::os::unix::fs::symlink("ordinary-cli", root.path().join("crates/audit-adopt-member")).unwrap(),
            "excluded" => {
                let p = root.path().join("Cargo.toml");
                let text = fs::read_to_string(&p).unwrap() + "exclude=[\"crates/audit-adopt-member\"]\n";
                fs::write(p, text).unwrap();
            }
            "wrong-workspace" => {
                fs::write(root.path().join("Cargo.toml"), "[package]\nname=\"standalone\"\nversion=\"0.1.0\"\nedition=\"2024\"\n").unwrap();
                fs::create_dir(root.path().join("src")).unwrap();
                fs::write(root.path().join("src/main.rs"), "fn main(){}\n").unwrap();
            }
            "new-default" => {
                command.args(["--default-member", "crates/audit-adopt-member"]);
            }
            "wrong-profile" => {
                command.args(["--profile", "mobile"]);
            }
            _ => {
                command = Command::new(env!("CARGO_BIN_EXE_halcyon-application-tooling"));
                command.arg("adopt").arg(root.path()).args([
                    "--placement",
                    "member",
                    "--package",
                    match mode {
                        "name-collision" => "ordinary-cli",
                        "registry-name-collision" => "autocfg",
                        _ => "audit-adopt-member",
                    },
                    "--member",
                    match mode {
                        "traversal" => "crates/../outside",
                        "absolute" => "/private/tmp/outside",
                        _ => "crates/audit-adopt-member",
                    },
                    "--offline",
                ]);
            }
        }
        // Snapshot links themselves rather than traversing a linked input in this refusal case.
        let before = if mode == "symlink" {
            fs::read_link(root.path().join("crates/audit-adopt-member")).unwrap();
            None
        } else {
            Some(snapshot(root.path()))
        };
        let output = command.output().unwrap();
        assert!(!output.status.success(), "{mode}");
        if let Some(before) = before {
            assert_eq!(snapshot(root.path()), before, "{mode}");
        } else {
            assert_eq!(fs::read_link(root.path().join("crates/audit-adopt-member")).unwrap(), Path::new("ordinary-cli"));
        }
    }
}

#[test]
fn duplicate_selected_name_and_off_feature_candidates_count_before_launch_admission() {
    for mode in ["duplicate-name", "off-feature", "two-defaults", "nonvirtual"] {
        let root = tempfile::tempdir_in("/private/tmp").unwrap();
        fixture(root.path(), false);
        let path = root.path().join("crates/ordinary-cli/Cargo.toml");
        match mode {
            "duplicate-name" => {
                fs::write(&path,"[package]\nname=\"ordinary-cli\"\nversion=\"0.1.0\"\nedition=\"2024\"\ndefault-run=\"audit-adopt-member\"\n[[bin]]\nname=\"audit-adopt-member\"\npath=\"src/main.rs\"\n").unwrap();
            }
            "off-feature" => {
                fs::write(&path,"[package]\nname=\"ordinary-cli\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[features]\nextra=[]\n[[bin]]\nname=\"ordinary-cli\"\npath=\"src/main.rs\"\nrequired-features=[\"extra\"]\n").unwrap();
            }
            "two-defaults" => {
                fs::write(&path, "[package]\nname=\"ordinary-cli\"\nversion=\"0.1.0\"\nedition=\"2024\"\ndefault-run=\"ordinary-cli\"\n").unwrap();
                fs::create_dir_all(root.path().join("crates/other/src")).unwrap();
                fs::write(
                    root.path().join("crates/other/Cargo.toml"),
                    "[package]\nname=\"other\"\nversion=\"0.1.0\"\nedition=\"2024\"\ndefault-run=\"other\"\n",
                )
                .unwrap();
                fs::write(root.path().join("crates/other/src/main.rs"), "fn main(){}\n").unwrap();
                fs::write(root.path().join("Cargo.toml"), "[workspace]\nresolver=\"3\"\nmembers=[\"crates/ordinary-cli\",\"crates/other\"]\n").unwrap();
            }
            _ => {
                let p = root.path().join("Cargo.toml");
                let text = fs::read_to_string(&p).unwrap() + "\n[package]\nname=\"root-launch\"\nversion=\"0.1.0\"\nedition=\"2024\"\n";
                fs::write(p, text).unwrap();
                fs::create_dir(root.path().join("src")).unwrap();
                fs::write(root.path().join("src/main.rs"), "fn main(){}\n").unwrap();
            }
        }
        success(&cargo(root.path(), &["generate-lockfile", "--offline"]));
        let original = snapshot(root.path());
        let output = cli(root.path()).arg("--plan").output().unwrap();
        if mode == "nonvirtual" || mode == "two-defaults" {
            success(&output);
        } else {
            assert!(!output.status.success());
            assert!(String::from_utf8_lossy(&output.stderr).contains("root cargo run would change"));
        }
        assert_eq!(snapshot(root.path()), original);
    }
}
