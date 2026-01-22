// =============================================================================
// RFC-HAL-168: TabularView Horizontal Geometry Resolution
// =============================================================================
//
// INVARIANT-1: Horizontal geometry resolution is owned exclusively by TabularView layout phase.
// INVARIANT-2: No domain (Header, Body, Footer) may resolve or adjust horizontal geometry.
// INVARIANT-3: Scroll state must not influence geometry resolution.
// INVARIANT-4: Horizontal geometry is resolved exactly once per layout pass.
// INVARIANT-5: Any attempt to re-resolve geometry within the same frame is illegal.
// INVARIANT-6: Any attempt to read geometry before resolution is illegal.
// INVARIANT-7: Stale geometry reads are illegal.
//              Geometry is versioned per-frame. Reading geometry from a previous
//              frame epoch without re-resolution is a violation.
//              In debug builds, this MUST panic.
// =============================================================================

use super::column::{ColumnId, ColumnModel};

/// Resolved geometry for a single column.
///
/// RFC-HAL-168: Resolution outputs are frame-local, immutable, and versioned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedColumnGeometry {
    /// Column identifier (for cross-referencing).
    pub column_id: ColumnId,
    /// Horizontal offset from TabularView origin.
    pub x_offset: f32,
    /// Resolved width after constraint application.
    pub width: f32,
}

/// Read-only column slot projection.
///
/// RFC-HAL-168: Decouples consumers (header, body, editors) from geometry internals.
/// Header slots and body slots are identical today, but this abstraction allows
/// future divergence for pinned columns, group headers, or tree indentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnSlot {
    /// Column identifier.
    pub column_id: ColumnId,
    /// Horizontal position.
    pub x: f32,
    /// Width.
    pub width: f32,
}

/// Column Geometry Table.
///
/// RFC-HAL-168: Produced by the single resolution point during layout.
/// This table is:
/// - frame-local
/// - immutable (after resolution)
/// - versioned (matches ColumnModel version)
/// - shared read-only across domains
#[derive(Debug)]
pub struct ColumnGeometryTable {
    /// Resolved geometry per visible column (in display order).
    entries: Vec<ResolvedColumnGeometry>,
    /// Total content width (sum of all column widths).
    total_width: f32,
    /// Version of the ColumnModel this was resolved from.
    model_version: u64,
    /// Frame epoch when this was resolved (for staleness detection).
    frame_epoch: u64,
    /// Whether resolution has completed for this frame.
    resolved: bool,
}

impl ColumnGeometryTable {
    /// Create an unresolved geometry table.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            total_width: 0.0,
            model_version: 0,
            frame_epoch: 0,
            resolved: false,
        }
    }

    /// Check if geometry has been resolved for the current frame.
    pub fn is_resolved(&self) -> bool {
        self.resolved
    }

    /// Get the frame epoch when this was resolved.
    pub fn frame_epoch(&self) -> u64 {
        self.frame_epoch
    }

    /// Get the model version this was resolved from.
    pub fn model_version(&self) -> u64 {
        self.model_version
    }

    /// Get total content width.
    pub fn total_width(&self) -> f32 {
        self.total_width
    }

    /// Get all resolved column geometries.
    ///
    /// RFC-HAL-168 INVARIANT-6: Panics if called before resolution.
    pub fn columns(&self) -> &[ResolvedColumnGeometry] {
        self.assert_resolved();
        &self.entries
    }

    /// Get resolved geometry for a specific column.
    ///
    /// RFC-HAL-168 INVARIANT-6: Panics if called before resolution.
    pub fn get(&self, id: ColumnId) -> Option<&ResolvedColumnGeometry> {
        self.assert_resolved();
        self.entries.iter().find(|e| e.column_id == id)
    }

    /// Get column index by ID.
    ///
    /// RFC-HAL-168 INVARIANT-6: Panics if called before resolution.
    pub fn index_of(&self, id: ColumnId) -> Option<usize> {
        self.assert_resolved();
        self.entries.iter().position(|e| e.column_id == id)
    }

    /// Get header column slots.
    ///
    /// RFC-HAL-168: Decoupled projection for header domain.
    /// Identical to body_slots() today; abstraction allows future divergence
    /// for pinned columns or group headers.
    pub fn header_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.assert_resolved();
        self.entries.iter().map(|e| ColumnSlot {
            column_id: e.column_id,
            x: e.x_offset,
            width: e.width,
        })
    }

    /// Get body column slots.
    ///
    /// RFC-HAL-168: Decoupled projection for body domain.
    /// Identical to header_slots() today; abstraction allows future divergence
    /// for tree indentation or inline editors.
    pub fn body_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.assert_resolved();
        self.entries.iter().map(|e| ColumnSlot {
            column_id: e.column_id,
            x: e.x_offset,
            width: e.width,
        })
    }

    /// Get column count.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Resolve column geometry from the model.
    ///
    /// RFC-HAL-168: This is the SINGLE resolution point.
    /// Called exactly once per layout pass by TabularView.
    ///
    /// RFC-HAL-168 INVARIANT-5: Panics if already resolved for this frame.
    pub fn resolve(&mut self, model: &ColumnModel, available_width: f32, frame_epoch: u64) {
        // INVARIANT-5: Cannot re-resolve within the same frame
        if self.resolved && self.frame_epoch == frame_epoch {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-168 INVARIANT-5 VIOLATION: Re-resolution attempted          ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Horizontal geometry was already resolved for frame epoch {}.       \n\
                ║  Geometry must be resolved exactly once per layout pass.             ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                frame_epoch
            );
        }

        self.entries.clear();

        // Collect visible columns
        let visible_columns: Vec<_> = model.visible_columns().collect();
        if visible_columns.is_empty() {
            self.total_width = 0.0;
            self.model_version = model.version();
            self.frame_epoch = frame_epoch;
            self.resolved = true;
            return;
        }

        // RFC-HAL-165 Section 6: Flex Resolution Rules
        // 1. Fixed-width columns are resolved first
        // 2. Remaining space is distributed by flex weights
        // 3. Min/max constraints are enforced strictly
        // 4. Overflow is clipped, not redistributed

        // Phase 1: Calculate fixed column widths and total flex
        let mut fixed_width_total = 0.0;
        let mut total_flex = 0.0;

        for col in &visible_columns {
            if col.flex.is_none() {
                let width = col.preferred_width.clamp(col.min_width, col.max_width);
                fixed_width_total += width;
            } else {
                total_flex += col.flex.unwrap_or(0.0);
            }
        }

        // Phase 2: Distribute remaining space to flex columns
        let remaining_space = (available_width - fixed_width_total).max(0.0);

        // Phase 3: Build geometry entries
        let mut x_offset = 0.0;

        for col in &visible_columns {
            let width = if let Some(flex) = col.flex {
                if total_flex > 0.0 {
                    let flex_width = (flex / total_flex) * remaining_space;
                    flex_width.clamp(col.min_width, col.max_width)
                } else {
                    col.preferred_width.clamp(col.min_width, col.max_width)
                }
            } else {
                col.preferred_width.clamp(col.min_width, col.max_width)
            };

            self.entries.push(ResolvedColumnGeometry {
                column_id: col.id,
                x_offset,
                width,
            });

            x_offset += width;
        }

        self.total_width = x_offset;
        self.model_version = model.version();
        self.frame_epoch = frame_epoch;
        self.resolved = true;
    }

    /// Invalidate for new frame.
    ///
    /// Called at the start of each layout pass to reset resolution state.
    pub fn invalidate(&mut self) {
        self.resolved = false;
    }

    /// Assert that geometry has been resolved.
    ///
    /// RFC-HAL-168 INVARIANT-6: Reading geometry before resolution is illegal.
    fn assert_resolved(&self) {
        if !self.resolved {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-168 INVARIANT-6 VIOLATION: Geometry read before resolution  ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Column geometry was accessed before resolve() was called.           ║\n\
                ║  Geometry must be resolved during layout phase before any reads.     ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝"
            );
        }
    }

    /// Check if geometry is stale relative to a given frame epoch.
    ///
    /// RFC-HAL-168 INVARIANT-7: Stale geometry reads are illegal.
    pub fn is_stale(&self, current_epoch: u64) -> bool {
        self.frame_epoch != current_epoch
    }

    /// Assert that geometry is not stale.
    ///
    /// RFC-HAL-168 INVARIANT-7: In debug builds, stale reads MUST panic.
    #[cfg(debug_assertions)]
    pub fn assert_not_stale(&self, current_epoch: u64) {
        if self.is_stale(current_epoch) {
            panic!(
                "\n\
                ╔══════════════════════════════════════════════════════════════════════╗\n\
                ║  RFC-HAL-168 INVARIANT-7 VIOLATION: Stale geometry read detected     ║\n\
                ╠══════════════════════════════════════════════════════════════════════╣\n\
                ║  Geometry from epoch {} was read during epoch {}.                    \n\
                ║  Geometry is frame-local and must not be accessed across frames      ║\n\
                ║  without re-resolution.                                              ║\n\
                ╚══════════════════════════════════════════════════════════════════════╝",
                self.frame_epoch, current_epoch
            );
        }
    }

    /// Assert that geometry is not stale (no-op in release builds).
    ///
    /// RFC-HAL-168 INVARIANT-7: Stale detection is debug-only.
    #[cfg(not(debug_assertions))]
    #[inline]
    pub fn assert_not_stale(&self, _current_epoch: u64) {
        // Intentionally empty in release builds
    }
}

impl Default for ColumnGeometryTable {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// GeometryView: Epoch-safe read-only view of column geometry
// =============================================================================

/// Epoch-safe read-only view of column geometry.
///
/// RFC-HAL-168: All geometry reads go through this view, which enforces:
/// - INVARIANT-6: Panics if geometry not resolved
/// - INVARIANT-7: Panics (in debug) if geometry is stale
///
/// This wrapper ensures callers cannot accidentally read stale geometry.
#[derive(Debug, Clone, Copy)]
pub struct GeometryView<'a> {
    table: &'a ColumnGeometryTable,
    epoch: u64,
}

impl<'a> GeometryView<'a> {
    /// Create a new geometry view with epoch enforcement.
    ///
    /// Immediately validates resolved + not-stale invariants.
    pub fn new(table: &'a ColumnGeometryTable, epoch: u64) -> Self {
        table.assert_resolved();
        table.assert_not_stale(epoch);
        Self { table, epoch }
    }

    /// Get header column slots.
    ///
    /// RFC-HAL-168: Decoupled projection for header domain.
    pub fn header_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.table.entries.iter().map(|e| ColumnSlot {
            column_id: e.column_id,
            x: e.x_offset,
            width: e.width,
        })
    }

    /// Get body column slots.
    ///
    /// RFC-HAL-168: Decoupled projection for body domain.
    pub fn body_slots(&self) -> impl Iterator<Item = ColumnSlot> + '_ {
        self.table.entries.iter().map(|e| ColumnSlot {
            column_id: e.column_id,
            x: e.x_offset,
            width: e.width,
        })
    }

    /// Get total content width.
    pub fn total_width(&self) -> f32 {
        self.table.total_width
    }

    /// Get slot for a specific column by ID.
    pub fn get(&self, id: ColumnId) -> Option<ColumnSlot> {
        self.table
            .entries
            .iter()
            .find(|e| e.column_id == id)
            .map(|e| ColumnSlot {
                column_id: e.column_id,
                x: e.x_offset,
                width: e.width,
            })
    }

    /// Get column index by ID.
    pub fn index_of(&self, id: ColumnId) -> Option<usize> {
        self.table.entries.iter().position(|e| e.column_id == id)
    }

    /// Get column count.
    pub fn len(&self) -> usize {
        self.table.entries.len()
    }

    /// Check if empty.
    pub fn is_empty(&self) -> bool {
        self.table.entries.is_empty()
    }

    /// Get the frame epoch this view is bound to.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }
}

#[cfg(test)]
mod tests {
    use super::super::column::Column;
    use super::*;

    #[test]
    fn test_basic_resolution() {
        let mut model = ColumnModel::new();
        model.push(Column::new(100.0));
        model.push(Column::new(150.0));
        model.push(Column::new(200.0));

        let mut table = ColumnGeometryTable::new();
        table.resolve(&model, 500.0, 1);

        assert!(table.is_resolved());
        assert_eq!(table.len(), 3);
        assert_eq!(table.total_width(), 450.0);

        let columns = table.columns();
        assert_eq!(columns[0].x_offset, 0.0);
        assert_eq!(columns[0].width, 100.0);
        assert_eq!(columns[1].x_offset, 100.0);
        assert_eq!(columns[1].width, 150.0);
        assert_eq!(columns[2].x_offset, 250.0);
        assert_eq!(columns[2].width, 200.0);
    }

    #[test]
    fn test_flex_distribution() {
        let mut model = ColumnModel::new();
        model.push(Column::new(100.0)); // Fixed
        model.push(Column::new(0.0).with_flex(1.0)); // Flex 1
        model.push(Column::new(0.0).with_flex(2.0)); // Flex 2

        let mut table = ColumnGeometryTable::new();
        table.resolve(&model, 400.0, 1);

        let columns = table.columns();
        assert_eq!(columns[0].width, 100.0);
        // Remaining 300 distributed 1:2 = 100 and 200
        assert_eq!(columns[1].width, 100.0);
        assert_eq!(columns[2].width, 200.0);
    }

    #[test]
    #[should_panic(expected = "INVARIANT-6")]
    fn test_read_before_resolution_panics() {
        let table = ColumnGeometryTable::new();
        let _ = table.columns(); // Should panic
    }

    #[test]
    #[should_panic(expected = "INVARIANT-5")]
    fn test_double_resolution_panics() {
        let mut model = ColumnModel::new();
        model.push(Column::new(100.0));

        let mut table = ColumnGeometryTable::new();
        table.resolve(&model, 500.0, 1);
        table.resolve(&model, 500.0, 1); // Should panic - same frame
    }

    #[test]
    fn test_resolution_different_frames_allowed() {
        let mut model = ColumnModel::new();
        model.push(Column::new(100.0));

        let mut table = ColumnGeometryTable::new();
        table.resolve(&model, 500.0, 1);
        table.invalidate();
        table.resolve(&model, 500.0, 2); // Different frame - OK
        assert!(table.is_resolved());
    }
}
