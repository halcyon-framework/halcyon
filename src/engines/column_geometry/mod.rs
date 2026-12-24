//! Logical horizontal column geometry shared by tabular consumers.
//!
//! [`ColumnGeometryEngine`] resolves the owning model during its layout cycle
//! and stores visible columns in left-pinned, scrollable and right-pinned order.
//! [`GeometryView`] borrows that result after a construction-time guard.
//! Consumers retain horizontal scroll transforms, clipping and painting; this
//! engine preserves fractional logical coordinates.

use crate::model::tabular::column::{ColumnId, ColumnModel, ColumnScrollDomain};

/// Copied resolved geometry for one visible column.
///
/// Public fields are raw values. Identity and domain link the result to its owning
/// model; the value itself carries no epoch or independent freshness validation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedColumnGeometry {
    /// Identity of the source column.
    pub column_id:     ColumnId,
    /// Logical horizontal origin in the resolved layout coordinate system.
    pub x_offset:      f32,
    /// Resolved logical width after the applicable preferred/flex and bound operations.
    pub width:         f32,
    /// Domain used by consumers for scrolling and pinned placement.
    pub scroll_domain: ColumnScrollDomain,
}

/// Copied geometry projection for header, body or editor consumers.
///
/// Header and body projections currently contain the same positions and domains,
/// including both pin sides. Public fields can be changed by the holder; a slot
/// does not independently validate an epoch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnSlot {
    /// Identity of the projected column.
    pub column_id:     ColumnId,
    /// Logical horizontal position copied from the resolved entry.
    pub x:             f32,
    /// Logical width copied from the resolved entry.
    pub width:         f32,
    /// Scrollable, left-pinned or right-pinned placement domain.
    pub scroll_domain: ColumnScrollDomain,
}

/// Retained column-resolution storage with model/version and evaluation metadata.
///
/// The owning substrate chooses the crate-private full-resolution or epoch-stamp
/// path. Public reads require resolved storage; epoch mismatch checks are enabled
/// with debug assertions only. Callers must still supply the current epoch in
/// release builds.
///
/// Coordinates remain logical floats. Invalidation clears the resolved flag while
/// retaining cached entries and metadata; queries do not refresh them automatically.
#[derive(Debug)]
pub struct ColumnGeometryEngine {
    // Visible entries are partitioned left-pinned, scrollable, then right-pinned.
    entries:            Vec<ResolvedColumnGeometry>,
    total_width:        f32,
    pinned_count:       usize,
    pinned_width:       f32,
    pinned_right_count: usize,
    pinned_right_width: f32,

    // Raw model/epoch/width metadata remains stored after invalidation.
    model_version:        u64,
    evaluation_epoch:     u64,
    resolved:             bool,
    last_available_width: f32,

    // Diagnostic counters exist only with debug assertions enabled.
    #[cfg(debug_assertions)]
    full_resolve_count:  u64,
    #[cfg(debug_assertions)]
    short_circuit_count: u64,
}

impl ColumnGeometryEngine {
    /// Creates empty unresolved storage with zero widths, counts, model version and epoch.
    ///
    /// The raw last-width marker starts at `-1.0`; debug counters start at zero.
    /// Resolution remains with the owning substrate's crate-private layout path.
    pub fn new() -> Self {
        Self {
            entries:                                      Vec::new(),
            total_width:                                  0.0,
            pinned_count:                                 0,
            pinned_width:                                 0.0,
            pinned_right_count:                           0,
            pinned_right_width:                           0.0,
            model_version:                                0,
            evaluation_epoch:                             0,
            resolved:                                     false,
            last_available_width:                         -1.0,
            #[cfg(debug_assertions)]
            full_resolve_count:                           0,
            #[cfg(debug_assertions)]
            short_circuit_count:                          0,
        }
    }

    /// Returns the stored resolved flag without validating a caller epoch or model.
    pub fn is_resolved(&self) -> bool {
        self.resolved
    }

    /// Copies the stored evaluation epoch, including prior metadata retained after invalidation.
    pub fn evaluation_epoch(&self) -> u64 {
        self.evaluation_epoch
    }

    /// Copies the model version recorded by the last full resolution.
    ///
    /// Invalidation and epoch stamping do not update this value.
    pub fn model_version(&self) -> u64 {
        self.model_version
    }

    /// Returns whether storage is marked resolved and its epoch equals the supplied epoch.
    ///
    /// This nonpanicking flag/epoch query does not compare the current model or width.
    pub fn is_resolved_for_epoch(&self, epoch: u64) -> bool {
        self.resolved && self.evaluation_epoch == epoch
    }

    /// Copies the sum of all resolved column widths.
    ///
    /// This is content width, not necessarily the rightmost coordinate.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn total_width(&self, epoch: u64) -> f32 {
        self.assert_resolved_for_epoch(epoch);
        self.total_width
    }

    /// Borrows visible entries in left-pinned, scrollable, right-pinned partition order.
    ///
    /// Relative model order is retained within each partition.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn columns(&self, epoch: u64) -> &[ResolvedColumnGeometry] {
        self.assert_resolved_for_epoch(epoch);
        &self.entries
    }

    /// Borrows the first resolved entry matching the identity through a linear search.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn get(&self, id: ColumnId, epoch: u64) -> Option<&ResolvedColumnGeometry> {
        self.assert_resolved_for_epoch(epoch);
        self.entries.iter().find(|e| e.column_id == id)
    }

    /// Returns the first matching index in resolved partition order through a linear search.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn index_of(&self, id: ColumnId, epoch: u64) -> Option<usize> {
        self.assert_resolved_for_epoch(epoch);
        self.entries.iter().position(|e| e.column_id == id)
    }

    /// Iterates copied header slots from all current resolved entries.
    ///
    /// Positions and domains currently match the body projection.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn header_slots(&self, epoch: u64) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.assert_resolved_for_epoch(epoch);

        self.entries.iter().map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Iterates copied body slots from all current resolved entries.
    ///
    /// Positions and domains currently match the header projection.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn body_slots(&self, epoch: u64) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.assert_resolved_for_epoch(epoch);

        self.entries.iter().map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Copies the total left-pinned width.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn pinned_width(&self, epoch: u64) -> f32 {
        self.assert_resolved_for_epoch(epoch);
        self.pinned_width
    }

    /// Returns the number of left-pinned entries.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn pinned_count(&self, epoch: u64) -> usize {
        self.assert_resolved_for_epoch(epoch);
        self.pinned_count
    }

    /// Borrows the left-pinned prefix of the resolved entries.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn pinned_columns(&self, epoch: u64) -> &[ResolvedColumnGeometry] {
        self.assert_resolved_for_epoch(epoch);
        &self.entries[..self.pinned_count]
    }

    /// Borrows the scrollable partition between the two pinned partitions.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn scrollable_columns(&self, epoch: u64) -> &[ResolvedColumnGeometry] {
        self.assert_resolved_for_epoch(epoch);
        let end = self.entries.len() - self.pinned_right_count;
        &self.entries[self.pinned_count..end]
    }

    /// Returns the number of right-pinned entries.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn pinned_right_count(&self, epoch: u64) -> usize {
        self.assert_resolved_for_epoch(epoch);
        self.pinned_right_count
    }

    /// Copies the total right-pinned width.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn pinned_right_width(&self, epoch: u64) -> f32 {
        self.assert_resolved_for_epoch(epoch);
        self.pinned_right_width
    }

    /// Borrows the right-pinned suffix of the resolved entries.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn pinned_right_columns(&self, epoch: u64) -> &[ResolvedColumnGeometry] {
        self.assert_resolved_for_epoch(epoch);
        let start = self.entries.len() - self.pinned_right_count;
        &self.entries[start..]
    }

    /// Returns the number of resolved visible columns.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn len(&self, epoch: u64) -> usize {
        self.assert_resolved_for_epoch(epoch);
        self.entries.len()
    }

    /// Returns whether the resolved visible-entry list is empty.
    ///
    /// # Panics
    ///
    /// Panics while unresolved or, with debug assertions enabled, when `epoch` differs
    /// from the stored evaluation epoch. Release builds do not enforce epoch equality.
    pub fn is_empty(&self, epoch: u64) -> bool {
        self.assert_resolved_for_epoch(epoch);
        self.entries.is_empty()
    }

    // Recompute every visible partition from the current model and raw available width.
    // The owner selects this path versus epoch stamping. Reusing the resolved epoch
    // panics in every build; zero epoch and redundant model/width are debug checks.
    pub(crate) fn resolve(&mut self, model: &ColumnModel, available_width: f32, evaluation_epoch: u64, scale_factor: f32) {
        // Reject a second full resolution in the same resolved epoch.
        if self.resolved && self.evaluation_epoch == evaluation_epoch {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  SPEC-HAL-168 INVARIANT-5 VIOLATION: Re-resolution attempted          ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Horizontal geometry was already resolved for evaluation epoch {}.  \n\
                ║  Geometry must be resolved exactly once per layout pass.             ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                evaluation_epoch
            );
        }

        // Engine must be driven by substrate evaluation cycle (epoch starts at 1).
        #[cfg(debug_assertions)]
        debug_assert!(evaluation_epoch != 0, "Engine must be driven by substrate evaluation cycle");

        // The owner chooses full recomputation; this function never short-circuits.
        let _ = scale_factor; // Kept in signature for API stability.

        // Debug: panic if model version AND width are both unchanged.
        // This means the substrate should have called stamp_epoch() instead.
        #[cfg(debug_assertions)]
        {
            if self.resolved && model.version() == self.model_version && available_width == self.last_available_width {
                panic!(
                    "\n\
                    ╔══════════════════════════════════════════════════════════════════════╗\n\
                    ║  INV-RESOLVE-PURE VIOLATION: Unnecessary full recompute              ║\n\
                    ╠══════════════════════════════════════════════════════════════════════╣\n\
                    ║  resolve() called but model version ({}) and width ({}) unchanged.  \n\
                    ║  Substrate must call stamp_epoch() when geometry is not dirty.       ║\n\
                    ╚══════════════════════════════════════════════════════════════════════╝",
                    model.version(),
                    available_width
                );
            }
        }

        #[cfg(debug_assertions)]
        {
            self.full_resolve_count += 1;
        }

        self.entries.clear();

        // Collect visible columns and partition by scroll domain.
        let visible_columns: Vec<_> = model.visible_columns().collect();
        if visible_columns.is_empty() {
            self.total_width = 0.0;
            self.pinned_count = 0;
            self.pinned_width = 0.0;
            self.pinned_right_count = 0;
            self.pinned_right_width = 0.0;
            self.model_version = model.version();
            self.last_available_width = available_width;
            self.evaluation_epoch = evaluation_epoch;
            self.resolved = true;

            return;
        }

        let pinned: Vec<_> = visible_columns.iter().filter(|c| c.scroll_domain == ColumnScrollDomain::PinnedLeft).collect();
        let scrollable: Vec<_> = visible_columns.iter().filter(|c| c.scroll_domain == ColumnScrollDomain::Scrollable).collect();
        let pinned_right: Vec<_> = visible_columns.iter().filter(|c| c.scroll_domain == ColumnScrollDomain::PinnedRight).collect();

        // INV-SCROLL-DOMAIN-ELASTIC: Pinned columns (left or right) must not be elastic.
        // Elastic columns must be in the Scrollable domain.
        let pinned_elastic = pinned.iter().any(|c| c.flex.is_some()) || pinned_right.iter().any(|c| c.flex.is_some());
        assert!(
            !pinned_elastic,
            "INV-SCROLL-DOMAIN-ELASTIC: Pinned columns must not be elastic. \
             Elastic columns must be in the Scrollable domain."
        );

        // Reject more than one visible scrollable column with an elastic weight.
        let elastic_count = scrollable.iter().filter(|c| c.flex.is_some()).count();
        assert!(
            elastic_count <= 1,
            "INV-COL-ELASTIC-1: At most one elastic column per layout, found {}. Column IDs with flex: {:?}",
            elastic_count,
            scrollable.iter().filter(|c| c.flex.is_some()).map(|c| c.id.raw()).collect::<Vec<_>>()
        );

        // Left-pinned coordinates start at zero and retain fractional logical widths.
        // Paint owners perform any required separator snapping.
        let mut x_cursor: f32 = 0.0;
        for col in &pinned {
            let logical_width = col.preferred_width.clamp(col.min_width, col.max_width);
            self.entries.push(ResolvedColumnGeometry {
                column_id:     col.id,
                x_offset:      x_cursor,
                width:         logical_width,
                scroll_domain: ColumnScrollDomain::PinnedLeft,
            });
            x_cursor += logical_width;
        }
        self.pinned_count = pinned.len();
        self.pinned_width = x_cursor;

        // Compute pinned-right total width for budget calculation.
        let mut pr_width = 0.0;
        for col in &pinned_right {
            pr_width += col.preferred_width.clamp(col.min_width, col.max_width);
        }
        self.pinned_right_count = pinned_right.len();
        self.pinned_right_width = pr_width;

        // =====================================================================
        // Phase 2: Resolve scrollable columns (x starts at pinned_width).
        //
        // INV-SCROLL-DOMAIN-BUDGET: Scrollable domain available width is computed
        // after subtracting pinned-left and pinned-right widths.
        // =====================================================================
        let scrollable_available = (available_width - self.pinned_width - self.pinned_right_width).max(0.0);

        // Calculate fixed scrollable widths and total flex.
        let mut fixed_width_total = 0.0;
        let mut total_flex = 0.0;

        for col in &scrollable {
            if col.flex.is_none() {
                let width = col.preferred_width.clamp(col.min_width, col.max_width);
                fixed_width_total += width;
            } else {
                total_flex += col.flex.unwrap_or(0.0);
            }
        }

        // Distribute remaining space to flex columns.
        let remaining_space = (scrollable_available - fixed_width_total).max(0.0);

        for col in &scrollable {
            let logical_width = if let Some(flex) = col.flex {
                if total_flex > 0.0 {
                    let flex_share = (flex / total_flex) * remaining_space;
                    // A content floor applies only in the positive-total-flex branch.
                    let content_floor = col.content_width.unwrap_or(0.0);
                    flex_share.max(content_floor).clamp(col.min_width, col.max_width)
                } else {
                    col.preferred_width.clamp(col.min_width, col.max_width)
                }
            } else {
                col.preferred_width.clamp(col.min_width, col.max_width)
            };

            self.entries.push(ResolvedColumnGeometry {
                column_id:     col.id,
                x_offset:      x_cursor,
                width:         logical_width,
                scroll_domain: ColumnScrollDomain::Scrollable,
            });

            x_cursor += logical_width;
        }

        // =====================================================================
        // Phase 3: Resolve pinned-right columns (x starts at available_width - pinned_right_width).
        // =====================================================================
        let mut pr_x = available_width - self.pinned_right_width;
        for col in &pinned_right {
            let width = col.preferred_width.clamp(col.min_width, col.max_width);
            self.entries.push(ResolvedColumnGeometry {
                column_id: col.id,
                x_offset: pr_x,
                width,
                scroll_domain: ColumnScrollDomain::PinnedRight,
            });
            pr_x += width;
        }

        self.total_width = x_cursor + self.pinned_right_width;

        self.model_version = model.version();
        self.last_available_width = available_width;
        self.evaluation_epoch = evaluation_epoch;
        self.resolved = true;
    }

    // Use raw model-version and available-width equality; scale does not enter this dirty check.
    pub(crate) fn needs_resolve(&self, model: &ColumnModel, available_width: f32, _scale_factor: f32) -> bool {
        !self.resolved || model.version() != self.model_version || available_width != self.last_available_width
    }

    /// Clears only the resolved flag.
    ///
    /// Entries, widths, counts, model version and epoch remain stored. The owner must
    /// choose a lawful subsequent resolution; invalidation does not recompute or
    /// schedule layout.
    pub fn invalidate(&mut self) {
        self.resolved = false;
    }

    // Advance only the evaluation epoch of existing geometry.
    // Same resolved epoch is rejected in every build; prior resolution is a debug
    // precondition. This does not set the resolved flag or recompute any entries.
    pub(crate) fn stamp_epoch(&mut self, evaluation_epoch: u64) {
        // INVARIANT-5: Cannot stamp within the same evaluation.
        if self.resolved && self.evaluation_epoch == evaluation_epoch {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  SPEC-HAL-168 INVARIANT-5 VIOLATION: Re-stamp attempted               ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Geometry epoch was already stamped for evaluation epoch {}.         \n\
                ║  Geometry must be resolved or stamped exactly once per layout pass.  ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                evaluation_epoch
            );
        }

        debug_assert!(self.resolved, "stamp_epoch called on never-resolved engine");

        #[cfg(debug_assertions)]
        {
            self.short_circuit_count += 1;
        }
        self.evaluation_epoch = evaluation_epoch;
    }

    /// Copies the full-resolution counter available with debug assertions enabled.
    ///
    /// Epoch-only stamps do not increment this counter.
    #[cfg(debug_assertions)]
    pub fn debug_full_resolve_count(&self) -> u64 {
        self.full_resolve_count
    }

    /// Copies the epoch-stamp counter available with debug assertions enabled.
    ///
    /// It counts stamps, not automatic short-circuiting inside full resolution.
    #[cfg(debug_assertions)]
    pub fn debug_short_circuit_count(&self) -> u64 {
        self.short_circuit_count
    }

    // Reject reads of unresolved storage in every build.
    fn assert_resolved(&self) {
        if !self.resolved {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  SPEC-HAL-168 INVARIANT-6 VIOLATION: Geometry read before resolution  ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Column geometry was accessed before resolve() was called.           ║\n\
                ║  Geometry must be resolved during layout phase before any reads.     ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝"
            );
        }
    }

    // Apply the resolved guard, then the debug-only epoch guard, at entry to a checked read.
    fn assert_resolved_for_epoch(&self, epoch: u64) {
        self.assert_resolved();
        self.assert_not_stale(epoch);
    }

    /// Compares the supplied epoch with the stored epoch.
    ///
    /// This query does not inspect the resolved flag, model version or available width.
    pub fn is_stale(&self, current_epoch: u64) -> bool {
        self.evaluation_epoch != current_epoch
    }

    /// Checks epoch equality with debug assertions enabled.
    ///
    /// The release-build implementation is a no-op. This method does not check the
    /// resolved flag or repair stale storage.
    ///
    /// # Panics
    ///
    /// With debug assertions enabled, panics when `current_epoch` differs from the
    /// stored epoch.
    #[cfg(debug_assertions)]
    pub fn assert_not_stale(&self, current_epoch: u64) {
        if self.is_stale(current_epoch) {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  SPEC-HAL-168 INVARIANT-7 VIOLATION: Stale geometry read detected     ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Geometry from epoch {} was read during epoch {}.                    \n\
                ║  Geometry is evaluation-local and must not be accessed across        ║\n\
                ║  evaluations without re-resolution.                                  ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                self.evaluation_epoch, current_epoch
            );
        }
    }

    /// Release-build epoch-check hook; deliberately performs no validation.
    #[cfg(not(debug_assertions))]
    #[inline]
    pub fn assert_not_stale(&self, _current_epoch: u64) {
        // Intentionally empty in release builds
    }
}

impl Default for ColumnGeometryEngine {
    /// Creates the same empty unresolved storage as [`new`](Self::new).
    fn default() -> Self {
        Self::new()
    }
}

/// Immutable borrow of resolved geometry paired with a caller-supplied epoch.
///
/// Construction checks resolution in every build and epoch equality with debug
/// assertions enabled. Later accessors read directly through the borrow without
/// repeating those checks. Callers supply the current epoch; release builds do
/// not enforce equality. The view neither refreshes nor stamps the engine.
#[derive(Debug, Clone, Copy)]
pub struct GeometryView<'a> {
    table: &'a ColumnGeometryEngine,
    epoch: u64,
}

impl<'a> GeometryView<'a> {
    /// Borrows the engine after its shared resolved/epoch guard.
    ///
    /// # Panics
    ///
    /// Panics when the engine is unresolved, or when debug assertions are enabled
    /// and the supplied `epoch` differs from the stored epoch.
    pub fn new(table: &'a ColumnGeometryEngine, epoch: u64) -> Self {
        table.assert_resolved_for_epoch(epoch);
        Self { table, epoch }
    }

    /// Iterates copied header slots from the borrowed partition-ordered entries.
    pub fn header_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.table.entries.iter().map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Iterates copied body slots, currently identical to the header projection.
    pub fn body_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.table.entries.iter().map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Iterates copied left-pinned slots from the borrowed prefix.
    pub fn pinned_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.table.entries[..self.table.pinned_count].iter().map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Iterates copied scrollable slots between the two pinned partitions.
    pub fn scrollable_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        let end = self.table.entries.len() - self.table.pinned_right_count;
        self.table.entries[self.table.pinned_count..end].iter().map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Iterates copied right-pinned slots from the borrowed suffix.
    pub fn pinned_right_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        let start = self.table.entries.len() - self.table.pinned_right_count;
        self.table.entries[start..].iter().map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Copies the borrowed engine's total right-pinned width.
    pub fn pinned_right_width(&self) -> f32 {
        self.table.pinned_right_width
    }

    /// Copies the sum of resolved widths, not necessarily the rightmost coordinate.
    pub fn total_width(&self) -> f32 {
        self.table.total_width
    }

    /// Copies the borrowed engine's total left-pinned width.
    pub fn pinned_width(&self) -> f32 {
        self.table.pinned_width
    }

    /// Returns the first matching copied slot through a linear search.
    pub fn get(&self, id: ColumnId) -> Option<ColumnSlot> {
        self.table.entries.iter().find(|e| e.column_id == id).map(|e| ColumnSlot {
            column_id:     e.column_id,
            x:             e.x_offset,
            width:         e.width,
            scroll_domain: e.scroll_domain,
        })
    }

    /// Returns the first matching index in partition order through a linear search.
    pub fn index_of(&self, id: ColumnId) -> Option<usize> {
        self.table.entries.iter().position(|e| e.column_id == id)
    }

    /// Returns the number of borrowed resolved visible entries.
    pub fn len(&self) -> usize {
        self.table.entries.len()
    }

    /// Returns whether the borrowed resolved entry list is empty.
    pub fn is_empty(&self) -> bool {
        self.table.entries.is_empty()
    }

    /// Copies the epoch supplied when constructing this view.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
}
