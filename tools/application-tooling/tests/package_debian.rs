use halcyon_application_tooling::{ErrorKind, PackageOptions, package};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn fixture(root: &Path) -> (PathBuf, Value) {
    fs::write(root.join("resource.txt"), b"explicit Debian application resource\n").unwrap();
    let record = json!({"application_id":"org.example.package-fixture","display_name":"Package & fixture","application_version":"1.2.3","installer_revision":7,
        "target":"x86_64-unknown-linux-gnu","install_scope":"local-system","executable":std::env::current_exe().unwrap().canonicalize().unwrap(),
        "maintainer":"Fixture <fixture@example.invalid>","description":"An ordinary application development package",
        "dependencies":[{"package":"libc6","minimum_version":"2.34"},{"package":"zlib1g","minimum_version":null}],
        "resources":[{"source":root.join("resource.txt"),"destination":"text/Welcome & notes.txt"}]});
    let path = root.join("record.json");
    fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
    (path, record)
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
#[test]
fn a_debian_target_does_not_fall_back_to_the_native_adapter() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    let (record, _) = fixture(&root);
    let output = root.join("finished");
    let error = package(PackageOptions {
        record,
        output: output.clone(),
    })
    .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Host);
    assert!(error.message.contains("Debian 13 amd64"));
    assert!(!output.exists());
    assert!(
        !fs::read_dir(root)
            .unwrap()
            .any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".halcyon-package-"))
    );
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux {
    use super::*;
    use std::{os::unix::fs::PermissionsExt, process::Command};
    fn invoke(command: &mut Command) -> String {
        let output = command.output().unwrap();
        assert!(output.status.success(), "{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    }
    fn digest(path: &Path) -> String {
        invoke(Command::new("/usr/bin/sha256sum").arg(path))
            .trim_start_matches('\\')
            .split_whitespace()
            .next()
            .unwrap()
            .into()
    }
    #[test]
    fn native_debian_archive_round_trips_control_launcher_and_bound_inputs() {
        let root = tempfile::tempdir().unwrap();
        let (record, values) = fixture(root.path());
        let before = fs::read(&record).unwrap();
        let executable = Path::new(values["executable"].as_str().unwrap());
        let source_digest = digest(executable);
        let source_mode = fs::metadata(executable).unwrap().permissions().mode();
        let output = root.path().join("finished");
        let artifact = package(PackageOptions {
            record: record.clone(),
            output: output.clone(),
        })
        .unwrap();
        assert!(artifact.retained_stage.is_none());
        assert!(artifact.cleanup_notice.is_none());
        let descriptor: Value = serde_json::from_slice(&fs::read(&artifact.descriptor).unwrap()).unwrap();
        assert_eq!(descriptor.as_object().unwrap().len(), 17);
        for (field, expected) in [
            ("schema_version", json!(1)),
            ("application_id", values["application_id"].clone()),
            ("application_version", json!("1.2.3")),
            ("installer_revision", json!(7)),
            ("target", values["target"].clone()),
            ("format", json!("deb")),
            ("install_scope", json!("local-system")),
            ("package_identifier", values["application_id"].clone()),
            ("debian_version", json!("1.2.3-7")),
            ("archive_filename", json!("org.example.package-fixture_1.2.3-7_amd64.deb")),
            ("declared_dependencies", values["dependencies"].clone()),
            ("developer_only", json!(true)),
        ] {
            assert_eq!(descriptor[field], expected, "{field}");
        }
        assert_eq!(descriptor["archive_sha256"], digest(&artifact.archive));
        assert_eq!(descriptor["archive_length"], fs::metadata(&artifact.archive).unwrap().len());
        assert_eq!(artifact.archive_sha256, descriptor["archive_sha256"].as_str().unwrap());
        assert_eq!(artifact.archive_length, descriptor["archive_length"].as_u64().unwrap());
        assert_eq!(fs::read_dir(&output).unwrap().count(), 2);
        assert!(!descriptor.to_string().contains(root.path().to_str().unwrap()));
        assert!(descriptor["elf_needed"].as_array().unwrap().contains(&json!("libc.so.6")));
        assert!(
            descriptor["elf_required_versions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v.as_str().unwrap().starts_with("GLIBC_"))
        );
        assert_eq!(descriptor["checks"].as_array().unwrap().len(), 5);
        assert!(
            descriptor["checks"]
                .as_array()
                .unwrap()
                .iter()
                .all(|c| c["at"].as_str().is_some_and(|s| s.len() == 20 && s.ends_with('Z')))
        );
        for (field, expected) in [
            ("Package", "org.example.package-fixture"),
            ("Version", "1.2.3-7"),
            ("Architecture", "amd64"),
            ("Maintainer", "Fixture <fixture@example.invalid>"),
            ("Description", "An ordinary application development package"),
            ("Depends", "libc6 (>= 2.34), zlib1g"),
        ] {
            assert_eq!(invoke(Command::new("/usr/bin/dpkg-deb").arg("--field").arg(&artifact.archive).arg(field)).trim_end_matches('\n'), expected);
        }
        let expanded = root.path().join("expanded");
        invoke(Command::new("/usr/bin/dpkg-deb").arg("--raw-extract").arg(&artifact.archive).arg(&expanded));
        let binary = expanded.join("usr/bin/org.example.package-fixture");
        assert_eq!(digest(&binary), source_digest);
        assert_eq!(fs::metadata(binary).unwrap().permissions().mode() & 0o7777, 0o755);
        let resource = expanded.join("usr/share/org.example.package-fixture/text/Welcome & notes.txt");
        assert_eq!(fs::read(&resource).unwrap(), b"explicit Debian application resource\n");
        assert_eq!(fs::metadata(resource).unwrap().permissions().mode() & 0o7777, 0o644);
        let desktop = fs::read_to_string(expanded.join("usr/share/applications/org.example.package-fixture.desktop")).unwrap();
        assert_eq!(
            desktop,
            "[Desktop Entry]\nType=Application\nName=Package & fixture\nExec=/usr/bin/org.example.package-fixture\nTerminal=false\nCategories=Utility;\n"
        );
        assert_eq!(fs::read_dir(expanded.join("DEBIAN")).unwrap().count(), 1);
        assert!(expanded.join("DEBIAN/control").is_file());
        assert_eq!(fs::read(&record).unwrap(), before);
        assert_eq!(digest(executable), source_digest);
        assert_eq!(fs::metadata(executable).unwrap().permissions().mode(), source_mode);
        assert_eq!(fs::read(root.path().join("resource.txt")).unwrap(), b"explicit Debian application resource\n");
        assert!(
            !fs::read_dir(root.path())
                .unwrap()
                .any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".halcyon-package-"))
        );
        println!("Debian round-trip: descriptor bound, source unchanged, exact control/payload/modes; no install or app launch");
    }
    #[test]
    fn invalid_targets_inputs_paths_and_existing_destinations_never_publish() {
        for case in [
            "target",
            "scope",
            "version",
            "revision",
            "identifier",
            "unknown",
            "missing",
            "duplicate",
            "dependency-injection",
            "dependency-duplicate",
            "dependency-floor",
            "control-injection",
            "traversal",
            "alias",
            "resource-prefix",
            "resource-link",
            "ancestor-link",
            "missing-executable",
            "not-executable",
            "not-elf",
            "wrong-machine",
            "executable-link",
            "directory",
            "file",
            "link",
        ] {
            let root = tempfile::tempdir().unwrap();
            let (record, mut values) = fixture(root.path());
            let output = root.path().join("finished");
            match case {
                "target" => values["target"] = json!("x86_64-unknown-linux-musl"),
                "scope" => values["install_scope"] = json!("user"),
                "version" => values["application_version"] = json!("01.2.3"),
                "revision" => values["installer_revision"] = json!(0),
                "identifier" => values["application_id"] = json!("Needs_Normalization"),
                "unknown" => values["other"] = json!(true),
                "missing" => {
                    values.as_object_mut().unwrap().remove("maintainer");
                }
                "dependency-injection" => values["dependencies"][0]["minimum_version"] = json!("2.34), injected"),
                "dependency-duplicate" => values["dependencies"][1] = values["dependencies"][0].clone(),
                "dependency-floor" => values["dependencies"][0]["minimum_version"] = json!("0.1"),
                "control-injection" => values["description"] = json!("description\nDepends: injected"),
                "traversal" => values["resources"][0]["destination"] = json!("../outside"),
                "alias" => values["resources"][0]["destination"] = json!("text/./item"),
                "resource-prefix" => {
                    values["resources"][0]["destination"] = json!("text");
                    values["resources"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!({"source":root.path().join("resource.txt"),"destination":"text/item"}));
                }
                "resource-link" => {
                    std::os::unix::fs::symlink("resource.txt", root.path().join("resource-link")).unwrap();
                    values["resources"][0]["source"] = json!(root.path().join("resource-link"));
                }
                "ancestor-link" => {
                    std::os::unix::fs::symlink(".", root.path().join("alias")).unwrap();
                    values["resources"][0]["source"] = json!(root.path().join("alias/resource.txt"));
                }
                "missing-executable" => values["executable"] = json!(root.path().join("absent")),
                "not-executable" | "not-elf" | "wrong-machine" => {
                    let path = root.path().join("invalid");
                    let bytes = if case == "wrong-machine" {
                        let mut b = fs::read(values["executable"].as_str().unwrap()).unwrap();
                        assert_eq!(&b[..4], b"\x7fELF");
                        b[18] = 183;
                        b[19] = 0;
                        b
                    } else {
                        b"not an executable".to_vec()
                    };
                    fs::write(&path, bytes).unwrap();
                    fs::set_permissions(&path, fs::Permissions::from_mode(if case == "not-executable" { 0o644 } else { 0o755 })).unwrap();
                    values["executable"] = json!(path);
                }
                "executable-link" => {
                    std::os::unix::fs::symlink(values["executable"].as_str().unwrap(), root.path().join("exe-link")).unwrap();
                    values["executable"] = json!(root.path().join("exe-link"));
                }
                "directory" => {
                    fs::create_dir(&output).unwrap();
                    fs::write(output.join("foreign"), b"keep").unwrap();
                }
                "file" => fs::write(&output, b"keep").unwrap(),
                "link" => std::os::unix::fs::symlink("missing", &output).unwrap(),
                _ => {}
            }
            let mut bytes = serde_json::to_vec(&values).unwrap();
            if case == "duplicate" {
                bytes = [b"{\"installer_revision\":7,".as_slice(), &bytes[1..]].concat();
            }
            fs::write(&record, &bytes).unwrap();
            let error = package(PackageOptions {
                record: record.clone(),
                output: output.clone(),
            })
            .unwrap_err();
            assert_ne!(error.kind, ErrorKind::Cleanup, "{case}: {error}");
            match case {
                "directory" => assert_eq!(fs::read(output.join("foreign")).unwrap(), b"keep"),
                "file" => assert_eq!(fs::read(&output).unwrap(), b"keep"),
                "link" => assert_eq!(fs::read_link(&output).unwrap(), Path::new("missing")),
                _ => assert!(!output.exists(), "{case}"),
            }
            assert_eq!(fs::read(&record).unwrap(), bytes);
            assert_eq!(fs::read(root.path().join("resource.txt")).unwrap(), b"explicit Debian application resource\n");
            assert!(
                !fs::read_dir(root.path())
                    .unwrap()
                    .any(|entry| entry.unwrap().file_name().to_string_lossy().starts_with(".halcyon-package-")),
                "{case}"
            );
            println!("Refused {case}: {error}");
        }
    }
}
