mod member;
mod project;
mod source;
mod transaction;

use crate::{CreateError as Error, ErrorKind as Kind, HALCYON, Profile, RUST, Result, cargo::Tools};
use project::{FileState, Graph, Project, Resolution};
use std::{collections::BTreeSet, ffi::OsString, path::PathBuf};
use transaction::{Change, Transaction};

#[derive(Debug, Clone)]
pub struct AdoptOptions {
    pub root:            PathBuf,
    pub package:         String,
    pub binary:          String,
    pub rust:            Option<String>,
    pub halcyon:         String,
    pub offline:         bool,
    pub plan:            bool,
    pub placement:       Placement,
    pub member:          Option<PathBuf>,
    pub profile:         Profile,
    pub default_members: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Main,
    Member,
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
            placement: Placement::Main,
            member: None,
            profile: Profile::Desktop,
            default_members: Vec::new(),
        }
    }
    pub fn member(root: PathBuf, package: String, path: PathBuf) -> Self {
        Self {
            placement: Placement::Member,
            member: Some(path),
            ..Self::main(root, package, String::new())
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
        if !seen.insert(flag) && flag != "--default-member" {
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
        if ![
            "--placement",
            "--package",
            "--bin",
            "--member",
            "--profile",
            "--default-member",
            "--rust",
            "--halcyon",
        ]
        .contains(&flag)
        {
            return Err(bad("unrecognized Adopt option"));
        }
        let value = args
            .get(at + 1)
            .and_then(|v| v.to_str())
            .filter(|v| !v.starts_with("--"))
            .ok_or_else(|| bad("missing Adopt option value"))?;
        match flag {
            "--placement" => {
                options.placement = match value {
                    "main" => Placement::Main,
                    "member" => Placement::Member,
                    _ => return Err(bad("only main or member Adopt placement is admitted")),
                }
            }
            "--package" => options.package = value.into(),
            "--bin" => options.binary = value.into(),
            "--member" => options.member = Some(value.into()),
            "--profile" => {
                options.profile = match value {
                    "desktop" => Profile::Desktop,
                    "web" => Profile::Web,
                    _ => return Err(bad("only desktop or web member profiles are admitted")),
                }
            }
            "--default-member" => options.default_members.push(value.into()),
            "--rust" => options.rust = Some(value.into()),
            "--halcyon" => options.halcyon = value.into(),
            _ => {}
        }
        at += 2;
    }
    if !seen.contains("--placement") || options.package.is_empty() {
        return Err(bad("explicit --placement and --package are required"));
    }
    match options.placement {
        Placement::Main if options.binary.is_empty() || options.member.is_some() || seen.contains("--profile") || !options.default_members.is_empty() => {
            return Err(bad("main placement requires --bin and does not accept member options"));
        }
        Placement::Member if options.member.is_none() || seen.contains("--bin") => {
            return Err(bad("member placement requires --member and does not accept --bin"));
        }
        _ => {}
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
    pub placement:        Placement,
    pub profile:          Profile,
}
enum PlannedProject {
    Main(Project),
    Member(member::Member),
}
impl PlannedProject {
    fn workspace(&self) -> &project::Workspace {
        match self {
            Self::Main(p) => &p.workspace,
            Self::Member(p) => &p.workspace,
        }
    }
    fn already(&self) -> bool {
        match self {
            Self::Main(p) => p.already,
            Self::Member(p) => p.already,
        }
    }
    fn source(&self) -> PathBuf {
        match self {
            Self::Main(p) => p.source.clone(),
            Self::Member(p) => p.destination.clone(),
        }
    }
    fn revalidate(&self, tools: &Tools, options: &AdoptOptions) -> Result<()> {
        match self {
            Self::Main(p) => p.revalidate(tools, options),
            Self::Member(p) => p.revalidate(tools, options),
        }
    }
    fn changes(&self, resolution: &Resolution) -> Vec<Change> {
        if self.already() {
            return Vec::new();
        }
        let (mut changes, manifest, before, after) = match self {
            Self::Main(p) => (
                vec![
                    Change::File {
                        path:   p.source.clone(),
                        before: Some(p.source_before.clone()),
                        bytes:  p.patched_source.clone(),
                    },
                    Change::Module {
                        path:  p.module.clone(),
                        bytes: resolution.module.clone(),
                    },
                ],
                &p.manifest,
                &p.manifest_before,
                &p.patched_manifest,
            ),
            Self::Member(p) => (
                vec![Change::Directory {
                    path:  p.destination.clone(),
                    files: p.files.clone(),
                }],
                &p.manifest,
                &p.manifest_before,
                &p.patched_manifest,
            ),
        };
        if *after != before.bytes {
            changes.push(Change::File {
                path:   manifest.clone(),
                before: Some(before.clone()),
                bytes:  after.clone(),
            });
        }
        let w = self.workspace();
        if w.lock_before.as_ref().map(|b| b.bytes.as_slice()) != Some(resolution.lock.as_slice()) {
            changes.push(Change::File {
                path:   w.lock.clone(),
                before: w.lock_before.clone(),
                bytes:  resolution.lock.clone(),
            });
        }
        changes
    }
}
pub struct AdoptionPlan {
    options:    AdoptOptions,
    project:    PlannedProject,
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
    let (project, resolved) = match options.placement {
        Placement::Main => {
            let p = Project::discover(&options, &tools)?;
            let r = project::resolve(&p, &tools, &options)?;
            (PlannedProject::Main(p), r)
        }
        Placement::Member => {
            let (p, r) = member::prepare(&options, &tools)?;
            (PlannedProject::Member(p), r)
        }
    };
    let changed = project.changes(&resolved).iter().map(|c| c.path().to_path_buf()).collect();
    let resolution = Some(resolved);
    let workspace = project.workspace();
    let summary = AdoptionSummary {
        root: workspace.root.clone(),
        package: options.package.clone(),
        binary: if options.placement == Placement::Main {
            options.binary.clone()
        } else if options.profile == Profile::Web {
            options.package.replace('-', "_")
        } else {
            options.package.clone()
        },
        source: project.source(),
        changed,
        added_packages: resolution.as_ref().map_or(0, |r| r.added_packages),
        added_edges: resolution.as_ref().map_or(0, |r| r.added_edges),
        already_attached: project.already(),
        cargo: tools.cargo.clone(),
        rustc: tools.rustc.clone(),
        lock_present: workspace.lock_before.is_some(),
        placement: options.placement,
        profile: options.profile,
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
        if self.project.already() {
            return Ok(self.summary);
        }
        let Some(resolution) = &self.resolution else {
            return Ok(self.summary);
        };
        let changes = self.project.changes(resolution);
        let workspace = self.project.workspace();
        let mut transaction = if self.options.placement == Placement::Member {
            Transaction::new_member(changes, &workspace.root)?
        } else {
            Transaction::new(changes)?
        };
        if let Err(error) = transaction.apply() {
            return Err(transaction.rollback(error));
        }
        let verified = (|| {
            let metadata = self.tools.project_metadata(&workspace.root, self.options.offline, false, true)?;
            let lock = FileState::read(&workspace.lock)?.ok_or_else(|| Error::new(Kind::Apply, Some(workspace.lock.clone()), "installed lock absent"))?;
            if lock.bytes != resolution.lock || Graph::read(&metadata, &workspace.common, &lock.bytes)? != resolution.graph {
                return Err(Error::new(Kind::Graph, Some(workspace.root.clone()), "live locked graph/target differs from the verified plan"));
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
