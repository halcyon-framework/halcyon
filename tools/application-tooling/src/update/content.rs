use super::{EligiblePackage, ManagedUpdate, PlatformVerification, Result, StagedContent, UpdateError, hash, hex, state::Store, tuf_error};
use crate::{
    native::{self, Directory, Identity},
    package::{self, FileStamp, Tree},
};
use aws_lc_rs::digest::{Context, SHA256};
use futures_util::{StreamExt, pin_mut};
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use tough::Repository;

fn inventory(root: &Directory) -> Result<BTreeSet<PathBuf>> {
    fn walk(root: &Path, path: &Path, out: &mut BTreeSet<PathBuf>) -> Result<()> {
        out.insert(
            path.strip_prefix(root)
                .map_err(|_| UpdateError::State("inspection escaped owner".into()))?
                .to_owned(),
        );
        for item in fs::read_dir(path)? {
            let p = item?.path();
            let m = fs::symlink_metadata(&p)?;
            if m.file_type().is_symlink() || (!m.is_dir() && !m.is_file()) {
                return Err(UpdateError::Interrupted(root.to_owned()));
            }
            if m.is_dir() {
                walk(root, &p, out)?;
            } else {
                out.insert(
                    p.strip_prefix(root)
                        .map_err(|_| UpdateError::State("inspection escaped owner".into()))?
                        .to_owned(),
                );
            }
        }
        Ok(())
    }
    if !root.unchanged() {
        return Err(UpdateError::Interrupted(root.retained_path()));
    }
    let mut out = BTreeSet::new();
    walk(&root.path, &root.path, &mut out)?;
    Ok(out)
}

fn refused(reason: &str) -> PlatformVerification {
    PlatformVerification::Refused { reason: reason.into() }
}
fn platform(config: &ManagedUpdate, package: &EligiblePackage, directory: &Directory) -> Result<PlatformVerification> {
    let archive = directory.path.join("artifact.pkg");
    let signature = Command::new("/usr/sbin/pkgutil").arg("--check-signature").arg(&archive).output()?;
    if !signature.status.success() {
        return Ok(refused("native installer signature verification refused; authenticated content is not platform-authorized"));
    }
    let text = String::from_utf8_lossy(&signature.stdout);
    let suffix = format!(" ({})", config.installer_team_id);
    if !text
        .lines()
        .any(|line| line.trim().starts_with("1. Developer ID Installer:") && line.trim().ends_with(&suffix))
    {
        return Ok(refused("installer leaf certificate does not match configured Developer ID Installer team"));
    }
    let assessment = Command::new("/usr/sbin/spctl")
        .args(["--assess", "--type", "install", "--no-cache", "--verbose=2"])
        .arg(&archive)
        .output()?;
    if !assessment.status.success() {
        return Ok(refused("operating-system installer trust assessment refused"));
    }
    let expanded = directory.path.join("expanded");
    let expansion = Command::new("/usr/sbin/pkgutil").arg("--expand-full").arg(&archive).arg(&expanded).output()?;
    if !expansion.status.success() {
        return Err(UpdateError::Interrupted(directory.retained_path()));
    }
    let owned = Directory::open(&expanded)?;
    let tree = Tree::capture(&owned, &inventory(&owned)?)?;
    let identity = package::ArchiveIdentity {
        application_id:      &config.identity.application_id,
        application_version: &package.release.application_version,
        installer_revision:  package.release.installer_revision,
        install_basename:    &config.identity.install_basename,
        entry_name:          &config.identity.entry_name,
    };
    let inspected = package::inspect_update_archive(&directory.path, identity);
    tree.remove(directory, "expanded")?;
    Ok(if inspected.is_ok() {
        PlatformVerification::VerifiedForStaging {
            installer_team_id: config.installer_team_id.clone(),
        }
    } else {
        refused("signed package structure, architecture or install identity does not match authenticated release/configuration")
    })
}

pub(super) async fn fetch(
    repository: &Repository,
    package: &EligiblePackage,
    config: &ManagedUpdate,
    store: &Store,
    operation: &Directory,
) -> Result<StagedContent> {
    let stream = repository
        .read_target(&package.target_name)
        .await
        .map_err(tuf_error)?
        .ok_or_else(|| UpdateError::State("authenticated selected target disappeared".into()))?;
    let stages = store.stages()?;
    let final_name = format!("r{}-{}", package.release.installer_revision, package.release.archive_sha256);
    native::absent(&stages.path.join(&final_name))?;
    let directory = operation.create_directory("content")?;
    let mut file = directory.create_file("artifact.pkg", 0o600)?;
    let identity = Identity::of(&file.metadata()?);
    let mut digest = Context::new(&SHA256);
    let mut length = 0u64;
    pin_mut!(stream);
    let mut failure = None;
    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(bytes) => {
                if let Err(e) = file.write_all(&bytes) {
                    failure = Some(UpdateError::Io(e));
                    break;
                }
                digest.update(&bytes);
                length = length
                    .checked_add(bytes.len() as u64)
                    .ok_or_else(|| UpdateError::State("target length overflow".into()))?;
                if length > package.release.archive_length {
                    failure = Some(UpdateError::State("target exceeds authenticated length".into()));
                    break;
                }
            }
            Err(error) => {
                failure = Some(tuf_error(error));
                break;
            }
        }
    }
    file.sync_all()?;
    let actual = FileStamp {
        identity,
        length,
        sha256: hex(digest.finish().as_ref()),
    };
    if FileStamp::read(&directory, "artifact.pkg")? != actual {
        return Err(UpdateError::Interrupted(directory.retained_path()));
    }
    if failure.is_none() && (actual.length != package.release.archive_length || actual.sha256 != package.release.archive_sha256) {
        failure = Some(UpdateError::State("independent length/digest does not match authenticated target".into()));
    }
    if let Some(error) = failure {
        directory.remove_file("artifact.pkg")?;
        if !directory.unchanged() {
            return Err(UpdateError::Interrupted(directory.retained_path()));
        }
        operation.remove_directory("content")?;
        return Err(error);
    }
    let platform = platform(config, package, &directory)?;
    // Platform tools cannot confer custody on a displaced input, even if they return success.
    if FileStamp::read(&directory, "artifact.pkg")? != actual {
        return Err(UpdateError::Interrupted(directory.retained_path()));
    }
    let record=serde_json::to_vec_pretty(&json!({"schema_version":1,"status":"authenticated-content-only","installation_ready":false,
        "target_name":package.target_name.raw(),"application_id":config.identity.application_id,"channel":config.channel,"target":config.identity.target,
        "format":config.identity.format,"install_scope":config.identity.install_scope,"bundle_id":config.identity.bundle_id,"receipt_id":config.identity.receipt_id,
        "application_version":package.release.application_version,"installer_revision":package.release.installer_revision,"archive_filename":"artifact.pkg",
        "archive_length":actual.length,"archive_sha256":actual.sha256,"platform":platform}))
        .map_err(|e|UpdateError::State(e.to_string()))?;
    directory.write_new_mode("content.json", &record, 0o600)?;
    let record_stamp = FileStamp::read(&directory, "content.json")?;
    if record_stamp.sha256 != hash(&record) {
        return Err(UpdateError::Interrupted(directory.retained_path()));
    }
    let tree = Tree::capture(&directory, &["", "artifact.pkg", "content.json"].into_iter().map(PathBuf::from).collect())?;
    store.revalidate()?;
    if !operation.unchanged() || !stages.unchanged() {
        return Err(UpdateError::Interrupted(directory.retained_path()));
    }
    if let Err(error) = native::publish(operation, "content", &stages, final_name.as_ref()) {
        tree.remove(operation, "content")?;
        return Err(error.into());
    }
    stages.file.sync_all()?;
    operation.file.sync_all()?;
    let published = Directory::open(&stages.path.join(final_name))?;
    if published.identity != directory.identity {
        return Err(UpdateError::Interrupted(published.retained_path()));
    }
    tree.verify(&published)?;
    store.revalidate()?;
    Ok(StagedContent {
        archive: published.path.join("artifact.pkg"),
        directory: published.path,
        package: package.clone(),
        platform,
    })
}
