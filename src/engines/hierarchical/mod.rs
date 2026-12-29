//! Hierarchical row projection with shared column geometry and viewport windowing.
//!
//! [`HierarchicalTabularSubstrate`] coordinates stored tree metadata, expansion,
//! row-height queries, column resolution and numeric scroll/window state.
//! Consumers supply coherent [`NodeMeta`] input and coordinate lawful layout,
//! selection and retained-widget work. The substrate owns no widgets or input.
//!
//! [`SharedHts`] is an existing shared handle, while standalone construction is
//! also available. Queries that publish visible rows update projection/window
//! caches and return owned rows; cached selection-index queries do not refresh
//! that projection implicitly.

pub(crate) mod topology;
pub(crate) mod virtualization;

use crate::{
    core::ordered_selection::OrderedIndex,
    engines::{
        column_geometry::{ColumnGeometryEngine, GeometryView},
        row_topology::TopologyEngine,
        virtualization::VirtualizationStrategy,
    },
    model::tabular::{
        column::{self, Column, ColumnId, ColumnModel, ColumnScrollDomain},
        row_expansion::{ExpandedHeightPolicy, ExpansionPolicy, RowExpansion},
        row_heights::RowHeights,
    },
};

pub use topology::NodeMeta;

use topology::HierarchicalRowTopology;
use virtualization::HierarchicalBlockVirtualization;

/// Owned row metadata copied from the current hierarchical projection.
///
/// Stable identity differs from `row_index`, the physical source index used for
/// height and topology lookup. Labels are cloned into the result; raw construction
/// does not validate the supplied metadata.
#[derive(Debug, Clone)]
pub struct VisibleRow {
    /// Caller-assigned identity of the projected node.
    pub node_id:      u64,
    /// Physical source-row index, not its position in projected or viewport order.
    pub row_index:    usize,
    /// Stored tree depth copied from the caller's metadata.
    pub depth:        u32,
    /// Copied tree-expansion flag; children can still lie outside the viewport.
    pub expanded:     bool,
    /// Stored child-presence flag supplied by the caller.
    pub has_children: bool,
    /// Cached continuation-lane mask; parent depths above `63` share bit `63`.
    pub guide_mask:   u64,
    /// Cached flag set when the node has children and is expanded.
    pub stem_down:    bool,
    /// Owned copy of the node's display label.
    pub label:        String,
}

/// Owned viewport rows and the virtualization engine's first-row coordinates.
///
/// Use the published `first_y` and `first_sorted` together with the rows instead
/// of reconstructing them through narrower scroll arithmetic. An empty row vector
/// does not imply zero coordinates: scrolling beyond a nonempty projection can
/// return its end index and total-height offset.
#[derive(Debug, Clone)]
pub struct VisibleWindow {
    /// Owned rows selected from the current projected order for this numeric window.
    pub rows:         Vec<VisibleRow>,
    /// Engine-computed first content-space Y in `f64`; can be nonzero even when `rows` is empty.
    pub first_y:      f64,
    /// Engine-computed first projected index; can equal the full projected count for an empty end window.
    pub first_sorted: usize,
}

/// Composition of hierarchical topology, row heights, column geometry and windowing.
///
/// Owns the configured models, cached projected order, numeric scroll/viewport
/// values, evaluation epoch and a broad mutation counter. Tree expansion controls
/// descendant visibility; detail-expansion membership is a separate model.
///
/// Callers supply coherent metadata, raw dimensions and legal mutation timing.
/// Visible-row queries explicitly refresh projection/window caches. Column
/// resolution is separate; no method mounts widgets, grants input or schedules
/// tree invalidation automatically.
pub struct HierarchicalTabularSubstrate {
    // Composed resolution, tree-projection and numeric-window caches.
    geometry:       ColumnGeometryEngine,
    topology:       HierarchicalRowTopology,
    virtualization: HierarchicalBlockVirtualization,

    // Configuration is stored here; explicit mutators invalidate column geometry.
    column_model: ColumnModel,

    // Height data survives tree replacement; count agreement is checked explicitly.
    row_heights:         RowHeights,
    row_height_explicit: bool,

    // Raw scroll remains f64; the caller supplies the f32 viewport height.
    // SPEC-PM-017 INV-PM-017-1 keeps the authoritative content offset in f64.
    scroll_y:        f64,
    viewport_height: f32,

    // Geometry epochs and the broad mutation revision advance through different paths.
    evaluation_epoch: u64,
    revision_counter: u64,

    // A lazy instance marker distinguishes replacement substrates in fixed-window reuse.
    fixed_window_source: Option<std::sync::Arc<()>>,

    // Detail-expansion membership/policies are distinct from tree-child expansion.
    row_expansion: RowExpansion,
}

// Instance-bound fixed-window reuse stamp; this is not a presentation or frame-eligibility certificate.
pub(crate) struct FixedWindowStamp {
    source:           std::sync::Arc<()>,
    revision:         u64,
    geometry_epoch:   u64,
    topology_version: u64,
}

/// Shared `Rc<RefCell<HierarchicalTabularSubstrate>>` identity used by existing consumers.
///
/// Clones refer to the same substrate. Callers obey ordinary `RefCell` borrow
/// lifetimes and their owning phase rules; the handle adds no observation or
/// automatic freshness. [`HierarchicalTabularSubstrate::new`] also returns a
/// standalone value.
pub type SharedHts = std::rc::Rc<std::cell::RefCell<HierarchicalTabularSubstrate>>;

/// Records which constructor supplied a consumer's substrate.
///
/// This tag describes construction choice; it does not restrict handle cloning,
/// prove exclusive ownership or install lifecycle/observation checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HtsOwnership {
    /// The consuming widget created its substrate during construction.
    Internal,
    /// A caller or composer supplied the substrate.
    External,
}

impl HierarchicalTabularSubstrate {
    /// Creates standalone empty topology and columns with uniform row height `24.0`.
    ///
    /// Scroll and viewport start at zero, as do the evaluation and broad revision
    /// counters. The topology base-order epoch starts at one. Detail expansion uses
    /// its disabled/default-height configuration; the fixed-window marker is absent.
    pub fn new() -> Self {
        Self {
            geometry:            ColumnGeometryEngine::new(),
            topology:            HierarchicalRowTopology::new(),
            virtualization:      HierarchicalBlockVirtualization::new(),
            column_model:        ColumnModel::new(),
            row_heights:         RowHeights::with_fixed_height(24.0),
            row_height_explicit: false,
            scroll_y:            0.0,
            viewport_height:     0.0,
            evaluation_epoch:    0,
            revision_counter:    0,
            fixed_window_source: None,
            row_expansion:       RowExpansion::default(),
        }
    }

    /// Replaces physical tree metadata and initially expands nodes marked as parents.
    ///
    /// Callers supply unique IDs, strict preorder with contiguous subtrees, and
    /// consistent parent/depth/child facts. Row heights remain separately stored.
    /// After replacement, checks row-count agreement and increments the broad revision.
    ///
    /// # Panics
    ///
    /// Debug checks reject duplicate IDs and invalid parent/depth/root relationships;
    /// they are not a complete contiguity validator. In every build, a nonempty tree
    /// requires matching row-height count unless fixed-height mode has count zero.
    /// Some replacement effects precede failure; no rollback is promised.
    pub fn set_tree_data(&mut self, nodes: Vec<NodeMeta>) {
        self.topology.set_tree_data(nodes);
        self.enforce_row_count_invariant();
        self.revision_counter += 1;
    }

    /// Replaces the raw height oracle, checks count agreement and increments the broad revision.
    ///
    /// # Panics
    ///
    /// For a nonempty tree, requires matching row-height count except that fixed-height
    /// mode may have count zero. An empty topology imposes no count restriction.
    /// The oracle is replaced before this check; failure does not roll it back.
    pub fn set_row_heights(&mut self, row_heights: RowHeights) {
        self.row_height_explicit = true;
        self.row_heights = row_heights;
        self.enforce_row_count_invariant();
        self.revision_counter += 1;
    }

    /// Replaces the column model, invalidates geometry and increments the broad revision.
    ///
    /// Configuration is stored without immediate geometry validation or tree scheduling.
    pub fn set_columns(&mut self, model: ColumnModel) {
        self.column_model = model;
        self.geometry.invalidate();
        self.revision_counter += 1;
    }

    /// Updates an existing column's preferred width using its current bounds.
    ///
    /// Applies `width.max(min_width.max(MIN_COL_WIDTH)).min(max_width)`. A missing
    /// ID is unchanged. For an existing ID, even an equal resulting width invalidates
    /// geometry and increments the broad revision. This path does not check the
    /// user-resize permission flag.
    pub fn set_column_width(&mut self, id: ColumnId, width: f32) {
        let Some(col) = self.column_model.get(id) else {
            return;
        };

        let floor = col.min_width.max(column::MIN_COL_WIDTH);
        let new_width = width.max(floor).min(col.max_width);

        if self.column_model.set_preferred_width(id, new_width) {
            self.geometry.invalidate();
            self.revision_counter += 1;
        }
    }

    /// Stores a column's raw optional elastic weight through the model.
    ///
    /// An unequal value invalidates geometry and increments the broad revision.
    /// This setter does not enforce elastic/domain compatibility; resolution later
    /// rejects visible pinned elastics and multiple visible scrollable elastics.
    pub fn set_column_flex(&mut self, id: ColumnId, flex: Option<f32>) {
        if self.column_model.set_flex(id, flex) {
            self.geometry.invalidate();
            self.revision_counter += 1;
        }
    }

    /// Stores a column's optional measured elastic floor through the model.
    ///
    /// An unequal value invalidates geometry and increments the broad revision.
    /// `None` clears the floor. Geometry resolution retains its actual preferred,
    /// positive-flex and bound rules; this setter does not perform measurement.
    pub fn set_column_content_width(&mut self, id: ColumnId, width: Option<f32>) {
        if self.column_model.set_content_width(id, width) {
            self.geometry.invalidate();
            self.revision_counter += 1;
        }
    }

    /// Commits a resizable target's width through the column model.
    ///
    /// Returns `None` for a missing or nonresizable target. When geometry is current,
    /// first snapshots and freezes other elastic columns at their header-slot widths.
    /// Then commits the target and returns its stored preferred width, even if unchanged.
    ///
    /// Any sibling freeze or target change invalidates geometry and increments the
    /// broad revision once. Input admission, layout and frame scheduling remain external.
    pub fn commit_user_resize(&mut self, id: ColumnId, proposed_width: f32) -> Option<f32> {
        if !self.column_model.get(id).is_some_and(|column| column.resizable) {
            return None;
        }

        let froze_elastic = self.freeze_elastic_widths_for_resize(id);
        let resized = self.column_model.commit_user_resize(id, proposed_width);
        let applied_width = self.column_model.get(id).map(|column| column.preferred_width);

        if froze_elastic || resized {
            self.geometry.invalidate();
            self.revision_counter += 1;
        }

        applied_width
    }

    // Freeze other elastic widths only from geometry already resolved for this epoch.
    fn freeze_elastic_widths_for_resize(&mut self, target_column_id: ColumnId) -> bool {
        if !self.geometry.is_resolved_for_epoch(self.evaluation_epoch) {
            return false;
        }

        let widths = self
            .geometry
            .header_slots(self.evaluation_epoch)
            .filter_map(|slot| {
                if slot.column_id == target_column_id {
                    return None;
                }

                self.column_model
                    .get(slot.column_id)
                    .and_then(|column| column.flex.is_some().then_some((slot.column_id, slot.width)))
            })
            .collect::<Vec<_>>();

        self.column_model.freeze_elastic_widths(widths)
    }

    /// Appends the supplied column, invalidates geometry and increments the broad revision.
    ///
    /// Returns the column's supplied ID; caller identity/configuration obligations remain.
    /// Geometry is resolved later through the existing layout path.
    ///
    /// Keep the returned ID to look up the column through [`Self::column_model`].
    ///
    /// ```
    /// use halcyon::engines::hierarchical::HierarchicalTabularSubstrate;
    /// use halcyon::model::tabular::column::Column;
    ///
    /// let mut table = HierarchicalTabularSubstrate::new();
    /// let column = Column::new(120.0).with_flex(1.0);
    /// let id = column.id;
    /// let before = table.revision();
    ///
    /// assert_eq!(table.add_column(column), id);
    /// assert_eq!(table.column_model().get(id).and_then(|column| column.flex), Some(1.0));
    /// assert_eq!(table.revision(), before + 1);
    /// ```
    pub fn add_column(&mut self, column: Column) -> ColumnId {
        let id = column.id;

        // SPEC-HAL-165 INVARIANT-3 adds the column through the substrate's model.
        self.column_model.push(column);
        self.geometry.invalidate();
        self.revision_counter += 1;

        id
    }

    /// Changes a column's visibility through the model.
    ///
    /// Returns `true`, invalidates geometry and increments the broad revision on a
    /// changed flag; missing/equal values return `false`.
    pub fn set_column_visible(&mut self, id: ColumnId, visible: bool) -> bool {
        if self.column_model.set_visible(id, visible) {
            self.geometry.invalidate();
            self.revision_counter += 1;
            true
        } else {
            false
        }
    }

    /// Toggles an existing column through [`set_column_visible`](Self::set_column_visible).
    ///
    /// A missing ID returns `false`; an existing column follows that mutator's effects.
    pub fn toggle_column_visible(&mut self, id: ColumnId) -> bool {
        let Some(current) = self.column_model.get(id).map(|c| c.visible) else {
            return false;
        };

        self.set_column_visible(id, !current)
    }

    /// Returns the stored visibility of the first matching ID, or `false` when absent.
    pub fn is_column_visible(&self, id: ColumnId) -> bool {
        self.column_model.get(id).map(|c| c.visible).unwrap_or(false)
    }

    /// Changes a column's domain through the model.
    ///
    /// On change, retains the model's flex-clearing rule, invalidates geometry and
    /// increments the broad revision. Missing/equal values return `false`.
    pub fn set_column_scroll_domain(&mut self, id: ColumnId, domain: ColumnScrollDomain) -> bool {
        if self.column_model.set_scroll_domain(id, domain) {
            self.geometry.invalidate();
            self.revision_counter += 1;
            true
        } else {
            false
        }
    }

    /// Applies a complete column-ID permutation through the model.
    ///
    /// An accepted change invalidates geometry and increments the broad revision.
    /// Locked displacement or an unchanged order returns `false`.
    ///
    /// # Panics
    ///
    /// Malformed length, duplicate IDs and unknown IDs retain the model's debug panic
    /// checks; those refusal branches return `false` in release builds.
    pub fn reorder_columns(&mut self, new_order: &[ColumnId]) -> bool {
        if self.column_model.reorder(new_order) {
            self.geometry.invalidate();
            self.revision_counter += 1;
            true
        } else {
            false
        }
    }

    /// Stores a raw uniform height and unconditionally increments the broad revision.
    ///
    /// The height oracle clears variable data while retaining its row count.
    pub fn set_row_height(&mut self, height: f32) {
        self.row_height_explicit = true;
        self.row_heights.set_fixed_height(height);
        self.revision_counter += 1;
    }

    // The local widget owner may resolve an inherited height until a caller
    // supplies either uniform or per-row heights, including an equal value.
    pub(crate) fn resolve_inherited_row_height(&mut self, height: f32) {
        if !self.row_height_explicit && self.row_heights.fixed_height() != Some(height) {
            self.row_heights.set_fixed_height(height);
            self.revision_counter += 1;
        }
    }

    /// Expands a parent at its physical source index and unconditionally increments the broad revision.
    ///
    /// An invalid index or leaf is a topology no-op; the outer revision still advances.
    pub fn expand(&mut self, row_index: usize) {
        self.topology.expand(row_index);
        self.revision_counter += 1;
    }

    /// Collapses a parent at its physical source index and unconditionally increments the broad revision.
    ///
    /// An invalid index or leaf is a topology no-op; the outer revision still advances.
    pub fn collapse(&mut self, row_index: usize) {
        self.topology.collapse(row_index);
        self.revision_counter += 1;
    }

    /// Toggles a parent's expansion at its physical source index and increments the broad revision.
    ///
    /// Invalid indices and leaves leave topology unchanged but still advance this counter.
    pub fn toggle(&mut self, row_index: usize) {
        self.topology.toggle(row_index);
        self.revision_counter += 1;
    }

    /// Resolves a stable ID to its physical index and requests expansion.
    ///
    /// A found ID increments the broad revision even for a leaf or unchanged state.
    /// A missing ID is a no-op.
    pub fn expand_by_id(&mut self, node_id: u64) {
        if let Some(index) = self.topology.index_for_id(node_id) {
            self.topology.expand(index);
            self.revision_counter += 1;
        }
    }

    /// Resolves a stable ID to its physical index and requests collapse.
    ///
    /// A found ID increments the broad revision even for a leaf or unchanged state.
    /// A missing ID is a no-op.
    pub fn collapse_by_id(&mut self, node_id: u64) {
        if let Some(index) = self.topology.index_for_id(node_id) {
            self.topology.collapse(index);
            self.revision_counter += 1;
        }
    }

    /// Resolves a stable ID to its physical index and requests a toggle.
    ///
    /// A found ID increments the broad revision even for a leaf; a missing ID is a no-op.
    pub fn toggle_by_id(&mut self, node_id: u64) {
        // SPEC-HAL-259 INV-HTS-004 (draft) updates topology and revision without a column pass.
        if let Some(index) = self.topology.index_for_id(node_id) {
            self.topology.toggle(index);
            self.revision_counter += 1;
        }
    }

    /// Expands a node and its contiguous descendants from a physical source index.
    ///
    /// The broad revision advances only when the topology reports an actual change.
    pub fn expand_subtree(&mut self, row_index: usize) {
        if self.topology.expand_subtree(row_index) {
            self.revision_counter += 1;
        }
    }

    /// Collapses contiguous descendants and their root from a physical source index.
    ///
    /// The broad revision advances only when the topology reports an actual change.
    pub fn collapse_subtree(&mut self, row_index: usize) {
        if self.topology.collapse_subtree(row_index) {
            self.revision_counter += 1;
        }
    }

    /// Expands a stable-ID subtree and returns whether topology changed.
    ///
    /// A missing ID or unchanged subtree returns `false`. The broad revision advances
    /// only on a reported change.
    pub fn expand_subtree_by_id(&mut self, node_id: u64) -> bool {
        if let Some(index) = self.topology.index_for_id(node_id) {
            if self.topology.expand_subtree(index) {
                self.revision_counter += 1;
                return true;
            }
        }

        false
    }

    /// Collapses a stable-ID subtree and returns whether topology changed.
    ///
    /// A missing ID or unchanged subtree returns `false`. The broad revision advances
    /// only on a reported change.
    pub fn collapse_subtree_by_id(&mut self, node_id: u64) -> bool {
        if let Some(index) = self.topology.index_for_id(node_id) {
            if self.topology.collapse_subtree(index) {
                self.revision_counter += 1;
                return true;
            }
        }

        false
    }

    /// Stores the raw `f64` scroll offset and increments the broad revision, even if equal.
    ///
    /// No finite-value validation, clamping, topology rebuild or geometry resolution runs here.
    // SPEC-HAL-259 INV-HTS-005 (draft) leaves topology and column geometry alone when scroll changes.
    pub fn scroll_to(&mut self, offset: f64) {
        self.scroll_y = offset;
        self.revision_counter += 1;
    }

    pub(crate) fn fixed_window_stamp(&mut self) -> Option<FixedWindowStamp> {
        let height = self.row_heights.fixed_height()?;
        if !height.is_finite() || height <= 0.0 || self.topology.is_topology_dirty() {
            return None;
        }

        Some(FixedWindowStamp {
            source:           self.fixed_window_source.get_or_insert_with(|| std::sync::Arc::new(())).clone(),
            revision:         self.revision_counter,
            geometry_epoch:   self.evaluation_epoch,
            topology_version: self.topology.topology_version(),
        })
    }

    // Reuse a realization only when instance, revision, epochs and the newly computed numeric range agree.
    pub(crate) fn scroll_within_fixed_window(&mut self, offset: f64, realized: std::ops::Range<usize>, stamp: &mut FixedWindowStamp) -> bool {
        if stamp.revision != self.revision_counter
            || stamp.geometry_epoch != self.evaluation_epoch
            || stamp.topology_version != self.topology.topology_version()
            || self.topology.is_topology_dirty()
            || !self
                .fixed_window_source
                .as_ref()
                .is_some_and(|source| std::sync::Arc::ptr_eq(source, &stamp.source))
        {
            return false;
        }

        let (first, last, _) = self.virtualization.compute_visible_range(
            offset,
            offset + self.viewport_height as f64,
            &self.row_heights,
            self.topology.sorted_indices(),
            self.topology.topology_version(),
        );

        if (first..last) != realized {
            return false;
        }

        self.scroll_to(offset);
        stamp.revision = self.revision_counter;

        true
    }

    /// Copies the stored raw viewport height.
    pub fn viewport_height(&self) -> f32 {
        self.viewport_height
    }

    /// Stores the raw viewport height and increments the broad revision, even if equal.
    ///
    /// The caller explicitly performs subsequent windowing/layout work.
    pub fn set_viewport_height(&mut self, height: f32) {
        self.viewport_height = height;
        self.revision_counter += 1;
    }

    /// Refreshes tree projection, computes one numeric window and clones its visible rows.
    ///
    /// Uses current node count and the existing no-sort callback, then the stored
    /// `f64` scroll and widened viewport height. Returned coordinates come directly
    /// from virtualization and can remain nonzero for an empty end window.
    /// Row labels and metadata are owned copies; this is not an allocation-free query.
    ///
    /// # Panics
    ///
    /// Retains the all-build row-count invariant and existing indexing/allocation
    /// requirements for the caller's raw metadata and height/window values.
    pub fn visible_window(&mut self) -> VisibleWindow {
        self.enforce_row_count_invariant();

        // Phase 1: Ensure topology is current.
        // row_count is node_count; HTS forbids RowHeights/tree divergence by invariant.
        let row_count = self.topology.node_count();
        let no_sort = |_: &mut [usize]| {};
        self.topology.ensure_sorted_order(row_count, None, false, &no_sort);

        // Phase 2: Compute visible range via virtualization.
        let sorted = self.topology.sorted_indices();
        let stamp = self.topology.topology_version();
        let viewport_bottom = self.scroll_y + self.viewport_height as f64;
        let (first, last, y_offset) = self
            .virtualization
            .compute_visible_range(self.scroll_y, viewport_bottom, &self.row_heights, sorted, stamp);

        // Phase 3: Build visible row entries.
        let mut rows = Vec::with_capacity(last - first);
        for i in first..last {
            let row_index = sorted[i];
            rows.push(VisibleRow {
                node_id: self.topology.node_id(row_index),
                row_index,
                depth: self.topology.depth(row_index),
                expanded: self.topology.is_expanded(row_index),
                has_children: self.topology.has_children(row_index),
                guide_mask: self.topology.guide_mask(row_index),
                stem_down: self.topology.stem_down(row_index),
                label: self.topology.label(row_index).to_owned(),
            });
        }

        VisibleWindow {
            rows,
            first_y: y_offset,
            first_sorted: first,
        }
    }

    /// Returns the owned row vector from [`visible_window`](Self::visible_window).
    ///
    /// It performs the same projection/window work and retains that method's preconditions.
    pub fn visible_rows(&mut self) -> Vec<VisibleRow> {
        self.visible_window().rows
    }

    /// Returns owned window rows, full projected count and first projected index.
    ///
    /// Refreshes topology once and obtains the total before viewport windowing.
    /// The total is the complete current projection, not the physical dataset count
    /// or number of rows in this viewport. Labels and metadata are cloned.
    ///
    /// # Panics
    ///
    /// Retains the same row-count and raw-data preconditions as
    /// [`visible_window`](Self::visible_window).
    pub fn visible_rows_with_total(&mut self) -> (Vec<VisibleRow>, usize, usize) {
        self.enforce_row_count_invariant();

        // Phase 1: Ensure topology is current (SINGLE evaluation).
        let row_count = self.topology.node_count();
        let no_sort = |_: &mut [usize]| {};
        self.topology.ensure_sorted_order(row_count, None, false, &no_sort);

        // Read total BEFORE windowing.
        let sorted = self.topology.sorted_indices();
        // SPEC-HAL-259 INV-HTS-002 (draft) derives the window from current projected order, row metrics and scroll.
        let total_sorted_count = sorted.len();

        // SPEC-HAL-259 INV-HTS-001 (draft) passes topology and row metrics to the window engine through the substrate.
        // Phase 2: Compute visible range via virtualization.
        let stamp = self.topology.topology_version();
        let viewport_bottom = self.scroll_y + self.viewport_height as f64;
        let (first, last, _y_offset) = self
            .virtualization
            .compute_visible_range(self.scroll_y, viewport_bottom, &self.row_heights, sorted, stamp);

        // Phase 3: Build visible row entries.
        let mut result = Vec::with_capacity(last - first);
        for i in first..last {
            let row_index = sorted[i];
            result.push(VisibleRow {
                node_id: self.topology.node_id(row_index),
                row_index,
                depth: self.topology.depth(row_index),
                expanded: self.topology.is_expanded(row_index),
                has_children: self.topology.has_children(row_index),
                guide_mask: self.topology.guide_mask(row_index),
                stem_down: self.topology.stem_down(row_index),
                label: self.topology.label(row_index).to_owned(),
            });
        }

        (result, total_sorted_count, first)
    }

    /// Advances the evaluation epoch and resolves or restamps column geometry.
    ///
    /// Recomputes when unresolved, the model version differs or raw available width
    /// differs; otherwise stamps the existing geometry. The current geometry owner
    /// does not include scale in that change gate. This call leaves the broad
    /// mutation revision unchanged.
    ///
    /// # Panics
    ///
    /// Retains geometry-owner configuration/evaluation checks, including visible
    /// pinned elastic columns and multiple visible scrollable elastics.
    pub fn resolve_geometry(&mut self, available_width: f32, scale_factor: f32) {
        self.evaluation_epoch += 1;

        if self.geometry.needs_resolve(&self.column_model, available_width, scale_factor) {
            self.geometry.resolve(&self.column_model, available_width, self.evaluation_epoch, scale_factor);
        } else {
            self.geometry.stamp_epoch(self.evaluation_epoch);
        }
    }

    /// Borrows current column geometry through its resolved/epoch guard.
    ///
    /// # Panics
    ///
    /// Panics before resolution or after invalidation. The shared geometry guard
    /// also checks epoch equality with debug assertions enabled.
    pub fn column_layout(&self) -> GeometryView<'_> {
        // SPEC-HAL-165 INVARIANT-5 uses a resolved geometry view for readers.
        GeometryView::new(&self.geometry, self.evaluation_epoch)
    }

    /// Returns a geometry view only when the resolved flag and current epoch agree.
    ///
    /// Returns `None` after invalidation until resolution; this gate does not resolve,
    /// stamp or refresh geometry.
    pub fn try_column_layout(&self) -> Option<GeometryView<'_>> {
        if self.geometry.is_resolved_for_epoch(self.evaluation_epoch) {
            Some(GeometryView::new(&self.geometry, self.evaluation_epoch))
        } else {
            None
        }
    }

    /// Copies the stored raw `f64` scroll offset.
    pub fn scroll_offset(&self) -> f64 {
        self.scroll_y
    }

    /// Returns the fixed height, or `24.0` as the existing variable-mode fallback.
    ///
    /// This is not a per-row variable-height lookup.
    pub fn row_height(&self) -> f32 {
        self.row_heights.fixed_height().unwrap_or(24.0)
    }

    /// Copies the broad mutation counter.
    ///
    /// Individual mutators define its increments; mutable detail-expansion access and
    /// policy setters can change state without advancing it. It is not content
    /// identity, a checked forever-monotonic token or an observer.
    pub fn revision(&self) -> u64 {
        self.revision_counter
    }

    /// Publishes one explicit base-order replacement by advancing base and broad revisions.
    ///
    /// Resets the sorted-order epoch marker; later projection ensure performs the
    /// required rebuild. It does not replace node metadata or reload provider rows.
    pub fn replace_base_order_revision(&mut self) {
        self.topology.increment_base_epoch();
        self.revision_counter += 1;
    }

    /// Copies the explicit base-order publication epoch.
    ///
    /// Tree metadata/expansion changes use their existing dirty paths instead of
    /// implicitly advancing this epoch.
    pub fn base_row_order_epoch(&self) -> u64 {
        self.topology.base_row_order_epoch()
    }

    /// Borrows detail-expansion state, separately from tree child visibility.
    ///
    /// The model stores membership and policies; this accessor mounts no detail widgets.
    pub fn expansion(&self) -> &RowExpansion {
        &self.row_expansion
    }

    /// Borrows detail-expansion state mutably.
    ///
    /// The caller coordinates legal intents, child/layout work and invalidation.
    /// Mutations through this borrow do not automatically advance the HTS broad revision.
    pub fn expansion_mut(&mut self) -> &mut RowExpansion {
        &mut self.row_expansion
    }

    /// Replaces the detail-expansion policy without reconciling membership.
    ///
    /// Neither this setter nor its model delegate advances the HTS broad revision.
    pub fn set_expansion_policy(&mut self, policy: ExpansionPolicy) {
        self.row_expansion.set_policy(policy);
    }

    /// Stores the raw detail-height policy without measuring or mounting a child.
    ///
    /// This setter does not advance the HTS broad revision or reconcile membership.
    pub fn set_expanded_height_policy(&mut self, policy: ExpandedHeightPolicy) {
        self.row_expansion.set_height_policy(policy);
    }

    // INVARIANT-HTS-ROW-COUNT: an empty tree imposes no count restriction.
    // A fixed-height oracle with count zero derives count from topology.
    // Every other nonempty-tree case requires exact physical row-count agreement.
    // These checks do not roll back an earlier model replacement.
    fn enforce_row_count_invariant(&self) {
        let node_count = self.topology.node_count();
        if node_count == 0 {
            return;
        }

        let row_len = self.row_heights.len();
        let has_fixed = self.row_heights.fixed_height().is_some();

        if row_len == 0 && has_fixed {
            return;
        }

        if row_len != node_count {
            Self::row_count_invariant_fail(node_count, row_len, has_fixed);
        }
    }

    #[cold]
    #[inline(never)]
    fn row_count_invariant_fail(node_count: usize, row_len: usize, has_fixed_height: bool) -> ! {
        panic!("INVARIANT-HTS-ROW-COUNT: node_count={}, row_heights.len()={}, fixed_height={}", node_count, row_len, has_fixed_height);
    }

    // Borrow topology for the existing crate-private owner paths.
    pub(crate) fn topology(&self) -> &HierarchicalRowTopology {
        &self.topology
    }

    // Mutate topology through the existing crate-private ownership boundary.
    #[allow(dead_code, reason = "Retained internal topology-owner access")]
    pub(crate) fn topology_mut(&mut self) -> &mut HierarchicalRowTopology {
        &mut self.topology
    }

    // Borrow geometry without introducing another resolver.
    #[allow(dead_code, reason = "Retained immutable geometry-owner query")]
    pub(crate) fn geometry(&self) -> &ColumnGeometryEngine {
        &self.geometry
    }

    /// Borrows configured column metadata for inspection or measurement planning.
    ///
    /// The borrow does not resolve geometry; explicit HTS mutators retain their own
    /// version/invalidation rules.
    pub fn column_model(&self) -> &ColumnModel {
        &self.column_model
    }
}

impl Default for HierarchicalTabularSubstrate {
    /// Creates the same standalone default configuration as [`new`](Self::new).
    fn default() -> Self {
        Self::new()
    }
}

// Selection queries read the cached full projected order without ensuring it.
impl OrderedIndex<u64> for HierarchicalTabularSubstrate {
    /// Returns the cached full projected-order length without refreshing topology.
    ///
    /// The selection owner must ensure the projection is current before using this oracle.
    fn len(&self) -> usize {
        self.topology.sorted_indices().len()
    }

    /// Copies the stable ID at a cached full projected-order index.
    ///
    /// The caller must ensure projection is current before using this oracle.
    /// This method does not refresh topology or allocate.
    ///
    /// # Panics
    ///
    /// Panics when `index` is outside the cached order, or a stale cached physical
    /// index is outside the current node data.
    fn key_at(&self, index: usize) -> u64 {
        let row_index = self.topology.sorted_indices()[index];
        self.topology.node_id(row_index)
    }

    /// Finds a key's physical index through the reverse map, then linearly scans cached projected order.
    ///
    /// Returns `None` when absent from either. Does not refresh topology or allocate.
    fn index_of(&self, key: u64) -> Option<usize> {
        // O(1) HashMap lookup: node_id → physical row_index
        let physical = self.topology.index_for_id(key)?;
        // O(n) linear scan: find sorted position of physical row_index
        self.topology.sorted_indices().iter().position(|&idx| idx == physical)
    }
}
