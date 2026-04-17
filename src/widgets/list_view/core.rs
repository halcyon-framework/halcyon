// =============================================================================
// ListViewCore: Shared state between ListView and ListViewBody
// =============================================================================
//
// This struct holds state that both ListView (header/footer) and ListViewBody
// (rows inside ScrollArea) need access to.
//
// Shared via Rc<RefCell<ListViewCore<S>>>.
// =============================================================================

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::ordered_selection::SelectionMode;
use crate::core::scroll_container::HorizontalScrollLink;
use crate::utils::id::TreeWidgetId;
use crate::widgets::tabular_view::TabularSubstrate;
use crate::widgets::tabular_view::column::{Column, ColumnId};
use crate::widgets::tabular_view::column_config::{ColumnConfigurationState, ColumnMetaSnapshot};
use crate::widgets::tabular_view::data_adapter::{DataAdapter, DataSource};
use crate::widgets::tabular_view::intent_policy::TabularIntentPolicy;
use crate::widgets::tabular_view::intents::{FocusIntent, SelectionIntent, TabularIntent};
pub use crate::widgets::tabular_view::row::RowId;
use crate::widgets::tabular_view::view_config::{ViewConfigKey, ViewConfigStore};

use super::cell_painter::{CellPainter, DefaultCellPainter};

// =============================================================================
// Resize State Machine (RFC-HAL-192)
// =============================================================================
//
// ## States
//
// - Idle: No resize in progress. active_resize_separator = None, no capture.
// - Armed: PointerDown detected on separator. No width change yet, no capture.
// - Dragging: Pointer captured, continuous delta tracking, width updates.
//
// ## Transitions
//
// - Idle → Armed: PointerDown on separator hit zone
// - Armed → Dragging: First PointerMove after arm (captures pointer)
// - Armed → Idle: PointerUp before any move (click, no-op)
// - Dragging → Idle: PointerUp (commit width) or cancel (rollback)
//
// ## Invariants
//
// INV-RESIZE-OWNERSHIP: Only ListView mutates resize state or column widths.
// INV-RESIZE-CAPTURE: Pointer capture exists only in Dragging state.
// INV-RESIZE-EXCLUSIVE: While resize ≠ Idle, all row interaction is suppressed.
// INV-RESIZE-DETERMINISTIC: Width deltas computed solely from pointer movement.
// INV-RESIZE-CLEAN-EXIT: On finish or cancel, state is fully reset (no sticky flags).
//
// =============================================================================

/// Column resize state machine state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResizeState {
    /// No resize in progress.
    Idle,
    /// PointerDown detected on separator, waiting for first move.
    Armed {
        /// Column being resized.
        column_id: ColumnId,
        /// Global X coordinate at arm (for delta calculation).
        start_x: f32,
        /// Column width at arm (for delta calculation).
        initial_width: f32,
    },
    /// Active resize drag with pointer capture.
    Dragging {
        /// Column being resized.
        column_id: ColumnId,
        /// Global X coordinate at drag start.
        start_x: f32,
        /// Column width at drag start.
        initial_width: f32,
    },
}

impl Default for ResizeState {
    fn default() -> Self {
        Self::Idle
    }
}

/// Core state shared between ListView and ListViewBody.
pub struct ListViewCore<S: DataSource> {
    /// Embedded TabularSubstrate (selection/focus/navigation authority).
    pub substrate: TabularSubstrate,

    /// Data adapter (RFC-HAL-188 integration seam).
    pub adapter: DataAdapter<S>,

    /// Column titles (presentation layer, keyed by ColumnId).
    pub column_titles: HashMap<ColumnId, String>,

    /// Item height (uniform for this implementation).
    pub item_height: f32,

    /// Row IDs for index-to-RowId mapping.
    row_ids: Vec<RowId>,

    /// Widget has keyboard focus.
    pub focused: bool,

    /// Requested scroll Y for focus reveal.
    /// Set by navigation handlers, consumed by ScrollArea.
    pub requested_scroll_y: Option<f32>,

    /// Selection mode.
    selection_mode: SelectionMode,

    /// Viewport height (cached for page size calculation).
    pub viewport_height: f32,

    /// Currently hovered column separator (if any).
    ///
    /// INV-HOVER-SHARED-READONLY: Body observes this but never mutates it.
    /// Set by ListView during hover detection, read by ListViewBody during paint.
    pub hovered_separator: Option<ColumnId>,

    /// Currently resizing column separator (if any).
    ///
    /// INV-RESIZE-SHARED-READONLY: Body observes this but never mutates it.
    /// Set by ListView during resize drag, read by ListViewBody during paint.
    /// Active resize visual has priority over hover visual.
    pub active_resize_separator: Option<ColumnId>,

    /// Body widget's TreeWidgetId for layout invalidation.
    ///
    /// Set by ListViewBody on first event dispatch. Used by ListView to mark
    /// Body dirty when column widths change (Body must re-resolve geometry).
    pub body_widget_id: Option<TreeWidgetId>,

    /// Horizontal scroll link for header/footer alignment with body scroll.
    /// INV-PAINT-HSCROLL-1: Header, body, footer use identical h-offset.
    pub horizontal_scroll_link: Option<HorizontalScrollLink>,

    /// Horizontal scroll freeze flag for column resize.
    /// INV-RESIZE-HSCROLL-2: While dragging, scroll_x is frozen.
    pub horizontal_scroll_freeze: Option<Rc<Cell<bool>>>,

    /// RFC-HAL-200: Declarative intent policy for interaction interpretation.
    /// INV-INTENT-SINGLE-1: Exactly one policy per substrate.
    pub intent_policy: TabularIntentPolicy,

    /// View ID for persistence. None = persistence disabled.
    pub view_id: Option<String>,

    /// App namespace for persistence scoping.
    pub app_namespace: Option<String>,

    /// Persistence backend. None = persistence disabled.
    pub config_store: Option<Box<dyn ViewConfigStore>>,

    /// Baseline column configuration (captured after initial setup).
    pub default_column_config: Option<ColumnConfigurationState>,

    /// Whether the column config overlay is open.
    pub config_overlay_open: bool,

    /// Column currently being drag-reordered (if any).
    ///
    /// Set by ListView when drag transitions to Active state.
    /// Read by ListViewBody to suppress painting the dragged column.
    /// Cleared when drag finalizes (commit, cancel, or blur).
    pub dragged_column_id: Option<ColumnId>,

    /// Visual X offsets for live column sliding during drag-reorder.
    ///
    /// Computed by ListView in paint() each frame during Active drag.
    /// Maps ColumnId → content-space visual X (relative to base_x, before scroll_x).
    /// Read by ListViewBody to render body cells at shifted positions.
    /// None when drag is not active.
    pub drag_visual_offsets: Option<HashMap<ColumnId, f32>>,

    /// Ghost column occlusion range in slot/content-space X coordinates.
    ///
    /// Set by ListView in paint() during Active drag. Consumed by ListViewBody
    /// to suppress painting cell text that overlaps with the ghost column.
    /// Format: (start_x, end_x) — cells whose visual_x range intersects this
    /// are skipped to prevent text bleed-through under the ghost.
    /// None when drag is not active.
    pub ghost_occlude_range: Option<(f32, f32)>,

    /// Custom cell painter. Default = text rendering.
    pub cell_painter: Box<dyn CellPainter>,

    /// Activation callback, invoked when an ActivationIntent is dispatched
    /// (via Enter keyboard or future click/double-click paths).
    ///
    /// `Rc<dyn Fn>` rather than `Box<dyn Fn>` so the callback can be cloned
    /// out of the borrow before invocation, avoiding re-entrant borrow panics
    /// if the callback mutates anything reachable via Rc.
    ///
    /// RFC-HAL-312A INV-312A-ACTIVATION-AUTHORITY.
    pub activation_callback: Option<std::rc::Rc<dyn Fn(RowId)>>,

    /// Cached scale factor for physical pixel snapping.
    /// Set by ListView paint(), used by body layout() for geometry resolution.
    pub scale_factor: f32,
}

impl<S: DataSource> ListViewCore<S> {
    pub fn new(source: S) -> Self {
        let mut adapter = DataAdapter::new(source);

        // Fetch initial RowIds from data source.
        let row_ids = adapter.fetch_row_ids().to_vec();

        // Create substrate WITHOUT columns - consumer must configure via add_column().
        let mut substrate = TabularSubstrate::new();
        substrate.set_listview_embedded();

        // Set fixed row height BEFORE adding rows.
        let item_height = 24.0;
        substrate.set_fixed_row_height(item_height);

        // Populate substrate row model from data source.
        for &row_id in &row_ids {
            substrate.add_row_with_height(row_id, item_height);
        }

        // Set identity ordering (data source owns order).
        substrate.set_sorted_indices((0..row_ids.len()).collect());

        Self {
            substrate,
            adapter,
            column_titles: HashMap::new(),
            item_height,
            row_ids,
            focused: false,
            requested_scroll_y: None,
            selection_mode: SelectionMode::Multi,
            viewport_height: 0.0,
            hovered_separator: None,
            active_resize_separator: None,
            body_widget_id: None,
            horizontal_scroll_link: None,
            horizontal_scroll_freeze: None,
            intent_policy: TabularIntentPolicy::multi(),
            view_id: None,
            app_namespace: None,
            config_store: None,
            default_column_config: None,
            config_overlay_open: false,
            dragged_column_id: None,
            drag_visual_offsets: None,
            ghost_occlude_range: None,
            cell_painter: Box::new(DefaultCellPainter),
            activation_callback: None,
            scale_factor: 1.0,
        }
    }

    /// Add a column and return its ID.
    pub fn add_column(&mut self, title: &str, width: f32) -> ColumnId {
        let column = Column::new(width);
        let column_id = column.id;
        self.substrate.add_column(column);
        self.column_titles.insert(column_id, title.to_string());
        column_id
    }

    /// Add a pre-built Column and return its ID.
    pub fn add_column_raw(&mut self, title: &str, column: Column) -> ColumnId {
        let column_id = column.id;
        self.substrate.add_column(column);
        self.column_titles.insert(column_id, title.to_string());
        column_id
    }

    /// Get total row count.
    pub fn row_count(&self) -> usize {
        self.row_ids.len()
    }

    /// Get selection mode.
    pub fn selection_mode(&self) -> SelectionMode {
        self.selection_mode
    }

    /// Set selection mode.
    pub fn set_selection_mode(&mut self, mode: SelectionMode) {
        self.selection_mode = mode;
        self.substrate.set_selection_mode(mode);
    }

    // =========================================================================
    // Index/RowId Conversion
    // =========================================================================

    pub fn index_to_row_id(&self, index: usize) -> Option<RowId> {
        self.row_ids.get(index).copied()
    }

    pub fn row_id_to_index(&self, row_id: RowId) -> Option<usize> {
        self.row_ids.iter().position(|&id| id == row_id)
    }

    /// Get first column ID (for focus).
    pub fn first_column_id(&self) -> Option<ColumnId> {
        self.substrate
            .column_model()
            .columns()
            .first()
            .map(|c| c.id)
    }

    // =========================================================================
    // Focus State Accessors
    // =========================================================================

    /// Get focused row index.
    pub fn focused_index(&self) -> Option<usize> {
        self.substrate
            .focus_state()
            .focused()
            .and_then(|c| self.row_id_to_index(c.row_id))
    }

    /// Check if a row is focused.
    pub fn is_row_focused(&self, row_id: RowId) -> bool {
        self.substrate
            .focus_state()
            .focused()
            .map(|c| c.row_id == row_id)
            .unwrap_or(false)
    }

    // =========================================================================
    // Focus Operations
    // =========================================================================

    /// Set focus to a row by index.
    pub fn set_focus(&mut self, index: usize) {
        if let (Some(row_id), Some(col_id)) = (self.index_to_row_id(index), self.first_column_id())
        {
            self.substrate
                .handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
                    row_id,
                    column_id: col_id,
                }));

            // Request scroll to reveal the focused row.
            if let Some(scroll_y) = self.substrate.compute_scroll_to_reveal_index(index) {
                self.requested_scroll_y = Some(scroll_y);
            }
        }
    }

    // =========================================================================
    // Selection Operations (via TabularSubstrate intents)
    // =========================================================================

    /// Select a single row (click without modifiers).
    pub fn action_click(&mut self, index: usize) {
        if let Some(row_id) = self.index_to_row_id(index) {
            self.substrate
                .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
                    row_id,
                }));
            self.set_focus(index);
        }
    }

    /// Toggle selection (Ctrl/Cmd+click).
    pub fn action_ctrl_click(&mut self, index: usize) {
        if let Some(row_id) = self.index_to_row_id(index) {
            self.substrate
                .handle_intent(&TabularIntent::Selection(SelectionIntent::ToggleRow {
                    row_id,
                }));
            self.set_focus(index);
        }
    }

    /// Shift+click range selection.
    pub fn action_shift_click(&mut self, index: usize) {
        if self.selection_mode == SelectionMode::Single {
            self.action_click(index);
            return;
        }

        if let Some(row_id) = self.index_to_row_id(index) {
            self.substrate
                .handle_intent(&TabularIntent::Selection(SelectionIntent::ExtendToRow {
                    row_id,
                }));
            self.set_focus(index);
        }
    }

    /// Drag selection: extend range from anchor to current index.
    /// Called during drag move to update selection.
    pub fn action_drag_select(&mut self, index: usize) {
        if self.selection_mode != SelectionMode::Multi {
            return;
        }

        if let Some(row_id) = self.index_to_row_id(index) {
            self.substrate
                .handle_intent(&TabularIntent::Selection(SelectionIntent::ExtendToRow {
                    row_id,
                }));
            self.set_focus(index);
        }
    }

    // =========================================================================
    // RowId-based Selection Operations (invariant-safe under reordering)
    // =========================================================================

    /// Set focus to a row by RowId.
    pub fn set_focus_by_row_id(&mut self, row_id: RowId) {
        if let Some(col_id) = self.first_column_id() {
            self.substrate
                .handle_intent(&TabularIntent::Focus(FocusIntent::RequestFocus {
                    row_id,
                    column_id: col_id,
                }));

            // Request scroll to reveal the focused row.
            if let Some(index) = self.row_id_to_index(row_id) {
                if let Some(scroll_y) = self.substrate.compute_scroll_to_reveal_index(index) {
                    self.requested_scroll_y = Some(scroll_y);
                }
            }
        }
    }

    /// Select a single row by RowId (click without modifiers).
    pub fn action_select_row(&mut self, row_id: RowId) {
        self.substrate
            .handle_intent(&TabularIntent::Selection(SelectionIntent::SelectRow {
                row_id,
            }));
        self.set_focus_by_row_id(row_id);
    }

    /// Extend selection to a row by RowId (shift-click or drag).
    pub fn action_extend_to_row(&mut self, row_id: RowId) {
        if self.selection_mode == SelectionMode::Single {
            self.action_select_row(row_id);
            return;
        }
        self.substrate
            .handle_intent(&TabularIntent::Selection(SelectionIntent::ExtendToRow {
                row_id,
            }));
        self.set_focus_by_row_id(row_id);
    }

    /// Toggle selection of a row by RowId (ctrl-click).
    pub fn action_toggle_row(&mut self, row_id: RowId) {
        self.substrate
            .handle_intent(&TabularIntent::Selection(SelectionIntent::ToggleRow {
                row_id,
            }));
        self.set_focus_by_row_id(row_id);
    }

    // =========================================================================
    // Keyboard Navigation
    // =========================================================================

    pub fn page_size(&self) -> usize {
        if self.item_height > 0.0 && self.viewport_height > 0.0 {
            (self.viewport_height / self.item_height).floor() as usize
        } else {
            10
        }
        .max(1)
    }

    pub fn compute_new_focus(&self, delta: isize) -> usize {
        let last = self.row_count().saturating_sub(1);
        match self.focused_index() {
            Some(idx) => {
                if delta < 0 {
                    idx.saturating_sub((-delta) as usize)
                } else {
                    (idx + delta as usize).min(last)
                }
            }
            None => {
                if delta < 0 {
                    last
                } else {
                    0
                }
            }
        }
    }

    /// Handle arrow up navigation.
    pub fn handle_nav_up(&mut self, shift: bool, ctrl: bool) {
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_direction(-1);
        } else if ctrl {
            self.handle_move_focus_direction(-1);
        } else {
            self.handle_focus_direction(-1);
        }
    }

    /// Handle arrow down navigation.
    pub fn handle_nav_down(&mut self, shift: bool, ctrl: bool) {
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_direction(1);
        } else if ctrl {
            self.handle_move_focus_direction(1);
        } else {
            self.handle_focus_direction(1);
        }
    }

    /// Handle Home key.
    pub fn handle_nav_home(&mut self, shift: bool, ctrl: bool) {
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(0);
        } else if ctrl {
            self.handle_move_focus_to(0);
        } else {
            self.handle_focus_to(0);
        }
    }

    /// Handle End key.
    pub fn handle_nav_end(&mut self, shift: bool, ctrl: bool) {
        let last = self.row_count().saturating_sub(1);
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(last);
        } else if ctrl {
            self.handle_move_focus_to(last);
        } else {
            self.handle_focus_to(last);
        }
    }

    /// Handle Page Up.
    pub fn handle_nav_page_up(&mut self, shift: bool, ctrl: bool) {
        let page = self.page_size();
        let current = self
            .focused_index()
            .unwrap_or(self.row_count().saturating_sub(1));
        let target = current.saturating_sub(page);
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(target);
        } else if ctrl {
            self.handle_move_focus_to(target);
        } else {
            self.handle_focus_to(target);
        }
    }

    /// Handle Page Down.
    pub fn handle_nav_page_down(&mut self, shift: bool, ctrl: bool) {
        let page = self.page_size();
        let current = self.focused_index().unwrap_or(0);
        let last = self.row_count().saturating_sub(1);
        let target = (current + page).min(last);
        if shift && self.selection_mode == SelectionMode::Multi {
            self.handle_extend_to(target);
        } else if ctrl {
            self.handle_move_focus_to(target);
        } else {
            self.handle_focus_to(target);
        }
    }

    fn handle_focus_direction(&mut self, delta: isize) {
        let new_focus = self.compute_new_focus(delta);
        self.set_focus(new_focus);
        // In immediate mode, update selection too.
        if self.selection_mode != SelectionMode::None {
            if let Some(row_id) = self.index_to_row_id(new_focus) {
                self.substrate.handle_intent(&TabularIntent::Selection(
                    SelectionIntent::SelectRow { row_id },
                ));
            }
        }
    }

    fn handle_move_focus_direction(&mut self, delta: isize) {
        let new_focus = self.compute_new_focus(delta);
        self.set_focus(new_focus);
        // Move focus only, don't change selection.
    }

    fn handle_focus_to(&mut self, target: usize) {
        let target = target.min(self.row_count().saturating_sub(1));
        self.set_focus(target);
        if self.selection_mode != SelectionMode::None {
            if let Some(row_id) = self.index_to_row_id(target) {
                self.substrate.handle_intent(&TabularIntent::Selection(
                    SelectionIntent::SelectRow { row_id },
                ));
            }
        }
    }

    fn handle_move_focus_to(&mut self, target: usize) {
        let target = target.min(self.row_count().saturating_sub(1));
        self.set_focus(target);
    }

    fn handle_extend_direction(&mut self, delta: isize) {
        if self.row_count() == 0 {
            return;
        }
        let new_focus = self.compute_new_focus(delta);
        if let Some(row_id) = self.index_to_row_id(new_focus) {
            self.substrate
                .handle_intent(&TabularIntent::Selection(SelectionIntent::ExtendToRow {
                    row_id,
                }));
            self.set_focus(new_focus);
        }
    }

    fn handle_extend_to(&mut self, target: usize) {
        if self.row_count() == 0 {
            return;
        }
        let target = target.min(self.row_count().saturating_sub(1));
        if let Some(row_id) = self.index_to_row_id(target) {
            self.substrate
                .handle_intent(&TabularIntent::Selection(SelectionIntent::ExtendToRow {
                    row_id,
                }));
            self.set_focus(target);
        }
    }

    /// Take requested scroll Y (for ScrollArea consumption).
    pub fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.requested_scroll_y.take()
    }

    // =========================================================================
    // Column Configuration Snapshot
    // =========================================================================

    /// Build an ordered snapshot of column metadata for overlay display.
    pub fn build_column_snapshot(&self) -> Vec<ColumnMetaSnapshot> {
        self.substrate
            .column_model()
            .columns()
            .iter()
            .enumerate()
            .map(|(i, col)| ColumnMetaSnapshot {
                id: col.id,
                title: self.column_titles.get(&col.id).cloned().unwrap_or_default(),
                visible: col.visible,
                domain: col.scroll_domain,
                order_index: i,
            })
            .collect()
    }

    /// Build the ViewConfigKey for this ListView instance, if persistence is enabled.
    pub fn view_config_key(&self) -> Option<ViewConfigKey> {
        let view_id = self.view_id.as_ref()?;
        if view_id.is_empty() {
            return None;
        }
        Some(ViewConfigKey {
            app_namespace: self
                .app_namespace
                .clone()
                .unwrap_or_else(|| "default".to_string()),
            widget_type: "list_view".to_string(),
            view_id: view_id.clone(),
        })
    }

    /// Drain invalidation events from the DataSource and apply them to
    /// the substrate's RowModel + topology.
    ///
    /// Called once per frame in ListViewBody::layout(), BEFORE
    /// resolve_layout_geometry. This is the only place where DataSource
    /// mutations (push, clear, height changes) reach the substrate.
    ///
    /// RFC-HAL-312A: Wires the DataAdapter invalidation pipeline that was
    /// designed (RFC-HAL-188) but never connected.
    pub fn sync_data_source(&mut self) {
        let result = self.adapter.process_invalidation();
        if !result.has_changes() {
            return;
        }

        eprintln!(
            "[LV-SYNC] enter: base_order_replaced={} row_heights_changed={} height_changes={:?} row_count={} fixed_h={:?} h_ver={}",
            result.base_order_replaced,
            result.row_heights_changed,
            result.height_changes,
            self.substrate.body().row_model().len(),
            self.substrate.body().row_model().fixed_height(),
            self.substrate.body().row_model().heights().height_version(),
        );

        if result.base_order_replaced {
            // Full re-sync: clear substrate rows, re-add from adapter.
            self.substrate.clear_rows();
            let row_ids = self.adapter.cached_row_ids().to_vec();
            for &row_id in &row_ids {
                self.substrate.add_row_with_height(row_id, self.item_height);
            }
            self.substrate.set_sorted_indices((0..row_ids.len()).collect());
            self.row_ids = row_ids;
            eprintln!(
                "[LV-SYNC] after base_replaced: row_count={} fixed_h={:?} h_ver={}",
                self.substrate.body().row_model().len(),
                self.substrate.body().row_model().fixed_height(),
                self.substrate.body().row_model().heights().height_version(),
            );
        }

        // RFC-HAL-312A: Apply height changes.
        if result.row_heights_changed {
            // Promote to variable-height mode on first height change
            // (INV-312A-VARIABLE-SWITCH).
            let row_model = self.substrate.body().row_model();
            let was_fixed = row_model.fixed_height().is_some();
            if was_fixed {
                // Must drop the immutable borrow before taking mutable.
                drop(row_model);
                self.substrate
                    .body_mut()
                    .row_model_mut()
                    .heights_mut()
                    .promote_to_variable();
                eprintln!(
                    "[LV-SYNC] promoted to variable: row_count={} h_ver={}",
                    self.substrate.body().row_model().len(),
                    self.substrate.body().row_model().heights().height_version(),
                );
            }

            for (row_id, new_height) in &result.height_changes {
                let index_opt = self.substrate.body().row_model().index_of(*row_id);
                let before_h =
                    index_opt.map(|i| self.substrate.body().row_model().height_at(i));
                eprintln!(
                    "[LV-SYNC] apply: row_id={:?} new_h={} index={:?} before_h={:?}",
                    row_id, new_height, index_opt, before_h,
                );
                if let Some(index) = index_opt {
                    self.substrate
                        .body_mut()
                        .row_model_mut()
                        .set_height(index, *new_height);
                    let after_h = self.substrate.body().row_model().height_at(index);
                    eprintln!(
                        "[LV-SYNC] applied:  row_id={:?} index={} after_h={} h_ver={}",
                        row_id,
                        index,
                        after_h,
                        self.substrate.body().row_model().heights().height_version(),
                    );
                }
            }
        }
    }
}
