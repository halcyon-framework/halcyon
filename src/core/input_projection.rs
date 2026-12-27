// Post-layout preparation publishes logical-item snapshots for read-only input lookups.

use crate::{core::math::RectF, utils::id::TreeWidgetId};

/// A caller-supplied `u64` identifier for a logical item.
///
/// Keep the same value as the item gains or loses a realized widget.
/// Its current index is recorded separately in the projection entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LogicalItemId(
    /// Caller-supplied numeric item identity.
    pub u64,
);

impl LogicalItemId {
    /// Wraps the supplied number as a logical item ID.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }
}

/// Identity and geometry for one logical item in an input projection.
///
/// An entry can describe an item without a realized widget.
#[derive(Debug, Clone)]
pub struct InputProjectionEntry {
    /// Stable identity supplied for this item.
    pub logical_id: LogicalItemId,

    /// Item bounds in content space, before the scroll transform.
    pub content_bounds: RectF,

    /// The widget ID recorded for the realized item, if any.
    pub realized_widget: Option<TreeWidgetId>,

    /// The item's current logical index in the container.
    pub logical_index: usize,
}

/// Snapshot of a container's logical items and the geometry used to query them.
///
/// The layout path prepares and installs the snapshot. Input lookups read
/// the stored entries, including entries without a realized widget.
#[derive(Debug, Clone, Default)]
pub struct InputProjection {
    /// The owning container's widget ID, if set.
    pub container_id: Option<TreeWidgetId>,

    /// The stored absolute bounds of the container's viewport.
    pub viewport_bounds: RectF,

    /// The offset added to a viewport-local point to get content coordinates.
    pub scroll_offset: (f32, f32),

    entries: Vec<InputProjectionEntry>,

    /// Stored content width and height in logical pixels.
    ///
    /// The point queries use entry bounds. This extent is metadata for callers.
    pub content_extent: (f32, f32),
}

impl InputProjection {
    /// Creates an empty projection, as does `Default`.
    ///
    /// It starts with no container, default viewport bounds, and zero scroll
    /// offset and content extent.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records the container's widget ID and absolute viewport bounds.
    pub fn set_container(&mut self, container_id: TreeWidgetId, viewport_bounds: RectF) {
        self.container_id = Some(container_id);
        self.viewport_bounds = viewport_bounds;
    }

    /// Stores the offset added to viewport-local query points.
    pub fn set_scroll_offset(&mut self, offset_x: f32, offset_y: f32) {
        self.scroll_offset = (offset_x, offset_y);
    }

    /// Stores the content width and height in logical pixels.
    pub fn set_content_extent(&mut self, width: f32, height: f32) {
        self.content_extent = (width, height);
    }

    /// Clears the entries and retains the container ID, viewport bounds,
    /// scroll offset and content extent.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Append the supplied entry as-is, preserving insertion order.
    pub fn add_entry(&mut self, entry: InputProjectionEntry) {
        self.entries.push(entry);
    }

    /// Borrows all entries in insertion order.
    pub fn entries(&self) -> &[InputProjectionEntry] {
        &self.entries
    }

    /// Returns the number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether the projection is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Return the first hit in reverse insertion order for a viewport-local point.
    ///
    /// Adds the stored scroll offset to form a content-space point. This
    /// lookup tests only entry bounds and includes both edges of each axis.
    /// Returns `None` if no entry contains the point.
    pub fn hit_test(&self, local_x: f32, local_y: f32) -> Option<&InputProjectionEntry> {
        // Convert the viewport-local point to content space.
        let content_x = local_x + self.scroll_offset.0;
        let content_y = local_y + self.scroll_offset.1;

        // Later additions take precedence when bounds overlap.
        for entry in self.entries.iter().rev() {
            if entry.content_bounds.contains_point(content_x, content_y) {
                return Some(entry);
            }
        }

        None
    }

    /// Return the first entry with this logical ID in insertion order, or `None`.
    pub fn find_by_id(&self, id: LogicalItemId) -> Option<&InputProjectionEntry> {
        self.entries.iter().find(|e| e.logical_id == id)
    }

    /// Return the first entry with this logical index in insertion order, or `None`.
    pub fn find_by_index(&self, index: usize) -> Option<&InputProjectionEntry> {
        self.entries.iter().find(|e| e.logical_index == index)
    }

    /// Find an entry using its vertical bounds and a content-space y coordinate.
    ///
    /// Entries with `y + height <= content_y` must precede the others for the
    /// binary search. Returns the first remaining entry if its `y <= content_y`,
    /// or `None` if that entry is absent or fails the check.
    /// At an entry's bottom edge, the search skips that entry.
    pub fn item_at_y(&self, content_y: f32) -> Option<&InputProjectionEntry> {
        // Skip the caller-supplied partition that ends at or before the query.
        let idx = self.entries.partition_point(|e| e.content_bounds.y + e.content_bounds.height <= content_y);

        if idx < self.entries.len() {
            let entry = &self.entries[idx];
            if entry.content_bounds.y <= content_y {
                return Some(entry);
            }
        }

        None
    }
}

/// A hit on a logical item in an input projection.
///
/// A successful [`WidgetTree::hit_test_projected`](crate::core::widget_tree::WidgetTree::hit_test_projected)
/// sets `logical_item_id` and `logical_index` from the matching entry.
/// That query returns `None` when no entry matches, and a matched entry may
/// have no realized widget ID.
///
/// A projected hit provides targeting data. The event router decides capture
/// and scroll routing.
#[derive(Debug, Clone)]
pub struct ProjectedHitResult {
    /// The recorded logical item ID, stable across changes in realization.
    pub logical_item_id: Option<LogicalItemId>,

    /// The logical index recorded in the matching entry, if present.
    pub logical_index: Option<usize>,

    /// The realized widget ID recorded in the entry, if any.
    pub realized_widget_id: Option<TreeWidgetId>,

    /// The container widget ID recorded by the projection. If the projection
    /// omits it, the tree query uses the ordinary hit widget ID.
    pub container_id: TreeWidgetId,

    /// The hit point relative to the logical item's origin.
    ///
    /// The tree subtracts the projection node's stored paint origin from
    /// the host point, adds the snapshot's scroll offset, then subtracts
    /// the item's content-space origin.
    pub local_pos: (f32, f32),

    /// The item's recorded bounds in content space, before the scroll transform.
    pub item_bounds: RectF,
}

/// SPEC-HAL-131C: Trait for widgets that provide input projection data.
///
/// Widgets that virtualize content (like List) should implement this trait
/// to allow the engine to build the input projection during layout.
///
/// INV-PROJECTION-SNAPSHOT-1: This is called during layout_tree() only.
pub trait InputProjectionProvider {
    /// Get the total number of logical items.
    fn logical_item_count(&self) -> usize;

    /// Get the bounds of a logical item in content space.
    ///
    /// Returns None if the index is out of bounds.
    fn logical_item_bounds(&self, index: usize) -> Option<RectF>;

    /// Get the logical ID for an item at the given index.
    ///
    /// INV-INPUT-IDENTITY-1: This ID must be stable across realization cycles.
    fn logical_item_id(&self, index: usize) -> Option<LogicalItemId>;

    /// Get the realized widget ID for an item, if it's currently realized.
    fn realized_widget_for_item(&self, index: usize) -> Option<TreeWidgetId>;

    /// Get the range of currently realized items.
    ///
    /// # Authority Contract (SPEC-HAL-134 Phase 4 Tripwire)
    ///
    /// **`realized_range` is AUTHORITATIVE.** It is derived from `visible_range`
    /// via prefetch expansion and represents the single source of truth for
    /// which items are currently realized.
    ///
    /// ## Rules for New Consumers
    ///
    /// **ANY NEW RUNTIME CONSUMER** of this method MUST:
    /// 1. Add a `debug_assert!` validating the range (well-formed, within bounds)
    /// 2. Document the consumption in SPEC-HAL-131B or SPEC-HAL-131C
    /// 3. Update the consumer audit list in the SPEC
    ///
    /// ## Forbidden Behaviors
    ///
    /// Consumers MUST NOT:
    /// - Recompute or re-derive the range
    /// - Clamp, extend, or modify the range
    /// - Apply "corrections" or "compensations"
    /// - Reinterpret the range based on external state
    ///
    /// ## Audit Trigger
    ///
    /// `grep "realized_range()"` is a manual audit trigger.
    /// Any new hit requires consumer review, assertion, and SPEC update.
    fn realized_range(&self) -> std::ops::Range<usize>;

    /// Get the content width for items.
    fn content_width(&self) -> f32;
}

impl ProjectedHitResult {
    /// Returns whether the hit lacks a recorded realized widget ID.
    /// This checks the stored field alone.
    pub fn is_unrealized(&self) -> bool {
        self.realized_widget_id.is_none()
    }
}

// ============================================================================
// SPEC-HAL-131E: Projected Action Routing
// ============================================================================

/// Action types for projected input dispatch.
///
/// These actions operate on logical identity (LogicalItemId), not widget identity.
/// They can be dispatched to either realized widgets or containers for unrealized items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectedAction {
    /// Selection action (click with optional modifiers)
    Select {
        /// Whether Shift modifier was held
        shift:       bool,
        /// Whether Ctrl/Cmd modifier was held
        ctrl_or_cmd: bool,
    },
    /// Focus action (set keyboard focus to this item)
    Focus,
    /// Activation action (double-click, Enter, or primary action)
    Activate,
}

impl ProjectedAction {
    /// Create a Select action from modifiers.
    pub fn select_with_modifiers(modifiers: crate::core::event::Modifiers) -> Self {
        Self::Select {
            shift:       modifiers.shift,
            ctrl_or_cmd: modifiers.ctrl || modifiers.meta,
        }
    }
}

// ============================================================================
// SPEC-HAL-131E: Focus Anchor Hint
// ============================================================================

/// Anchor hint emitted on projected focus changes.
///
/// INV-FOCUS-ANCHOR-1: Anchor hint is logical identity, not realized widget.
/// INV-FOCUS-ANCHOR-2: Anchor hint does NOT trigger realization during input.
/// INV-FOCUS-ANCHOR-3: Anchor hint is consumed on next scroll/layout pass only.
/// INV-FOCUS-ANCHOR-4: Setting anchor does NOT mutate scroll position during input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusAnchorHint {
    /// Logical identity of the focused item (stable across realization).
    pub logical_id:    LogicalItemId,
    /// Logical index in the container.
    pub logical_index: usize,
}

impl FocusAnchorHint {
    pub const fn new(logical_id: LogicalItemId, logical_index: usize) -> Self {
        Self { logical_id, logical_index }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logical_item_id_equality() {
        let id1 = LogicalItemId::new(42);
        let id2 = LogicalItemId::new(42);
        let id3 = LogicalItemId::new(99);

        assert_eq!(id1, id2);
        assert_ne!(id1, id3);
    }

    #[test]
    fn test_projection_hit_test_realized() {
        let mut proj = InputProjection::new();
        proj.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 500.0));
        proj.set_scroll_offset(0.0, 0.0);

        // Add a realized item
        proj.add_entry(InputProjectionEntry {
            logical_id:      LogicalItemId::new(100),
            content_bounds:  RectF::new(0.0, 0.0, 200.0, 50.0),
            realized_widget: Some(TreeWidgetId(10)),
            logical_index:   0,
        });

        let hit = proj.hit_test(100.0, 25.0);
        assert!(hit.is_some());
        let entry = hit.unwrap();
        assert_eq!(entry.logical_id, LogicalItemId::new(100));
        assert!(entry.realized_widget.is_some());
    }

    #[test]
    fn test_projection_hit_test_unrealized() {
        let mut proj = InputProjection::new();
        proj.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 500.0));
        proj.set_scroll_offset(0.0, 100.0); // Scrolled down 100px

        // Add an unrealized item at content Y=150
        proj.add_entry(InputProjectionEntry {
            logical_id:      LogicalItemId::new(3),
            content_bounds:  RectF::new(0.0, 150.0, 200.0, 50.0),
            realized_widget: None, // Unrealized!
            logical_index:   3,
        });

        // Hit at viewport Y=50 -> content Y=150
        let hit = proj.hit_test(100.0, 50.0);
        assert!(hit.is_some());
        let entry = hit.unwrap();
        assert_eq!(entry.logical_id, LogicalItemId::new(3));
        assert!(entry.realized_widget.is_none()); // INV-INPUT-IDENTITY-1: logical ID is stable
    }

    #[test]
    fn test_projection_hit_test_miss() {
        let mut proj = InputProjection::new();
        proj.set_container(TreeWidgetId(1), RectF::new(0.0, 0.0, 200.0, 500.0));

        proj.add_entry(InputProjectionEntry {
            logical_id:      LogicalItemId::new(1),
            content_bounds:  RectF::new(0.0, 0.0, 200.0, 50.0),
            realized_widget: None,
            logical_index:   0,
        });

        // Hit below the item
        let hit = proj.hit_test(100.0, 100.0);
        assert!(hit.is_none());
    }

    #[test]
    fn test_find_by_id() {
        let mut proj = InputProjection::new();

        proj.add_entry(InputProjectionEntry {
            logical_id:      LogicalItemId::new(1),
            content_bounds:  RectF::new(0.0, 0.0, 100.0, 50.0),
            realized_widget: None,
            logical_index:   0,
        });
        proj.add_entry(InputProjectionEntry {
            logical_id:      LogicalItemId::new(2),
            content_bounds:  RectF::new(0.0, 50.0, 100.0, 50.0),
            realized_widget: Some(TreeWidgetId(5)),
            logical_index:   1,
        });

        let found = proj.find_by_id(LogicalItemId::new(2));
        assert!(found.is_some());
        assert_eq!(found.unwrap().logical_index, 1);

        let not_found = proj.find_by_id(LogicalItemId::new(99));
        assert!(not_found.is_none());
    }
}
