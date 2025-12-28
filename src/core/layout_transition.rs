// ============================================================================
// RFC-HAL-078 Stage 0+1: Layout Transition Geometry Snapshot + Eligibility
// ============================================================================
//
// Stage 0: Persistent storage for last-frame authoritative geometry and
// a frame-local context for accessing it.
//
// Stage 1: Eligibility detection - identifies widgets whose rect changed
// between frames, producing transition candidates (no interpolation yet).
//
// INVARIANTS (from RFC-HAL-078):
// - LT-INV-5: Identity matching is strict (TreeWidgetId only, no heuristics)
// - LT-INV-6: Transition state is non-authoritative (does not own widget state)
// - LT-INV-12: Zero cost when idle (buffer reuse, no per-frame allocation)
//
// Stage 1 additions:
// - Duplicate IDs within a frame are excluded (deterministic drop)
// - Candidates require: present in both frames, rect changed, not duplicate
//
// ============================================================================

use crate::core::math::RectF;
use crate::utils::id::TreeWidgetId;

use std::collections::{HashMap, HashSet};

/// RFC-HAL-078 Stage 1: A candidate for layout transition animation.
///
/// Represents a widget whose rect changed between frames. Engine-internal only.
/// Does not imply animation will occur - just that eligibility criteria are met.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutTransitionCandidate {
    /// Widget identity (strict, no heuristics per LT-INV-5)
    pub id: TreeWidgetId,
    /// Previous frame's authoritative rect
    pub from: RectF,
    /// Current frame's authoritative rect
    pub to: RectF,
}

/// RFC-HAL-078: Engine-owned persistent storage for last-frame geometry.
///
/// Holds authoritative rects from the previous frame, keyed by TreeWidgetId.
/// Updated once per frame during `compute_absolute_paint_rects`.
///
/// LT-INV-5: Identity matching is strict (TreeWidgetId only, no heuristics).
/// LT-INV-12: Zero cost when idle (buffer reuse, no per-frame allocation).
///
/// Stage 1: Also tracks duplicate IDs within a frame for deterministic exclusion.
pub struct LayoutTransitionStore {
    /// Current frame's geometry (being captured)
    current: HashMap<TreeWidgetId, RectF>,
    /// Previous frame's geometry (for comparison in Stage 1+)
    previous: HashMap<TreeWidgetId, RectF>,
    /// Stage 1: IDs recorded more than once this frame (excluded from eligibility)
    duplicate_current: HashSet<TreeWidgetId>,
}

impl Default for LayoutTransitionStore {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutTransitionStore {
    pub fn new() -> Self {
        Self {
            current: HashMap::new(),
            previous: HashMap::new(),
            duplicate_current: HashSet::new(),
        }
    }

    /// Begin a new frame: swap buffers and clear current.
    ///
    /// Called once per frame before layout. Previous becomes current's old data.
    /// LT-INV-12: Reuses buffer capacity (no allocation if capacity sufficient).
    pub fn begin_frame(&mut self) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        self.duplicate_current.clear();
    }

    /// Record a widget's authoritative geometry.
    ///
    /// Called during `compute_absolute_paint_rects` for each node.
    ///
    /// Stage 1: If the same ID is recorded twice in one frame, it is marked as
    /// duplicate and excluded from eligibility. No panic, no log - deterministic drop.
    #[inline]
    pub fn record(&mut self, id: TreeWidgetId, rect: RectF) {
        if self.current.insert(id, rect).is_some() {
            // Duplicate ID this frame - mark for exclusion from eligibility
            self.duplicate_current.insert(id);
        }
    }

    /// Check if we have previous geometry for any widget.
    ///
    /// Stage 0: Allows context to report "previous snapshot exists".
    pub fn has_previous(&self) -> bool {
        !self.previous.is_empty()
    }

    /// Get previous frame's geometry for a widget.
    ///
    /// Returns None if the widget didn't exist in the previous frame.
    pub fn get_previous(&self, id: TreeWidgetId) -> Option<RectF> {
        self.previous.get(&id).copied()
    }

    /// Get current frame's geometry for a widget.
    ///
    /// Returns None if the widget hasn't been recorded yet this frame.
    pub fn get_current(&self, id: TreeWidgetId) -> Option<RectF> {
        self.current.get(&id).copied()
    }

    /// RFC-HAL-078 Stage 1: Collect widgets eligible for layout transition.
    ///
    /// A candidate is produced when:
    /// - Widget existed in previous frame (has previous rect)
    /// - Widget exists in current frame (has current rect)
    /// - Rects differ (exact float comparison, no epsilon)
    /// - ID was not recorded more than once this frame (not a duplicate)
    ///
    /// Caller provides and reuses the output buffer to avoid per-frame allocation.
    /// This iterates the current map (O(n) over recorded widgets), not a tree walk.
    pub fn collect_rect_change_candidates(&self, out: &mut Vec<LayoutTransitionCandidate>) {
        out.clear();
        for (&id, &to) in &self.current {
            // Skip duplicates (deterministic drop)
            if self.duplicate_current.contains(&id) {
                continue;
            }
            // Must exist in previous frame
            let Some(from) = self.previous.get(&id).copied() else {
                continue;
            };
            // Must have changed (exact comparison)
            if from == to {
                continue;
            }
            out.push(LayoutTransitionCandidate { id, from, to });
        }
    }
}

/// RFC-HAL-078: Frame-local context for layout transition queries.
///
/// References the persistent store. Created at frame start, dropped before paint.
/// Stage 0: Provides query accessors only; no interpolation or detection.
///
/// LT-INV-6: Does not own widget state, does not mutate widget state.
pub struct LayoutTransitionContext<'a> {
    store: &'a LayoutTransitionStore,
}

impl<'a> LayoutTransitionContext<'a> {
    pub fn new(store: &'a LayoutTransitionStore) -> Self {
        Self { store }
    }

    /// Check if previous-frame geometry exists.
    pub fn has_previous_snapshot(&self) -> bool {
        self.store.has_previous()
    }

    /// Get previous-frame rect for a widget.
    pub fn prev_rect(&self, id: TreeWidgetId) -> Option<RectF> {
        self.store.get_previous(id)
    }

    /// Get current-frame rect for a widget.
    pub fn curr_rect(&self, id: TreeWidgetId) -> Option<RectF> {
        self.store.get_current(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_store_basic_recording() {
        let mut store = LayoutTransitionStore::new();

        // Initially no previous data
        assert!(!store.has_previous());

        // Record some geometry
        let id1 = TreeWidgetId(1);
        let id2 = TreeWidgetId(2);
        let rect1 = RectF::new(0.0, 0.0, 100.0, 50.0);
        let rect2 = RectF::new(10.0, 20.0, 200.0, 100.0);

        store.record(id1, rect1);
        store.record(id2, rect2);

        // Current data available
        assert_eq!(store.get_current(id1), Some(rect1));
        assert_eq!(store.get_current(id2), Some(rect2));
        assert_eq!(store.get_previous(id1), None);

        // Begin new frame
        store.begin_frame();

        // Previous now has data, current is empty
        assert!(store.has_previous());
        assert_eq!(store.get_previous(id1), Some(rect1));
        assert_eq!(store.get_previous(id2), Some(rect2));
        assert_eq!(store.get_current(id1), None);
    }

    #[test]
    fn test_context_queries() {
        let mut store = LayoutTransitionStore::new();

        // First frame: record geometry
        let id = TreeWidgetId(42);
        let rect = RectF::new(5.0, 10.0, 50.0, 25.0);
        store.record(id, rect);

        // Second frame: begin new frame and record different geometry
        store.begin_frame();
        let new_rect = RectF::new(15.0, 20.0, 60.0, 35.0);
        store.record(id, new_rect);

        // Create context and query
        let ctx = LayoutTransitionContext::new(&store);
        assert!(ctx.has_previous_snapshot());
        assert_eq!(ctx.prev_rect(id), Some(rect));
        assert_eq!(ctx.curr_rect(id), Some(new_rect));

        // Unknown widget returns None
        assert_eq!(ctx.prev_rect(TreeWidgetId(999)), None);
        assert_eq!(ctx.curr_rect(TreeWidgetId(999)), None);
    }

    #[test]
    fn duplicate_ids_are_excluded() {
        let mut store = LayoutTransitionStore::new();

        // Frame 1: Record widget normally
        let id = TreeWidgetId(42);
        let rect1 = RectF::new(0.0, 0.0, 100.0, 50.0);
        store.record(id, rect1);

        // Frame 2: Record same ID twice (duplicate)
        store.begin_frame();
        let rect2 = RectF::new(10.0, 20.0, 100.0, 50.0);
        let rect3 = RectF::new(20.0, 30.0, 100.0, 50.0);
        store.record(id, rect2);
        store.record(id, rect3); // Duplicate!

        // Should produce no candidates - duplicate ID excluded
        let mut candidates = Vec::new();
        store.collect_rect_change_candidates(&mut candidates);
        assert!(
            candidates.is_empty(),
            "Duplicate ID should be excluded from candidates"
        );
    }

    #[test]
    fn only_changed_rects_produce_candidates() {
        let mut store = LayoutTransitionStore::new();

        // Frame 1: Record two widgets
        let id_unchanged = TreeWidgetId(1);
        let id_changed = TreeWidgetId(2);
        let id_new = TreeWidgetId(3);
        let rect_a = RectF::new(0.0, 0.0, 100.0, 50.0);
        let rect_b = RectF::new(50.0, 50.0, 200.0, 100.0);
        store.record(id_unchanged, rect_a);
        store.record(id_changed, rect_b);

        // Frame 2: unchanged stays same, changed moves, new appears
        store.begin_frame();
        let rect_b_moved = RectF::new(60.0, 70.0, 200.0, 100.0);
        let rect_c = RectF::new(100.0, 100.0, 50.0, 50.0);
        store.record(id_unchanged, rect_a); // Same rect
        store.record(id_changed, rect_b_moved); // Different rect
        store.record(id_new, rect_c); // New widget (no previous)

        let mut candidates = Vec::new();
        store.collect_rect_change_candidates(&mut candidates);

        // Should have exactly one candidate: id_changed
        assert_eq!(candidates.len(), 1, "Should have exactly one candidate");
        let candidate = &candidates[0];
        assert_eq!(candidate.id, id_changed);
        assert_eq!(candidate.from, rect_b);
        assert_eq!(candidate.to, rect_b_moved);
    }
}
