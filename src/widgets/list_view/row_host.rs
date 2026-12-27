// HAL-187/HAL-189: standalone RowId-keyed value-state compatibility API.
// The caller owns identity-domain and residency decisions. Mounted ListView
// cell/expanded subtrees retain their separate CMS/HTS/ExpandableRowHost owners.

use std::collections::HashMap;

use crate::widgets::tabular_view::row::RowId;

// Shared dirty tracking types — canonical location: tabular_view::dirty
pub use crate::widgets::tabular_view::dirty::{DirtyFlags, DirtyOutcome, UpdatePhase};

// Explicit row state; no widget construction or frame scheduling.

/// Standalone row-identity, version and explicit dirty-bit value state.
///
/// HAL-189 supplies the row identity/dirty-state vocabulary. This record is not
/// a mounted Widget and performs no binding, layout, paint or scheduling.
/// Its [`RowId`] is supplied at construction, with no row-ID mutation method.
///
/// Use [`Self::consume_dirty`] for gated bit consumption. The compatibility
/// [`Self::rebind_complete`] clears binding and increments the version unconditionally.
#[derive(Debug)]
pub struct RowWidgetState {
    row_id:  RowId,
    version: u64,
    dirty:   DirtyFlags,
}

impl RowWidgetState {
    /// Creates a record for `row_id` with version zero and no dirty bits.
    ///
    /// Constructs value state only; no widget, binding or provider lookup occurs.
    pub fn new(row_id: RowId) -> Self {
        Self {
            row_id,
            version: 0,
            dirty: DirtyFlags::empty(),
        }
    }

    /// Copies the identity supplied when this record was constructed.
    pub fn row_id(&self) -> RowId {
        self.row_id
    }

    /// Copies the current binding/version counter.
    ///
    /// Gated consumption of a set binding bit increments it; the legacy
    /// [`Self::rebind_complete`] increments it unconditionally.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Copies the current dirty-bit set without consuming anything.
    pub fn dirty(&self) -> DirtyFlags {
        self.dirty
    }

    /// Returns whether at least one dirty bit is set.
    ///
    /// This query does not execute or schedule the corresponding work.
    pub fn is_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// Returns whether the dirty-bit set is empty.
    pub fn is_clean(&self) -> bool {
        self.dirty.is_empty()
    }

    // Marking only records the requested category of work.

    /// Sets `DirtyFlags::BINDING` without executing a bind or changing identity.
    pub fn mark_binding_dirty(&mut self) {
        self.dirty.insert(DirtyFlags::BINDING);
    }

    /// Sets `DirtyFlags::POLICY` without evaluating capabilities or scheduling work.
    pub fn mark_policy_dirty(&mut self) {
        self.dirty.insert(DirtyFlags::POLICY);
    }

    /// Sets `DirtyFlags::GEOMETRY` without recomputing layout.
    pub fn mark_geometry_dirty(&mut self) {
        self.dirty.insert(DirtyFlags::GEOMETRY);
    }

    /// Sets `DirtyFlags::PRESENTATION` without painting or scheduling a frame.
    pub fn mark_presentation_dirty(&mut self) {
        self.dirty.insert(DirtyFlags::PRESENTATION);
    }

    /// Replaces the bit set with `DirtyFlags::all()`.
    ///
    /// Does not change identity/version or execute the marked work.
    pub fn mark_full_dirty(&mut self) {
        self.dirty = DirtyFlags::all();
    }

    // The compatibility path retains its existing unconditional version advance.

    // Compatibility clearing is unconditional; consume_dirty has its own gate.
    pub(crate) fn clear_binding(&mut self) {
        self.dirty.remove(DirtyFlags::BINDING);
        self.version += 1;
    }

    // Consume bookkeeping tags without entering a framework execution phase.

    /// Consumes the bit associated with an explicit [`UpdatePhase`] tag.
    ///
    /// `Bind` checks `GEOMETRY | POLICY` blockers before testing `BINDING`, even
    /// when the binding bit is absent. A blocker returns `DirtyOutcome::Blocked`
    /// without changing flags or version. Otherwise a set binding bit is cleared
    /// and increments the version; an absent bit returns `Clean`.
    ///
    /// `Policy`, `Layout` and `Paint` independently clear only `POLICY`,
    /// `GEOMETRY` and `PRESENTATION`, respectively. They return `Consumed` or
    /// `Clean` without changing the version.
    ///
    /// Ordering refusal is a returned outcome, not a debug assertion. These tags
    /// consume bookkeeping; they do not enter a framework phase or perform its work.
    pub fn consume_dirty(&mut self, phase: UpdatePhase) -> DirtyOutcome {
        match phase {
            UpdatePhase::Bind => {
                // Check blockers first, even when BINDING itself is not set.
                let blockers = self.dirty & (DirtyFlags::GEOMETRY | DirtyFlags::POLICY);
                if !blockers.is_empty() {
                    return DirtyOutcome::Blocked(blockers);
                }

                if self.dirty.contains(DirtyFlags::BINDING) {
                    self.dirty.remove(DirtyFlags::BINDING);
                    self.version += 1;
                    DirtyOutcome::Consumed
                } else {
                    DirtyOutcome::Clean
                }
            }

            UpdatePhase::Policy => {
                // Independent policy-bit consumption does not change version.
                if self.dirty.contains(DirtyFlags::POLICY) {
                    self.dirty.remove(DirtyFlags::POLICY);
                    DirtyOutcome::Consumed
                } else {
                    DirtyOutcome::Clean
                }
            }

            UpdatePhase::Layout => {
                // Independent geometry-bit consumption does not change version.
                if self.dirty.contains(DirtyFlags::GEOMETRY) {
                    self.dirty.remove(DirtyFlags::GEOMETRY);
                    DirtyOutcome::Consumed
                } else {
                    DirtyOutcome::Clean
                }
            }

            UpdatePhase::Paint => {
                // Presentation consumption leaves every other bit and version alone.
                if self.dirty.contains(DirtyFlags::PRESENTATION) {
                    self.dirty.remove(DirtyFlags::PRESENTATION);
                    DirtyOutcome::Consumed
                } else {
                    DirtyOutcome::Clean
                }
            }
        }
    }

    /// Returns the current blockers for a proposed consumption without mutation.
    ///
    /// Only `Bind` reports `GEOMETRY | POLICY`; other tags return an empty set.
    /// This does not test whether that phase's own dirty bit is present.
    pub fn would_block(&self, phase: UpdatePhase) -> DirtyFlags {
        match phase {
            UpdatePhase::Bind => self.dirty & (DirtyFlags::GEOMETRY | DirtyFlags::POLICY),
            UpdatePhase::Policy | UpdatePhase::Layout | UpdatePhase::Paint => DirtyFlags::empty(),
        }
    }

    // Compatibility aliases retain their distinct existing effects.

    /// Compatibility alias for [`Self::mark_binding_dirty`].
    pub fn mark_rebind(&mut self) {
        self.mark_binding_dirty();
    }

    /// Unconditionally clears `BINDING` and increments the version.
    ///
    /// This compatibility path does not check geometry/policy blockers or whether
    /// binding was dirty. It preserves all other bits and performs no actual bind.
    /// Use [`Self::consume_dirty`] when gated consumption is required.
    pub fn rebind_complete(&mut self) {
        self.clear_binding();
    }

    /// Returns whether `BINDING` is set, without considering other dirty bits.
    pub fn needs_rebind(&self) -> bool {
        self.dirty.contains(DirtyFlags::BINDING)
    }
}

// Membership and retention remain explicit caller decisions.

/// Standalone store of [`RowWidgetState`] records keyed by [`RowId`].
///
/// Stores value records, not mounted row widgets or subtrees. Under HAL-189's
/// identity/residency roles, the caller qualifies the identity domain and chooses
/// which records to retain, remove or clear. There is no automatic provider
/// observation, creation on invalidation, bounded eviction policy or tree work.
pub struct RowHost {
    // INV-ROW-INDEX-EPHEMERAL: RowId-keyed records; no ordinal mapping.
    widgets: HashMap<RowId, RowWidgetState>,
}

impl RowHost {
    /// Creates an empty value-state store.
    pub fn new() -> Self {
        Self { widgets: HashMap::new() }
    }

    /// Borrows an existing record or inserts a new clean, version-zero record.
    ///
    /// Construction uses [`RowWidgetState::new`] with the supplied identity.
    /// No widget is mounted and no provider value is read.
    pub fn get_or_create(&mut self, row_id: RowId) -> &mut RowWidgetState {
        // SPEC-HAL-189 INV-189-ROWHOST and INV-189-ROW-REUSE return the resident row-state record for this RowId.
        self.widgets.entry(row_id).or_insert_with(|| RowWidgetState::new(row_id))
    }

    /// Borrows the existing record for `row_id`, or returns `None`.
    pub fn get(&self, row_id: RowId) -> Option<&RowWidgetState> {
        self.widgets.get(&row_id)
    }

    /// Borrows the existing record mutably, or returns `None`.
    ///
    /// Does not create an entry. The caller retains identity-consistency and
    /// scheduling responsibilities when mutating or replacing the value.
    pub fn get_mut(&mut self, row_id: RowId) -> Option<&mut RowWidgetState> {
        self.widgets.get_mut(&row_id)
    }

    // Mark only existing records; missing identities are ignored.

    /// Sets the binding bit on an existing row record.
    ///
    /// Missing identities are ignored. This is explicit caller-driven mutation,
    /// not an automatic data-source subscription.
    pub fn mark_binding_dirty(&mut self, row_id: RowId) {
        if let Some(widget) = self.widgets.get_mut(&row_id) {
            widget.mark_binding_dirty();
        }
    }

    /// Sets the policy bit on an existing row record.
    ///
    /// Missing identities are ignored; no capability query or scheduling occurs.
    pub fn mark_policy_dirty(&mut self, row_id: RowId) {
        if let Some(widget) = self.widgets.get_mut(&row_id) {
            widget.mark_policy_dirty();
        }
    }

    /// Marks binding dirty for the supplied identities that already have records.
    ///
    /// Does not create missing entries or change record identity/version.
    pub fn mark_binding_dirty_many(&mut self, row_ids: &[RowId]) {
        for &row_id in row_ids {
            self.mark_binding_dirty(row_id);
        }
    }

    /// Marks policy dirty for the supplied identities that already have records.
    ///
    /// Does not create missing entries or evaluate provider policy.
    pub fn mark_policy_dirty_many(&mut self, row_ids: &[RowId]) {
        for &row_id in row_ids {
            self.mark_policy_dirty(row_id);
        }
    }

    /// Marks binding dirty on every currently stored record.
    pub fn mark_binding_dirty_all(&mut self) {
        for widget in self.widgets.values_mut() {
            widget.mark_binding_dirty();
        }
    }

    /// Marks policy dirty on every currently stored record.
    pub fn mark_policy_dirty_all(&mut self) {
        for widget in self.widgets.values_mut() {
            widget.mark_policy_dirty();
        }
    }

    // Compatibility aliases forward the corresponding marking operation.

    /// Compatibility alias for [`Self::mark_binding_dirty`].
    pub fn mark_rebind(&mut self, row_id: RowId) {
        self.mark_binding_dirty(row_id);
    }

    /// Compatibility alias for [`Self::mark_binding_dirty_many`].
    pub fn mark_rebind_many(&mut self, row_ids: &[RowId]) {
        self.mark_binding_dirty_many(row_ids);
    }

    /// Compatibility alias for [`Self::mark_binding_dirty_all`].
    pub fn mark_rebind_all(&mut self) {
        self.mark_binding_dirty_all();
    }

    // Callers qualify record retirement and retained identity sets.

    /// Drops all currently stored value records.
    ///
    /// The caller qualifies teardown or identity-domain replacement. This does not
    /// remove mounted widgets or query the provider.
    pub fn clear(&mut self) {
        self.widgets.clear();
    }

    /// Drops the record for `row_id` if present.
    ///
    /// The caller qualifies identity/residency retirement; no subtree is removed.
    pub fn remove(&mut self, row_id: RowId) {
        self.widgets.remove(&row_id);
    }

    /// Retains only records whose identities occur in `valid_row_ids`.
    ///
    /// Builds a HashSet from the supplied slice and drops other records.
    /// The caller supplies the qualified retained set; this does not establish
    /// provider liveness or implement automatic cache eviction.
    pub fn retain_only(&mut self, valid_row_ids: &[RowId]) {
        let valid_set: std::collections::HashSet<RowId> = valid_row_ids.iter().copied().collect();
        self.widgets.retain(|row_id, _| valid_set.contains(row_id));
    }

    // Queries and iterators observe current map membership only.

    /// Returns the number of stored value records, not mounted widgets.
    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }

    /// Tests current map membership without consulting the provider.
    pub fn contains(&self, row_id: RowId) -> bool {
        self.widgets.contains_key(&row_id)
    }

    /// Iterates immutable keys and records in unspecified HashMap order.
    pub fn iter(&self) -> impl Iterator<Item = (&RowId, &RowWidgetState)> {
        self.widgets.iter()
    }

    /// Iterates immutable keys and mutable records in unspecified HashMap order.
    ///
    /// The caller maintains identity consistency when mutating or replacing values.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&RowId, &mut RowWidgetState)> {
        self.widgets.iter_mut()
    }
}

impl Default for RowHost {
    /// Creates an empty store, as [`Self::new`] does.
    fn default() -> Self {
        Self::new()
    }
}

// Tests

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_row_host_create_and_get() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        // Create widget.
        let widget = host.get_or_create(row_id);
        assert_eq!(widget.row_id(), row_id);
        assert!(widget.is_clean());
        assert!(!widget.needs_rebind());

        // Get existing widget.
        assert!(host.contains(row_id));
        assert!(host.get(row_id).is_some());
    }

    #[test]
    fn test_row_host_dirty_flags() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        // Create widget.
        host.get_or_create(row_id);
        assert!(host.get(row_id).unwrap().is_clean());

        // Mark binding dirty.
        host.mark_binding_dirty(row_id);
        let widget = host.get(row_id).unwrap();
        assert!(widget.is_dirty());
        assert!(widget.dirty().contains(DirtyFlags::BINDING));
        assert!(widget.needs_rebind()); // Legacy compatibility

        // Clear binding via consume_dirty.
        let outcome = host.get_mut(row_id).unwrap().consume_dirty(UpdatePhase::Bind);
        assert!(outcome.was_consumed());
        assert!(host.get(row_id).unwrap().is_clean());
    }

    #[test]
    fn test_row_host_policy_dirty() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        host.get_or_create(row_id);
        host.mark_policy_dirty(row_id);

        let widget = host.get(row_id).unwrap();
        assert!(widget.dirty().contains(DirtyFlags::POLICY));
        assert!(!widget.dirty().contains(DirtyFlags::BINDING));
    }

    #[test]
    fn test_row_host_rebind_marking_legacy() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        // Create widget.
        host.get_or_create(row_id);

        // Mark for rebind (legacy API).
        host.mark_rebind(row_id);
        assert!(host.get(row_id).unwrap().needs_rebind());
        assert!(host.get(row_id).unwrap().dirty().contains(DirtyFlags::BINDING));

        // Complete rebind (legacy API).
        host.get_mut(row_id).unwrap().rebind_complete();
        assert!(!host.get(row_id).unwrap().needs_rebind());
    }

    #[test]
    fn test_row_host_clear() {
        let mut host = RowHost::new();
        let row_id1 = RowId::new();
        let row_id2 = RowId::new();

        host.get_or_create(row_id1);
        host.get_or_create(row_id2);
        assert_eq!(host.widget_count(), 2);

        // Clear when the owning identity domain is retired.
        host.clear();
        assert_eq!(host.widget_count(), 0);
    }

    #[test]
    fn test_row_host_retain_only() {
        let mut host = RowHost::new();
        let row_id1 = RowId::new();
        let row_id2 = RowId::new();
        let row_id3 = RowId::new();

        host.get_or_create(row_id1);
        host.get_or_create(row_id2);
        host.get_or_create(row_id3);

        // Retain only row_id1 and row_id3.
        host.retain_only(&[row_id1, row_id3]);

        assert!(host.contains(row_id1));
        assert!(!host.contains(row_id2));
        assert!(host.contains(row_id3));
        assert_eq!(host.widget_count(), 2);
    }

    /// INV-ROW-INDEX-EPHEMERAL: Verify no index-based API exists.
    #[test]
    fn test_no_index_based_api() {
        // This test documents that RowHost has no index-based methods.
        // If someone adds get_by_index() or similar, this test should fail to compile
        // or this comment should be updated to explain why the violation is acceptable.
        let host = RowHost::new();

        // The only way to access widgets is by RowId.
        // There is no host.get_by_index(0) method.
        // There is no host.index_of(row_id) method.
        assert_eq!(host.widget_count(), 0);
    }

    /// INV-189-ROW-REUSE: Verify get_or_create returns existing widget.
    #[test]
    fn test_row_reuse() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        // First call creates.
        let v1 = host.get_or_create(row_id).version();

        // Mark dirty and consume to bump version.
        host.get_or_create(row_id).mark_binding_dirty();
        host.get_or_create(row_id).consume_dirty(UpdatePhase::Bind);

        // Second call reuses (version should be bumped).
        let v2 = host.get_or_create(row_id).version();
        assert_eq!(v2, v1 + 1, "Widget should be reused, version bumped");

        // Only one widget in host.
        assert_eq!(host.widget_count(), 1);
    }

    /// INV-189-CLEAN-NOOP: Verify clean widgets are identifiable.
    #[test]
    fn test_clean_noop() {
        let mut host = RowHost::new();
        let row_id = RowId::new();

        host.get_or_create(row_id);
        assert!(host.get(row_id).unwrap().is_clean());

        // Mark dirty, then consume.
        host.mark_binding_dirty(row_id);
        assert!(!host.get(row_id).unwrap().is_clean());

        host.get_mut(row_id).unwrap().consume_dirty(UpdatePhase::Bind);
        assert!(host.get(row_id).unwrap().is_clean());
    }

    #[test]
    fn row_dirty_phases_preserve_identity_and_drain() {
        use DirtyOutcome::{Blocked, Clean, Consumed};
        use UpdatePhase::{Bind, Layout, Paint, Policy};

        let row = RowId::new();
        let mut host = RowHost::new();
        let state = host.get_or_create(row);
        let original_version = state.version();

        for phase in [Layout, Policy, Bind, Paint] {
            assert_eq!(state.consume_dirty(phase), Clean);
        }
        assert_eq!(state.version(), original_version);

        let prerequisites = DirtyFlags::GEOMETRY | DirtyFlags::POLICY;
        for (first, second, remaining) in [(Layout, Policy, DirtyFlags::POLICY), (Policy, Layout, DirtyFlags::GEOMETRY)] {
            let version = state.version();
            state.mark_geometry_dirty();
            state.mark_policy_dirty();
            state.mark_binding_dirty();
            state.mark_presentation_dirty();
            assert_eq!(state.row_id(), row);
            assert_eq!(state.version(), version);
            assert_eq!(state.dirty(), DirtyFlags::all());

            assert_eq!(state.would_block(Bind), prerequisites);
            assert!(state.would_block(first).is_empty());
            assert_eq!(state.consume_dirty(Bind), Blocked(prerequisites));
            assert_eq!(state.dirty(), DirtyFlags::all());
            assert_eq!(state.version(), version);

            assert_eq!(state.consume_dirty(Paint), Consumed);
            assert_eq!(state.dirty(), prerequisites | DirtyFlags::BINDING);
            assert_eq!(state.consume_dirty(first), Consumed);
            assert_eq!(state.consume_dirty(Bind), Blocked(remaining));
            assert_eq!(state.dirty(), remaining | DirtyFlags::BINDING);
            assert_eq!(state.consume_dirty(second), Consumed);
            assert_eq!(state.dirty(), DirtyFlags::BINDING);
            assert_eq!(state.consume_dirty(Bind), Consumed);
            assert!(state.is_clean());
            assert_eq!(state.version(), version + 1);
        }

        assert_eq!(host.get_or_create(row).version(), original_version + 2);
        assert_eq!(host.widget_count(), 1);
    }
}
