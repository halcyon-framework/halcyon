#![cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[path = "support/update_fixture.rs"]
mod fixture;
use fixture::*;
use halcyon_application_tooling::update::{
    self, CheckOutcome, InstallRoute, ManagedUpdate, PlatformVerification, SelectionRefusal, StageOutcome, UpdateError, UpdatePolicy,
};
use serde_json::{Value, json};
use std::{
    fs,
    os::{fd::AsRawFd, unix::fs::PermissionsExt},
};

#[tokio::test]
async fn decoded_managed_authority_is_revalidated_before_any_operation() {
    let f = Fixture::new();
    fs::create_dir(f.repo()).unwrap();
    fs::write(f.repo().join("untouched"), b"repository sentinel").unwrap();
    let mut encoded = serde_json::to_value(&f.config).unwrap();
    encoded["state"] = json!(f.repo().join("would-be-state"));
    let decoded: ManagedUpdate = serde_json::from_value(encoded).unwrap();
    let missing_bootstrap = f.root.path().join("must-not-be-read.json");
    assert!(matches!(update::initialize(&decoded, &f.installed, &missing_bootstrap), Err(UpdateError::Configuration(_))));
    assert!(matches!(update::check(&policy(&decoded), &f.installed).await, Err(UpdateError::Configuration(_))));
    assert!(matches!(update::stage(&policy(&decoded), &f.installed).await, Err(UpdateError::Configuration(_))));
    assert_eq!(fs::read(f.repo().join("untouched")).unwrap(), b"repository sentinel");
    assert_eq!(fs::read_dir(f.repo()).unwrap().count(), 1);
    assert!(!f.state().exists() && !f.repo().join("would-be-state").exists());
    let round_trip: ManagedUpdate = serde_json::from_value(serde_json::to_value(&f.config).unwrap()).unwrap();
    assert_eq!(round_trip, f.config);
}

#[tokio::test]
async fn signed_selection_streamed_bytes_and_platform_clearance_are_distinct() {
    let f = Fixture::new();
    let releases = [
        ("old.pkg", f.old.as_path(), 1, "stable", "aarch64-apple-darwin"),
        ("next.pkg", f.new.as_path(), 2, "stable", "aarch64-apple-darwin"),
        ("other-channel.pkg", f.new.as_path(), 9, "canary", "aarch64-apple-darwin"),
        ("other-target.pkg", f.new.as_path(), 9, "stable", "x86_64-pc-windows-msvc"),
    ];
    let repo = f.releases(2, &releases, false).await;
    f.publish(&repo);
    f.initialize();
    let CheckOutcome::Eligible(eligible) = update::check(&policy(&f.config), &f.installed).await.unwrap() else {
        panic!("expected eligible content")
    };
    assert_eq!(eligible.target_name.raw(), "next.pkg");
    assert_eq!(eligible.release.installer_revision, 2);
    assert!(f.checkpoint()["known"]["2"].is_object());
    let StageOutcome::ContentAuthenticated(staged) = update::stage(&policy(&f.config), &f.installed).await.unwrap() else {
        panic!("no staged content")
    };
    assert_eq!(fs::read(&staged.archive).unwrap(), fs::read(&f.new).unwrap());
    assert_eq!(staged.package, eligible);
    assert!(matches!(staged.platform, PlatformVerification::Refused { .. }));
    let record: Value = serde_json::from_slice(&fs::read(staged.directory.join("content.json")).unwrap()).unwrap();
    assert_eq!(record["installation_ready"], false);
    assert_eq!(record["status"], "authenticated-content-only");
    assert_eq!(record["archive_sha256"], eligible.release.archive_sha256);
    assert_eq!(record["platform"]["result"], "refused");
    assert_eq!(fs::metadata(&staged.archive).unwrap().permissions().mode() & 0o777, 0o600);
    assert!(!f.state().join("operation").exists());
    let before = fs::read(staged.directory.join("content.json")).unwrap();
    assert!(update::stage(&policy(&f.config), &f.installed).await.is_err());
    assert_eq!(fs::read(staged.directory.join("content.json")).unwrap(), before);
    let mut installed = f.installed.clone();
    installed.installer_revision = 2;
    installed.application_version = "0.1.1".into();
    assert_eq!(update::check(&policy(&f.config), &installed).await.unwrap(), CheckOutcome::NoNewer);
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Observation(_))));
}

#[tokio::test]
async fn rollback_repurposed_revision_and_ambiguous_signed_releases_refuse() {
    let f = Fixture::new();
    f.initialize();
    let next = f.releases(2, &[("next.pkg", &f.new, 3, "stable", "aarch64-apple-darwin")], false).await;
    f.publish(&next);
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await.unwrap(), CheckOutcome::Eligible(_)));
    let rollback = f.releases(1, &[("older.pkg", &f.old, 2, "stable", "aarch64-apple-darwin")], false).await;
    f.publish(&rollback);
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Untrusted(_))));
    assert_eq!(f.checkpoint()["versions"]["timestamp.json"], 2);
    let older = f.releases(3, &[("older.pkg", &f.old, 2, "stable", "aarch64-apple-darwin")], false).await;
    f.publish(&older);
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Selection(SelectionRefusal::NonMonotonicRelease))));
    let repurposed = f.releases(4, &[("changed.pkg", &f.old, 3, "stable", "aarch64-apple-darwin")], false).await;
    f.publish(&repurposed);
    assert!(matches!(update::stage(&policy(&f.config), &f.installed).await, Err(UpdateError::Selection(SelectionRefusal::RepurposedRevision(3)))));
    let ambiguous = f
        .releases(
            5,
            &[
                ("one.pkg", &f.new, 4, "stable", "aarch64-apple-darwin"),
                ("two.pkg", &f.new, 4, "stable", "aarch64-apple-darwin"),
            ],
            false,
        )
        .await;
    f.publish(&ambiguous);
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Selection(SelectionRefusal::AmbiguousRevision(4)))));
    f.assert_no_stage();
}

#[tokio::test]
async fn changed_metadata_expiry_and_interrupted_target_do_not_publish_content() {
    let f = Fixture::new();
    f.initialize();
    let good = f.releases(2, &[("next.pkg", &f.new, 2, "stable", "aarch64-apple-darwin")], false).await;
    f.publish(&good);
    let timestamp = f.repo().join("metadata/timestamp.json");
    let original = fs::read(&timestamp).unwrap();
    let mut tampered: Value = serde_json::from_slice(&original).unwrap();
    tampered["signed"]["version"] = json!(100);
    fs::write(&timestamp, serde_json::to_vec(&tampered).unwrap()).unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Untrusted(_))));
    f.assert_no_stage();
    fs::write(&timestamp, &original).unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await.unwrap(), CheckOutcome::Eligible(_)));
    let target = target_path(&f.repo(), "next.pkg");
    let bytes = fs::read(&target).unwrap();
    fs::write(&target, &bytes[..bytes.len() / 2]).unwrap();
    assert!(update::stage(&policy(&f.config), &f.installed).await.is_err());
    f.assert_no_stage();
    fs::write(&target, vec![b'x'; bytes.len()]).unwrap();
    assert!(update::stage(&policy(&f.config), &f.installed).await.is_err());
    f.assert_no_stage();
    let expired = f.releases(3, &[("next.pkg", &f.new, 3, "stable", "aarch64-apple-darwin")], true).await;
    f.publish(&expired);
    let refusal = update::check(&policy(&f.config), &f.installed).await.unwrap_err();
    assert!(matches!(refusal, UpdateError::Untrusted(_)));
    assert!(refusal.to_string().contains("expir"));
    f.assert_no_stage();
    fs::rename(f.repo(), f.root.path().join("offline-media")).unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Offline(_))));
    f.assert_no_stage();
}

#[tokio::test]
async fn descriptor_relative_transport_refuses_identical_linked_bytes() {
    let f = Fixture::new();
    f.initialize();
    let good = f.releases(1, &[("next.pkg", &f.new, 2, "stable", "aarch64-apple-darwin")], false).await;
    f.publish(&good);
    let metadata = f.repo().join("metadata");
    let ordinary = f.root.path().join("ordinary-metadata");
    fs::rename(&metadata, &ordinary).unwrap();
    std::os::unix::fs::symlink(&ordinary, &metadata).unwrap();
    assert!(update::check(&policy(&f.config), &f.installed).await.is_err());
    f.assert_no_stage();
    fs::remove_file(&metadata).unwrap();
    fs::rename(&ordinary, &metadata).unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await.unwrap(), CheckOutcome::Eligible(_)));
    let target = target_path(&f.repo(), "next.pkg");
    let ordinary = f.root.path().join("identical-original.pkg");
    fs::rename(&target, &ordinary).unwrap();
    std::os::unix::fs::symlink(&ordinary, &target).unwrap();
    assert!(update::stage(&policy(&f.config), &f.installed).await.is_err());
    f.assert_no_stage();
    assert_eq!(fs::read(&target).unwrap(), fs::read(&f.new).unwrap());
}

#[tokio::test]
async fn protected_state_policy_observation_clock_lock_and_interruption_fail_closed() {
    let f = Fixture::new();
    assert_eq!(update::check(&UpdatePolicy::Disabled, &f.installed).await.unwrap(), CheckOutcome::Disabled);
    assert!(matches!(
        update::stage(
            &UpdatePolicy::Delegated {
                manager: "fixture-manager".into(),
            },
            &f.installed
        )
        .await
        .unwrap(),
        StageOutcome::Delegated { .. }
    ));
    assert!(!f.state().exists() && !f.repo().exists());
    assert!(update::check(&policy(&f.config), &f.installed).await.is_err());
    assert!(!f.state().exists());
    f.initialize();
    let original = fs::read(f.state().join("checkpoint.json")).unwrap();
    assert!(update::initialize(&f.config, &f.installed, &f.bootstrap).is_err());
    assert_eq!(fs::read(f.state().join("checkpoint.json")).unwrap(), original);
    let wrong = ManagedUpdate::new(f.state(), f.repo(), identity(), "other".into(), "ABCDEFGHIJ".into()).unwrap();
    assert!(matches!(update::check(&policy(&wrong), &f.installed).await, Err(UpdateError::State(_))));
    let mut other = f.installed.clone();
    other.route = InstallRoute::PackageManager("system".into());
    assert!(matches!(update::check(&policy(&f.config), &other).await, Err(UpdateError::Observation(_))));
    assert!(!f.repo().exists());
    let lock = fs::File::open(f.state().join("lock")).unwrap();
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Busy)));
    drop(lock);
    let checkpoint = f.state().join("checkpoint.json");
    fs::write(&checkpoint, b"corrupt").unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::State(_))));
    assert_eq!(fs::read(&checkpoint).unwrap(), b"corrupt");
    fs::write(&checkpoint, &original).unwrap();
    let mut saved: Value = serde_json::from_slice(&original).unwrap();
    saved["credible_clock"] = json!("2998-01-01T00:00:00Z");
    saved["roles"]["latest_known_time.json"] = json!("\"2998-01-01T00:00:00Z\"");
    let clock = saved["roles"]["latest_known_time.json"].as_str().unwrap();
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, clock.as_bytes());
    saved["digests"]["latest_known_time.json"] = json!(digest.as_ref().iter().map(|b| format!("{b:02x}")).collect::<String>());
    fs::write(&checkpoint, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::ClockWentBackward)));
    assert!(!f.repo().exists());
    fs::write(&checkpoint, &original).unwrap();
    fs::create_dir(f.state().join("operation")).unwrap();
    fs::write(f.state().join("operation/retained"), b"partial progress").unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Interrupted(_))));
    assert_eq!(fs::read(f.state().join("operation/retained")).unwrap(), b"partial progress");
    fs::remove_file(&checkpoint).unwrap();
    assert!(update::check(&policy(&f.config), &f.installed).await.is_err());
    assert!(!checkpoint.exists());

    let missing = Fixture::new();
    missing.initialize();
    let checkpoint = missing.state().join("checkpoint.json");
    let before = fs::read(&checkpoint).unwrap();
    fs::set_permissions(&checkpoint, fs::Permissions::from_mode(0o000)).unwrap();
    match update::check(&policy(&missing.config), &missing.installed).await.unwrap_err() {
        UpdateError::Custody(error) => {
            assert_eq!(error.path.as_deref(), Some(checkpoint.as_path()));
            assert_eq!(error.kind, halcyon_application_tooling::ErrorKind::ChangedInput);
        }
        UpdateError::State(message) => assert!(message.contains("checkpoint.json ownership/mode refused")),
        other => panic!("expected protected file access/mode refusal, got {other}"),
    }
    fs::set_permissions(&checkpoint, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(fs::read(&checkpoint).unwrap(), before);
    assert!(!missing.repo().exists() && !missing.state().join("operation").exists());
    fs::remove_file(&checkpoint).unwrap();
    assert!(matches!(update::check(&policy(&missing.config), &missing.installed).await, Err(UpdateError::Interrupted(path)) if path == missing.state()));
    assert!(!checkpoint.exists() && !missing.state().join("operation").exists());
}

#[tokio::test]
async fn promoted_root_survives_later_refusal_and_withheld_rotation_file() {
    let f = Fixture::new();
    fs::copy(upstream().join("rotated-root/1.root.json"), &f.bootstrap).unwrap();
    let repository = f.repo();
    fs::create_dir(&repository).unwrap();
    copy_tree(&upstream().join("rotated-root"), &repository.join("metadata"));
    fs::create_dir(repository.join("targets")).unwrap();
    f.initialize();
    let timestamp = repository.join("metadata/timestamp.json");
    let good = fs::read(&timestamp).unwrap();
    fs::write(&timestamp, b"untrusted timestamp").unwrap();
    assert!(matches!(update::check(&policy(&f.config), &f.installed).await, Err(UpdateError::Untrusted(_))));
    assert_eq!(f.checkpoint()["versions"]["root.json"], 2);
    assert!(!f.state().join("operation").exists());
    fs::remove_file(repository.join("metadata/2.root.json")).unwrap();
    fs::write(&timestamp, &good).unwrap();
    assert_eq!(update::check(&policy(&f.config), &f.installed).await.unwrap(), CheckOutcome::NoNewer);
    assert_eq!(f.checkpoint()["versions"]["root.json"], 2);
    let old_config = ManagedUpdate::new(f.root.path().join("fresh-state"), &repository, identity(), "stable".into(), "ABCDEFGHIJ".into()).unwrap();
    update::initialize(&old_config, &f.installed, &f.bootstrap).unwrap();
    let expired = update::check(&policy(&old_config), &f.installed).await.unwrap_err();
    assert!(expired.to_string().contains("expir"));
    let new_config = ManagedUpdate::new(f.root.path().join("tampered-state"), &repository, identity(), "stable".into(), "ABCDEFGHIJ".into()).unwrap();
    update::initialize(&new_config, &f.installed, &f.bootstrap).unwrap();
    let mut bad: Value = serde_json::from_slice(&fs::read(upstream().join("rotated-root/2.root.json")).unwrap()).unwrap();
    bad["signed"]["version"] = json!(3);
    fs::write(repository.join("metadata/2.root.json"), serde_json::to_vec(&bad).unwrap()).unwrap();
    assert!(matches!(update::check(&policy(&new_config), &f.installed).await, Err(UpdateError::Untrusted(_))));
    f.assert_no_stage();
}
