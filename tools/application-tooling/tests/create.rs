#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use std::{
    collections::BTreeMap,
    fs,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn cli(destination: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_halcyon-application-tooling"));
    command.arg("create").arg(destination).args(["--name", "fixture-app", "--offline"]);
    command
}
fn output(command: &mut Command) -> Output {
    command.output().unwrap()
}
fn success(result: &Output) {
    assert!(result.status.success(), "{}\n{}", String::from_utf8_lossy(&result.stdout), String::from_utf8_lossy(&result.stderr));
}
fn refused(result: &Output, reason: &str) {
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains(reason), "{}", String::from_utf8_lossy(&result.stderr));
}
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(root: &Path, path: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            let metadata = fs::symlink_metadata(&path).unwrap();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            if metadata.file_type().is_symlink() {
                out.insert(relative, format!("link:{}", fs::read_link(path).unwrap().display()).into_bytes());
            } else if metadata.is_dir() {
                out.insert(relative, b"directory".to_vec());
                walk(root, &path, out);
            } else {
                out.insert(relative, fs::read(path).unwrap());
            }
        }
    }
    let mut result = BTreeMap::new();
    walk(root, root, &mut result);
    result
}
fn git(path: &Path, args: &[&str]) -> Output {
    let mut command = Command::new("/usr/bin/git");
    command.current_dir(path).args(args);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null");
    output(&mut command)
}
fn cargo_metadata(path: &Path) -> serde_json::Value {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap());
    command
        .current_dir(path)
        .args(["metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"]);
    let result = output(&mut command);
    success(&result);
    serde_json::from_slice(&result.stdout).unwrap()
}
fn workspace(root: &Path, excluded: bool) {
    fs::create_dir_all(root.join("crates/existing/src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        format!("[workspace]\nmembers=[\"crates/*\"]\n{}resolver=\"3\"\n", if excluded { "exclude=[\"crates/fresh-app\"]\n" } else { "" }),
    )
    .unwrap();
    fs::write(root.join("crates/existing/Cargo.toml"), "[package]\nname=\"existing\"\nversion=\"0.1.0\"\nedition=\"2024\"\n").unwrap();
    fs::write(root.join("crates/existing/src/main.rs"), "fn main() {}\n").unwrap();
}

#[test]
fn web_profile_emits_a_matching_library_html_and_shared_app_without_native_output() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let destination = root.path().join("web-app");
    let mut command = cli(&destination);
    command.args(["--profile", "web"]);
    let result = output(&mut command);
    success(&result);
    assert!(String::from_utf8_lossy(&result.stdout).contains("Profile: web"));
    assert!(String::from_utf8_lossy(&result.stdout).contains("Export stem: fixture_app"));
    assert!(!destination.join("src/main.rs").exists());
    assert!(!destination.join("target").exists());
    for path in ["src/app.rs", ".gitignore", "rust-toolchain.toml"] {
        assert_eq!(fs::read(destination.join(path)).unwrap(), fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/desktop").join(path)).unwrap());
    }
    assert_eq!(fs::read(destination.join("src/lib.rs")).unwrap(), include_bytes!("../templates/web/src/lib.rs"));
    assert!(
        fs::read_to_string(destination.join("index.html"))
            .unwrap()
            .contains("import('./fixture_app.js')")
    );
    let readme = fs::read_to_string(destination.join("README.md")).unwrap();
    assert!(readme.contains("--out-name fixture_app target/wasm32-unknown-unknown/debug/fixture_app.wasm"));
    let metadata = cargo_metadata(&destination);
    let package = &metadata["packages"][0];
    assert_eq!(package["name"], "fixture-app");
    assert_eq!(package["targets"].as_array().unwrap().len(), 1);
    assert_eq!(package["targets"][0]["name"], "fixture_app");
    assert_eq!(package["targets"][0]["kind"], serde_json::json!(["cdylib", "rlib"]));
    let manifest: toml::Value = toml::from_str(&fs::read_to_string(destination.join("Cargo.toml")).unwrap()).unwrap();
    assert_eq!(manifest["dependencies"]["halcyon-rs"].as_str(), Some("=0.280.0-beta"));
    let wasm = &manifest["target"]["cfg(target_arch = \"wasm32\")"]["dependencies"];
    assert_eq!(wasm["wasm-bindgen"].as_str(), Some("=0.2.127"));
    assert_eq!(wasm["web-sys"]["version"].as_str(), Some("=0.3.104"));
    success(&git(&destination, &["diff", "--cached", "--exit-code"]));
    assert!(git(&destination, &["remote"]).stdout.is_empty());
    assert!(!git(&destination, &["rev-parse", "--verify", "HEAD"]).status.success());
}

#[test]
fn creates_a_complete_independent_registry_project_and_empty_git_repository() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let destination = root.path().join("fresh-app");
    let result = output(&mut cli(&destination));
    success(&result);
    let text = String::from_utf8_lossy(&result.stdout);
    assert!(text.contains("registry Halcyon 0.280.0-beta") && text.contains("not been built or launched"));
    assert!(text.contains("cargo run --locked --bin fixture-app"));
    assert!(destination.join("Cargo.lock").is_file());
    assert!(!destination.join("target").exists());
    assert_eq!(fs::read(destination.join("src/app.rs")).unwrap(), include_bytes!("../templates/desktop/src/app.rs"));
    assert_eq!(fs::read(destination.join("src/main.rs")).unwrap(), include_bytes!("../templates/desktop/src/main.rs"));
    let manifest: toml::Value = toml::from_str(&fs::read_to_string(destination.join("Cargo.toml")).unwrap()).unwrap();
    assert_eq!(manifest["package"]["name"].as_str(), Some("fixture-app"));
    assert_eq!(manifest["dependencies"]["halcyon-rs"].as_str(), Some("=0.280.0-beta"));
    assert!(manifest.get("workspace").is_some());
    success(&git(&destination, &["diff", "--cached", "--exit-code"]));
    assert!(git(&destination, &["remote"]).stdout.is_empty());
    assert!(!git(&destination, &["rev-parse", "--verify", "HEAD"]).status.success());
    assert_eq!(String::from_utf8(git(&destination, &["rev-parse", "--show-toplevel"]).stdout).unwrap().trim(), destination.to_str().unwrap());
    let before = tree(root.path());
    refused(&output(&mut cli(&destination)), "already exists");
    assert_eq!(tree(root.path()), before);
}

#[test]
fn preexisting_and_broken_link_destinations_and_invalid_requests_are_read_only() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let destination = root.path().join("app");
    fs::create_dir(&destination).unwrap();
    let empty = tree(root.path());
    refused(&output(&mut cli(&destination)), "already exists");
    assert_eq!(tree(root.path()), empty);
    fs::write(destination.join("sentinel"), b"keep").unwrap();
    let before = tree(root.path());
    refused(&output(&mut cli(&destination)), "already exists");
    assert_eq!(tree(root.path()), before);
    let link = root.path().join("broken");
    symlink("missing-unrelated", &link).unwrap();
    let before = tree(root.path());
    refused(&output(&mut cli(&link)), "already exists");
    assert_eq!(tree(root.path()), before);
    for flag in [
        vec!["--profile", "mobile"],
        vec!["--rust", "1.99.0"],
        vec!["--halcyon", "0.274.0-beta"],
        vec!["--profile", "desktop", "--profile", "desktop"],
        vec!["--unrecognized"],
    ] {
        let mut command = cli(&root.path().join("never"));
        command.args(flag);
        refused(&output(&mut command), "Arguments");
        assert_eq!(tree(root.path()), before);
    }
}

#[test]
fn unavailable_toolchain_and_offline_resolution_never_publish_or_leave_an_owned_stage() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let empty = tempfile::tempdir_in("/private/tmp").unwrap();
    let before = tree(root.path());
    let mut command = cli(&root.path().join("no-tools"));
    command.env("RUSTUP_HOME", empty.path());
    refused(&output(&mut command), "Toolchain");
    assert_eq!(tree(root.path()), before);
    let mut command = cli(&root.path().join("no-git"));
    command.env("PATH", empty.path());
    refused(&output(&mut command), "Git");
    assert_eq!(tree(root.path()), before);
    let mut command = cli(&root.path().join("no-registry"));
    command.env("CARGO_HOME", empty.path());
    refused(&output(&mut command), "Resolution");
    assert_eq!(tree(root.path()), before);
}

#[test]
fn competing_create_processes_publish_once_without_replacing_the_winner() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let destination = root.path().join("winner");
    let mut first = cli(&destination);
    first.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut second = cli(&destination);
    second.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let first = first.spawn().unwrap();
    let second = second.spawn().unwrap();
    let a = first.wait_with_output().unwrap();
    let b = second.wait_with_output().unwrap();
    assert_ne!(a.status.success(), b.status.success(), "first: {:?}; second: {:?}", a, b);
    assert_eq!(fs::read(destination.join("src/app.rs")).unwrap(), include_bytes!("../templates/desktop/src/app.rs"));
    assert!(destination.join(".git").is_dir());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
}

#[test]
fn enclosing_glob_refuses_without_live_writes_but_exact_exclusion_allows_independence() {
    for mode in ["glob", "excluded", "literal", "excluded-spaces"] {
        let temporary = tempfile::tempdir_in("/private/tmp").unwrap();
        let root = if mode == "excluded-spaces" {
            temporary.path().join("workspace with spaces")
        } else {
            temporary.path().to_path_buf()
        };
        workspace(&root, mode.starts_with("excluded"));
        if mode == "literal" {
            fs::write(root.join("Cargo.toml"), "[workspace]\nmembers=[\"crates/existing\"]\nresolver=\"3\"\n").unwrap();
        }
        let baseline = cargo_metadata(&root);
        let before = tree(&root);
        let destination = root.join("crates/fresh-app");
        let result = output(&mut cli(&destination));
        if mode != "glob" {
            success(&result);
            for (name, bytes) in &before {
                assert_eq!(tree(&root).get(name), Some(bytes));
            }
            assert!(destination.join(".git").is_dir());
            assert!(destination.join("Cargo.lock").is_file());
            let own = cargo_metadata(&destination);
            assert_eq!(own["workspace_root"].as_str(), destination.to_str());
        } else {
            refused(&result, "Workspace");
            assert!(String::from_utf8_lossy(&result.stderr).contains("members/exclude"));
            assert_eq!(tree(&root), before);
        }
        assert_eq!(cargo_metadata(&root), baseline);
        assert!(
            !fs::read_dir(&root)
                .unwrap()
                .any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".halcyon-create-"))
        );
    }
}

#[test]
fn git_redirections_cannot_touch_an_unrelated_repository_or_template() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let unrelated = tempfile::tempdir_in("/private/tmp").unwrap();
    success(&git(unrelated.path(), &["init", "--quiet", "--template="]));
    fs::write(unrelated.path().join("sentinel"), b"unrelated").unwrap();
    let before = tree(unrelated.path());
    let destination = root.path().join("git-safe");
    let mut command = cli(&destination);
    command
        .env("GIT_DIR", unrelated.path().join(".git"))
        .env("GIT_WORK_TREE", unrelated.path())
        .env("GIT_COMMON_DIR", unrelated.path().join(".git"))
        .env("GIT_TEMPLATE_DIR", unrelated.path())
        .env("GIT_CONFIG_GLOBAL", unrelated.path().join("sentinel"))
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.worktree")
        .env("GIT_CONFIG_VALUE_0", unrelated.path());
    success(&output(&mut command));
    assert_eq!(tree(unrelated.path()), before);
    assert!(destination.join(".git").is_dir());
    assert!(!git(&destination, &["config", "--local", "--get", "core.worktree"]).status.success());
}

#[test]
fn unsafe_cargo_compiler_configuration_is_refused_without_executing_or_rewriting_it() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    fs::create_dir(root.path().join(".cargo")).unwrap();
    fs::write(root.path().join(".cargo/config.toml"), "[build]\nrustc = \"unrelated-compiler\"\n").unwrap();
    let before = tree(root.path());
    refused(&output(&mut cli(&root.path().join("no-output"))), "Configuration");
    assert_eq!(tree(root.path()), before);
}
