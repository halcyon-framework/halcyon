use std::{path::Path, process::Command};

#[test]
fn check_validates_all_templates_without_starting_the_editor() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("designs");
    for name in ["blank.json", "settings.json", "dashboard.json"] {
        let result = Command::new(env!("CARGO_BIN_EXE_wireframe"))
            .arg("--check")
            .arg(directory.join(name))
            .output()
            .unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        assert!(result.stdout.starts_with(b"Valid design v1"));
    }
}

#[test]
fn cli_rejects_mixed_modes_and_unreadable_input() {
    let binary = env!("CARGO_BIN_EXE_wireframe");
    for args in [["--check", "--stdio", "--stdio"], ["--check", "wireframe-does-not-exist.json", ""]] {
        let result = Command::new(binary).args(args.into_iter().filter(|arg| !arg.is_empty())).output().unwrap();
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}
