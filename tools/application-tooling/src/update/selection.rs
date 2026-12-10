use super::{InstallIdentity, ManagedUpdate, ObservedInstallation};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fmt};
use tough::{Repository, TargetName};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownRelease {
    pub application_version: String,
    pub installer_revision:  u64,
    pub archive_length:      u64,
    pub archive_sha256:      String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EligiblePackage {
    pub target_name: TargetName,
    pub release:     KnownRelease,
}
#[derive(Debug, PartialEq, Eq)]
pub enum SelectionRefusal {
    InvalidDescriptor,
    NonMonotonicRelease,
    RepurposedRevision(u64),
    AmbiguousRevision(u64),
}
impl fmt::Display for SelectionRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for SelectionRefusal {}

pub(super) fn canonical_version(s: &str) -> bool {
    s.split('.').count() == 3
        && s.split('.')
            .all(|segment| !segment.is_empty() && segment.bytes().all(|b| b.is_ascii_digit()) && (!segment.starts_with('0') || segment == "0"))
}
pub(super) fn valid_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}

// Select only through the safe client's authenticated targets, never a descriptor on media.
pub(super) fn from_verified_targets(
    repository: &Repository,
    config: &ManagedUpdate,
    installed: &ObservedInstallation,
    known: &BTreeMap<u64, KnownRelease>,
) -> Result<Option<EligiblePackage>, SelectionRefusal> {
    let InstallIdentity {
        application_id: app,
        bundle_id,
        receipt_id,
        target: platform,
        format,
        install_scope,
        ..
    } = &config.identity;
    let mut matched = BTreeMap::<u64, Vec<EligiblePackage>>::new();
    for (name, target) in &repository.targets().signed.targets {
        let Some(Value::Object(record)) = target.custom.get("halcyon") else {
            continue;
        };
        let field = |key| record.get(key).and_then(Value::as_str);
        if field("application_id") != Some(app) || field("channel") != Some(&config.channel) || field("target") != Some(platform) {
            continue;
        }
        if field("format") != Some(format)
            || field("install_scope") != Some(install_scope)
            || field("bundle_id") != Some(bundle_id)
            || field("receipt_id") != Some(receipt_id)
            || target.length == 0
            || name.raw() != name.resolved()
        {
            return Err(SelectionRefusal::InvalidDescriptor);
        }
        let version = field("application_version")
            .filter(|s| canonical_version(s))
            .ok_or(SelectionRefusal::InvalidDescriptor)?;
        let revision = record
            .get("installer_revision")
            .and_then(Value::as_u64)
            .filter(|n| *n != 0)
            .ok_or(SelectionRefusal::InvalidDescriptor)?;
        let hash = serde_json::to_value(&target.hashes.sha256).map_err(|_| SelectionRefusal::InvalidDescriptor)?;
        let hash = hash.as_str().filter(|s| valid_hash(s)).ok_or(SelectionRefusal::InvalidDescriptor)?;
        let release = KnownRelease {
            application_version: version.into(),
            installer_revision:  revision,
            archive_length:      target.length,
            archive_sha256:      hash.into(),
        };
        if known.get(&revision).is_some_and(|old| *old != release) {
            return Err(SelectionRefusal::RepurposedRevision(revision));
        }
        if revision <= installed.installer_revision {
            continue;
        }
        matched.entry(revision).or_default().push(EligiblePackage {
            target_name: name.clone(),
            release,
        });
    }
    let Some((revision, mut found)) = matched.pop_last() else { return Ok(None) };
    if found.len() != 1 {
        return Err(SelectionRefusal::AmbiguousRevision(revision));
    }
    if known.last_key_value().is_some_and(|(floor, _)| revision < *floor) {
        return Err(SelectionRefusal::NonMonotonicRelease);
    }
    Ok(found.pop())
}
