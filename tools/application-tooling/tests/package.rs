#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn fixture(root: &Path) -> (PathBuf, Value) {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_halcyon-application-tooling")).canonicalize().unwrap();
    fs::write(root.join("resource.txt"), b"explicit package resource\n").unwrap();
    let record = json!({"executable":exe,"target":"aarch64-apple-darwin","display_name":"Package & fixture","application_id":"org.example.package-fixture","install_basename":"Package Fixture","entry_name":"fixture","application_version":"1.2.3","installer_revision":7,"install_scope":"local-system","resources":[{"source":root.join("resource.txt"),"destination":"text/Welcome & notes.txt"}]});
    let path = root.join("record.json");
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    (path, record)
}
fn cli(record: &Path, output: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_halcyon-application-tooling"))
        .arg("package")
        .arg(record)
        .arg("--output")
        .arg(output)
        .output()
        .unwrap()
}
fn success(output: &Output) {
    assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
}
fn digest(path: &Path) -> String {
    let p = Command::new("/usr/bin/shasum").args(["-a", "256"]).arg(path).output().unwrap();
    success(&p);
    String::from_utf8(p.stdout).unwrap().split_whitespace().next().unwrap().into()
}

#[test]
fn actual_native_package_and_descriptor_round_trip_the_declared_files() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let (record, values) = fixture(root.path());
    let record_before = fs::read(&record).unwrap();
    let exe = Path::new(values["executable"].as_str().unwrap());
    let before = digest(exe);
    let mode = fs::metadata(exe).unwrap().permissions().mode();
    let final_path = root.path().join("finished");
    let output = cli(&record, &final_path);
    success(&output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("Unsigned development output only"));
    let descriptor: Value = serde_json::from_slice(&fs::read(final_path.join("artifact.json")).unwrap()).unwrap();
    assert_eq!(descriptor.as_object().unwrap().len(), 15);
    assert_eq!(descriptor["schema_version"], 1);
    assert_eq!(descriptor["application_id"], "org.example.package-fixture");
    assert_eq!(descriptor["bundle_id"], descriptor["application_id"]);
    assert_eq!(descriptor["receipt_id"], "org.example.package-fixture.installer");
    assert_eq!(descriptor["application_version"], "1.2.3");
    assert_eq!(descriptor["installer_revision"], 7);
    assert_eq!(descriptor["install_basename"], "Package Fixture");
    assert_eq!(descriptor["entry_name"], "fixture");
    assert_eq!(descriptor["target"], "aarch64-apple-darwin");
    assert_eq!(descriptor["format"], "macos-pkg");
    assert_eq!(descriptor["install_scope"], "local-system");
    let archive = final_path.join(descriptor["archive_filename"].as_str().unwrap());
    assert_eq!(descriptor["archive_filename"], "org.example.package-fixture-1.2.3-r7-arm64-development.pkg");
    assert_eq!(descriptor["archive_length"], fs::metadata(&archive).unwrap().len());
    assert_eq!(descriptor["archive_sha256"], digest(&archive));
    assert_eq!(fs::read_dir(&final_path).unwrap().count(), 2);
    assert!(!serde_json::to_string(&descriptor).unwrap().contains(root.path().to_str().unwrap()));
    let checks = descriptor["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 5);
    assert!(checks.iter().all(|c| c["at"].as_str().is_some_and(|s| s.len() == 20 && s.ends_with('Z'))));
    assert!(
        checks
            .iter()
            .any(|c| c["check"] == "package signing" && c["result"] == "unsigned development package" && c["exit_code"] != 0)
    );
    let expanded = root.path().join("expanded");
    let command = Command::new("/usr/sbin/pkgutil")
        .arg("--expand-full")
        .arg(&archive)
        .arg(&expanded)
        .output()
        .unwrap();
    success(&command);
    let contents = expanded.join("payload.pkg/Payload/Package Fixture.app/Contents");
    assert_eq!(digest(&contents.join("MacOS/fixture")), before);
    assert_eq!(fs::metadata(contents.join("MacOS/fixture")).unwrap().permissions().mode() & 0o777, 0o755);
    assert_eq!(fs::read(contents.join("Resources/text/Welcome & notes.txt")).unwrap(), b"explicit package resource\n");
    let info = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(contents.join("Info.plist"))
        .output()
        .unwrap();
    success(&info);
    let info: Value = serde_json::from_slice(&info.stdout).unwrap();
    assert_eq!(info["CFBundleIdentifier"], descriptor["bundle_id"]);
    assert_eq!(info["CFBundleShortVersionString"], "1.2.3");
    assert_eq!(info["CFBundleVersion"], "7");
    assert_eq!(info["CFBundleExecutable"], "fixture");
    assert_eq!(info["CFBundleDisplayName"], "Package & fixture");
    assert_eq!(fs::read(&record).unwrap(), record_before);
    assert_eq!(digest(exe), before);
    assert_eq!(fs::metadata(exe).unwrap().permissions().mode(), mode);
    assert_eq!(fs::read(root.path().join("resource.txt")).unwrap(), b"explicit package resource\n");
    assert!(
        !fs::read_dir(root.path())
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".halcyon-package-"))
    );
}

#[test]
fn strict_record_and_path_conflicts_refuse_without_a_final_package_or_source_changes() {
    for mode in [
        "wrong-target",
        "scope",
        "version",
        "revision",
        "identifier",
        "unknown",
        "missing-field",
        "duplicate-field",
        "resource-escape",
        "resource-alias",
        "resource-prefix",
        "resource-link",
        "missing-executable",
        "not-executable",
        "not-macho",
        "executable-link",
        "ancestor-link",
        "existing-directory",
        "existing-file",
        "existing-link",
    ] {
        let root = tempfile::tempdir_in("/private/tmp").unwrap();
        let (record, mut values) = fixture(root.path());
        let output = root.path().join("finished");
        match mode {
            "wrong-target" => values["target"] = json!("x86_64-apple-darwin"),
            "scope" => values["install_scope"] = json!("user"),
            "version" => values["application_version"] = json!("01.2.3"),
            "revision" => values["installer_revision"] = json!(0),
            "identifier" => values["application_id"] = json!("org..invalid"),
            "unknown" => values["undeclared"] = json!(true),
            "missing-field" => {
                values.as_object_mut().unwrap().remove("entry_name");
            }
            "resource-escape" => values["resources"][0]["destination"] = json!("../outside"),
            "resource-alias" => values["resources"][0]["destination"] = json!("text/./item"),
            "resource-prefix" => {
                values["resources"][0]["destination"] = json!("text");
                values["resources"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"source":root.path().join("resource.txt"),"destination":"text/item"}));
            }
            "resource-link" => {
                let p = root.path().join("resource-link");
                std::os::unix::fs::symlink("resource.txt", &p).unwrap();
                values["resources"][0]["source"] = json!(p);
            }
            "missing-executable" => values["executable"] = json!(root.path().join("absent")),
            "not-executable" | "not-macho" => {
                let p = root.path().join("invalid");
                fs::write(&p, b"not an executable").unwrap();
                fs::set_permissions(&p, fs::Permissions::from_mode(if mode == "not-macho" { 0o755 } else { 0o644 })).unwrap();
                values["executable"] = json!(p);
            }
            "executable-link" => {
                let p = root.path().join("link");
                std::os::unix::fs::symlink(values["executable"].as_str().unwrap(), &p).unwrap();
                values["executable"] = json!(p);
            }
            "ancestor-link" => {
                std::os::unix::fs::symlink(".", root.path().join("alias")).unwrap();
                values["resources"][0]["source"] = json!(root.path().join("alias/resource.txt"));
            }
            "existing-directory" => {
                fs::create_dir(&output).unwrap();
                fs::write(output.join("foreign"), b"keep").unwrap();
            }
            "existing-file" => fs::write(&output, b"keep").unwrap(),
            "existing-link" => std::os::unix::fs::symlink("missing", &output).unwrap(),
            _ => {}
        }
        let mut bytes = serde_json::to_vec(&values).unwrap();
        if mode == "duplicate-field" {
            bytes = [b"{\"installer_revision\":7,".as_slice(), &bytes[1..]].concat();
        }
        fs::write(&record, &bytes).unwrap();
        let result = cli(&record, &output);
        assert!(!result.status.success(), "{mode}");
        if mode == "duplicate-field" {
            assert!(String::from_utf8_lossy(&result.stderr).contains("duplicate field"));
        }
        match mode {
            "existing-directory" => assert_eq!(fs::read(output.join("foreign")).unwrap(), b"keep"),
            "existing-file" => assert_eq!(fs::read(&output).unwrap(), b"keep"),
            "existing-link" => assert_eq!(fs::read_link(&output).unwrap(), Path::new("missing")),
            _ => assert!(!output.exists(), "{mode}"),
        }
        assert_eq!(fs::read(&record).unwrap(), bytes);
        assert_eq!(fs::read(root.path().join("resource.txt")).unwrap(), b"explicit package resource\n");
        assert!(
            !fs::read_dir(root.path())
                .unwrap()
                .any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".halcyon-package-")),
            "{mode}"
        );
    }
}

#[test]
fn a_single_arm64_slice_in_a_universal_wrapper_is_not_a_thin_executable() {
    let root = tempfile::tempdir_in("/private/tmp").unwrap();
    let (record, mut values) = fixture(root.path());
    let fat = root.path().join("universal");
    let created = Command::new("/usr/bin/lipo")
        .arg("-create")
        .arg(values["executable"].as_str().unwrap())
        .arg("-output")
        .arg(&fat)
        .output()
        .unwrap();
    success(&created);
    let info = Command::new("/usr/bin/lipo").arg("-info").arg(&fat).output().unwrap();
    success(&info);
    assert!(String::from_utf8_lossy(&info.stdout).starts_with("Architectures in the fat file:"));
    fs::set_permissions(&fat, fs::Permissions::from_mode(0o755)).unwrap();
    values["executable"] = json!(fat);
    fs::write(&record, serde_json::to_vec(&values).unwrap()).unwrap();
    let output = root.path().join("finished");
    let result = cli(&record, &output);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("thin macOS arm64 executable"));
    assert!(!output.exists());
}
