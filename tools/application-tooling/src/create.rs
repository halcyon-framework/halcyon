use crate::{
    CHECKSUM, CreateError as Error, CreateOptions, CreatedProject, ErrorKind as Kind, HALCYON, RUST, Result,
    admission::{Admission, check_project},
    cargo::{Tools, decode},
    native::{self, Directory, Identity},
    render,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

struct Plan {
    options:   CreateOptions,
    tools:     Tools,
    admission: Admission,
    files:     Vec<(&'static str, Vec<u8>)>,
}
impl Plan {
    fn prepare(options: CreateOptions) -> Result<Self> {
        options.validate()?;
        let tools = Tools::discover()?;
        let files = render(&options);
        let admission = Admission::prepare(&options, &tools, &files)?;
        Ok(Self {
            options,
            tools,
            admission,
            files,
        })
    }
    fn finish(&self, stage: &mut Stage<'_>) -> Result<CreatedProject> {
        // These real enclosing-workspace checks also run while the stage is empty.
        self.admission.revalidate(&self.tools, &self.options, Some(&stage.directory.path))?;
        stage.populate(&self.files)?;
        stage.initialize_git(&self.tools)?;
        stage.resolve(&self.tools, &self.options)?;
        stage.verify_sources()?;
        self.admission.revalidate(&self.tools, &self.options, Some(&stage.directory.path))?;
        stage.verify_sources()?;
        native::publish(&self.admission.stage_parent, &self.admission.stage_name, &self.admission.parent, &self.admission.final_name)?;
        stage.published = true;
        let metadata = fs::symlink_metadata(&self.admission.destination).map_err(|e| {
            Error::new(Kind::Publication, Some(self.admission.destination.clone()), format!("published path could not be verified; retained: {e}"))
        })?;
        if !metadata.is_dir() || Identity::of(&metadata) != stage.directory.identity {
            return Err(Error::new(
                Kind::Publication,
                Some(self.admission.destination.clone()),
                "published root identity changed; no cleanup or successor binding is permitted",
            ));
        }
        Ok(CreatedProject {
            path:    self.admission.destination.clone(),
            name:    self.options.name.clone(),
            rust:    RUST.into(),
            cargo:   RUST.into(),
            halcyon: HALCYON.into(),
            profile: self.options.profile,
            target:  self.options.target_name(),
        })
    }
}

/// Create one qualified desktop project. Generation resolves and verifies; it never builds or runs app code.
pub fn create(options: CreateOptions) -> Result<CreatedProject> {
    let plan = Plan::prepare(options)?;
    let mut stage = Stage::new(&plan.admission)?;
    match plan.finish(&mut stage) {
        Ok(project) => Ok(project),
        Err(error) => Err(stage.cleanup(error)),
    }
}

struct Stage<'a> {
    admission:    &'a Admission,
    directory:    Directory,
    source:       BTreeMap<PathBuf, (Identity, Vec<u8>)>,
    src:          Option<Identity>,
    verified_git: Option<BTreeMap<PathBuf, (Identity, Option<Vec<u8>>)>>,
    published:    bool,
}
impl<'a> Stage<'a> {
    fn new(admission: &'a Admission) -> Result<Self> {
        let directory = admission.stage_parent.create_directory(&admission.stage_name)?;
        Ok(Self {
            admission,
            directory,
            source: BTreeMap::new(),
            src: None,
            verified_git: None,
            published: false,
        })
    }
    fn populate(&mut self, files: &[(&str, Vec<u8>)]) -> Result<()> {
        self.verify_sources()?;
        let src = self.directory.create_directory("src")?;
        self.src = Some(src.identity);
        for (path, bytes) in files {
            let relative = Path::new(path);
            if let Some(name) = path.strip_prefix("src/") {
                src.write_new(name, bytes)?;
            } else {
                self.directory.write_new(path, bytes)?;
            }
            let metadata = fs::symlink_metadata(self.directory.path.join(relative))
                .map_err(|e| Error::new(Kind::Write, Some(self.directory.path.join(relative)), e.to_string()))?;
            self.source.insert(relative.to_path_buf(), (Identity::of(&metadata), bytes.clone()));
        }
        self.verify_sources()
    }
    fn verify_sources(&self) -> Result<()> {
        fn changed(path: PathBuf, message: impl Into<String>) -> Error {
            Error::new(Kind::ChangedInput, Some(path), message)
        }
        if !self.directory.unchanged() {
            return Err(changed(self.directory.retained_path(), "owned stage identity changed; no write, publication or cleanup is admitted"));
        }
        if let Some(expected) = &self.verified_git {
            let current: BTreeMap<_, _> = self.output_snapshot()?.into_iter().filter(|(path, _)| path.starts_with(".git")).collect();
            if &current != expected {
                return Err(changed(self.directory.retained_path(), "verified Git metadata changed after initialization"));
            }
        }
        for (path, (identity, expected)) in &self.source {
            let path = self.directory.path.join(path);
            let metadata = fs::symlink_metadata(&path).map_err(|e| changed(path.clone(), e.to_string()))?;
            if !metadata.is_file() || Identity::of(&metadata) != *identity || fs::read(&path).map_err(|e| changed(path.clone(), e.to_string()))? != *expected {
                return Err(changed(path, "created source bytes or concrete identity changed"));
            }
        }
        if let Some(identity) = self.src {
            let path = self.directory.path.join("src");
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() && Identity::of(&m) == identity) {
                return Err(changed(path, "created source directory identity changed"));
            }
        }
        fn inspect(stage: &Stage<'_>, directory: &Path) -> Result<()> {
            for entry in fs::read_dir(directory).map_err(|e| Error::new(Kind::ChangedInput, Some(directory.to_path_buf()), e.to_string()))? {
                let path = entry
                    .map_err(|e| Error::new(Kind::ChangedInput, Some(directory.to_path_buf()), e.to_string()))?
                    .path();
                let relative = path.strip_prefix(&stage.directory.path).unwrap();
                let metadata = fs::symlink_metadata(&path).map_err(|e| Error::new(Kind::ChangedInput, Some(path.clone()), e.to_string()))?;
                if metadata.file_type().is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
                    return Err(Error::new(Kind::ChangedInput, Some(path), "unexpected linked or special output; retained"));
                }
                let bound_git = stage.verified_git.as_ref().is_some_and(|entries| entries.contains_key(relative));
                if !bound_git && relative != Path::new("src") && !stage.source.contains_key(relative) {
                    return Err(Error::new(Kind::ChangedInput, Some(path), "unexpected stage entry; another writer's bytes will not be deleted"));
                }
                if metadata.is_dir() {
                    inspect(stage, &path)?;
                }
            }
            Ok(())
        }
        inspect(self, &self.directory.path)
    }
    fn output_snapshot(&self) -> Result<BTreeMap<PathBuf, (Identity, Option<Vec<u8>>)>> {
        fn walk(root: &Path, path: &Path, entries: &mut BTreeMap<PathBuf, (Identity, Option<Vec<u8>>)>) -> Result<()> {
            let metadata = fs::symlink_metadata(path).map_err(|e| Error::new(Kind::ChangedInput, Some(path.to_path_buf()), e.to_string()))?;
            if metadata.file_type().is_symlink() || (!metadata.is_file() && !metadata.is_dir()) {
                return Err(Error::new(Kind::ChangedInput, Some(path.to_path_buf()), "unexpected linked or special output"));
            }
            let bytes = if metadata.is_file() {
                Some(fs::read(path).map_err(|e| Error::new(Kind::ChangedInput, Some(path.to_path_buf()), e.to_string()))?)
            } else {
                None
            };
            entries.insert(path.strip_prefix(root).unwrap().to_path_buf(), (Identity::of(&metadata), bytes));
            if metadata.is_dir() {
                for entry in fs::read_dir(path).map_err(|e| Error::new(Kind::ChangedInput, Some(path.to_path_buf()), e.to_string()))? {
                    walk(
                        root,
                        &entry
                            .map_err(|e| Error::new(Kind::ChangedInput, Some(path.to_path_buf()), e.to_string()))?
                            .path(),
                        entries,
                    )?;
                }
            }
            Ok(())
        }
        let mut entries = BTreeMap::new();
        walk(&self.directory.path, &self.directory.path, &mut entries)?;
        Ok(entries)
    }

    fn initialize_git(&mut self, tools: &Tools) -> Result<()> {
        self.verify_sources()?;
        let empty = tempfile::Builder::new()
            .prefix("halcyon-git-template-")
            .tempdir_in("/private/tmp")
            .map_err(|e| Error::new(Kind::Git, None, e.to_string()))?;
        let mut command = tools.git_command();
        command
            .args(["init", "--quiet", "--initial-branch=main"])
            .arg(format!("--template={}", empty.path().display()));
        let output = self
            .directory
            .output(&mut command)
            .map_err(|e| Error::new(Kind::Git, Some(self.directory.path.clone()), e.to_string()))?;
        if !output.status.success() {
            return Err(Error::new(Kind::Git, Some(self.directory.path.clone()), String::from_utf8_lossy(&output.stderr).trim().to_owned()));
        }
        let git_dir = self.directory.path.join(".git");
        if !fs::symlink_metadata(&git_dir).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) {
            return Err(Error::new(Kind::Git, Some(git_dir), "Git did not initialize a physical local repository"));
        }
        for (args, expected) in [
            (vec!["rev-parse", "--show-toplevel"], Some(self.directory.path.to_string_lossy().to_string())),
            (vec!["rev-parse", "--absolute-git-dir"], Some(self.directory.path.join(".git").to_string_lossy().to_string())),
            (vec!["diff", "--cached", "--exit-code"], Some(String::new())),
            (vec!["remote"], Some(String::new())),
            (vec!["rev-parse", "--verify", "HEAD"], None),
            (vec!["config", "--local", "--get", "core.worktree"], None),
        ] {
            let mut command = tools.git_command();
            command.args(args);
            let output = self
                .directory
                .output(&mut command)
                .map_err(|e| Error::new(Kind::Git, Some(self.directory.path.clone()), e.to_string()))?;
            if let Some(expected) = expected {
                if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != expected {
                    return Err(Error::new(Kind::Git, Some(self.directory.path.clone()), "Git repository root, index or remote verification failed"));
                }
            } else if output.status.success() {
                return Err(Error::new(Kind::Git, Some(self.directory.path.clone()), "Git repository unexpectedly has history or an encoded worktree path"));
            }
        }
        self.verified_git = Some(self.output_snapshot()?.into_iter().filter(|(path, _)| path.starts_with(".git")).collect());
        self.verify_sources()
    }
    fn generate_lockfile(&mut self, tools: &Tools, options: &CreateOptions) -> Result<()> {
        self.verify_sources()?;
        let mut command = tools.command(options);
        command.arg("generate-lockfile");
        let output = self
            .directory
            .output(&mut command)
            .map_err(|e| Error::new(Kind::Resolution, Some(self.directory.path.clone()), e.to_string()))?;
        if !output.status.success() {
            return Err(Error::new(Kind::Resolution, Some(self.directory.path.clone()), String::from_utf8_lossy(&output.stderr).trim().to_owned()));
        }
        let lock_path = self.directory.path.join("Cargo.lock");
        let metadata = fs::symlink_metadata(&lock_path).map_err(|e| Error::new(Kind::Resolution, Some(lock_path.clone()), e.to_string()))?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(Error::new(Kind::Resolution, Some(lock_path), "Cargo did not create an ordinary lock file; unbound output retained"));
        }
        let bytes = fs::read(&lock_path).map_err(|e| Error::new(Kind::Resolution, Some(lock_path.clone()), e.to_string()))?;
        // Successful generation owns this exact file, not any later Cargo.lock at its path.
        self.source.insert(PathBuf::from("Cargo.lock"), (Identity::of(&metadata), bytes));
        self.verify_sources()
    }
    fn resolve(&mut self, tools: &Tools, options: &CreateOptions) -> Result<()> {
        self.generate_lockfile(tools, options)?;
        let mut command = tools.command(options);
        command.args(["metadata", "--locked", "--format-version", "1"]);
        let metadata = decode(
            self.directory
                .output(&mut command)
                .map_err(|e| Error::new(Kind::Resolution, Some(self.directory.path.clone()), e.to_string()))?,
            &self.directory.path,
        )?;
        self.verify_sources()?;
        check_project(&metadata, &self.directory.path, options)?;
        let packages = metadata["packages"].as_array().unwrap();
        if packages
            .iter()
            .any(|p| !p["source"].is_null() && !p["source"].as_str().is_some_and(|s| s.starts_with("registry+")))
        {
            return Err(Error::new(Kind::Resolution, Some(self.directory.path.clone()), "non-registry dependency source is not admitted"));
        }
        let halcyon = packages
            .iter()
            .find(|p| p["name"] == "halcyon-rs")
            .ok_or_else(|| Error::new(Kind::Resolution, Some(self.directory.path.clone()), "Halcyon was not resolved"))?;
        if halcyon["version"] != HALCYON || halcyon["source"] != "registry+https://github.com/rust-lang/crates.io-index" {
            return Err(Error::new(
                Kind::Resolution,
                Some(self.directory.path.clone()),
                "resolved Halcyon does not match the exact canonical published release",
            ));
        }
        let lock_path = self.directory.path.join("Cargo.lock");
        let lock_bytes = &self.source[Path::new("Cargo.lock")].1;
        let lock: toml::Value =
            toml::from_str(std::str::from_utf8(lock_bytes).map_err(|e| Error::new(Kind::Resolution, Some(lock_path.clone()), e.to_string()))?)
                .map_err(|e| Error::new(Kind::Resolution, Some(lock_path.clone()), e.to_string()))?;
        let package = lock["package"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p.get("name").and_then(toml::Value::as_str) == Some("halcyon-rs")))
            .ok_or_else(|| Error::new(Kind::Resolution, Some(lock_path.clone()), "resolved lock omits Halcyon"))?;
        if package["version"].as_str() != Some(HALCYON)
            || package["source"].as_str() != Some("registry+https://github.com/rust-lang/crates.io-index")
            || package["checksum"].as_str() != Some(CHECKSUM)
        {
            return Err(Error::new(Kind::Resolution, Some(lock_path), "published archive checksum/source/pin mismatch"));
        }
        self.verify_sources()
    }
    fn cleanup(&mut self, original: Error) -> Error {
        if self.published {
            return original;
        }
        if !self.admission.stage_parent.unchanged() || self.verify_sources().is_err() {
            return Error::new(
                Kind::Cleanup,
                Some(self.directory.retained_path()),
                format!("{original}; stage ownership or bytes changed, so the exact retained directory was not removed"),
            );
        }
        match fs::remove_dir_all(&self.directory.path) {
            Ok(()) => original,
            Err(error) => {
                Error::new(Kind::Cleanup, Some(self.directory.retained_path()), format!("{original}; own stage cleanup failed and is retained: {error}"))
            }
        }
    }
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod tests {
    use super::*;
    #[test]
    fn auxiliary_output_ownership_is_bound_before_metadata_and_cleanup() {
        for case in ["git-bytes", "lock-bytes", "lock-identity", "unbound-git", "unbound-lock", "absent-lock"] {
            let temp = tempfile::tempdir_in("/private/tmp").unwrap();
            let mut options = CreateOptions::desktop(temp.path().join("app"), "aux-owner".into());
            options.offline = true;
            let plan = Plan::prepare(options).unwrap();
            let mut stage = Stage::new(&plan.admission).unwrap();
            stage.populate(&plan.files).unwrap();
            let output = match case {
                "git-bytes" => {
                    stage.initialize_git(&plan.tools).unwrap();
                    let path = stage.directory.path.join(".git/config");
                    fs::write(&path, b"changed verified Git bytes").unwrap();
                    Some((path, b"changed verified Git bytes".to_vec()))
                }
                "lock-bytes" | "lock-identity" => {
                    stage.initialize_git(&plan.tools).unwrap();
                    stage.generate_lockfile(&plan.tools, &plan.options).unwrap();
                    stage.verify_sources().unwrap();
                    let path = stage.directory.path.join("Cargo.lock");
                    let bytes = if case == "lock-bytes" {
                        let bytes = b"changed generated lock before metadata".to_vec();
                        fs::write(&path, &bytes).unwrap();
                        bytes
                    } else {
                        let bytes = fs::read(&path).unwrap();
                        let replacement = stage.directory.path.join("replacement-lock");
                        fs::write(&replacement, &bytes).unwrap();
                        fs::rename(replacement, &path).unwrap();
                        bytes
                    };
                    Some((path, bytes))
                }
                _ => {
                    let script = match case {
                        "unbound-git" => "mkdir .git && printf 'partial Git output' > .git/config; exit 1",
                        "unbound-lock" => "printf 'partial lock output' > Cargo.lock; exit 1",
                        _ => "exit 1",
                    };
                    let mut command = std::process::Command::new("/bin/sh");
                    command.args(["-c", script]);
                    assert_eq!(stage.directory.output(&mut command).unwrap().status.code(), Some(1));
                    match case {
                        "unbound-git" => Some((stage.directory.path.join(".git/config"), b"partial Git output".to_vec())),
                        "unbound-lock" => Some((stage.directory.path.join("Cargo.lock"), b"partial lock output".to_vec())),
                        _ => None,
                    }
                }
            };
            let path = stage.directory.path.clone();
            if let Some((output, bytes)) = output {
                assert_eq!(stage.verify_sources().unwrap_err().kind, Kind::ChangedInput, "{case}");
                let error = stage.cleanup(Error::new(Kind::Resolution, None, "owned auxiliary witness refused"));
                assert_eq!(error.kind, Kind::Cleanup, "{case}");
                assert_eq!(error.path.as_ref(), Some(&path));
                assert_eq!(fs::read(output).unwrap(), bytes);
                println!("{case}: {error}");
                // Retain these test-owned fixtures so the reported bytes can be independently read.
                let _fixture = temp.keep();
            } else {
                stage.verify_sources().unwrap();
                assert_eq!(stage.cleanup(Error::new(Kind::Resolution, None, "no auxiliary output")).kind, Kind::Resolution);
                assert!(!path.exists());
                println!("{case}: normal owned cleanup succeeded");
            }
            assert!(!plan.admission.destination.exists());
        }
    }

    #[test]
    fn changed_git_metadata_is_not_adopted_by_resolution_or_cleanup() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        let mut options = CreateOptions::desktop(temp.path().join("app"), "git-owner".into());
        options.offline = true;
        let plan = Plan::prepare(options).unwrap();
        let mut stage = Stage::new(&plan.admission).unwrap();
        stage.populate(&plan.files).unwrap();
        stage.initialize_git(&plan.tools).unwrap();
        let config = stage.directory.path.join(".git/config");
        fs::write(&config, b"other writer's Git metadata").unwrap();
        assert_eq!(stage.resolve(&plan.tools, &plan.options).unwrap_err().kind, Kind::ChangedInput);
        assert_eq!(stage.cleanup(Error::new(Kind::Publication, None, "no publication")).kind, Kind::Cleanup);
        assert_eq!(fs::read(config).unwrap(), b"other writer's Git metadata");
        assert!(!plan.admission.destination.exists());
    }

    #[test]
    fn verified_lock_change_prevents_publication_and_is_retained() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        let mut options = CreateOptions::desktop(temp.path().join("app"), "lock-owner".into());
        options.offline = true;
        let plan = Plan::prepare(options).unwrap();
        let mut stage = Stage::new(&plan.admission).unwrap();
        stage.populate(&plan.files).unwrap();
        stage.initialize_git(&plan.tools).unwrap();
        stage.resolve(&plan.tools, &plan.options).unwrap();
        let lock = stage.directory.path.join("Cargo.lock");
        fs::write(&lock, b"other writer's lock").unwrap();
        assert_eq!(stage.verify_sources().unwrap_err().kind, Kind::ChangedInput);
        assert_eq!(stage.cleanup(Error::new(Kind::Publication, None, "no publication")).kind, Kind::Cleanup);
        assert_eq!(fs::read(&lock).unwrap(), b"other writer's lock");
        assert!(!plan.admission.destination.exists());
    }

    #[test]
    fn excluded_workspace_stays_valid_with_the_real_empty_and_populated_stage() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        fs::create_dir_all(temp.path().join("crates/existing/src")).unwrap();
        fs::write(temp.path().join("Cargo.toml"), "[workspace]\nmembers=[\"crates/*\"]\nexclude=[\"crates/fresh-app\"]\nresolver=\"3\"\n").unwrap();
        fs::write(temp.path().join("crates/existing/Cargo.toml"), "[package]\nname=\"existing\"\nversion=\"0.1.0\"\nedition=\"2024\"\n").unwrap();
        fs::write(temp.path().join("crates/existing/src/main.rs"), "fn main() {}\n").unwrap();
        let mut options = CreateOptions::desktop(temp.path().join("crates/fresh-app"), "fresh-app".into());
        options.offline = true;
        let plan = Plan::prepare(options).unwrap();
        assert_eq!(plan.admission.stage_parent.path, temp.path());
        let mut stage = Stage::new(&plan.admission).unwrap();
        plan.admission.revalidate(&plan.tools, &plan.options, Some(&stage.directory.path)).unwrap();
        assert!(fs::read_dir(&stage.directory.path).unwrap().next().is_none());
        stage.populate(&plan.files).unwrap();
        plan.admission.revalidate(&plan.tools, &plan.options, Some(&stage.directory.path)).unwrap();
        let retained = stage.directory.path.clone();
        assert_eq!(stage.cleanup(Error::new(Kind::Write, None, "end of owned-stage witness")).kind, Kind::Write);
        assert!(!retained.exists());
        assert!(!plan.admission.destination.exists());
    }

    #[test]
    fn stale_source_cleanup_retains_the_other_writers_bytes() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        let options = CreateOptions::desktop(temp.path().join("app"), "owner-cleanup".into());
        let plan = Plan::prepare(options).unwrap();
        let mut stage = Stage::new(&plan.admission).unwrap();
        stage.populate(&plan.files).unwrap();
        fs::write(stage.directory.path.join("src/app.rs"), b"changed by another writer").unwrap();
        let error = stage.cleanup(Error::new(Kind::Write, None, "construction refused"));
        assert_eq!(error.kind, Kind::Cleanup);
        assert_eq!(error.path.as_ref(), Some(&stage.directory.path));
        assert_eq!(fs::read(stage.directory.path.join("src/app.rs")).unwrap(), b"changed by another writer");
        assert!(!plan.admission.destination.exists());
    }
}
