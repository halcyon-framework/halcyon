//! SPEC-HAL-312A §4, §7: EventLog row expansion — toggle API, policy enforcement,
//! RowHeightsChanged invalidation events.
//!
//! These tests exercise `EventLogDataSource` directly. They verify:
//! - ExpansionPolicy enforcement at toggle time (INV-312A-POLICY-ENFORCE)
//! - Heights emitted are exact config constants (INV-312A-EXACT-HEIGHT)
//! - Single-source expansion state owned by the data source (INV-312A-SINGLE-SOURCE)
//! - Event payload correctness (RowId + height pairs)
//! - State clearing on data source reset
//!
//! Constructing a full EventLog widget is not required here; the contract under
//! test is the data source's toggle semantics and event emission.

use crate::widgets::event_log::{EventLogDataSource, EventLogEntry, EventLogLevel, ExpansionPolicy};
use crate::widgets::tabular_view::data_adapter::{DataInvalidationEvent, DataSource};
use crate::widgets::tabular_view::row::RowId;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

const COLLAPSED_H: f32 = 24.0;
const DETAIL_PANEL_H: f32 = 72.0;
const EXPANDED_H: f32 = COLLAPSED_H + DETAIL_PANEL_H; // 96.0

/// Build an `EventLogDataSource` with N entries and the given policy.
/// Returns the source plus the row ids in insertion order.
fn make_source(policy: ExpansionPolicy, n: usize) -> (EventLogDataSource, Vec<RowId>) {
    let mut source = EventLogDataSource::new();
    source.set_expansion_config(COLLAPSED_H, DETAIL_PANEL_H, policy);
    for i in 0..n {
        let entry = EventLogEntry::new(
            EventLogLevel::Info,
            1_700_000_000_000 + i as i64,
            "test".to_string(),
            format!("message {i}"),
        );
        source.push(entry);
    }
    let row_ids: Vec<RowId> = source.row_ids().to_vec();
    // Drain the RowsAdded events produced by `push` so each test starts clean.
    let _ = source.drain_invalidation_events();
    (source, row_ids)
}

/// Collect only `RowHeightsChanged` events from a drain.
fn drain_height_changes(source: &mut EventLogDataSource) -> Vec<Vec<(RowId, f32)>> {
    source
        .drain_invalidation_events()
        .into_iter()
        .filter_map(|ev| match ev {
            DataInvalidationEvent::RowHeightsChanged { changes } => Some(changes),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// NoExpand — policy rejects all toggles
// ---------------------------------------------------------------------------

#[test]
fn no_expand_toggle_returns_false_and_emits_no_events() {
    let (mut source, ids) = make_source(ExpansionPolicy::NoExpand, 3);

    let changed = source.toggle_expansion(ids[0]);
    assert!(!changed, "NoExpand must reject toggle");
    assert!(!source.is_expanded(ids[0]));

    let height_events = drain_height_changes(&mut source);
    assert!(
        height_events.is_empty(),
        "NoExpand must not emit RowHeightsChanged"
    );
}

// ---------------------------------------------------------------------------
// SingleExpand — one row expanded at a time
// ---------------------------------------------------------------------------

#[test]
fn single_expand_first_toggle_expands_row_and_emits_expanded_height() {
    let (mut source, ids) = make_source(ExpansionPolicy::SingleExpand, 3);

    let changed = source.toggle_expansion(ids[0]);
    assert!(changed);
    assert!(source.is_expanded(ids[0]));
    assert!(!source.is_expanded(ids[1]));

    let height_events = drain_height_changes(&mut source);
    assert_eq!(height_events.len(), 1, "exactly one RowHeightsChanged event");
    assert_eq!(height_events[0], vec![(ids[0], EXPANDED_H)]);
}

#[test]
fn single_expand_second_row_toggle_collapses_first_in_one_batch() {
    let (mut source, ids) = make_source(ExpansionPolicy::SingleExpand, 3);

    // Expand A; clear emitted events.
    assert!(source.toggle_expansion(ids[0]));
    let _ = source.drain_invalidation_events();

    // Toggle B — A must collapse, B must expand, both reported in a single event.
    assert!(source.toggle_expansion(ids[1]));
    assert!(!source.is_expanded(ids[0]), "A collapsed");
    assert!(source.is_expanded(ids[1]), "B expanded");

    let height_events = drain_height_changes(&mut source);
    assert_eq!(
        height_events.len(),
        1,
        "both changes emitted in a single RowHeightsChanged batch"
    );
    let changes = &height_events[0];
    assert_eq!(changes.len(), 2);
    // Order is not semantically required; verify as a set.
    assert!(
        changes.contains(&(ids[0], COLLAPSED_H)),
        "A reported at collapsed height"
    );
    assert!(
        changes.contains(&(ids[1], EXPANDED_H)),
        "B reported at expanded height"
    );
}

#[test]
fn single_expand_toggle_same_row_twice_collapses_it() {
    let (mut source, ids) = make_source(ExpansionPolicy::SingleExpand, 3);

    assert!(source.toggle_expansion(ids[0]));
    assert!(source.is_expanded(ids[0]));
    let _ = source.drain_invalidation_events();

    assert!(source.toggle_expansion(ids[0]));
    assert!(!source.is_expanded(ids[0]));

    let height_events = drain_height_changes(&mut source);
    assert_eq!(height_events.len(), 1);
    assert_eq!(height_events[0], vec![(ids[0], COLLAPSED_H)]);
}

// ---------------------------------------------------------------------------
// MultiExpand — each row toggles independently
// ---------------------------------------------------------------------------

#[test]
fn multi_expand_toggles_are_independent() {
    let (mut source, ids) = make_source(ExpansionPolicy::MultiExpand, 4);

    assert!(source.toggle_expansion(ids[0]));
    assert!(source.toggle_expansion(ids[2]));

    assert!(source.is_expanded(ids[0]));
    assert!(!source.is_expanded(ids[1]));
    assert!(source.is_expanded(ids[2]));
    assert!(!source.is_expanded(ids[3]));

    let height_events = drain_height_changes(&mut source);
    assert_eq!(height_events.len(), 2, "one event per toggle");
    assert_eq!(height_events[0], vec![(ids[0], EXPANDED_H)]);
    assert_eq!(height_events[1], vec![(ids[2], EXPANDED_H)]);
}

#[test]
fn multi_expand_collapse_one_preserves_others() {
    let (mut source, ids) = make_source(ExpansionPolicy::MultiExpand, 4);

    source.toggle_expansion(ids[0]);
    source.toggle_expansion(ids[2]);
    let _ = source.drain_invalidation_events();

    // Collapse A by toggling again.
    assert!(source.toggle_expansion(ids[0]));
    assert!(!source.is_expanded(ids[0]));
    assert!(source.is_expanded(ids[2]), "C unaffected");

    let height_events = drain_height_changes(&mut source);
    assert_eq!(height_events.len(), 1);
    assert_eq!(height_events[0], vec![(ids[0], COLLAPSED_H)]);
}

// ---------------------------------------------------------------------------
// collapse_all
// ---------------------------------------------------------------------------

#[test]
fn collapse_all_on_empty_state_is_a_noop() {
    let (mut source, _ids) = make_source(ExpansionPolicy::SingleExpand, 3);
    source.collapse_all();
    let height_events = drain_height_changes(&mut source);
    assert!(
        height_events.is_empty(),
        "collapse_all with nothing expanded must not emit"
    );
}

#[test]
fn collapse_all_clears_state_and_emits_single_batch() {
    let (mut source, ids) = make_source(ExpansionPolicy::MultiExpand, 4);

    source.toggle_expansion(ids[0]);
    source.toggle_expansion(ids[1]);
    source.toggle_expansion(ids[3]);
    let _ = source.drain_invalidation_events();

    source.collapse_all();

    assert!(!source.is_expanded(ids[0]));
    assert!(!source.is_expanded(ids[1]));
    assert!(!source.is_expanded(ids[3]));

    let height_events = drain_height_changes(&mut source);
    assert_eq!(
        height_events.len(),
        1,
        "collapse_all emits exactly one batch"
    );
    let changes = &height_events[0];
    assert_eq!(changes.len(), 3);
    for id in [ids[0], ids[1], ids[3]] {
        assert!(
            changes.contains(&(id, COLLAPSED_H)),
            "row {id:?} reported at collapsed height"
        );
    }
}

// ---------------------------------------------------------------------------
// clear() clears expansion state
// ---------------------------------------------------------------------------

#[test]
fn clear_data_source_clears_expansion_state() {
    let (mut source, ids) = make_source(ExpansionPolicy::SingleExpand, 3);
    source.toggle_expansion(ids[0]);
    assert!(source.is_expanded(ids[0]));

    source.clear();

    // Old RowId is now stale; is_expanded must return false.
    assert!(
        !source.is_expanded(ids[0]),
        "clear() drops expansion state along with rows"
    );
}

// ---------------------------------------------------------------------------
// detail_for_row
// ---------------------------------------------------------------------------

#[test]
fn detail_for_row_returns_entry_detail_when_present() {
    let mut source = EventLogDataSource::new();
    source.set_expansion_config(COLLAPSED_H, DETAIL_PANEL_H, ExpansionPolicy::SingleExpand);

    source.push(
        EventLogEntry::new(
            EventLogLevel::Info,
            0,
            "s".to_string(),
            "m".to_string(),
        )
        .with_detail("extended diagnostic".to_string()),
    );
    source.push(EventLogEntry::new(
        EventLogLevel::Info,
        0,
        "s".to_string(),
        "m".to_string(),
    )); // no detail

    let ids = source.row_ids().to_vec();
    assert_eq!(source.detail_for_row(ids[0]), Some("extended diagnostic"));
    assert_eq!(source.detail_for_row(ids[1]), None);
}

// ---------------------------------------------------------------------------
// collapsed_height getter matches config
// ---------------------------------------------------------------------------

#[test]
fn collapsed_height_getter_reflects_config_exact_value() {
    let mut source = EventLogDataSource::new();
    source.set_expansion_config(30.0, 100.0, ExpansionPolicy::SingleExpand);
    assert_eq!(source.collapsed_height(), 30.0);
    // And the emitted expanded height equals collapsed + detail_panel_height.
    source.push(EventLogEntry::new(
        EventLogLevel::Info,
        0,
        "s".to_string(),
        "m".to_string(),
    ));
    let ids = source.row_ids().to_vec();
    let _ = source.drain_invalidation_events();
    source.toggle_expansion(ids[0]);
    let height_events = drain_height_changes(&mut source);
    assert_eq!(height_events[0], vec![(ids[0], 130.0)]);
}
