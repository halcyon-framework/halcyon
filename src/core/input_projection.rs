// Post-layout preparation publishes logical-item snapshots for read-only input lookups.

use crate::{core::math::RectF, utils::id::TreeWidgetId};

mod uniform;
pub use uniform::{LogicalItemOrder, UniformProjection, UniformProjectionError};
#[cfg(test)]
mod uniform_tests;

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
    // SPEC-HAL-131C INV-INPUT-IDENTITY-1 stores logical identity independently of realization.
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
/// complete logical coverage. Explicit entries can be windowed when a checked
/// immutable uniform order supplies the rest without provider access.
#[derive(Debug, Clone, Default)]
pub struct InputProjection {
    /// The owning container's widget ID, if set.
    pub container_id: Option<TreeWidgetId>,

    /// The stored absolute bounds of the container's viewport.
    pub viewport_bounds: RectF,

    /// The offset added to a viewport-local point to get content coordinates.
    pub scroll_offset: (f32, f32),

    entries: Vec<InputProjectionEntry>,

    uniform:       Option<UniformProjection>,
    logical_count: Option<usize>,

    /// Stored content width and height in logical pixels.
    ///
    /// Hit queries use stored logical bounds. This extent is metadata for callers.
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
    ///
    /// Also discards the complete uniform declaration and declared logical count.
    /// Subsequent logical queries use the now-empty explicit entry set.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.uniform = None;
        self.logical_count = None;
    }

    /// Append the supplied entry as-is, preserving insertion order.
    ///
    /// Discards any uniform declaration and declared logical count before appending.
    /// Later logical lookups use only explicit entries, including this addition.
    pub fn add_entry(&mut self, entry: InputProjectionEntry) {
        self.uniform = None;
        self.logical_count = None;
        self.entries.push(entry);
    }

    /// Borrows explicitly materialized entries in insertion order. A uniform
    /// snapshot stores only its provider's supplied realized range here.
    pub fn entries(&self) -> &[InputProjectionEntry] {
        &self.entries
    }

    /// Returns the number of explicitly materialized entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns whether explicit materialization is empty. A complete uniform
    /// logical order can remain nonempty; use [`Self::logical_item_count`].
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Return the first explicit hit in reverse insertion order for a viewport-local point.
    ///
    /// Adds the stored scroll offset to form a content-space point. This
    /// lookup tests only entry bounds and includes both edges of each axis.
    /// Returns `None` if no entry contains the point.
    pub fn hit_test(&self, local_x: f32, local_y: f32) -> Option<&InputProjectionEntry> {
        // Convert the viewport-local point to content space.
        let content_x = local_x + self.scroll_offset.0;
        let content_y = local_y + self.scroll_offset.1;
        self.hit_test_content(content_x, content_y)
    }

    pub(crate) fn hit_test_content(&self, content_x: f32, content_y: f32) -> Option<&InputProjectionEntry> {
        // Later additions take precedence when bounds overlap.
        // SPEC-HAL-131B INV-INPUT-PROJ-3 derives each hit from this snapshot and point.
        // SPEC-HAL-131C INV-INPUT-PROJECTION-2 reads entries without mutation or realization.
        for entry in self.entries.iter().rev() {
            if entry.content_bounds.contains_point(content_x, content_y) {
                return Some(entry);
            }
        }

        None
    }

    /// Return the first explicitly materialized entry with this logical ID in insertion order, or `None`.
    pub fn find_by_id(&self, id: LogicalItemId) -> Option<&InputProjectionEntry> {
        self.entries.iter().find(|e| e.logical_id == id)
    }

    /// Return the first explicitly materialized entry with this logical index in insertion order, or `None`.
    pub fn find_by_index(&self, index: usize) -> Option<&InputProjectionEntry> {
        self.entries.iter().find(|e| e.logical_index == index)
    }

    pub(crate) fn set_logical_coverage(&mut self, count: usize, uniform: Option<UniformProjection>) {
        debug_assert!(uniform.as_ref().is_none_or(|snapshot| snapshot.order().len() == count));
        self.logical_count = Some(count);
        self.uniform = uniform;
    }

    /// Total declared logical cardinality, independent of materialization.
    /// Manual ordinary projections count their explicitly supplied entries.
    pub fn logical_item_count(&self) -> usize {
        self.logical_count.unwrap_or(self.entries.len())
    }

    /// Resolve an owned entry over complete logical coverage. Ordinary offers
    /// retain the first matching ID in insertion order.
    pub fn logical_entry_by_id(&self, id: LogicalItemId) -> Option<InputProjectionEntry> {
        if let Some(uniform) = &self.uniform {
            return self.logical_entry_by_index(uniform.order().index_of(id)?);
        }

        self.find_by_id(id).cloned()
    }

    /// Resolve a current ordinal without borrowing a provider. An unmaterialized
    /// uniform row has its true identity and geometry, with no widget hint.
    pub fn logical_entry_by_index(&self, index: usize) -> Option<InputProjectionEntry> {
        if let Some(uniform) = &self.uniform {
            let mut entry = uniform.entry(index)?;
            let stored = self
                .entries
                .first()
                .and_then(|first| index.checked_sub(first.logical_index))
                .and_then(|offset| self.entries.get(offset))
                .filter(|stored| stored.logical_index == index && stored.logical_id == entry.logical_id);
            entry.realized_widget = stored.and_then(|stored| stored.realized_widget);

            return Some(entry);
        }

        self.find_by_index(index).cloned()
    }

    /// Last available logical index. Ordinary sparse offers keep their existing
    /// maximum stored index rather than inferring an occupant for a hole.
    pub fn last_logical_index(&self) -> Option<usize> {
        if let Some(uniform) = &self.uniform {
            return uniform.order().len().checked_sub(1);
        }

        self.entries.iter().map(|entry| entry.logical_index).max()
    }

    /// Complete read-only hit using a viewport-local point and the stored scroll.
    /// Both edges are inclusive; later matching rows retain precedence.
    pub fn logical_hit_test(&self, local_x: f32, local_y: f32) -> Option<InputProjectionEntry> {
        self.logical_hit_test_content(local_x + self.scroll_offset.0, local_y + self.scroll_offset.1)
    }

    pub(crate) fn logical_hit_test_content(&self, x: f32, y: f32) -> Option<InputProjectionEntry> {
        if let Some(uniform) = &self.uniform {
            return self.logical_entry_by_index(uniform.hit_index(x, y)?);
        }

        self.hit_test_content(x, y).cloned()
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
    ///
    /// The tree returns the hint only for a currently attached mount that was
    /// present when the snapshot was installed.
    pub realized_widget_id: Option<TreeWidgetId>,

    /// The container widget ID recorded by the projection. If the projection
    /// omits it, the tree query uses the ordinary hit widget ID.
    pub container_id: TreeWidgetId,

    /// The hit point relative to the logical item's origin.
    ///
    /// The tree maps the host point using the node's stored paint origin and
    /// current visual scroll for engine snapshots or the supplied offset for
    /// explicit snapshots, then subtracts the matched item's content-space origin.
    pub local_pos: (f32, f32),

    /// The item's recorded bounds in content space, before the scroll transform.
    pub item_bounds: RectF,
}

/// Supplies logical item geometry and identity for input projection snapshots.
///
/// A widget exposes its provider through
/// [`Widget::as_input_projection_provider`](crate::core::widget::Widget::as_input_projection_provider).
/// The post-layout population step reads it to prepare snapshots. Input and
/// projected keyboard continuation use only those owned frozen snapshots.
///
/// Input uses read-only lookups. Snapshot updates and realization stay with
/// the layout path.
pub trait InputProjectionProvider {
    /// Returns the total number of logical items, including unrealized items.
    fn logical_item_count(&self) -> usize;

    /// Offer complete checked uniform geometry over an immutable shared order.
    /// The default preserves ordinary full population. The offer must describe
    /// exactly [`Self::logical_item_count`] subjects; no provider is kept in input.
    fn uniform_projection(&self) -> Option<UniformProjection> {
        None
    }

    /// Returns the content-space bounds at a zero-based logical index.
    ///
    /// Returns `None` if bounds are unavailable or the index is out of range.
    fn logical_item_bounds(&self, index: usize) -> Option<RectF>;

    /// Returns the logical ID at a zero-based index, if available.
    ///
    /// Keep the ID stable across realization changes.
    fn logical_item_id(&self, index: usize) -> Option<LogicalItemId>;

    /// Returns the realized widget ID at a zero-based index, if exposed.
    ///
    /// Snapshot population queries only inside [`Self::realized_range`].
    /// Even an index in that range can return `None`.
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

    /// Returns the content width in logical pixels for the snapshot extent.
    fn content_width(&self) -> f32;
}

impl ProjectedHitResult {
    /// Returns whether the hit lacks a recorded realized widget ID.
    /// This checks the stored field alone.
    pub fn is_unrealized(&self) -> bool {
        self.realized_widget_id.is_none()
    }
}

/// Intent for a logical item identified by a separate [`ProjectedHitResult`].
///
/// [`EventRouter::dispatch_projected_input`](crate::core::event_router::EventRouter::dispatch_projected_input)
/// applies its dispatch checks to the supplied hit and routes the action.
/// Keyboard focus and capture remain routing decisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectedAction {
    /// Requests logical-item selection through the container, including for
    /// an item with a realized widget.
    Select {
        /// Whether the Shift selection modifier is set.
        shift: bool,

        /// Whether the Control or Meta selection modifier is set.
        ctrl_or_cmd: bool,
    },

    /// Requests logical-item focus through the container, including for an
    /// item with a realized widget.
    Focus,

    /// Requests activation of the logical item. The router can call a
    /// participating realized widget that accepts keyboard activation.
    /// The container fallback covers unrealized items when the dispatch
    /// checks permit that path.
    Activate,
}

impl ProjectedAction {
    /// Creates a [`Self::Select`] action by copying `shift` and setting
    /// `ctrl_or_cmd` when `ctrl` or `meta` is set. Ignores `alt`.
    pub fn select_with_modifiers(modifiers: crate::core::event::Modifiers) -> Self {
        Self::Select {
            shift:       modifiers.shift,
            ctrl_or_cmd: modifiers.ctrl || modifiers.meta,
        }
    }
}

/// Records a logical item for possible later scroll or layout work.
///
/// Creating the hint only stores data. Any resulting scroll adjustment or
/// realization belongs to a later scroll or layout pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusAnchorHint {
    /// The item's stable logical ID.
    pub logical_id: LogicalItemId,

    /// The item's logical index in the container.
    pub logical_index: usize,
}

impl FocusAnchorHint {
    /// Stores the supplied logical ID and index in a hint.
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
