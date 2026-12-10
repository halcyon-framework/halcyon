use super::{
    AdoptOptions,
    project::{FileState, Graph, Resolution, Workspace},
};
use crate::{
    CreateError as Error, CreateOptions, ErrorKind as Kind, HALCYON, Profile, Result,
    cargo::Tools,
    native::{self, Directory},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

fn refused(path: &Path, message: impl Into<String>) -> Error {
    Error::new(Kind::Workspace, Some(path.to_path_buf()), message)
}
pub(super) struct Member {
    pub workspace:        Workspace,
    pub destination:      PathBuf,
    pub manifest:         PathBuf,
    pub manifest_before:  FileState,
    pub patched_manifest: Vec<u8>,
    pub files:            BTreeMap<PathBuf, Vec<u8>>,
    pub already:          bool,
    parent:               Directory,
}
impl Member {
    pub fn revalidate(&self, tools: &Tools, options: &AdoptOptions) -> Result<()> {
        self.workspace.revalidate(tools, options)?;
        if !self.parent.unchanged() || FileState::read(&self.manifest)?.as_ref() != Some(&self.manifest_before) {
            return Err(Error::new(Kind::ChangedInput, Some(self.manifest.clone()), "member parent or exact workspace manifest changed"));
        }
        if !self.already {
            native::absent(&self.destination)?;
        }
        Ok(())
    }
}

fn relative(path: &Path, allow_root: bool) -> Result<()> {
    if path.as_os_str().is_empty() || (!allow_root || path != Path::new(".")) && path.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(refused(path, "expected an unambiguous relative workspace path without traversal"));
    }
    Ok(())
}
fn files(options: &AdoptOptions) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut create = CreateOptions::desktop(PathBuf::new(), options.package.clone());
    create.profile = options.profile;
    create.validate()?;
    let mut files: BTreeMap<_, _> = crate::render(&create)
        .into_iter()
        .filter(|(p, _)| *p != "rust-toolchain.toml")
        .map(|(p, b)| (PathBuf::from(p), b))
        .collect();
    let path = PathBuf::from("Cargo.toml");
    let mut manifest = std::str::from_utf8(&files[&path])
        .map_err(|e| refused(&path, e.to_string()))?
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| refused(&path, e.to_string()))?;
    manifest.remove("workspace");
    files.insert(path, manifest.to_string().into_bytes());
    let name = &options.package;
    let instructions = match options.profile {
        Profile::Desktop => format!(
            "# {name}\n\nOrdinary native application member. Its source belongs to this application.\nUse the existing workspace toolchain and shared Cargo.lock. From the workspace root:\n\n```sh\ncargo build --locked -p {name} --bin {name}\ncargo run --locked -p {name} --bin {name}\n```\n\nThe other workspace packages keep their own startup and sources.\n"
        ),
        Profile::Web => {
            let stem = name.replace('-', "_");
            let html = crate::shell_quote(options.member.as_ref().unwrap().join("index.html").as_os_str());
            format!(
                "# {name}\n\nWeb application member using the existing workspace toolchain and shared Cargo.lock.\nUse the installed wasm32-unknown-unknown target, CMake and wasm-bindgen CLI exactly 0.2.127.\nFrom the workspace root:\n\n```sh\nCMAKE=cmake cargo build --locked -p {name} --target wasm32-unknown-unknown --target-dir target --lib\nwasm-bindgen --target web --out-dir target/web --out-name {stem} target/wasm32-unknown-unknown/debug/{stem}.wasm\ncp {html} target/web/index.html\npython3 -m http.server 8000 --bind 127.0.0.1 --directory target/web\n```\n\nOpen http://127.0.0.1:8000/ in a WebGPU-capable browser. The HTML imports {stem}.js.\nThese commands do not install tools or change the other packages' startup.\n"
            )
        }
    };
    files.insert(PathBuf::from("README.md"), instructions.into_bytes());
    Ok(files)
}
fn write_files(root: &Path, files: &BTreeMap<PathBuf, Vec<u8>>) -> Result<()> {
    fs::create_dir(root).map_err(|e| refused(root, e.to_string()))?;
    for (path, bytes) in files {
        let target = root.join(path);
        fs::create_dir_all(target.parent().unwrap()).map_err(|e| refused(&target, e.to_string()))?;
        fs::write(&target, bytes).map_err(|e| refused(&target, e.to_string()))?;
    }
    Ok(())
}
fn package<'a>(metadata: &'a Value, path: &Path) -> Option<&'a Value> {
    metadata["packages"]
        .as_array()?
        .iter()
        .find(|p| p["manifest_path"].as_str().map(Path::new) == Some(path))
}
fn validate_package(metadata: &Value, path: &Path, options: &AdoptOptions) -> Result<()> {
    let package = package(metadata, path).ok_or_else(|| refused(path, "requested member is not in the owning workspace; exclusions are not removed"))?;
    if package["name"] != options.package || !metadata["workspace_members"].as_array().unwrap().contains(&package["id"]) {
        return Err(refused(path, "occupied path has a different package or workspace identity"));
    }
    if metadata["packages"].as_array().unwrap().iter().filter(|p| p["name"] == options.package).count() != 1 {
        return Err(refused(path, "member package name collides in the actual resolved Cargo graph"));
    }
    let target = match options.profile {
        Profile::Desktop => options.package.clone(),
        Profile::Web => options.package.replace('-', "_"),
    };
    let targets: Vec<_> = package["targets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| {
            t["name"] == target
                && match options.profile {
                    Profile::Desktop => t["kind"] == serde_json::json!(["bin"]),
                    Profile::Web => t["crate_types"]
                        .as_array()
                        .is_some_and(|k| k.contains(&serde_json::json!("cdylib")) && k.contains(&serde_json::json!("rlib"))),
                }
        })
        .collect();
    let dependencies: Vec<_> = package["dependencies"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["name"] == "halcyon-rs")
        .collect();
    if targets.len() != 1
        || dependencies.len() != 1
        || dependencies.iter().any(|d| {
            !d["kind"].is_null()
                || !d["target"].is_null()
                || d["req"] != format!("={HALCYON}")
                || d["source"] != "registry+https://github.com/rust-lang/crates.io-index"
                || !d["path"].is_null()
        })
    {
        return Err(refused(path, "member target/profile or exact ordinary registry dependency is not satisfied"));
    }
    Ok(())
}

// Cargo counts candidate binaries before required-feature admission. One default-run
// declaration selects its name across default packages; two declarations do not.
#[derive(Debug, PartialEq, Eq)]
enum Launch {
    Unique(Value),
    Unavailable(String),
}
fn launch(metadata: &Value, common: &Path) -> Result<Launch> {
    let defaults = metadata["workspace_default_members"]
        .as_array()
        .ok_or_else(|| refused(common, "Cargo default package identities unavailable"))?;
    let packages: Vec<_> = metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| defaults.contains(&p["id"]))
        .collect();
    let declarations: Vec<_> = packages.iter().filter_map(|p| p["default_run"].as_str()).collect();
    let mut binaries = Vec::new();
    for p in packages {
        for t in p["targets"].as_array().unwrap().iter().filter(|t| t["kind"] == serde_json::json!(["bin"])) {
            if declarations.len() != 1 || t["name"] == declarations[0] {
                let manifest = Path::new(p["manifest_path"].as_str().unwrap())
                    .strip_prefix(common)
                    .map_err(|_| refused(common, "root launch package cannot be mapped"))?;
                let mut target = t.clone();
                let source = Path::new(t["src_path"].as_str().unwrap())
                    .strip_prefix(common)
                    .map_err(|_| refused(common, "root launch source cannot be mapped"))?;
                target["src_path"] = serde_json::json!(source);
                binaries.push(serde_json::json!({"package":p["name"],"version":p["version"],"manifest":manifest,"target":target}));
            }
        }
    }
    if binaries.len() == 1 {
        Ok(Launch::Unique(binaries.remove(0)))
    } else {
        Ok(Launch::Unavailable(format!(
            "{} candidate binaries, {} default-run declarations: {}",
            binaries.len(),
            declarations.len(),
            serde_json::json!(binaries)
        )))
    }
}
fn preserve_launch(original: &Value, original_common: &Path, candidate: &Value, candidate_common: &Path) -> Result<()> {
    let before = launch(original, original_common)?;
    let after = launch(candidate, candidate_common)?;
    if matches!(before, Launch::Unique(_)) && before != after {
        return Err(refused(
            candidate_common,
            format!(
                "root cargo run would change: original {before:?}; candidate {after:?}; supply --default-member with the exact existing paths to preserve the original launch"
            ),
        ));
    }
    Ok(())
}
fn default_members(document: &mut toml_edit::DocumentMut, workspace: &Workspace, options: &AdoptOptions) -> Result<()> {
    if options.default_members.is_empty() {
        return Ok(());
    }
    let mut seen = BTreeSet::new();
    let mut values = Vec::new();
    for path in &options.default_members {
        relative(path, true)?;
        let manifest = workspace.root.join(path).join("Cargo.toml");
        let old = package(&workspace.metadata, &manifest).ok_or_else(|| refused(&manifest, "default preservation must name an exact existing member path"))?;
        if !workspace.metadata["workspace_members"].as_array().unwrap().contains(&old["id"]) || !seen.insert(old["id"].to_string()) {
            return Err(refused(&manifest, "default preservation contains a non-member or duplicate identity"));
        }
        values.push(path.to_str().ok_or_else(|| refused(path, "default member path is not UTF-8"))?);
    }
    let existing = document["workspace"]
        .get("default-members")
        .and_then(toml_edit::Item::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>());
    if existing.as_ref() == Some(&values) {
        return Ok(());
    }
    let mut array = toml_edit::Array::new();
    for value in values {
        array.push(value);
    }
    document["workspace"]["default-members"] = toml_edit::value(array);
    Ok(())
}

pub(super) fn prepare(options: &AdoptOptions, tools: &Tools) -> Result<(Member, Resolution)> {
    let workspace = Workspace::capture(options, tools)?;
    let path = options.member.as_ref().ok_or_else(|| refused(&workspace.root, "member path is required"))?;
    relative(path, false)?;
    let destination = workspace.root.join(path);
    let parent_path = destination.parent().unwrap();
    if parent_path.canonicalize().ok().as_deref() != Some(parent_path) {
        return Err(refused(parent_path, "member parent must exist without linked or ambiguous relative components"));
    }
    let parent = Directory::open(parent_path)?;
    let staging = Directory::open(Path::new("/private/tmp"))?;
    super::transaction::qualify_member_staging(&staging, &workspace.root)?;
    if staging.identity.device != parent.identity.device {
        return Err(refused(parent_path, "member parent cannot use the same-filesystem external stage"));
    }
    let manifest = workspace.root.join("Cargo.toml");
    let manifest_before = FileState::read(&manifest)?.ok_or_else(|| refused(&manifest, "owning workspace manifest is absent"))?;
    let mut document = std::str::from_utf8(&manifest_before.bytes)
        .map_err(|e| refused(&manifest, e.to_string()))?
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| refused(&manifest, e.to_string()))?;
    if document.get("workspace").and_then(toml_edit::Item::as_table_like).is_none() {
        return Err(refused(&manifest, "member placement requires an already explicit Cargo workspace"));
    }
    let exists = match fs::symlink_metadata(&destination) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => true,
        Ok(_) => return Err(refused(&destination, "occupied member path is not an ordinary directory")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(refused(&destination, e.to_string())),
    };
    let files = if exists { BTreeMap::new() } else { files(options)? };
    if exists {
        validate_package(&workspace.metadata, &destination.join("Cargo.toml"), options)?;
    } else if workspace.metadata["packages"].as_array().unwrap().iter().any(|p| p["name"] == options.package) {
        return Err(refused(&destination, "requested package name already belongs to an existing package"));
    }
    let temp = tempfile::Builder::new()
        .prefix("halcyon-adopt-plan-")
        .tempdir_in("/private/tmp")
        .map_err(|e| refused(&workspace.root, e.to_string()))?;
    let original_common = temp.path().join("original");
    let candidate_common = temp.path().join("candidate");
    let (baseline, graph, baseline_lock) = workspace.baseline(&original_common, tools, options)?;
    default_members(&mut document, &workspace, options)?;
    if exists {
        validate_package(&baseline, &original_common.join(destination.strip_prefix(&workspace.common).unwrap()).join("Cargo.toml"), options)?;
        if document.to_string().as_bytes() != manifest_before.bytes {
            return Err(refused(&manifest, "existing member is a no-op; requested defaults are not already satisfied"));
        }
        graph.admit(&graph, &options.package)?;
        let member = Member {
            workspace,
            destination,
            manifest,
            patched_manifest: manifest_before.bytes.clone(),
            manifest_before,
            files,
            already: true,
            parent,
        };
        member.revalidate(tools, options)?;
        return Ok((
            member,
            Resolution {
                graph,
                lock: baseline_lock,
                module: Vec::new(),
                added_packages: 0,
                added_edges: 0,
                _projection: temp,
            },
        ));
    }
    let candidate = workspace.copy_to(&candidate_common)?;
    let staged = candidate_common.join(destination.strip_prefix(&workspace.common).unwrap());
    write_files(&staged, &files)?;
    fs::write(candidate.join("Cargo.lock"), &baseline_lock).map_err(|e| refused(&candidate, e.to_string()))?;
    // Let Cargo evaluate the unchanged membership rules before adding a literal.
    let discovered = tools.project_metadata(&candidate, options.offline, true, true)?;
    if package(&discovered, &staged.join("Cargo.toml")).is_none() {
        // An excluded descendant is an independent Cargo root. Do not counteract
        // that existing boundary by forcing a literal member over the exclusion.
        if let Ok(local) = tools.project_metadata(&staged, options.offline, true, true) {
            if local["workspace_root"].as_str().map(Path::new) == Some(staged.as_path()) {
                return Err(refused(&destination, "existing Cargo exclusion makes this path independent; exclusions are not overridden"));
            }
        }
        let members = &mut document["workspace"]["members"];
        if members.is_none() {
            *members = toml_edit::value(toml_edit::Array::new());
        }
        members
            .as_array_mut()
            .ok_or_else(|| refused(&manifest, "workspace members are not an ordinary array"))?
            .push(path.to_str().ok_or_else(|| refused(path, "member path is not UTF-8"))?);
    }
    let patched_manifest = document.to_string().into_bytes();
    fs::write(candidate.join("Cargo.toml"), &patched_manifest).map_err(|e| refused(&candidate, e.to_string()))?;
    let metadata = tools.project_metadata(&candidate, options.offline, false, false)?;
    validate_package(&metadata, &staged.join("Cargo.toml"), options)?;
    preserve_launch(&baseline, &original_common, &metadata, &candidate_common)?;
    let lock = fs::read(candidate.join("Cargo.lock")).map_err(|e| refused(&candidate, e.to_string()))?;
    let proposed = Graph::read(&metadata, &candidate_common, &lock)?;
    graph.admit_member(&proposed, &options.package)?;
    let locked = tools.project_metadata(&candidate, options.offline, false, true)?;
    if Graph::read(&locked, &candidate_common, &lock)? != proposed
        || fs::read(candidate.join("Cargo.lock")).map_err(|e| refused(&candidate, e.to_string()))? != lock
    {
        return Err(refused(&candidate, "locked member graph or shared lock changed"));
    }
    let member = Member {
        workspace,
        destination,
        manifest,
        manifest_before,
        patched_manifest,
        files,
        already: false,
        parent,
    };
    member.revalidate(tools, options)?;
    Ok((
        member,
        Resolution {
            added_packages: proposed.packages.len() - graph.packages.len(),
            added_edges: proposed.edges.len() - graph.edges.len(),
            graph: proposed,
            lock,
            module: Vec::new(),
            _projection: temp,
        },
    ))
}
