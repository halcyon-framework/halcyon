// =============================================================================
// RFC-HAL-187/188/189: ListView — Pure TabularSubstrate Consumer
// =============================================================================
//
// This is a SKELETON implementation proving the architecture.
// It demonstrates that a ListView can exist without owning any semantics.
//
// ## Currently Implemented (skeleton)
//
// - RowHost lifecycle: creates RowWidgetState entries during layout for realized rows
// - CellHost lifecycle: creates CellWidgetState entries keyed by (RowId, ColumnId)
// - Invalidation → dirty flag wiring: marks rows/cells with appropriate dirty flags
// - RFC-HAL-189 enforcement: dirty flags drive updates, not recreation
// - Minimal intent forwarding: pointer down triggers SelectRow intent to substrate
// - Paint: alternating row backgrounds to prove projection works
//
// ## NOT Implemented (deferred)
//
// - Actual cell rendering (just backgrounds)
// - Keyboard navigation
// - Full event handling (only pointer down → select)
// - Row widget child management
// =============================================================================

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::column::{Column, ColumnId};
use crate::widgets::tabular_view::data_adapter::{
    AdapterInvalidationResult, ColumnInvalidationScope, DataAdapter, DataSource, Extent,
    PolicyInvalidationScope,
};
use crate::widgets::tabular_view::intents::{SelectionIntent, TabularIntent};
use crate::widgets::tabular_view::row::RowId;

use super::cell_host::{CellHost, CellWidgetState};
use super::row_host::{DirtyOutcome, RowHost, RowWidgetState, UpdatePhase};

// =============================================================================
// ListView Widget
// =============================================================================

/// ListView: Pure consumer over TabularSubstrate.
///
/// This widget is a structural container that:
/// - Owns and configures a TabularSubstrate
/// - Consumes substrate projections for rendering
/// - Manages RowHost lifecycle (creates RowWidgetState entries keyed by RowId)
/// - Manages CellHost lifecycle (creates CellWidgetState entries keyed by (RowId, ColumnId))
/// - Forwards minimal intents to substrate (pointer down → SelectRow)
///
/// It does NOT:
/// - Own row identity, order, selection, focus, navigation, data, or permissions
/// - Store row indices between frames (INV-ROW-INDEX-EPHEMERAL)
/// - Assume contiguous, finite, or in-memory data
/// - Reorder, filter, or cache "visible rows"
/// - Render actual cell content (skeleton: just backgrounds)
/// - Handle keyboard navigation (deferred)
///
/// ## RFC-HAL-189 Enforcement
///
/// - Row/cell widgets are reused by identity and updated via dirty-flagging
/// - Recreation is permitted ONLY when identity dies (BaseOrderReplaced)
/// - Dirty flags (Binding, Policy, Geometry, Presentation) drive all updates
/// - No recreation on scroll, reorder, visibility, value/policy change
pub struct ListView<S: DataSource> {
    /// Widget internal ID.
    id: WidgetInternalId,

    /// Embedded TabularSubstrate (selection/focus/navigation authority).
    substrate: TabularSubstrate,

    /// Data adapter (RFC-HAL-188 integration seam).
    adapter: DataAdapter<S>,

    /// Row host (manages row widget lifecycle).
    /// RefCell for interior mutability in paint() which takes &self.
    ///
    /// RFC-HAL-189: Keyed by RowId, cleared ONLY on identity death.
    row_host: RefCell<RowHost>,

    /// Cell host (manages cell widget lifecycle).
    /// RefCell for interior mutability in paint() which takes &self.
    ///
    /// RFC-HAL-189: Keyed by (RowId, ColumnId), cleared ONLY on identity death.
    cell_host: RefCell<CellHost>,

    /// Layout bounds (cached from last layout).
    layout_bounds: Size,

    /// Viewport height (from constraints).
    viewport_height: f32,

    /// Scroll Y position (received from external scroll sync).
    scroll_y: f32,

    /// Item height (uniform for this skeleton).
    item_height: f32,

    /// Column titles (presentation layer, keyed by ColumnId).
    /// Titles are owned by ListView since Column struct is in sealed TabularSubstrate.
    column_titles: HashMap<ColumnId, String>,

    /// PhantomData for DataSource type.
    _phantom: PhantomData<S>,
}

impl<S: DataSource> ListView<S> {
    /// Create a new ListView with a data source.
    ///
    /// The data source provides RFC-HAL-188 contract implementations.
    /// ListView does NOT interpret the data source's ordering logic.
    /// Create a new ListView with a data source.
    ///
    /// The data source provides RFC-HAL-188 contract implementations.
    /// ListView does NOT interpret the data source's ordering logic.
    ///
    /// IMPORTANT: Columns must be configured via `add_column()` or `with_columns()`
    /// before the ListView is usable. No default column is created.
    pub fn new(source: S) -> Self {
        let mut adapter = DataAdapter::new(source);

        // Fetch initial RowIds from data source.
        let row_ids = adapter.fetch_row_ids().to_vec();

        // Create substrate WITHOUT columns - consumer must configure via add_column().
        let mut substrate = TabularSubstrate::new();

        // INV-TV-ROW-HEIGHT-CONSISTENCY: Set fixed row height BEFORE adding rows.
        let item_height = 24.0;
        substrate.set_fixed_row_height(item_height);

        // Populate substrate row model from data source.
        // INV-ROW-BASE-REPLACE: RowIds come from adapter, we don't invent them.
        for &row_id in &row_ids {
            substrate.add_row_with_height(row_id, item_height);
        }

        // INV-TV-ORDERING-PERMUTATION: Set identity ordering (data source owns order).
        // ListView does NOT sort; it renders in data source order.
        substrate.set_sorted_indices((0..row_ids.len()).collect());

        Self {
            id: WidgetInternalId::new(),
            substrate,
            adapter,
            row_host: RefCell::new(RowHost::new()),
            cell_host: RefCell::new(CellHost::new()),
            layout_bounds: Size::zero(),
            viewport_height: 0.0,
            scroll_y: 0.0,
            item_height,
            column_titles: HashMap::new(),
            _phantom: PhantomData,
        }
    }

    /// Get the TabularSubstrate (read-only).
    ///
    /// Consumers may query selection, focus, etc. from the substrate.
    pub fn substrate(&self) -> &TabularSubstrate {
        &self.substrate
    }

    /// Get mutable reference to TabularSubstrate.
    ///
    /// For forwarding intents and configuration.
    pub fn substrate_mut(&mut self) -> &mut TabularSubstrate {
        &mut self.substrate
    }

    /// Get the data adapter (read-only).
    pub fn adapter(&self) -> &DataAdapter<S> {
        &self.adapter
    }

    /// Get mutable reference to data adapter.
    pub fn adapter_mut(&mut self) -> &mut DataAdapter<S> {
        &mut self.adapter
    }

    /// Get row count (from adapter extent).
    pub fn row_count(&self) -> usize {
        match self.adapter.extent() {
            Extent::Exact(n) => n,
            _ => self.adapter.cached_row_ids().len(),
        }
    }

    /// Set item height.
    pub fn set_item_height(&mut self, height: f32) {
        self.item_height = height;
        self.substrate.set_fixed_row_height(height);
    }

    // =========================================================================
    // Column Configuration (RFC-HAL-179 §3.2)
    // =========================================================================

    /// Add a column with title and preferred width.
    ///
    /// Returns the stable ColumnId for use in DataSource.read_cell().
    /// Columns must be added before layout for proper geometry resolution.
    pub fn add_column(&mut self, title: &str, width: f32) -> ColumnId {
        let column = Column::new(width);
        let column_id = column.id;
        self.substrate.add_column(column);
        self.column_titles.insert(column_id, title.to_string());
        column_id
    }

    /// Add a column with full configuration.
    ///
    /// Returns the stable ColumnId for use in DataSource.read_cell().
    pub fn add_column_with_config(
        &mut self,
        title: &str,
        width: f32,
        min_width: Option<f32>,
        max_width: Option<f32>,
        flex: Option<f32>,
    ) -> ColumnId {
        let mut column = Column::new(width);
        if let Some(min) = min_width {
            column = column.with_min_width(min);
        }
        if let Some(max) = max_width {
            column = column.with_max_width(max);
        }
        if let Some(f) = flex {
            column = column.with_flex(f);
        }
        let column_id = column.id;
        self.substrate.add_column(column);
        self.column_titles.insert(column_id, title.to_string());
        column_id
    }

    /// Builder method: configure columns from a list of (title, width) pairs.
    ///
    /// Returns Vec of ColumnIds in order, for use in DataSource.read_cell().
    pub fn with_columns(mut self, columns: Vec<(&str, f32)>) -> Self {
        for (title, width) in columns {
            self.add_column(title, width);
        }
        self
    }

    /// Get the title for a column by ID.
    pub fn column_title(&self, column_id: ColumnId) -> Option<&str> {
        self.column_titles.get(&column_id).map(|s| s.as_str())
    }

    /// Get all configured column IDs in order.
    pub fn column_ids(&self) -> Vec<ColumnId> {
        self.substrate
            .column_model()
            .columns()
            .iter()
            .map(|c| c.id)
            .collect()
    }

    // =========================================================================
    // Invalidation Handling (RFC-HAL-188 §9 + RFC-HAL-189 §6)
    // =========================================================================

    /// Process invalidation events from the data adapter.
    ///
    /// This is the ONLY entry point for data layer changes to affect ListView.
    ///
    /// RFC-HAL-189 Dirty Flag Mapping:
    /// - BaseOrderReplaced: Identity death → clear hosts, rebuild substrate
    /// - CellsInvalidated: BindingDirty for affected rows/cells (NO rebuild)
    /// - PolicyInvalidated: PolicyDirty for affected rows/cells (NO rebuild)
    /// - ExtentChanged: GeometryDirty (may imply layout change, NO rebuild)
    ///
    /// INV-ROW-BASE-REPLACE: RowId sequence replacement triggers epoch bump
    /// and full row model rebuild. No index recovery logic.
    pub fn process_invalidation(&mut self) -> AdapterInvalidationResult {
        let result = self.adapter.process_invalidation();

        if result.base_order_replaced {
            // RFC-HAL-189 INV-189-BASE-ORDER-REPLACED: Identity death.
            // This is the ONLY valid path for clearing hosts and rebuilding.
            self.rebuild_row_model_from_adapter();
        } else {
            // Handle incremental invalidations via dirty flags.
            // RFC-HAL-189: NO rebuild for CellsInvalidated, PolicyInvalidated, ExtentChanged.
            let mut row_host = self.row_host.borrow_mut();
            let mut cell_host = self.cell_host.borrow_mut();

            if result.cells_invalidated {
                // RFC-HAL-189 INV-189-CELLS-INVALIDATED: CellsInvalidated → BindingDirty.
                // Mark affected rows and cells for rebind, NOT recreation.
                if result.invalidated_rows.is_empty() {
                    // No specific rows provided → mark all binding dirty.
                    row_host.mark_binding_dirty_all();
                    cell_host.mark_binding_dirty_all();
                } else {
                    // Specific rows → mark those rows binding dirty.
                    row_host.mark_binding_dirty_many(&result.invalidated_rows);

                    // Also mark cells in those rows based on column scope.
                    match &result.invalidated_columns {
                        Some(ColumnInvalidationScope::All) => {
                            // All columns in specified rows.
                            for &row_id in &result.invalidated_rows {
                                cell_host.mark_row_binding_dirty(row_id);
                            }
                        }
                        Some(ColumnInvalidationScope::Specific(columns)) => {
                            // Specific columns in specified rows.
                            for &row_id in &result.invalidated_rows {
                                for &col_id in columns {
                                    cell_host.mark_binding_dirty(row_id, col_id);
                                }
                            }
                        }
                        None => {
                            // No column scope → all columns in specified rows.
                            for &row_id in &result.invalidated_rows {
                                cell_host.mark_row_binding_dirty(row_id);
                            }
                        }
                    }
                }
            }

            if result.policy_invalidated {
                // RFC-HAL-189 INV-189-POLICY-INVALIDATED: PolicyInvalidated → PolicyDirty.
                // Capability changes require re-evaluation, NOT recreation.
                match &result.policy_scope {
                    Some(PolicyInvalidationScope::All) => {
                        row_host.mark_policy_dirty_all();
                        cell_host.mark_policy_dirty_all();
                    }
                    Some(PolicyInvalidationScope::Rows(rows)) => {
                        row_host.mark_policy_dirty_many(rows);
                        for &row_id in rows {
                            cell_host.mark_row_policy_dirty(row_id);
                        }
                    }
                    Some(PolicyInvalidationScope::Columns(columns)) => {
                        // Column-scoped: affects all rows with those columns.
                        // For single-column ListView, this is effectively all rows.
                        row_host.mark_policy_dirty_all();
                        for &col_id in columns {
                            cell_host.mark_column_policy_dirty(col_id);
                        }
                    }
                    Some(PolicyInvalidationScope::Cells(cells)) => {
                        // Specific cells → mark those cells.
                        let rows: Vec<RowId> = cells.iter().map(|(row_id, _)| *row_id).collect();
                        row_host.mark_policy_dirty_many(&rows);
                        cell_host.mark_policy_dirty_many(cells);
                    }
                    None => {
                        // No scope provided → mark all policy dirty.
                        row_host.mark_policy_dirty_all();
                        cell_host.mark_policy_dirty_all();
                    }
                }
            }

            // RFC-HAL-189 INV-189-EXTENT-CHANGED: ExtentChanged → NO rebuild.
            // May imply GeometryDirty but does not affect identity.
            // (Currently no action needed for extent change in skeleton.)
        }

        result
    }

    /// Rebuild the substrate row model from the adapter's RowId sequence.
    ///
    /// RFC-HAL-189 INV-189-BASE-ORDER-REPLACED: Called ONLY on BaseOrderReplaced.
    /// This is the ONLY valid path for clearing hosts.
    ///
    /// This is the replace-only pattern: we don't diff or recover indices,
    /// we just replace the entire model.
    fn rebuild_row_model_from_adapter(&mut self) {
        // Clear existing rows in substrate.
        self.substrate.clear_rows();

        // Re-fetch and re-add all rows.
        let row_ids = self.adapter.cached_row_ids().to_vec();
        for row_id in &row_ids {
            self.substrate
                .add_row_with_height(*row_id, self.item_height);
        }

        // Reset sorted_indices to identity order.
        // ListView does NOT sort; data source owns order.
        self.substrate
            .set_sorted_indices((0..row_ids.len()).collect());

        // RFC-HAL-189 INV-189-RECREATION: Clear hosts ONLY on identity death.
        // BaseOrderReplaced is identity death — this is the ONLY place clear() is called.
        self.row_host.borrow_mut().clear();
        self.cell_host.borrow_mut().clear();

        // Identity death invalidates scroll position.
        // Scroll must be renormalized before realization.
        //
        // INV-SCROLL-CLAMP: After identity death, scroll must be within [0, max_scroll]
        // to ensure ListView converges to a renderable state.
        let content_height = self.substrate.content_height();
        let viewport_height = self.substrate.body().viewport().height;
        let max_scroll = (content_height - viewport_height).max(0.0);
        self.scroll_y = self.scroll_y.clamp(0.0, max_scroll);

        // Sync clamped scroll to substrate so realization uses correct position.
        self.substrate
            .update_visible_range_from_scroll(self.scroll_y);
    }

    // =========================================================================
    // Scroll Sync (INV-SCROLL-SYNC)
    // =========================================================================

    /// Update scroll position from external scroll area.
    ///
    /// RFC-HAL-189: Scroll does NOT trigger recreation. Widgets survive scroll.
    /// ListView does not own scroll state; it receives it from ScrollArea.
    ///
    /// INV-SCROLL-SINGLE-SOURCE: Forward to TabularSubstrate (matches List2 pattern).
    /// Realization happens during layout(), not here.
    pub fn set_scroll_y(&mut self, scroll_y: f32) {
        self.scroll_y = scroll_y;
        self.substrate.set_scroll_y(scroll_y);
    }

    /// Get current scroll Y.
    pub fn scroll_y(&self) -> f32 {
        self.scroll_y
    }

    /// Update visible range from external scroll offset (scroll sync entry point).
    ///
    /// Called by the engine's scroll sync mechanism to propagate ScrollArea's
    /// scroll offset to ListView's embedded TabularSubstrate.
    ///
    /// Returns true if the visible range changed (caller should mark layout dirty).
    ///
    /// INV-SCROLL-SOT-1: ListView receives scroll state from ScrollArea (single source of truth).
    /// INV-SCROLL-REALIZE-1: Does NOT call prepare_evaluation here - that happens in layout().
    /// This matches List2's pattern: sync just stores scroll_y, layout does realization.
    pub fn update_visible_range_from_scroll(&mut self, scroll_y: f32) -> bool {
        self.scroll_y = scroll_y;
        self.substrate.update_visible_range_from_scroll(scroll_y)
    }

    /// Get total content height.
    pub fn content_height(&self) -> f32 {
        self.substrate.content_height()
    }

    // =========================================================================
    // Row Access (RowId-based only)
    // =========================================================================

    /// Get the RowId sequence from the adapter.
    ///
    /// This is the ONLY way to enumerate rows. There is no index-based API.
    pub fn row_ids(&self) -> &[RowId] {
        self.adapter.cached_row_ids()
    }

    /// Check if a RowId exists in the current data.
    pub fn contains_row(&self, row_id: RowId) -> bool {
        self.adapter.cached_row_ids().contains(&row_id)
    }

    // =========================================================================
    // Host Access (for testing / debugging)
    // =========================================================================

    /// Get the number of row widgets currently in the host.
    ///
    /// Test-only: Allows verification that RowHost lifecycle is working.
    #[cfg(test)]
    pub fn debug_row_host_count(&self) -> usize {
        self.row_host.borrow().widget_count()
    }

    /// Get the number of cell widgets currently in the host.
    ///
    /// Test-only: Allows verification that CellHost lifecycle is working.
    #[cfg(test)]
    pub fn debug_cell_host_count(&self) -> usize {
        self.cell_host.borrow().widget_count()
    }

    /// Realize rows into row_host (called during layout or manually for testing).
    ///
    /// RFC-HAL-189: This populates hosts with widget state entries for realized rows.
    /// Existing widgets are REUSED (not recreated). Dirty flags are processed.
    /// Called automatically in layout() but exposed for testing.
    pub fn realize_row_host(&self) {
        let mut row_host = self.row_host.borrow_mut();
        let realized_rows = self.substrate.body().realized_rows();

        for row_projection in realized_rows {
            let widget_state = row_host.get_or_create(row_projection.row_id);

            // RFC-HAL-189: Drain dirty flags in-order, don't recreate.
            // In a full implementation, actual rebind would happen here.
            Self::drain_row_dirty(widget_state);
        }
    }

    /// Realize cells into cell_host for a given row.
    ///
    /// RFC-HAL-189: Cell widgets are REUSED. Dirty flags drive updates.
    #[cfg(test)]
    pub fn realize_cells_for_row(&self, row_id: RowId) {
        let mut cell_host = self.cell_host.borrow_mut();

        // Get visible columns from substrate.
        for column in self.substrate.column_model().visible_columns() {
            let widget_state = cell_host.get_or_create(row_id, column.id);

            // RFC-HAL-189: Drain dirty flags in-order, don't recreate.
            // In a full implementation, actual rebind would happen here.
            Self::drain_cell_dirty(widget_state);
        }
    }

    // =========================================================================
    // Intent Forwarding
    // =========================================================================
    // RFC-HAL-189 Dirty Flag Drain Helpers
    // =========================================================================

    /// Drain dirty flags from a RowWidgetState in RFC-HAL-189 order.
    ///
    /// Consumes phases in strict order: Layout → Policy → Bind → Paint.
    /// Loops until an iteration consumes nothing (all outcomes are Clean).
    ///
    /// RFC-HAL-189: This is the ONLY correct way to process dirty flags in ListView.
    /// If Bind returns Blocked after Layout/Policy were attempted, that's a bug.
    fn drain_row_dirty(widget: &mut RowWidgetState) {
        loop {
            let layout = widget.consume_dirty(UpdatePhase::Layout);
            let policy = widget.consume_dirty(UpdatePhase::Policy);
            let bind = widget.consume_dirty(UpdatePhase::Bind);
            let paint = widget.consume_dirty(UpdatePhase::Paint);

            // If Bind is blocked after Layout/Policy were just attempted, that's a bug.
            if let DirtyOutcome::Blocked(blockers) = bind {
                debug_assert!(false, "INV-189-LOOP: drain still blocked: {:?}", blockers);
            }

            // Exit when all phases are clean (nothing consumed).
            if layout.was_clean() && policy.was_clean() && bind.was_clean() && paint.was_clean() {
                break;
            }
        }
    }

    /// Drain dirty flags from a CellWidgetState in RFC-HAL-189 order.
    ///
    /// Consumes phases in strict order: Layout → Policy → Bind → Paint.
    /// Loops until an iteration consumes nothing (all outcomes are Clean).
    ///
    /// RFC-HAL-189: This is the ONLY correct way to process dirty flags in ListView.
    /// If Bind returns Blocked after Layout/Policy were attempted, that's a bug.
    fn drain_cell_dirty(widget: &mut CellWidgetState) {
        loop {
            let layout = widget.consume_dirty(UpdatePhase::Layout);
            let policy = widget.consume_dirty(UpdatePhase::Policy);
            let bind = widget.consume_dirty(UpdatePhase::Bind);
            let paint = widget.consume_dirty(UpdatePhase::Paint);

            // If Bind is blocked after Layout/Policy were just attempted, that's a bug.
            if let DirtyOutcome::Blocked(blockers) = bind {
                debug_assert!(false, "INV-189-LOOP: drain still blocked: {:?}", blockers);
            }

            // Exit when all phases are clean (nothing consumed).
            if layout.was_clean() && policy.was_clean() && bind.was_clean() && paint.was_clean() {
                break;
            }
        }
    }
}

// =============================================================================
// WidgetDowncast Implementation
// =============================================================================

impl<S: DataSource + 'static> WidgetDowncast for ListView<S> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

// =============================================================================
// Widget Implementation
// =============================================================================

impl<S: DataSource + 'static> Widget for ListView<S> {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        self.layout_bounds = Size::new(available_width, available_height);

        // RFC-HAL-179: Header is mandatory, body starts below header.
        let header_height = self.substrate.header().height();
        let body_height = (available_height - header_height).max(0.0);
        self.viewport_height = body_height;

        // Configure substrate body viewport (Y offset by header height).
        let viewport = RectF::new(0.0, header_height, available_width, body_height);
        self.substrate.set_body_viewport(viewport);

        // Prepare evaluation (resolve geometry, realize visible rows).
        self.substrate.prepare_evaluation(available_width);

        // Content height is body only (header is fixed, not scrollable).
        let content_height = self.substrate.content_height();

        // Layout result: viewport-sized, content may overflow.
        let size = Size::new(available_width, available_height.min(content_height));
        let content_size = Size::new(available_width, content_height);
        LayoutResult::new(size, content_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        use crate::widgets::tabular_view::data_adapter::{CellValue, ValueState};

        // Paint background.
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, 0, None);

        // =====================================================================
        // Visual Authority: All colors from cx.theme.colors.list (List2 parity)
        // =====================================================================
        let list_colors = &cx.theme.colors.list;
        let text_padding = cx.theme.list_geom.padding_x;
        let font_size = cx.theme.typography.font_size;

        // Get header height for layout calculations.
        let header_height = self.substrate.header().height();

        // =====================================================================
        // HEADER PAINTING (RFC-HAL-179: Header is mandatory)
        // =====================================================================
        let header_rect = RectF::new(rect.x, rect.y, rect.width, header_height);
        cx.scene
            .push_rect(header_rect, cx.theme.colors.surfaces.level2, 0, None);

        // Paint header cells using geometry slots.
        for slot in self.substrate.geometry_view().header_slots() {
            let cell_rect = RectF::new(rect.x + slot.x, rect.y, slot.width, header_height);

            // Get title from our map.
            if let Some(title) = self.column_titles.get(&slot.column_id) {
                // Paint title text, vertically centered.
                let run = cx.text_engine.shape(title, font_size);
                let text_y = rect.y + (header_height - run.height) / 2.0;

                // Header text uses secondary color for visual hierarchy.
                cx.text_engine.draw(
                    &run,
                    cell_rect.x + text_padding,
                    text_y,
                    cx.theme.colors.typography.secondary,
                    cx.scene,
                );
            }

            // Paint column separator at right edge.
            let sep_x = cell_rect.right() - 1.0;
            let sep_rect = RectF::new(sep_x, rect.y, 1.0, header_height);
            cx.scene
                .push_rect(sep_rect, cx.theme.colors.borders.subtle, 0, None);
        }

        // Paint header bottom border.
        let header_border_rect = RectF::new(rect.x, rect.y + header_height - 1.0, rect.width, 1.0);
        cx.scene
            .push_rect(header_border_rect, cx.theme.colors.borders.subtle, 0, None);

        // =====================================================================
        // BODY PAINTING (RFC-HAL-179: Multi-column cells)
        // =====================================================================

        // Get realized rows from substrate projection.
        // INV-ROW-INDEX-EPHEMERAL: We iterate realized_rows, not a cached index list.
        let realized_rows = self.substrate.body().realized_rows();

        // RFC-HAL-189: RowHost/CellHost lifecycle with dirty flag processing.
        // get_or_create REUSES existing widgets (INV-189-ROW-REUSE, INV-189-CELL-REUSE).
        {
            let mut row_host = self.row_host.borrow_mut();
            let mut cell_host = self.cell_host.borrow_mut();

            for row_projection in realized_rows {
                // Reuse or create row widget.
                let widget_state = row_host.get_or_create(row_projection.row_id);

                // RFC-HAL-189: Drain dirty flags in-order, don't recreate.
                Self::drain_row_dirty(widget_state);

                // Reuse or create cell widgets for visible columns.
                for column in self.substrate.column_model().visible_columns() {
                    let cell_state = cell_host.get_or_create(row_projection.row_id, column.id);

                    // RFC-HAL-189: Drain dirty flags in-order, don't recreate.
                    Self::drain_cell_dirty(cell_state);
                }
            }
        }

        // Re-fetch realized rows for painting (previous iterator was consumed).
        // CRITICAL: realized_rows are ALREADY the visible rows (computed by substrate).
        // Do NOT filter again - that would hide virtualization bugs.
        let realized_rows = self.substrate.body().realized_rows();

        // Get substrate scroll_y (single source of truth for overlay).
        let substrate_scroll_y = self.substrate.body().scroll_y();

        // Collect realized row info from substrate (NOT from paint-time filtering).
        let realized_count = realized_rows.len();
        let first_row_index = realized_rows.first().map(|r| r.row_index);
        let last_row_index = realized_rows.last().map(|r| r.row_index);
        let total_rows = self.row_count();

        // RFC-PM-001 Guard: Detect 0 realized rows with non-empty viewport.
        // Relaxed: allow 0 realized rows if no columns configured yet.
        let column_count = self.substrate.column_model().len();
        #[cfg(debug_assertions)]
        if realized_count == 0 && self.viewport_height > 0.0 && total_rows > 0 && column_count > 0 {
            panic!(
                "RFC-PM-001 VIOLATION: 0 realized rows with viewport_height={} total_rows={}",
                self.viewport_height, total_rows
            );
        }

        // Body starts after header.
        let body_y = rect.y + header_height;

        // Paint rows in projection order (substrate determines order).
        // NO visibility filtering - realized_rows are already the visible set.
        for row_projection in realized_rows {
            // Row Y is relative to body origin (header_height already baked into y_offset
            // by substrate viewport, but we paint relative to rect.y).
            let row_y = rect.y + row_projection.y_offset;
            let row_height = row_projection.height;
            let row_width = rect.width;
            let row_rect = RectF::new(rect.x, row_y, row_width, row_height);

            // Check if row is selected.
            let is_selected = self
                .substrate
                .ordered_selection()
                .is_selected(row_projection.row_id);

            // ===================================================================
            // Background color priority (matches List2):
            //   1. selected → row_selected (ListView has no inactive state yet)
            //   2. zebra alt (odd index) → row_background_alt
            //   3. default → row_background
            // ===================================================================
            let bg_color = if is_selected {
                list_colors.row_selected
            } else if row_projection.row_index % 2 == 1 {
                list_colors.row_background_alt
            } else {
                list_colors.row_background
            };
            cx.scene.push_rect(row_rect, bg_color, 0, None);

            // Text color from list theme (matches List2).
            let text_color = if is_selected {
                list_colors.text_selected
            } else {
                list_colors.text
            };

            // Paint each cell using geometry slots.
            for slot in self.substrate.geometry_view().body_slots() {
                let cell_x = rect.x + slot.x;
                let cell_width = slot.width;

                // Read cell value from adapter.
                let cell_value = self
                    .adapter
                    .read_cell(row_projection.row_id, slot.column_id);
                let text = match cell_value {
                    ValueState::Ready(CellValue::String(s)) => s,
                    ValueState::Ready(CellValue::Int(n)) => format!("{}", n),
                    ValueState::Ready(CellValue::Float(f)) => format!("{:.2}", f),
                    ValueState::Ready(CellValue::Bool(b)) => format!("{}", b),
                    ValueState::Ready(CellValue::Null) => "—".to_string(),
                    ValueState::Pending => "...".to_string(),
                    ValueState::Missing => "".to_string(),
                    ValueState::Denied { .. } => "[denied]".to_string(),
                    ValueState::Error { .. } => "[error]".to_string(),
                };

                // Vertically center the text in the cell.
                let run = cx.text_engine.shape(&text, font_size);
                let text_y = row_y + (row_height - run.height) / 2.0;

                // TODO: Text clipping to cell_width (truncation/ellipsis)
                cx.text_engine
                    .draw(&run, cell_x + text_padding, text_y, text_color, cx.scene);
            }
        }

        // Paint diagnostics overlay below header.
        // CRITICAL: All values come from substrate state (single source of truth).
        let first_idx = first_row_index.unwrap_or(0);
        let last_idx = last_row_index.unwrap_or(0);

        // Overlay background (two lines), positioned below header.
        let overlay_font_size = 11.0;
        let overlay_line_height = 14.0;
        let overlay_height = overlay_line_height * 2.0 + 4.0;
        let overlay_y = rect.y + header_height;
        let overlay_rect = RectF::new(rect.x, overlay_y, rect.width, overlay_height);
        let overlay_bg = cx.theme.colors.surfaces.level2.with_alpha(0.9);
        cx.scene.push_rect(overlay_rect, overlay_bg, 0, None);

        // Line 1: Virtualization stats (from substrate, not paint-time).
        let line1 = format!(
            "realized: [{}..{}] ({}/{}) | scroll_y: {:.0} | cols: {}",
            first_idx, last_idx, realized_count, total_rows, substrate_scroll_y, column_count
        );
        let run1 = cx.text_engine.shape(&line1, overlay_font_size);
        cx.text_engine.draw(
            &run1,
            rect.x + 8.0,
            overlay_y + 2.0,
            cx.theme.colors.typography.secondary,
            cx.scene,
        );

        // Line 2: Scroll sync check (detect divergence).
        let sync_ok = (self.scroll_y - substrate_scroll_y).abs() < 0.01;
        let line2 = if sync_ok {
            format!(
                "scroll_sync: OK | header: {} cols | footer: NOT IMPL",
                column_count
            )
        } else {
            format!(
                "scroll_sync: DIVERGED (lv={:.0} sub={:.0}) | PATHOLOGY",
                self.scroll_y, substrate_scroll_y
            )
        };
        let line2_color = if sync_ok {
            cx.theme.colors.typography.muted
        } else {
            cx.theme.colors.semantic.error
        };
        let run2 = cx.text_engine.shape(&line2, overlay_font_size);
        cx.text_engine.draw(
            &run2,
            rect.x + 8.0,
            overlay_y + 2.0 + overlay_line_height,
            line2_color,
            cx.scene,
        );
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only handle events at target phase.
        if phase != EventPhase::Target {
            return false;
        }

        // Minimal intent forwarding: pointer down → SelectRow.
        if let Event::Pointer(pe) = event {
            if pe.kind == PointerEventKind::Down {
                // Get widget bounds for coordinate conversion.
                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };

                // Compute viewport-local coordinates (matches List2 pattern).
                // rect.y is the widget's layout position (does NOT include scroll offset).
                // body_hit_test() will add scroll internally via BodyDomain.
                // INV-HIT-VIEWPORT-COORDS: Use global_pos - rect to get viewport coords.
                let viewport_local_x = pe.global_pos.0 - rect.x;
                let viewport_local_y = pe.global_pos.1 - rect.y;

                // Use substrate body hit test (returns CellId with row_id).
                if let Some(hit_result) = self
                    .substrate
                    .body_hit_test(viewport_local_x, viewport_local_y)
                {
                    // Extract row_id from hit result.
                    let row_id = match hit_result {
                        crate::widgets::tabular_view::body::BodyHitResult::Cell(cell_id) => {
                            cell_id.row_id
                        }
                        crate::widgets::tabular_view::body::BodyHitResult::TreeControl {
                            row_index,
                        } => {
                            // RFC-PM-001 Guard: row_index must be valid.
                            let row_model_len = self.substrate.row_model().len();
                            #[cfg(debug_assertions)]
                            if row_index >= row_model_len {
                                panic!(
                                    "RFC-PM-001 VIOLATION: hit-test row_index {} >= row_model.len() {}",
                                    row_index, row_model_len
                                );
                            }

                            // Get RowId from row index via substrate.
                            // INV-ROW-INDEX-EPHEMERAL: row_index is frame-local, not stored.
                            if let Some(row_id) = self.substrate.row_model().get(row_index) {
                                row_id
                            } else {
                                return false;
                            }
                        }
                    };

                    // RFC-PM-001 Guard: row_id must exist in adapter's cached_row_ids.
                    // Detects invisible selection failure (selecting a row that no longer exists).
                    #[cfg(debug_assertions)]
                    if !self.adapter.cached_row_ids().contains(&row_id) {
                        panic!(
                            "RFC-PM-001 VIOLATION: selected row_id {:?} not in adapter cached_row_ids",
                            row_id
                        );
                    }

                    // Forward SelectRow intent to substrate.
                    // ListView does NOT implement selection logic; it only forwards.
                    let intent = TabularIntent::Selection(SelectionIntent::SelectRow { row_id });
                    self.substrate.handle_intent(&intent);

                    return true;
                }
            }
        }

        false
    }

    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        // INV-SCROLL-SOT-1: Receive scroll state from ScrollArea (single source of truth).
        self.update_visible_range_from_scroll(scroll_y)
    }

    fn debug_type_name(&self) -> &'static str {
        "ListView"
    }
}
