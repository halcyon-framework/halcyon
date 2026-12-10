use super::project::FileState;
use crate::{
    CreateError as Error, ErrorKind as Kind, Result,
    native::{self, Directory, Identity},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(super) enum Change {
    File {
        path:   PathBuf,
        before: Option<FileState>,
        bytes:  Vec<u8>,
    },
    Module {
        path:  PathBuf,
        bytes: Vec<u8>,
    },
    Directory {
        path:  PathBuf,
        files: BTreeMap<PathBuf, Vec<u8>>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_second_write_restores_only_owned_first_swap() {
        for changed_installed in [false, true] {
            let temp = tempfile::tempdir_in("/private/tmp").unwrap();
            let a = temp.path().join("a.rs");
            let b = temp.path().join("b.toml");
            fs::write(&a, b"original source").unwrap();
            fs::write(&b, b"original manifest").unwrap();
            let old_a = FileState::read(&a).unwrap().unwrap();
            let old_b = FileState::read(&b).unwrap().unwrap();
            let mut tx = Transaction::new(vec![
                Change::File {
                    path:   a.clone(),
                    before: Some(old_a.clone()),
                    bytes:  b"candidate source".to_vec(),
                },
                Change::File {
                    path:   b.clone(),
                    before: Some(old_b),
                    bytes:  b"candidate manifest".to_vec(),
                },
            ])
            .unwrap();
            tx.apply_one(0).unwrap();
            assert_eq!(fs::read(&a).unwrap(), b"candidate source");
            if changed_installed {
                fs::write(&a, b"another writer source").unwrap();
            }
            fs::write(&b, b"another writer manifest").unwrap();
            let refused = tx.apply_one(1).unwrap_err();
            let journal = tx.journal.path.clone();
            let result = tx.rollback(refused);
            assert_eq!(fs::read(&b).unwrap(), b"another writer manifest");
            if changed_installed {
                assert_eq!(result.kind, Kind::Recovery);
                assert_eq!(result.path.as_ref(), Some(&journal));
                assert_eq!(fs::read(&a).unwrap(), b"another writer source");
                assert_eq!(fs::read(journal.join("original-0")).unwrap(), b"original source");
                println!("retained recovery: {result}");
                let _retained = temp.keep();
            } else {
                assert_eq!(FileState::read(&a).unwrap().unwrap(), old_a);
                assert!(!journal.exists());
            }
        }
    }
    #[test]
    fn module_conflict_after_first_swap_is_not_removed_or_overwritten() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        let source = temp.path().join("main.rs");
        let module = temp.path().join("halcyon_ui");
        fs::write(&source, b"original").unwrap();
        let original = FileState::read(&source).unwrap().unwrap();
        let mut tx = Transaction::new(vec![
            Change::File {
                path:   source.clone(),
                before: Some(original.clone()),
                bytes:  b"candidate".to_vec(),
            },
            Change::Module {
                path:  module.clone(),
                bytes: b"our module".to_vec(),
            },
        ])
        .unwrap();
        tx.apply_one(0).unwrap();
        fs::create_dir(&module).unwrap();
        fs::write(module.join("foreign"), b"keep").unwrap();
        let error = tx.apply_one(1).unwrap_err();
        tx.rollback(error);
        assert_eq!(FileState::read(&source).unwrap().unwrap(), original);
        assert_eq!(fs::read(module.join("foreign")).unwrap(), b"keep");
        assert!(!module.join("mod.rs").exists());
    }
    #[test]
    fn member_directory_is_staged_outside_globs_and_recovery_keeps_changed_outputs() {
        for changed in [false, true] {
            let temp = tempfile::tempdir_in("/private/tmp").unwrap();
            let root = temp.path();
            fs::create_dir_all(root.join("crates/old/src")).unwrap();
            fs::write(root.join("Cargo.toml"), "[workspace]\nresolver=\"3\"\nmembers=[\"crates/*\"]\n").unwrap();
            fs::write(root.join("crates/old/Cargo.toml"), "[package]\nname=\"old\"\nversion=\"0.1.0\"\nedition=\"2024\"\n").unwrap();
            fs::write(root.join("crates/old/src/main.rs"), "fn main(){}\n").unwrap();
            let mut options = crate::AdoptOptions::member(root.into(), "new-member".into(), "crates/new-member".into());
            options.offline = true;
            options.rust = Some(crate::RUST.into());
            let tools = crate::cargo::Tools::for_project(root, Some(crate::RUST)).unwrap();
            tools.project_metadata(root, true, false, false).unwrap();
            let lock = root.join("Cargo.lock");
            let before = FileState::read(&lock).unwrap().unwrap();
            let member = root.join("crates/new-member");
            let files = BTreeMap::from([
                (PathBuf::from("Cargo.toml"), b"[package]\nname=\"new-member\"\nversion=\"0.1.0\"\nedition=\"2024\"\n".to_vec()),
                (PathBuf::from("src/main.rs"), b"fn main(){}\n".to_vec()),
            ]);
            let mut tx = Transaction::new_member(
                vec![
                    Change::Directory { path: member.clone(), files },
                    Change::File {
                        path:   lock.clone(),
                        before: Some(before.clone()),
                        bytes:  before.bytes.clone(),
                    },
                ],
                root,
            )
            .unwrap();
            assert!(!tx.steps[0].staging.path.starts_with(root));
            tx.steps[0].prepare().unwrap();
            assert!(!member.exists());
            assert_eq!(
                tools.project_metadata(root, true, true, true).unwrap()["workspace_members"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
            tx.steps[0].install().unwrap();
            assert_eq!(
                tools.project_metadata(root, true, true, true).unwrap()["workspace_members"]
                    .as_array()
                    .unwrap()
                    .len(),
                2
            );
            if changed {
                fs::write(member.join("src/main.rs"), b"another writer source").unwrap();
            }
            fs::write(&lock, b"another writer lock").unwrap();
            let error = tx.apply_one(1).unwrap_err();
            let journal = tx.journal.path.clone();
            let result = tx.rollback(error);
            assert_eq!(fs::read(&lock).unwrap(), b"another writer lock");
            if changed {
                assert_eq!(result.kind, Kind::Recovery);
                assert_eq!(result.path.as_ref(), Some(&journal));
                assert_eq!(fs::read(member.join("src/main.rs")).unwrap(), b"another writer source");
                assert_eq!(fs::read(journal.join("original-1")).unwrap(), before.bytes);
                println!("retained member recovery: {result}");
                let _retained = temp.keep();
            } else {
                assert!(!member.exists());
                assert!(!journal.exists());
            }
        }
    }
}
impl Change {
    pub fn path(&self) -> &Path {
        match self {
            Self::File { path, .. } | Self::Module { path, .. } | Self::Directory { path, .. } => path,
        }
    }
}
enum Prepared {
    File(FileState),
    Module(Identity, FileState),
    Directory(OwnedDirectory),
}
struct OwnedDirectory {
    directories: BTreeMap<PathBuf, Identity>,
    files:       BTreeMap<PathBuf, FileState>,
}
impl OwnedDirectory {
    fn create(root: &Directory, files: &BTreeMap<PathBuf, Vec<u8>>) -> Result<Self> {
        let mut directories = BTreeMap::from([(PathBuf::new(), root.identity)]);
        let mut written = BTreeMap::new();
        for (path, bytes) in files {
            if path.components().any(|c| !matches!(c, std::path::Component::Normal(_))) || path.as_os_str().is_empty() {
                return Err(fail(&root.path, "candidate contains an invalid relative output path"));
            }
            let mut relative = PathBuf::new();
            let mut parent = Directory::open(&root.path)?;
            if parent.identity != root.identity {
                return Err(fail(&root.path, "candidate root changed before preparation"));
            }
            for component in path.parent().unwrap().components() {
                let name = component.as_os_str().to_str().ok_or_else(|| fail(path, "output component is not UTF-8"))?;
                relative.push(name);
                parent = if let Some(expected) = directories.get(&relative) {
                    let directory = Directory::open(&root.path.join(&relative))?;
                    if directory.identity != *expected {
                        return Err(fail(&directory.path, "candidate directory changed while preparing"));
                    }
                    directory
                } else {
                    let directory = parent.create_directory(name)?;
                    directories.insert(relative.clone(), directory.identity);
                    directory
                };
            }
            let name = path.file_name().unwrap().to_str().ok_or_else(|| fail(path, "output name is not UTF-8"))?;
            parent.write_new(name, bytes)?;
            let file = bound(&parent, name)?.ok_or_else(|| fail(&parent.path, "candidate file disappeared"))?;
            if file.bytes != *bytes {
                return Err(fail(&parent.path.join(name), "candidate file bytes changed during preparation"));
            }
            written.insert(path.clone(), file);
            parent.file.sync_all().map_err(|e| fail(&parent.path, e.to_string()))?;
        }
        Ok(Self { directories, files: written })
    }
    fn matches(&self, root: &Path) -> Result<bool> {
        for (path, identity) in &self.directories {
            let directory = Directory::open(&root.join(path))?;
            if directory.identity != *identity {
                return Ok(false);
            }
            let expected: BTreeSet<_> = self
                .directories
                .keys()
                .chain(self.files.keys())
                .filter(|p| !p.as_os_str().is_empty() && p.parent() == Some(path.as_path()))
                .map(|p| p.file_name().unwrap().to_os_string())
                .collect();
            let actual: BTreeSet<_> = fs::read_dir(&directory.path)
                .map_err(|e| fail(&directory.path, e.to_string()))?
                .map(|e| e.map(|e| e.file_name()))
                .collect::<std::io::Result<_>>()
                .map_err(|e| fail(&directory.path, e.to_string()))?;
            if expected != actual {
                return Ok(false);
            }
        }
        for (path, file) in &self.files {
            let parent = Directory::open(&root.join(path.parent().unwrap()))?;
            if bound(&parent, path.file_name().unwrap().to_str().unwrap())?.as_ref() != Some(file) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn remove(&self, parent: &Directory, name: &str) -> Result<()> {
        let root = parent.path.join(name);
        if !self.matches(&root)? {
            return Err(fail(&root, "member directory changed; retained"));
        }
        for (path, expected) in &self.files {
            let parent = Directory::open(&root.join(path.parent().unwrap()))?;
            let name = path.file_name().unwrap().to_str().unwrap();
            if bound(&parent, name)?.as_ref() != Some(expected) {
                return Err(fail(&parent.path.join(name), "member file changed before cleanup; retained"));
            }
            parent.remove_file(name)?;
        }
        let mut directories: Vec<_> = self.directories.iter().filter(|(p, _)| !p.as_os_str().is_empty()).collect();
        directories.sort_by_key(|(p, _)| std::cmp::Reverse(p.components().count()));
        for (path, expected) in directories {
            let directory = Directory::open(&root.join(path))?;
            if directory.identity != *expected {
                return Err(fail(&directory.path, "member subdirectory identity changed; retained"));
            }
            Directory::open(directory.path.parent().unwrap())?.remove_directory(path.file_name().unwrap().to_str().unwrap())?;
        }
        let directory = Directory::open(&root)?;
        if Some(&directory.identity) != self.directories.get(Path::new("")) {
            return Err(fail(&root, "member root identity changed; retained"));
        }
        parent.remove_directory(name)
    }
}
struct Step {
    change:    Change,
    parent:    Directory,
    staging:   Directory,
    name:      String,
    temp:      String,
    prepared:  Option<Prepared>,
    installed: bool,
    displaced: Option<FileState>,
}
pub(super) struct Transaction {
    steps:    Vec<Step>,
    journal:  Directory,
    records:  Vec<(String, FileState)>,
    sequence: usize,
}
fn bound(parent: &Directory, name: &str) -> Result<Option<FileState>> {
    Ok(parent.read_regular(name)?.map(|(identity, bytes)| FileState { identity, bytes }))
}
fn fail(path: &Path, message: impl Into<String>) -> Error {
    Error::new(Kind::Recovery, Some(path.to_path_buf()), message)
}

pub(super) fn qualify_member_staging(stage: &Directory, workspace: &Path) -> Result<()> {
    if stage.path.starts_with(workspace) {
        return Err(fail(&stage.path, "cannot prove staging outside Cargo workspace discovery; no project writes"));
    }
    for ancestor in stage.path.ancestors() {
        let manifest = ancestor.join("Cargo.toml");
        match fs::symlink_metadata(&manifest) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => return Err(fail(&manifest, "external staging has an enclosing Cargo root; no project writes")),
            Err(e) => return Err(fail(&manifest, format!("external staging ancestry cannot be qualified: {e}"))),
        }
    }
    if Directory::open(workspace)?.identity.device != stage.identity.device {
        return Err(fail(workspace, "member publication requires proven same-filesystem external staging"));
    }
    Ok(())
}

impl Step {
    fn matches(&self, parent: &Directory, name: &str, prepared: &Prepared) -> Result<bool> {
        match prepared {
            Prepared::File(expected) => Ok(bound(parent, name)?.as_ref() == Some(expected)),
            Prepared::Module(identity, file) => {
                let path = parent.path.join(name);
                let dir = Directory::open(&path)?;
                let names: Vec<_> = fs::read_dir(&path)
                    .map_err(|e| fail(&path, e.to_string()))?
                    .map(|e| e.map(|e| e.file_name()))
                    .collect::<std::io::Result<_>>()
                    .map_err(|e| fail(&path, e.to_string()))?;
                Ok(dir.identity == *identity && names == [std::ffi::OsString::from("mod.rs")] && bound(&dir, "mod.rs")?.as_ref() == Some(file))
            }
            Prepared::Directory(directory) => directory.matches(&parent.path.join(name)),
        }
    }
    fn check_before(&self) -> Result<()> {
        if !self.parent.unchanged() {
            return Err(fail(&self.parent.retained_path(), "bound parent changed"));
        }
        match &self.change {
            Change::File { before, .. } => {
                if &bound(&self.parent, &self.name)? != before {
                    return Err(fail(self.change.path(), "planned file preimage changed"));
                }
            }
            Change::Module { .. } | Change::Directory { .. } => native::absent(self.change.path())?,
        }
        Ok(())
    }
    fn prepare(&mut self) -> Result<()> {
        self.check_before()?;
        self.prepared = Some(match &self.change {
            Change::File { before, bytes, .. } => {
                self.staging
                    .write_new_mode(&self.temp, bytes, before.as_ref().map_or(0o644, |b| b.identity.mode & 0o7777))?;
                Prepared::File(bound(&self.staging, &self.temp)?.ok_or_else(|| fail(&self.staging.path, "written candidate disappeared"))?)
            }
            Change::Module { bytes, .. } => {
                let dir = self.staging.create_directory(&self.temp)?;
                dir.write_new("mod.rs", bytes)?;
                dir.file.sync_all().map_err(|e| fail(&dir.path, e.to_string()))?;
                Prepared::Module(dir.identity, bound(&dir, "mod.rs")?.ok_or_else(|| fail(&dir.path, "candidate module disappeared"))?)
            }
            Change::Directory { files, .. } => {
                let dir = self.staging.create_directory(&self.temp)?;
                let owned = OwnedDirectory::create(&dir, files)?;
                dir.file.sync_all().map_err(|e| fail(&dir.path, e.to_string()))?;
                Prepared::Directory(owned)
            }
        });
        self.staging.file.sync_all().map_err(|e| fail(&self.staging.path, e.to_string()))?;
        Ok(())
    }
    fn install(&mut self) -> Result<()> {
        self.check_before()?;
        if !self.staging.unchanged() || !self.matches(&self.staging, &self.temp, self.prepared.as_ref().unwrap())? {
            return Err(fail(&self.staging.path.join(&self.temp), "prepared candidate changed"));
        }
        if matches!(&self.change, Change::File { before: Some(_), .. }) {
            self.swap()?;
            self.installed = true;
            self.displaced = bound(&self.staging, &self.temp)?;
            if let Change::File { before, .. } = &self.change {
                if &self.displaced != before {
                    return Err(fail(self.change.path(), "displaced preimage changed at atomic swap; recovery required"));
                }
            }
        } else {
            native::publish(&self.staging, &self.temp, &self.parent, std::ffi::OsStr::new(&self.name))?;
            self.installed = true;
        }
        if !self.matches(&self.parent, &self.name, self.prepared.as_ref().unwrap())? {
            return Err(fail(self.change.path(), "installed candidate changed"));
        }
        self.parent.file.sync_all().map_err(|e| fail(&self.parent.path, e.to_string()))?;
        Ok(())
    }
    fn swap(&self) -> Result<()> {
        if self.staging.path == self.parent.path {
            native::swap(&self.parent, &self.temp, &self.name)
        } else {
            native::swap_between(&self.staging, &self.temp, &self.parent, &self.name)
        }
    }
    fn remove_owned(&self, parent: &Directory, name: &str, prepared: &Prepared) -> Result<()> {
        if !parent.unchanged() || !self.matches(parent, name, prepared)? {
            return Err(fail(&parent.retained_path().join(name), "output no longer owned; retained"));
        }
        if let Prepared::Module(..) = prepared {
            let dir = Directory::open(&parent.path.join(name))?;
            dir.remove_file("mod.rs")?;
            parent.remove_directory(name)?;
        } else if let Prepared::Directory(directory) = prepared {
            directory.remove(parent, name)?;
        } else {
            parent.remove_file(name)?;
        }
        Ok(())
    }
    fn rollback(&mut self) -> Result<()> {
        let Some(prepared) = &self.prepared else {
            if fs::symlink_metadata(self.staging.path.join(&self.temp)).is_ok() {
                return Err(fail(&self.staging.path.join(&self.temp), "unbound partial output retained"));
            }
            return Ok(());
        };
        if !self.installed {
            return self.remove_owned(&self.staging, &self.temp, prepared);
        }
        if let Some(displaced) = &self.displaced {
            if !self.parent.unchanged()
                || !self.staging.unchanged()
                || !self.matches(&self.parent, &self.name, prepared)?
                || bound(&self.staging, &self.temp)?.as_ref() != Some(displaced)
            {
                return Err(fail(self.change.path(), "cannot restore over changed output; originals and transaction retained"));
            }
            self.swap()?;
            if bound(&self.parent, &self.name)?.as_ref() != Some(displaced) {
                return Err(fail(self.change.path(), "restored file changed"));
            }
            self.remove_owned(&self.staging, &self.temp, prepared)?;
        } else if matches!(&self.change, Change::File { before: Some(_), .. }) {
            return Err(fail(self.change.path(), "displaced bytes not bound; transaction retained"));
        } else {
            self.remove_owned(&self.parent, &self.name, prepared)?;
        }
        self.installed = false;
        Ok(())
    }
}
impl Transaction {
    pub fn new(changes: Vec<Change>) -> Result<Self> {
        Self::new_in(changes, None)
    }
    pub fn new_member(changes: Vec<Change>, workspace: &Path) -> Result<Self> {
        Self::new_in(changes, Some(workspace))
    }
    fn new_in(changes: Vec<Change>, workspace: Option<&Path>) -> Result<Self> {
        let temp = tempfile::Builder::new()
            .prefix("halcyon-adopt-recovery-")
            .tempdir_in("/private/tmp")
            .map_err(|e| fail(Path::new("/private/tmp"), e.to_string()))?;
        let journal = Directory::open(temp.path())?;
        if let Some(workspace) = workspace {
            qualify_member_staging(&journal, workspace)?;
        }
        let mut steps = Vec::new();
        for (index, change) in changes.into_iter().enumerate() {
            let path = change.path();
            let parent = Directory::open(path.parent().unwrap())?;
            let staging = Directory::open(if workspace.is_some() { &journal.path } else { &parent.path })?;
            if parent.identity.device != staging.identity.device {
                return Err(fail(path, "member publication or replacement would cross filesystems; no project writes"));
            }
            let name = path
                .file_name()
                .unwrap()
                .to_str()
                .ok_or_else(|| fail(path, "output name is not UTF-8"))?
                .to_owned();
            let temp = format!(".{}-{index}", journal.path.file_name().unwrap().to_string_lossy());
            let step = Step {
                change,
                parent,
                staging,
                name,
                temp,
                prepared: None,
                installed: false,
                displaced: None,
            };
            step.check_before()?;
            steps.push(step);
        }
        let _retained = temp.keep();
        let mut transaction = Self {
            steps,
            journal,
            records: Vec::new(),
            sequence: 0,
        };
        for index in 0..transaction.steps.len() {
            if let Change::File { before: Some(before), .. } = &transaction.steps[index].change {
                let bytes = before.bytes.clone();
                transaction.write_record(&format!("original-{index}"), &bytes)?;
            }
        }
        transaction.checkpoint("prepared inputs; no live writes yet")?;
        Ok(transaction)
    }
    fn write_record(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        self.journal.write_new_mode(name, bytes, 0o600)?;
        let file = bound(&self.journal, name)?.ok_or_else(|| fail(&self.journal.path, "journal write disappeared"))?;
        self.records.push((name.into(), file));
        self.journal.file.sync_all().map_err(|e| fail(&self.journal.path, e.to_string()))
    }
    fn checkpoint(&mut self, phase: &str) -> Result<()> {
        let steps:Vec<_>=self.steps.iter().enumerate().map(|(i,s)|{
            let identity=|id:Identity|serde_json::json!({"device":id.device,"inode":id.inode,"mode":id.mode});
            let prepared=match &s.prepared{Some(Prepared::File(f))=>serde_json::json!({"identity":identity(f.identity)}),Some(Prepared::Module(id,f))=>serde_json::json!({"directory":identity(*id),"module":identity(f.identity)}),Some(Prepared::Directory(d))=>serde_json::json!({"directories":d.directories.iter().map(|(p,id)|serde_json::json!({"path":p,"identity":identity(*id)})).collect::<Vec<_>>(),"files":d.files.iter().map(|(p,f)|serde_json::json!({"path":p,"identity":identity(f.identity),"bytes":f.bytes})).collect::<Vec<_>>()}),None=>serde_json::Value::Null};
            serde_json::json!({"target":s.change.path(),"parent":s.parent.retained_path(),"staging":s.staging.retained_path(),"temporary":s.temp,"installed":s.installed,"prepared":prepared,"original":format!("original-{i}"),"original_identity":match &s.change{Change::File{before:Some(f),..}=>identity(f.identity),_=>serde_json::Value::Null}})
        }).collect();
        let bytes = serde_json::to_vec_pretty(&serde_json::json!({"phase":phase,"steps":steps})).unwrap();
        let name = format!("phase-{}.json", self.sequence);
        self.sequence += 1;
        self.write_record(&name, &bytes)
    }
    pub fn apply_one(&mut self, index: usize) -> Result<()> {
        self.steps[index].prepare()?;
        self.checkpoint("candidate bound before publication")?;
        let outcome = self.steps[index].install();
        self.checkpoint("atomic step observed")?;
        outcome
    }
    pub fn apply(&mut self) -> Result<()> {
        for index in 0..self.steps.len() {
            self.apply_one(index)?;
        }
        Ok(())
    }
    pub fn rollback(&mut self, original: Error) -> Error {
        let mut failures = Vec::new();
        for step in self.steps.iter_mut().rev() {
            if let Err(error) = step.rollback() {
                failures.push(error.to_string());
            }
        }
        if failures.is_empty() {
            match self.clean_journal() {
                Ok(()) => original,
                Err(error) => error,
            }
        } else {
            let _ = self.checkpoint("recovery refused; retained exact state");
            fail(&self.journal.path, format!("{original}; recovery retained: {}", failures.join("; ")))
        }
    }
    pub fn finish(&mut self) -> Result<()> {
        for step in &self.steps {
            if !step.parent.unchanged() || !step.matches(&step.parent, &step.name, step.prepared.as_ref().unwrap())? {
                return Err(fail(step.change.path(), "verified installed output changed before completion"));
            }
            if let Some(original) = &step.displaced {
                if !step.staging.unchanged() || bound(&step.staging, &step.temp)?.as_ref() != Some(original) {
                    return Err(fail(&step.staging.path.join(&step.temp), "saved original changed; retained"));
                }
            }
        }
        self.checkpoint("live locked graph verified; publication complete")?;
        for step in &self.steps {
            if step.displaced.is_some() {
                step.staging.remove_file(&step.temp)?;
            }
        }
        self.clean_journal()
    }
    fn clean_journal(&self) -> Result<()> {
        let count = fs::read_dir(&self.journal.path).map_err(|e| fail(&self.journal.path, e.to_string()))?.count();
        if !self.journal.unchanged() || count != self.records.len() {
            return Err(fail(&self.journal.retained_path(), "journal changed; retained"));
        }
        for (name, file) in &self.records {
            if bound(&self.journal, name)?.as_ref() != Some(file) {
                return Err(fail(&self.journal.path, "journal bytes changed; retained"));
            }
        }
        for (name, _) in &self.records {
            self.journal.remove_file(name)?;
        }
        fs::remove_dir(&self.journal.path).map_err(|e| fail(&self.journal.path, e.to_string()))
    }
}
