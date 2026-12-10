use crate::{CreateError as Error, CreateOptions, ErrorKind as Kind, RUST, Result};
use serde_json::Value;
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[derive(Debug)]
pub(crate) struct Tools {
    pub cargo: PathBuf,
    pub rustc: PathBuf,
    pub git:   PathBuf,
}

impl Tools {
    pub fn discover() -> Result<Self> {
        Self::discover_inner(None, None)
    }

    pub fn for_project(root: &Path, explicit: Option<&str>) -> Result<Self> {
        if explicit.is_some_and(|version| version != RUST) {
            return Err(Error::new(Kind::Toolchain, Some(root.to_path_buf()), "only the qualified installed 1.100.1 pair is admitted"));
        }
        Self::discover_inner(Some(root), explicit)
    }

    fn discover_inner(project: Option<&Path>, explicit: Option<&str>) -> Result<Self> {
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            return Err(Error::new(Kind::Host, None, "desktop Create is qualified only on Apple Silicon macOS; no publication fallback"));
        }
        for (key, _) in env::vars_os() {
            let key = key.to_string_lossy();
            if (matches!(
                key.as_ref(),
                "RUSTC"
                    | "RUSTDOC"
                    | "RUSTC_WRAPPER"
                    | "RUSTC_WORKSPACE_WRAPPER"
                    | "RUSTFLAGS"
                    | "RUSTDOCFLAGS"
                    | "CARGO_ENCODED_RUSTFLAGS"
                    | "RUSTUP_TOOLCHAIN"
            ) && !(project.is_some() && key == "RUSTUP_TOOLCHAIN"))
                || key.starts_with("CARGO_BUILD_RUST")
                || key == "DYLD_INSERT_LIBRARIES"
                || key == "LD_PRELOAD"
                || [
                    "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER",
                    "CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER",
                    "CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS",
                ]
                .contains(&key.as_ref())
            {
                return Err(Error::new(
                    Kind::Configuration,
                    None,
                    format!("compiler override {key} cannot be represented by this qualified toolchain; unset it explicitly"),
                ));
            }
            if key == "CARGO_BUILD_TARGET" && env::var(key.as_ref()).as_deref() != Ok("aarch64-apple-darwin") {
                return Err(Error::new(Kind::Configuration, None, "CARGO_BUILD_TARGET does not select the qualified native desktop"));
            }
        }
        let home = env::var_os("RUSTUP_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|v| PathBuf::from(v).join(".rustup")))
            .ok_or_else(|| Error::new(Kind::Toolchain, None, "no installed toolchain root; set RUSTUP_HOME"))?;
        let directory = home.join("toolchains");
        let mut candidates: Vec<_> = fs::read_dir(&directory)
            .map_err(|e| Error::new(Kind::Toolchain, Some(directory.clone()), e.to_string()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        candidates.sort();
        let mut selected = None;
        for candidate in candidates {
            let cargo = candidate.join("bin/cargo");
            let rustc = candidate.join("bin/rustc");
            if native_binary(&cargo) && native_binary(&rustc) && version(&cargo).as_deref() == Some(RUST) && version(&rustc).as_deref() == Some(RUST) {
                if host(&cargo).as_deref() != Some("aarch64-apple-darwin") || host(&rustc).as_deref() != Some("aarch64-apple-darwin") {
                    continue;
                }
                selected = Some((
                    cargo.canonicalize().map_err(|e| Error::new(Kind::Toolchain, Some(cargo), e.to_string()))?,
                    rustc.canonicalize().map_err(|e| Error::new(Kind::Toolchain, Some(rustc), e.to_string()))?,
                ));
                break;
            }
        }
        let (mut cargo, mut rustc) = selected.ok_or_else(|| {
            Error::new(Kind::Toolchain, Some(directory), "installed Rust and Cargo 1.100.1 pair not found; no shim or installation was invoked")
        })?;
        if let Some(root) = project.filter(|_| explicit.is_none()) {
            let which = |tool: &str| -> Result<PathBuf> {
                let output = Command::new("rustup")
                    .current_dir(root)
                    .env("RUSTUP_AUTO_INSTALL", "0")
                    .args(["which", tool])
                    .output()
                    .map_err(|e| Error::new(Kind::Toolchain, Some(root.to_path_buf()), e.to_string()))?;
                if !output.status.success() {
                    return Err(Error::new(
                        Kind::Toolchain,
                        Some(root.to_path_buf()),
                        format!("effective {tool} unavailable without installation: {}", String::from_utf8_lossy(&output.stderr).trim()),
                    ));
                }
                let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
                if !native_binary(&path) || version(&path).as_deref() != Some(RUST) || host(&path).as_deref() != Some("aarch64-apple-darwin") {
                    return Err(Error::new(Kind::Toolchain, Some(path), "effective project toolchain is not the qualified native 1.100.1 pair"));
                }
                path.canonicalize().map_err(|e| Error::new(Kind::Toolchain, Some(path), e.to_string()))
            };
            cargo = which("cargo")?;
            rustc = which("rustc")?;
        }
        let git = env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .map(|p| p.join("git"))
            .find(|p| p.is_file())
            .ok_or_else(|| Error::new(Kind::Git, None, "Git executable is unavailable on PATH"))?
            .canonicalize()
            .map_err(|e| Error::new(Kind::Git, None, e.to_string()))?;
        let tools = Self { cargo, rustc, git };
        let output = tools
            .git_command()
            .arg("--version")
            .output()
            .map_err(|e| Error::new(Kind::Git, None, e.to_string()))?;
        if !output.status.success() {
            return Err(Error::new(Kind::Git, None, "Git version check failed"));
        }
        Ok(tools)
    }

    pub fn command(&self, options: &CreateOptions) -> Command {
        self.command_offline(options.offline)
    }

    pub fn command_offline(&self, offline: bool) -> Command {
        let mut command = Command::new(&self.cargo);
        let mut paths = vec![self.rustc.parent().unwrap().to_path_buf()];
        paths.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
        command.env("PATH", env::join_paths(paths).expect("existing PATH components"));
        command.env("RUSTC", &self.rustc);
        if offline {
            command.arg("--offline");
        }
        command
    }

    pub fn project_metadata(&self, directory: &Path, offline: bool, no_deps: bool, locked: bool) -> Result<Value> {
        let mut command = self.command_offline(offline);
        command.current_dir(directory).args(["metadata", "--format-version", "1"]);
        if locked {
            command.arg("--locked");
        }
        if no_deps {
            command.arg("--no-deps");
        }
        decode(
            command
                .output()
                .map_err(|e| Error::new(Kind::Resolution, Some(directory.to_path_buf()), e.to_string()))?,
            directory,
        )
    }

    pub fn revalidate(&self) -> Result<()> {
        if !native_binary(&self.cargo)
            || !native_binary(&self.rustc)
            || version(&self.cargo).as_deref() != Some(RUST)
            || version(&self.rustc).as_deref() != Some(RUST)
        {
            return Err(Error::new(Kind::Toolchain, None, "selected installed compiler/Cargo changed since admission"));
        }
        if host(&self.cargo).as_deref() != Some("aarch64-apple-darwin") || host(&self.rustc).as_deref() != Some("aarch64-apple-darwin") {
            return Err(Error::new(Kind::Toolchain, None, "selected toolchain host changed; only native aarch64-apple-darwin is admitted"));
        }
        Ok(())
    }

    pub fn metadata(&self, directory: &Path, options: &CreateOptions, no_deps: bool) -> Result<Value> {
        let mut command = self.command(options);
        command.current_dir(directory).args(["metadata", "--locked", "--format-version", "1"]);
        if no_deps {
            command.arg("--no-deps");
        }
        let output = command
            .output()
            .map_err(|e| Error::new(Kind::Resolution, Some(directory.to_path_buf()), e.to_string()))?;
        decode(output, directory)
    }

    pub fn git_command(&self) -> Command {
        let mut command = Command::new(&self.git);
        for (key, _) in env::vars_os() {
            if key.to_string_lossy().starts_with("GIT_") {
                command.env_remove(key);
            }
        }
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_TERMINAL_PROMPT", "0");
        command
    }
}

fn native_binary(path: &Path) -> bool {
    let Ok(path) = path.canonicalize() else { return false };
    if path.file_name().is_some_and(|p| p == "rustup") {
        return false;
    }
    let mut magic = [0u8; 4];
    fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic)).is_ok()
        && [
            [0xcf, 0xfa, 0xed, 0xfe],
            [0xfe, 0xed, 0xfa, 0xcf],
            [0xca, 0xfe, 0xba, 0xbe],
            [0xbe, 0xba, 0xfe, 0xca],
        ]
        .contains(&magic)
}
fn version(path: &Path) -> Option<String> {
    let output = Command::new(path).arg("--version").output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).split_whitespace().nth(1).unwrap_or_default().to_owned())
}
fn host(path: &Path) -> Option<String> {
    let output = Command::new(path).arg("-vV").output().ok()?;
    output
        .status
        .success()
        .then(|| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .find_map(|line| line.strip_prefix("host: ").map(str::to_owned))
        })
        .flatten()
}

pub(crate) fn decode(output: Output, path: &Path) -> Result<Value> {
    if !output.status.success() {
        return Err(Error::new(Kind::Resolution, Some(path.to_path_buf()), String::from_utf8_lossy(&output.stderr).trim().to_owned()));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| Error::new(Kind::Resolution, Some(path.to_path_buf()), format!("Cargo metadata was not JSON: {e}")))
}

pub(crate) fn config_candidates(directory: &Path) -> Vec<PathBuf> {
    let mut result = Vec::new();
    if let Some(home) = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".cargo")))
    {
        result.extend([home.join("config"), home.join("config.toml")]);
    }
    for parent in directory.ancestors().collect::<Vec<_>>().into_iter().rev() {
        result.extend([parent.join(".cargo/config"), parent.join(".cargo/config.toml")]);
    }
    result
}

pub(crate) fn config_paths(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut unique = Vec::new();
    for path in config_candidates(directory) {
        if fs::symlink_metadata(&path).is_ok() && !unique.contains(&path) {
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && !m.file_type().is_symlink()) {
                return Err(Error::new(Kind::Configuration, Some(path), "Cargo configuration link or special file cannot be represented"));
            }
            validate_config(&path)?;
            unique.push(path);
        }
    }
    Ok(unique)
}

fn validate_config(path: &Path) -> Result<()> {
    let text = fs::read_to_string(path).map_err(|e| Error::new(Kind::Configuration, Some(path.to_path_buf()), e.to_string()))?;
    let value: toml::Value = toml::from_str(&text).map_err(|e| Error::new(Kind::Configuration, Some(path.to_path_buf()), e.to_string()))?;
    let refused = |reason| Error::new(Kind::Configuration, Some(path.to_path_buf()), reason);
    if let Some(build) = value.get("build").and_then(toml::Value::as_table) {
        if build
            .keys()
            .any(|k| ["rustc", "rustc-wrapper", "rustc-workspace-wrapper", "rustflags", "rustdocflags"].contains(&k.as_str()))
        {
            return Err(refused("compiler redirection in Cargo configuration cannot be represented"));
        }
        if build.get("target").is_some_and(|v| v.as_str() != Some("aarch64-apple-darwin")) {
            return Err(refused("Cargo build.target does not select the qualified native desktop"));
        }
    }
    if let Some(values) = value.get("env").and_then(toml::Value::as_table) {
        if values
            .keys()
            .any(|k| k.starts_with("RUST") || k.starts_with("CARGO") || k.starts_with("GIT") || k.starts_with("DYLD"))
        {
            return Err(refused("Cargo env overrides compiler/source/process custody; this input cannot be represented"));
        }
    }
    if let Some(target) = value.get("target").and_then(toml::Value::as_table) {
        for (key, entry) in target {
            if (key == "aarch64-apple-darwin" || key.starts_with("cfg("))
                && entry
                    .as_table()
                    .is_some_and(|t| t.keys().any(|k| ["runner", "linker", "rustflags"].contains(&k.as_str())))
            {
                return Err(refused("native target command/flag override cannot be represented"));
            }
        }
    }
    Ok(())
}
