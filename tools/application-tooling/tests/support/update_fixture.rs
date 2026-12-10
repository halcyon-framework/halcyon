use halcyon_application_tooling::update::{self, InstallIdentity, InstallRoute, ManagedUpdate, ObservedInstallation, UpdatePolicy};
use serde_json::{Value, json};
use std::{
    fs,
    num::NonZeroU64,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
};
use tough::{
    TargetName,
    editor::{RepositoryEditor, signed::PathExists},
    key_source::{KeySource, LocalKeySource},
    schema::Target,
};

pub fn upstream() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(|| {
        let output = Command::new(env!("CARGO"))
            .args([
                "metadata",
                "--locked",
                "--offline",
                "--filter-platform",
                "aarch64-apple-darwin",
                "--format-version",
                "1",
                "--manifest-path",
            ])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml"))
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let metadata: Value = serde_json::from_slice(&output.stdout).unwrap();
        let package = metadata["packages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == "tough" && p["version"] == "0.24.1")
            .unwrap();
        assert!(package["source"].as_str().unwrap().starts_with("registry+"));
        PathBuf::from(package["manifest_path"].as_str().unwrap()).parent().unwrap().join("tests/data")
    })
    .clone()
}
pub fn identity() -> InstallIdentity {
    InstallIdentity {
        application_id:   "org.example.update-fixture".into(),
        bundle_id:        "org.example.update-fixture".into(),
        receipt_id:       "org.example.update-fixture.installer".into(),
        install_basename: "Update Fixture".into(),
        entry_name:       "fixture".into(),
        target:           "aarch64-apple-darwin".into(),
        format:           "macos-pkg".into(),
        install_scope:    "local-system".into(),
    }
}
pub fn observation(identity: InstallIdentity) -> ObservedInstallation {
    ObservedInstallation {
        identity,
        application_version: "0.1.0".into(),
        installer_revision: 1,
        route: InstallRoute::ApplicationManaged,
    }
}
pub fn config(root: &Path, identity: InstallIdentity) -> ManagedUpdate {
    ManagedUpdate::new(root.join("state"), root.join("repository"), identity, "stable".into(), "ABCDEFGHIJ".into()).unwrap()
}
pub fn policy(config: &ManagedUpdate) -> UpdatePolicy {
    UpdatePolicy::Managed(config.clone())
}

pub struct Fixture {
    pub root:      tempfile::TempDir,
    pub config:    ManagedUpdate,
    pub installed: ObservedInstallation,
    pub bootstrap: PathBuf,
    key:           PathBuf,
    pub old:       PathBuf,
    pub new:       PathBuf,
}
impl Fixture {
    pub fn new() -> Self {
        let root = tempfile::tempdir_in("/private/tmp").unwrap();
        let config = config(root.path(), identity());
        let installed = observation(identity());
        let bootstrap = root.path().join("out-of-band-root.json");
        fs::copy(upstream().join("simple-rsa/root.json"), &bootstrap).unwrap();
        let key = root.path().join("test-only-signing-key.pem");
        fs::copy(upstream().join("snakeoil.pem"), &key).unwrap();
        fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
        let old = root.path().join("one.pkg");
        let new = root.path().join("two.pkg");
        fs::write(&old, b"test-only old archive payload\n").unwrap();
        fs::write(&new, b"test-only next archive payload, not a platform-signed installer\n").unwrap();
        Self {
            root,
            config,
            installed,
            bootstrap,
            key,
            old,
            new,
        }
    }
    pub fn initialize(&self) {
        update::initialize(&self.config, &self.installed, &self.bootstrap).unwrap();
    }
    pub fn repo(&self) -> PathBuf {
        self.root.path().join("repository")
    }
    pub fn state(&self) -> PathBuf {
        self.root.path().join("state")
    }
    pub async fn releases(&self, version: u64, releases: &[(&str, &Path, u64, &str, &str)], expired: bool) -> PathBuf {
        build_repository(self.root.path(), &self.bootstrap, &self.key, &self.installed.identity, version, releases, expired).await
    }
    pub fn publish(&self, built: &Path) {
        replace_media(&self.repo(), built);
    }
    pub fn checkpoint(&self) -> Value {
        serde_json::from_slice(&fs::read(self.state().join("checkpoint.json")).unwrap()).unwrap()
    }
    pub fn assert_no_stage(&self) {
        assert_eq!(fs::read_dir(self.state().join("stages")).unwrap().count(), 0);
        assert!(!self.state().join("operation").exists());
    }
}

pub async fn build_repository(
    root: &Path,
    bootstrap: &Path,
    key: &Path,
    identity: &InstallIdentity,
    version: u64,
    releases: &[(&str, &Path, u64, &str, &str)],
    expired: bool,
) -> PathBuf {
    let built = tempfile::Builder::new().prefix("signed-media-").tempdir_in(root).unwrap().keep();
    let mut editor = RepositoryEditor::new(bootstrap).await.unwrap();
    let v = NonZeroU64::new(version).unwrap();
    let expiry = if expired { "1998-01-01T00:00:00Z" } else { "2222-01-01T00:00:00Z" };
    editor
        .targets_expires(expiry.parse().unwrap())
        .unwrap()
        .targets_version(v)
        .unwrap()
        .snapshot_expires(expiry.parse().unwrap())
        .snapshot_version(v)
        .timestamp_expires(expiry.parse().unwrap())
        .timestamp_version(v);
    for &(name, file, revision, channel, target) in releases {
        let mut metadata = Target::from_path(file).await.unwrap();
        metadata.custom.insert(
            "halcyon".into(),
            json!({"application_id":identity.application_id,"channel":channel,"target":target,
            "format":identity.format,"install_scope":identity.install_scope,"bundle_id":identity.bundle_id,"receipt_id":identity.receipt_id,
            "application_version":if revision==1{"0.1.0"}else{"0.1.1"},"installer_revision":revision}),
        );
        editor.add_target(name, metadata).unwrap();
    }
    let keys: &[Box<dyn KeySource>] = &[Box::new(LocalKeySource { path: key.to_owned() })];
    let signed = editor.sign(keys).await.unwrap();
    signed.write(built.join("metadata")).await.unwrap();
    fs::create_dir(built.join("targets")).unwrap();
    for &(name, file, _, _, _) in releases {
        signed
            .copy_target(file, &built.join("targets"), PathExists::Fail, Some(&TargetName::new(name).unwrap()))
            .await
            .unwrap();
    }
    built
}
pub fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let p = entry.unwrap().path();
        if p.is_dir() {
            copy_tree(&p, &to.join(p.file_name().unwrap()))
        } else {
            fs::copy(&p, to.join(p.file_name().unwrap())).unwrap();
        }
    }
}
pub fn replace_media(repository: &Path, built: &Path) {
    if repository.exists() {
        let previous = tempfile::Builder::new()
            .prefix("previous-media-")
            .tempdir_in(repository.parent().unwrap())
            .unwrap();
        fs::rename(repository, previous.path().join("repository")).unwrap();
    }
    copy_tree(built, repository);
}
pub fn target_path(repository: &Path, name: &str) -> PathBuf {
    fs::read_dir(repository.join("targets"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap().to_string_lossy().ends_with(&format!(".{name}")))
        .unwrap()
}
