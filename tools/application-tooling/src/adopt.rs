mod project;
mod source;
mod transaction;

use crate::{CreateError as Error, ErrorKind as Kind, HALCYON, RUST, Result, cargo::Tools};
use project::{FileState, Graph, Project, Resolution};
use std::{collections::BTreeSet, ffi::OsString, path::PathBuf};
use transaction::{Change, Transaction};

#[derive(Debug, Clone)]
pub struct AdoptOptions {
    pub root:    PathBuf,
    pub package: String,
    pub binary:  String,
    pub rust:    Option<String>,
    pub halcyon: String,
    pub offline: bool,
    pub plan:    bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_resolved_lock_is_refused_before_any_source_write() {
        let temp = tempfile::tempdir_in("/private/tmp").unwrap();
        std::fs::create_dir(temp.path().join("src")).unwrap();
        std::fs::write(temp.path().join("Cargo.toml"), "[package]\nname=\"stale-owner\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[workspace]\n").unwrap();
        let source = "// halcyon:desktop-module\nfn main(){ if true {\n// halcyon:desktop-launch\nreturn;\n} }\n";
        std::fs::write(temp.path().join("src/main.rs"), source).unwrap();
        let mut options = AdoptOptions::main(temp.path().into(), "stale-owner".into(), "stale-owner".into());
        options.rust = Some(RUST.into());
        options.offline = true;
        let plan = plan_adoption(options).unwrap();
        assert!(!temp.path().join("Cargo.lock").exists());
        std::fs::write(temp.path().join("Cargo.lock"), b"outside lock writer").unwrap();
        assert_eq!(plan.apply().unwrap_err().kind, Kind::ChangedInput);
        assert_eq!(std::fs::read_to_string(temp.path().join("src/main.rs")).unwrap(), source);
        assert!(!temp.path().join("src/halcyon_ui").exists());
        assert_eq!(std::fs::read(temp.path().join("Cargo.lock")).unwrap(), b"outside lock writer");
    }
}
impl AdoptOptions {
    pub fn main(root: PathBuf, package: String, binary: String) -> Self {
        Self {
            root,
            package,
            binary,
            rust: None,
            halcyon: HALCYON.into(),
            offline: false,
            plan: false,
        }
    }
}
pub(crate) fn parse(args: &[OsString]) -> Result<AdoptOptions> {
    let bad = |m| Error::new(Kind::Arguments, None, m);
    if args.len() < 2 {
        return Err(bad("expected adopt <root> --placement main --package <package> --bin <binary>"));
    }
    let mut options = AdoptOptions::main(PathBuf::from(&args[1]), String::new(), String::new());
    let mut seen = BTreeSet::new();
    let mut at = 2;
    while at < args.len() {
        let flag = args[at].to_str().ok_or_else(|| bad("option is not UTF-8"))?;
        if !seen.insert(flag) {
            return Err(bad("duplicate Adopt option"));
        }
        if flag == "--plan" || flag == "--offline" {
            if flag == "--plan" {
                options.plan = true;
            } else {
                options.offline = true;
            }
            at += 1;
            continue;
        }
        if !["--placement", "--package", "--bin", "--rust", "--halcyon"].contains(&flag) {
            return Err(bad("unrecognized Adopt option"));
        }
        let value = args
            .get(at + 1)
            .and_then(|v| v.to_str())
            .filter(|v| !v.starts_with("--"))
            .ok_or_else(|| bad("missing Adopt option value"))?;
        match flag {
            "--placement" if value != "main" => return Err(bad("only main Adopt placement is admitted")),
            "--package" => options.package = value.into(),
            "--bin" => options.binary = value.into(),
            "--rust" => options.rust = Some(value.into()),
            "--halcyon" => options.halcyon = value.into(),
            _ => {}
        }
        at += 2;
    }
    if !seen.contains("--placement") || options.package.is_empty() || options.binary.is_empty() {
        return Err(bad("explicit --placement main, --package and --bin are required"));
    }
    if options.halcyon != HALCYON || options.rust.as_deref().is_some_and(|v| v != RUST) {
        return Err(bad("unqualified Adopt version pair"));
    }
    Ok(options)
}

#[derive(Debug, Clone)]
pub struct AdoptionSummary {
    pub root:             PathBuf,
    pub package:          String,
    pub binary:           String,
    pub source:           PathBuf,
    pub changed:          Vec<PathBuf>,
    pub added_packages:   usize,
    pub added_edges:      usize,
    pub already_attached: bool,
    pub cargo:            PathBuf,
    pub rustc:            PathBuf,
    pub lock_present:     bool,
}
pub struct AdoptionPlan {
    options:    AdoptOptions,
    project:    Project,
    tools:      Tools,
    resolution: Option<Resolution>,
    summary:    AdoptionSummary,
}
pub fn plan_adoption(options: AdoptOptions) -> Result<AdoptionPlan> {
    if options.halcyon != HALCYON {
        return Err(Error::new(Kind::Arguments, None, "unqualified Halcyon release"));
    }
    let initial = Tools::for_project(&options.root, options.rust.as_deref())?;
    let output = initial
        .command_offline(options.offline)
        .current_dir(&options.root)
        .args(["locate-project", "--workspace", "--message-format", "plain"])
        .output()
        .map_err(|e| Error::new(Kind::Workspace, Some(options.root.clone()), e.to_string()))?;
    if !output.status.success() {
        return Err(Error::new(Kind::Workspace, Some(options.root.clone()), String::from_utf8_lossy(&output.stderr).trim().to_owned()));
    }
    let manifest = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
    let tools = Tools::for_project(
        manifest
            .parent()
            .ok_or_else(|| Error::new(Kind::Workspace, None, "Cargo did not identify workspace parent"))?,
        options.rust.as_deref(),
    )?;
    let project = Project::discover(&options, &tools)?;
    let resolution = Some(project::resolve(&project, &tools, &options)?);
    let mut changed = Vec::new();
    if let Some(resolution) = resolution.as_ref().filter(|_| !project.already) {
        changed.extend([project.source.clone(), project.module.join("mod.rs")]);
        if project.patched_manifest != project.manifest_before.bytes {
            changed.push(project.manifest.clone());
        }
        if project.lock_before.as_ref().map(|b| b.bytes.as_slice()) != Some(resolution.lock.as_slice()) {
            changed.push(project.lock.clone());
        }
    }
    let summary = AdoptionSummary {
        root: project.root.clone(),
        package: options.package.clone(),
        binary: options.binary.clone(),
        source: project.source.clone(),
        changed,
        added_packages: resolution.as_ref().map_or(0, |r| r.added_packages),
        added_edges: resolution.as_ref().map_or(0, |r| r.added_edges),
        already_attached: project.already,
        cargo: tools.cargo.clone(),
        rustc: tools.rustc.clone(),
        lock_present: project.lock_before.is_some(),
    };
    Ok(AdoptionPlan {
        options,
        project,
        tools,
        resolution,
        summary,
    })
}
impl AdoptionPlan {
    pub fn summary(&self) -> &AdoptionSummary {
        &self.summary
    }
    pub fn apply(mut self) -> Result<AdoptionSummary> {
        self.project.revalidate(&self.tools, &self.options)?;
        if self.project.already {
            return Ok(self.summary);
        }
        let Some(resolution) = &self.resolution else {
            return Ok(self.summary);
        };
        let mut changes = vec![
            Change::File {
                path:   self.project.source.clone(),
                before: Some(self.project.source_before.clone()),
                bytes:  self.project.patched_source.clone(),
            },
            Change::Module {
                path:  self.project.module.clone(),
                bytes: resolution.module.clone(),
            },
        ];
        if self.project.patched_manifest != self.project.manifest_before.bytes {
            changes.push(Change::File {
                path:   self.project.manifest.clone(),
                before: Some(self.project.manifest_before.clone()),
                bytes:  self.project.patched_manifest.clone(),
            });
        }
        if self.project.lock_before.as_ref().map(|b| b.bytes.as_slice()) != Some(resolution.lock.as_slice()) {
            changes.push(Change::File {
                path:   self.project.lock.clone(),
                before: self.project.lock_before.clone(),
                bytes:  resolution.lock.clone(),
            });
        }
        let mut transaction = Transaction::new(changes)?;
        if let Err(error) = transaction.apply() {
            return Err(transaction.rollback(error));
        }
        let verified = (|| {
            let metadata = self.tools.project_metadata(&self.project.root, self.options.offline, false, true)?;
            let lock = FileState::read(&self.project.lock)?.ok_or_else(|| Error::new(Kind::Apply, Some(self.project.lock.clone()), "installed lock absent"))?;
            if lock.bytes != resolution.lock || Graph::read(&metadata, &self.project.common, &lock.bytes)? != resolution.graph {
                return Err(Error::new(Kind::Graph, Some(self.project.root.clone()), "live locked graph/target differs from the verified plan"));
            }
            Ok(())
        })();
        if let Err(error) = verified {
            return Err(transaction.rollback(error));
        }
        transaction.finish()?;
        self.summary.lock_present = true;
        Ok(self.summary)
    }
}
