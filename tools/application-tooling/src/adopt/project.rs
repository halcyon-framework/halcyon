use super::{AdoptOptions, source};
use crate::{
    CHECKSUM, CreateError as Error, ErrorKind as Kind, HALCYON, Result,
    admission::{Controls, Tree, signature},
    cargo::{Tools, config_paths},
    native::Identity,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

fn error(path: &Path, message: impl Into<String>) -> Error {
    Error::new(Kind::Workspace, Some(path.to_path_buf()), message)
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FileState {
    pub identity: Identity,
    pub bytes:    Vec<u8>,
}
impl FileState {
    pub fn read(path: &Path) -> Result<Option<Self>> {
        let mut file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(path)
        {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(error(path, e.to_string())),
            Ok(file) => file,
        };
        let metadata = file.metadata().map_err(|e| error(path, e.to_string()))?;
        if !metadata.is_file() {
            return Err(error(path, "expected an ordinary unlinked file"));
        }
        let identity = Identity::of(&metadata);
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(|e| error(path, e.to_string()))?;
        if fs::symlink_metadata(path).is_err_and(|_| true) || fs::symlink_metadata(path).is_ok_and(|m| Identity::of(&m) != identity) {
            return Err(error(path, "file identity changed while reading"));
        }
        Ok(Some(Self { identity, bytes }))
    }
}
pub(super) struct Project {
    pub workspace:        Workspace,
    pub manifest:         PathBuf,
    pub source:           PathBuf,
    pub module:           PathBuf,
    pub source_before:    FileState,
    pub manifest_before:  FileState,
    pub patched_source:   Vec<u8>,
    pub patched_manifest: Vec<u8>,
    pub already:          bool,
}
impl Project {
    pub fn discover(options: &AdoptOptions, tools: &Tools) -> Result<Self> {
        let workspace = Workspace::capture(options, tools)?;
        let root = &workspace.root;
        let metadata = &workspace.metadata;
        let selected: Vec<_> = metadata["packages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["name"] == options.package)
            .collect();
        if selected.len() != 1 {
            return Err(error(&root, "explicit package is missing or ambiguous"));
        }
        let package = selected[0];
        let targets: Vec<_> = package["targets"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["name"] == options.binary && t["kind"] == serde_json::json!(["bin"]))
            .collect();
        if targets.len() != 1 {
            return Err(error(&root, "explicit ordinary binary is missing or ambiguous"));
        }
        let source = PathBuf::from(targets[0]["src_path"].as_str().unwrap());
        let manifest = PathBuf::from(package["manifest_path"].as_str().unwrap());
        if !source.starts_with(manifest.parent().unwrap()) || !manifest.starts_with(&root) {
            return Err(error(&source, "selected source/manifest topology reaches outside the owning workspace"));
        }
        let source_before = FileState::read(&source)?.ok_or_else(|| error(&source, "selected source absent"))?;
        let manifest_before = FileState::read(&manifest)?.ok_or_else(|| error(&manifest, "selected manifest absent"))?;
        let text = std::str::from_utf8(&source_before.bytes).map_err(|e| error(&source, e.to_string()))?;
        let (patched, already) = source::bind(text, targets[0]["edition"].as_str().unwrap())?;
        let module = source.parent().unwrap().join("halcyon_ui");
        let dependencies: Vec<_> = package["dependencies"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["name"] == "halcyon-rs")
            .collect();
        if dependencies.len() > 1
            || dependencies.iter().any(|d| {
                !d["kind"].is_null()
                    || !d["target"].is_null()
                    || d["req"] != format!("={HALCYON}")
                    || d["source"] != "registry+https://github.com/rust-lang/crates.io-index"
                    || !d["path"].is_null()
            })
        {
            return Err(error(&manifest, "conflicting, conditional or ambiguous Halcyon dependency; declarations are not rewritten"));
        }
        let mut patched_manifest = manifest_before.bytes.clone();
        if dependencies.is_empty() {
            if already {
                return Err(error(&manifest, "existing attachment lacks compatible exact dependency"));
            }
            let mut document = std::str::from_utf8(&patched_manifest)
                .map_err(|e| error(&manifest, e.to_string()))?
                .parse::<toml_edit::DocumentMut>()
                .map_err(|e| error(&manifest, e.to_string()))?;
            if document.get("dependencies").is_none() {
                document["dependencies"] = toml_edit::Item::Table(toml_edit::Table::new());
            }
            let table = document["dependencies"]
                .as_table_like_mut()
                .ok_or_else(|| error(&manifest, "dependencies are not an editable table"))?;
            if table.contains_key("halcyon-rs") {
                return Err(error(&manifest, "halcyon-rs dependency key already has another meaning"));
            }
            table.insert("halcyon-rs", toml_edit::value(format!("={HALCYON}")));
            patched_manifest = document.to_string().into_bytes();
        }
        if already {
            if !fs::symlink_metadata(&module).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) || FileState::read(&module.join("mod.rs"))?.is_none() {
                return Err(error(&module, "incomplete or linked existing attachment"));
            }
        } else {
            crate::native::absent(&module)?;
        }
        Ok(Self {
            workspace,
            manifest,
            source,
            module,
            source_before,
            manifest_before,
            patched_source: patched.into_bytes(),
            patched_manifest,
            already,
        })
    }
    pub fn revalidate(&self, tools: &Tools, options: &AdoptOptions) -> Result<()> {
        self.workspace.revalidate(tools, options)?;
        for (path, before) in [(&self.source, &self.source_before), (&self.manifest, &self.manifest_before)] {
            if FileState::read(path)?.as_ref() != Some(before) {
                return Err(Error::new(Kind::ChangedInput, Some(path.clone()), "exact planned input changed"));
            }
        }
        if !self.already && fs::symlink_metadata(&self.module).is_ok() {
            return Err(Error::new(Kind::ChangedInput, Some(self.module.clone()), "new module path is no longer absent"));
        }
        Ok(())
    }
    fn copy_to(&self, common: &Path) -> Result<PathBuf> {
        let root = self.workspace.copy_to(common)?;
        let source = common.join(self.source.strip_prefix(&self.workspace.common).unwrap());
        fs::write(&source, &self.source_before.bytes).map_err(|e| error(&source, e.to_string()))?;
        Ok(root)
    }
}

pub(super) struct Workspace {
    pub root:        PathBuf,
    pub lock:        PathBuf,
    pub lock_before: Option<FileState>,
    pub metadata:    Value,
    pub common:      PathBuf,
    snapshots:       Vec<(PathBuf, Tree)>,
    controls:        Vec<Controls>,
    requested:       PathBuf,
}
impl Workspace {
    pub fn capture(options: &AdoptOptions, tools: &Tools) -> Result<Self> {
        let requested = options.root.canonicalize().map_err(|e| error(&options.root, e.to_string()))?;
        let metadata = tools.project_metadata(&requested, options.offline, true, true)?;
        let root = PathBuf::from(
            metadata["workspace_root"]
                .as_str()
                .ok_or_else(|| error(&requested, "Cargo workspace root unavailable"))?,
        );
        if config_paths(&root)?.iter().any(|p| p.starts_with(&root)) {
            return Err(error(&root, "workspace-local Cargo configuration is not equivalently representable by this placement"));
        }
        let lock = root.join("Cargo.lock");
        let lock_before = FileState::read(&lock)?;
        let mut roots = BTreeSet::from([root.clone()]);
        let mut visited = BTreeSet::new();
        let mut queue = vec![root.clone()];
        while let Some(directory) = queue.pop() {
            if !visited.insert(directory.clone()) {
                continue;
            }
            let data = tools.project_metadata(&directory, options.offline, true, true)?;
            let owning_manifest = PathBuf::from(data["workspace_root"].as_str().unwrap()).join("Cargo.toml");
            let manifest_text = fs::read_to_string(&owning_manifest).map_err(|e| error(&owning_manifest, e.to_string()))?;
            let model: toml::Value = toml::from_str(&manifest_text).map_err(|e| error(&owning_manifest, e.to_string()))?;
            let mut replacements = Vec::new();
            if let Some(patches) = model.get("patch").and_then(toml::Value::as_table) {
                for entries in patches.values() {
                    if let Some(entries) = entries.as_table() {
                        replacements.extend(entries.values());
                    }
                }
            }
            if let Some(entries) = model.get("replace").and_then(toml::Value::as_table) {
                replacements.extend(entries.values());
            }
            for entry in replacements {
                if let Some(path) = entry.get("path").and_then(toml::Value::as_str) {
                    let path = owning_manifest
                        .parent()
                        .unwrap()
                        .join(path)
                        .canonicalize()
                        .map_err(|e| error(&owning_manifest, e.to_string()))?;
                    if roots.insert(path.clone()) {
                        queue.push(path);
                    }
                }
            }
            for package in data["packages"].as_array().unwrap() {
                for dep in package["dependencies"].as_array().unwrap() {
                    if let Some(path) = dep["path"].as_str() {
                        let path = Path::new(path).canonicalize().map_err(|e| error(Path::new(path), e.to_string()))?;
                        if roots.insert(path.clone()) {
                            queue.push(path);
                        }
                    }
                }
            }
        }
        let mut common = root.clone();
        for path in &roots {
            while !path.starts_with(&common) {
                if !common.pop() {
                    return Err(error(path, "no common project topology"));
                }
            }
        }
        let roots: Vec<_> = roots
            .iter()
            .filter(|path| !roots.iter().any(|other| *other != **path && path.starts_with(other)))
            .cloned()
            .collect();
        let mut snapshots = Vec::new();
        let mut controls = Vec::new();
        for path in roots {
            snapshots.push((path.clone(), Tree::capture(&path, None)?));
            controls.push(Controls::capture(&path)?);
        }
        Ok(Self {
            root,
            lock,
            lock_before,
            metadata,
            common,
            snapshots,
            controls,
            requested,
        })
    }
    pub fn revalidate(&self, tools: &Tools, options: &AdoptOptions) -> Result<()> {
        if options.root.canonicalize().ok().as_ref() != Some(&self.requested) {
            return Err(error(&options.root, "requested project address changed since planning"));
        }
        let selected = Tools::for_project(&self.root, options.rust.as_deref())?;
        if selected.cargo != tools.cargo || selected.rustc != tools.rustc {
            return Err(error(&self.root, "effective toolchain changed since planning"));
        }
        tools.revalidate()?;
        for controls in &self.controls {
            controls.revalidate()?;
        }
        for (root, snapshot) in &self.snapshots {
            if &Tree::capture(root, None)? != snapshot {
                return Err(Error::new(Kind::ChangedInput, Some(root.clone()), "Cargo inputs or project topology changed since planning"));
            }
        }
        if FileState::read(&self.lock)?.as_ref() != self.lock_before.as_ref() {
            return Err(Error::new(Kind::ChangedInput, Some(self.lock.clone()), "exact planned lock changed"));
        }
        Ok(())
    }
    pub fn copy_to(&self, common: &Path) -> Result<PathBuf> {
        for (root, snapshot) in &self.snapshots {
            snapshot.copy_to(&common.join(root.strip_prefix(&self.common).unwrap()))?;
        }
        let root = common.join(self.root.strip_prefix(&self.common).unwrap());
        Ok(root)
    }
    pub fn baseline(&self, common: &Path, tools: &Tools, options: &AdoptOptions) -> Result<(Value, Graph, Vec<u8>)> {
        let original = self.copy_to(common)?;
        if config_paths(&original)? != config_paths(&self.root)? {
            return Err(error(&self.root, "isolated Cargo configuration is not equivalent to the invoking root"));
        }
        let no_deps = tools.project_metadata(&original, options.offline, true, true)?;
        if signature(no_deps, common) != signature(self.metadata.clone(), &self.common) {
            return Err(error(&self.root, "isolated package/target topology is not equivalent to live Cargo"));
        }
        let metadata = tools.project_metadata(&original, options.offline, false, self.lock_before.is_some())?;
        let lock = fs::read(original.join("Cargo.lock")).map_err(|e| error(&original, e.to_string()))?;
        let graph = Graph::read(&metadata, common, &lock)?;
        Ok((metadata, graph, lock))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Graph {
    pub packages: BTreeMap<String, Value>,
    pub edges:    BTreeSet<(String, String, String, String)>,
    pub targets:  Value,
}
impl Graph {
    pub fn read(metadata: &Value, common: &Path, lock: &[u8]) -> Result<Self> {
        let lock: toml::Value =
            toml::from_str(std::str::from_utf8(lock).map_err(|e| error(common, e.to_string()))?).map_err(|e| error(common, e.to_string()))?;
        let mut ids = BTreeMap::new();
        let mut packages = BTreeMap::new();
        for p in metadata["packages"].as_array().unwrap() {
            let identity = if let Some(source) = p["source"].as_str() {
                format!("{}@{}|{}", p["name"].as_str().unwrap(), p["version"].as_str().unwrap(), source)
            } else {
                let path = Path::new(p["manifest_path"].as_str().unwrap())
                    .strip_prefix(common)
                    .map_err(|_| error(common, "unmapped external package identity"))?;
                format!("{}@{}|path:{}", p["name"].as_str().unwrap(), p["version"].as_str().unwrap(), path.display())
            };
            let checksum = lock
                .get("package")
                .and_then(toml::Value::as_array)
                .and_then(|a| {
                    a.iter().find(|l| {
                        l.get("name").and_then(toml::Value::as_str) == p["name"].as_str()
                            && l.get("version").and_then(toml::Value::as_str) == p["version"].as_str()
                            && l.get("source").and_then(toml::Value::as_str) == p["source"].as_str()
                    })
                })
                .and_then(|l| l.get("checksum"))
                .and_then(toml::Value::as_str);
            ids.insert(p["id"].as_str().unwrap().to_owned(), identity.clone());
            packages.insert(identity, serde_json::json!({"name":p["name"],"version":p["version"],"source":p["source"],"checksum":checksum}));
        }
        let mut edges = BTreeSet::new();
        for node in metadata["resolve"]["nodes"]
            .as_array()
            .ok_or_else(|| error(common, "full Cargo resolve graph missing"))?
        {
            for dep in node["deps"].as_array().unwrap() {
                edges.insert((
                    ids[node["id"].as_str().unwrap()].clone(),
                    dep["name"].as_str().unwrap().into(),
                    dep["dep_kinds"].to_string(),
                    ids[dep["pkg"].as_str().unwrap()].clone(),
                ));
            }
        }
        let targets = signature(
            serde_json::json!({"packages":metadata["packages"].as_array().unwrap().iter().filter(|p|p["source"].is_null()).cloned().collect::<Vec<_>>(),"workspace_members":metadata["workspace_members"],"workspace_default_members":metadata["workspace_default_members"]}),
            common,
        );
        // Only target inventory/defaults are compared; requested dependency declarations may change.
        let targets = serde_json::json!({"packages":targets["packages"].as_array().unwrap().iter().map(|p|serde_json::json!({"id":p["id"],"name":p["name"],"targets":p["targets"],"default_run":p["default_run"],"features":p["features"]})).collect::<Vec<_>>(),"members":targets["workspace_members"],"defaults":targets["workspace_default_members"]});
        Ok(Self { packages, edges, targets })
    }
    pub fn admit(&self, candidate: &Self, selected: &str) -> Result<String> {
        let refused = |m| Error::new(Kind::Graph, None, m);
        if self.targets != candidate.targets {
            return Err(refused("existing target inventory or default package selection changed"));
        }
        self.admit_dependencies(candidate, selected, false)
    }
    pub fn admit_member(&self, candidate: &Self, selected: &str) -> Result<String> {
        let refused = |m| Error::new(Kind::Graph, None, m);
        let old = self.targets["packages"].as_array().unwrap();
        let new = candidate.targets["packages"].as_array().unwrap();
        for package in old {
            if new.iter().find(|p| p["id"] == package["id"]) != Some(package) {
                return Err(refused("existing local target, default-run or feature policy changed"));
            }
        }
        let added: Vec<_> = new.iter().filter(|p| !old.iter().any(|o| o["id"] == p["id"])).collect();
        if added.len() != 1 || added[0]["name"] != selected {
            return Err(refused("candidate must add exactly the requested local application package"));
        }
        let mut members = self.targets["members"].as_array().unwrap().clone();
        members.push(added[0]["id"].clone());
        members.sort_by_key(Value::to_string);
        let mut actual = candidate.targets["members"].as_array().unwrap().clone();
        actual.sort_by_key(Value::to_string);
        if members != actual {
            return Err(refused("candidate membership is not precisely old members plus the requested member"));
        }
        self.admit_dependencies(candidate, selected, true)
    }
    fn admit_dependencies(&self, candidate: &Self, selected: &str, member: bool) -> Result<String> {
        let refused = |m| Error::new(Kind::Graph, None, m);
        for (id, p) in &self.packages {
            if candidate.packages.get(id) != Some(p) {
                return Err(refused("baseline locked package version/source/checksum moved or disappeared"));
            }
        }
        if !self.edges.is_subset(&candidate.edges) {
            return Err(refused("existing named/target-kind dependency edge was lost"));
        }
        let halcyon: Vec<_> = candidate.packages.iter().filter(|(_, p)| p["name"] == "halcyon-rs").collect();
        if halcyon.len() != 1
            || halcyon[0].1["version"] != HALCYON
            || halcyon[0].1["source"] != "registry+https://github.com/rust-lang/crates.io-index"
            || halcyon[0].1["checksum"] != CHECKSUM
        {
            return Err(refused("exact canonical Halcyon package/checksum not resolved"));
        }
        let hid = halcyon[0].0;
        let selected_ids: Vec<_> = candidate
            .packages
            .iter()
            .filter(|(_, p)| p["name"] == selected && p["source"].is_null())
            .map(|(id, _)| id)
            .collect();
        if selected_ids.len() != 1 {
            return Err(refused("selected package graph identity is ambiguous"));
        }
        let mut reachable = BTreeSet::from([if member { selected_ids[0].clone() } else { hid.clone() }]);
        loop {
            let len = reachable.len();
            for (from, _, _, to) in &candidate.edges {
                if reachable.contains(from) {
                    reachable.insert(to.clone());
                }
            }
            if len == reachable.len() {
                break;
            }
        }
        if candidate.packages.keys().any(|id| !self.packages.contains_key(id) && !reachable.contains(id)) {
            return Err(refused("new package is not attributable to the selected Halcyon dependency"));
        }
        for edge in candidate.edges.difference(&self.edges) {
            if !(reachable.contains(&edge.0) || &edge.0 == selected_ids[0] && &edge.3 == hid) {
                return Err(refused("unrelated existing package acquired a dependency edge"));
            }
        }
        let bindings: Vec<_> = candidate
            .edges
            .iter()
            .filter(|e| &e.0 == selected_ids[0] && &e.3 == hid)
            .map(|e| e.1.clone())
            .collect();
        if bindings.len() != 1 {
            return Err(refused("actual selected Halcyon library binding is ambiguous"));
        }
        Ok(bindings[0].clone())
    }
}

pub(super) struct Resolution {
    pub graph:          Graph,
    pub lock:           Vec<u8>,
    pub module:         Vec<u8>,
    pub added_packages: usize,
    pub added_edges:    usize,
    pub _projection:    tempfile::TempDir,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_unrelated_locked_package_movement_is_refused() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        let original = temp.path().join("original");
        let candidate = temp.path().join("candidate");
        for root in [&original, &candidate] {
            fs::create_dir_all(root.join("src")).unwrap();
            fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
            fs::write(
                root.join("Cargo.toml"),
                "[package]\nname=\"pin-owner\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[workspace]\n[dependencies]\nautocfg=\"1.5\"\n",
            )
            .unwrap();
        }
        let tools = Tools::for_project(&original, Some(crate::RUST)).unwrap();
        let command = |root: &Path, args: &[&str]| {
            let v = tools.command_offline(true).current_dir(root).args(args).output().unwrap();
            assert!(v.status.success(), "{}", String::from_utf8_lossy(&v.stderr));
        };
        command(&original, &["generate-lockfile"]);
        command(&original, &["update", "-p", "autocfg", "--precise", "1.5.0"]);
        let lock = fs::read(original.join("Cargo.lock")).unwrap();
        let metadata = tools.project_metadata(&original, true, false, true).unwrap();
        let baseline = Graph::read(&metadata, &original, &lock).unwrap();
        fs::copy(original.join("Cargo.lock"), candidate.join("Cargo.lock")).unwrap();
        let mut manifest = fs::read_to_string(candidate.join("Cargo.toml")).unwrap();
        manifest.push_str("halcyon-rs=\"=0.280.0-beta\"\n");
        fs::write(candidate.join("Cargo.toml"), manifest).unwrap();
        let metadata = tools.project_metadata(&candidate, true, false, false).unwrap();
        let kept = Graph::read(&metadata, &candidate, &fs::read(candidate.join("Cargo.lock")).unwrap()).unwrap();
        assert_eq!(baseline.admit(&kept, "pin-owner").unwrap(), "halcyon");
        command(&candidate, &["update", "-p", "autocfg", "--precise", "1.5.1"]);
        let metadata = tools.project_metadata(&candidate, true, false, true).unwrap();
        let moved = Graph::read(&metadata, &candidate, &fs::read(candidate.join("Cargo.lock")).unwrap()).unwrap();
        assert_eq!(baseline.admit(&moved, "pin-owner").unwrap_err().kind, Kind::Graph);
        assert_eq!(fs::read(original.join("Cargo.lock")).unwrap(), lock);
    }
}
pub(super) fn resolve(project: &Project, tools: &Tools, options: &AdoptOptions) -> Result<Resolution> {
    let workspace = &project.workspace;
    let temp = tempfile::Builder::new()
        .prefix("halcyon-adopt-plan-")
        .tempdir_in("/private/tmp")
        .map_err(|e| error(&workspace.root, e.to_string()))?;
    let original_common = temp.path().join("original");
    let candidate_common = temp.path().join("candidate");
    let (_, graph, baseline_lock) = workspace.baseline(&original_common, tools, options)?;
    if project.already {
        graph.admit(&graph, &options.package)?;
        project.revalidate(tools, options)?;
        return Ok(Resolution {
            graph,
            lock: baseline_lock,
            module: Vec::new(),
            added_packages: 0,
            added_edges: 0,
            _projection: temp,
        });
    }
    let candidate = project.copy_to(&candidate_common)?;
    fs::write(candidate.join("Cargo.lock"), &baseline_lock).map_err(|e| error(&candidate, e.to_string()))?;
    for (path, bytes) in [(&project.source, &project.patched_source), (&project.manifest, &project.patched_manifest)] {
        let target = candidate_common.join(path.strip_prefix(&workspace.common).unwrap());
        fs::write(&target, bytes).map_err(|e| error(&target, e.to_string()))?;
    }
    let module = candidate_common.join(project.module.strip_prefix(&workspace.common).unwrap());
    fs::create_dir(&module).map_err(|e| error(&module, e.to_string()))?;
    // Rust contents do not participate in metadata. The final adapter is installed before locked validation.
    fs::write(module.join("mod.rs"), include_bytes!("../../templates/desktop/src/app.rs")).map_err(|e| error(&module, e.to_string()))?;
    let metadata = tools.project_metadata(&candidate, options.offline, false, false)?;
    let lock = fs::read(candidate.join("Cargo.lock")).map_err(|e| error(&candidate, e.to_string()))?;
    let proposed = Graph::read(&metadata, &candidate_common, &lock)?;
    let binding = graph.admit(&proposed, &options.package)?;
    let module_bytes = include_str!("../../templates/desktop/src/app.rs")
        .replacen("use halcyon::{", &format!("use {binding}::{{"), 1)
        .replacen("pub fn run()", "pub(crate) fn run()", 1)
        .into_bytes();
    fs::write(module.join("mod.rs"), &module_bytes).map_err(|e| error(&module, e.to_string()))?;
    let locked = tools.project_metadata(&candidate, options.offline, false, true)?;
    if Graph::read(&locked, &candidate_common, &lock)? != proposed
        || fs::read(candidate.join("Cargo.lock")).map_err(|e| error(&candidate, e.to_string()))? != lock
    {
        return Err(error(&candidate, "locked candidate graph/lock changed"));
    }
    project.revalidate(tools, options)?;
    Ok(Resolution {
        added_packages: proposed.packages.len() - graph.packages.len(),
        added_edges: proposed.edges.len() - graph.edges.len(),
        graph: proposed,
        lock,
        module: module_bytes,
        _projection: temp,
    })
}
