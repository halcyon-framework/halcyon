mod admission;
mod adopt;
mod cargo;
mod create;
mod native;
mod package;
pub mod update;

use std::{
    collections::BTreeSet,
    ffi::{OsStr, OsString},
    fmt,
    path::PathBuf,
};

pub use adopt::{AdoptOptions, AdoptionPlan, AdoptionSummary, Placement, plan_adoption};
pub use create::create;
pub use package::{PackageOptions, PackagedArtifact, package};

pub const RUST: &str = "1.100.1";
pub const HALCYON: &str = "0.280.0-beta";
pub const CHECKSUM: &str = "6416a6a13d4306d509486369e1c270ba6dfe273b535de7a91c1004a414253cc7";
pub const HELP: &str = "Local development command (unpublished)\n\ncreate <destination> --name <package> [--profile desktop|web] [--rust 1.100.1] [--halcyon 0.280.0-beta] [--offline]\n\nCreates a standalone desktop or Web Cargo/Git project on Apple Silicon macOS.\nRequires the installed exact Rust/Cargo pair and Git; never installs, builds or launches an application.\n--help displays this command.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Desktop,
    Web,
}
impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Desktop => "desktop",
            Self::Web => "web",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Arguments,
    Host,
    Toolchain,
    Configuration,
    Destination,
    Workspace,
    ChangedInput,
    Write,
    Git,
    Resolution,
    Publication,
    Cleanup,
    Source,
    Graph,
    Apply,
    Recovery,
    Packaging,
}

#[derive(Debug)]
pub struct CreateError {
    pub kind:    ErrorKind,
    pub path:    Option<PathBuf>,
    pub message: String,
}

impl CreateError {
    pub(crate) fn new(kind: ErrorKind, path: impl Into<Option<PathBuf>>, message: impl Into<String>) -> Self {
        Self {
            kind,
            path: path.into(),
            message: message.into(),
        }
    }
}
impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.kind)?;
        if let Some(path) = &self.path {
            write!(f, " at {}", path.display())?;
        }
        write!(f, ": {}", self.message)
    }
}
impl std::error::Error for CreateError {}
pub(crate) type Result<T> = std::result::Result<T, CreateError>;

#[derive(Debug, Clone)]
pub struct CreateOptions {
    pub destination: PathBuf,
    pub name:        String,
    pub profile:     Profile,
    pub rust:        String,
    pub halcyon:     String,
    pub offline:     bool,
}
impl CreateOptions {
    pub fn desktop(destination: PathBuf, name: String) -> Self {
        Self {
            destination,
            name,
            profile: Profile::Desktop,
            rust: RUST.into(),
            halcyon: HALCYON.into(),
            offline: false,
        }
    }
    pub(crate) fn validate(&self) -> Result<()> {
        let invalid = |message| CreateError::new(ErrorKind::Arguments, None, message);
        if self.rust != RUST || self.halcyon != HALCYON {
            return Err(invalid("only Rust/Cargo 1.100.1 with registry Halcyon 0.280.0-beta is qualified"));
        }
        let mut bytes = self.name.bytes();
        if !bytes.next().is_some_and(|b| b.is_ascii_alphabetic() || b == b'_') || !bytes.all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err(invalid(
                "package name must start with an ASCII letter or underscore and contain only ASCII letters, digits, hyphens or underscores; Cargo also validates the rendered target",
            ));
        }
        Ok(())
    }

    pub(crate) fn target_name(&self) -> String {
        match self.profile {
            Profile::Desktop => self.name.clone(),
            Profile::Web => self.name.replace('-', "_"),
        }
    }
}

#[derive(Debug)]
pub enum Command {
    Help,
    Create(CreateOptions),
    Adopt(AdoptOptions),
    Package(PackageOptions),
}

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Command> {
    let args: Vec<_> = args.into_iter().collect();
    fn bad(message: impl Into<String>) -> CreateError {
        CreateError::new(ErrorKind::Arguments, None, message)
    }
    if args.len() == 1 && args[0] == "--help" {
        return Ok(Command::Help);
    }
    if args.first().is_some_and(|a| a == "adopt") {
        return adopt::parse(&args).map(Command::Adopt);
    }
    if args.first().is_some_and(|a| a == "package") {
        return package::parse(&args).map(Command::Package);
    }
    if args.first().is_none_or(|a| a != "create") || args.len() < 2 {
        return Err(bad("expected create <destination> --name <package>; use --help"));
    }
    let mut options = CreateOptions::desktop(PathBuf::from(&args[1]), String::new());
    let mut seen = BTreeSet::new();
    let mut at = 2;
    while at < args.len() {
        let flag = args[at].to_str().ok_or_else(|| bad("option is not UTF-8"))?;
        if !seen.insert(flag) {
            return Err(bad(format!("duplicate option {flag}")));
        }
        if flag == "--offline" {
            options.offline = true;
            at += 1;
            continue;
        }
        if !["--name", "--profile", "--rust", "--halcyon"].contains(&flag) {
            return Err(bad(format!("unrecognized option {flag}")));
        }
        let value = args
            .get(at + 1)
            .and_then(|v| v.to_str())
            .filter(|v| !v.starts_with("--"))
            .ok_or_else(|| bad(format!("missing value for {flag}")))?;
        match flag {
            "--name" => options.name = value.into(),
            "--profile" => {
                options.profile = match value {
                    "desktop" => Profile::Desktop,
                    "web" => Profile::Web,
                    _ => return Err(bad("only profile desktop or web is admitted")),
                };
            }
            "--rust" => options.rust = value.into(),
            "--halcyon" => options.halcyon = value.into(),
            _ => unreachable!(),
        }
        at += 2;
    }
    if !seen.contains("--name") {
        return Err(bad("--name is required"));
    }
    options.validate()?;
    Ok(Command::Create(options))
}

#[derive(Debug)]
pub struct CreatedProject {
    pub path:    PathBuf,
    pub name:    String,
    pub rust:    String,
    pub cargo:   String,
    pub halcyon: String,
    pub profile: Profile,
    pub target:  String,
}

pub fn shell_quote(value: &OsStr) -> String {
    format!("'{}'", value.to_string_lossy().replace('\'', "'\\''"))
}

pub(crate) fn render(options: &CreateOptions) -> Vec<(&'static str, Vec<u8>)> {
    if options.profile == Profile::Web {
        let target = options.target_name();
        let manifest = include_str!("../templates/web/Cargo.toml")
            .replace("name = \"halcyon-starter\"", &format!("name = {}", toml::Value::String(options.name.clone())))
            .replace("name = \"halcyon_starter\"", &format!("name = {}", toml::Value::String(target.clone())));
        return vec![
            (".gitignore", include_bytes!("../templates/desktop/.gitignore").to_vec()),
            ("Cargo.toml", manifest.into_bytes()),
            ("rust-toolchain.toml", include_bytes!("../templates/desktop/rust-toolchain.toml").to_vec()),
            ("src/app.rs", include_bytes!("../templates/desktop/src/app.rs").to_vec()),
            ("src/lib.rs", include_bytes!("../templates/web/src/lib.rs").to_vec()),
            (
                "index.html",
                include_str!("../templates/web/index.html")
                    .replace("halcyon_starter.js", &format!("{target}.js"))
                    .into_bytes(),
            ),
            ("README.md", include_str!("../templates/web/README.md").replace("halcyon_starter", &target).into_bytes()),
        ];
    }
    let manifest = include_str!("../templates/desktop/Cargo.toml").replacen(
        "name = \"halcyon-starter\"",
        &format!("name = {}", toml::Value::String(options.name.clone())),
        1,
    );
    let readme = include_str!("../templates/desktop/README.md")
        .replace(
            "Copy this directory into a new independent directory to create a native Cargo\napplication using",
            "This independent native Cargo application uses",
        )
        .replace("The copied source", "The source")
        .replace("From the independent copy, generate its own lockfile and run:", "Its own lockfile is already resolved. From this project, build and run:")
        .replace("cargo generate-lockfile", &format!("cargo build --locked --bin {}", options.name))
        .replace("--bin halcyon-starter", &format!("--bin {}", options.name));
    vec![
        (".gitignore", include_bytes!("../templates/desktop/.gitignore").to_vec()),
        ("Cargo.toml", manifest.into_bytes()),
        ("rust-toolchain.toml", include_bytes!("../templates/desktop/rust-toolchain.toml").to_vec()),
        ("src/app.rs", include_bytes!("../templates/desktop/src/app.rs").to_vec()),
        ("src/main.rs", include_bytes!("../templates/desktop/src/main.rs").to_vec()),
        ("README.md", readme.into_bytes()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adapter_refuses_duplicate_unknown_and_unqualified_inputs() {
        for args in [
            vec!["create", "new", "--name", "ok", "--offline", "--offline"],
            vec!["create", "new", "--name", "ok", "--profile", "mobile"],
            vec!["create", "new", "--name", "ok", "--halcyon", "0.274.0-beta"],
            vec!["create", "new", "--name", "bad/name"],
            vec!["create", "new", "--other", "ok"],
            vec!["create", "new", "--name"],
        ] {
            assert_eq!(parse(args.into_iter().map(OsString::from)).unwrap_err().kind, ErrorKind::Arguments);
        }
        assert!(matches!(parse([OsString::from("--help")]).unwrap(), Command::Help));
    }
}
