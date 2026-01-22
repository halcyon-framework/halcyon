// =============================================================================
// RFC-HAL-164/165/168: TabularView Invariant Enforcement Guards
// =============================================================================
//
// This module provides guards that enforce TabularView invariants:
//
// RFC-HAL-164:
// - INVARIANT-1: Column geometry resolved once per frame.
// - INVARIANT-2: Header/Body/Footer must not compute column widths independently.
// - INVARIANT-3: No projection may mutate column geometry during paint or input.
//
// RFC-HAL-165:
// - INVARIANT-1: Column Model owned exclusively by TabularView.
// - INVARIANT-4: Column geometry resolved at most once per frame.
// - INVARIANT-5: Cannot read geometry before resolution.
// - INVARIANT-6: Cannot re-resolve geometry after resolution.
//
// RFC-HAL-168:
// - INVARIANT-1: Horizontal geometry resolution owned by TabularView layout phase.
// - INVARIANT-4: Horizontal geometry resolved exactly once per layout pass.
// =============================================================================

use std::cell::Cell;

/// Frame phase for tracking which operations are legal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FramePhase {
    /// Before layout has started.
    PreLayout,
    /// During layout phase - geometry can be resolved/read.
    Layout,
    /// After layout, during paint - geometry read-only.
    Paint,
    /// During event dispatch - geometry read-only.
    Event,
}

/// Guard for tracking frame phase and enforcing phase-specific invariants.
///
/// RFC-HAL-164/165/168: Ensures geometry operations happen in the correct phase.
#[derive(Debug)]
pub struct FramePhaseGuard {
    /// Current frame phase.
    phase: Cell<FramePhase>,
    /// Current frame epoch.
    frame_epoch: Cell<u64>,
    /// Whether geometry has been resolved this frame.
    geometry_resolved: Cell<bool>,
}

impl FramePhaseGuard {
    /// Create a new guard in PreLayout phase.
    pub fn new() -> Self {
        Self {
            phase: Cell::new(FramePhase::PreLayout),
            frame_epoch: Cell::new(0),
            geometry_resolved: Cell::new(false),
        }
    }

    /// Get current frame phase.
    pub fn phase(&self) -> FramePhase {
        self.phase.get()
    }

    /// Get current frame epoch.
    pub fn frame_epoch(&self) -> u64 {
        self.frame_epoch.get()
    }

    /// Check if geometry has been resolved this frame.
    pub fn is_geometry_resolved(&self) -> bool {
        self.geometry_resolved.get()
    }

    /// Begin a new frame.
    ///
    /// Resets phase to PreLayout and increments frame epoch.
    pub fn begin_frame(&self) {
        self.frame_epoch.set(self.frame_epoch.get() + 1);
        self.phase.set(FramePhase::PreLayout);
        self.geometry_resolved.set(false);
    }

    /// Enter layout phase.
    ///
    /// RFC-HAL-168 INVARIANT-1: Only TabularView layout phase may resolve geometry.
    pub fn enter_layout(&self) {
        debug_assert_eq!(
            self.phase.get(),
            FramePhase::PreLayout,
            "RFC-HAL-168: Layout phase must be entered from PreLayout"
        );
        self.phase.set(FramePhase::Layout);
    }

    /// Mark geometry as resolved.
    ///
    /// RFC-HAL-165 INVARIANT-4: Geometry resolved at most once per frame.
    pub fn mark_geometry_resolved(&self) {
        if self.geometry_resolved.get() {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-165 INVARIANT-4 VIOLATION: Double geometry resolution       ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Column geometry was already resolved for frame {}.                 \n\
                ║  Geometry must be resolved at most once per frame.                   ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                self.frame_epoch.get()
            );
        }
        self.geometry_resolved.set(true);
    }

    /// Enter paint phase.
    pub fn enter_paint(&self) {
        debug_assert!(
            self.phase.get() == FramePhase::Layout || self.phase.get() == FramePhase::PreLayout,
            "RFC-HAL-164: Paint phase must follow Layout phase"
        );
        self.phase.set(FramePhase::Paint);
    }

    /// Enter event phase.
    pub fn enter_event(&self) {
        self.phase.set(FramePhase::Event);
    }

    /// Assert that geometry can be read.
    ///
    /// RFC-HAL-165 INVARIANT-5: Cannot read geometry before resolution.
    pub fn assert_geometry_readable(&self) {
        if !self.geometry_resolved.get() {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-165 INVARIANT-5 VIOLATION: Geometry read before resolution  ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Column geometry was accessed before resolve() was called.           ║\n\
                ║  Geometry must be resolved during layout phase before any reads.     ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝"
            );
        }
    }

    /// Assert that geometry can be mutated.
    ///
    /// RFC-HAL-164 INVARIANT-3: No projection may mutate geometry during paint or input.
    pub fn assert_geometry_mutable(&self) {
        let phase = self.phase.get();
        if phase != FramePhase::Layout && phase != FramePhase::PreLayout {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-164 INVARIANT-3 VIOLATION: Geometry mutation outside layout ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Attempted to mutate column geometry during {:?} phase.            \n\
                ║  Geometry may only be mutated during Layout phase.                   ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                phase
            );
        }
    }

    /// Assert that we are in layout phase.
    ///
    /// RFC-HAL-168 INVARIANT-1: Geometry resolution owned by layout phase.
    pub fn assert_layout_phase(&self) {
        if self.phase.get() != FramePhase::Layout {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-168 INVARIANT-1 VIOLATION: Operation outside layout phase   ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  This operation is only legal during the Layout phase.               ║\n\
                ║  Current phase: {:?}                                                \n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                self.phase.get()
            );
        }
    }
}

impl Default for FramePhaseGuard {
    fn default() -> Self {
        Self::new()
    }
}

/// Guard for ensuring column model ownership.
///
/// RFC-HAL-165 INVARIANT-1: Column Model owned exclusively by TabularView.
/// RFC-HAL-165 INVARIANT-2: Projections may observe but not mutate.
#[derive(Debug)]
pub struct ColumnModelGuard {
    /// Whether mutation is currently allowed.
    mutation_allowed: Cell<bool>,
}

impl ColumnModelGuard {
    /// Create a new guard with mutation allowed.
    pub fn new() -> Self {
        Self {
            mutation_allowed: Cell::new(true),
        }
    }

    /// Lock the model to prevent mutation (called before projections run).
    pub fn lock(&self) {
        self.mutation_allowed.set(false);
    }

    /// Unlock the model to allow mutation (called after projections complete).
    pub fn unlock(&self) {
        self.mutation_allowed.set(true);
    }

    /// Assert that mutation is allowed.
    ///
    /// RFC-HAL-165 INVARIANT-2: Projections may observe but not mutate.
    pub fn assert_mutation_allowed(&self) {
        if !self.mutation_allowed.get() {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-165 INVARIANT-2 VIOLATION: Column model mutation from proj  ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  A projection attempted to mutate the column model.                  ║\n\
                ║  Projections may observe column state but must not mutate it.        ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝"
            );
        }
    }

    /// Check if mutation is allowed (without panicking).
    pub fn is_mutation_allowed(&self) -> bool {
        self.mutation_allowed.get()
    }
}

impl Default for ColumnModelGuard {
    fn default() -> Self {
        Self::new()
    }
}

/// Guard for ensuring row model ownership.
///
/// RFC-HAL-167 INVARIANT-4: Only virtualization layer decides which rows are realized.
#[derive(Debug)]
pub struct RowModelGuard {
    /// Whether realization changes are allowed.
    realization_allowed: Cell<bool>,
}

impl RowModelGuard {
    /// Create a new guard with realization allowed.
    pub fn new() -> Self {
        Self {
            realization_allowed: Cell::new(true),
        }
    }

    /// Lock row realization (called during non-virtualization phases).
    pub fn lock(&self) {
        self.realization_allowed.set(false);
    }

    /// Unlock row realization (called when virtualization layer is active).
    pub fn unlock(&self) {
        self.realization_allowed.set(true);
    }

    /// Assert that realization changes are allowed.
    ///
    /// RFC-HAL-167 INVARIANT-4: Only virtualization layer decides realization.
    pub fn assert_realization_allowed(&self) {
        if !self.realization_allowed.get() {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-167 INVARIANT-4 VIOLATION: Row realization outside virt     ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Attempted to change row realization outside virtualization layer.   ║\n\
                ║  Only the virtualization layer may decide which rows are realized.   ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝"
            );
        }
    }
}

impl Default for RowModelGuard {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_phase_transitions() {
        let guard = FramePhaseGuard::new();

        assert_eq!(guard.phase(), FramePhase::PreLayout);

        guard.enter_layout();
        assert_eq!(guard.phase(), FramePhase::Layout);

        guard.mark_geometry_resolved();
        assert!(guard.is_geometry_resolved());

        guard.enter_paint();
        assert_eq!(guard.phase(), FramePhase::Paint);
    }

    #[test]
    fn test_frame_epoch_increments() {
        let guard = FramePhaseGuard::new();
        assert_eq!(guard.frame_epoch(), 0);

        guard.begin_frame();
        assert_eq!(guard.frame_epoch(), 1);

        guard.begin_frame();
        assert_eq!(guard.frame_epoch(), 2);
    }

    #[test]
    #[should_panic(expected = "INVARIANT-4")]
    fn test_double_geometry_resolution_panics() {
        let guard = FramePhaseGuard::new();
        guard.enter_layout();
        guard.mark_geometry_resolved();
        guard.mark_geometry_resolved(); // Should panic
    }

    #[test]
    fn test_column_model_guard() {
        let guard = ColumnModelGuard::new();

        assert!(guard.is_mutation_allowed());
        guard.assert_mutation_allowed(); // Should not panic

        guard.lock();
        assert!(!guard.is_mutation_allowed());

        guard.unlock();
        assert!(guard.is_mutation_allowed());
    }

    #[test]
    #[should_panic(expected = "INVARIANT-2")]
    fn test_column_model_mutation_when_locked_panics() {
        let guard = ColumnModelGuard::new();
        guard.lock();
        guard.assert_mutation_allowed(); // Should panic
    }
}
