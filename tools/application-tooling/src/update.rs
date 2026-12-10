//! Local TUF authentication and content staging. The caller owns installation observations,
//! configuration and application readiness. This module has no installer or restart operation.

mod content;
mod selection;
mod state;
mod transport;

pub use selection::{EligiblePackage, KnownRelease, SelectionRefusal};

use crate::package;
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    path::{Path, PathBuf},
};
use tough::{ExpirationEnforcement, RepositoryLoader};
use url::Url;

pub type Result<T> = std::result::Result<T, UpdateError>;
pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub(super) fn hash(bytes: &[u8]) -> String {
    hex(aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes).as_ref())
}

#[derive(Debug)]
pub enum UpdateError {
    Configuration(String),
    Observation(String),
    State(String),
    Busy,
    Interrupted(PathBuf),
    ClockWentBackward,
    Offline(String),
    Untrusted(tough::error::Error),
    Selection(SelectionRefusal),
    Custody(crate::CreateError),
    Io(std::io::Error),
}
impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration(s) => write!(f, "update configuration refused: {s}"),
            Self::Observation(s) => write!(f, "installed observation refused: {s}"),
            Self::State(s) => write!(f, "protected update state refused: {s}"),
            Self::Busy => f.write_str("another operation owns the protected update lock"),
            Self::Interrupted(p) => write!(f, "interrupted or displaced update operation retained at {}; explicit owner recovery is required", p.display()),
            Self::ClockWentBackward => f.write_str("clock precedes the protected credible checkpoint"),
            Self::Offline(s) => write!(f, "configured local repository unavailable: {s}"),
            Self::Untrusted(e) => write!(f, "TUF authentication refused: {e}"),
            Self::Selection(e) => write!(f, "release selection refused: {e}"),
            Self::Custody(e) => write!(f, "update filesystem custody refused: {e}"),
            Self::Io(e) => write!(f, "update I/O failed: {e}"),
        }
    }
}
impl std::error::Error for UpdateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Untrusted(e) => Some(e),
            Self::Selection(e) => Some(e),
            Self::Custody(e) => Some(e),
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}
impl From<crate::CreateError> for UpdateError {
    fn from(e: crate::CreateError) -> Self {
        Self::Custody(e)
    }
}
impl From<std::io::Error> for UpdateError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<SelectionRefusal> for UpdateError {
    fn from(e: SelectionRefusal) -> Self {
        Self::Selection(e)
    }
}
pub(super) fn tuf_error(error: tough::error::Error) -> UpdateError {
    if matches!(&error, tough::error::Error::Transport {source, ..} if source.kind() == tough::TransportErrorKind::FileNotFound) {
        UpdateError::Offline(error.to_string())
    } else {
        UpdateError::Untrusted(error)
    }
}

/// Stable authority for the first native package profile. These are configuration/observation
/// fields, never instructions taken from a downloaded descriptor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallIdentity {
    pub application_id:   String,
    pub bundle_id:        String,
    pub receipt_id:       String,
    pub install_basename: String,
    pub entry_name:       String,
    pub target:           String,
    pub format:           String,
    pub install_scope:    String,
}
impl InstallIdentity {
    fn validate(&self) -> Result<()> {
        let name = |s: &str| !s.is_empty() && !matches!(s, "." | "..") && !s.chars().any(|c| matches!(c, '/' | '\\' | ':') || c.is_control());
        if self
            .application_id
            .split('.')
            .any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
            || self.bundle_id != self.application_id
            || self.receipt_id != format!("{}.installer", self.application_id)
            || !name(&self.install_basename)
            || !name(&self.entry_name)
            || self.target != "aarch64-apple-darwin"
            || self.format != "macos-pkg"
            || self.install_scope != "local-system"
        {
            return Err(UpdateError::Configuration("inconsistent native application/install identity".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallRoute {
    ApplicationManaged,
    PackageManager(String),
}

/// An observation supplied by the actual application/installation owner. Constructing this
/// value does not observe an installed bundle or receipt. No CLI accepts invented revisions
/// and represents them as system observations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedInstallation {
    pub identity:            InstallIdentity,
    pub application_version: String,
    pub installer_revision:  u64,
    pub route:               InstallRoute,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManagedUpdate {
    state:             PathBuf,
    repository:        PathBuf,
    identity:          InstallIdentity,
    channel:           String,
    installer_team_id: String,
}
impl ManagedUpdate {
    fn validate(&self) -> Result<()> {
        self.identity.validate()?;
        if !cfg!(all(target_os = "macos", target_arch = "aarch64"))
            || !self.state.is_absolute()
            || !self.repository.is_absolute()
            || package::absolute(&self.state)? != self.state
            || package::absolute(&self.repository)? != self.repository
            || self.state.starts_with(&self.repository)
            || self.repository.starts_with(&self.state)
            || self.channel.is_empty()
            || self.channel.contains(char::is_control)
            || self.installer_team_id.len() != 10
            || !self.installer_team_id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        {
            return Err(UpdateError::Configuration("explicit native state/source, channel and installer signer policy are inconsistent".into()));
        }
        Ok(())
    }
    /// The root is initialized separately and exclusively. The repository is explicit local
    /// media containing ordinary metadata/ and targets/; there is no default endpoint.
    pub fn new(state: impl AsRef<Path>, repository: impl AsRef<Path>, identity: InstallIdentity, channel: String, installer_team_id: String) -> Result<Self> {
        let state = package::absolute(state.as_ref())?;
        let repository = package::absolute(repository.as_ref())?;
        let config = Self {
            state,
            repository,
            identity,
            channel,
            installer_team_id,
        };
        config.validate()?;
        Ok(config)
    }
    fn observation(&self, installed: &ObservedInstallation) -> Result<()> {
        self.validate()?;
        if self.identity != installed.identity
            || installed.route != InstallRoute::ApplicationManaged
            || installed.installer_revision == 0
            || !selection::canonical_version(&installed.application_version)
        {
            return Err(UpdateError::Observation("identity, route or canonical installed version/revision does not match configured authority".into()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub enum UpdatePolicy {
    Disabled,
    Delegated { manager: String },
    Managed(ManagedUpdate),
}

#[derive(Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    Disabled,
    Delegated { manager: String },
    NoNewer,
    Eligible(EligiblePackage),
}

#[derive(Debug, Serialize)]
#[serde(tag = "result", rename_all = "kebab-case")]
pub enum PlatformVerification {
    Refused { reason: String },
    VerifiedForStaging { installer_team_id: String },
}

/// Authenticated content is distinct from platform clearance and from installation readiness.
/// This API has no apply/restart handoff and never reports an installed update.
#[derive(Debug)]
pub struct StagedContent {
    pub directory: PathBuf,
    pub archive:   PathBuf,
    pub package:   EligiblePackage,
    pub platform:  PlatformVerification,
}
#[derive(Debug)]
pub enum StageOutcome {
    Disabled,
    Delegated { manager: String },
    NoNewer,
    ContentAuthenticated(StagedContent),
}

/// Explicit out-of-band bootstrap into an absent protected root. This never contacts the
/// repository. A steady operation cannot recreate missing/corrupt state.
pub fn initialize(config: &ManagedUpdate, installed: &ObservedInstallation, bootstrap: impl AsRef<Path>) -> Result<()> {
    config.observation(installed)?;
    state::initialize(config, installed, bootstrap.as_ref())
}

/// Authenticate current metadata without fetching a package. Disabled/delegated policies
/// perform no repository or protected-state reads.
pub async fn check(policy: &UpdatePolicy, installed: &ObservedInstallation) -> Result<CheckOutcome> {
    match policy {
        UpdatePolicy::Disabled => Ok(CheckOutcome::Disabled),
        UpdatePolicy::Delegated { manager } => Ok(CheckOutcome::Delegated { manager: manager.clone() }),
        UpdatePolicy::Managed(config) => match execute(config, installed, false).await? {
            Execution::NoNewer => Ok(CheckOutcome::NoNewer),
            Execution::Eligible(p) => Ok(CheckOutcome::Eligible(p)),
            Execution::Staged(_) => unreachable!("check never fetches content"),
        },
    }
}

/// Reload and authenticate current roles before fetching a fresh selected target. Previously
/// returned eligibility, cached bytes and a development packager descriptor confer no authority.
pub async fn stage(policy: &UpdatePolicy, installed: &ObservedInstallation) -> Result<StageOutcome> {
    match policy {
        UpdatePolicy::Disabled => Ok(StageOutcome::Disabled),
        UpdatePolicy::Delegated { manager } => Ok(StageOutcome::Delegated { manager: manager.clone() }),
        UpdatePolicy::Managed(config) => match execute(config, installed, true).await? {
            Execution::NoNewer => Ok(StageOutcome::NoNewer),
            Execution::Staged(p) => Ok(StageOutcome::ContentAuthenticated(p)),
            Execution::Eligible(_) => unreachable!("stage fetches its eligible content"),
        },
    }
}

enum Execution {
    NoNewer,
    Eligible(EligiblePackage),
    Staged(StagedContent),
}

async fn execute(config: &ManagedUpdate, installed: &ObservedInstallation, fetch: bool) -> Result<Execution> {
    config.observation(installed)?;
    let mut store = state::Store::open(config, installed)?;
    let transport = match transport::BoundRepositoryTransport::bind(&config.repository) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(UpdateError::Offline(e.to_string())),
        Err(e) => return Err(UpdateError::Configuration(format!("local repository custody refused: {e}"))),
    };
    let mut operation = store.begin()?;
    let metadata =
        Url::from_directory_path(config.repository.join("metadata")).map_err(|_| UpdateError::Configuration("metadata path cannot be a local URL".into()))?;
    let targets =
        Url::from_directory_path(config.repository.join("targets")).map_err(|_| UpdateError::Configuration("targets path cannot be a local URL".into()))?;
    let root = store.root()?.to_owned();
    let loaded = RepositoryLoader::new(&root, metadata, targets)
        .datastore(&operation.roles.path)
        .transport(transport)
        .expiration_enforcement(ExpirationEnforcement::Safe)
        .load()
        .await;
    // The safe client's datastore contains only its verified progress, including a root
    // promotion before a later refusal. Never promote raw repository bytes into this state.
    operation.checkpoint(&mut store)?;
    let result = match loaded {
        Err(e) => Err(tuf_error(e)),
        Ok(repository) => match selection::from_verified_targets(&repository, config, installed, &store.saved.known) {
            Err(e) => Err(e.into()),
            Ok(None) => Ok(Execution::NoNewer),
            Ok(Some(package)) => {
                store.saved.known.insert(package.release.installer_revision, package.release.clone());
                operation.checkpoint(&mut store)?;
                if fetch {
                    let result = content::fetch(&repository, &package, config, &store, &operation.directory)
                        .await
                        .map(Execution::Staged);
                    operation.checkpoint(&mut store)?;
                    result
                } else {
                    Ok(Execution::Eligible(package))
                }
            }
        },
    };
    operation.finish(&store)?;
    result
}
