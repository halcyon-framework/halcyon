use super::{KnownRelease, ManagedUpdate, ObservedInstallation, Result, UpdateError, hash, selection};
use crate::{
    native::{self, Directory},
    package::{self, FileStamp, Input, Tree},
};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::{Path, PathBuf},
};
use tough::schema::{Root, Signed, Snapshot, Targets, Timestamp as TimestampRole};

fn failure(message: impl Into<String>) -> UpdateError {
    UpdateError::State(message.into())
}
fn id(directory: &Directory) -> [u64; 2] {
    [directory.identity.device, directory.identity.inode]
}
fn protect(directory: &Directory) -> Result<()> {
    let m = fs::symlink_metadata(&directory.path)?;
    if !directory.unchanged() || directory.path.canonicalize()? != directory.path || m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0 {
        return Err(failure(format!("{} is not the bound private owner directory", directory.path.display())));
    }
    Ok(())
}
fn names(directory: &Directory) -> Result<BTreeSet<String>> {
    protect(directory)?;
    fs::read_dir(&directory.path)?
        .map(|e| {
            e.map_err(UpdateError::from)
                .and_then(|e| e.file_name().into_string().map_err(|_| failure("non-UTF-8 protected entry")))
        })
        .collect()
}
fn exact(directory: &Directory, expected: &[&str]) -> Result<()> {
    if names(directory)? != expected.iter().map(|s| s.to_string()).collect() {
        return Err(UpdateError::Interrupted(directory.retained_path()));
    }
    Ok(())
}
fn private_file(directory: &Directory, name: &str) -> Result<(File, FileStamp)> {
    let (_, file) = directory
        .open_regular(name)?
        .ok_or_else(|| failure(format!("required protected {name} is absent; not reinitialized")))?;
    let m = file.metadata()?;
    if m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o777 != 0o600 {
        return Err(failure(format!("protected {name} ownership/mode refused")));
    }
    let stamp = FileStamp::read(directory, name)?;
    if crate::native::Identity::of(&m) != stamp.identity {
        return Err(failure("protected file replaced during admission"));
    }
    Ok((file, stamp))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Saved {
    schema_version:    u32,
    binding:           ManagedUpdate,
    root_id:           [u64; 2],
    stages_id:         [u64; 2],
    observed_revision: u64,
    observed_version:  String,
    credible_clock:    Timestamp,
    roles:             BTreeMap<String, String>,
    versions:          BTreeMap<String, u64>,
    digests:           BTreeMap<String, String>,
    pub(super) known:  BTreeMap<u64, KnownRelease>,
}

fn role_version(name: &str, data: &str) -> Result<u64> {
    let invalid = |e: serde_json::Error| failure(format!("protected {name} cannot be decoded: {e}"));
    let version = match name {
        "root.json" => {
            let root: Signed<Root> = serde_json::from_str(data).map_err(invalid)?;
            root.signed
                .verify_role(&root)
                .map_err(|e| failure(format!("protected root signature refused: {e}")))?;
            root.signed.version.get()
        }
        "timestamp.json" => serde_json::from_str::<Signed<TimestampRole>>(data).map_err(invalid)?.signed.version.get(),
        "snapshot.json" => serde_json::from_str::<Signed<Snapshot>>(data).map_err(invalid)?.signed.version.get(),
        _ => serde_json::from_str::<Signed<Targets>>(data).map_err(invalid)?.signed.version.get(),
    };
    Ok(version)
}
fn checkpoints(roles: &BTreeMap<String, String>) -> Result<(BTreeMap<String, u64>, BTreeMap<String, String>, Timestamp)> {
    if !roles.contains_key("root.json") {
        return Err(failure("highest protected root is absent"));
    }
    let clock: Timestamp = serde_json::from_str(roles.get("latest_known_time.json").ok_or_else(|| failure("credible clock is absent"))?)
        .map_err(|e| failure(format!("credible clock corrupt: {e}")))?;
    let mut versions = BTreeMap::new();
    let mut digests = BTreeMap::new();
    for (name, data) in roles {
        if !name.ends_with(".json") || name.contains(['/', '\\']) || matches!(name.as_str(), "." | "..") || name.contains(char::is_control) {
            return Err(failure("invalid protected role filename"));
        }
        if name != "latest_known_time.json" {
            versions.insert(name.clone(), role_version(name, data)?);
        }
        digests.insert(name.clone(), hash(data.as_bytes()));
    }
    Ok((versions, digests, clock))
}
impl Saved {
    fn validate(&self) -> Result<()> {
        let (versions, digests, clock) = checkpoints(&self.roles)?;
        if self.schema_version != 1
            || versions != self.versions
            || digests != self.digests
            || clock != self.credible_clock
            || self.observed_revision == 0
            || !selection::canonical_version(&self.observed_version)
            || self.known.iter().any(|(r, k)| {
                *r != k.installer_revision
                    || *r == 0
                    || k.archive_length == 0
                    || !selection::valid_hash(&k.archive_sha256)
                    || !selection::canonical_version(&k.application_version)
            })
        {
            return Err(failure("version, digest, clock or release checkpoint is corrupt; no reset performed"));
        }
        Ok(())
    }
    fn refresh(&mut self, roles: BTreeMap<String, String>) -> Result<()> {
        let (versions, digests, clock) = checkpoints(&roles)?;
        if versions["root.json"] < self.versions["root.json"] || clock < self.credible_clock {
            return Err(failure("verified root/clock progress regressed"));
        }
        self.roles = roles;
        self.versions = versions;
        self.digests = digests;
        self.credible_clock = clock;
        self.validate()
    }
}

pub(super) fn initialize(config: &ManagedUpdate, installed: &ObservedInstallation, bootstrap: &Path) -> Result<()> {
    let (source, bytes) = Input::record(bootstrap)?;
    if source.path.starts_with(&config.repository) || source.path.starts_with(&config.state) {
        return Err(UpdateError::Configuration("bootstrap must be out of band from repository and protected state".into()));
    }
    let root = String::from_utf8(bytes).map_err(|e| failure(e.to_string()))?;
    role_version("root.json", &root)?;
    let clock = Timestamp::now();
    let roles: BTreeMap<_, _> = [
        ("root.json".into(), root),
        ("latest_known_time.json".into(), serde_json::to_string(&clock).map_err(|e| failure(e.to_string()))?),
    ]
    .into_iter()
    .collect();
    let parent = package::parent(&config.state)?;
    native::absent(&config.state)?;
    let (temporary, directory) = parent.temporary(".halcyon-update-init-")?;
    // Failed or interrupted bootstrap work remains identifiable; it is never adopted on check.
    let stages = directory.create_directory("stages")?;
    directory.write_new_mode("lock", b"", 0o600)?;
    let (versions, digests, credible_clock) = checkpoints(&roles)?;
    let saved = Saved {
        schema_version: 1,
        binding: config.clone(),
        root_id: id(&directory),
        stages_id: id(&stages),
        observed_revision: installed.installer_revision,
        observed_version: installed.application_version.clone(),
        credible_clock,
        roles,
        versions,
        digests,
        known: BTreeMap::new(),
    };
    saved.validate()?;
    let bytes = serde_json::to_vec(&saved).map_err(|e| failure(e.to_string()))?;
    directory.write_new_mode("checkpoint.json", &bytes, 0o600)?;
    stages.file.sync_all()?;
    directory.file.sync_all()?;
    source.revalidate()?;
    exact(&directory, &["lock", "checkpoint.json", "stages"])?;
    if !parent.unchanged() || config.state.parent().and_then(|p| p.canonicalize().ok()).as_ref() != Some(&parent.path) {
        return Err(UpdateError::Interrupted(directory.retained_path()));
    }
    native::publish(&parent, &temporary, &parent, config.state.file_name().ok_or_else(|| failure("state has no final name"))?)?;
    parent.file.sync_all()?;
    let final_root = Directory::open(&config.state)?;
    if id(&final_root) != saved.root_id || final_root.read_regular("checkpoint.json")?.map(|(_, b)| b) != Some(bytes) {
        return Err(UpdateError::Interrupted(config.state.clone()));
    }
    Ok(())
}

pub(super) struct Store {
    pub(super) directory: Directory,
    pub(super) saved:     Saved,
    checkpoint:           FileStamp,
    lock:                 FileStamp,
    _lock_file:           File,
}
impl Store {
    pub(super) fn open(config: &ManagedUpdate, installed: &ObservedInstallation) -> Result<Self> {
        let directory = Directory::open(&config.state).map_err(|e| failure(format!("{}; explicit initialization/recovery required", e)))?;
        protect(&directory)?;
        let (lock_file, lock) = private_file(&directory, "lock")?;
        if unsafe { libc::flock(lock_file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let e = std::io::Error::last_os_error();
            return Err(if e.kind() == std::io::ErrorKind::WouldBlock { UpdateError::Busy } else { e.into() });
        }
        if names(&directory)?.contains("operation") {
            return Err(UpdateError::Interrupted(directory.path.join("operation")));
        }
        exact(&directory, &["checkpoint.json", "lock", "stages"])?;
        let (_, checkpoint) = private_file(&directory, "checkpoint.json")?;
        let (_, bytes) = directory.read_regular("checkpoint.json")?.ok_or_else(|| failure("checkpoint is absent"))?;
        if hash(&bytes) != checkpoint.sha256 {
            return Err(failure("checkpoint changed during read"));
        }
        let mut saved: Saved = serde_json::from_slice(&bytes).map_err(|e| failure(format!("checkpoint cannot be decoded; no reset: {e}")))?;
        saved.validate()?;
        if saved.binding != *config || saved.root_id != id(&directory) {
            return Err(failure("protected source/configuration/install owner binding changed"));
        }
        let stages = Directory::open(&directory.path.join("stages"))?;
        protect(&stages)?;
        if id(&stages) != saved.stages_id {
            return Err(failure("protected content-staging directory changed"));
        }
        if Timestamp::now() < saved.credible_clock {
            return Err(UpdateError::ClockWentBackward);
        }
        if installed.installer_revision < saved.observed_revision
            || (installed.installer_revision == saved.observed_revision && installed.application_version != saved.observed_version)
        {
            return Err(UpdateError::Observation("installed version/revision regressed or was repurposed".into()));
        }
        saved.observed_revision = installed.installer_revision;
        saved.observed_version = installed.application_version.clone();
        let store = Self {
            directory,
            saved,
            checkpoint,
            lock,
            _lock_file: lock_file,
        };
        store.revalidate()?;
        Ok(store)
    }
    pub(super) fn revalidate(&self) -> Result<()> {
        protect(&self.directory)?;
        if FileStamp::read(&self.directory, "checkpoint.json")? != self.checkpoint || FileStamp::read(&self.directory, "lock")? != self.lock {
            return Err(failure("bound protected checkpoint/lock identity or bytes changed"));
        }
        let stages = Directory::open(&self.directory.path.join("stages"))?;
        protect(&stages)?;
        if id(&stages) != self.saved.stages_id {
            return Err(failure("content stage parent changed"));
        }
        Ok(())
    }
    pub(super) fn stages(&self) -> Result<Directory> {
        self.revalidate()?;
        Ok(Directory::open(&self.directory.path.join("stages"))?)
    }
    pub(super) fn root(&self) -> Result<&str> {
        self.saved
            .roles
            .get("root.json")
            .map(String::as_str)
            .ok_or_else(|| failure("protected root absent"))
    }
    pub(super) fn begin(&self) -> Result<Operation> {
        self.revalidate()?;
        exact(&self.directory, &["checkpoint.json", "lock", "stages"])?;
        let directory = self.directory.create_directory("operation")?;
        let roles = directory.create_directory("roles")?;
        for (name, data) in &self.saved.roles {
            roles.write_new_mode(name, data.as_bytes(), 0o600)?;
        }
        roles.file.sync_all()?;
        directory.file.sync_all()?;
        self.directory.file.sync_all()?;
        Ok(Operation { directory, roles, tree: None })
    }
}

pub(super) struct Operation {
    pub(super) directory: Directory,
    pub(super) roles:     Directory,
    tree:                 Option<Tree>,
}
impl Operation {
    pub(super) fn checkpoint(&mut self, store: &mut Store) -> Result<()> {
        protect(&self.directory)?;
        protect(&self.roles)?;
        store.revalidate()?;
        let mut roles = BTreeMap::new();
        let mut allowed = BTreeSet::from([PathBuf::new()]);
        for name in names(&self.roles)? {
            let (_, file) = self.roles.open_regular(&name)?.ok_or_else(|| failure("verified role disappeared"))?;
            file.sync_all()?;
            let (_, data) = self.roles.read_regular(&name)?.ok_or_else(|| failure("verified role disappeared"))?;
            roles.insert(name.clone(), String::from_utf8(data).map_err(|e| failure(e.to_string()))?);
            allowed.insert(name.into());
        }
        let mut next = store.saved.clone();
        next.refresh(roles)?;
        let tree = Tree::capture(&self.roles, &allowed)?;
        let bytes = serde_json::to_vec(&next).map_err(|e| failure(e.to_string()))?;
        exact(&self.directory, &["roles"])?;
        self.directory.write_new_mode("checkpoint-next.json", &bytes, 0o600)?;
        let next_stamp = FileStamp::read(&self.directory, "checkpoint-next.json")?;
        if next_stamp.sha256 != hash(&bytes) {
            return Err(UpdateError::Interrupted(self.directory.retained_path()));
        }
        tree.verify(&self.roles)?;
        store.revalidate()?;
        native::swap_between(&self.directory, "checkpoint-next.json", &store.directory, "checkpoint.json")?;
        self.directory.file.sync_all()?;
        store.directory.file.sync_all()?;
        if FileStamp::read(&store.directory, "checkpoint.json")? != next_stamp || FileStamp::read(&self.directory, "checkpoint-next.json")? != store.checkpoint
        {
            return Err(UpdateError::Interrupted(self.directory.retained_path()));
        }
        self.directory.remove_file("checkpoint-next.json")?;
        self.directory.file.sync_all()?;
        store.saved = next;
        store.checkpoint = next_stamp;
        self.tree = Some(tree);
        Ok(())
    }
    pub(super) fn finish(self, store: &Store) -> Result<()> {
        store.revalidate()?;
        exact(&self.directory, &["roles"])?;
        self.tree
            .ok_or_else(|| UpdateError::Interrupted(self.directory.retained_path()))?
            .remove(&self.directory, "roles")?;
        exact(&self.directory, &[])?;
        store.directory.remove_directory("operation")?;
        store.directory.file.sync_all()?;
        Ok(())
    }
}
