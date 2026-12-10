mod debian;
mod macos;

use crate::{
    CreateError as Error, ErrorKind as Kind, Result,
    native::{self, Directory, Identity},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

#[derive(Debug, Clone)]
pub struct PackageOptions {
    pub record: PathBuf,
    pub output: PathBuf,
}
#[derive(Debug)]
pub struct PackagedArtifact {
    pub path:           PathBuf,
    pub archive:        PathBuf,
    pub descriptor:     PathBuf,
    pub archive_length: u64,
    pub archive_sha256: String,
    pub retained_stage: Option<PathBuf>,
    pub cleanup_notice: Option<String>,
}
pub(crate) fn parse(args: &[OsString]) -> Result<PackageOptions> {
    if args.len() != 4 || args[2] != "--output" {
        return Err(Error::new(Kind::Arguments, None, "expected package <build-record.json> --output <new-directory>"));
    }
    Ok(PackageOptions {
        record: args[1].clone().into(),
        output: args[3].clone().into(),
    })
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    executable:          PathBuf,
    target:              String,
    display_name:        String,
    application_id:      String,
    install_basename:    String,
    entry_name:          String,
    application_version: String,
    installer_revision:  u64,
    install_scope:       String,
    resources:           Vec<Resource>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resource {
    source:      PathBuf,
    destination: PathBuf,
}

type AdapterResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;
struct Built {
    output:              PathBuf,
    descriptor:          Vec<u8>,
    descriptor_identity: Identity,
    ownership:           Tree,
}
#[derive(Deserialize)]
struct TargetSelector {
    target: String,
}
enum Build {
    Macos(macos::MacosBuild),
    Debian(debian::DebianBuild),
}
impl Build {
    fn parse(text: &str, path: &Path) -> Result<Self> {
        let target: TargetSelector = serde_json::from_str(text).map_err(|e| error(Kind::Arguments, path, e.to_string()))?;
        match target.target.as_str() {
            "aarch64-apple-darwin" => {
                let record: Record = serde_json::from_str(text).map_err(|e| error(Kind::Arguments, path, e.to_string()))?;
                Ok(Self::Macos(macos::MacosBuild {
                    application_id:      record.application_id,
                    application_version: record.application_version,
                    installer_revision:  record.installer_revision,
                    display_name:        record.display_name,
                    install_basename:    record.install_basename,
                    entry_name:          record.entry_name,
                    target:              record.target,
                    install_scope:       record.install_scope,
                    executable:          record.executable,
                    resources:           record.resources.into_iter().map(|r| (r.source, r.destination)).collect(),
                }))
            }
            "x86_64-unknown-linux-gnu" => debian::DebianBuild::parse(text)
                .map(Self::Debian)
                .map_err(|e| error(Kind::Arguments, path, e.to_string())),
            _ => Err(error(Kind::Arguments, path, "unsupported explicit package target; no fallback")),
        }
    }
    fn admit(&self, path: &Path) -> Result<()> {
        match self {
            Self::Macos(b) => {
                if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                    return Err(error(Kind::Host, path, "requires the native Apple Silicon macOS package host"));
                }
                macos::check_inputs(b).map_err(|e| error(Kind::Arguments, path, e.to_string()))?;
                macos::prerequisites().map_err(|e| error(Kind::Packaging, path, e.to_string()))
            }
            Self::Debian(b) => {
                debian::check_inputs(b).map_err(|e| error(Kind::Arguments, path, e.to_string()))?;
                debian::prerequisites().map_err(|e| error(Kind::Host, path, e.to_string()))
            }
        }
    }
    fn executable(&self) -> &Path {
        match self {
            Self::Macos(b) => &b.executable,
            Self::Debian(b) => &b.executable,
        }
    }
    fn resources(&self) -> &[(PathBuf, PathBuf)] {
        match self {
            Self::Macos(b) => &b.resources,
            Self::Debian(b) => &b.resources,
        }
    }
    fn verify_executable(&self) -> AdapterResult<()> {
        match self {
            Self::Macos(b) => macos::verify_macos_executable(&b.executable),
            Self::Debian(b) => debian::inspect_executable(&b.executable, &b.dependencies).map(|_| ()),
        }
    }
    fn stage(&self, work: &Directory, expected: &BTreeMap<PathBuf, FileStamp>) -> AdapterResult<Built> {
        match self {
            Self::Macos(b) => macos::stage_development(b, work, expected),
            Self::Debian(b) => debian::stage_development(b, work, expected),
        }
    }
    fn descriptor_identity(&self) -> (Value, usize) {
        match self {
            Self::Macos(b) => (
                serde_json::json!({"schema_version":1,"application_id":b.application_id,"application_version":b.application_version,"installer_revision":b.installer_revision,"bundle_id":b.application_id,"receipt_id":format!("{}.installer",b.application_id),"install_basename":b.install_basename,"entry_name":b.entry_name,"target":b.target,"format":"macos-pkg","install_scope":"local-system","archive_filename":format!("{}-{}-r{}-arm64-development.pkg",b.application_id,b.application_version,b.installer_revision)}),
                15,
            ),
            Self::Debian(b) => debian::descriptor_identity(b),
        }
    }
}

fn error(kind: Kind, path: &Path, message: impl Into<String>) -> Error {
    Error::new(kind, Some(path.to_path_buf()), message)
}
pub(crate) fn absolute(path: &Path) -> Result<PathBuf> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_err(|e| error(Kind::Arguments, path, e.to_string()))?.join(path)
    };
    let text = path.to_str().ok_or_else(|| error(Kind::Arguments, &path, "package paths must be UTF-8"))?;
    if !path.is_absolute()
        || text
            .split('/')
            .skip(1)
            .any(|s| s.is_empty() || matches!(s, "." | "..") || s.contains('\\') || s.contains(char::is_control))
    {
        return Err(error(Kind::Arguments, &path, "package paths require exact components without traversal or aliases"));
    }
    Ok(path)
}
pub(crate) fn parent(path: &Path) -> Result<Directory> {
    let p = path.parent().ok_or_else(|| error(Kind::Arguments, path, "path has no parent"))?;
    if p.canonicalize().ok().as_deref() != Some(p) {
        return Err(error(Kind::Destination, p, "parent must exist without symbolic links"));
    }
    Directory::open(p)
}
fn absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(error(Kind::Destination, path, e.to_string())),
        Ok(_) => Err(error(Kind::Destination, path, "package output already exists; no replacement or merge is permitted")),
    }
}
fn digest_output(output: Output) -> Result<String> {
    if !output.status.success() {
        return Err(Error::new(Kind::Packaging, None, "native SHA-256 calculation failed"));
    }
    let text = String::from_utf8(output.stdout).map_err(|e| Error::new(Kind::Packaging, None, e.to_string()))?;
    let digest = text.split_whitespace().next().unwrap_or_default();
    if digest.len() != 64 || !digest.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f')) {
        return Err(Error::new(Kind::Packaging, None, "invalid native SHA-256 result"));
    }
    Ok(digest.into())
}
pub(crate) fn digest_file(file: File) -> Result<String> {
    let output = digest_command()
        .stdin(Stdio::from(file))
        .output()
        .map_err(|e| Error::new(Kind::Packaging, None, e.to_string()))?;
    digest_output(output)
}
pub(crate) fn digest_bytes(bytes: &[u8]) -> Result<String> {
    let mut child = digest_command()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Error::new(Kind::Packaging, None, e.to_string()))?;
    let result = child
        .stdin
        .take()
        .ok_or_else(|| Error::new(Kind::Packaging, None, "SHA-256 stdin unavailable"))?
        .write_all(bytes);
    let output = child.wait_with_output().map_err(|e| Error::new(Kind::Packaging, None, e.to_string()))?;
    result.map_err(|e| Error::new(Kind::Packaging, None, e.to_string()))?;
    digest_output(output)
}
fn digest_command() -> Command {
    if cfg!(target_os = "linux") {
        Command::new("/usr/bin/sha256sum")
    } else {
        let mut command = Command::new("/usr/bin/shasum");
        command.args(["-a", "256"]);
        command
    }
}
fn sha(path: &Path) -> AdapterResult<String> {
    Ok(digest_file(File::open(path)?)?)
}
fn copy_new(input: &Path, output: &Path, permissions: u32, expected: &FileStamp) -> AdapterResult<FileStamp> {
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
fn write_new(path: &Path, bytes: &[u8]) -> AdapterResult<Identity> {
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileStamp {
    pub(crate) identity: Identity,
    pub(crate) length:   u64,
    pub(crate) sha256:   String,
}
impl FileStamp {
    pub(crate) fn read(directory: &Directory, name: &str) -> Result<Self> {
        let (identity, file) = directory
            .open_regular(name)?
            .ok_or_else(|| error(Kind::ChangedInput, &directory.path.join(name), "expected regular file is absent"))?;
        let metadata = file.metadata().map_err(|e| error(Kind::ChangedInput, &directory.path, e.to_string()))?;
        let length = metadata.len();
        let digest = digest_file(file.try_clone().map_err(|e| error(Kind::ChangedInput, &directory.path, e.to_string()))?)?;
        let after = file.metadata().map_err(|e| error(Kind::ChangedInput, &directory.path, e.to_string()))?;
        if Identity::of(&after) != identity || after.len() != length {
            return Err(error(Kind::ChangedInput, &directory.path.join(name), "file changed during hashing"));
        }
        Ok(Self {
            identity,
            length,
            sha256: digest,
        })
    }
}
pub(crate) struct Input {
    pub(crate) path: PathBuf,
    parent:          Directory,
    name:            String,
    stamp:           FileStamp,
}
impl Input {
    fn source(path: &Path) -> Result<Self> {
        let path = absolute(path)?;
        let parent = parent(&path)?;
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let stamp = FileStamp::read(&parent, &name)?;
        Ok(Self { path, parent, name, stamp })
    }
    pub(crate) fn record(path: &Path) -> Result<(Self, Vec<u8>)> {
        let path = absolute(path)?;
        let parent = parent(&path)?;
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        let (identity, mut file) = parent
            .open_regular(&name)?
            .ok_or_else(|| error(Kind::Arguments, &path, "build record is absent"))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| error(Kind::Arguments, &path, e.to_string()))?;
        let stamp = FileStamp {
            identity,
            length: bytes.len() as u64,
            sha256: digest_bytes(&bytes)?,
        };
        let input = Self { path, parent, name, stamp };
        input.revalidate()?;
        Ok((input, bytes))
    }
    pub(crate) fn revalidate(&self) -> Result<()> {
        if !self.parent.unchanged()
            || self.path.parent().unwrap().canonicalize().ok().as_deref() != self.path.parent()
            || FileStamp::read(&self.parent, &self.name)? != self.stamp
        {
            return Err(error(Kind::ChangedInput, &self.path, "bound source identity, mode or bytes changed"));
        }
        Ok(())
    }
}
struct Plan {
    destination:      PathBuf,
    requested_parent: PathBuf,
    parent:           Directory,
    name:             String,
    build:            Build,
    inputs:           Vec<Input>,
    expected:         BTreeMap<PathBuf, FileStamp>,
}
impl Plan {
    fn prepare(options: PackageOptions) -> Result<Self> {
        let destination = absolute(&options.output)?;
        let requested_parent = destination.parent().unwrap().to_path_buf();
        let parent = parent(&destination)?;
        absent(&destination)?;
        let (record_input, bytes) = Input::record(&options.record)?;
        let text = std::str::from_utf8(&bytes).map_err(|e| error(Kind::Arguments, &record_input.path, e.to_string()))?;
        let build = Build::parse(text, &record_input.path)?;
        build.admit(&record_input.path)?;
        let mut destinations = BTreeSet::<PathBuf>::new();
        for (_, path) in build.resources() {
            let raw = path
                .to_str()
                .ok_or_else(|| error(Kind::Arguments, path, "resource destination must be UTF-8"))?;
            if raw
                .split('/')
                .any(|s| s.is_empty() || matches!(s, "." | "..") || s.contains(['\\', ':']) || s.contains(char::is_control))
                || destinations.iter().any(|old| old.starts_with(path) || path.starts_with(old))
            {
                return Err(error(Kind::Arguments, path, "resource destinations collide or escape their exact resource role"));
            }
            destinations.insert(path.clone());
        }
        let mut inputs = vec![record_input, Input::source(build.executable())?];
        if inputs[1].stamp.identity.mode & 0o111 == 0 {
            return Err(error(Kind::Arguments, build.executable(), "recorded input has no executable permission"));
        }
        for (path, _) in build.resources() {
            inputs.push(Input::source(path)?);
        }
        let expected = inputs.iter().skip(1).map(|i| (i.path.clone(), i.stamp.clone())).collect();
        build
            .verify_executable()
            .map_err(|e| error(Kind::Packaging, build.executable(), e.to_string()))?;
        let plan = Self {
            destination,
            name: options
                .output
                .file_name()
                .unwrap()
                .to_str()
                .ok_or_else(|| Error::new(Kind::Arguments, None, "output name must be UTF-8"))?
                .to_owned(),
            requested_parent,
            parent,
            build,
            inputs,
            expected,
        };
        plan.revalidate()?;
        Ok(plan)
    }
    fn sources(&self) -> Result<()> {
        for input in &self.inputs {
            input.revalidate()?;
        }
        Ok(())
    }
    fn revalidate(&self) -> Result<()> {
        if !self.parent_is_current() {
            return Err(error(Kind::ChangedInput, &self.destination, "bound output parent changed"));
        }
        absent(&self.destination)?;
        self.sources()
    }
    fn parent_is_current(&self) -> bool {
        self.parent.unchanged() && self.requested_parent.canonicalize().ok().as_ref() == Some(&self.parent.path)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Entry {
    Directory(Identity),
    File(FileStamp),
}
#[derive(Clone)]
pub(crate) struct Tree(BTreeMap<PathBuf, Entry>);
impl Tree {
    fn extend(&mut self, root: &Directory, allowed: &BTreeSet<PathBuf>) -> Result<()> {
        let next = Self::capture(root, allowed)?;
        if self.0.iter().any(|(path, entry)| next.0.get(path) != Some(entry)) {
            return Err(error(Kind::ChangedInput, &root.retained_path(), "previously bound native work changed; not adopted"));
        }
        *self = next;
        Ok(())
    }
    pub(crate) fn capture(root: &Directory, allowed: &BTreeSet<PathBuf>) -> Result<Self> {
        fn walk(directory: &Directory, relative: &Path, allowed: &BTreeSet<PathBuf>, entries: &mut BTreeMap<PathBuf, Entry>) -> Result<()> {
            if !directory.unchanged() || !allowed.contains(relative) {
                return Err(error(Kind::ChangedInput, &directory.retained_path(), "unexpected or replaced package stage directory"));
            }
            entries.insert(relative.to_path_buf(), Entry::Directory(directory.identity));
            for entry in fs::read_dir(&directory.path).map_err(|e| error(Kind::ChangedInput, &directory.path, e.to_string()))? {
                let entry = entry.map_err(|e| error(Kind::ChangedInput, &directory.path, e.to_string()))?;
                let path = relative.join(entry.file_name());
                if !allowed.contains(&path) {
                    return Err(error(Kind::ChangedInput, &entry.path(), "unexpected stage entry; its bytes are not adopted"));
                }
                let metadata = fs::symlink_metadata(entry.path()).map_err(|e| error(Kind::ChangedInput, &entry.path(), e.to_string()))?;
                if metadata.is_dir() && !metadata.file_type().is_symlink() {
                    walk(&Directory::open(&entry.path())?, &path, allowed, entries)?;
                } else if metadata.is_file() && !metadata.file_type().is_symlink() {
                    let name = entry.file_name();
                    let name = name
                        .to_str()
                        .ok_or_else(|| error(Kind::ChangedInput, &entry.path(), "unexpected non-UTF8 output"))?;
                    entries.insert(path, Entry::File(FileStamp::read(directory, name)?));
                } else {
                    return Err(error(Kind::ChangedInput, &entry.path(), "linked or special package output; retained"));
                }
            }
            Ok(())
        }
        let mut entries = BTreeMap::new();
        walk(root, Path::new(""), allowed, &mut entries)?;
        if entries.keys().cloned().collect::<BTreeSet<_>>() != *allowed {
            return Err(error(Kind::ChangedInput, &root.path, "native work inventory differs from the checked adapter"));
        }
        Ok(Self(entries))
    }
    pub(crate) fn verify(&self, root: &Directory) -> Result<()> {
        if Tree::capture(root, &self.0.keys().cloned().collect())?.0 != self.0 {
            return Err(error(Kind::ChangedInput, &root.retained_path(), "verified package stage identity or bytes changed"));
        }
        Ok(())
    }
    fn subtree(&self, prefix: &Path) -> Self {
        Self(
            self.0
                .iter()
                .filter_map(|(p, e)| p.strip_prefix(prefix).ok().map(|p| (p.to_path_buf(), e.clone())))
                .collect(),
        )
    }
    pub(crate) fn remove(&self, parent: &Directory, name: &str) -> Result<()> {
        let root = Directory::open(&parent.path.join(name))?;
        self.verify(&root)?;
        for (path, entry) in &self.0 {
            if let Entry::File(expected) = entry {
                let parent = Directory::open(&root.path.join(path.parent().unwrap()))?;
                let name = path.file_name().unwrap().to_str().unwrap();
                if FileStamp::read(&parent, name)? != *expected {
                    return Err(error(Kind::Cleanup, &parent.path.join(name), "changed output retained"));
                }
                parent.remove_file(name)?;
            }
        }
        let mut dirs: Vec<_> = self
            .0
            .iter()
            .filter_map(|(p, e)| match e {
                Entry::Directory(id) if !p.as_os_str().is_empty() => Some((p, id)),
                _ => None,
            })
            .collect();
        dirs.sort_by_key(|(p, _)| std::cmp::Reverse(p.components().count()));
        for (path, identity) in dirs {
            let directory = Directory::open(&root.path.join(path))?;
            if directory.identity != *identity {
                return Err(error(Kind::Cleanup, &directory.path, "changed directory retained"));
            }
            Directory::open(directory.path.parent().unwrap())?.remove_directory(path.file_name().unwrap().to_str().unwrap())?;
        }
        if !root.unchanged() {
            return Err(error(Kind::Cleanup, &root.retained_path(), "stage root changed; retained"));
        }
        parent.remove_directory(name)
    }
}
struct Stage<'a> {
    plan:      &'a Plan,
    name:      String,
    directory: Directory,
    work:      Option<Directory>,
    work_tree: Option<Tree>,
    handoff:   Option<(Directory, Tree)>,
    published: bool,
}
impl<'a> Stage<'a> {
    fn new(plan: &'a Plan) -> Result<Self> {
        plan.revalidate()?;
        let (name, directory) = plan.parent.temporary(".halcyon-package-")?;
        Ok(Self {
            plan,
            name,
            directory,
            work: None,
            work_tree: None,
            handoff: None,
            published: false,
        })
    }
    fn root(&self, expected: &[&str]) -> Result<()> {
        if !self.directory.unchanged() {
            return Err(error(Kind::ChangedInput, &self.directory.retained_path(), "package staging root changed; retained"));
        }
        let names = fs::read_dir(&self.directory.path)
            .map_err(|e| error(Kind::ChangedInput, &self.directory.path, e.to_string()))?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<std::io::Result<BTreeSet<_>>>()
            .map_err(|e| error(Kind::ChangedInput, &self.directory.path, e.to_string()))?;
        if names != expected.iter().map(OsString::from).collect() {
            return Err(error(Kind::ChangedInput, &self.directory.path, "unexpected sibling stage data; retained"));
        }
        Ok(())
    }
    fn build(&mut self) -> Result<Value> {
        self.root(&[])?;
        let work = self.directory.create_directory("work")?;
        self.work = Some(work);
        let work = self.work.as_ref().unwrap();
        let built = self
            .plan
            .build
            .stage(work, &self.plan.expected)
            .map_err(|e| error(Kind::Packaging, &work.retained_path(), e.to_string()))?;
        let output = built.output;
        if output != work.path.join("output") {
            return Err(error(Kind::Packaging, &output, "adapter returned a different output role"));
        }
        let descriptor_path = output.join("artifact.json");
        if fs::read(&descriptor_path).map_err(|e| error(Kind::ChangedInput, &descriptor_path, e.to_string()))? != built.descriptor {
            return Err(error(Kind::ChangedInput, &descriptor_path, "native descriptor bytes changed; unbound work retained"));
        }
        let descriptor: Value = serde_json::from_slice(&built.descriptor).map_err(|e| error(Kind::Packaging, &descriptor_path, e.to_string()))?;
        let (expected, field_count) = self.plan.build.descriptor_identity();
        if descriptor.as_object().map(|o| o.len()) != Some(field_count)
            || expected.as_object().unwrap().iter().any(|(key, value)| descriptor.get(key) != Some(value))
        {
            return Err(error(Kind::Packaging, &descriptor_path, "descriptor identity, schema or target differs from the admitted build"));
        }
        self.plan.revalidate()?;
        self.root(&["work"])?;
        let tree = built.ownership;
        tree.verify(work)?;
        match tree.0.get(Path::new("output/artifact.json")) {
            Some(Entry::File(stamp)) if stamp.identity == built.descriptor_identity && stamp.sha256 == digest_bytes(&built.descriptor)? => {}
            _ => return Err(error(Kind::ChangedInput, &descriptor_path, "descriptor identity or bytes changed before binding")),
        }
        let filename = descriptor["archive_filename"]
            .as_str()
            .ok_or_else(|| error(Kind::Packaging, &descriptor_path, "archive filename absent"))?;
        match tree.0.get(&Path::new("output").join(filename)) {
            Some(Entry::File(stamp)) if descriptor["archive_length"] == stamp.length && descriptor["archive_sha256"] == stamp.sha256 => {}
            _ => return Err(error(Kind::Packaging, &descriptor_path, "descriptor is not bound to the exact final archive")),
        }
        self.work_tree = Some(tree);
        let tree = self.work_tree.as_ref().unwrap();
        let output_directory = Directory::open(&output)?;
        let output_tree = tree.subtree(Path::new("output"));
        native::publish(work, "output", &self.directory, "handoff".as_ref())?;
        let handoff = Directory::open(&self.directory.path.join("handoff"))?;
        if handoff.identity != output_directory.identity {
            return Err(error(Kind::ChangedInput, &handoff.path, "handoff directory changed"));
        }
        self.handoff = Some((handoff, output_tree));
        self.work_tree.as_mut().unwrap().0.retain(|p, _| !p.starts_with("output"));
        self.work_tree.as_ref().unwrap().remove(&self.directory, "work")?;
        self.work = None;
        self.work_tree = None;
        self.root(&["handoff"])?;
        Ok(descriptor)
    }
    fn publish(&mut self) -> Result<()> {
        self.plan.revalidate()?;
        self.root(&["handoff"])?;
        let (handoff, tree) = self
            .handoff
            .as_ref()
            .ok_or_else(|| error(Kind::Packaging, &self.directory.path, "no completed handoff"))?;
        tree.verify(handoff)?;
        native::publish(&self.directory, "handoff", &self.plan.parent, self.plan.name.as_ref())?;
        self.published = true;
        let final_directory = Directory::open(&self.plan.destination)?;
        if final_directory.identity != handoff.identity {
            return Err(error(Kind::Publication, &self.plan.destination, "published root changed; no successor cleanup is authorized"));
        }
        tree.verify(&final_directory)?;
        if let Err(error) = self.plan.sources() {
            if self.plan.parent_is_current() && self.directory.unchanged() && final_directory.unchanged() {
                tree.verify(&final_directory)?;
                native::publish(&self.plan.parent, &self.plan.name, &self.directory, "handoff".as_ref())?;
                self.published = false;
            }
            return Err(error);
        }
        if !self.plan.parent_is_current() {
            return Err(error(Kind::Publication, &self.plan.destination, "published parent changed; custody must be inspected"));
        }
        tree.verify(&final_directory)?;
        Ok(())
    }
    fn clean(&mut self) -> Result<()> {
        if self.published {
            self.root(&[])?;
        } else {
            let expected: Vec<_> = self
                .work
                .as_ref()
                .map(|_| "work")
                .into_iter()
                .chain(self.handoff.as_ref().map(|_| "handoff"))
                .collect();
            self.root(&expected)?;
            if let Some(work) = self.work.as_ref() {
                let tree = self
                    .work_tree
                    .as_ref()
                    .ok_or_else(|| error(Kind::Cleanup, &work.retained_path(), "native work is unbound after failure; retained"))?;
                tree.remove(&self.directory, "work")?;
            }
            if let Some((_, tree)) = &self.handoff {
                tree.remove(&self.directory, "handoff")?;
            }
        }
        if !self.directory.unchanged() || !self.plan.parent.unchanged() {
            return Err(error(Kind::Cleanup, &self.directory.retained_path(), "staging parent changed; retained"));
        }
        self.plan.parent.remove_directory(&self.name)
    }
    fn failure(&mut self, original: Error) -> Error {
        if self.published {
            return error(Kind::Publication, &self.plan.destination, format!("{original}; published output retained, custody must be inspected"));
        }
        match self.clean() {
            Ok(()) => original,
            Err(cleanup) => error(Kind::Cleanup, &self.directory.retained_path(), format!("{original}; {cleanup}; exact staging state retained")),
        }
    }
}

/// Build and inspect one unsigned development artifact; never build, launch or install app code.
pub fn package(options: PackageOptions) -> Result<PackagedArtifact> {
    let plan = Plan::prepare(options)?;
    let mut stage = Stage::new(&plan)?;
    let descriptor = match stage.build() {
        Ok(value) => value,
        Err(error) => return Err(stage.failure(error)),
    };
    if let Err(error) = stage.publish() {
        return Err(stage.failure(error));
    }
    let cleanup = stage.clean().err();
    let retained_stage = cleanup.as_ref().map(|_| stage.directory.retained_path());
    Ok(PackagedArtifact {
        path: plan.destination.clone(),
        archive: plan.destination.join(descriptor["archive_filename"].as_str().unwrap()),
        descriptor: plan.destination.join("artifact.json"),
        archive_length: descriptor["archive_length"].as_u64().unwrap(),
        archive_sha256: descriptor["archive_sha256"].as_str().unwrap().into(),
        retained_stage,
        cleanup_notice: cleanup.map(|e| e.to_string()),
    })
}

pub(crate) struct ArchiveIdentity<'a> {
    pub application_id:      &'a str,
    pub application_version: &'a str,
    pub installer_revision:  u64,
    pub install_basename:    &'a str,
    pub entry_name:          &'a str,
}

// Reuse the package adapter's exact structure/identity checks after native signature
// clearance. A release may change its display name; its install identity cannot change.
pub(crate) fn inspect_update_archive(stage: &Path, identity: ArchiveIdentity<'_>) -> Result<()> {
    let app = format!("{}.app", identity.install_basename);
    let contents = stage.join("expanded/payload.pkg/Payload").join(&app).join("Contents");
    let response = Command::new("/usr/bin/plutil")
        .args(["-convert", "json", "-o", "-"])
        .arg(contents.join("Info.plist"))
        .output()
        .map_err(|e| error(Kind::Packaging, stage, e.to_string()))?;
    if !response.status.success() {
        return Err(error(Kind::Packaging, stage, "installed bundle plist could not be inspected"));
    }
    let value: Value = serde_json::from_slice(&response.stdout).map_err(|e| error(Kind::Packaging, stage, e.to_string()))?;
    let display = value["CFBundleDisplayName"]
        .as_str()
        .filter(|s| !s.is_empty() && !s.contains(char::is_control))
        .ok_or_else(|| error(Kind::Packaging, stage, "invalid bundle display name"))?;
    let build = macos::MacosBuild {
        application_id:      identity.application_id.into(),
        application_version: identity.application_version.into(),
        installer_revision:  identity.installer_revision,
        display_name:        display.into(),
        install_basename:    identity.install_basename.into(),
        entry_name:          identity.entry_name.into(),
        target:              "aarch64-apple-darwin".into(),
        install_scope:       "local-system".into(),
        executable:          contents.join("MacOS").join(identity.entry_name),
        resources:           Vec::new(),
    };
    macos::inspect_archive(&build, stage, &app, &format!("{}.installer", identity.application_id), &identity.installer_revision.to_string())
        .and_then(|_| macos::verify_macos_executable(&build.executable))
        .map_err(|e| error(Kind::Packaging, stage, e.to_string()))
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod tests {
    use super::*;
    fn fixture(root: &Path) -> PackageOptions {
        fs::write(root.join("resource.txt"), b"owned resource").unwrap();
        let record = serde_json::json!({"executable":std::env::current_exe().unwrap(),"target":"aarch64-apple-darwin","display_name":"Package fixture","application_id":"org.example.package-fixture","install_basename":"Package Fixture","entry_name":"fixture","application_version":"1.2.3","installer_revision":7,"install_scope":"local-system","resources":[{"source":root.join("resource.txt"),"destination":"text/resource.txt"}]});
        fs::write(root.join("record.json"), serde_json::to_vec(&record).unwrap()).unwrap();
        PackageOptions {
            record: root.join("record.json"),
            output: root.join("result"),
        }
    }
    #[test]
    fn stale_source_and_parent_replacement_refuse_before_publication() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        let options = fixture(temp.path());
        let plan = Plan::prepare(options).unwrap();
        let mut stage = Stage::new(&plan).unwrap();
        fs::write(temp.path().join("resource.txt"), b"another writer source").unwrap();
        let error = stage.publish().unwrap_err();
        assert_eq!(error.kind, Kind::ChangedInput);
        let path = stage.directory.path.clone();
        assert_eq!(stage.failure(error).kind, Kind::ChangedInput);
        assert!(!path.exists());
        assert!(!plan.destination.exists());
        assert_eq!(fs::read(temp.path().join("resource.txt")).unwrap(), b"another writer source");
        let parent = temp.path().join("outputs");
        fs::create_dir(&parent).unwrap();
        let mut options = fixture(temp.path());
        options.output = parent.join("result");
        let plan = Plan::prepare(options).unwrap();
        fs::rename(&parent, temp.path().join("old-outputs")).unwrap();
        fs::create_dir(&parent).unwrap();
        fs::write(parent.join("foreign"), b"keep").unwrap();
        assert!(matches!(Stage::new(&plan), Err(Error { kind: Kind::ChangedInput, .. })));
        assert_eq!(fs::read(parent.join("foreign")).unwrap(), b"keep");
        assert!(!plan.destination.exists());
    }
    #[test]
    fn bound_output_refusal_keeps_the_other_writers_bytes_and_no_final_package() {
        for changed in [false, true] {
            let temp = tempfile::tempdir_in("/private/tmp").unwrap();
            let plan = Plan::prepare(fixture(temp.path())).unwrap();
            let mut stage = Stage::new(&plan).unwrap();
            let handoff = stage.directory.create_directory("handoff").unwrap();
            handoff.write_new("sample.pkg", b"owned archive").unwrap();
            handoff.write_new("artifact.json", b"owned descriptor").unwrap();
            let allowed = ["", "sample.pkg", "artifact.json"].into_iter().map(PathBuf::from).collect();
            let mut tree = Tree::capture(&handoff, &allowed).unwrap();
            let retained = stage.directory.path.clone();
            if changed {
                fs::write(retained.join("handoff/sample.pkg"), b"another writer output").unwrap();
                assert!(matches!(tree.extend(&handoff, &allowed), Err(Error { kind: Kind::ChangedInput, .. })));
            } else {
                fs::create_dir(&plan.destination).unwrap();
                fs::write(plan.destination.join("foreign"), b"keep").unwrap();
            }
            stage.handoff = Some((handoff, tree));
            let refusal = stage.publish().unwrap_err();
            let result = stage.failure(refusal);
            if changed {
                assert_eq!(result.kind, Kind::Cleanup);
                assert!(!plan.destination.exists());
                assert_eq!(fs::read(retained.join("handoff/sample.pkg")).unwrap(), b"another writer output");
                println!("retained package custody witness: {result}");
                let _retained = temp.keep();
            } else {
                assert_eq!(result.kind, Kind::Destination);
                assert_eq!(fs::read(plan.destination.join("foreign")).unwrap(), b"keep");
                assert!(!plan.destination.join("sample.pkg").exists());
                assert!(!retained.exists());
            }
        }
    }
}
