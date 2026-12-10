//! Debian development artifacts from an existing GNU ELF, never execution or installation.
//! The common package owner retains input custody and publishes the completed directory.

use super::{AdapterResult as Result, Built, Entry, FileStamp, Resource, Tree, copy_new, digest_bytes, sha, write_new};
use crate::native::{Directory, Identity};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File, OpenOptions},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
    process::Command,
};

const TARGET: &str = "x86_64-unknown-linux-gnu";
const SCOPE: &str = "local-system";

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Dependency {
    package:         String,
    minimum_version: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    application_id:      String,
    display_name:        String,
    application_version: String,
    installer_revision:  u64,
    target:              String,
    install_scope:       String,
    executable:          PathBuf,
    maintainer:          String,
    description:         String,
    dependencies:        Vec<Dependency>,
    resources:           Vec<Resource>,
}

pub(super) struct DebianBuild {
    application_id:      String,
    display_name:        String,
    application_version: String,
    installer_revision:  u64,
    maintainer:          String,
    description:         String,
    pub executable:      PathBuf,
    pub dependencies:    Vec<Dependency>,
    pub resources:       Vec<(PathBuf, PathBuf)>,
}
impl DebianBuild {
    pub(super) fn parse(text: &str) -> Result<Self> {
        let record: Record = serde_json::from_str(text)?;
        if record.target != TARGET || record.install_scope != SCOPE {
            return Err("requires the selected GNU amd64 local-system profile".into());
        }
        let build = Self {
            application_id:      record.application_id,
            display_name:        record.display_name,
            application_version: record.application_version,
            installer_revision:  record.installer_revision,
            executable:          record.executable,
            maintainer:          record.maintainer,
            description:         record.description,
            dependencies:        record.dependencies,
            resources:           record.resources.into_iter().map(|r| (r.source, r.destination)).collect(),
        };
        check_inputs(&build)?;
        Ok(build)
    }
    fn version(&self) -> String {
        format!("{}-{}", self.application_version, self.installer_revision)
    }
    fn filename(&self) -> String {
        format!("{}_{}_amd64.deb", self.application_id, self.version())
    }
    fn dependencies_text(&self) -> String {
        self.dependencies
            .iter()
            .map(|d| match &d.minimum_version {
                Some(version) => format!("{} (>= {version})", d.package),
                None => d.package.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
    fn control(&self) -> String {
        let depends = if self.dependencies.is_empty() {
            String::new()
        } else {
            format!("Depends: {}\n", self.dependencies_text())
        };
        format!(
            "Package: {}\nVersion: {}\nArchitecture: amd64\n{depends}Maintainer: {}\nDescription: {}\n",
            self.application_id,
            self.version(),
            self.maintainer,
            self.description
        )
    }
    fn desktop(&self) -> String {
        let name = self.display_name.replace('\\', "\\\\");
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec=/usr/bin/{}\nTerminal=false\nCategories=Utility;\n", self.application_id)
    }
    fn executable_path(&self) -> PathBuf {
        Path::new("usr/bin").join(&self.application_id)
    }
    fn desktop_path(&self) -> PathBuf {
        Path::new("usr/share/applications").join(format!("{}.desktop", self.application_id))
    }
    fn resource_path(&self, relative: &Path) -> PathBuf {
        Path::new("usr/share").join(&self.application_id).join(relative)
    }
}

fn package_identifier(value: &str) -> bool {
    value.len() >= 2
        && value.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'+' | b'.' | b'-'))
}
fn numeric_version(value: &str) -> bool {
    value.split('.').count() == 3
        && value
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) && (!part.starts_with('0') || part == "0"))
}
fn dependency_version(value: &str) -> bool {
    value.bytes().next().is_some_and(|b| b.is_ascii_digit())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-' | b'~' | b':'))
}
fn single_line(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.contains(char::is_control)
}

pub(super) fn check_inputs(build: &DebianBuild) -> Result<()> {
    if !package_identifier(&build.application_id) || !numeric_version(&build.application_version) || build.installer_revision == 0 {
        return Err("unrepresentable Debian package identity or canonical application version/revision".into());
    }
    if !single_line(&build.display_name) || !single_line(&build.maintainer) || !single_line(&build.description) {
        return Err("display name, maintainer and description must be explicit nonempty single-line values without surrounding whitespace".into());
    }
    if !build.executable.is_absolute() {
        return Err("the recorded executable path must be absolute".into());
    }
    let mut dependencies = BTreeSet::new();
    for dependency in &build.dependencies {
        if !package_identifier(&dependency.package)
            || !dependencies.insert(&dependency.package)
            || dependency.minimum_version.as_ref().is_some_and(|v| !dependency_version(v))
        {
            return Err("invalid or duplicate typed Debian dependency".into());
        }
    }
    for (source, relative) in &build.resources {
        let raw = relative.to_str().ok_or("resource destination must be UTF-8")?;
        let destination = build.resource_path(relative);
        let desktop = build.desktop_path();
        if !source.is_absolute()
            || raw.is_empty()
            || raw.split('/').any(|p| p.is_empty() || matches!(p, "." | ".."))
            || !relative.components().all(|c| matches!(c, Component::Normal(_)))
            || destination.starts_with(&desktop)
            || desktop.starts_with(&destination)
        {
            return Err("resource must have an absolute source and a confined relative destination without a launcher collision".into());
        }
    }
    Ok(())
}

pub(super) fn prerequisites() -> Result<()> {
    if !cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        return Err("requires the native Debian 13 amd64 package host".into());
    }
    let release = fs::read_to_string("/etc/os-release")?;
    let fields: BTreeMap<_, _> = release
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key, value.trim_matches('"')))
        .collect();
    if fields.get("ID") != Some(&"debian") || fields.get("VERSION_ID") != Some(&"13") {
        return Err("requires Debian 13; no fallback to another Linux distribution".into());
    }
    for tool in ["readelf", "dpkg-deb", "dpkg", "sha256sum"] {
        let path = Path::new("/usr/bin").join(tool);
        if !fs::metadata(&path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) {
            return Err(format!("required native program {} is unavailable; no installation attempted", path.display()).into());
        }
    }
    Ok(())
}
fn command(program: &str) -> Command {
    let mut command = Command::new(Path::new("/usr/bin").join(program));
    command.env("LC_ALL", "C");
    command
}
fn invoke(command: &mut Command) -> Result<String> {
    let response = command.output()?;
    if !response.status.success() {
        return Err(format!("{} exited {}: {}", command.get_program().to_string_lossy(), response.status, String::from_utf8_lossy(&response.stderr)).into());
    }
    Ok(String::from_utf8(response.stdout)?)
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Elf {
    needed:            Vec<String>,
    required_versions: Vec<String>,
}
pub(super) fn inspect_executable(path: &Path, dependencies: &[Dependency]) -> Result<Elf> {
    let header = invoke(command("readelf").args(["--wide", "--file-header"]).arg(path))?;
    let programs = invoke(command("readelf").args(["--wide", "--program-headers"]).arg(path))?;
    if !header.contains("Class:                             ELF64")
        || !header.contains("Data:                              2's complement, little endian")
        || !header.contains("Machine:                           Advanced Micro Devices X86-64")
        || !header.lines().any(|line| {
            line.trim_start()
                .strip_prefix("Type:")
                .is_some_and(|s| matches!(s.split_whitespace().next(), Some("DYN" | "EXEC")))
        })
        || programs
            .lines()
            .filter(|l| l.contains("Requesting program interpreter:"))
            .map(str::trim)
            .collect::<Vec<_>>()
            != ["[Requesting program interpreter: /lib64/ld-linux-x86-64.so.2]"]
    {
        return Err("not a thin ELF64 little-endian amd64 GNU dynamic executable".into());
    }
    let dynamic = invoke(command("readelf").args(["--wide", "--dynamic"]).arg(path))?;
    let versions = invoke(command("readelf").args(["--wide", "--version-info"]).arg(path))?;
    let needed: Vec<_> = dynamic
        .lines()
        .filter(|l| l.contains("(NEEDED)"))
        .map(|line| {
            line.split_once('[')
                .and_then(|(_, tail)| tail.strip_suffix(']'))
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .ok_or_else(|| "invalid readelf NEEDED entry".into())
        })
        .collect::<Result<_>>()?;
    if needed.is_empty() {
        return Err("GNU executable has no inspectable direct runtime dependencies".into());
    }
    let required_versions: Vec<_> = versions
        .lines()
        .filter_map(|line| {
            line.split_once("Name: ")
                .and_then(|(_, tail)| tail.split_whitespace().next())
                .map(str::to_owned)
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    for dependency in dependencies {
        if let Some(minimum) = &dependency.minimum_version {
            invoke(command("dpkg").arg("--validate-version").arg(minimum))?;
            // A declared libc floor must cover the actual symbol floor. Other package
            // dependencies remain the author's explicit inputs, never host guesses.
            if dependency.package == "libc6" {
                for version in required_versions.iter().filter_map(|v| v.strip_prefix("GLIBC_")) {
                    invoke(command("dpkg").args(["--compare-versions", minimum, "ge", version]))?;
                }
            }
        }
    }
    Ok(Elf { needed, required_versions })
}

pub(super) fn descriptor_identity(build: &DebianBuild) -> (Value, usize) {
    (
        json!({"schema_version":1,"application_id":build.application_id,"application_version":build.application_version,"installer_revision":build.installer_revision,
        "target":TARGET,"format":"deb","install_scope":SCOPE,"package_identifier":build.application_id,"debian_version":build.version(),
        "archive_filename":build.filename(),"declared_dependencies":build.dependencies,"developer_only":true}),
        17,
    )
}

fn payload_files(build: &DebianBuild) -> BTreeSet<PathBuf> {
    [PathBuf::from("DEBIAN/control"), build.executable_path(), build.desktop_path()]
        .into_iter()
        .chain(build.resources.iter().map(|(_, p)| build.resource_path(p)))
        .collect()
}
fn with_parents(mut paths: BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
    for path in paths.clone() {
        paths.extend(path.ancestors().skip(1).map(Path::to_path_buf));
    }
    paths.insert(PathBuf::new());
    paths
}
fn verify_created(directory: &Directory, ownership: &mut Tree, allowed: &BTreeSet<PathBuf>, created: &BTreeMap<PathBuf, FileStamp>) -> Result<()> {
    ownership.extend(directory, allowed)?;
    for (relative, expected) in created {
        match ownership.0.get(relative) {
            Some(Entry::File(actual)) if actual == expected => {}
            _ => return Err("created payload identity or bytes changed; retained".into()),
        }
    }
    Ok(())
}
fn write_payload(path: &Path, bytes: &[u8]) -> Result<FileStamp> {
    let identity = write_new(path, bytes)?;
    let file = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
    if Identity::of(&file.metadata()?) != identity {
        return Err("created control identity changed; retained".into());
    }
    file.set_permissions(fs::Permissions::from_mode(0o644))?;
    file.sync_all()?;
    Ok(FileStamp {
        identity: Identity::of(&file.metadata()?),
        length:   bytes.len() as u64,
        sha256:   digest_bytes(bytes)?,
    })
}

pub(super) fn stage_development(build: &DebianBuild, directory: &Directory, expected: &BTreeMap<PathBuf, FileStamp>) -> Result<Built> {
    check_inputs(build)?;
    let stage = &directory.path;
    let payload = stage.join("payload");
    let output = stage.join("output");
    let files = payload_files(build);
    let directories: BTreeSet<_> = with_parents(files.clone()).difference(&files).cloned().collect();
    let mut ownership = Tree::capture(directory, &[PathBuf::new()].into_iter().collect())?;
    let mut dirs: Vec<_> = std::iter::once(PathBuf::from("output"))
        .chain(directories.iter().map(|p| Path::new("payload").join(p)))
        .collect();
    dirs.sort_by_key(|p| p.components().count());
    for relative in &dirs {
        let path = stage.join(relative);
        fs::DirBuilder::new().mode(0o755).create(&path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    }
    let mut allowed: BTreeSet<_> = dirs.into_iter().chain(std::iter::once(PathBuf::new())).collect();
    ownership.extend(directory, &allowed)?;
    let mut created = BTreeMap::new();
    let executable = payload.join(build.executable_path());
    created.insert(
        Path::new("payload").join(build.executable_path()),
        copy_new(&build.executable, &executable, 0o755, expected.get(&build.executable).ok_or("executable admission absent")?)?,
    );
    let elf = inspect_executable(&executable, &build.dependencies)?;
    for (source, relative) in &build.resources {
        created.insert(
            Path::new("payload").join(build.resource_path(relative)),
            copy_new(source, &payload.join(build.resource_path(relative)), 0o644, expected.get(source).ok_or("resource admission absent")?)?,
        );
    }
    for (relative, bytes) in [(PathBuf::from("DEBIAN/control"), build.control()), (build.desktop_path(), build.desktop())] {
        created.insert(Path::new("payload").join(&relative), write_payload(&payload.join(&relative), bytes.as_bytes())?);
    }
    allowed.extend(created.keys().cloned());
    verify_created(directory, &mut ownership, &allowed, &created)?;
    let filename = build.filename();
    let archive = output.join(&filename);
    invoke(command("dpkg-deb").args(["--build", "--root-owner-group"]).arg(&payload).arg(&archive))?;
    allowed.insert(Path::new("output").join(&filename));
    ownership.extend(directory, &allowed)?;
    for (field, value) in [
        ("Package", build.application_id.clone()),
        ("Version", build.version()),
        ("Architecture", "amd64".into()),
        ("Maintainer", build.maintainer.clone()),
        ("Description", build.description.clone()),
        ("Depends", build.dependencies_text()),
    ] {
        if invoke(command("dpkg-deb").arg("--field").arg(&archive).arg(field))?.trim_end_matches('\n') != value {
            return Err(format!("unexpected archive {field}").into());
        }
    }
    invoke(command("dpkg-deb").arg("--raw-extract").arg(&archive).arg(stage.join("expanded")))?;
    allowed.extend(with_parents(files.iter().map(|p| Path::new("expanded").join(p)).collect()));
    ownership.extend(directory, &allowed)?;
    for (relative, stamp) in &created {
        let relative = relative.strip_prefix("payload")?;
        let path = stage.join("expanded").join(relative);
        let mode = if relative == build.executable_path() { 0o755 } else { 0o644 };
        if sha(&path)? != stamp.sha256 || fs::symlink_metadata(&path)?.permissions().mode() & 0o7777 != mode {
            return Err(format!("archive bytes or mode differ for {}", relative.display()).into());
        }
    }
    if inspect_executable(&stage.join("expanded").join(build.executable_path()), &build.dependencies)? != elf {
        return Err("archive runtime ABI differs from staged input".into());
    }
    let now = invoke(Command::new("/bin/date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]))?.trim().to_owned();
    let (mut descriptor, _) = descriptor_identity(build);
    let fields = descriptor.as_object_mut().unwrap();
    fields.insert("archive_length".into(), json!(archive.metadata()?.len()));
    fields.insert("archive_sha256".into(), json!(sha(&archive)?));
    fields.insert("elf_needed".into(), json!(elf.needed));
    fields.insert("elf_required_versions".into(), json!(elf.required_versions));
    fields.insert(
        "checks".into(),
        json!([
            {"check":"package structure","result":"exact control and payload inventory; no maintainer scripts","at":now},
            {"check":"executable architecture","result":"ELF64 amd64 GNU interpreter","at":now},
            {"check":"final artifact contents","result":"executable, resources and launcher matched admitted bytes and modes","at":now},
            {"check":"direct runtime ABI","result":"NEEDED and symbol versions inspected; dependencies explicitly declared","at":now},
            {"check":"artifact status","result":"unsigned development artifact; not installed or release-qualified","at":now}
        ]),
    );
    let mut bytes = serde_json::to_vec_pretty(&descriptor)?;
    bytes.push(b'\n');
    let descriptor_stamp = write_payload(&output.join("artifact.json"), &bytes)?;
    let descriptor_identity = descriptor_stamp.identity;
    allowed.insert("output/artifact.json".into());
    ownership.extend(directory, &allowed)?;
    match ownership.0.get(Path::new("output/artifact.json")) {
        Some(Entry::File(stamp)) if stamp.identity == descriptor_identity && stamp.sha256 == digest_bytes(&bytes)? => {}
        _ => return Err("descriptor identity or bytes changed; retained".into()),
    }
    File::open(archive)?.sync_all()?;
    Ok(Built {
        output,
        descriptor: bytes,
        descriptor_identity,
        ownership,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn record() -> Value {
        json!({"application_id":"org.example.app","display_name":"Ordinary App","application_version":"1.2.3","installer_revision":7,"target":TARGET,"install_scope":SCOPE,
            "executable":"/ordinary/app","maintainer":"Fixture <fixture@example.invalid>","description":"An ordinary application","dependencies":[{"package":"libc6","minimum_version":"2.34"},{"package":"zlib1g","minimum_version":null}],"resources":[{"source":"/ordinary/resource","destination":"text/message.txt"}]})
    }
    #[test]
    fn typed_debian_record_keeps_explicit_control_values_and_version() {
        let build = DebianBuild::parse(&record().to_string()).unwrap();
        assert_eq!(build.version(), "1.2.3-7");
        assert_eq!(build.filename(), "org.example.app_1.2.3-7_amd64.deb");
        assert_eq!(build.dependencies_text(), "libc6 (>= 2.34), zlib1g");
        assert!(
            build
                .control()
                .contains("Maintainer: Fixture <fixture@example.invalid>\nDescription: An ordinary application\n")
        );
        let (descriptor, count) = descriptor_identity(&build);
        assert_eq!(descriptor.as_object().unwrap().len() + 5, count);
        assert_eq!(descriptor["package_identifier"], "org.example.app");
        assert_eq!(descriptor["developer_only"], true);
    }
    #[test]
    fn malformed_or_injected_records_are_refused_without_normalization() {
        for (field, value) in [
            ("application_id", json!("Ordinary_App")),
            ("application_version", json!("01.2.3")),
            ("installer_revision", json!(0)),
            ("target", json!("x86_64-unknown-linux-musl")),
            ("install_scope", json!("user")),
            ("maintainer", json!("A\nDepends: injected")),
            ("description", json!("A\rBad: value")),
            ("display_name", json!(" App ")),
            ("resources", json!([{"source":"/resource","destination":"../escape"}])),
            ("dependencies", json!([{"package":"libc6","minimum_version":"2.34), injected"}])),
        ] {
            let mut record = record();
            record[field] = value;
            assert!(DebianBuild::parse(&record.to_string()).is_err(), "{field}");
        }
        let mut missing = record();
        missing.as_object_mut().unwrap().remove("maintainer");
        assert!(DebianBuild::parse(&missing.to_string()).is_err());
        let mut extra = record();
        extra["unexpected"] = json!(true);
        assert!(DebianBuild::parse(&extra.to_string()).is_err());
        let text = record().to_string();
        assert!(DebianBuild::parse(&format!("{{\"installer_revision\":1,{}", &text[1..])).is_err());
        let mut resource = record();
        resource["application_id"] = json!("applications");
        resource["resources"][0]["destination"] = json!("applications.desktop");
        assert!(DebianBuild::parse(&resource.to_string()).is_err());
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn plan(root: &Path) -> super::super::Plan {
        let mut record = record();
        record["executable"] = json!(std::env::current_exe().unwrap());
        record["resources"][0]["source"] = json!(root.join("resource.txt"));
        fs::write(root.join("resource.txt"), b"owned input").unwrap();
        fs::write(root.join("record.json"), record.to_string()).unwrap();
        super::super::Plan::prepare(super::super::PackageOptions {
            record: root.join("record.json"),
            output: root.join("result"),
        })
        .unwrap()
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn linux_shared_owner_refuses_changed_sources_and_retains_changed_handoff() {
        use super::super::Stage;
        use crate::ErrorKind;
        let temp = tempfile::tempdir().unwrap();
        let plan = plan(temp.path());
        let mut stage = Stage::new(&plan).unwrap();
        fs::write(temp.path().join("resource.txt"), b"another writer input").unwrap();
        let refusal = stage.publish().unwrap_err();
        assert_eq!(refusal.kind, ErrorKind::ChangedInput);
        let retained = stage.directory.path.clone();
        assert_eq!(stage.failure(refusal).kind, ErrorKind::ChangedInput);
        assert!(!retained.exists());
        assert!(!plan.destination.exists());
        assert_eq!(fs::read(temp.path().join("resource.txt")).unwrap(), b"another writer input");

        let temp = tempfile::tempdir().unwrap();
        let plan = self::plan(temp.path());
        let mut stage = Stage::new(&plan).unwrap();
        let handoff = stage.directory.create_directory("handoff").unwrap();
        handoff.write_new("sample.deb", b"owned archive").unwrap();
        handoff.write_new("artifact.json", b"owned descriptor").unwrap();
        let allowed = ["", "sample.deb", "artifact.json"].into_iter().map(PathBuf::from).collect();
        let tree = Tree::capture(&handoff, &allowed).unwrap();
        fs::write(handoff.path.join("sample.deb"), b"another writer output").unwrap();
        let retained = stage.directory.path.clone();
        stage.handoff = Some((handoff, tree));
        let refusal = stage.publish().unwrap_err();
        let error = stage.failure(refusal);
        assert_eq!(error.kind, ErrorKind::Cleanup);
        assert!(!plan.destination.exists());
        assert_eq!(fs::read(retained.join("handoff/sample.deb")).unwrap(), b"another writer output");
        println!("Linux custody refusal retains exact changed bytes: {error}");
        let _retained = temp.keep();
    }
}
