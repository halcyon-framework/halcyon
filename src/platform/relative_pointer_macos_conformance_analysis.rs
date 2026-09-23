use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub(super) struct Verdict {
    pub requirement: &'static str,
    pub status: &'static str,
    pub detail: String,
}

fn verdict(requirement: &'static str, status: &'static str, detail: impl Into<String>) -> Verdict {
    Verdict {
        requirement,
        status,
        detail: detail.into(),
    }
}

fn kind(record: &Value) -> Option<&str> {
    record.get("kind")?.as_str()
}

fn detail(record: &Value) -> &Value {
    &record["detail"]
}

fn pair(value: &Value) -> Option<[f64; 2]> {
    let values = value.as_array()?;
    if values.len() != 2 {
        return None;
    }
    Some([values[0].as_f64()?, values[1].as_f64()?])
}

fn scale(value: &Value) -> Option<usize> {
    known_scale(value.as_f64()?)
}

pub(super) fn known_scale(value: f64) -> Option<usize> {
    if (value - 1.0).abs() < 0.000_001 {
        Some(0)
    } else if (value - 2.0).abs() < 0.000_001 {
        Some(1)
    } else {
        None
    }
}

fn directions(delta: [f64; 2]) -> u8 {
    u8::from(delta[0] > 0.0)
        | (u8::from(delta[0] < 0.0) << 1)
        | (u8::from(delta[1] > 0.0) << 2)
        | (u8::from(delta[1] < 0.0) << 3)
}

fn is_ok(value: &Value) -> bool {
    value.as_str() == Some("Ok(())")
}

fn cleanup_sequence(record: &Value) -> bool {
    let d = detail(record);
    let Some(operations) = d["operations"].as_array() else {
        return false;
    };
    let names: Vec<_> = operations
        .iter()
        .filter_map(|operation| operation["operation"].as_str())
        .collect();
    let expected = if d["restore_safe"] == true {
        vec!["restore", "release", "show"]
    } else {
        vec!["release", "show"]
    };
    names == expected
        && operations
            .iter()
            .all(|operation| is_ok(&operation["result"]))
}

fn edge_continuation(records: &[Value]) -> ([u8; 2], usize) {
    let mut found = [0_u8; 2];
    let mut marked = 0;
    for (index, record) in records.iter().enumerate() {
        if kind(record) != Some("edge_probe") || detail(record)["locked"] != true {
            continue;
        }
        marked += 1;
        let d = detail(record);
        let Some(lease) = d["lease_id"].as_u64() else {
            continue;
        };
        let Some(scale) = scale(&d["window_scale"]) else {
            continue;
        };
        let Some(edge) = d["edge"].as_str() else {
            continue;
        };
        let (bit, axis, sign) = match edge {
            "left" => (1, 0, -1.0),
            "right" => (2, 0, 1.0),
            "top" => (4, 1, -1.0),
            "bottom" => (8, 1, 1.0),
            _ => continue,
        };
        let mut continued = 0;
        for next in &records[index + 1..] {
            let next_kind = kind(next);
            let next_detail = detail(next);
            if next_detail["lease_id"].as_u64() == Some(lease)
                && matches!(next_kind, Some("edge_probe" | "cleanup"))
            {
                break;
            }
            if next_kind == Some("device_mouse_motion")
                && next_detail["lease_id"].as_u64() == Some(lease)
                && pair(&next_detail["native_delta"]).is_some_and(|delta| delta[axis] * sign > 0.0)
            {
                continued += 1;
            }
        }
        if continued >= 3 {
            found[scale] |= bit;
        }
    }
    (found, marked)
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct ScaleCoverage {
    unlocked_native: u8,
    unlocked_absolute: u8,
    locked_native: u8,
    unlocked_native_signs: u8,
    unlocked_absolute_signs: u8,
    locked_signs: u8,
    edge_mask: u8,
}

impl ScaleCoverage {
    fn unlocked_ready(self) -> bool {
        self.unlocked_native >= 8
            && self.unlocked_absolute >= 8
            && self.unlocked_native_signs == 15
            && self.unlocked_absolute_signs == 15
    }

    fn locked_ready(self) -> bool {
        self.locked_native >= 8 && self.locked_signs == 15
    }
}

struct EdgeProbe {
    lease: u64,
    scale: usize,
    bit: u8,
    axis: usize,
    sign: f64,
    samples: u8,
}

#[derive(Default)]
pub(super) struct CaptureProgress {
    scales: [ScaleCoverage; 2],
    edge: Option<EdgeProbe>,
    duplicate_denial: bool,
    restored: bool,
    released: bool,
    unmounted: bool,
    destroyed: bool,
    focus_lost: bool,
    shutdown: bool,
    pending_destroy: bool,
    pending_shutdown: bool,
}

impl CaptureProgress {
    pub fn observe(&mut self, record: &Value) {
        let d = detail(record);
        match kind(record) {
            Some("device_mouse_motion") if d["focused"] == true => {
                let (Some(scale), Some(delta)) =
                    (scale(&d["window_scale"]), pair(&d["native_delta"]))
                else {
                    return;
                };
                let coverage = &mut self.scales[scale];
                if d["locked"] == true {
                    coverage.locked_native = coverage.locked_native.saturating_add(1).min(8);
                    coverage.locked_signs |= directions(delta);
                    if let Some(edge) = self.edge.as_mut()
                        && edge.scale == scale
                        && d["lease_id"].as_u64() == Some(edge.lease)
                        && delta[edge.axis] * edge.sign > 0.0
                    {
                        edge.samples = edge.samples.saturating_add(1).min(3);
                        if edge.samples == 3 {
                            coverage.edge_mask |= edge.bit;
                        }
                    }
                } else {
                    coverage.unlocked_native = coverage.unlocked_native.saturating_add(1).min(8);
                    coverage.unlocked_native_signs |= directions(delta);
                }
            }
            Some("cursor_moved") if d["locked"] == false && d["focused"] == true => {
                if let (Some(scale), Some(delta)) =
                    (scale(&d["window_scale"]), pair(&d["logical_delta"]))
                {
                    let coverage = &mut self.scales[scale];
                    coverage.unlocked_absolute =
                        coverage.unlocked_absolute.saturating_add(1).min(8);
                    coverage.unlocked_absolute_signs |= directions(delta);
                }
            }
            Some("edge_probe") if d["locked"] == true => {
                let (Some(scale), Some(lease)) =
                    (scale(&d["window_scale"]), d["lease_id"].as_u64())
                else {
                    return;
                };
                let (bit, axis, sign) = match d["edge"].as_str() {
                    Some("left") => (1, 0, -1.0),
                    Some("right") => (2, 0, 1.0),
                    Some("top") => (4, 1, -1.0),
                    Some("bottom") => (8, 1, 1.0),
                    _ => return,
                };
                self.edge = Some(EdgeProbe {
                    lease,
                    scale,
                    bit,
                    axis,
                    sign,
                    samples: 0,
                });
            }
            Some("lock_attempt") => {
                if d["already_locked"] == true && d["result"] == "Err(Denied)" {
                    self.duplicate_denial = true;
                }
            }
            Some("cleanup") => {
                self.edge = None;
                if d["was_active"] != true || !cleanup_sequence(record) {
                    return;
                }
                match d["reason"].as_str() {
                    Some("down_anchor_restore") if d["restore_safe"] == true => {
                        self.restored = true;
                    }
                    Some("explicit_release") => self.released = true,
                    Some("simulated_owner_unmount") => self.unmounted = true,
                    Some("window_destroy") => self.pending_destroy = true,
                    Some("focus_loss_or_app_switch" | "suspended") => self.focus_lost = true,
                    Some("shutdown") => self.pending_shutdown = true,
                    _ => {}
                }
            }
            Some("window_destroy") if self.pending_destroy => {
                self.destroyed = true;
                self.pending_destroy = false;
            }
            Some("exit") if self.pending_shutdown => {
                self.shutdown = true;
                self.pending_shutdown = false;
            }
            _ => {}
        }
    }

    pub fn ready_for_shutdown(&self) -> bool {
        self.scales
            .iter()
            .all(|scale| scale.unlocked_ready() && scale.locked_ready() && scale.edge_mask == 15)
            && self.duplicate_denial
            && self.restored
            && self.released
            && self.unmounted
            && self.destroyed
            && self.focus_lost
    }

    pub fn complete(&self) -> bool {
        self.ready_for_shutdown() && self.shutdown
    }

    pub fn summary(&self) -> String {
        let scale = |i: usize| {
            let c = self.scales[i];
            format!(
                "{}x U:{}/8+{}/4+{}/8+{}/4 L:{}/8+{}/4 edges:{}/4",
                i + 1,
                c.unlocked_native,
                c.unlocked_native_signs.count_ones(),
                c.unlocked_absolute,
                c.unlocked_absolute_signs.count_ones(),
                c.locked_native,
                c.locked_signs.count_ones(),
                c.edge_mask.count_ones()
            )
        };
        format!(
            "{} | {} | denial:{} R:{} U:{} X:{} D:{} focus:{} Q:{}",
            scale(0),
            scale(1),
            self.duplicate_denial,
            self.restored,
            self.released,
            self.unmounted,
            self.destroyed,
            self.focus_lost,
            self.shutdown
        )
    }

    pub fn next_action(&self, locked: bool, current_scale: Option<usize>) -> String {
        for i in 0..2 {
            let scale = self.scales[i];
            if !scale.unlocked_ready() {
                if current_scale != Some(i) {
                    if locked {
                        return "Press U to unlock before moving the window to another display"
                            .into();
                    }
                    return format!("Move the unlocked window to a {}x display", i + 1);
                }
                if locked {
                    return "Press U, then move the visible pointer inside the window".into();
                }
                return format!(
                    "On {}x, move the visible pointer right, left, down and up until unlocked samples and four signs fill",
                    i + 1
                );
            }
            if !scale.locked_ready() {
                if current_scale != Some(i) {
                    if locked {
                        return "Press U to unlock before moving the window to another display"
                            .into();
                    }
                    return format!("Move the unlocked window to a {}x display", i + 1);
                }
                if !locked {
                    return "Move pointer inside the window and press L to lock".into();
                }
                return format!(
                    "On {}x while locked, move right, left, down and up until eight samples and four signs fill",
                    i + 1
                );
            }
            if scale.edge_mask != 15 {
                if current_scale != Some(i) {
                    if locked {
                        return "Press U to unlock before moving the window to another display"
                            .into();
                    }
                    return format!("Move the unlocked window to a {}x display", i + 1);
                }
                if !locked {
                    return "Move pointer inside the window and press L for edge probes".into();
                }
                if let Some(probe) = self.edge.as_ref()
                    && probe.scale == i
                    && scale.edge_mask & probe.bit == 0
                {
                    let edge = match probe.bit {
                        1 => "left",
                        2 => "right",
                        4 => "top",
                        _ => "bottom",
                    };
                    return format!(
                        "Keep moving toward {edge} for {} more same-direction samples",
                        3 - probe.samples
                    );
                }
                let (key, edge) = [(1, "left"), (2, "right"), (3, "top"), (4, "bottom")]
                    .into_iter()
                    .find(|(key, _)| scale.edge_mask & (1 << (key - 1)) == 0)
                    .expect("missing edge exists");
                return format!(
                    "On {}x, push toward {edge}, press {key}, then keep moving toward {edge} for three samples",
                    i + 1
                );
            }
        }
        let trigger = if !self.duplicate_denial {
            "press L again for duplicate-lock denial"
        } else if !self.restored {
            "press R to restore DownAnchor"
        } else if !self.released {
            "press U to release without restore"
        } else if !self.unmounted {
            "press X for simulated owner-unmount cleanup"
        } else if !self.destroyed {
            "press D to destroy and recreate the window"
        } else if !self.focus_lost {
            "use Cmd-Tab to switch apps and return"
        } else {
            "press Q to clean up and finish capture"
        };
        if locked {
            trigger.into()
        } else if self.ready_for_shutdown() {
            "Move pointer inside, press L, then Q to finish with an active lock".into()
        } else {
            format!("Move pointer inside and press L, then {trigger}")
        }
    }
}

pub(super) fn analyze(records: &[Value]) -> Vec<Verdict> {
    let mut verdicts = Vec::new();
    let mut locked_count = [0_usize; 2];
    let mut unlocked_native_count = [0_usize; 2];
    let mut unlocked_absolute_count = [0_usize; 2];
    let mut locked_signs = [0_u8; 2];
    let mut unlocked_native_signs = [0_u8; 2];
    let mut unlocked_absolute_signs = [0_u8; 2];
    let mut mapping_failure = false;
    let mut locked_quartz: HashMap<u64, Vec<[f64; 2]>> = HashMap::new();
    let mut locked_absolute_count = [0_usize; 2];
    let mut absolute_leak = false;
    let mut locked_scales = HashSet::new();

    for record in records {
        let d = detail(record);
        match kind(record) {
            Some("device_mouse_motion") => {
                let Some(raw) = pair(&d["native_delta"]) else {
                    continue;
                };
                let Some(scale) = scale(&d["window_scale"]) else {
                    continue;
                };
                if d["locked"] == true && d["focused"] == true {
                    locked_count[scale] += 1;
                    locked_signs[scale] |= directions(raw);
                    locked_scales.insert(scale);
                    let normalized = pair(&d["normalized_logical_delta"]);
                    let fused = d["fused"]["relative_deltas"]
                        .as_array()
                        .filter(|events| events.len() == 1)
                        .and_then(|events| pair(&events[0]));
                    if normalized.is_none_or(|logical| {
                        (logical[0] as f32).to_bits() != (raw[0] as f32).to_bits()
                            || (logical[1] as f32).to_bits() != (raw[1] as f32).to_bits()
                    }) || fused.is_none_or(|logical| {
                        normalized.is_none_or(|normalized| {
                            (logical[0] as f32).to_bits() != (normalized[0] as f32).to_bits()
                                || (logical[1] as f32).to_bits() != (normalized[1] as f32).to_bits()
                        })
                    }) {
                        mapping_failure = true;
                    }
                    if let (Some(lease), Some(location)) =
                        (d["lease_id"].as_u64(), pair(&d["quartz_location"]))
                    {
                        locked_quartz.entry(lease).or_default().push(location);
                    }
                } else if d["locked"] == false && d["focused"] == true {
                    unlocked_native_count[scale] += 1;
                    unlocked_native_signs[scale] |= directions(raw);
                }
            }
            Some("cursor_moved") => {
                let Some(scale) = scale(&d["window_scale"]) else {
                    continue;
                };
                if d["locked"] == true {
                    locked_absolute_count[scale] += 1;
                    if d["fused"]["absolute_move_count"].as_u64().unwrap_or(1) != 0 {
                        absolute_leak = true;
                    }
                } else if d["focused"] == true
                    && let Some(delta) = pair(&d["logical_delta"])
                {
                    unlocked_absolute_count[scale] += 1;
                    unlocked_absolute_signs[scale] |= directions(delta);
                }
            }
            _ => {}
        }
    }

    let scale_coverage = (0..2).all(|i| {
        locked_count[i] >= 8
            && unlocked_native_count[i] >= 8
            && unlocked_absolute_count[i] >= 8
            && locked_signs[i] == 15
            && unlocked_native_signs[i] == 15
            && unlocked_absolute_signs[i] == 15
    });
    let mapping_status = if mapping_failure {
        "FAIL"
    } else if scale_coverage {
        "PASS"
    } else {
        "UNPROVEN"
    };
    verdicts.push(verdict(
        "10.1 adapter identity and directional coverage at 1x/2x",
        mapping_status,
        format!(
            "locked={locked_count:?}; unlocked_native={unlocked_native_count:?}; unlocked_absolute={unlocked_absolute_count:?}; direction masks locked={locked_signs:?}, native={unlocked_native_signs:?}, absolute={unlocked_absolute_signs:?}; exact adapter/fusion mismatch={mapping_failure}"
        ),
    ));

    let mut quartz_failure = false;
    let mut stable_cycles = [0_usize; 2];
    for record in records
        .iter()
        .filter(|record| kind(record) == Some("lock_active"))
    {
        let d = detail(record);
        let (Some(lease), Some(scale)) = (d["lease_id"].as_u64(), scale(&d["window_scale"])) else {
            continue;
        };
        let Some(samples) = locked_quartz.get(&lease) else {
            continue;
        };
        if samples.len() < 8 {
            continue;
        }
        let origin = samples[0];
        if samples
            .iter()
            .any(|point| (point[0] - origin[0]).abs() > 0.5 || (point[1] - origin[1]).abs() > 0.5)
        {
            quartz_failure = true;
        } else {
            stable_cycles[scale] += 1;
        }
    }
    let quartz_status = if quartz_failure {
        "FAIL"
    } else if stable_cycles.iter().all(|count| *count > 0) {
        "PASS"
    } else {
        "UNPROVEN"
    };
    verdicts.push(verdict(
        "10.1 constant global cursor location while locked",
        quartz_status,
        format!("stable lock cycles at [1x,2x]={stable_cycles:?}; requires at least eight Quartz samples in each"),
    ));

    let active_cleanups: Vec<_> = records
        .iter()
        .filter(|record| kind(record) == Some("cleanup") && detail(record)["was_active"] == true)
        .collect();
    let cleanup_failure = active_cleanups
        .iter()
        .any(|record| !cleanup_sequence(record));
    let duplicate_denial = records.iter().any(|record| {
        kind(record) == Some("lock_attempt")
            && detail(record)["already_locked"] == true
            && detail(record)["result"] == "Err(Denied)"
    });
    let acquired = records
        .iter()
        .any(|record| kind(record) == Some("lock_active"));
    verdicts.push(verdict(
        "12.2.1 lock acquisition/release including denial",
        if cleanup_failure { "FAIL" } else { "UNPROVEN" },
        format!("acquired={acquired}; clean terminations={}/{}; duplicate-lock denial={duplicate_denial}; native OS denial cannot be forced by this harness", active_cleanups.iter().filter(|record| cleanup_sequence(record)).count(), active_cleanups.len()),
    ));

    let (edge_masks, edge_markers) = edge_continuation(records);
    verdicts.push(verdict(
        "12.2.2 continuing motion at every edge",
        "UNPROVEN",
        format!("operator edge markers={edge_markers}; post-marker directional continuation masks at [1x,2x]={edge_masks:?} (15 covers four directions); actual edge contact requires operator observation"),
    ));
    verdicts.push(verdict(
        "12.2.3 native source/unit and logical conversion",
        if mapping_failure { "FAIL" } else { "UNPROVEN" },
        format!("adapter identity/sign verdict={mapping_status}; runtime log cannot independently establish AppKit source unit or exact unlocked event pairing"),
    ));
    verdicts.push(verdict(
        "12.2.4 no duplicate absolute semantic motion",
        if absolute_leak {
            "FAIL"
        } else if locked_absolute_count.iter().all(|count| *count > 0)
            && locked_scales.len() == 2
        {
            "PASS"
        } else {
            "UNPROVEN"
        },
        format!("locked CursorMoved callbacks at [1x,2x]={locked_absolute_count:?}; fused absolute leakage={absolute_leak}; both scales observed={}", locked_scales.len() == 2),
    ));

    let mut restore_passes = 0;
    let mut restore_failures = 0;
    for (index, record) in records.iter().enumerate() {
        if kind(record) != Some("cleanup")
            || detail(record)["reason"] != "down_anchor_restore"
            || detail(record)["was_active"] != true
        {
            continue;
        }
        let d = detail(record);
        if d["restore_safe"] != true {
            continue;
        }
        if !cleanup_sequence(record) {
            restore_failures += 1;
            continue;
        }
        let Some(lease) = d["lease_id"].as_u64() else {
            continue;
        };
        let prior = records[..index].iter().rev().find(|prior| {
            kind(prior) == Some("lock_active") && detail(prior)["lease_id"].as_u64() == Some(lease)
        });
        let (Some(before), Some(after)) = (
            prior.and_then(|prior| pair(&detail(prior)["quartz_location"])),
            pair(&d["quartz_location_after"]),
        ) else {
            continue;
        };
        let moved_during_lock = records[..index]
            .iter()
            .rev()
            .take_while(|prior| {
                !(kind(prior) == Some("lock_active")
                    && detail(prior)["lease_id"].as_u64() == Some(lease))
            })
            .any(|prior| kind(prior) == Some("window_moved"));
        if !moved_during_lock
            && (before[0] - after[0]).abs() <= 1.0
            && (before[1] - after[1]).abs() <= 1.0
        {
            restore_passes += 1;
        }
    }
    verdicts.push(verdict(
        "12.2.5 safe same-window DownAnchor restoration",
        if restore_failures > 0 {
            "FAIL"
        } else if restore_passes > 0 {
            "PASS"
        } else {
            "UNPROVEN"
        },
        format!("same-screen Quartz return with ordered restore/release/show={restore_passes}; failed requested restores={restore_failures}"),
    ));

    let reasons: HashSet<_> = active_cleanups
        .iter()
        .filter_map(|record| detail(record)["reason"].as_str())
        .collect();
    verdicts.push(verdict(
        "12.2.6 focus/app-switch/unmount/destroy/shutdown cleanup",
        if cleanup_failure { "FAIL" } else { "UNPROVEN" },
        format!("observed clean triggers={reasons:?}; app switching is indistinguishable from focus loss, and X is simulated rather than a real engine unmount"),
    ));

    let mut display_ids = HashSet::new();
    for record in records {
        if kind(record) == Some("window_created") || kind(record) == Some("window_moved") {
            let monitor = &detail(record)["display"]["monitor"];
            if !monitor.is_null() {
                display_ids.insert(monitor.to_string());
            }
        }
    }
    let unsafe_warp = active_cleanups.iter().any(|record| {
        detail(record)["restore_safe"] != true
            && detail(record)["operations"]
                .as_array()
                .is_some_and(|operations| {
                    operations
                        .iter()
                        .any(|operation| operation["operation"] == "restore")
                })
    });
    verdicts.push(verdict(
        "12.2.7 multi-display no-stranding and unsafe no-warp",
        if unsafe_warp { "FAIL" } else { "UNPROVEN" },
        format!("distinct observed display descriptors={}; unsafe restore attempted={unsafe_warp}; pointer visibility and no-stranding require operator observation", display_ids.len()),
    ));
    verdicts.push(verdict(
        "SPEC-HAL-362 production support admission",
        "UNPROVEN",
        "Native OS denial, actual engine unmount, visible cursor recovery, and full source-unit/edge proof remain outside an automatic log verdict",
    ));
    verdicts
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{CaptureProgress, analyze};

    fn record(kind: &str, detail: serde_json::Value) -> serde_json::Value {
        json!({"kind": kind, "detail": detail})
    }

    #[test]
    fn sparse_capture_never_passes_required_evidence() {
        let verdicts = analyze(&[]);
        assert!(verdicts.iter().all(|verdict| verdict.status == "UNPROVEN"));
    }

    #[test]
    fn complete_two_scale_mapping_and_suppression_can_pass() {
        let mut records = Vec::new();
        let directions = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
        for (scale, lease) in [(1.0, 1), (2.0, 2)] {
            for delta in directions.into_iter().cycle().take(8) {
                records.push(record(
                    "device_mouse_motion",
                    json!({
                        "locked": false, "focused": true, "window_scale": scale,
                        "native_delta": delta
                    }),
                ));
                records.push(record(
                    "cursor_moved",
                    json!({
                        "locked": false, "focused": true, "window_scale": scale, "logical_delta": delta
                    }),
                ));
            }
            records.push(record(
                "lock_active",
                json!({
                    "lease_id": lease, "window_scale": scale
                }),
            ));
            for delta in directions.into_iter().cycle().take(8) {
                records.push(record(
                    "device_mouse_motion",
                    json!({
                        "locked": true, "focused": true, "window_scale": scale, "lease_id": lease,
                        "native_delta": delta, "normalized_logical_delta": delta,
                        "fused": {"relative_deltas": [delta]}, "quartz_location": [50.0, 50.0]
                    }),
                ));
            }
            records.push(record(
                "cursor_moved",
                json!({
                    "locked": true, "window_scale": scale,
                    "fused": {"absolute_move_count": 0}
                }),
            ));
        }
        let verdicts = analyze(&records);
        assert_eq!(verdicts[0].status, "PASS");
        assert_eq!(verdicts[1].status, "PASS");
        assert_eq!(verdicts[5].status, "PASS");
        assert_eq!(verdicts.last().unwrap().status, "UNPROVEN");
    }

    #[test]
    fn guided_capture_requires_coverage_before_shutdown() {
        let mut progress = CaptureProgress::default();
        assert!(!progress.ready_for_shutdown());
        let directions = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
        for (scale, lease) in [(1.0, 1), (2.0, 2)] {
            for delta in directions.into_iter().cycle().take(8) {
                progress.observe(&record(
                    "device_mouse_motion",
                    json!({
                        "focused": true, "locked": false, "window_scale": scale,
                        "native_delta": delta
                    }),
                ));
                progress.observe(&record(
                    "cursor_moved",
                    json!({
                        "focused": true, "locked": false, "window_scale": scale,
                        "logical_delta": delta
                    }),
                ));
                progress.observe(&record(
                    "device_mouse_motion",
                    json!({
                        "focused": true, "locked": true, "window_scale": scale,
                        "lease_id": lease, "native_delta": delta
                    }),
                ));
            }
            for (edge, delta) in [
                ("left", [-1.0, 0.0]),
                ("right", [1.0, 0.0]),
                ("top", [0.0, -1.0]),
                ("bottom", [0.0, 1.0]),
            ] {
                progress.observe(&record(
                    "edge_probe",
                    json!({
                        "locked": true, "window_scale": scale,
                        "lease_id": lease, "edge": edge
                    }),
                ));
                for _ in 0..3 {
                    progress.observe(&record(
                        "device_mouse_motion",
                        json!({
                            "focused": true, "locked": true, "window_scale": scale,
                            "lease_id": lease, "native_delta": delta
                        }),
                    ));
                }
            }
        }
        assert!(!progress.ready_for_shutdown());
        progress.observe(&record(
            "lock_attempt",
            json!({
                "already_locked": true, "result": "Err(Denied)"
            }),
        ));
        for reason in [
            "down_anchor_restore",
            "explicit_release",
            "simulated_owner_unmount",
            "window_destroy",
            "focus_loss_or_app_switch",
        ] {
            let mut operations = Vec::new();
            let restored = reason == "down_anchor_restore";
            if restored {
                operations.push(json!({"operation": "restore", "result": "Ok(())"}));
            }
            operations.push(json!({"operation": "release", "result": "Ok(())"}));
            operations.push(json!({"operation": "show", "result": "Ok(())"}));
            progress.observe(&record(
                "cleanup",
                json!({
                    "was_active": true, "reason": reason,
                    "restore_safe": restored, "operations": operations
                }),
            ));
            if reason == "window_destroy" {
                progress.observe(&record("window_destroy", json!({})));
            }
        }
        assert!(progress.ready_for_shutdown());
        assert!(!progress.complete());
        progress.observe(&record(
            "cleanup",
            json!({
                "was_active": true, "reason": "shutdown", "restore_safe": false,
                "operations": [
                    {"operation": "release", "result": "Ok(())"},
                    {"operation": "show", "result": "Ok(())"}
                ]
            }),
        ));
        progress.observe(&record("exit", json!({})));
        assert!(progress.complete());
    }

    #[test]
    fn mapped_delta_mismatch_and_absolute_leak_fail() {
        let verdicts = analyze(&[
            record(
                "device_mouse_motion",
                json!({
                    "locked": true, "focused": true, "window_scale": 1.0, "lease_id": 1,
                    "native_delta": [2.0, -3.0], "normalized_logical_delta": [4.0, -3.0],
                    "fused": {"relative_deltas": [[4.0, -3.0]]}, "quartz_location": [50.0, 50.0]
                }),
            ),
            record(
                "cursor_moved",
                json!({
                    "locked": true, "window_scale": 1.0,
                    "fused": {"absolute_move_count": 1}
                }),
            ),
        ]);
        assert_eq!(verdicts[0].status, "FAIL");
        assert_eq!(verdicts[5].status, "FAIL");
    }

    #[test]
    fn cleanup_order_and_failure_are_reported() {
        let verdicts = analyze(&[record(
            "cleanup",
            json!({
                "was_active": true, "reason": "down_anchor_restore", "restore_safe": true,
                "operations": [
                    {"operation": "release", "result": "Ok(())"},
                    {"operation": "restore", "result": "Err(FailedPlatformOperation)"},
                    {"operation": "show", "result": "Ok(())"}
                ]
            }),
        )]);
        assert_eq!(verdicts[2].status, "FAIL");
        assert_eq!(verdicts[6].status, "FAIL");
        assert_eq!(verdicts[7].status, "FAIL");
    }
}
