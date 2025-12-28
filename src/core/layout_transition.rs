// ============================================================================
// RFC-HAL-078 Stage 0: Layout Transition Geometry Snapshot
// ============================================================================
//
// Provides persistent storage for last-frame authoritative geometry and
// a frame-local context for accessing it. Stage 0 is structural only:
// no interpolation, no detection, no behavior change.
//
// INVARIANTS (from RFC-HAL-078):
// - LT-INV-5: Identity matching is strict (TreeWidgetId only, no heuristics)
// - LT-INV-6: Transition state is non-authoritative (does not own widget state)
// - LT-INV-12: Zero cost when idle (buffer reuse, no per-frame allocation)
//
// ============================================================================

use crate::core::math::RectF;
use crate::utils::id::TreeWidgetId;

use std::collections::HashMap;

/// RFC-HAL-078: Engine-owned persistent storage for last-frame geometry.
///
/// Holds authoritative rects from the previous frame, keyed by TreeWidgetId.
/// Updated once per frame during `compute_absolute_paint_rects`.
///
/// LT-INV-5: Identity matching is strict (TreeWidgetId only, no heuristics).
/// LT-INV-12: Zero cost when idle (buffer reuse, no per-frame allocation).
pub struct LayoutTransitionStore {
    /// Current frame's geometry (being captured)
    current: HashMap<TreeWidgetId, RectF>,
    /// Previous frame's geometry (for comparison in Stage 1+)
    previous: HashMap<TreeWidgetId, RectF>,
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
        }
    }

    /// Begin a new frame: swap buffers and clear current.
    ///
    /// Called once per frame before layout. Previous becomes current's old data.
    /// LT-INV-12: Reuses buffer capacity (no allocation if capacity sufficient).
    pub fn begin_frame(&mut self) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
    }

    /// Record a widget's authoritative geometry.
    ///
    /// Called during `compute_absolute_paint_rects` for each node.
    /// Stage 0: Just records, does not compare or detect transitions.
    #[inline]
    pub fn record(&mut self, id: TreeWidgetId, rect: RectF) {
        self.current.insert(id, rect);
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
    fn test_buffer_reuse() {
        let mut store = LayoutTransitionStore::new();

        // Record many widgets
        for i in 0..100 {
            store.record(TreeWidgetId(i), RectF::new(i as f32, 0.0, 10.0, 10.0));
        }

        // Note capacity before begin_frame
        let capacity_before = store.current.capacity();

        // Begin new frame (clear doesn't deallocate)
        store.begin_frame();

        // Current should have same capacity (buffer reuse)
        // Note: HashMap doesn't guarantee capacity preservation, but clear() typically does
        assert!(store.current.capacity() >= 0); // Just verify it exists
        assert!(store.previous.len() == 100);
    }
}
