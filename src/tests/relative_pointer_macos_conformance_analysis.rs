use serde_json::json;

use super::{CaptureProgress, NumericEdgeTracker, analyze, detail, kind};

fn record(kind: &str, detail: serde_json::Value) -> serde_json::Value {
    json!({"kind": kind, "detail": detail})
}

fn locked_motion(scale: f64, lease: u64, delta: [f64; 2]) -> serde_json::Value {
    record(
        "device_mouse_motion",
        json!({
            "locked": true, "focused": true, "window_scale": scale, "lease_id": lease,
            "window_size_physical": [100.0 * scale, 100.0 * scale],
            "native_delta": delta, "normalized_logical_delta": delta,
            "fused": {"relative_deltas": [delta]}, "quartz_location": [50.0, 50.0]
        }),
    )
}

fn two_scale_motion() -> Vec<serde_json::Value> {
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
                    "locked": false, "focused": true, "window_scale": scale,
                    "logical_delta": delta
                }),
            ));
        }
        records.push(record(
            "lock_active",
            json!({
                "lease_id": lease, "window_scale": scale,
                "anchor_logical": [50.0, 50.0],
                "window_size_physical": [100.0 * scale, 100.0 * scale],
                "quartz_location": [50.0, 50.0]
            }),
        ));
        for delta in directions.into_iter().cycle().take(8) {
            records.push(locked_motion(scale, lease, delta));
        }
        for (cross, outward, return_inside) in [
            ([-60.0, 0.0], [-1.0, 0.0], [63.0, 0.0]),
            ([60.0, 0.0], [1.0, 0.0], [-63.0, 0.0]),
            ([0.0, -60.0], [0.0, -1.0], [0.0, 63.0]),
            ([0.0, 60.0], [0.0, 1.0], [0.0, -63.0]),
        ] {
            records.push(locked_motion(scale, lease, cross));
            for _ in 0..3 {
                records.push(locked_motion(scale, lease, outward));
            }
            records.push(locked_motion(scale, lease, return_inside));
        }
        records.push(record(
            "cursor_moved",
            json!({
                "locked": true, "focused": true, "window_scale": scale,
                "fused": {"absolute_move_count": 0}
            }),
        ));
    }
    records
}

#[test]
fn sparse_capture_never_passes_required_evidence() {
    let verdicts = analyze(&[]);
    assert!(verdicts.iter().all(|verdict| verdict.status == "UNPROVEN"));
}

#[test]
fn complete_two_scale_mapping_and_suppression_can_pass() {
    let verdicts = analyze(&two_scale_motion());
    assert_eq!(verdicts[0].status, "PASS");
    assert_eq!(verdicts[1].status, "PASS");
    assert_eq!(verdicts[3].status, "PASS");
    assert_eq!(verdicts[4].status, "PASS");
    assert_eq!(verdicts[5].status, "PASS");
    assert_eq!(verdicts.last().unwrap().status, "UNPROVEN");
}

#[test]
fn guided_capture_requires_coverage_before_shutdown() {
    let mut progress = CaptureProgress::default();
    assert!(!progress.ready_for_shutdown());
    for record in two_scale_motion() {
        progress.observe(&record);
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
fn edge_proof_requires_numeric_crossing_and_three_later_samples_from_one_lease() {
    let mut edges = NumericEdgeTracker::default();
    edges.observe(&record(
        "lock_active",
        json!({
            "lease_id": 1, "window_scale": 1.0,
            "anchor_logical": [50.0, 50.0], "window_size_physical": [100.0, 100.0]
        }),
    ));
    for _ in 0..3 {
        edges.observe(&locked_motion(1.0, 1, [-1.0, 0.0]));
    }
    assert_eq!(edges.masks[0], 0);
    edges.observe(&locked_motion(1.0, 1, [-48.0, 0.0]));
    for _ in 0..2 {
        edges.observe(&locked_motion(1.0, 1, [-1.0, 0.0]));
    }
    edges.observe(&locked_motion(1.0, 2, [-1.0, 0.0]));
    assert_eq!(edges.masks[0], 0);
    edges.observe(&locked_motion(1.0, 1, [-1.0, 0.0]));
    assert_eq!(edges.masks[0], 1);
    edges.observe(&record("cleanup", json!({"lease_id": 1})));
    edges.observe(&locked_motion(1.0, 1, [100.0, 0.0]));
    assert_eq!(edges.masks[0], 1);

    let mut changed_extent = NumericEdgeTracker::default();
    changed_extent.observe(&record(
        "lock_active",
        json!({
            "lease_id": 3, "window_scale": 1.0,
            "anchor_logical": [50.0, 50.0], "window_size_physical": [100.0, 100.0]
        }),
    ));
    let mut resized_motion = locked_motion(1.0, 3, [-60.0, 0.0]);
    resized_motion["detail"]["window_size_physical"] = json!([120.0, 100.0]);
    changed_extent.observe(&resized_motion);
    assert!(changed_extent.active.is_none());
    assert_eq!(changed_extent.masks[0], 0);
}

#[test]
fn guided_capture_requires_real_locked_absolute_callback_at_both_scales() {
    let mut progress = CaptureProgress::default();
    for record in two_scale_motion() {
        if kind(&record) == Some("cursor_moved")
            && detail(&record)["locked"] == true
            && detail(&record)["window_scale"] == 2.0
        {
            continue;
        }
        progress.observe(&record);
    }
    assert!(progress.next_action(true, Some(1)).contains("CursorMoved"));
    assert!(!progress.ready_for_shutdown());
}

#[test]
fn real_monitor_and_scale_invalidation_can_prove_no_unsafe_warp() {
    let clean = |reason: &str| {
        record(
            "cleanup",
            json!({
                "was_active": true, "reason": reason, "restore_safe": false,
                "operations": [
                    {"operation": "release", "result": "Ok(())"},
                    {"operation": "show", "result": "Ok(())"}
                ]
            }),
        )
    };
    let verdicts = analyze(&[clean("monitor_changed"), clean("scale_changed")]);
    for requirement in [
        "12.2.7 unsafe no-warp on monitor invalidation",
        "12.2.7 unsafe no-warp on scale invalidation",
    ] {
        assert_eq!(
            verdicts
                .iter()
                .find(|v| v.requirement == requirement)
                .unwrap()
                .status,
            "PASS"
        );
    }
    assert_eq!(
        verdicts
            .iter()
            .find(|v| v.requirement == "12.2.7 multi-display no-stranding and unsafe no-warp")
            .unwrap()
            .status,
        "UNPROVEN"
    );
    let failed = analyze(&[record(
        "cleanup",
        json!({
            "was_active": true, "reason": "monitor_changed", "restore_safe": true,
            "operations": [
                {"operation": "restore", "result": "Ok(())"},
                {"operation": "release", "result": "Ok(())"},
                {"operation": "show", "result": "Ok(())"}
            ]
        }),
    )]);
    assert_eq!(
        failed
            .iter()
            .find(|v| v.requirement == "12.2.7 unsafe no-warp on monitor invalidation")
            .unwrap()
            .status,
        "FAIL"
    );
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
                "locked": true, "focused": true, "window_scale": 1.0,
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
