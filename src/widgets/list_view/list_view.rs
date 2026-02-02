// =============================================================================
// RFC-HAL-187/188/189/192: ListView — Closed Composite (Direct Substrate Only)
// =============================================================================
//
// RFC-HAL-192 LOCK: ListView is a closed composite per RFC-HAL-190 Appendix A.
//
// FORBIDDEN (enforced by source scan test):
// - cx.authority<T>()   — ListView owns its substrate; no ancestor lookup
// - cx.emit_intent()    — ListView calls self.substrate.handle_intent() directly
// - AuthorityOwner      — ListView is not an authority provider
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

/// ListView: Closed composite with Header + Body (scroll domain) + Footer.
///
/// ## Structural Model (INV-LV-DOMAIN-1)
///
/// ListView is a closed composite with three internal regions:
/// - **Header region**: Fixed at top, never scrolled
/// - **Body region**: The ONLY scroll domain, hosts TabularSubstrate body
/// - **Footer region**: Fixed at bottom, never scrolled
///
/// ListView is NOT wrapped by ScrollArea. It manages its own scroll state
/// for the Body region internally. This eliminates counter-scroll math.
///
/// ## Key Invariants
///
/// - INV-LV-DOMAIN-1: header.y=0, body.y=header.bottom, footer.bottom=listview.bottom
/// - INV-LV-SCROLL-1: Scroll transform applied ONLY to Body painting/hit-testing
/// - INV-PM-002-ONCE: Body scroll applied exactly once (paint and hit-test agree)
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

    // =========================================================================
    // INV-LV-DOMAIN-1: Internal region geometry (ListView-local coordinates)
    // =========================================================================
    /// Header region height (fixed, never scrolled).
    header_height: f32,

    /// Body region rect (scroll domain).
    /// body_rect.y = header_height, body_rect.height = available - header - footer
    body_rect: RectF,

    /// Footer region height (fixed, never scrolled).
    /// Currently 0 (footer not implemented).
    footer_height: f32,

    // =========================================================================
    // INV-LV-SCROLL-1: Body-only scroll state
    // =========================================================================
    /// Body scroll Y position (owned by ListView, NOT received from ScrollArea).
    /// Applied ONLY to body painting and hit-testing.
    body_scroll_y: f32,

    /// Maximum scroll Y (body content height - body viewport height).
    max_scroll_y: f32,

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
            // INV-LV-DOMAIN-1: Initialize region geometry
            header_height: 24.0, // Default header height
            body_rect: RectF::zero(),
            footer_height: 0.0, // Footer not implemented yet
            // INV-LV-SCROLL-1: Body scroll state
            body_scroll_y: 0.0,
            max_scroll_y: 0.0,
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
        let body_content_height = self.substrate.body().content_height();
        let body_viewport_height = self.substrate.body().viewport().height;
        self.max_scroll_y = (body_content_height - body_viewport_height).max(0.0);
        self.body_scroll_y = self.body_scroll_y.clamp(0.0, self.max_scroll_y);

        // Sync clamped scroll to substrate so realization uses correct position.
        self.substrate
            .update_visible_range_from_scroll(self.body_scroll_y);
    }

    // =========================================================================
    // Body Scroll (INV-LV-SCROLL-1: Body-only scroll)
    // =========================================================================

    /// Set body scroll position.
    ///
    /// INV-LV-SCROLL-1: Scroll applies ONLY to body content.
    /// Header and footer are never scrolled.
    ///
    /// RFC-HAL-189: Scroll does NOT trigger recreation. Widgets survive scroll.
    pub fn set_body_scroll_y(&mut self, scroll_y: f32) {
        let clamped = scroll_y.clamp(0.0, self.max_scroll_y);
        self.body_scroll_y = clamped;
        self.substrate.set_scroll_y(clamped);
    }

    /// Get current body scroll Y.
    pub fn body_scroll_y(&self) -> f32 {
        self.body_scroll_y
    }

    /// Scroll body by delta (for wheel events).
    ///
    /// INV-LV-SCROLL-1: Scroll delta applies to body only.
    pub fn scroll_body_by(&mut self, delta_y: f32) {
        let new_scroll = (self.body_scroll_y + delta_y).clamp(0.0, self.max_scroll_y);
        if new_scroll != self.body_scroll_y {
            self.body_scroll_y = new_scroll;
            self.substrate.set_scroll_y(new_scroll);
        }
    }

    /// Get maximum body scroll Y.
    pub fn max_scroll_y(&self) -> f32 {
        self.max_scroll_y
    }

    /// Legacy: Update scroll position (maps to body scroll for compatibility).
    ///
    /// DEPRECATED: Use set_body_scroll_y() directly.
    pub fn set_scroll_y(&mut self, scroll_y: f32) {
        self.set_body_scroll_y(scroll_y);
    }

    /// Legacy: Get current scroll Y (maps to body scroll for compatibility).
    ///
    /// DEPRECATED: Use body_scroll_y() directly.
    pub fn scroll_y(&self) -> f32 {
        self.body_scroll_y
    }

    /// Legacy: Update visible range from scroll (maps to body scroll for compatibility).
    ///
    /// DEPRECATED: ListView now owns its scroll state.
    /// Returns true if the visible range changed.
    pub fn update_visible_range_from_scroll(&mut self, scroll_y: f32) -> bool {
        let old = self.body_scroll_y;
        self.set_body_scroll_y(scroll_y);
        self.body_scroll_y != old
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

        // =====================================================================
        // INV-LV-DOMAIN-1: Partition into Header, Body, Footer regions
        // =====================================================================
        //
        // This is ListView acting as a CONTAINER, not forbidden spatial math.
        // ListView owns its internal layout partitioning.
        //
        // header_rect.y = 0 (top of ListView)
        // body_rect.y = header_height
        // footer_rect.bottom() = available_height
        // body_rect.height = available_height - header_height - footer_height

        // Get header height from substrate (header owns its height).
        self.header_height = self.substrate.header().height();

        // Footer height (not implemented yet, always 0).
        self.footer_height = 0.0;

        // Body height: remaining space after header and footer.
        let body_height = (available_height - self.header_height - self.footer_height).max(0.0);

        // Body rect in ListView-local coordinates.
        // INV-LV-DOMAIN-1: body.y = header.bottom()
        self.body_rect = RectF::new(0.0, self.header_height, available_width, body_height);

        // =====================================================================
        // Configure substrate body viewport
        // =====================================================================
        // The viewport Y is 0 (body-local), not header_height.
        // This is because the body is its own coordinate space.
        let body_viewport = RectF::new(0.0, 0.0, available_width, body_height);
        self.substrate.set_body_viewport(body_viewport);

        // =====================================================================
        // INV-LV-SCROLL-1: Compute max scroll for body
        // =====================================================================
        let body_content_height = self.substrate.body().content_height();
        self.max_scroll_y = (body_content_height - body_height).max(0.0);

        // Clamp current scroll to valid range.
        if self.body_scroll_y > self.max_scroll_y {
            self.body_scroll_y = self.max_scroll_y;
            self.substrate.set_scroll_y(self.body_scroll_y);
        }

        // Prepare evaluation (resolve geometry, realize visible rows).
        self.substrate.prepare_evaluation(available_width);

        // =====================================================================
        // Layout result: ListView fills allocated space
        // =====================================================================
        // Content size includes header + body content (for external scroll info).
        // But ListView handles scrolling internally now.
        let size = Size::new(available_width, available_height);
        let total_content_height = self.header_height + body_content_height + self.footer_height;
        let content_size = Size::new(available_width, total_content_height);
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

        // =====================================================================
        // INV-LV-DOMAIN-1: Region positions in widget coordinates
        // =====================================================================
        // header_rect.y = rect.y (fixed at top)
        // body_rect.y = rect.y + header_height
        // footer_rect.y = rect.y + header_height + body_height

        let header_y = rect.y; // INV-LV-SCROLL-1: Header NOT scrolled
        let body_y = rect.y + self.header_height;
        let body_height = self.body_rect.height;
        // footer_y would be rect.y + header_height + body_height (if footer existed)

        // =====================================================================
        // HEADER PAINTING (INV-LV-SCROLL-1: Never scrolled)
        // =====================================================================
        let header_rect = RectF::new(rect.x, header_y, rect.width, self.header_height);
        cx.scene
            .push_rect(header_rect, cx.theme.colors.surfaces.level2, 0, None);

        // Paint header cells using geometry slots.
        for slot in self.substrate.geometry_view().header_slots() {
            let cell_rect = RectF::new(rect.x + slot.x, header_y, slot.width, self.header_height);

            // Get title from our map.
            if let Some(title) = self.column_titles.get(&slot.column_id) {
                // Paint title text, vertically centered.
                let run = cx.text_engine.shape(title, font_size);
                let text_y = header_y + (self.header_height - run.height) / 2.0;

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
            let sep_rect = RectF::new(sep_x, header_y, 1.0, self.header_height);
            cx.scene
                .push_rect(sep_rect, cx.theme.colors.borders.subtle, 0, None);
        }

        // Paint header bottom border.
        let header_border_rect =
            RectF::new(rect.x, header_y + self.header_height - 1.0, rect.width, 1.0);
        cx.scene
            .push_rect(header_border_rect, cx.theme.colors.borders.subtle, 0, None);

        // =====================================================================
        // BODY PAINTING (INV-LV-SCROLL-1: Scroll applied here, exactly once)
        // =====================================================================
        //
        // INV-PM-002-ONCE: Body scroll transform applied exactly once.
        // Row y_offset is in body-content space. We transform to widget space:
        //   widget_y = body_y + (row_y_offset - body_scroll_y)
        //
        // This places rows at their scrolled position within the body region.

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

        // Collect realized row info from substrate (NOT from paint-time filtering).
        let realized_count = realized_rows.len();
        let total_rows = self.row_count();

        // RFC-PM-001 Guard: Detect 0 realized rows with non-empty viewport.
        // Relaxed: allow 0 realized rows if no columns configured yet.
        let column_count = self.substrate.column_model().len();
        #[cfg(debug_assertions)]
        if realized_count == 0 && body_height > 0.0 && total_rows > 0 && column_count > 0 {
            panic!(
                "RFC-PM-001 VIOLATION: 0 realized rows with body_height={} total_rows={}",
                body_height, total_rows
            );
        }

        // Paint rows in projection order (substrate determines order).
        // NO visibility filtering - realized_rows are already the visible set.
        for row_projection in realized_rows {
            // INV-PM-002-ONCE: Apply body scroll transform exactly once.
            // row_projection.y_offset is in body-content space (0 = first row top).
            // Transform to widget space: body_y + y_offset - scroll_y
            let row_y = body_y + row_projection.y_offset - self.body_scroll_y;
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
                let _cell_width = slot.width; // For future text clipping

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

        // Paint vertical column separators extending through the body.
        // These align with header separators for visual continuity.
        // INV-LV-DOMAIN-1: body_y is already computed from header position.
        let separator_height = body_height;
        if separator_height > 0.0 {
            for slot in self.substrate.geometry_view().header_slots() {
                let sep_x = rect.x + slot.x + slot.width - 1.0;
                let sep_rect = RectF::new(sep_x, body_y, 1.0, separator_height);
                cx.scene
                    .push_rect(sep_rect, cx.theme.colors.borders.subtle, 0, None);
            }
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Only handle events at target phase.
        if phase != EventPhase::Target {
            return false;
        }

        // Get widget bounds for coordinate conversion.
        let Some(rect) = cx.widget_global_rect() else {
            return false;
        };

        // =====================================================================
        // INV-LV-SCROLL-1: Handle scroll events for body scrolling
        // =====================================================================
        if let Event::Pointer(pe) = event {
            if let PointerEventKind::Scroll {
                delta_x: _,
                delta_y,
            } = pe.kind
            {
                // Scroll the body by wheel delta.
                // Negative delta_y from wheel means scroll up (subtract from scroll_y).
                // The delta is already in pixels from the event.
                let old_scroll = self.body_scroll_y;
                self.scroll_body_by(-delta_y);

                // Mark layout dirty if scroll changed (for re-realization).
                if self.body_scroll_y != old_scroll {
                    cx.invalidate_layout();
                }

                return true;
            }
        }

        // =====================================================================
        // Handle pointer events (click → selection)
        // =====================================================================
        if let Event::Pointer(pe) = event {
            if pe.kind == PointerEventKind::Down {
                // RFC-PM-002: Compute widget-local coordinates.
                let local_x = pe.global_pos.0 - rect.x;
                let local_y = pe.global_pos.1 - rect.y;

                // INV-LV-DOMAIN-1: Check which region was clicked.
                // Header: local_y < header_height
                // Body: header_height <= local_y < header_height + body_height
                // Footer: local_y >= header_height + body_height

                if local_y < self.header_height {
                    // Header click - no action for now (future: sort, resize)
                    return false;
                }

                if local_y >= self.header_height + self.body_rect.height {
                    // Footer click - no action for now
                    return false;
                }

                // Body click - convert to body-local coordinates for hit-test.
                // INV-PM-002-ONCE: The body hit-test adds scroll internally.
                // We pass body-local Y (subtract header_height).
                let body_local_y = local_y - self.header_height;

                // Create a temporary viewport-adjusted coordinate for hit-test.
                // The substrate body_hit_test expects widget-local coords where
                // viewport.y is the header offset. But we've changed the viewport
                // to start at y=0. So we pass coords adjusted for the body region.

                // Use substrate body hit test (returns CellId with row_id).
                if let Some(hit_result) = self.substrate.body_hit_test(local_x, body_local_y) {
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
        // Legacy compatibility: sync_scroll maps to body scroll.
        // ListView now owns its scroll state, but this allows external
        // coordination if needed.
        self.update_visible_range_from_scroll(scroll_y)
    }

    fn debug_type_name(&self) -> &'static str {
        "ListView"
    }
}
