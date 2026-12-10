#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SOURCE: &str = "const LOOKALIKE: &str = r#\"// halcyon:desktop-module\"#;\n// halcyon:desktop-module\nfn main() {\n    if std::env::args_os().any(|arg| arg == \"--halcyon-view\") {\n        // halcyon:desktop-launch\n        return;\n    }\n    println!(\"ordinary startup\");\n}\n";
fn fixture(root: &Path, dependency: &str) -> PathBuf {
    let app = root.join("app");
    fs::create_dir_all(app.join("src/bin")).unwrap();
    fs::create_dir_all(root.join("support/src")).unwrap();
    fs::write(root.join("support/Cargo.toml"), "[package]\nname=\"support\"\nversion=\"0.1.0\"\nedition=\"2024\"\n").unwrap();
    fs::write(root.join("support/src/lib.rs"), "pub fn value() -> u32 { 1 }\n").unwrap();
    fs::write(app.join("Cargo.toml"),format!("# retained manifest comment\n[package]\nname=\"adopt-fixture\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[workspace]\n[dependencies]\nsupport={{path=\"../support\"}}\n{dependency}\n")).unwrap();
    fs::write(app.join("src/bin/ordinary.rs"), SOURCE).unwrap();
    fs::write(app.join("rust-toolchain.toml"), "[toolchain]\nchannel=\"stable\"\n").unwrap();
    app
}
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in fs::read_dir(path).unwrap() {
            let path = e.unwrap().path();
            if path.file_name().unwrap() == "target" {
                continue;
            }
            if path.is_dir() {
                out.insert(path.strip_prefix(root).unwrap().to_path_buf(), b"directory".to_vec());
                walk(root, &path, out);
            } else {
                out.insert(path.strip_prefix(root).unwrap().to_path_buf(), fs::read(&path).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out);
    out
}
fn cli(root: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_halcyon-application-tooling"));
    c.arg("adopt")
        .arg(root)
        .args(["--placement", "main", "--package", "adopt-fixture", "--bin", "ordinary", "--offline"]);
    c
}
fn success(output: &Output) {
    assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}
fn cargo(root: &Path, args: &[&str]) -> Output {
    Command::new(std::env::var_os("CARGO").unwrap()).current_dir(root).args(args).output().unwrap()
}
fn git(root: &Path, args: &[&str]) -> Output {
    let mut command = Command::new("/usr/bin/git");
    command.current_dir(root).args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap()
}

#[test]
fn renamed_dependency_and_external_path_keep_real_target_git_and_edited_reapply() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let app = fixture(root.path(), "ui_engine={package=\"halcyon-rs\",version=\"=0.280.0-beta\",default-features=false}");
    success(&cargo(&app, &["generate-lockfile", "--offline"]));
    success(&git(&app, &["init", "--quiet", "--template="]));
    fs::write(app.join("sentinel.txt"), "staged sentinel").unwrap();
    success(&git(&app, &["add", "--", "sentinel.txt"]));
    let index = fs::read(app.join(".git/index")).unwrap();
    fs::write(app.join("sentinel.txt"), "dirty sentinel").unwrap();
    let original = snapshot(root.path());
    success(&cli(&app).arg("--plan").output().unwrap());
    assert_eq!(snapshot(root.path()), original);
    success(&cli(&app).output().unwrap());
    assert_eq!(fs::read(app.join(".git/index")).unwrap(), index);
    assert_eq!(fs::read_to_string(app.join("sentinel.txt")).unwrap(), "dirty sentinel");
    let module = app.join("src/bin/halcyon_ui/mod.rs");
    assert!(fs::read_to_string(&module).unwrap().starts_with("use ui_engine::{"));
    assert!(!app.join("src/bin/halcyon_ui.rs").exists());
    assert_eq!(fs::read(app.join("Cargo.toml")).unwrap(), original[Path::new("app/Cargo.toml")]);
    assert_eq!(fs::read(app.join("Cargo.lock")).unwrap(), original[Path::new("app/Cargo.lock")]);
    let source = fs::read_to_string(app.join("src/bin/ordinary.rs")).unwrap();
    assert_eq!(source.replace("mod halcyon_ui;\n", "").replace("        crate::halcyon_ui::run();\n", ""), SOURCE);
    let metadata: serde_json::Value =
        serde_json::from_slice(&cargo(&app, &["metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"]).stdout).unwrap();
    assert_eq!(metadata["packages"][0]["targets"].as_array().unwrap().len(), 1);
    assert_eq!(metadata["packages"][0]["targets"][0]["name"], "ordinary");
    fs::write(module, "// application-owned edit\n").unwrap();
    let edited = snapshot(root.path());
    let no_op = cli(&app).output().unwrap();
    success(&no_op);
    assert!(String::from_utf8_lossy(&no_op.stdout).contains("no-op"));
    assert_eq!(snapshot(root.path()), edited);
    fs::remove_file(app.join("Cargo.lock")).unwrap();
    let without_lock = snapshot(root.path());
    let no_lock = cli(&app).output().unwrap();
    success(&no_lock);
    assert!(!String::from_utf8_lossy(&no_lock.stdout).contains("cargo build --locked"));
    assert_eq!(snapshot(root.path()), without_lock);
    let replacement = root.path().join("external-replacement");
    fs::create_dir_all(replacement.join("src")).unwrap();
    fs::write(replacement.join("Cargo.toml"), "[package]\nname=\"halcyon-rs\"\nversion=\"0.280.0-beta\"\nedition=\"2024\"\n[lib]\nname=\"halcyon\"\n").unwrap();
    fs::write(replacement.join("src/lib.rs"), "pub fn replacement() {}\n").unwrap();
    let manifest = app.join("Cargo.toml");
    let mut text = fs::read_to_string(&manifest).unwrap();
    text.push_str("\n[patch.crates-io]\nhalcyon-rs={path=\"../external-replacement\"}\n");
    fs::write(manifest, text).unwrap();
    success(&cargo(&app, &["metadata", "--offline", "--format-version", "1"]));
    let replaced = snapshot(root.path());
    let refusal = cli(&app).arg("--plan").output().unwrap();
    assert!(!refusal.status.success());
    assert!(String::from_utf8_lossy(&refusal.stderr).contains("canonical Halcyon"), "{}", String::from_utf8_lossy(&refusal.stderr));
    assert_eq!(snapshot(root.path()), replaced);
}

#[test]
fn inherited_rename_and_explicit_installed_selection_do_not_rewrite_policy() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let app = fixture(root.path(), "ui_engine={workspace=true}");
    let path = app.join("Cargo.toml");
    let manifest = fs::read_to_string(&path).unwrap().replace(
        "[workspace]\n",
        "[workspace]\n[workspace.dependencies]\nui_engine={package=\"halcyon-rs\",version=\"=0.280.0-beta\",default-features=false}\n",
    );
    fs::write(&path, &manifest).unwrap();
    fs::write(app.join("rust-toolchain.toml"), "[toolchain]\nchannel=\"nightly-1900-01-01\"\n").unwrap();
    let selection = fs::read(app.join("rust-toolchain.toml")).unwrap();
    success(&cli(&app).args(["--rust", "1.100.1"]).output().unwrap());
    assert_eq!(fs::read_to_string(path).unwrap(), manifest);
    assert_eq!(fs::read(app.join("rust-toolchain.toml")).unwrap(), selection);
    assert!(
        fs::read_to_string(app.join("src/bin/halcyon_ui/mod.rs"))
            .unwrap()
            .starts_with("use ui_engine::{")
    );
}

#[test]
fn new_dependency_absent_and_existing_lock_preserve_unrelated_locked_version() {
    for existing in [false, true] {
        let root = tempfile::tempdir_in("/private/tmp").unwrap();
        let app = fixture(root.path(), if existing { "autocfg=\"1.5\"" } else { "" });
        if existing {
            success(&cargo(&app, &["generate-lockfile", "--offline"]));
            success(&cargo(&app, &["update", "--offline", "-p", "autocfg", "--precise", "1.5.0"]));
        }
        let before = snapshot(root.path());
        success(&cli(&app).arg("--plan").output().unwrap());
        assert_eq!(snapshot(root.path()), before);
        success(&cli(&app).output().unwrap());
        let lock = fs::read_to_string(app.join("Cargo.lock")).unwrap();
        if existing {
            assert!(lock.contains("name = \"autocfg\"\nversion = \"1.5.0\""));
        }
        assert!(fs::read_to_string(app.join("Cargo.toml")).unwrap().contains("# retained manifest comment"));
        assert!(fs::read_to_string(app.join("src/bin/halcyon_ui/mod.rs")).unwrap().starts_with("use halcyon::{"));
    }
}

#[test]
fn malformed_source_target_and_effective_toolchain_refuse_without_project_writes() {
    for mode in [
        "missing",
        "duplicate",
        "async",
        "closure",
        "occupied",
        "wrong-target",
        "missing-toolchain",
        "explicit-unqualified",
    ] {
        let root = tempfile::tempdir_in("/private/tmp").unwrap();
        let app = fixture(root.path(), "");
        let source = app.join("src/bin/ordinary.rs");
        match mode {
            "missing" => fs::write(&source, SOURCE.replace("// halcyon:desktop-module", "// missing")).unwrap(),
            "duplicate" => fs::write(&source, format!("// halcyon:desktop-module\n{SOURCE}")).unwrap(),
            "async" => fs::write(&source, SOURCE.replace("fn main()", "async fn main()")).unwrap(),
            "closure" => fs::write(&source, SOURCE.replace("if std::env::args_os().any(|arg| arg == \"--halcyon-view\")", "let _ = ||")).unwrap(),
            "occupied" => fs::create_dir(app.join("src/bin/halcyon_ui")).unwrap(),
            "missing-toolchain" => fs::write(app.join("rust-toolchain.toml"), "[toolchain]\nchannel=\"nightly-1900-01-01\"\n").unwrap(),
            _ => {}
        }
        let before = snapshot(root.path());
        let mut c = cli(&app);
        if mode == "wrong-target" {
            c = Command::new(env!("CARGO_BIN_EXE_halcyon-application-tooling"));
            c.arg("adopt")
                .arg(&app)
                .args(["--placement", "main", "--package", "adopt-fixture", "--bin", "missing", "--offline"]);
        }
        if mode == "explicit-unqualified" {
            c.args(["--rust", "1.99.0"]);
        }
        let output = c.output().unwrap();
        assert!(!output.status.success(), "{mode}");
        assert!(!String::from_utf8_lossy(&output.stderr).contains("syncing channel"));
        assert_eq!(snapshot(root.path()), before, "{mode}");
    }
}
