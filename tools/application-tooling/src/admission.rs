use crate::{
    CreateError as Error, CreateOptions, ErrorKind as Kind, Result,
    cargo::{Tools, config_candidates, config_paths},
    native::{Directory, Identity, absent},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    identity: Identity,
    bytes:    Option<Vec<u8>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creating_a_previously_absent_cargo_configuration_refuses_revalidation() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        let controls = Controls::capture(temp.path()).unwrap();
        fs::create_dir(temp.path().join(".cargo")).unwrap();
        let path = temp.path().join(".cargo/config.toml");
        fs::write(&path, "[net]\noffline=true\n").unwrap();
        assert_eq!(controls.revalidate().unwrap_err().kind, Kind::ChangedInput);
        assert_eq!(fs::read_to_string(path).unwrap(), "[net]\noffline=true\n");
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TreeEntry {
    Directory(Identity),
    CargoInput { identity: Identity, bytes: Vec<u8> },
    RegularFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tree(BTreeMap<PathBuf, TreeEntry>);
impl Tree {
    pub(crate) fn capture(root: &Path, ignore: Option<&Path>) -> Result<Self> {
        fn walk(root: &Path, path: &Path, ignore: Option<&Path>, entries: &mut BTreeMap<PathBuf, TreeEntry>) -> Result<()> {
            if ignore == Some(path) {
                return Ok(());
            }
            let metadata = fs::symlink_metadata(path).map_err(|e| Error::new(Kind::Workspace, Some(path.to_path_buf()), e.to_string()))?;
            if metadata.file_type().is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
                return Err(Error::new(Kind::Workspace, Some(path.to_path_buf()), "projection cannot preserve this link or special-file identity"));
            }
            let entry = if metadata.is_dir() {
                TreeEntry::Directory(Identity::of(&metadata))
            } else if cargo_input(path) {
                let bytes = fs::read(path).map_err(|e| Error::new(Kind::Workspace, Some(path.to_path_buf()), e.to_string()))?;
                TreeEntry::CargoInput {
                    identity: Identity::of(&metadata),
                    bytes,
                }
            } else {
                // Cargo target inference needs the name and file kind, not the contents.
                // Do not ingest application source, assets or unrelated local data.
                TreeEntry::RegularFile
            };
            entries.insert(path.strip_prefix(root).unwrap().to_path_buf(), entry);
            if metadata.is_dir() {
                for child in fs::read_dir(path).map_err(|e| Error::new(Kind::Workspace, Some(path.to_path_buf()), e.to_string()))? {
                    let child = child.map_err(|e| Error::new(Kind::Workspace, Some(path.to_path_buf()), e.to_string()))?;
                    if child.file_name() == ".git" || child.file_name() == "target" {
                        continue;
                    }
                    walk(root, &child.path(), ignore, entries)?;
                }
            }
            Ok(())
        }
        let mut entries = BTreeMap::new();
        walk(root, root, ignore, &mut entries)?;
        Ok(Self(entries))
    }
    pub(crate) fn copy_to(&self, destination: &Path) -> Result<()> {
        for (relative, entry) in &self.0 {
            let path = destination.join(relative);
            let result = match entry {
                TreeEntry::Directory(_) => fs::create_dir_all(&path),
                TreeEntry::CargoInput { bytes, .. } => fs::write(&path, bytes),
                TreeEntry::RegularFile => fs::write(&path, b""),
            };
            result.map_err(|e| Error::new(Kind::Workspace, Some(path), e.to_string()))?;
        }
        Ok(())
    }
}

fn cargo_input(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    name.eq_ignore_ascii_case("Cargo.toml")
        || name.eq_ignore_ascii_case("Cargo.lock")
        || (path
            .parent()
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(".cargo"))
            && (name.eq_ignore_ascii_case("config") || name.eq_ignore_ascii_case("config.toml")))
}

#[derive(Debug)]
pub(crate) struct Controls(BTreeMap<PathBuf, Option<Entry>>);
impl Controls {
    pub(crate) fn capture(parent: &Path) -> Result<Self> {
        let mut paths = Vec::new();
        for ancestor in parent.ancestors() {
            for name in [
                "Cargo.toml",
                "Cargo.lock",
                "rust-toolchain",
                "rust-toolchain.toml",
                ".cargo/config",
                ".cargo/config.toml",
            ] {
                paths.push(ancestor.join(name));
            }
        }
        paths.extend(config_candidates(parent));
        config_paths(parent)?;
        let mut entries = BTreeMap::new();
        for path in paths {
            entries.insert(path.clone(), read_control(&path)?);
        }
        Ok(Self(entries))
    }
    pub(crate) fn revalidate(&self) -> Result<()> {
        for (path, expected) in &self.0 {
            if &read_control(path)? != expected {
                return Err(Error::new(Kind::ChangedInput, Some(path.clone()), "controlling Cargo/toolchain/config input changed; nothing may be published"));
            }
        }
        Ok(())
    }
}

fn read_control(path: &Path) -> Result<Option<Entry>> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::new(Kind::Configuration, Some(path.to_path_buf()), e.to_string())),
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => Ok(Some(Entry {
            identity: Identity::of(&metadata),
            bytes:    Some(fs::read(path).map_err(|e| Error::new(Kind::Configuration, Some(path.to_path_buf()), e.to_string()))?),
        })),
        Ok(_) => Err(Error::new(Kind::Configuration, Some(path.to_path_buf()), "controlling input is not a regular unlinked file")),
    }
}

fn nearest_manifest(parent: &Path) -> Option<PathBuf> {
    parent.ancestors().find(|p| p.join("Cargo.toml").exists()).map(Path::to_path_buf)
}

pub(crate) fn signature(mut value: Value, root: &Path) -> Value {
    let identities: BTreeMap<_, _> = value["packages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|package| package["source"].is_null())
        .filter_map(|package| {
            let id = package["id"].as_str()?;
            let manifest = Path::new(package["manifest_path"].as_str()?).strip_prefix(root).ok()?;
            Some((id.to_owned(), format!("<package:{}>", manifest.display())))
        })
        .collect();
    fn normalize(value: &mut Value, root: &str, identities: &BTreeMap<String, String>) {
        match value {
            Value::String(s) => *s = identities.get(s).cloned().unwrap_or_else(|| s.replace(root, "<workspace>")),
            Value::Array(values) => values.iter_mut().for_each(|v| normalize(v, root, identities)),
            Value::Object(values) => values.values_mut().for_each(|v| normalize(v, root, identities)),
            _ => {}
        }
    }
    normalize(&mut value, &root.to_string_lossy(), &identities);
    value
}

fn io_error(path: &Path, error: std::io::Error) -> Error {
    Error::new(Kind::Workspace, Some(path.to_path_buf()), error.to_string())
}

fn populate(directory: &Path, files: &[(&str, Vec<u8>)]) -> Result<()> {
    for (name, data) in files {
        let path = directory.join(name);
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| io_error(&path, e))?;
        fs::write(&path, data).map_err(|e| io_error(&path, e))?;
    }
    Ok(())
}

pub(crate) fn check_project(metadata: &Value, path: &Path, options: &CreateOptions) -> Result<()> {
    let bad = |message| Error::new(Kind::Resolution, Some(path.to_path_buf()), message);
    if metadata["workspace_root"].as_str() != path.to_str() {
        return Err(bad("generated project is not its own Cargo workspace"));
    }
    let packages = metadata["packages"].as_array().ok_or_else(|| bad("missing Cargo packages"))?;
    let local: Vec<_> = packages.iter().filter(|p| p["source"].is_null()).collect();
    if local.len() != 1 || local[0]["name"].as_str() != Some(&options.name) || local[0]["version"] != "0.1.0" {
        return Err(bad("unexpected local package identity or path dependency"));
    }
    let targets = local[0]["targets"].as_array().ok_or_else(|| bad("missing target inventory"))?;
    let (kind, source) = match options.profile {
        crate::Profile::Desktop => (serde_json::json!(["bin"]), "src/main.rs"),
        crate::Profile::Web => (serde_json::json!(["cdylib", "rlib"]), "src/lib.rs"),
    };
    if targets.len() != 1
        || targets[0]["name"].as_str() != Some(&options.target_name())
        || targets[0]["kind"] != kind
        || targets[0]["crate_types"] != kind
        || targets[0]["src_path"].as_str() != path.join(source).to_str()
    {
        return Err(bad("unexpected profile target/source; no target fallback"));
    }
    Ok(())
}

#[derive(Debug)]
struct Workspace {
    root:     PathBuf,
    snapshot: Tree,
    baseline: Value,
}

#[derive(Debug)]
pub(crate) struct Admission {
    pub destination:      PathBuf,
    pub requested_parent: PathBuf,
    pub parent:           Directory,
    pub final_name:       OsString,
    pub stage_parent:     Directory,
    pub stage_name:       String,
    controls:             Controls,
    workspace:            Option<Workspace>,
}

impl Admission {
    pub fn prepare(options: &CreateOptions, tools: &Tools, files: &[(&str, Vec<u8>)]) -> Result<Self> {
        let requested = if options.destination.is_absolute() {
            options.destination.clone()
        } else {
            std::env::current_dir()
                .map_err(|e| Error::new(Kind::Destination, None, e.to_string()))?
                .join(&options.destination)
        };
        let final_name = requested
            .file_name()
            .filter(|n| !n.is_empty())
            .ok_or_else(|| Error::new(Kind::Destination, Some(requested.clone()), "expected a new directory name in an existing parent"))?
            .to_os_string();
        let requested_parent = requested.parent().unwrap().to_path_buf();
        let canonical = requested_parent
            .canonicalize()
            .map_err(|e| Error::new(Kind::Destination, Some(requested_parent.clone()), e.to_string()))?;
        let destination = canonical.join(&final_name);
        absent(&destination)?;
        let parent = Directory::open(&canonical)?;
        let controls = Controls::capture(&canonical)?;
        let config = config_paths(&canonical)?;
        let workspace = if let Some(nearest) = nearest_manifest(&canonical) {
            let metadata = tools.metadata(&nearest, options, true)?;
            let root = PathBuf::from(
                metadata["workspace_root"]
                    .as_str()
                    .ok_or_else(|| Error::new(Kind::Workspace, Some(nearest.clone()), "Cargo did not identify its owning workspace"))?,
            );
            if !destination.starts_with(&root) {
                return Err(Error::new(Kind::Workspace, Some(root), "enclosing root and prospective destination do not share a representable topology"));
            }
            if root.parent().and_then(nearest_manifest).is_some() {
                return Err(Error::new(Kind::Workspace, Some(root), "multiple enclosing Cargo roots cannot be represented by this projection"));
            }
            if config.iter().any(|p| p.starts_with(&root)) {
                return Err(Error::new(
                    Kind::Workspace,
                    Some(root),
                    "workspace-local Cargo configuration requires relative identity projection not supported by this unit",
                ));
            }
            for package in metadata["packages"].as_array().unwrap() {
                for dependency in package["dependencies"].as_array().unwrap() {
                    if dependency["path"].as_str().is_some_and(|p| !Path::new(p).starts_with(&root)) {
                        return Err(Error::new(
                            Kind::Workspace,
                            Some(root),
                            "external relative path dependency cannot be projected without changing its identity",
                        ));
                    }
                }
                if package["targets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["src_path"].as_str().is_none_or(|p| !Path::new(p).starts_with(&root)))
                {
                    return Err(Error::new(Kind::Workspace, Some(root), "target inventory reaches outside the projection"));
                }
            }
            let snapshot = Tree::capture(&root, None)?;
            controls.revalidate()?;
            Some(Workspace {
                baseline: signature(metadata, &root),
                root,
                snapshot,
            })
        } else {
            None
        };
        let stage_parent = Directory::open(workspace.as_ref().map_or(canonical.as_path(), |w| w.root.as_path()))?;
        if stage_parent.identity.device != parent.identity.device {
            return Err(Error::new(Kind::Destination, Some(destination), "safe stage and destination are not on the same filesystem"));
        }
        if config_paths(&stage_parent.path)? != config {
            return Err(Error::new(
                Kind::Configuration,
                Some(destination),
                "destination and safe staging location have different effective Cargo configuration",
            ));
        }
        let mut random = [0u8; 16];
        fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut random))
            .map_err(|e| Error::new(Kind::Write, None, e.to_string()))?;
        let stage_name = format!(".halcyon-create-{}", random.iter().map(|b| format!("{b:02x}")).collect::<String>());
        let admission = Self {
            destination,
            requested_parent,
            parent,
            final_name,
            stage_parent,
            stage_name,
            controls,
            workspace,
        };
        admission.project(tools, options, files, &config)?;
        admission.revalidate(tools, options, None)?;
        Ok(admission)
    }

    fn project(&self, tools: &Tools, options: &CreateOptions, files: &[(&str, Vec<u8>)], config: &[PathBuf]) -> Result<()> {
        let temporary = Path::new("/private/tmp");
        if nearest_manifest(temporary).is_some() {
            return Err(Error::new(
                Kind::Workspace,
                Some(temporary.to_path_buf()),
                "system projection root is itself inside Cargo; no isolated projection is available",
            ));
        }
        let projection = tempfile::Builder::new()
            .prefix("halcyon-create-projection-")
            .tempdir_in(temporary)
            .map_err(|e| io_error(temporary, e))?;
        if config_paths(projection.path())? != config {
            return Err(Error::new(Kind::Configuration, Some(self.destination.clone()), "isolated projection would change Cargo configuration discovery"));
        }
        if let Some(workspace) = &self.workspace {
            let root = projection.path().join("workspace");
            workspace.snapshot.copy_to(&root)?;
            let baseline = tools.metadata(&root, options, true)?;
            if signature(baseline, &root) != workspace.baseline {
                return Err(Error::new(
                    Kind::Workspace,
                    Some(workspace.root.clone()),
                    "isolated baseline is not equivalent to actual Cargo members, targets or relative identities",
                ));
            }
            let stage = root.join(self.stage_parent.path.join(&self.stage_name).strip_prefix(&workspace.root).unwrap());
            let final_path = root.join(self.destination.strip_prefix(&workspace.root).unwrap());
            for (path, populated, phase) in [
                (&stage, false, "empty stage"),
                (&stage, true, "populated stage"),
                (&final_path, true, "populated final"),
            ] {
                fs::create_dir(path).map_err(|e| io_error(path, e))?;
                if populated {
                    populate(path, files)?;
                }
                let result = tools.metadata(&root, options, true).map_err(|e| {
                    Error::new(
                        Kind::Workspace,
                        Some(workspace.root.clone()),
                        format!(
                            "prospective {phase} {} violates enclosing Cargo membership (members/exclude): {}",
                            if path == &stage {
                                self.stage_parent.path.join(&self.stage_name)
                            } else {
                                self.destination.clone()
                            }
                            .display(),
                            e.message
                        ),
                    )
                })?;
                if signature(result, &root) != workspace.baseline {
                    return Err(Error::new(
                        Kind::Workspace,
                        Some(workspace.root.clone()),
                        format!("prospective {phase} changes the discovered Cargo member/target graph"),
                    ));
                }
                if populated {
                    check_project(&tools.metadata(path, options, true)?, path, options)?;
                }
                fs::remove_dir_all(path).map_err(|e| io_error(path, e))?;
            }
        } else {
            let probe = projection.path().join("application");
            fs::create_dir(&probe).map_err(|e| io_error(&probe, e))?;
            populate(&probe, files)?;
            check_project(&tools.metadata(&probe, options, true)?, &probe, options)?;
        }
        Ok(())
    }

    pub fn revalidate(&self, tools: &Tools, options: &CreateOptions, stage: Option<&Path>) -> Result<()> {
        tools.revalidate()?;
        if self.requested_parent.canonicalize().ok().as_ref() != Some(&self.parent.path) || !self.parent.unchanged() || !self.stage_parent.unchanged() {
            return Err(Error::new(Kind::ChangedInput, Some(self.destination.clone()), "parent identity changed; no publication is admitted"));
        }
        absent(&self.destination)?;
        self.controls.revalidate()?;
        if let Some(workspace) = &self.workspace {
            if Tree::capture(&workspace.root, stage)? != workspace.snapshot {
                return Err(Error::new(Kind::ChangedInput, Some(workspace.root.clone()), "Cargo inputs or workspace topology changed since admission"));
            }
            let actual = tools.metadata(&workspace.root, options, true)?;
            if signature(actual, &workspace.root) != workspace.baseline {
                return Err(Error::new(Kind::ChangedInput, Some(workspace.root.clone()), "actual enclosing Cargo graph no longer matches admission"));
            }
            self.controls.revalidate()?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
fn projection_keeps_cargo_inputs_and_does_not_bind_unrelated_file_contents() {
    let workspace = tempfile::tempdir_in("/private/tmp").unwrap();
    let projection = tempfile::tempdir_in("/private/tmp").unwrap();
    let root = workspace.path();
    let data = root.join("application-data.bin");
    let control = b"[workspace]\nmembers = []\n";
    fs::write(root.join("Cargo.toml"), control).unwrap();
    fs::write(&data, b"original unrelated data").unwrap();

    let snapshot = Tree::capture(root, None).unwrap();
    let replacement = root.join("other-writer");
    fs::write(&replacement, b"edited unrelated data").unwrap();
    fs::rename(&replacement, &data).unwrap();
    assert_eq!(snapshot, Tree::capture(root, None).unwrap());

    snapshot.copy_to(projection.path()).unwrap();
    assert_eq!(fs::read(projection.path().join("Cargo.toml")).unwrap(), control);
    assert_eq!(fs::read(projection.path().join("application-data.bin")).unwrap(), b"");
    assert_eq!(fs::read(data).unwrap(), b"edited unrelated data");
}
