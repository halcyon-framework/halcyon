use super::project::FileState;
use crate::{
    CreateError as Error, ErrorKind as Kind, Result,
    native::{self, Directory, Identity},
};
use std::{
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
}
impl Change {
    pub fn path(&self) -> &Path {
        match self {
            Self::File { path, .. } | Self::Module { path, .. } => path,
        }
    }
}
enum Prepared {
    File(FileState),
    Module(Identity, FileState),
}
struct Step {
    change:    Change,
    parent:    Directory,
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

impl Step {
    fn matches(&self, name: &str, prepared: &Prepared) -> Result<bool> {
        match prepared {
            Prepared::File(expected) => Ok(bound(&self.parent, name)?.as_ref() == Some(expected)),
            Prepared::Module(identity, file) => {
                let path = self.parent.path.join(name);
                let dir = Directory::open(&path)?;
                let names: Vec<_> = fs::read_dir(&path)
                    .map_err(|e| fail(&path, e.to_string()))?
                    .map(|e| e.map(|e| e.file_name()))
                    .collect::<std::io::Result<_>>()
                    .map_err(|e| fail(&path, e.to_string()))?;
                Ok(dir.identity == *identity && names == [std::ffi::OsString::from("mod.rs")] && bound(&dir, "mod.rs")?.as_ref() == Some(file))
            }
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
            Change::Module { .. } => native::absent(self.change.path())?,
        }
        Ok(())
    }
    fn prepare(&mut self) -> Result<()> {
        self.check_before()?;
        self.prepared = Some(match &self.change {
            Change::File { before, bytes, .. } => {
                self.parent
                    .write_new_mode(&self.temp, bytes, before.as_ref().map_or(0o644, |b| b.identity.mode & 0o7777))?;
                Prepared::File(bound(&self.parent, &self.temp)?.ok_or_else(|| fail(&self.parent.path, "written candidate disappeared"))?)
            }
            Change::Module { bytes, .. } => {
                let dir = self.parent.create_directory(&self.temp)?;
                dir.write_new("mod.rs", bytes)?;
                dir.file.sync_all().map_err(|e| fail(&dir.path, e.to_string()))?;
                Prepared::Module(dir.identity, bound(&dir, "mod.rs")?.ok_or_else(|| fail(&dir.path, "candidate module disappeared"))?)
            }
        });
        self.parent.file.sync_all().map_err(|e| fail(&self.parent.path, e.to_string()))?;
        Ok(())
    }
    fn install(&mut self) -> Result<()> {
        self.check_before()?;
        if !self.matches(&self.temp, self.prepared.as_ref().unwrap())? {
            return Err(fail(&self.parent.path.join(&self.temp), "prepared candidate changed"));
        }
        if matches!(&self.change, Change::File { before: Some(_), .. }) {
            native::swap(&self.parent, &self.temp, &self.name)?;
            self.installed = true;
            self.displaced = bound(&self.parent, &self.temp)?;
            if let Change::File { before, .. } = &self.change {
                if &self.displaced != before {
                    return Err(fail(self.change.path(), "displaced preimage changed at atomic swap; recovery required"));
                }
            }
        } else {
            native::publish(&self.parent, &self.temp, &self.parent, std::ffi::OsStr::new(&self.name))?;
            self.installed = true;
        }
        if !self.matches(&self.name, self.prepared.as_ref().unwrap())? {
            return Err(fail(self.change.path(), "installed candidate changed"));
        }
        self.parent.file.sync_all().map_err(|e| fail(&self.parent.path, e.to_string()))?;
        Ok(())
    }
    fn remove_owned(&self, name: &str, prepared: &Prepared) -> Result<()> {
        if !self.parent.unchanged() || !self.matches(name, prepared)? {
            return Err(fail(&self.parent.retained_path().join(name), "output no longer owned; retained"));
        }
        if let Prepared::Module(..) = prepared {
            let dir = Directory::open(&self.parent.path.join(name))?;
            dir.remove_file("mod.rs")?;
            fs::remove_dir(&dir.path).map_err(|e| fail(&dir.path, e.to_string()))?;
        } else {
            self.parent.remove_file(name)?;
        }
        Ok(())
    }
    fn rollback(&mut self) -> Result<()> {
        let Some(prepared) = &self.prepared else {
            if fs::symlink_metadata(self.parent.path.join(&self.temp)).is_ok() {
                return Err(fail(&self.parent.path.join(&self.temp), "unbound partial output retained"));
            }
            return Ok(());
        };
        if !self.installed {
            return self.remove_owned(&self.temp, prepared);
        }
        if let Some(displaced) = &self.displaced {
            if !self.parent.unchanged() || !self.matches(&self.name, prepared)? || bound(&self.parent, &self.temp)?.as_ref() != Some(displaced) {
                return Err(fail(self.change.path(), "cannot restore over changed output; originals and transaction retained"));
            }
            native::swap(&self.parent, &self.temp, &self.name)?;
            if bound(&self.parent, &self.name)?.as_ref() != Some(displaced) {
                return Err(fail(self.change.path(), "restored file changed"));
            }
            self.remove_owned(&self.temp, prepared)?;
        } else if matches!(&self.change, Change::File { before: Some(_), .. }) {
            return Err(fail(self.change.path(), "displaced bytes not bound; transaction retained"));
        } else {
            self.remove_owned(&self.name, prepared)?;
        }
        self.installed = false;
        Ok(())
    }
}
impl Transaction {
    pub fn new(changes: Vec<Change>) -> Result<Self> {
        let temp = tempfile::Builder::new()
            .prefix("halcyon-adopt-recovery-")
            .tempdir_in("/private/tmp")
            .map_err(|e| fail(Path::new("/private/tmp"), e.to_string()))?;
        let journal = Directory::open(temp.path())?;
        let mut steps = Vec::new();
        for (index, change) in changes.into_iter().enumerate() {
            let path = change.path();
            let parent = Directory::open(path.parent().unwrap())?;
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
            let prepared=match &s.prepared{Some(Prepared::File(f))=>serde_json::json!({"identity":identity(f.identity)}),Some(Prepared::Module(id,f))=>serde_json::json!({"directory":identity(*id),"module":identity(f.identity)}),None=>serde_json::Value::Null};
            serde_json::json!({"target":s.change.path(),"parent":s.parent.retained_path(),"temporary":s.temp,"installed":s.installed,"prepared":prepared,"original":format!("original-{i}"),"original_identity":match &s.change{Change::File{before:Some(f),..}=>identity(f.identity),_=>serde_json::Value::Null}})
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
            if !step.parent.unchanged() || !step.matches(&step.name, step.prepared.as_ref().unwrap())? {
                return Err(fail(step.change.path(), "verified installed output changed before completion"));
            }
            if let Some(original) = &step.displaced {
                if bound(&step.parent, &step.temp)?.as_ref() != Some(original) {
                    return Err(fail(&step.parent.path.join(&step.temp), "saved original changed; retained"));
                }
            }
        }
        self.checkpoint("live locked graph verified; publication complete")?;
        for step in &self.steps {
            if step.displaced.is_some() {
                step.parent.remove_file(&step.temp)?;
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
