//! Native construction and read-only inspection of a macOS development package.
//! Input custody and exclusive publication belong to the common package owner.

use super::{Entry, FileStamp, Tree};
use crate::native::{Directory, Identity};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::{self, File, OpenOptions},
    io,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Component, Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const SCOPE: &str = "local-system";
const TARGET: &str = "aarch64-apple-darwin";
const FORMAT: &str = "macos-pkg";

pub(super) fn prerequisites() -> Result<()> {
    for tool in [
        "pkgbuild",
        "productbuild",
        "pkgutil",
        "plutil",
        "lipo",
        "otool",
        "vtool",
        "xmllint",
        "shasum",
        "codesign",
    ] {
        let command = native(tool);
        let path = Path::new(command.get_program());
        if !fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) {
            return Err(format!("required native program {} is unavailable; no installation attempted", path.display()).into());
        }
    }
    Ok(())
}

pub(super) struct MacosBuild {
    pub application_id:      String,
    pub application_version: String,
    pub installer_revision:  u64,
    pub display_name:        String,
    pub install_basename:    String,
    pub entry_name:          String,
    pub target:              String,
    pub install_scope:       String,
    pub executable:          PathBuf,
    pub resources:           Vec<(PathBuf, PathBuf)>,
}
pub(super) struct Built {
    pub output:              PathBuf,
    pub descriptor:          Vec<u8>,
    pub descriptor_identity: Identity,
    pub ownership:           Tree,
}

fn one_name(value: &str, name: &str) -> Result<()> {
    if value.is_empty() || matches!(value, "." | "..") || value.chars().any(|c| matches!(c, '/' | '\\' | ':') || c.is_control()) {
        return Err(format!("{name} does not name one bundle path component").into());
    }
    Ok(())
}

fn numeric_version(value: &str) -> bool {
    let segments = value.split('.');
    segments.clone().count() == 3
        && segments
            .into_iter()
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (!s.starts_with('0') || s == "0"))
}

pub(super) fn check_inputs(build: &MacosBuild) -> Result<()> {
    if !cfg!(all(target_os = "macos", target_arch = "aarch64")) || build.target != TARGET || build.install_scope != SCOPE {
        return Err("only the Apple Silicon macOS local-system adapter is admitted".into());
    }
    if build
        .application_id
        .split('.')
        .any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
    {
        return Err("invalid bundle identifier".into());
    }
    if !numeric_version(&build.application_version) || build.installer_revision == 0 {
        return Err("invalid application version or installer revision".into());
    }
    one_name(&build.install_basename, "install_basename")?;
    one_name(&build.entry_name, "entry_name")?;
    if build.display_name.is_empty() || build.display_name.contains(char::is_control) {
        return Err("invalid application display name".into());
    }
    let mut destinations = BTreeSet::new();
    for (source, destination) in &build.resources {
        if !source.is_absolute()
            || destination.as_os_str().is_empty()
            || !destination.components().all(|p| matches!(p, Component::Normal(_)))
            || !destinations.insert(destination)
        {
            return Err(format!("invalid or duplicate bundle resource destination {}", destination.display()).into());
        }
    }
    if !build.executable.is_absolute() {
        return Err("the recorded executable path must be absolute".into());
    }
    Ok(())
}

fn run(cmd: &mut Command) -> Result<String> {
    let response = cmd.output()?;
    if !response.status.success() {
        return Err(format!("{} failed ({})\n{}", cmd.get_program().to_string_lossy(), response.status, String::from_utf8_lossy(&response.stderr)).into());
    }
    Ok(String::from_utf8(response.stdout)?)
}

fn native(tool: &str) -> Command {
    let directory = if matches!(tool, "pkgutil") { "/usr/sbin" } else { "/usr/bin" };
    Command::new(Path::new(directory).join(tool))
}

fn copy_new(input: &Path, output: &Path, permissions: u32, expected: &FileStamp) -> Result<FileStamp> {
    let mut source = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(input)?;
    let metadata = source.metadata()?;
    if !metadata.is_file() || Identity::of(&metadata) != expected.identity || metadata.len() != expected.length {
        return Err(format!("{} is not an ordinary input file", input.display()).into());
    }
    let mut dest = OpenOptions::new().create_new(true).write(true).mode(permissions).open(output)?;
    io::copy(&mut source, &mut dest)?;
    dest.set_permissions(fs::Permissions::from_mode(permissions))?;
    dest.sync_all()?;
    let metadata = dest.metadata()?;
    Ok(FileStamp {
        identity: Identity::of(&metadata),
        length:   metadata.len(),
        sha256:   expected.sha256.clone(),
    })
}

pub(super) fn sha(path: &Path) -> Result<String> {
    let text = run(native("shasum").args(["-a", "256"]).arg(path))?;
    let sum = text.split_whitespace().next().unwrap_or_default();
    if sum.len() != 64 || !sum.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err("invalid SHA-256 from the platform tool".into());
    }
    Ok(sum.into())
}

fn xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<Identity> {
    use std::io::Write;
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o644)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(Identity::of(&file.metadata()?))
}

fn plist(work: &Path, output: &Path, value: Value) -> Result<FileStamp> {
    let input = work.join("plist-in.json");
    let bytes = serde_json::to_vec(&value)?;
    let identity = write_new(&input, &bytes)?;
    let xml = run(native("plutil").args(["-convert", "xml1", "-o", "-"]).arg(&input))?;
    let output_identity = write_new(output, xml.as_bytes())?;
    if Identity::of(&fs::symlink_metadata(&input)?) != identity || fs::read(&input)? != bytes {
        return Err("temporary plist input changed; retained".into());
    }
    fs::remove_file(input)?;
    Ok(FileStamp {
        identity: output_identity,
        length:   xml.len() as u64,
        sha256:   super::digest_bytes(xml.as_bytes())?,
    })
}

pub(super) fn verify_macos_executable(path: &Path) -> Result<()> {
    let info = run(native("lipo").arg("-info").arg(path))?;
    let arch = run(native("lipo").arg("-archs").arg(path))?;
    let header = run(native("otool").arg("-hv").arg(path))?;
    let build = run(native("vtool").arg("-show-build").arg(path))?;
    let platforms: Vec<_> = build.lines().filter_map(|line| line.trim().strip_prefix("platform ")).collect();
    if !info.starts_with("Non-fat file: ") || arch.trim() != "arm64" || !header.split_whitespace().any(|s| s == "EXECUTE") || platforms != ["MACOS"] {
        return Err("the recorded input is not a thin macOS arm64 executable".into());
    }
    Ok(())
}

fn xpath(path: &Path, expression: &str) -> Result<String> {
    Ok(run(native("xmllint").args(["--nonet", "--xpath", expression]).arg(path))?
        .trim_end_matches(['\r', '\n'])
        .to_owned())
}

pub(super) fn stage_development(build: &MacosBuild, directory: &Directory, expected: &BTreeMap<PathBuf, FileStamp>) -> Result<Built> {
    check_inputs(build)?;
    let stage = &directory.path;
    let mut ownership = Tree::capture(directory, &[PathBuf::new()].into_iter().collect())?;
    let all_paths = work_paths(build);
    let payload = stage.join("payload");
    let app_basename = format!("{}.app", build.install_basename);
    let contents = payload.join(&app_basename).join("Contents");
    let executable = contents.join("MacOS").join(&build.entry_name);
    let resource_root = contents.join("Resources");
    let component_dir = stage.join("components");
    let output = stage.join("output");
    fs::create_dir(&payload)?;
    fs::create_dir(&component_dir)?;
    fs::create_dir(&output)?;
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::create_dir(&resource_root)?;
    for (_, path) in &build.resources {
        fs::create_dir_all(resource_root.join(path).parent().unwrap())?;
    }
    let payload_paths: BTreeSet<_> = all_paths
        .iter()
        .filter(|p| p.as_os_str().is_empty() || p.as_path() == Path::new("components") || p.as_path() == Path::new("output") || p.starts_with("payload"))
        .cloned()
        .collect();
    let payload_files: BTreeSet<_> = std::iter::once(contents.join("Info.plist"))
        .chain(std::iter::once(executable.clone()))
        .chain(build.resources.iter().map(|(_, p)| resource_root.join(p)))
        .map(|p| p.strip_prefix(stage).unwrap().to_path_buf())
        .collect();
    ownership.extend(directory, &payload_paths.difference(&payload_files).cloned().collect())?;

    let mut created = BTreeMap::new();
    created.insert(executable.clone(), copy_new(&build.executable, &executable, 0o755, expected.get(&build.executable).ok_or("executable admission absent")?)?);
    verify_macos_executable(&executable)?;
    let executable_digest = sha(&executable)?;
    if expected.get(&build.executable).map(|s| &s.sha256) != Some(&executable_digest) {
        return Err("staged executable differs from the admitted input".into());
    }
    let mut resource_digests = Vec::new();
    for (source, path) in &build.resources {
        let destination = resource_root.join(path);
        created.insert(destination.clone(), copy_new(source, &destination, 0o644, expected.get(source).ok_or("resource admission absent")?)?);
        let digest = sha(&destination)?;
        if expected.get(source).map(|s| &s.sha256) != Some(&digest) {
            return Err("staged resource differs from the admitted input".into());
        }
        resource_digests.push((path, digest));
    }
    created.extend(stage_bundle(build, stage, &contents, &app_basename)?);
    let mut bound_paths = payload_paths;
    bound_paths.insert("component.plist".into());
    ownership.extend(directory, &bound_paths)?;
    for (path, expected) in &created {
        match ownership.0.get(path.strip_prefix(stage)?) {
            Some(Entry::File(stamp)) if stamp == expected => {}
            _ => return Err("a created payload or plist identity or bytes changed; retained".into()),
        }
    }

    let receipt_id = format!("{}.installer", build.application_id);
    let revision = build.installer_revision.to_string();
    run(native("pkgbuild")
        .arg("--root")
        .arg(&payload)
        .arg("--component-plist")
        .arg(stage.join("component.plist"))
        .arg("--identifier")
        .arg(&receipt_id)
        .arg("--version")
        .arg(&revision)
        .args(["--install-location", "/Applications"])
        .arg(component_dir.join("payload.pkg")))?;
    bound_paths.insert("components/payload.pkg".into());
    ownership.extend(directory, &bound_paths)?;
    let distribution = stage.join("Distribution");
    let title = xml(&build.display_name);
    let spec = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
  <title>{title}</title>
  <options customize="never" require-scripts="false" hostArchitectures="arm64"/>
  <domains enable_anywhere="false" enable_currentUserHome="false" enable_localSystem="true"/>
  <choices-outline><line choice="app"/></choices-outline>
  <choice id="app" visible="false"><pkg-ref id="{receipt_id}"/></choice>
  <pkg-ref id="{receipt_id}" version="{revision}">payload.pkg</pkg-ref>
</installer-gui-script>"#
    );
    let distribution_identity = write_new(&distribution, spec.as_bytes())?;
    bound_paths.insert("Distribution".into());
    ownership.extend(directory, &bound_paths)?;
    match ownership.0.get(Path::new("Distribution")) {
        Some(Entry::File(stamp))
            if stamp.identity == distribution_identity && stamp.length == spec.len() as u64 && stamp.sha256 == super::digest_bytes(spec.as_bytes())? => {}
        _ => return Err("created distribution identity changed; retained".into()),
    }
    let filename = format!("{}-{}-r{}-arm64-development.pkg", build.application_id, build.application_version, revision);
    let archive = output.join(&filename);
    run(native("productbuild")
        .arg("--distribution")
        .arg(distribution)
        .arg("--package-path")
        .arg(&component_dir)
        .arg(&archive))?;
    bound_paths.insert(PathBuf::from("output").join(&filename));
    ownership.extend(directory, &bound_paths)?;

    run(native("pkgutil").arg("--expand-full").arg(&archive).arg(stage.join("expanded")))?;
    bound_paths.extend(all_paths.iter().filter(|p| p.starts_with("expanded")).cloned());
    ownership.extend(directory, &bound_paths)?;
    let installed = inspect_archive(build, stage, &app_basename, &receipt_id, &revision)?;
    if sha(&installed.join("MacOS").join(&build.entry_name))? != executable_digest || sha(&build.executable)? != executable_digest {
        return Err("the expanded executable or the source differs from the checked staged executable".into());
    }
    for (path, expected) in resource_digests {
        if sha(&installed.join("Resources").join(path))? != expected {
            return Err(format!("archive resource differs from recorded input {}", path.display()).into());
        }
    }
    let package_signature = native("pkgutil").arg("--check-signature").arg(&archive).output()?;
    let package_status = format!("{}{}", String::from_utf8_lossy(&package_signature.stdout), String::from_utf8_lossy(&package_signature.stderr));
    if package_signature.status.success() || !package_status.to_ascii_lowercase().contains("no signature") {
        return Err("could not establish unsigned development package status".into());
    }
    let bundle_signature = native("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(payload.join(&app_basename))
        .output()?;
    let now = run(Command::new("/bin/date").args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]))?.trim().to_owned();
    let descriptor = json!({
        "schema_version":1,
        "application_id":build.application_id,
        "application_version":build.application_version,
        "installer_revision":build.installer_revision,
        "bundle_id":build.application_id,
        "receipt_id":receipt_id,
        "install_basename":build.install_basename,
        "entry_name":build.entry_name,
        "target":TARGET,
        "format":FORMAT,
        "install_scope":SCOPE,
        "archive_filename":filename,
        "archive_length":archive.metadata()?.len(),
        "archive_sha256":sha(&archive)?,
        "checks":[
            {"check":"package structure","result":"verified","at":now},
            {"check":"executable architecture","result":"verified macOS arm64","at":now},
            {"check":"final artifact contents","result":"matched recorded executable and resources","at":now},
            {"check":"package signing","result":"unsigned development package","exit_code":package_signature.status.code(),"at":now},
            {"check":"bundle signing","result":if bundle_signature.status.success(){"local verification passed; no release attestation"}else{"local verification failed; development only"},"exit_code":bundle_signature.status.code(),"at":now}
        ]
    });
    let mut json = serde_json::to_vec_pretty(&descriptor)?;
    json.push(b'\n');
    let descriptor_identity = write_new(&output.join("artifact.json"), &json)?;
    File::open(archive)?.sync_all()?;
    ownership.extend(directory, &all_paths)?;
    Ok(Built {
        output,
        descriptor: json,
        descriptor_identity,
        ownership,
    })
}

fn stage_bundle(build: &MacosBuild, stage: &Path, contents: &Path, app_basename: &str) -> Result<BTreeMap<PathBuf, FileStamp>> {
    let info_path = contents.join("Info.plist");
    let info_identity = plist(
        stage,
        &info_path,
        json!({
            "CFBundlePackageType":"APPL",
            "CFBundleName":build.display_name,
            "CFBundleDisplayName":build.display_name,
            "CFBundleExecutable":build.entry_name,
            "CFBundleIdentifier":build.application_id,
            "CFBundleShortVersionString":build.application_version,
            "CFBundleVersion":build.installer_revision.to_string()
        }),
    )?;
    let component_path = stage.join("component.plist");
    let component_identity = plist(
        stage,
        &component_path,
        json!([{
            "RootRelativeBundlePath":app_basename,
            "BundleHasStrictIdentifier":true,
            "BundleIsRelocatable":false,
            "BundleIsVersionChecked":true,
            "BundleOverwriteAction":"upgrade"
        }]),
    )?;
    Ok([(info_path, info_identity), (component_path, component_identity)].into_iter().collect())
}

pub(super) fn inspect_archive(build: &MacosBuild, stage: &Path, app_basename: &str, receipt: &str, revision: &str) -> Result<PathBuf> {
    let expanded = stage.join("expanded");
    let dist = expanded.join("Distribution");
    let package = expanded.join("payload.pkg");
    let info = package.join("PackageInfo");
    for (file, expression, expected) in [
        (&dist, "string(/installer-gui-script/options/@hostArchitectures)", "arm64"),
        (&dist, "string(/installer-gui-script/domains/@enable_localSystem)", "true"),
        (&dist, "string(/installer-gui-script/domains/@enable_currentUserHome)", "false"),
        (&dist, "string(/installer-gui-script/domains/@enable_anywhere)", "false"),
        (&info, "string(/pkg-info/@identifier)", receipt),
        (&info, "string(/pkg-info/@version)", revision),
        (&info, "string(/pkg-info/@install-location)", "/Applications"),
        (&info, "string(/pkg-info/@relocatable)", "false"),
        (&info, "string(/pkg-info/strict-identifier/bundle/@id)", &build.application_id),
        (&info, "string(/pkg-info/bundle-version/bundle/@id)", &build.application_id),
        (&info, "string(/pkg-info/upgrade-bundle/bundle/@id)", &build.application_id),
        (&info, "string(count(/pkg-info/relocate/*))", "0"),
        (&info, "string(count(/pkg-info/scripts/*))", "0"),
    ] {
        if xpath(file, expression)? != expected {
            return Err(format!("archive policy mismatch for {expression}").into());
        }
    }
    let contents = package.join("Payload").join(app_basename).join("Contents");
    let info_plist = contents.join("Info.plist");
    let raw = run(native("plutil").args(["-convert", "json", "-o", "-"]).arg(&info_plist))?;
    let parsed: Value = serde_json::from_str(&raw)?;
    if parsed["CFBundlePackageType"] != "APPL"
        || parsed["CFBundleName"] != build.display_name
        || parsed["CFBundleDisplayName"] != build.display_name
        || parsed["CFBundleIdentifier"] != build.application_id
        || parsed["CFBundleShortVersionString"] != build.application_version
        || parsed["CFBundleVersion"] != revision
        || parsed["CFBundleExecutable"] != build.entry_name
    {
        return Err("archive bundle identity or version differs from the request".into());
    }
    Ok(contents)
}

// Closed inventory of the native adapter's validated work, including empty resource roles.
pub(super) fn work_paths(build: &MacosBuild) -> BTreeSet<PathBuf> {
    let app = format!("{}.app", build.install_basename);
    let archive = format!("{}-{}-r{}-arm64-development.pkg", build.application_id, build.application_version, build.installer_revision);
    let mut paths: BTreeSet<PathBuf> = [
        "component.plist",
        "Distribution",
        "components/payload.pkg",
        "expanded/Distribution",
        "expanded/payload.pkg/Bom",
        "expanded/payload.pkg/PackageInfo",
        "output/artifact.json",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    paths.insert(PathBuf::from("output").join(archive));
    for prefix in [PathBuf::from("payload"), PathBuf::from("expanded/payload.pkg/Payload")] {
        let contents = prefix.join(&app).join("Contents");
        paths.insert(contents.join("Info.plist"));
        paths.insert(contents.join("MacOS").join(&build.entry_name));
        paths.insert(contents.join("Resources"));
        for (_, relative) in &build.resources {
            paths.insert(contents.join("Resources").join(relative));
        }
    }
    let files: Vec<_> = paths.iter().cloned().collect();
    for file in files {
        for parent in file.ancestors().skip(1) {
            paths.insert(parent.into());
        }
    }
    paths.insert(PathBuf::new());
    paths
}
