// PropertyEditor facade under SPEC-HAL-260A: shared-core construction,
// column registration, header paint, keyboard navigation and column resize.
// Closed composition installs its ScrollArea/body and optional footer;
// direct part construction remains available without automatic mounting.

use std::{any::Any, cell::RefCell, collections::HashMap, rc::Rc};

use crate::{
    core::{
        event::{CursorIcon, Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        ordered_selection::{OrderedIndex, OrderedSelectionAction, OrderedSelectionState, SelectionMode},
        scene::LAYER_CONTENT,
        scroll_container::HorizontalScrollLink,
        text_engine::compute_control_text_baseline_y,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
    },
    engines::{
        cell_mechanics::CellMechanicsSubstrate,
        cell_source::CellSource,
        hierarchical::{HierarchicalTabularSubstrate, HtsOwnership, SharedHts},
    },
    model::tabular::column::{Column, ColumnScrollDomain},
    utils::id::WidgetInternalId,
    widgets::{
        cell_editor_factory::DefaultCellEditorFactory,
        tabular_view::{column::ColumnId, header::shape_stock_data_caption},
    },
};

use super::{
    body::PropertyEditorBody,
    core::{ColumnIntent, PEIntent, PropertyEditorCore},
    footer::PropertyEditorFooter,
    policy::{PropertyEditorPolicy, TabBoundary, TabRowEnd},
    types::{ColumnKind, PropertyDataSource},
};

// Default row height in local layout units.
const DEFAULT_ROW_HEIGHT: f32 = 24.0;

// Height reserved for the facade-painted header strip.
const DEFAULT_HEADER_HEIGHT: f32 = 24.0;

// Separator hit tolerance on either side of the current column edge.
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

// Pointer resize states retain their starting width. The first move from Armed
// takes capture; Dragging streams widths through HTS. No rollback or blur cleanup
// is implemented here.
#[derive(Debug, Clone, Copy, PartialEq)]
enum ResizeState {
    Idle,
    Armed {
        column_id:     ColumnId,
        start_x:       f32,
        initial_width: f32,
    },
    Dragging {
        column_id:     ColumnId,
        start_x:       f32,
        initial_width: f32,
    },
}

impl Default for ResizeState {
    fn default() -> Self {
        Self::Idle
    }
}

// Queue a vertical reveal for the focused row using current HTS geometry.
// No focus, nonpositive row height or a missing current row leaves the request unchanged.
fn request_scroll_to_focus(core: &mut PropertyEditorCore) {
    let Some(focus_id) = core.selection.focus_key else {
        return;
    };

    let rh = core.cms.hts().row_height();
    if rh <= 0.0 {
        return;
    }

    let Some(sorted_index) = core.cms.hts().index_of(focus_id) else {
        return;
    };

    let row_top = sorted_index as f32 * rh;
    let row_bottom = row_top + rh;
    // SPEC-PM-017: f32 shim — PE rung.
    let scroll_y = core.cms.hts().scroll_offset() as f32;
    let viewport_h = core.cms.hts().viewport_height();

    if row_top < scroll_y {
        core.requested_scroll_y = Some(row_top);
    } else if row_bottom > scroll_y + viewport_h {
        core.requested_scroll_y = Some(row_bottom - viewport_h);
    }
}

// Choose an adjacent display slot without wrapping. With no current column,
// positive direction chooses the first slot and negative direction the last.
fn next_column(core: &PropertyEditorCore, direction: i32) -> Option<ColumnId> {
    let slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();
    if slots.is_empty() {
        return None;
    }

    let current_idx = core.cms.focus().col_id().and_then(|c| slots.iter().position(|s| s.column_id == c));
    let target_idx = match (current_idx, direction) {
        (None, d) if d > 0 => Some(0),
        (None, _) => Some(slots.len() - 1),
        (Some(i), d) if d > 0 && i + 1 < slots.len() => Some(i + 1),
        (Some(i), d) if d < 0 && i > 0 => Some(i - 1),
        _ => None,
    };

    target_idx.map(|i| slots[i].column_id)
}

/// Composite hierarchical property editor with explicit columns and a shared data source.
///
/// The facade owns configuration, header paint, keyboard navigation and column
/// resize. HTS retains topology/geometry, CMS retains cell mechanics, and the
/// source retains values and permission decisions.
///
/// Ordinary closed composition installs the original configured facade with one
/// ScrollArea/body and an optional positive-height footer. Direct part factories
/// remain available; they do not mount or wire returned widgets. Configuration
/// methods do not themselves invalidate a WidgetTree.
pub struct PropertyEditor {
    // Stable identity, shared state and the origin of the supplied HTS.
    id:        WidgetInternalId,
    core:      Rc<RefCell<PropertyEditorCore>>,
    ownership: HtsOwnership,

    // Allocation cache and current pointer-resize state.
    header_height: f32,
    body_height:   f32,
    resize_state:  ResizeState,

    // Raw footer allocation and its one-shot part-creation guard.
    footer_height: f32,
    footer_taken:  bool,
}

impl PropertyEditor {
    /// Creates an empty editor with fresh HTS, 24-unit rows and Multi selection.
    ///
    /// No Name or value column, data source, body or footer is created implicitly.
    /// The header starts at 24 units, the footer at zero, and CMS receives the default
    /// cell-editor factory. Register columns and a source before meaningful rendering.
    pub fn new() -> Self {
        let hts: SharedHts = Rc::new(RefCell::new(HierarchicalTabularSubstrate::new()));
        Self::with_handle(hts, HtsOwnership::Internal)
    }

    /// Retains the supplied shared HTS and records external construction ownership.
    ///
    /// Existing substrate rows, columns and geometry remain supplied by that handle;
    /// PropertyEditor-local registered-column metadata starts empty. Ownership records
    /// the construction origin and does not make the handle read-only.
    pub fn with_hts(hts: SharedHts) -> Self {
        // SPEC-HAL-337 INV-337-O1 (draft) reuses the supplied substrate.
        Self::with_handle(hts, HtsOwnership::External)
    }

    // Attach the shared HTS and editor factory, then initialize the facade's independent local state.
    fn with_handle(hts: SharedHts, ownership: HtsOwnership) -> Self {
        let mut cms = CellMechanicsSubstrate::new(hts);
        cms.set_editor_factory(Box::new(DefaultCellEditorFactory::new()));

        Self {
            id: WidgetInternalId::new(),
            core: Rc::new(RefCell::new(PropertyEditorCore {
                // --- Topology + geometry ---
                cms,
                column_kinds: HashMap::new(),
                name_column_id: None,
                tree_column_id: None,
                value_column_ids: Vec::new(),
                column_titles: HashMap::new(),

                // --- Property data ---
                data_source: None,
                property_nodes: HashMap::new(),
                data_revision: 0,

                // --- Row-axis selection / focus ---
                selection: OrderedSelectionState::new(SelectionMode::Multi),

                // --- Drag selection ---
                selection_drag_anchor: None,
                selection_drag_active: false,
                selection_drag_last: None,

                // --- Column resize ---
                hovered_separator: None,
                active_resize_separator: None,

                // --- Hover (paint affordance) ---
                hovered_cell: None,
                hovered_row: None,

                // --- Body ↔ outer signaling ---
                body_widget_id: None,
                requested_scroll_y: None,
                focused: false,
                scale_factor: 1.0,
                indent_step: super::body::TREE_INDENT_STEP,
                horizontal_scroll_link: Some(HorizontalScrollLink::new()),

                // --- Interaction policy ---
                policy: PropertyEditorPolicy::default(),

                // --- Validation feedback ---
                validation_error: None,

                // --- Deferred topology (SPEC-HAL-337 §4.1) ---
                pending_topology_toggles: Vec::new(),
            })),
            ownership,
            header_height: DEFAULT_HEADER_HEIGHT,
            body_height: 0.0,
            resize_state: ResizeState::Idle,
            footer_height: 0.0,
            footer_taken: false,
        }
    }

    // Explicit configuration; callers retain lawful scheduling and invalidation.

    /// Replaces the stored [`PropertyEditorPolicy`] and returns this editor.
    ///
    /// The current consumers read [`PropertyEditorPolicy::tab_at_row_end`] and
    /// [`PropertyEditorPolicy::tab_at_last_cell`]. Other preferences remain stored values.
    /// This builder does not reconfigure an active session.
    ///
    /// This example sets the row-end preference to `StayInRow` and checks that
    /// the editor retains its original shared substrate.
    ///
    /// ```
    /// use halcyon::widgets::property_editor::{PropertyEditor, PropertyEditorPolicy, TabRowEnd};
    /// use std::rc::Rc;
    ///
    /// let editor = PropertyEditor::new();
    /// let original = editor.hts_handle();
    /// let policy = PropertyEditorPolicy {
    ///     tab_at_row_end: TabRowEnd::StayInRow,
    ///     ..PropertyEditorPolicy::default()
    /// };
    ///
    /// let editor = editor.with_policy(policy);
    ///
    /// assert!(Rc::ptr_eq(&original, &editor.hts_handle()));
    /// ```
    pub fn with_policy(self, policy: PropertyEditorPolicy) -> Self {
        self.core.borrow_mut().policy = policy;
        self
    }

    /// Clones the current shared HTS handle without copying topology.
    ///
    /// Release any incompatible borrowed state before mutation or framework work;
    /// direct substrate changes retain the caller's scheduling responsibilities.
    pub fn hts_handle(&self) -> SharedHts {
        self.core.borrow().cms.hts_handle()
    }

    /// Reports whether construction created HTS internally or retained a supplied handle.
    pub fn ownership(&self) -> HtsOwnership {
        self.ownership
    }

    /// SPEC-HAL-337 §4.1: widget-level pass-through into the single gated
    /// funnel (SPEC-HAL-260A §12.2). The permission gate runs inside the
    /// core funnel — this adds no second entry path (INV-PE-INTENT-FUNNEL).
    /// Exists for tests and programmatic intent dispatch.
    #[cfg(test)]
    pub(crate) fn dispatch_intent(&mut self, intent: PEIntent) -> bool {
        self.core.borrow_mut().dispatch_intent(intent)
    }

    /// Registers the Name/tree column with preferred width 200 and minimum width 100.
    ///
    /// Stores its title, `NonData` kind and tree-column identity, returning the allocated
    /// column ID. Call once during configuration; this method does not invalidate a tree.
    ///
    /// # Panics
    ///
    /// Debug builds assert if a Name column was already registered.
    pub fn add_name_column(&mut self, title: impl Into<String>) -> ColumnId {
        let mut core = self.core.borrow_mut();
        debug_assert!(core.name_column_id.is_none(), "add_name_column called more than once (SPEC-HAL-260A §7.2)");

        let column = Column::new(200.0).with_min_width(100.0);
        let column_id = core.cms.hts_mut().add_column(column);
        core.column_kinds.insert(column_id, ColumnKind::NonData);
        core.column_titles.insert(column_id, title.into());
        core.name_column_id = Some(column_id);
        core.tree_column_id = Some(column_id);

        column_id
    }

    /// Appends a value column with preferred width 200 and minimum width 80.
    ///
    /// The first value column registered by this editor receives flex 1; later values
    /// start fixed. Stores its title and `Data` kind and returns the column ID used for
    /// cell access. No default Name/Value pair precedes these explicit registrations.
    pub fn add_value_column(&mut self, title: impl Into<String>) -> ColumnId {
        let mut core = self.core.borrow_mut();

        // The first locally registered value column gets the existing elastic default.
        let is_first_value_column = core.value_column_ids.is_empty();
        let mut column = Column::new(200.0).with_min_width(80.0);
        if is_first_value_column {
            column = column.with_flex(1.0);
        }

        let column_id = core.cms.hts_mut().add_column(column);
        core.column_kinds.insert(column_id, ColumnKind::Data);
        core.column_titles.insert(column_id, title.into());
        core.value_column_ids.push(column_id);

        column_id
    }

    /// Moves the elastic preference among columns registered through this editor.
    ///
    /// Returns `false` for an ID outside its Name/value registrations. Otherwise clears
    /// flex on those registered IDs, sets the target to flex 1 and returns `true`.
    /// Unrelated columns in an externally supplied HTS are not normalized by this call.
    pub fn set_column_elastic(&mut self, column_id: ColumnId) -> bool {
        let core = self.core.borrow_mut();

        let known = core.name_column_id == Some(column_id) || core.value_column_ids.iter().any(|&id| id == column_id);
        if !known {
            return false;
        }

        // Collect every registered column ID, then clear flex on each.
        // Vec to avoid aliasing the borrow on `core` across `hts.set_column_flex`.
        let all_ids: Vec<ColumnId> = core.name_column_id.into_iter().chain(core.value_column_ids.iter().copied()).collect();
        for id in &all_ids {
            core.cms.hts_mut().set_column_flex(*id, None);
        }
        core.cms.hts_mut().set_column_flex(column_id, Some(1.0));

        true
    }

    /// Retains the exact shared source and immediately rebuilds topology from its nodes.
    ///
    /// CMS receives the same underlying source through its `CellSource` interface.
    /// The editor records the source revision during this explicit rebuild; it does not
    /// install a revision watcher or reset an active edit session. End any edit before
    /// replacing a source whose identities may differ.
    pub fn set_data_source(&mut self, source: Rc<RefCell<dyn PropertyDataSource>>) {
        let mut core = self.core.borrow_mut();
        // Trait upcast `dyn PropertyDataSource` → `dyn CellSource`. Same
        // underlying RefCell; CMS reads cell content via the universal
        // trait. PE keeps the PropertyDataSource handle for `nodes()`.
        let cell_source: Rc<RefCell<dyn CellSource>> = source.clone();
        core.cms.set_cell_source(Some(cell_source));
        core.data_source = Some(source);
        core.rebuild_hts_data();
    }

    // Current separator hit testing and resize state transitions.

    // Find a current separator near viewport-local X, excluding the final edge and
    // body band rows. Unresolved geometry returns None; footer space is not excluded.
    fn hit_test_separator(&self, local_x: f32, local_y: f32) -> Option<ColumnId> {
        let core = self.core.borrow();

        // Body band rows suppress resize hits; the header strip remains eligible.
        if local_y >= self.header_height {
            // SPEC-PM-017: f32 shim — PE rung.
            let scroll_y = core.cms.hts().scroll_offset() as f32;
            let body_content_y = local_y - self.header_height + scroll_y;
            if core.is_section_at_body_y(body_content_y) {
                return None;
            }
        }

        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        let slots: Vec<_> = core.cms.hts().try_column_layout()?.header_slots().collect();
        drop(core);

        if slots.is_empty() {
            return None;
        }

        for slot in &slots[..slots.len().saturating_sub(1)] {
            let sep_x = slot.x + slot.width - 1.0;
            let test_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable { local_x + scroll_x } else { local_x };
            if (test_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return Some(slot.column_id);
            }
        }

        None
    }

    // Read the current resolved width, or None before resolution or for an absent column.
    fn get_column_width(&self, column_id: ColumnId) -> Option<f32> {
        let core = self.core.borrow();
        core.cms.hts().try_column_layout()?.get(column_id).map(|s| s.width)
    }

    // Propose a user width through HTS's resize owner, retaining its clamp/flex/preference rules.
    fn apply_column_width(&mut self, column_id: ColumnId, width: f32) {
        self.core.borrow_mut().cms.hts_mut().commit_user_resize(column_id, width);
    }

    // Keep the current width and clear the facade's transient separator/resize state.
    fn finalize_resize(&mut self) {
        self.resize_state = ResizeState::Idle;
        let mut core = self.core.borrow_mut();
        core.active_resize_separator = None;
        core.hovered_separator = None;
    }

    /// Header and body retain separate fragments of the same column cue.
    fn invalidate_separator_paint(&self, cx: &mut EventContext) {
        cx.invalidate_paint();
        if let Some(body) = self.core.borrow().body_widget_id {
            cx.invalidate_paint_by_id(body);
        }
    }

    /// Stores the raw footer height without validation, clamping or invalidation.
    ///
    /// Only a positive value enables layout of a second child. The stored value still
    /// participates in body-height subtraction, including negative or nonfinite values;
    /// zero is the default.
    pub fn set_footer_height(&mut self, h: f32) {
        self.footer_height = h;
    }

    pub(crate) fn has_footer_band(&self) -> bool {
        self.footer_height > 0.0
    }

    /// Creates a footer sharing this editor's core without mounting it.
    ///
    /// Ordinary composition already creates this part when the configured height is
    /// positive. Direct assembly places it after the ScrollArea/body child.
    ///
    /// # Panics
    ///
    /// Panics if a footer has already been created for this editor.
    pub fn create_footer_widget(&mut self) -> PropertyEditorFooter {
        assert!(!self.footer_taken, "create_footer_widget() called more than once");
        self.footer_taken = true;
        PropertyEditorFooter::new(self.core.clone())
    }

    /// Creates a row-content body sharing this editor's core without mounting or wiring it.
    ///
    /// Ordinary composition already supplies the body and its ScrollArea. With direct
    /// assembly, place the body in the editor's ScrollArea and retain the facade as the
    /// header/keyboard/resize owner.
    pub fn create_body_widget(&self) -> PropertyEditorBody {
        PropertyEditorBody::new(self.core.clone())
    }
}

impl Default for PropertyEditor {
    /// Creates the same empty, explicitly configured editor as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for PropertyEditor {
    /// Drains queued stable expansion targets into HTS before the next layout.
    ///
    /// An empty queue is a no-op. This hook does not observe source revisions or
    /// automatically rebuild topology after a source write.
    fn update(&mut self, _dt: f32, _cx: &mut UpdateContext) {
        // Event routing queued stable IDs; apply them before Layout observes topology.
        let mut core = self.core.borrow_mut();
        if core.pending_topology_toggles.is_empty() {
            return;
        }

        let ids = std::mem::take(&mut core.pending_topology_toggles);
        for node_id in ids {
            core.cms.hts_mut().toggle_by_id(node_id);
        }
    }

    /// Prepares CMS column geometry and places the body and optional footer.
    ///
    /// Body height is the supplied maximum height minus the resolved
    /// header and raw footer height, clamped at zero. Child zero receives that body
    /// allocation; a positive footer height enables child one. Returns the supplied
    /// maximum size without adding a finite-value fallback.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[crate::core::widget_tree::NodeId]) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;
        self.header_height = cx.theme.data_view_header_height(DEFAULT_HEADER_HEIGHT);
        let header_h = self.header_height;
        let footer_h = self.footer_height;
        let body_h = (h - header_h - footer_h).max(0.0);
        self.body_height = body_h;

        // Prepare the shared width/column geometry before laying out any body children.
        {
            let mut core = self.core.borrow_mut();
            core.indent_step = cx.theme.tree_indent_step(super::body::TREE_INDENT_STEP);
            if self.ownership == HtsOwnership::Internal {
                core.cms
                    .hts_mut()
                    .resolve_inherited_row_height(cx.theme.data_view_row_height(DEFAULT_ROW_HEIGHT));
            }
            let sf = core.scale_factor;
            core.cms.prepare_layout(cx, w, sf);
        }

        // Child zero is the ordinary ScrollArea/body; the facade paints the header.
        if !children.is_empty() {
            let c = Constraints::new(w, w, body_h, body_h);
            cx.layout_child(children[0], c);
            cx.set_child_rect(children[0], RectF::new(0.0, header_h, w, body_h));
        }

        // Only a positive stored height enables the second child; retain raw allocation math.
        if self.has_footer_band() && children.len() >= 2 {
            let c = Constraints::new(w, w, footer_h, footer_h);
            cx.layout_child(children[1], c);
            cx.set_child_rect(children[1], RectF::new(0.0, header_h + body_h, w, footer_h));
        }

        let size = Size::new(w, h);
        LayoutResult::new(size, size)
    }

    /// Publishes the current scene scale for later layout and paints the header strip.
    ///
    /// Titles use per-slot clipping and baseline placement; separator cues reflect
    /// current hover/resize state and horizontal scroll domain. Descendants paint
    /// their own body, editors and footer through ordinary traversal.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[crate::core::widget_tree::NodeId]) {
        let theme = cx.theme;
        let header_h = self.header_height;

        // Store DPR for the next CMS geometry preparation.
        self.core.borrow_mut().scale_factor = cx.scene.scale_factor();

        // Header background — full strip width.
        let header_rect = RectF::new(rect.x, rect.y, rect.width, header_h);
        let bands = theme.data_view_band_recipe();
        if let Some(recipe) = &bands {
            cx.scene.push_gradient_rect(header_rect, 0.0, &recipe.header, LAYER_CONTENT, None);
            crate::widgets::section_surfaces::paint_header_rim(cx, header_rect, recipe.header_highlight, LAYER_CONTENT + 1);
        } else {
            cx.scene.push_rect(header_rect, theme.colors.list.header_background, LAYER_CONTENT, None);
        }

        // Collect slots, titles, scroll_x, and separator state in a
        // single core borrow.
        let core = self.core.borrow();
        let slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();
        let titles: Vec<_> = slots.iter().map(|s| core.column_titles.get(&s.column_id).cloned()).collect();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        drop(core);

        let font_size = theme.typography.font_size;
        // Match value-editor horizontal text insets.
        let text_padding = theme.data_view_text_padding();
        let title_style = theme.data_view_title_style();
        let header_text_color = if title_style.is_some() {
            theme.data_view_title_ink()
        } else {
            theme.colors.typography.secondary
        };
        let header_text_layer = if bands.is_some() { LAYER_CONTENT + 2 } else { LAYER_CONTENT };
        let separator_color = theme.colors.borders.default;

        // Header clip — constrains title text + separators to the
        // header strip. Per-slot clips below further constrain each
        // title to its column boundary.
        cx.scene.begin_clip(header_rect, None);
        let sf = cx.scene.scale_factor();
        let snapped_x = snap_to_physical(rect.x, sf);
        let slot_count = slots.len();

        for (i, (slot, title)) in slots.iter().zip(titles.iter()).enumerate() {
            // Scroll-domain-aware X: subtract scroll_x only for
            // scrollable columns; pinned columns ignore horizontal
            // scroll.
            let visual_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                snapped_x + slot.x - scroll_x
            } else {
                snapped_x + slot.x
            };

            // Separator X — snap in content space, then subtract
            // scroll_x for scrollable columns. Matches the per-slot
            // clip right edge for consistent rounding.
            let sep_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                snap_to_physical(snapped_x + slot.x + slot.width - 1.0, sf) - scroll_x
            } else {
                snap_to_physical(snapped_x + slot.x + slot.width - 1.0, sf)
            };

            // Per-slot clip — keeps long titles from overflowing into
            // adjacent columns. Right edge aligns with the separator X
            // so the title text never overlaps the separator pixel.
            let cell_clip_w = (sep_x - visual_x).max(0.0);
            cx.scene.begin_clip(RectF::new(visual_x, rect.y, cell_clip_w, header_h), None);

            if let Some(title) = title {
                let run = shape_stock_data_caption(cx.text_engine, title, title_style.as_ref()).unwrap_or_else(|| cx.text_engine.shape(title, font_size));
                // SPEC-HAL-092 §8A: canonical baseline placement. Header
                // height differs from row height but the rule is the same
                // — use ascent+descent, not run.height.
                let metrics = if theme.is_dark() { run.metrics() } else { cx.text_engine.font_metrics(font_size) };
                let baseline_y = rect.y + compute_control_text_baseline_y(header_h, metrics.ascent, metrics.descent, theme.typography.baseline_offset);
                let text_y = baseline_y - if title_style.is_some() { run.ascent } else { metrics.ascent };
                let text_x = visual_x + text_padding;
                cx.text_engine.draw(&run, text_x, text_y, header_text_color, header_text_layer, cx.scene);
            }

            cx.scene.end_clip();

            // Current pointer state selects separator width and color; omit the final edge.
            if i < slot_count - 1 {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                let (sep_width, sep_color) = if is_active {
                    (2.0, theme.colors.borders.focus)
                } else if is_hovered {
                    (2.0, theme.colors.borders.default)
                } else {
                    (1.0, separator_color)
                };
                cx.scene
                    .push_rect(RectF::new(sep_x, rect.y, sep_width, header_h), sep_color, LAYER_CONTENT + 1, None);
            }
        }

        cx.scene.end_clip();

        // Header bottom border — outside the header clip; full PE
        // width.
        let border_y = snap_to_physical(rect.y + header_h - 1.0, sf);
        cx.scene
            .push_rect(RectF::new(rect.x, border_y, rect.width, 1.0), separator_color, LAYER_CONTENT + 1, None);
    }

    /// Routes the existing column-resize and Target KeyDown navigation paths.
    ///
    /// Resize phases depend on the current state; Armed Move has no phase filter,
    /// while Dragging uses Target/Capture. Keyboard input handles row/column movement,
    /// Tab, activation and selection with its existing modifier/repeat behavior.
    /// Escape remains outside this handler.
    ///
    /// A handled result reports input consumption, not permission approval or a
    /// successful domain mutation. Framework focus and capture remain externally owned.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // Resize admission is branch-specific: Idle/Down/Armed Up use Target/Bubble,
        // Dragging Move/Up use Target/Capture, and Armed Move has no phase gate.
        // This handler does not roll back widths on Escape or clean resize state on blur.
        if let Event::Pointer(pe) = event {
            match pe.kind {
                // Pointer motion: hover, first captured delta, or continued resize.
                PointerEventKind::Move => match self.resize_state {
                    ResizeState::Idle => {
                        if phase != EventPhase::Target && phase != EventPhase::Bubble {
                            return false;
                        }

                        if cx.has_pointer_capture() {
                            return false;
                        }

                        let Some(rect) = cx.widget_global_rect() else {
                            return false;
                        };

                        let local_x = pe.global_pos.0 - rect.x;
                        let local_y = pe.global_pos.1 - rect.y;
                        let hit_sep = self.hit_test_separator(local_x, local_y);
                        let changed = {
                            let mut core = self.core.borrow_mut();
                            let changed = core.hovered_separator != hit_sep;
                            core.hovered_separator = hit_sep;
                            changed
                        };

                        if changed {
                            self.invalidate_separator_paint(cx);
                        }
                        if hit_sep.is_some() {
                            cx.request_cursor(CursorIcon::ColResize);
                        }
                        return false;
                    }
                    ResizeState::Armed {
                        column_id,
                        start_x,
                        initial_width,
                    } => {
                        // First motion requests capture, then applies the initial width delta.
                        self.resize_state = ResizeState::Dragging {
                            column_id,
                            start_x,
                            initial_width,
                        };
                        cx.capture_pointer(PointerButton::Primary);

                        let delta_x = pe.global_pos.0 - start_x;
                        let new_width = initial_width + delta_x;
                        self.apply_column_width(column_id, new_width);
                        cx.invalidate_layout();
                        if let Some(body_id) = self.core.borrow().body_widget_id {
                            cx.invalidate_layout_by_id(body_id);
                        }
                        cx.request_continuous_frames();
                        cx.request_cursor(CursorIcon::ColResize);
                        return true;
                    }
                    ResizeState::Dragging {
                        column_id,
                        start_x,
                        initial_width,
                    } => {
                        if phase != EventPhase::Capture && phase != EventPhase::Target {
                            return false;
                        }

                        let delta_x = pe.global_pos.0 - start_x;
                        let new_width = initial_width + delta_x;
                        self.apply_column_width(column_id, new_width);
                        cx.invalidate_layout();
                        if let Some(body_id) = self.core.borrow().body_widget_id {
                            cx.invalidate_layout_by_id(body_id);
                        }
                        cx.request_continuous_frames();
                        cx.request_cursor(CursorIcon::ColResize);
                        return true;
                    }
                },
                // Primary Down may arm a separator after the existing phase/capture guards.
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }

                    if !matches!(self.resize_state, ResizeState::Idle) {
                        return false;
                    }

                    if phase != EventPhase::Target && phase != EventPhase::Bubble {
                        return false;
                    }

                    if cx.has_pointer_capture() {
                        return false;
                    }

                    let Some(rect) = cx.widget_global_rect() else {
                        return false;
                    };

                    let local_x = pe.global_pos.0 - rect.x;
                    let local_y = pe.global_pos.1 - rect.y;
                    let Some(column_id) = self.hit_test_separator(local_x, local_y) else {
                        return false;
                    };

                    let initial_width = self.get_column_width(column_id).unwrap_or(100.0);
                    self.resize_state = ResizeState::Armed {
                        column_id,
                        start_x: pe.global_pos.0,
                        initial_width,
                    };
                    self.core.borrow_mut().active_resize_separator = Some(column_id);
                    self.invalidate_separator_paint(cx);
                    cx.request_cursor(CursorIcon::ColResize);
                    return true;
                }
                // Primary Up commits the current width and retires matching resize state.
                PointerEventKind::Up => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    match self.resize_state {
                        ResizeState::Dragging { .. } => {
                            if phase == EventPhase::Capture || phase == EventPhase::Target {
                                cx.release_pointer();
                                self.finalize_resize();
                                self.invalidate_separator_paint(cx);
                                return true;
                            }
                            return false;
                        }
                        ResizeState::Armed { .. } => {
                            if phase == EventPhase::Target || phase == EventPhase::Bubble {
                                self.finalize_resize();
                                self.invalidate_separator_paint(cx);
                                return true;
                            }
                            return false;
                        }
                        ResizeState::Idle => {
                            return false;
                        }
                    }
                }
                // Other pointer kinds continue through ordinary routing.
                _ => return false,
            }
        }

        // Keyboard navigation below accepts Target KeyDown only.
        if phase != EventPhase::Target {
            return false;
        }

        let Event::Key(key) = event else {
            return false;
        };

        if !key.is_down {
            return false;
        }

        // Bands handle recursive expand/collapse, child/parent focus and Shift ranges.
        // Topology changes use the existing HTS paths; focus requests use the permission gate.
        let band_focus = {
            let core = self.core.borrow();
            core.selection.focus_key.filter(|&k| core.is_section_row(k))
        };
        if let Some(focus_id) = band_focus {
            let recursive = key.modifiers.ctrl || key.modifiers.meta;
            let is_expand_key = matches!(key.key_code, KeyCode::Right | KeyCode::Character('l'));
            let is_collapse_key = matches!(key.key_code, KeyCode::Left | KeyCode::Character('h'));

            if is_expand_key && recursive {
                let changed = {
                    let core = self.core.borrow_mut();
                    core.cms.hts_mut().expand_subtree_by_id(focus_id)
                };
                if changed {
                    let mut core = self.core.borrow_mut();
                    request_scroll_to_focus(&mut core);
                    drop(core);
                    cx.invalidate_layout();
                    return true;
                }
                return false;
            }

            if is_collapse_key && recursive {
                let changed = {
                    let core = self.core.borrow_mut();
                    core.cms.hts_mut().collapse_subtree_by_id(focus_id)
                };
                if changed {
                    let mut core = self.core.borrow_mut();
                    request_scroll_to_focus(&mut core);
                    drop(core);
                    cx.invalidate_layout();
                    return true;
                }
                return false;
            }

            if is_expand_key {
                // Snapshot the visible topology, then release it before mutation.
                let snap = {
                    let core = self.core.borrow_mut();
                    let visible = core.cms.hts_mut().visible_rows();
                    visible.iter().position(|vr| vr.node_id == focus_id).map(|vi| {
                        let vr = &visible[vi];
                        let child_id = if vr.has_children && vr.expanded && vi + 1 < visible.len() {
                            Some(visible[vi + 1].node_id)
                        } else {
                            None
                        };
                        (vr.has_children, vr.expanded, child_id)
                    })
                };
                if let Some((has_children, expanded, child_id)) = snap {
                    if has_children && !expanded {
                        {
                            let mut core = self.core.borrow_mut();
                            core.cms.hts_mut().expand_by_id(focus_id);
                            request_scroll_to_focus(&mut core);
                        }
                        cx.invalidate_layout();
                        return true;
                    } else if let Some(child) = child_id {
                        let action = if key.modifiers.shift {
                            OrderedSelectionAction::ExtendTo { key: child }
                        } else {
                            OrderedSelectionAction::FocusTo { key: child }
                        };
                        let mut core = self.core.borrow_mut();
                        core.dispatch_intent(PEIntent::Selection(action));
                        request_scroll_to_focus(&mut core);
                        drop(core);
                        cx.invalidate_layout();
                        return true;
                    }
                }
                return false;
            }

            if is_collapse_key {
                // Snapshot and release the current parent/expansion context before mutation.
                let snap = {
                    let core = self.core.borrow_mut();
                    let visible = core.cms.hts_mut().visible_rows();
                    visible.iter().position(|vr| vr.node_id == focus_id).map(|vi| {
                        let vr = &visible[vi];
                        let parent_id = if vr.depth > 0 {
                            let target_depth = vr.depth - 1;
                            (0..vi).rev().find(|&j| visible[j].depth == target_depth).map(|j| visible[j].node_id)
                        } else {
                            None
                        };
                        (vr.expanded, parent_id)
                    })
                };
                if let Some((expanded, parent_id)) = snap {
                    if expanded {
                        {
                            let mut core = self.core.borrow_mut();
                            core.cms.hts_mut().collapse_by_id(focus_id);
                            request_scroll_to_focus(&mut core);
                        }
                        cx.invalidate_layout();
                        return true;
                    } else if let Some(parent) = parent_id {
                        let action = if key.modifiers.shift {
                            OrderedSelectionAction::ExtendTo { key: parent }
                        } else {
                            OrderedSelectionAction::FocusTo { key: parent }
                        };
                        let mut core = self.core.borrow_mut();
                        core.dispatch_intent(PEIntent::Selection(action));
                        request_scroll_to_focus(&mut core);
                        drop(core);
                        cx.invalidate_layout();
                        return true;
                    }
                }
                return false;
            }
            // Not a tree-nav key on a band — fall through to other
            // handlers below.
        }

        // Column arrows use current display slot order without wrapping.
        if matches!(key.key_code, KeyCode::Left | KeyCode::Right) {
            let direction: i32 = if key.key_code == KeyCode::Left { -1 } else { 1 };
            let target_col = {
                let core = self.core.borrow();
                next_column(&core, direction)
            };
            if let Some(column_id) = target_col {
                self.core.borrow_mut().dispatch_intent(PEIntent::Column(ColumnIntent::To { column_id }));
                cx.invalidate_layout();
                return true;
            }
            return false;
        }

        // Enter/i requests current-row activation; Space toggles focused selection.
        // SPEC-HAL-328 FORBID-KBD-ESCAPE-SEMANTICS leaves Escape transitions with framework keyboard authority.
        // Escape is deliberately not interpreted here.
        let is_activate = matches!(key.key_code, KeyCode::Enter) || matches!(key.key_code, KeyCode::Character('i'));
        if is_activate {
            let Some(row_id) = self.core.borrow().selection.focus_key else {
                return false;
            };

            self.core.borrow_mut().dispatch_intent(PEIntent::Activate { row_id });
            cx.invalidate_layout();
            return true;
        }

        if matches!(key.key_code, KeyCode::Space) {
            let has_focus = self.core.borrow().selection.focus_key.is_some();
            if !has_focus {
                return false;
            }

            self.core
                .borrow_mut()
                .dispatch_intent(PEIntent::Selection(OrderedSelectionAction::ToggleFocused));
            cx.invalidate_layout();
            return true;
        }

        // Tab/Shift+Tab step within a row, then consult the two implemented boundary
        // preferences. Ctrl/Meta/Alt combinations remain available to other owners.
        if matches!(key.key_code, KeyCode::Tab) {
            if key.modifiers.ctrl || key.modifiers.meta || key.modifiers.alt {
                return false;
            }

            // SPEC-HAL-260A INV-PE-TAB-PE-DRIVEN keeps unmodified Tab and Shift+Tab on the editor's cell traversal path.
            let direction: i32 = if key.modifiers.shift { -1 } else { 1 };

            // Snapshot navigation context under a single borrow.
            let (focus_key, current_col, nav_cols, cur_row_idx, total_rows, p_row_end, p_last_cell) = {
                let core = self.core.borrow();
                let focus_key = core.selection.focus_key;
                let current_col = core.cms.focus().col_id();
                let nav_cols = focus_key.map(|rk| core.navigable_columns_for_row(rk)).unwrap_or_default();
                let total_rows = core.cms.hts().len();
                let cur_row_idx = focus_key.and_then(|k| core.cms.hts().index_of(k));
                let p_row_end = core.policy.tab_at_row_end;
                let p_last_cell = core.policy.tab_at_last_cell;
                (focus_key, current_col, nav_cols, cur_row_idx, total_rows, p_row_end, p_last_cell)
            };

            // No current row or no cell columns: consume without movement.
            // SPEC-HAL-126 INV-F8 keeps this Tab in the editor even when there is no cell target.
            let Some(_focus_key) = focus_key else {
                return true;
            };

            if nav_cols.is_empty() {
                return true;
            }

            // Missing or stale column focus clamps to the direction's edge column.
            let col_pos = current_col.and_then(|c| nav_cols.iter().position(|x| *x == c));

            if col_pos.is_none() {
                let target = if direction > 0 { nav_cols[0] } else { nav_cols[nav_cols.len() - 1] };
                self.core.borrow_mut().dispatch_intent(PEIntent::Column(ColumnIntent::To { column_id: target }));
                cx.invalidate_layout();
                return true;
            }

            let col_pos = col_pos.unwrap();

            // Within-row column step?
            let can_step_within_row = if direction > 0 { col_pos + 1 < nav_cols.len() } else { col_pos > 0 };
            if can_step_within_row {
                let new_col = if direction > 0 { nav_cols[col_pos + 1] } else { nav_cols[col_pos - 1] };
                self.core
                    .borrow_mut()
                    .dispatch_intent(PEIntent::Column(ColumnIntent::To { column_id: new_col }));
                cx.invalidate_layout();
                return true;
            }

            // Row-end (forward) or row-start (backward). Consult policy.
            let can_step_row = match (cur_row_idx, direction) {
                (Some(i), d) if d > 0 && i + 1 < total_rows => true,
                (Some(i), d) if d < 0 && i > 0 => true,
                _ => false,
            };

            if can_step_row {
                match p_row_end {
                    TabRowEnd::StayInRow => {
                        // Consume without movement.
                        return true;
                    }
                    TabRowEnd::WrapToNextRow => {
                        let action = if direction > 0 {
                            OrderedSelectionAction::FocusNext
                        } else {
                            OrderedSelectionAction::FocusPrevious
                        };
                        self.core.borrow_mut().dispatch_intent(PEIntent::Selection(action));

                        // Re-read focus_key to discover the new row,
                        // then column-reset.
                        let (new_row, new_col) = {
                            let core = self.core.borrow();
                            let new_row = core.selection.focus_key;
                            let new_col = new_row.and_then(|r| {
                                let nc = core.navigable_columns_for_row(r);
                                if direction > 0 { nc.first().copied() } else { nc.last().copied() }
                            });
                            (new_row, new_col)
                        };
                        if new_row.is_some() {
                            if let Some(c) = new_col {
                                self.core.borrow_mut().dispatch_intent(PEIntent::Column(ColumnIntent::To { column_id: c }));
                            }
                            let mut core = self.core.borrow_mut();
                            request_scroll_to_focus(&mut core);
                            drop(core);
                        }

                        cx.invalidate_layout();
                        return true;
                    }
                }
            }

            // PE's overall last (forward) or first (backward) cell.
            match p_last_cell {
                TabBoundary::NoOp => {
                    return true;
                }
                TabBoundary::WrapToFirstCell => {
                    // A stale focus can reach this branch without any current rows.
                    if total_rows == 0 {
                        return true;
                    }

                    let target_row_idx = if direction > 0 { 0 } else { total_rows - 1 };
                    // The preceding nonempty-row guard makes this index lookup bounded.
                    let target_row = self.core.borrow().cms.hts().key_at(target_row_idx);
                    let new_col = {
                        let core = self.core.borrow();
                        let nc = core.navigable_columns_for_row(target_row);
                        if direction > 0 { nc.first().copied() } else { nc.last().copied() }
                    };

                    self.core
                        .borrow_mut()
                        .dispatch_intent(PEIntent::Selection(OrderedSelectionAction::Select { key: target_row }));
                    if let Some(c) = new_col {
                        self.core.borrow_mut().dispatch_intent(PEIntent::Column(ColumnIntent::To { column_id: c }));
                    }
                    let mut core = self.core.borrow_mut();
                    request_scroll_to_focus(&mut core);
                    drop(core);
                    cx.invalidate_layout();
                    return true;
                }
            }
        }

        // Page size from cached body_height. Falls back to 10 when
        // body_height hasn't been populated yet (pre-first-layout edge
        // case during programmatic event injection).
        let page_size = {
            let core = self.core.borrow();
            let rh = core.cms.hts().row_height();
            if rh > 0.0 && self.body_height > 0.0 {
                (self.body_height / rh).floor().max(1.0) as isize
            } else {
                10
            }
        };

        // Shift extends a range; Ctrl/Meta moves focus without replacing selection.
        // Plain movement is followed by Select for the resulting row, including bands.
        let action: OrderedSelectionAction<u64> = match key.key_code {
            KeyCode::Up if key.modifiers.shift => OrderedSelectionAction::ExtendPrevious,
            KeyCode::Up if key.modifiers.ctrl || key.modifiers.meta => OrderedSelectionAction::MoveFocusPrevious,
            KeyCode::Up => OrderedSelectionAction::FocusPrevious,

            KeyCode::Down if key.modifiers.shift => OrderedSelectionAction::ExtendNext,
            KeyCode::Down if key.modifiers.ctrl || key.modifiers.meta => OrderedSelectionAction::MoveFocusNext,
            KeyCode::Down => OrderedSelectionAction::FocusNext,

            KeyCode::Home if key.modifiers.shift => OrderedSelectionAction::ExtendFirst,
            KeyCode::Home if key.modifiers.ctrl || key.modifiers.meta => OrderedSelectionAction::MoveFocusFirst,
            KeyCode::Home => OrderedSelectionAction::FocusFirst,

            KeyCode::End if key.modifiers.shift => OrderedSelectionAction::ExtendLast,
            KeyCode::End if key.modifiers.ctrl || key.modifiers.meta => OrderedSelectionAction::MoveFocusLast,
            KeyCode::End => OrderedSelectionAction::FocusLast,

            KeyCode::PageUp if key.modifiers.shift => OrderedSelectionAction::ExtendPage { delta: -page_size },
            KeyCode::PageUp => OrderedSelectionAction::FocusPage { delta: -page_size },

            KeyCode::PageDown if key.modifiers.shift => OrderedSelectionAction::ExtendPage { delta: page_size },
            KeyCode::PageDown => OrderedSelectionAction::FocusPage { delta: page_size },

            _ => return false,
        };

        // Dispatch the focus/selection request, retain plain select-follows-focus,
        // then queue reveal before releasing the borrow and invalidating Layout.
        let was_plain_focus = matches!(
            action,
            OrderedSelectionAction::FocusPrevious
                | OrderedSelectionAction::FocusNext
                | OrderedSelectionAction::FocusFirst
                | OrderedSelectionAction::FocusLast
                | OrderedSelectionAction::FocusPage { .. }
        );

        let mut core = self.core.borrow_mut();
        core.dispatch_intent(PEIntent::Selection(action));
        if was_plain_focus {
            if let Some(new_focus) = core.selection.focus_key {
                core.dispatch_intent(PEIntent::Selection(OrderedSelectionAction::Select { key: new_focus }));
            }
        }

        request_scroll_to_focus(&mut core);
        drop(core);

        cx.invalidate_layout();
        true
    }

    /// Returns the facade's stable retained widget identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns `true`, allowing ordinary framework focus admission.
    fn focusable(&self) -> bool {
        true
    }

    /// Defines a focus scope for the existing cell-navigation and editor descendants.
    fn defines_focus_scope(&self) -> bool {
        true
    }

    /// Marks the shared presentation state focused and requests Layout.
    fn on_focus(&mut self, cx: &mut EventContext) {
        self.core.borrow_mut().focused = true;
        cx.invalidate_layout();
    }

    /// Marks the shared presentation state unfocused and requests Layout.
    ///
    /// It does not end an edit session, finalize resize or clear resize state.
    fn on_blur(&mut self, cx: &mut EventContext) {
        // SPEC-HAL-260A INV-PE-SOVEREIGNTY observes framework focus here and leaves the edit session alone.
        self.core.borrow_mut().focused = false;
        cx.invalidate_layout();
    }

    /// Returns the diagnostic type name `PropertyEditor`.
    fn debug_type_name(&self) -> &'static str {
        "PropertyEditor"
    }
}

impl WidgetDowncast for PropertyEditor {
    /// Exposes this facade for immutable concrete-type downcasting.
    fn as_any(&self) -> &dyn Any {
        self
    }

    /// Exposes this facade for mutable concrete-type downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
