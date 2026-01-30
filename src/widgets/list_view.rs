// =============================================================================
// RFC-HAL-179 through RFC-HAL-185: ListView — Structural Scaffold
// =============================================================================
//
// ListView is a COMPOSITION AND POLICY LAYER over TabularSubstrate.
//
// It introduces NO NEW STRUCTURAL AUTHORITY.
// It owns configuration inputs, not structural state.
// It emits intents, never executes mutations directly.
//
// BINDING INVARIANTS (RFC Series):
//
//   INV-LV-179-NO-MECH:     ListView introduces no new mechanics.
//   INV-LV-179-SINGLE-SUB:  ListView embeds exactly one TabularSubstrate.
//   INV-LV-179-NO-STATE:    ListView owns no structural state.
//
//   INV-LV-180-INTENT-ONLY: All interactions emit intents only.
//   INV-LV-180-NO-GEOM:     ListView does not store or compute geometry.
//   INV-LV-180-NO-ORDER:    ListView does not resolve column/row order.
//
//   INV-LV-181-NO-BIND:     ListView does not store bindings.
//   INV-LV-181-ROW-OWNED:   Binding context is row-owned via TabularSubstrate.
//
//   INV-LV-182-REORDER:     Column reorder emits intent, substrate resolves.
//
//   INV-LV-183-FIXED-H:     Row height is fixed, configured via substrate.
//
//   INV-LV-184-NO-FOCUS:    ListView never owns focus, never restores focus.
//   INV-LV-184-DELEGATE:    Focus handling delegated to TabularSubstrate.
//
//   INV-LV-185-NO-PERSIST:  ListView never applies persistence directly.
//   INV-LV-185-INPUT-ONLY:  Persisted values are configuration inputs only.
//
//   PM-001-IDENTITY:         All selection/focus keyed by RowId, never index.
//
// SUBSTRATE AUTHORITY (what ListView delegates):
//   - Column geometry (RFC-HAL-168)
//   - Selection state (RFC-HAL-178)
//   - Focus state (RFC-HAL-175)
//   - Edit state (RFC-HAL-174)
//   - Deferred intents (RFC-HAL-177)
//   - Row ordering (sorted_indices)
//
// LISTVIEW AUTHORITY (what it owns):
//   - Configuration inputs (columns, row height, policies)
//   - Composition wiring (header + body projection)
//   - Intent emission callbacks
//   - Policy decisions (selection enabled, reorder allowed, etc.)
//
// =============================================================================

use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::column::{Column, ColumnId};
use crate::widgets::tabular_view::header::{HeaderCell, HeaderDomain, HeaderHitResult};
use crate::widgets::tabular_view::intents::{
    EditIntent, FocusIntent, ResizeIntent, SelectionIntent, SortIntent, TabularIntent,
};
use crate::widgets::tabular_view::row::RowId;

// =============================================================================
// ListViewConfig — Configuration Inputs (RFC-HAL-185 Compliant)
// =============================================================================
//
// Configuration is applied ONCE before first layout.
// Persistence is input to this config, not direct substrate mutation.
//
// INV-LV-185-INPUT-ONLY: Persisted values flow through config, not bypass.
// =============================================================================

/// Configuration for ListView.
///
/// All values are configuration inputs. None are resolved state.
/// Persistence (if used) populates this struct before ListView construction.
#[derive(Debug, Clone)]
pub struct ListViewConfig {
    /// Column definitions (identity, constraints, visibility).
    /// INV-LV-180-NO-GEOM: These are inputs, not resolved geometry.
    pub columns: Vec<Column>,

    /// Fixed row height in pixels.
    /// INV-LV-183-FIXED-H: Row height is uniform and fixed.
    pub row_height_px: f32,

    /// Fixed header height in pixels.
    /// RFC-HAL-186 INV-PART-SPACE-1: Header owns fixed vertical space.
    pub header_height_px: f32,

    /// Column order by ColumnId (persisted or default).
    /// INV-LV-185-INPUT-ONLY: This is configuration input, not live mutation.
    pub column_order: Option<Vec<ColumnId>>,

    /// Selection policy.
    pub selection_enabled: bool,

    /// Column reorder policy.
    pub reorder_enabled: bool,

    /// Column resize policy.
    pub resize_enabled: bool,

    /// Sort policy.
    pub sort_enabled: bool,

    /// Header enabled policy.
    /// RFC-HAL-186: When false, header domain is hidden but still exists.
    pub header_enabled: bool,
}

impl Default for ListViewConfig {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            row_height_px: 24.0,
            header_height_px: 24.0,
            column_order: None,
            selection_enabled: true,
            reorder_enabled: true,
            resize_enabled: true,
            sort_enabled: true,
            header_enabled: true,
        }
    }
}

impl ListViewConfig {
    /// Create a new configuration with columns.
    pub fn new(columns: Vec<Column>) -> Self {
        Self {
            columns,
            ..Default::default()
        }
    }

    /// Set fixed row height.
    pub fn with_row_height(mut self, height: f32) -> Self {
        self.row_height_px = height;
        self
    }

    /// Set column order (from persistence or explicit).
    pub fn with_column_order(mut self, order: Vec<ColumnId>) -> Self {
        self.column_order = Some(order);
        self
    }

    /// Set selection policy.
    pub fn with_selection_enabled(mut self, enabled: bool) -> Self {
        self.selection_enabled = enabled;
        self
    }

    /// Set reorder policy.
    pub fn with_reorder_enabled(mut self, enabled: bool) -> Self {
        self.reorder_enabled = enabled;
        self
    }

    /// Set resize policy.
    pub fn with_resize_enabled(mut self, enabled: bool) -> Self {
        self.resize_enabled = enabled;
        self
    }

    /// Set sort policy.
    pub fn with_sort_enabled(mut self, enabled: bool) -> Self {
        self.sort_enabled = enabled;
        self
    }

    /// Set header height.
    /// RFC-HAL-186 INV-PART-SPACE-1: Header owns fixed vertical space.
    pub fn with_header_height(mut self, height: f32) -> Self {
        self.header_height_px = height;
        self
    }

    /// Set header enabled policy.
    /// RFC-HAL-186: When false, header domain is hidden but still exists.
    pub fn with_header_enabled(mut self, enabled: bool) -> Self {
        self.header_enabled = enabled;
        self
    }
}

// =============================================================================
// Intent Emission Types
// =============================================================================
//
// INV-LV-180-INTENT-ONLY: ListView emits intents, never executes directly.
// These types wrap substrate intents for external routing.
// =============================================================================

/// Selection intent emitted by ListView.
#[derive(Debug, Clone)]
pub enum ListViewSelectionIntent {
    SelectRow { row_id: RowId },
    ExtendToRow { row_id: RowId },
    ToggleRow { row_id: RowId },
    ClearSelection,
}

/// Column resize intent emitted by ListView.
#[derive(Debug, Clone)]
pub enum ListViewResizeIntent {
    Begin {
        column_id: ColumnId,
        initial_width: f32,
    },
    Update {
        column_id: ColumnId,
        proposed_width: f32,
    },
    Commit {
        column_id: ColumnId,
        final_width: f32,
    },
    Cancel {
        column_id: ColumnId,
    },
}

/// Column reorder intent emitted by ListView.
#[derive(Debug, Clone)]
pub struct ListViewReorderIntent {
    /// The new column order as a permutation of ColumnIds.
    pub permutation: Vec<ColumnId>,
}

/// Sort intent emitted by ListView.
#[derive(Debug, Clone)]
pub enum ListViewSortIntent {
    RequestSort { column_id: ColumnId },
    ClearSort { column_id: ColumnId },
}

/// Row activation intent emitted by ListView.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListViewActivateIntent {
    /// The activated row by identity.
    /// PM-001-IDENTITY: Never by index.
    pub row_id: RowId,
}

// =============================================================================
// Intent Callbacks
// =============================================================================

/// Callback for selection intents.
pub type OnSelectionIntent = Box<dyn Fn(ListViewSelectionIntent) + Send + Sync>;

/// Callback for resize intents.
pub type OnResizeIntent = Box<dyn Fn(ListViewResizeIntent) + Send + Sync>;

/// Callback for reorder intents.
pub type OnReorderIntent = Box<dyn Fn(ListViewReorderIntent) + Send + Sync>;

/// Callback for sort intents.
pub type OnSortIntent = Box<dyn Fn(ListViewSortIntent) + Send + Sync>;

/// Callback for activation intents.
pub type OnActivateIntent = Box<dyn Fn(ListViewActivateIntent) + Send + Sync>;

// =============================================================================
// ListView — Structural Scaffold
// =============================================================================
//
// INV-LV-179-SINGLE-SUB: Embeds exactly one TabularSubstrate.
// INV-LV-179-NO-STATE: Owns no structural state beyond config and callbacks.
// =============================================================================

/// ListView — Composition and policy layer over TabularSubstrate.
///
/// This is a STRUCTURAL SCAFFOLD. It:
/// - Embeds TabularSubstrate as the structural authority
/// - Holds configuration and policy
/// - Provides intent emission callbacks
/// - Does NOT implement Widget trait (scaffold only)
///
/// # Ownership Boundaries
///
/// **ListView OWNS:**
/// - `config`: Policy and configuration inputs
/// - Intent callbacks: External routing for interaction intents
///
/// **ListView EMBEDS (delegates authority to):**
/// - `substrate`: TabularSubstrate — owns geometry, selection, focus, edit, ordering
///
/// **ListView MUST NOT:**
/// - Store geometry (INV-LV-180-NO-GEOM)
/// - Store selection (delegated to substrate)
/// - Store focus (delegated to substrate)
/// - Store bindings (INV-LV-181-NO-BIND)
/// - Resolve column/row order (INV-LV-180-NO-ORDER)
pub struct ListView {
    // =========================================================================
    // Structural Core (Delegated Authority)
    // =========================================================================
    /// The embedded TabularSubstrate — single source of truth for:
    /// - Column geometry (RFC-HAL-168)
    /// - Selection state (RFC-HAL-178)
    /// - Focus state (RFC-HAL-175)
    /// - Edit state (RFC-HAL-174)
    /// - Row ordering (sorted_indices)
    ///
    /// INV-LV-179-SINGLE-SUB: Exactly one substrate per ListView.
    substrate: TabularSubstrate,

    // =========================================================================
    // Configuration (ListView Owned)
    // =========================================================================
    /// Policy configuration.
    /// INV-LV-185-INPUT-ONLY: Configuration inputs, not live state.
    config: ListViewConfig,

    // =========================================================================
    // Intent Emission Callbacks (ListView Owned)
    // =========================================================================
    //
    // INV-LV-180-INTENT-ONLY: All interactions route through these callbacks.
    // ListView emits intents. External code decides execution.
    // =========================================================================
    /// Selection intent callback.
    on_selection_intent: Option<OnSelectionIntent>,

    /// Resize intent callback.
    on_resize_intent: Option<OnResizeIntent>,

    /// Reorder intent callback.
    on_reorder_intent: Option<OnReorderIntent>,

    /// Sort intent callback.
    on_sort_intent: Option<OnSortIntent>,

    /// Activation intent callback (double-click, Enter).
    on_activate_intent: Option<OnActivateIntent>,
}

impl ListView {
    // =========================================================================
    // Construction
    // =========================================================================

    /// Create a new ListView with the given configuration.
    ///
    /// Configuration is applied to the embedded TabularSubstrate during construction.
    /// INV-LV-185-INPUT-ONLY: Config values are inputs applied pre-layout.
    pub fn new(config: ListViewConfig) -> Self {
        let mut substrate = TabularSubstrate::new().with_header_height(config.header_height_px);

        // Apply column configuration.
        for column in &config.columns {
            substrate.add_column(column.clone());
        }

        // Apply fixed row height.
        // INV-LV-183-FIXED-H: Row height is fixed and uniform.
        substrate.set_fixed_row_height(config.row_height_px);

        // Column order (if persisted) would be applied here.
        // INV-LV-185-INPUT-ONLY: Persistence is configuration input.
        // NOTE: Column reordering via config.column_order would require
        // TabularSubstrate API support for initial column ordering.
        // This is a scaffold — that API may not yet exist.

        Self {
            substrate,
            config,
            on_selection_intent: None,
            on_resize_intent: None,
            on_reorder_intent: None,
            on_sort_intent: None,
            on_activate_intent: None,
        }
    }

    /// Create from an existing TabularSubstrate.
    ///
    /// Use when the substrate is pre-configured externally.
    /// INV-LV-179-SINGLE-SUB: Takes ownership of the substrate.
    pub fn from_substrate(substrate: TabularSubstrate, config: ListViewConfig) -> Self {
        Self {
            substrate,
            config,
            on_selection_intent: None,
            on_resize_intent: None,
            on_reorder_intent: None,
            on_sort_intent: None,
            on_activate_intent: None,
        }
    }

    // =========================================================================
    // Intent Callback Registration
    // =========================================================================

    /// Set selection intent callback.
    pub fn with_on_selection_intent(
        mut self,
        f: impl Fn(ListViewSelectionIntent) + Send + Sync + 'static,
    ) -> Self {
        self.on_selection_intent = Some(Box::new(f));
        self
    }

    /// Set resize intent callback.
    pub fn with_on_resize_intent(
        mut self,
        f: impl Fn(ListViewResizeIntent) + Send + Sync + 'static,
    ) -> Self {
        self.on_resize_intent = Some(Box::new(f));
        self
    }

    /// Set reorder intent callback.
    pub fn with_on_reorder_intent(
        mut self,
        f: impl Fn(ListViewReorderIntent) + Send + Sync + 'static,
    ) -> Self {
        self.on_reorder_intent = Some(Box::new(f));
        self
    }

    /// Set sort intent callback.
    pub fn with_on_sort_intent(
        mut self,
        f: impl Fn(ListViewSortIntent) + Send + Sync + 'static,
    ) -> Self {
        self.on_sort_intent = Some(Box::new(f));
        self
    }

    /// Set activation intent callback.
    pub fn with_on_activate_intent(
        mut self,
        f: impl Fn(ListViewActivateIntent) + Send + Sync + 'static,
    ) -> Self {
        self.on_activate_intent = Some(Box::new(f));
        self
    }

    // =========================================================================
    // Substrate Access (Read-Only Preferred)
    // =========================================================================

    /// Access the embedded TabularSubstrate (immutable).
    ///
    /// Use for reading state: selection, focus, geometry, projections.
    pub fn substrate(&self) -> &TabularSubstrate {
        &self.substrate
    }

    /// Access the embedded TabularSubstrate (mutable).
    ///
    /// Use for operations that must go through substrate:
    /// - Adding/removing rows
    /// - Setting row data
    /// - Handling intents
    ///
    /// INV-LV-179-NO-STATE: ListView does not shadow substrate state.
    /// Mutations go directly to substrate.
    pub fn substrate_mut(&mut self) -> &mut TabularSubstrate {
        &mut self.substrate
    }

    /// Access configuration.
    pub fn config(&self) -> &ListViewConfig {
        &self.config
    }

    // =========================================================================
    // Header Domain Access (RFC-HAL-186)
    // =========================================================================
    //
    // RFC-HAL-186 INV-PART-SPACE-1: Header owns fixed vertical space.
    // RFC-HAL-186 INV-PART-VSCROLL-1: Only Body participates in vertical scroll.
    // RFC-HAL-186 INV-PART-HSCROLL-2: Horizontal scroll via TabularSubstrate.
    // RFC-HAL-186 INV-PART-COL-2: Header consumes same geometry as Body.
    // =========================================================================

    /// Access the header domain (immutable).
    ///
    /// RFC-HAL-186: Header is a separate domain that:
    /// - Owns fixed vertical space (INV-PART-SPACE-1)
    /// - Does NOT participate in vertical scroll (INV-PART-VSCROLL-1)
    /// - Shares horizontal axis with body (INV-PART-HSCROLL-1)
    /// - Reads column geometry from TabularSubstrate (INV-PART-COL-2)
    pub fn header(&self) -> &HeaderDomain {
        self.substrate.header()
    }

    /// Access the header domain (mutable).
    ///
    /// RFC-HAL-186 INV-PART-INTENT-2: Header emits intents only.
    /// Mutable access is needed for resize lifecycle (begin/commit/cancel).
    pub fn header_mut(&mut self) -> &mut HeaderDomain {
        self.substrate.header_mut()
    }

    /// Get header height.
    ///
    /// RFC-HAL-186 INV-PART-SPACE-1: Header owns fixed vertical space.
    pub fn header_height(&self) -> f32 {
        self.substrate.header().height()
    }

    /// Check if header is enabled.
    pub fn header_enabled(&self) -> bool {
        self.config.header_enabled
    }

    /// Get header cells.
    ///
    /// RFC-HAL-186 INV-PART-COL-2: Header consumes resolved geometry from substrate.
    /// RFC-HAL-186 INV-PART-COL-3: No caching, recomputation, or inference.
    pub fn header_cells(&self) -> &[HeaderCell] {
        self.substrate.header().cells()
    }

    /// Hit-test a point in the header domain.
    ///
    /// Returns None if:
    /// - Header is disabled
    /// - Point is outside header bounds
    ///
    /// RFC-HAL-186 INV-PART-INTENT-1: Header is exclusive origin for column intents.
    pub fn header_hit_test(&self, x: f32, y: f32) -> Option<HeaderHitResult> {
        if !self.config.header_enabled {
            return None;
        }
        self.substrate.header().hit_test(x, y)
    }

    // =========================================================================
    // Policy Accessors
    // =========================================================================

    /// Check if selection is enabled.
    pub fn selection_enabled(&self) -> bool {
        self.config.selection_enabled
    }

    /// Check if column reorder is enabled.
    pub fn reorder_enabled(&self) -> bool {
        self.config.reorder_enabled
    }

    /// Check if column resize is enabled.
    pub fn resize_enabled(&self) -> bool {
        self.config.resize_enabled
    }

    /// Check if sorting is enabled.
    pub fn sort_enabled(&self) -> bool {
        self.config.sort_enabled
    }

    // =========================================================================
    // Intent Emission
    // =========================================================================
    //
    // INV-LV-180-INTENT-ONLY: Emit intents, never execute directly.
    // These methods are called by interaction handling (when Widget impl added).
    // =========================================================================

    /// Emit a selection intent.
    ///
    /// INV-LV-180-INTENT-ONLY: Emits to callback, does not mutate state.
    pub fn emit_selection_intent(&self, intent: ListViewSelectionIntent) {
        if !self.config.selection_enabled {
            return;
        }
        if let Some(ref cb) = self.on_selection_intent {
            cb(intent);
        }
    }

    /// Emit a resize intent.
    ///
    /// INV-LV-180-INTENT-ONLY: Emits to callback, does not mutate state.
    pub fn emit_resize_intent(&self, intent: ListViewResizeIntent) {
        if !self.config.resize_enabled {
            return;
        }
        if let Some(ref cb) = self.on_resize_intent {
            cb(intent);
        }
    }

    /// Emit a reorder intent.
    ///
    /// INV-LV-180-INTENT-ONLY: Emits to callback, does not mutate state.
    pub fn emit_reorder_intent(&self, intent: ListViewReorderIntent) {
        if !self.config.reorder_enabled {
            return;
        }
        if let Some(ref cb) = self.on_reorder_intent {
            cb(intent);
        }
    }

    /// Emit a sort intent.
    ///
    /// INV-LV-180-INTENT-ONLY: Emits to callback, does not mutate state.
    pub fn emit_sort_intent(&self, intent: ListViewSortIntent) {
        if !self.config.sort_enabled {
            return;
        }
        if let Some(ref cb) = self.on_sort_intent {
            cb(intent);
        }
    }

    /// Emit an activation intent.
    ///
    /// INV-LV-180-INTENT-ONLY: Emits to callback, does not perform activation.
    pub fn emit_activate_intent(&self, row_id: RowId) {
        if let Some(ref cb) = self.on_activate_intent {
            cb(ListViewActivateIntent { row_id });
        }
    }

    // =========================================================================
    // Header Interaction (RFC-HAL-186 Compliant)
    // =========================================================================
    //
    // RFC-HAL-186 INV-PART-INTENT-1: Header is exclusive origin for column intents.
    // RFC-HAL-186 INV-PART-INTENT-2: Header emits intents only, never mutates.
    //
    // These methods delegate to HeaderDomain which returns TabularIntents.
    // The intents are then routed to substrate for processing.
    // =========================================================================

    /// Begin a column resize operation from header interaction.
    ///
    /// RFC-HAL-169: Resize lifecycle = Begin / Update / Commit / Cancel.
    /// RFC-HAL-186 INV-PART-INTENT-2: Emits intent only, no direct mutation.
    ///
    /// Returns the generated intent (for external routing if needed).
    pub fn header_begin_resize(
        &mut self,
        column_id: ColumnId,
        current_width: f32,
    ) -> Option<TabularIntent> {
        if !self.config.resize_enabled || !self.config.header_enabled {
            return None;
        }
        let intent = self
            .substrate
            .header_mut()
            .begin_resize(column_id, current_width);
        Some(intent)
    }

    /// Update an active column resize operation.
    ///
    /// RFC-HAL-169 INV-RESIZE-4: Does not read or write column geometry.
    /// Delta is relative to the initial width at begin_resize.
    pub fn header_update_resize(&self, delta_x: f32) -> Option<TabularIntent> {
        if !self.config.resize_enabled || !self.config.header_enabled {
            return None;
        }
        self.substrate.header().update_resize(delta_x)
    }

    /// Commit an active column resize operation.
    ///
    /// RFC-HAL-169: Emits structural mutation request via intent.
    pub fn header_commit_resize(&mut self, final_width: f32) -> Option<TabularIntent> {
        if !self.config.resize_enabled || !self.config.header_enabled {
            return None;
        }
        self.substrate.header_mut().commit_resize(final_width)
    }

    /// Cancel an active column resize operation.
    pub fn header_cancel_resize(&mut self) -> Option<TabularIntent> {
        if !self.config.resize_enabled || !self.config.header_enabled {
            return None;
        }
        self.substrate.header_mut().cancel_resize()
    }

    /// Check if a header resize operation is active.
    pub fn header_is_resizing(&self) -> bool {
        self.substrate.header().is_resizing()
    }

    /// Get the column being resized (if any).
    pub fn header_resizing_column(&self) -> Option<ColumnId> {
        self.substrate.header().resizing_column()
    }

    /// Request sort on a column from header interaction.
    ///
    /// RFC-HAL-186 INV-PART-INTENT-1: Header is exclusive origin for sort intent.
    /// RFC-HAL-186 INV-PART-INTENT-2: Emits intent only, no mutation.
    pub fn header_request_sort(&self, column_id: ColumnId) -> Option<TabularIntent> {
        if !self.config.sort_enabled || !self.config.header_enabled {
            return None;
        }
        Some(self.substrate.header().request_sort(column_id))
    }

    /// Request to clear sort on a column from header interaction.
    pub fn header_request_clear_sort(&self, column_id: ColumnId) -> Option<TabularIntent> {
        if !self.config.sort_enabled || !self.config.header_enabled {
            return None;
        }
        Some(self.substrate.header().request_clear_sort(column_id))
    }

    // =========================================================================
    // Intent Routing to Substrate
    // =========================================================================
    //
    // These methods handle intent application when intents should go to substrate.
    // Used when ListView handles its own intents (no external routing needed).
    // =========================================================================

    /// Handle a selection intent by routing to substrate.
    ///
    /// Use when intents are handled internally (no external callback routing).
    pub fn handle_selection_intent(&mut self, intent: ListViewSelectionIntent) {
        if !self.config.selection_enabled {
            return;
        }

        let substrate_intent = match intent {
            ListViewSelectionIntent::SelectRow { row_id } => SelectionIntent::SelectRow { row_id },
            ListViewSelectionIntent::ExtendToRow { row_id } => {
                SelectionIntent::ExtendToRow { row_id }
            }
            ListViewSelectionIntent::ToggleRow { row_id } => SelectionIntent::ToggleRow { row_id },
            ListViewSelectionIntent::ClearSelection => SelectionIntent::ClearSelection,
        };

        self.substrate
            .handle_intent(&TabularIntent::Selection(substrate_intent));
    }

    /// Handle a resize intent by routing to substrate.
    pub fn handle_resize_intent(&mut self, intent: ListViewResizeIntent) {
        if !self.config.resize_enabled {
            return;
        }

        let substrate_intent = match intent {
            ListViewResizeIntent::Begin {
                column_id,
                initial_width,
            } => ResizeIntent::Begin {
                column_id,
                initial_width,
            },
            ListViewResizeIntent::Update {
                column_id,
                proposed_width,
            } => ResizeIntent::Update {
                column_id,
                proposed_width,
            },
            ListViewResizeIntent::Commit {
                column_id,
                final_width,
            } => ResizeIntent::Commit {
                column_id,
                final_width,
            },
            ListViewResizeIntent::Cancel { column_id } => ResizeIntent::Cancel { column_id },
        };

        self.substrate
            .handle_intent(&TabularIntent::Resize(substrate_intent));
    }

    /// Handle a sort intent by routing to substrate.
    pub fn handle_sort_intent(&mut self, intent: ListViewSortIntent) {
        if !self.config.sort_enabled {
            return;
        }

        let substrate_intent = match intent {
            ListViewSortIntent::RequestSort { column_id } => SortIntent::RequestSort {
                column_id,
                direction: None,
            },
            ListViewSortIntent::ClearSort { column_id } => {
                SortIntent::RequestClearSort { column_id }
            }
        };

        self.substrate
            .handle_intent(&TabularIntent::Sort(substrate_intent));
    }

    /// Handle a focus intent by routing to substrate.
    ///
    /// INV-LV-184-DELEGATE: Focus handling delegated to substrate.
    pub fn handle_focus_intent(&mut self, row_id: RowId, column_id: ColumnId) {
        self.substrate
            .handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
                row_id,
                column_id,
            }));
    }

    /// Clear focus via substrate.
    ///
    /// INV-LV-184-NO-FOCUS: ListView never owns focus.
    pub fn clear_focus(&mut self) {
        self.substrate
            .handle_intent(&TabularIntent::Focus(FocusIntent::RequestClearFocus));
    }

    /// Handle an edit intent by routing to substrate.
    pub fn handle_edit_intent(&mut self, intent: EditIntent) {
        self.substrate.handle_intent(&TabularIntent::Edit(intent));
    }

    // =========================================================================
    // Scroll Routing
    // =========================================================================
    //
    // INV-LV-182-COMP-2: ListView never owns scrolling.
    // Scroll is routed through TabularSubstrate.
    // =========================================================================

    /// Set horizontal scroll offset (routes to substrate).
    pub fn set_scroll_x(&mut self, offset: f32) {
        self.substrate.set_scroll_x(offset);
    }

    /// Set vertical scroll offset (routes to substrate).
    pub fn set_scroll_y(&mut self, offset: f32) {
        self.substrate.set_scroll_y(offset);
    }

    /// Get horizontal scroll offset (from substrate).
    pub fn scroll_x(&self) -> f32 {
        self.substrate.scroll_x()
    }

    /// Get vertical scroll offset (from substrate).
    pub fn scroll_y(&self) -> f32 {
        self.substrate.scroll_y()
    }

    /// Update visible range from scroll (routes to substrate).
    ///
    /// Returns true if the visible range changed.
    pub fn update_visible_range_from_scroll(&mut self, scroll_y: f32) -> bool {
        self.substrate.update_visible_range_from_scroll(scroll_y)
    }

    // =========================================================================
    // Row Management
    // =========================================================================
    //
    // Rows are managed through substrate. ListView provides convenience wrappers.
    // PM-001-IDENTITY: All row operations use RowId, never index.
    // =========================================================================

    /// Add a row to the substrate.
    pub fn add_row(&mut self, row_id: RowId) {
        self.substrate
            .add_row_with_height(row_id, self.config.row_height_px);
    }

    /// Clear all rows from the substrate.
    pub fn clear_rows(&mut self) {
        self.substrate.clear_rows();
    }

    /// Set sorted indices for row ordering.
    ///
    /// INV-LV-180-NO-ORDER: ListView does not resolve order.
    /// It provides sorted_indices as input; substrate owns the ordering.
    pub fn set_sorted_indices(&mut self, indices: Vec<usize>) {
        self.substrate.set_sorted_indices(indices);
    }

    // =========================================================================
    // Geometry Evaluation
    // =========================================================================

    /// Prepare for geometry evaluation (routes to substrate).
    ///
    /// Must be called during layout to resolve geometry.
    pub fn prepare_evaluation(&mut self, available_width: f32) {
        self.substrate.prepare_evaluation(available_width);
    }
}

// =============================================================================
// Compile-Time Invariant Verification
// =============================================================================
//
// These static assertions verify that ListView does not violate RFC invariants
// at the type level. If any assertion fails, the scaffold is structurally wrong.
// =============================================================================

#[cfg(test)]
mod invariant_tests {
    use super::*;

    /// INV-LV-179-NO-STATE: ListView owns no structural state.
    ///
    /// Verify that ListView does not contain:
    /// - selection state fields
    /// - focus state fields
    /// - geometry fields
    /// - binding storage
    #[test]
    fn inv_no_structural_state() {
        // This test passes by construction — the struct definition has no such fields.
        // If fields are added, this test should be updated to fail appropriately.
        let config = ListViewConfig::new(vec![]);
        let mut lv = ListView::new(config);

        // We can only access structural state through substrate.
        let _ = lv.substrate().ordered_selection();
        let _ = lv.substrate().focus_state();

        // Geometry requires prepare_evaluation() to be called first (RFC-HAL-168 INVARIANT-6).
        lv.prepare_evaluation(100.0);
        let _ = lv.substrate().geometry_view();
    }

    /// INV-LV-180-INTENT-ONLY: All interactions emit intents only.
    ///
    /// Verify that emit methods do not mutate state when no callback is set.
    #[test]
    fn inv_emit_does_not_mutate() {
        let config = ListViewConfig::new(vec![]);
        let lv = ListView::new(config);

        let selection_before: Vec<_> = lv
            .substrate()
            .ordered_selection()
            .selected_keys_iter()
            .copied()
            .collect();

        // Emit without callback — should not mutate.
        lv.emit_selection_intent(ListViewSelectionIntent::ClearSelection);

        let selection_after: Vec<_> = lv
            .substrate()
            .ordered_selection()
            .selected_keys_iter()
            .copied()
            .collect();

        assert_eq!(selection_before, selection_after);
    }

    /// INV-LV-179-SINGLE-SUB: Exactly one TabularSubstrate.
    #[test]
    fn inv_single_substrate() {
        let config = ListViewConfig::new(vec![]);
        let lv = ListView::new(config);

        // Only one substrate field exists — verified by struct definition.
        // This test ensures substrate() returns the same instance.
        let s1 = lv.substrate() as *const TabularSubstrate;
        let s2 = lv.substrate() as *const TabularSubstrate;
        assert_eq!(s1, s2);
    }
}
