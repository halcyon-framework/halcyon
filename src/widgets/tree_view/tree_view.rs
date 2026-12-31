// TreeView facade: shared CMS/HTS configuration, header layout/paint,
// deferred topology input and column resize. Rows belong to TreeViewBody.
// INV-TV-1 / INV-TV-2: topology and expansion remain in the shared HTS.

use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use crate::{
    core::{
        event::{CursorIcon, Event, EventPhase, KeyCode, KeyEvent, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        ordered_selection::{OrderedIndex, OrderedSelectionAction, OrderedSelectionState, SelectionMode, reduce_ordered_selection},
        paint::LAYER_CONTENT,
        scroll_container::HorizontalScrollLink,
        widget::{EventContext, LayoutContext, PaintContext, UpdateContext, Widget},
    },
    engines::{
        cell_mechanics::CellMechanicsSubstrate,
        cell_source::CellSource,
        hierarchical::{HierarchicalTabularSubstrate, HtsOwnership, NodeMeta, SharedHts, VisibleRow},
    },
    model::tabular::row_expansion::{ExpandedHeightPolicy, ExpansionPolicy},
    utils::id::WidgetInternalId,
    widgets::{
        cell_editor_factory::DefaultCellEditorFactory,
        tabular_view::{
            column::{ColumnId, ColumnModel, ColumnScrollDomain},
            header::shape_stock_data_caption,
            row::RowId,
        },
    },
};

use super::{
    body::{TREE_INDENT_STEP, TreeTopologyIntent, TreeViewBody, TreeViewCore, emit_activation, tree_label_inset},
    footer::TreeViewFooter,
};

const DEFAULT_HEADER_HEIGHT: f32 = 24.0;
const DEFAULT_ROW_HEIGHT: f32 = 24.0;

// Compute the current focused row's fixed-height reveal request.
// Stop for absent focus, nonpositive height or an unresolved visible index;
// requested_scroll_y is applied by the existing scroll owner.
pub(crate) fn request_scroll_to_focus(core: &mut TreeViewCore) {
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
    // SPEC-PM-017: f32 shim — reveal math converts with the rung-3
    // request channel.
    let scroll_y = core.cms.hts().scroll_offset() as f32;
    let viewport_h = core.cms.hts().viewport_height();

    if row_top < scroll_y {
        core.requested_scroll_y = Some(row_top);
    } else if row_bottom > scroll_y + viewport_h {
        core.requested_scroll_y = Some(row_bottom - viewport_h);
    }
}

// Keep row-axis focus on a visible identity after topology changes.
// Choose a visible ancestor or the first row. FocusTo adjusts focus/anchors,
// not selected keys (INV-NO-SELECTION-MUTATION).
pub(crate) fn ensure_focus_visible(core: &mut TreeViewCore, visible_rows: &[VisibleRow]) {
    let focus_id = match core.selection.focus_key {
        Some(id) => id,
        None => return,
    };

    // Retain a focus identity that is already in the current visible projection.
    if visible_rows.iter().any(|vr| vr.node_id == focus_id) {
        return;
    }

    // Resolve each node and parent association before checking the ancestor.
    let mut current_id = focus_id;
    loop {
        let phys = match core.cms.hts().topology().index_for_id(current_id) {
            Some(p) => p,
            None => break,
        };

        let parent_phys = match core.cms.hts().topology().node_meta(phys).and_then(|m| m.parent_index) {
            Some(p) => p,
            None => break,
        };

        let parent_id = core.cms.hts().topology().node_id(parent_phys);
        if visible_rows.iter().any(|vr| vr.node_id == parent_id) {
            let core_ref = &mut *core;
            reduce_ordered_selection(&mut core_ref.selection, OrderedSelectionAction::FocusTo { key: parent_id }, &*core_ref.cms.hts());
            return;
        }

        current_id = parent_id;
    }

    // No visible ancestor remains; use the first currently visible identity.
    if let Some(first) = visible_rows.first() {
        let first_id = first.node_id;
        let core_ref = &mut *core;
        reduce_ordered_selection(&mut core_ref.selection, OrderedSelectionAction::FocusTo { key: first_id }, &*core_ref.cms.hts());
    }
}

// Half-width for the existing column-separator x-distance check.
pub(super) const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ResizeSeparatorHit {
    column_id: ColumnId,
}

// Resize lineage is Idle -> Armed -> Dragging; finish/cancel returns to Idle.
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

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TreeViewColumnProbeEntry {
    pub column_id:            ColumnId,
    pub display_index:        usize,
    pub visible:              bool,
    pub resizable:            bool,
    pub reorderable:          bool,
    pub scroll_domain:        ColumnScrollDomain,
    pub preferred_width:      f32,
    pub resolved_x_offset:    Option<f32>,
    pub resolved_width:       Option<f32>,
    pub min_width:            f32,
    pub max_width:            Option<f32>,
    pub separator_x_content:  Option<f32>,
    pub separator_x_viewport: Option<f32>,
}

#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TreeViewStructuralProbeEntry {
    pub widget_id:                   u64,
    pub root_rect:                   RectF,
    pub header_rect:                 RectF,
    pub body_rect:                   RectF,
    pub footer_rect:                 RectF,
    pub horizontal_scroll_offset:    f32,
    pub vertical_scroll_offset:      f32,
    pub resize_state:                &'static str,
    pub active_resize_separator:     Option<ColumnId>,
    pub hovered_separator:           Option<ColumnId>,
    pub pointer_in_expansion_region: bool,
    pub selected_node_ids:           Vec<u64>,
    pub focused_node:                Option<u64>,
    pub expanded_node_ids:           Vec<u64>,
}

/// Composite hierarchical view with one shared core, CMS/HTS and ordered selection.
///
/// [`Self::new`] creates an internal substrate; [`Self::with_hts`] uses the
/// supplied shared identity. The facade and body share the same core, while HTS
/// retains topology, expansion, column geometry and visible ordering. Selection
/// starts in Multi mode and uses stable `NodeMeta::node_id` keys.
///
/// Use [`crate::core::composition::tree_view`] for ordinary closed mounting.
/// Low-level body/footer constructors create parts without mounting them; they
/// do not replace that recipe. Header painting and column resize belong to this
/// facade; row painting and pointer selection belong to the body.
///
/// Direct setters and raw guards do not invalidate a WidgetTree. Callers retain
/// lawful scheduling and semantic consistency, and must release shared RefCell
/// guards before incompatible borrows or framework work. HAL371 activation emits
/// a qualified live-leaf identity for deferred consumer revalidation, separately
/// from selection and application domain execution.
pub struct TreeView {
    id:                    WidgetInternalId,
    core:                  Rc<RefCell<TreeViewCore>>,
    // Same SharedHts as core.cms; accessors borrow this identity directly.
    // ownership records constructor choice, not a second topology owner.
    hts:                   SharedHts,
    ownership:             HtsOwnership,
    header_height:         f32,
    visible_header_height: f32,
    header_visible:        bool,
    footer_height:         f32,
    footer_taken:          bool,
    resize_state:          ResizeState,
    // Layout caches for header paint, auto-size and page navigation.
    body_font:             crate::core::text_engine::UiText,
    header_title_style:    Option<crate::core::text_engine::UiText>,
    tree_title_padding:    f32,
    data_title_padding:    f32,
    body_height:           f32,
    body_width:            f32,
}

impl TreeView {
    /// Creates a fresh TreeView with an internally constructed shared HTS.
    ///
    /// Initial state uses Multi selection, a `24.0` header, `0.0` footer and `14.0`
    /// font-size cache, with no activation callback. Layout replaces theme-derived
    /// caches. [`Self::hts_handle`] exposes the same internal substrate identity.
    pub fn new() -> Self {
        let hts: SharedHts = Rc::new(RefCell::new(HierarchicalTabularSubstrate::new()));
        Self::with_handle(hts, HtsOwnership::Internal)
    }

    /// Creates a TreeView over the supplied `hts`, recording external construction.
    ///
    /// The given handle is shared unchanged with CMS and the facade's accessors;
    /// this constructor does not clone the topology into another substrate.
    /// Other facade defaults match [`Self::new`].
    pub fn with_hts(hts: SharedHts) -> Self {
        Self::with_handle(hts, HtsOwnership::External)
    }

    // Build both constructor paths around the same handle, mechanics and shared core.
    fn with_handle(hts: SharedHts, ownership: HtsOwnership) -> Self {
        let link = HorizontalScrollLink::new();
        let freeze = Rc::new(Cell::new(false));
        // SPEC-HAL-337 INV-337-O1 (draft) clones the handle to the same substrate.
        let mut cms = CellMechanicsSubstrate::new(Rc::clone(&hts));
        cms.set_editor_factory(Box::new(DefaultCellEditorFactory::new()));

        Self {
            id: WidgetInternalId::new(),
            core: Rc::new(RefCell::new(TreeViewCore {
                node_checks: Default::default(),
                activation_callback: None,
                activation_press: None,
                cms,
                tree_column_id: None,
                column_titles: HashMap::new(),
                selection: OrderedSelectionState::new(SelectionMode::Multi),
                selection_drag_anchor: None,
                selection_drag_active: false,
                selection_drag_last: None,
                hovered_separator: None,
                active_resize_separator: None,
                hovered_node: None,
                horizontal_scroll_link: Some(link),
                horizontal_scroll_freeze: Some(freeze),
                focused: false,
                body_widget_id: None,
                requested_scroll_y: None,
                scale_factor: 1.0,
                indent_step: TREE_INDENT_STEP,
                layout_configuration: 0,
                row_widget_factory: None,
                cell_source: None,
                topology_intents: Vec::new(),
                bool_proposals: Vec::new(),
                bool_source_epoch: 0,
                bool_reset: false,
                bool_refresh_requested: false,
            })),
            hts,
            ownership,
            header_height: DEFAULT_HEADER_HEIGHT,
            visible_header_height: DEFAULT_HEADER_HEIGHT,
            header_visible: true,
            footer_height: 0.0,
            footer_taken: false,
            resize_state: ResizeState::Idle,
            body_font: crate::core::text_engine::UiText::new(14.0, None),
            header_title_style: None,
            tree_title_padding: 6.0,
            data_title_padding: 6.0,
            body_height: 0.0,
            body_width: 0.0,
        }
    }

    /// Creates a body part sharing this TreeView's core, without mounting it.
    ///
    /// Ordinary closed composition creates and wires this part automatically. This
    /// low-level constructor has no one-shot guard; creating a part is not tree
    /// assembly or a grant of independent scrolling/input ownership.
    pub fn create_body_widget(&self) -> TreeViewBody {
        TreeViewBody::new(self.core.clone())
    }

    /// Stores raw footer height `h` and advances the layout-configuration counter.
    ///
    /// `0.0` gives the footer zero allocated height; it does not remove its widget.
    /// No range validation or WidgetTree invalidation is performed here.
    pub fn set_footer_height(&mut self, h: f32) {
        self.footer_height = h;
        let mut core = self.core.borrow_mut();
        core.layout_configuration = core.layout_configuration.saturating_add(1);
    }

    /// Selects the last resolved header height (initially 24 units) when visible,
    /// and zero otherwise.
    ///
    /// Advances the layout-configuration counter without removing the owning
    /// composite or its body. A hidden header leaves the body at the top edge.
    /// This setter requests no tree invalidation.
    pub fn set_header_visible(&mut self, visible: bool) {
        self.header_visible = visible;
        self.header_height = if visible { self.visible_header_height } else { 0.0 };
        let mut core = self.core.borrow_mut();
        core.layout_configuration = core.layout_configuration.saturating_add(1);
    }

    /// Returns whether the header is shown.
    pub fn header_visible(&self) -> bool {
        self.header_visible
    }

    /// Replaces the single HAL371 live-leaf activation callback without invoking it.
    ///
    /// Receives stable `NodeMeta::node_id` after event/core/HTS qualification borrows
    /// end: either a focused visible leaf's fresh routed Target Enter Down, or the
    /// body's matching qualified primary leaf release. Selection/range operations,
    /// parents, disclosure and canceled or invalid presses do not emit this output.
    /// Without a callback, ordinary selection-click behavior is preserved.
    ///
    /// The callback may enqueue the ID for deferred consumer handling. Revalidate its
    /// domain association at that legal boundary; do not reenter tree mutation or
    /// execute application effects during dispatch. Framework focus, input policy
    /// and Capture still qualify delivery; registration grants none of them.
    pub fn set_activation_callback<F>(&mut self, callback: F)
    where
        F: FnMut(u64) + 'static,
    {
        // End the replacement borrow before dropping the previous captured user state.
        let previous = self.core.borrow_mut().activation_callback.replace(Box::new(callback));
        drop(previous);
    }

    /// Whether hierarchy rows reserve real node checkboxes (true by default).
    pub fn node_checks_visible(&self) -> bool {
        self.core.borrow().node_checks.visible
    }

    /// Show or hide node check controls without changing their checked IDs.
    ///
    /// Equal projection is inert. As with other TreeView configuration, the
    /// caller schedules retained layout; normal Update also carries this change
    /// to the current body. No focus, selection or application action is emitted.
    pub fn set_node_checks_visible(&mut self, visible: bool) {
        let mut core = self.core.borrow_mut();

        if core.node_checks.visible == visible {
            return;
        }

        core.node_checks.visible = visible;
        core.node_checks.dirty = true;
        core.node_checks.geometry_dirty = true;
        core.layout_configuration = core.layout_configuration.saturating_add(1);
    }

    /// Read one stable node mark, independently of selection or visibility.
    /// An ID absent from the current topology is never checked.
    pub fn is_node_checked(&self, node_id: u64) -> bool {
        let core = self.core.borrow();
        core.node_checks.checked.contains(&node_id) && core.cms.hts().topology().index_for_id(node_id).is_some()
    }

    /// Copy the current checked stable IDs in ascending order, including collapsed nodes.
    pub fn checked_node_ids(&self) -> Vec<u64> {
        let core = self.core.borrow();
        let hts = core.cms.hts();
        core.node_checks
            .checked
            .iter()
            .copied()
            .filter(|id| hts.topology().index_for_id(*id).is_some())
            .collect()
    }

    /// Silently project one existing node mark; return whether membership changed.
    ///
    /// Missing IDs and equal values return false. The caller schedules retained
    /// body work; the normal body Update/Layout path synchronizes real controls.
    pub fn set_node_checked(&mut self, node_id: u64, checked: bool) -> bool {
        let mut core = self.core.borrow_mut();
        core.reconcile_node_checks();

        // Silent projection still requires a current topology member.
        if core.cms.hts().topology().index_for_id(node_id).is_none() {
            return false;
        }

        let changed = if checked {
            core.node_checks.checked.insert(node_id)
        } else {
            core.node_checks.checked.remove(&node_id)
        };
        core.node_checks.dirty |= changed;

        changed
    }

    /// Silently clear all current node marks, returning whether any mark changed.
    /// Uses the same caller-scheduled body reconciliation as set_node_checked.
    pub fn clear_node_checks(&mut self) -> bool {
        let mut core = self.core.borrow_mut();
        core.reconcile_node_checks();
        let changed = !core.node_checks.checked.is_empty();

        core.node_checks.checked.clear();
        core.node_checks.dirty |= changed;

        changed
    }

    /// Replace the single user-check callback without invoking it.
    ///
    /// A qualified Checkbox change publishes its original stable ID and resulting
    /// state once, after shared borrows end. Programmatic projection is silent.
    /// Enqueue domain work for the application's ordinary command boundary.
    pub fn set_node_check_callback<F: FnMut(u64, bool) + 'static>(&mut self, callback: F) {
        let previous = self.core.borrow_mut().node_checks.callback.replace(Box::new(callback));
        drop(previous);
    }

    /// Creates the single footer part sharing this core, without mounting it.
    ///
    /// Ordinary closed composition obtains this part automatically as the facade's
    /// second child after ScrollArea. Supply an unassembled TreeView to that recipe.
    ///
    /// # Panics
    /// Panics if a footer has already been created for this TreeView.
    pub fn create_footer_widget(&mut self) -> TreeViewFooter {
        assert!(!self.footer_taken, "create_footer_widget() called more than once");
        self.footer_taken = true;
        TreeViewFooter::new(self.core.clone())
    }

    /// Clones the current horizontal scroll link used to align header and body.
    ///
    /// Ordinary composition wires this same link into ScrollArea. If the stored
    /// link is absent, returns a default link; this accessor mounts or wires nothing.
    pub fn horizontal_scroll_link(&self) -> HorizontalScrollLink {
        self.core.borrow().horizontal_scroll_link.clone().unwrap_or_default()
    }

    /// Clones the horizontal-freeze flag used during column resize.
    ///
    /// Ordinary composition supplies it to ScrollArea. If absent, returns a fresh
    /// `false` flag. Reading the flag does not acquire capture or freeze another owner.
    pub fn horizontal_scroll_freeze(&self) -> Rc<Cell<bool>> {
        self.core.borrow().horizontal_scroll_freeze.clone().unwrap_or_else(|| Rc::new(Cell::new(false)))
    }

    /// Replaces source topology with `nodes`, resetting parent nodes to expanded.
    ///
    /// The shared HTS updates its existing topology/revision state. Nodes must have
    /// unique stable IDs and satisfy the topology's preorder requirements. The facade
    /// adds no validation or WidgetTree invalidation.
    ///
    /// # Panics
    /// In debug builds, existing topology checks panic on duplicate IDs or an
    /// invalid preorder.
    pub fn set_tree_data(&mut self, nodes: Vec<NodeMeta>) {
        let mut core = self.core.borrow_mut();
        core.cms.hts_mut().set_tree_data(nodes);
        core.reconcile_node_checks();
    }

    /// Replaces the shared HTS column model with `model`.
    ///
    /// The substrate invalidates its column geometry and advances its broad
    /// revision. This facade requests no WidgetTree invalidation.
    pub fn set_columns(&mut self, model: ColumnModel) {
        let mut core = self.core.borrow_mut();
        core.cms.hts_mut().set_columns(model);
        core.layout_configuration = core.layout_configuration.saturating_add(1);
    }

    /// Stores `column_id` as the tree column and advances layout configuration.
    ///
    /// That role selects indentation, disclosure, guides and node labels; other
    /// columns use their ordinary cells. The ID is stored without checking that it
    /// exists in the column model, and no tree invalidation is requested.
    pub fn set_tree_column(&mut self, column_id: ColumnId) {
        let mut core = self.core.borrow_mut();
        core.tree_column_id = Some(column_id);
        core.layout_configuration = core.layout_configuration.saturating_add(1);
    }

    /// Stores or replaces the header title for `column_id` and advances layout
    /// configuration.
    ///
    /// The supplied ID/text are retained without validating column membership.
    /// Callers own any required tree invalidation.
    pub fn set_column_title(&mut self, column_id: ColumnId, title: impl Into<String>) {
        let mut core = self.core.borrow_mut();
        core.column_titles.insert(column_id, title.into());
        core.layout_configuration = core.layout_configuration.saturating_add(1);
    }

    /// Requests a uniform row height through the shared HTS and advances its broad
    /// revision.
    ///
    /// The existing substrate row-height operation handles `height`; this delegate
    /// adds no validation or WidgetTree invalidation.
    pub fn set_row_height(&mut self, height: f32) {
        self.core.borrow_mut().cms.hts_mut().set_row_height(height);
    }

    /// Expands a parent at physical source `row_index`.
    ///
    /// This index is neither a stable node ID nor a visible-row index. An invalid
    /// index or leaf leaves topology unchanged, while HTS still increments its broad
    /// revision. This direct operation requests no tree invalidation.
    pub fn expand(&mut self, row_index: usize) {
        self.core.borrow_mut().cms.hts_mut().expand(row_index);
    }

    /// Collapses a parent at physical source `row_index`.
    ///
    /// Uses the same physical-index boundary as [`Self::expand`]. An invalid index or
    /// leaf is a topology no-op, but the outer HTS revision still advances.
    /// No WidgetTree invalidation is requested.
    pub fn collapse(&mut self, row_index: usize) {
        self.core.borrow_mut().cms.hts_mut().collapse(row_index);
    }

    /// Toggles a parent's expansion at physical source `row_index`.
    ///
    /// Uses the same physical-index boundary as [`Self::expand`]. An invalid index or
    /// leaf is a topology no-op, but the outer HTS revision still advances.
    /// No WidgetTree invalidation is requested.
    pub fn toggle(&mut self, row_index: usize) {
        self.core.borrow_mut().cms.hts_mut().toggle(row_index);
    }

    /// Copies the shared HTS's broad mutation/geometry revision.
    ///
    /// Viewport/layout and other substrate mutations can advance it. It is not a
    /// content-only identity, topology-version witness or atomic change notification;
    /// reading it schedules no refresh.
    pub fn revision(&self) -> u64 {
        self.core.borrow().cms.hts().revision()
    }

    /// Borrows the same HTS used by this facade's CMS.
    ///
    /// Release the guard before an incompatible mutable borrow or framework/phase
    /// work; the accessor installs no observation or scheduling mechanism.
    ///
    /// # Panics
    /// Panics if that HTS is already mutably borrowed.
    pub fn hts(&self) -> std::cell::Ref<'_, HierarchicalTabularSubstrate> {
        self.hts.borrow()
    }

    /// Mutably borrows the same HTS used by this facade's CMS.
    ///
    /// Release the guard before any incompatible borrow or framework/phase work.
    /// Raw mutation keeps semantic consistency and lawful invalidation with the caller.
    ///
    /// # Panics
    /// Panics if that HTS already has an outstanding shared or mutable borrow.
    pub fn hts_mut(&self) -> std::cell::RefMut<'_, HierarchicalTabularSubstrate> {
        self.hts.borrow_mut()
    }

    /// Clones the current shared substrate handle without copying topology.
    ///
    /// The returned handle denotes the same HTS identity as CMS and both guarded
    /// accessors; it carries no automatic refresh, frame or input authority.
    pub fn hts_handle(&self) -> SharedHts {
        Rc::clone(&self.hts)
    }

    /// Reports whether the substrate was internally constructed or externally supplied.
    ///
    /// This records constructor choice only; both cases use the same shared-handle
    /// representation and borrow rules.
    pub fn ownership(&self) -> HtsOwnership {
        self.ownership
    }

    // Existing deferred topology funnel: event routing queues stable-ID intents;
    // Update applies the batch before ordinary layout (INV-337-M1).
    // SPEC-HAL-131B FORBID-VIRT-3 defers this topology intent to the existing pre-layout update.
    #[allow(dead_code, reason = "Retained typed entry to the existing deferred topology queue")]
    pub(crate) fn enqueue_topology_intent(&self, intent: TreeTopologyIntent) {
        self.core.borrow_mut().topology_intents.push(intent);
    }

    /// Forwards `policy` to the shared substrate's existing row-expansion state.
    ///
    /// This setter does not connect the stored row-widget factory or request tree
    /// invalidation.
    pub fn set_expansion_policy(&mut self, policy: ExpansionPolicy) {
        self.core.borrow_mut().cms.hts_mut().set_expansion_policy(policy);
    }

    /// Forwards `policy` to the shared substrate's expanded-height configuration.
    ///
    /// Uses the existing height-policy operation without integrating the stored
    /// row-widget factory or requesting tree invalidation.
    pub fn set_expanded_height_policy(&mut self, policy: ExpandedHeightPolicy) {
        self.core.borrow_mut().cms.hts_mut().set_expanded_height_policy(policy);
    }

    /// Stores or replaces the shared core's `Fn(RowId) -> Box<dyn Widget>` factory.
    ///
    /// Current TreeView production stores this value but never consumes it. Installing
    /// it creates no row widgets and does not integrate it with expansion or rendering.
    pub fn set_row_widget_factory(&mut self, f: impl Fn(RowId) -> Box<dyn Widget> + 'static) {
        self.core.borrow_mut().row_widget_factory = Some(Box::new(f));
    }

    /// Installs or clears the optional source for non-tree cell content in CMS and core.
    ///
    /// Body Layout realizes cell values through the current cache. For an explicit
    /// value-only refresh, use [`Self::refresh_visible_cells`]. This setter supplies
    /// no immediate mounting. Resident Boolean bindings reconcile at the next
    /// ordinary Update/Layout boundary; other refresh obligations are unchanged.
    pub fn set_cell_source(&mut self, source: Option<Rc<RefCell<dyn CellSource>>>) {
        let mut core = self.core.borrow_mut();
        let changed = match (&core.cell_source, &source) {
            (Some(before), Some(after)) => !Rc::ptr_eq(before, after),
            (None, None) => false,
            _ => true,
        };
        if changed {
            core.bool_source_epoch = core.bool_source_epoch.checked_add(1).expect("TreeView source epoch exhausted");
            core.bool_reset = true;
            core.bool_refresh_requested = true;
        }
        core.cms.set_cell_source(source.clone());
        core.cell_source = source;
    }

    /// Realizes current visible cell values when column layout has resolved.
    ///
    /// Returns immediately while that layout is unresolved. Otherwise refreshes the
    /// existing visible-value cache without rebuilding topology/column geometry or
    /// invalidating a WidgetTree; the caller owns lawful scheduling. Boolean
    /// projection changes additionally request resident reconciliation through
    /// the body's next ordinary Update/Layout boundary.
    pub fn refresh_visible_cells(&mut self) {
        let mut core = self.core.borrow_mut();

        if core.cms.hts().try_column_layout().is_none() {
            return;
        }

        let (visible, _total_count, _engine_first) = core.cms.hts_mut().visible_rows_with_total();
        let had_bool = core.cms.has_realized_bool_cells();
        core.cms.realize_cell_values(&visible);
        core.bool_refresh_requested |= had_bool || core.cms.has_realized_bool_cells();
    }

    #[cfg(test)]
    pub(crate) fn test_column_probe_entries(&self) -> Vec<TreeViewColumnProbeEntry> {
        let core = self.core.borrow();
        let columns: Vec<_> = core.cms.hts().column_model().columns().iter().cloned().collect();
        let slots: Vec<_> = core
            .cms
            .hts()
            .try_column_layout()
            .map(|layout| layout.body_slots().collect())
            .unwrap_or_default();
        let horizontal_scroll = core.horizontal_scroll_link.as_ref().map_or(0.0, |link| link.get());

        columns
            .into_iter()
            .enumerate()
            .map(|(display_index, column)| {
                let slot = slots.iter().find(|slot| slot.column_id == column.id).copied();
                let separator_x_content = slot.map(|slot| slot.x + slot.width - 1.0);
                let separator_x_viewport = slot.map(|slot| {
                    if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                        slot.x + slot.width - horizontal_scroll - 1.0
                    } else {
                        slot.x + slot.width - 1.0
                    }
                });

                TreeViewColumnProbeEntry {
                    column_id: column.id,
                    display_index,
                    visible: column.visible,
                    resizable: column.resizable,
                    reorderable: column.reorderable,
                    scroll_domain: column.scroll_domain,
                    preferred_width: column.preferred_width,
                    resolved_x_offset: slot.map(|slot| slot.x),
                    resolved_width: slot.map(|slot| slot.width),
                    min_width: column.min_width,
                    max_width: column.max_width.is_finite().then_some(column.max_width),
                    separator_x_content,
                    separator_x_viewport,
                }
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn test_structural_probe_entry(&self) -> TreeViewStructuralProbeEntry {
        let core = self.core.borrow();
        let horizontal_scroll_offset = core.horizontal_scroll_link.as_ref().map_or(0.0, |link| link.get());
        let vertical_scroll_offset = core.cms.hts().scroll_offset() as f32;
        let root_rect = RectF::new(0.0, 0.0, self.body_width, self.header_height + self.body_height + self.footer_height);
        let header_rect = RectF::new(0.0, 0.0, self.body_width, self.header_height);
        let body_rect = RectF::new(0.0, self.header_height, self.body_width, self.body_height);
        let footer_rect = RectF::new(0.0, self.header_height + self.body_height, self.body_width, self.footer_height);
        let mut selected_node_ids: Vec<u64> = core.selection.selected_keys.iter().copied().collect();
        selected_node_ids.sort_unstable();

        let mut expanded_node_ids = Vec::new();
        {
            let hts = core.cms.hts();
            let topology = hts.topology();
            for row_index in 0..topology.node_count() {
                if topology.is_expanded(row_index) {
                    expanded_node_ids.push(topology.node_id(row_index));
                }
            }
        }

        TreeViewStructuralProbeEntry {
            widget_id: self.id.0,
            root_rect,
            header_rect,
            body_rect,
            footer_rect,
            horizontal_scroll_offset,
            vertical_scroll_offset,
            resize_state: match self.resize_state {
                ResizeState::Idle => "idle",
                ResizeState::Armed { .. } => "armed",
                ResizeState::Dragging { .. } => "dragging",
            },
            active_resize_separator: core.active_resize_separator,
            hovered_separator: core.hovered_separator,
            pointer_in_expansion_region: false,
            selected_node_ids,
            focused_node: core.selection.focus_key,
            expanded_node_ids,
        }
    }

    // =========================================================================
    // Column resize internals
    // =========================================================================

    /// Hit-test header separators. Returns column whose right-edge separator is near `local_x`.
    ///
    /// `local_x` is viewport-local (pe.global_pos.0 - rect.x).
    /// Scrollable columns convert to content-local by adding scroll_x.
    /// Skips last column (no separator after rightmost column).
    fn hit_test_separator(&self, local_x: f32) -> Option<ResizeSeparatorHit> {
        let core = self.core.borrow();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        let slots: Vec<_> = core.cms.hts().try_column_layout()?.header_slots().collect();
        drop(core);

        if slots.is_empty() {
            return None;
        }

        for pair in slots.windows(2) {
            let left = pair[0];
            let sep_x = left.x + left.width - 1.0;
            let test_x = if left.scroll_domain == ColumnScrollDomain::Scrollable { local_x + scroll_x } else { local_x };
            if (test_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return Some(ResizeSeparatorHit { column_id: left.column_id });
            }
        }
        None
    }

    fn separator_target_resizable(&self, hit: ResizeSeparatorHit) -> bool {
        let core = self.core.borrow();
        let hts = core.cms.hts();
        let model = hts.column_model();
        model.get(hit.column_id).map_or(true, |c| c.resizable)
    }

    // Read the current resolved width; absence leaves resize unarmed.
    fn get_column_width(&self, column_id: ColumnId) -> Option<f32> {
        let core = self.core.borrow();
        core.cms.hts().try_column_layout()?.get(column_id).map(|s| s.width)
    }

    // Propose width through HTS's existing user-resize operation.
    // Clamp, preferred-width and INV-RESIZE-CLEARS-ELASTIC behavior stay there.
    fn apply_column_width(&mut self, column_id: ColumnId, width: f32) {
        self.core.borrow_mut().cms.hts_mut().commit_user_resize(column_id, width);
    }

    // Commit path keeps the last width while clearing resize state and freeze.
    fn finalize_resize(&mut self) {
        self.resize_state = ResizeState::Idle;
        let mut core = self.core.borrow_mut();
        core.active_resize_separator = None;
        core.hovered_separator = None;

        // INV-RESIZE-HSCROLL-2: Unfreeze horizontal scroll when resize ends.
        if let Some(ref freeze) = core.horizontal_scroll_freeze {
            freeze.set(false);
        }
    }

    // INV-RESIZE-CLEAN-EXIT / INV-RESIZE-DETERMINISTIC: reapply the armed width
    // for Dragging through HTS, then retire the same state and freeze.
    fn cancel_resize(&mut self) {
        if let ResizeState::Dragging { column_id, initial_width, .. } = self.resize_state {
            self.apply_column_width(column_id, initial_width);
        }

        self.finalize_resize();
    }

    // INV-AUTOSIZE-VISIBLE / INV-AUTOSIZE-HEADER: measure the cached header
    // style and visible tree labels only; data columns contribute their header.
    // INV-AUTOSIZE-SAME-PATH: the caller commits through the existing resize operation.
    fn compute_auto_size_width(&self, column_id: ColumnId, visible_rows: &[VisibleRow], text_engine: &mut dyn crate::core::text_engine::TextEngine) -> f32 {
        let core = self.core.borrow();

        let is_tree_col = core.tree_column_id == Some(column_id);
        let tree_padding = tree_label_inset(core.cms.hts().row_height(), core.indent_step) + core.node_check_inset(f32::INFINITY);
        let padding = if is_tree_col { tree_padding } else { self.data_title_padding };
        // Header and body values already include their own leading lane.
        let mut max_width: f32 = 0.0;

        if let Some(title) = core.column_titles.get(&column_id) {
            let run =
                shape_stock_data_caption(text_engine, title, self.header_title_style.as_ref()).unwrap_or_else(|| self.body_font.shape(text_engine, title));
            max_width = padding + run.width;
        }

        // Tree column: measure visible rows (indentation + icon + label).
        let indent_step = core.indent_step;
        drop(core);

        if is_tree_col {
            for vr in visible_rows {
                if vr.label.is_empty() {
                    continue;
                }

                let indent = vr.depth as f32 * indent_step;
                let prefix = indent + tree_padding;
                let run = self.body_font.shape(text_engine, &vr.label);
                max_width = max_width.max(prefix + run.width);
            }
        }

        max_width + self.data_title_padding
    }

    /// Borrows the shared ordered-selection state, whose keys are stable node IDs.
    ///
    /// Release the guard before operations needing a mutable core borrow or framework
    /// work. This is an observation, not activation or input authority.
    ///
    /// # Panics
    /// Panics if the shared core is already mutably borrowed.
    pub fn selection_state(&self) -> std::cell::Ref<'_, OrderedSelectionState<u64>> {
        std::cell::Ref::map(self.core.borrow(), |c| &c.selection)
    }

    /// Mutably borrows the shared ordered-selection state.
    ///
    /// The caller retains reducer/topology consistency and lawful scheduling. Release
    /// the guard before incompatible core access or framework/phase work.
    ///
    /// # Panics
    /// Panics if the shared core already has a shared or mutable borrow.
    pub fn selection_state_mut(&self) -> std::cell::RefMut<'_, OrderedSelectionState<u64>> {
        std::cell::RefMut::map(self.core.borrow_mut(), |c| &mut c.selection)
    }

    /// Applies the existing `ClearSelection` reducer action against current HTS order.
    ///
    /// Requests no tree invalidation and emits no activation callback; focus/anchor
    /// changes remain the reducer's existing semantics.
    pub fn clear_selection(&self) {
        let mut core = self.core.borrow_mut();
        let core_ref = &mut *core;
        reduce_ordered_selection(&mut core_ref.selection, OrderedSelectionAction::ClearSelection, &*core_ref.cms.hts());
    }

    /// Applies the existing `SelectAll` reducer action over current visible HTS order.
    ///
    /// Respects the stored selection state/mode. Requests no tree invalidation and
    /// emits no activation callback.
    pub fn select_all(&self) {
        let mut core = self.core.borrow_mut();
        let core_ref = &mut *core;
        reduce_ordered_selection(&mut core_ref.selection, OrderedSelectionAction::SelectAll, &*core_ref.cms.hts());
    }

    // Dispatch delivered KeyDown branches; paired Text is not reconstructed here.
    fn handle_keyboard(&mut self, cx: &mut EventContext, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        if event.key_code == KeyCode::Enter {
            if event.is_repeat {
                return false;
            }
            // Resolve the current focused visible leaf; emit only after this borrow scope ends.
            let node_id = {
                let core = self.core.borrow();
                if !core.focused || core.activation_callback.is_none() {
                    return false;
                }

                let focus = core.selection.focus_key;
                let visible = core.cms.hts_mut().visible_rows();
                visible
                    .iter()
                    .find(|row| Some(row.node_id) == focus && !row.has_children)
                    .map(|row| row.node_id)
            };

            return node_id.is_some_and(|id| emit_activation(&self.core, id));
        }

        // Escape: cancel resize if active (rollback), otherwise clear selection.
        if event.key_code == KeyCode::Escape {
            if !matches!(self.resize_state, ResizeState::Idle) {
                if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                    cx.release_pointer();
                }
                self.cancel_resize();
                cx.invalidate_layout();
                return true;
            }

            let mut core = self.core.borrow_mut();
            let core_ref = &mut *core;
            reduce_ordered_selection(&mut core_ref.selection, OrderedSelectionAction::ClearSelection, &*core_ref.cms.hts());
            drop(core);

            cx.invalidate_layout();
            return true;
        }

        // Deferred subtree expansion (INV-337-M1): a focused identity consumes
        // the key even when later application makes no structural change.
        if (event.key_code == KeyCode::Right || event.key_code == KeyCode::Character('l')) && (event.modifiers.ctrl || event.modifiers.meta) {
            let mut core = self.core.borrow_mut();
            if let Some(focus_id) = core.selection.focus_key {
                core.topology_intents.push(TreeTopologyIntent::ExpandSubtree { node_id: focus_id });
                let body_id = core.body_widget_id;
                drop(core);

                cx.invalidate_layout();
                if let Some(bid) = body_id {
                    cx.invalidate_layout_by_id(bid);
                }
                return true;
            }

            drop(core);
            return false;
        }

        // Right arrow: expand or descend into first child.
        if event.key_code == KeyCode::Right || event.key_code == KeyCode::Character('l') {
            let mut core = self.core.borrow_mut();
            let visible = core.cms.hts_mut().visible_rows();
            let vi = visible.iter().position(|vr| Some(vr.node_id) == core.selection.focus_key);

            if let Some(vi) = vi {
                let vr = &visible[vi];
                let node_id = vr.node_id;

                if vr.has_children && !vr.expanded {
                    // Expand collapsed parent (deferred, INV-337-M1).
                    core.topology_intents.push(TreeTopologyIntent::Expand { node_id });
                    let body_id = core.body_widget_id;
                    drop(core);

                    cx.invalidate_layout();
                    if let Some(bid) = body_id {
                        cx.invalidate_layout_by_id(bid);
                    }
                    return true;
                } else if vr.has_children && vr.expanded && vi + 1 < visible.len() {
                    // Descend to first child.
                    let child_id = visible[vi + 1].node_id;
                    let action = if event.modifiers.shift {
                        OrderedSelectionAction::ExtendTo { key: child_id }
                    } else {
                        OrderedSelectionAction::FocusTo { key: child_id }
                    };

                    let core_ref = &mut *core;
                    reduce_ordered_selection(&mut core_ref.selection, action, &*core_ref.cms.hts());
                    request_scroll_to_focus(core_ref);
                    drop(core);

                    cx.invalidate_layout();
                    return true;
                }
            }

            drop(core);
            return false;
        }

        // Deferred subtree collapse (INV-337-M1): a focused identity consumes
        // the key even when later application makes no structural change.
        if (event.key_code == KeyCode::Left || event.key_code == KeyCode::Character('h')) && (event.modifiers.ctrl || event.modifiers.meta) {
            let mut core = self.core.borrow_mut();
            if let Some(focus_id) = core.selection.focus_key {
                core.topology_intents.push(TreeTopologyIntent::CollapseSubtree { node_id: focus_id });
                let body_id = core.body_widget_id;
                drop(core);

                cx.invalidate_layout();
                if let Some(bid) = body_id {
                    cx.invalidate_layout_by_id(bid);
                }
                return true;
            }

            drop(core);
            return false;
        }

        // Left arrow: collapse or ascend to parent.
        if event.key_code == KeyCode::Left || event.key_code == KeyCode::Character('h') {
            let mut core = self.core.borrow_mut();
            let visible = core.cms.hts_mut().visible_rows();
            let vi = visible.iter().position(|vr| Some(vr.node_id) == core.selection.focus_key);

            if let Some(vi) = vi {
                let vr = &visible[vi];
                let node_id = vr.node_id;

                if vr.expanded {
                    // Collapse expanded node (deferred, INV-337-M1).
                    core.topology_intents.push(TreeTopologyIntent::Collapse { node_id });
                    let body_id = core.body_widget_id;
                    drop(core);

                    cx.invalidate_layout();
                    if let Some(bid) = body_id {
                        cx.invalidate_layout_by_id(bid);
                    }
                    return true;
                } else if vr.depth > 0 {
                    // Ascend to parent: scan backward for nearest row with depth == depth - 1.
                    let target_depth = vr.depth - 1;
                    if let Some(parent_vi) = (0..vi).rev().find(|&j| visible[j].depth == target_depth) {
                        let parent_id = visible[parent_vi].node_id;
                        let action = if event.modifiers.shift {
                            OrderedSelectionAction::ExtendTo { key: parent_id }
                        } else {
                            OrderedSelectionAction::FocusTo { key: parent_id }
                        };

                        let core_ref = &mut *core;
                        reduce_ordered_selection(&mut core_ref.selection, action, &*core_ref.cms.hts());
                        request_scroll_to_focus(core_ref);
                        drop(core);

                        cx.invalidate_layout();
                        return true;
                    }
                }
            }

            drop(core);
            return false;
        }

        // Page size from cached body_height.
        let page_size = {
            let core = self.core.borrow();
            let rh = core.cms.hts().row_height();
            if rh > 0.0 && self.body_height > 0.0 {
                (self.body_height / rh).floor().max(1.0) as isize
            } else {
                10
            }
        };

        let action = match event.key_code {
            KeyCode::Up if event.modifiers.shift => OrderedSelectionAction::ExtendPrevious,
            KeyCode::Up if event.modifiers.ctrl || event.modifiers.meta => OrderedSelectionAction::MoveFocusPrevious,
            KeyCode::Up => OrderedSelectionAction::FocusPrevious,

            KeyCode::Down if event.modifiers.shift => OrderedSelectionAction::ExtendNext,
            KeyCode::Down if event.modifiers.ctrl || event.modifiers.meta => OrderedSelectionAction::MoveFocusNext,
            KeyCode::Down => OrderedSelectionAction::FocusNext,

            KeyCode::Home if event.modifiers.shift => OrderedSelectionAction::ExtendFirst,
            KeyCode::Home if event.modifiers.ctrl || event.modifiers.meta => OrderedSelectionAction::MoveFocusFirst,
            KeyCode::Home => OrderedSelectionAction::FocusFirst,

            KeyCode::End if event.modifiers.shift => OrderedSelectionAction::ExtendLast,
            KeyCode::End if event.modifiers.ctrl || event.modifiers.meta => OrderedSelectionAction::MoveFocusLast,
            KeyCode::End => OrderedSelectionAction::FocusLast,

            KeyCode::PageUp if event.modifiers.shift => OrderedSelectionAction::ExtendPage { delta: -page_size },
            KeyCode::PageUp => OrderedSelectionAction::FocusPage { delta: -page_size },

            KeyCode::PageDown if event.modifiers.shift => OrderedSelectionAction::ExtendPage { delta: page_size },
            KeyCode::PageDown => OrderedSelectionAction::FocusPage { delta: page_size },

            KeyCode::Space => OrderedSelectionAction::ToggleFocused,

            // SPEC-HAL-176: j/k mirror Down/Up for vim navigation.
            KeyCode::Character('j') if event.modifiers.shift => OrderedSelectionAction::ExtendNext,
            KeyCode::Character('j') if event.modifiers.ctrl || event.modifiers.meta => OrderedSelectionAction::MoveFocusNext,
            KeyCode::Character('j') => OrderedSelectionAction::FocusNext,

            KeyCode::Character('k') if event.modifiers.shift => OrderedSelectionAction::ExtendPrevious,
            KeyCode::Character('k') if event.modifiers.ctrl || event.modifiers.meta => OrderedSelectionAction::MoveFocusPrevious,
            KeyCode::Character('k') => OrderedSelectionAction::FocusPrevious,

            KeyCode::Character('a') if event.modifiers.ctrl || event.modifiers.meta => OrderedSelectionAction::SelectAll,

            _ => return false,
        };

        let mut core = self.core.borrow_mut();
        let core_ref = &mut *core;
        reduce_ordered_selection(&mut core_ref.selection, action, &*core_ref.cms.hts());
        request_scroll_to_focus(core_ref);
        drop(core);

        cx.invalidate_layout();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabular_caption_alignment_tree_title_uses_root_lane_after_scroll_and_resize() {
        use crate::{
            core::{app::RetainedSceneTestHarness, icons::builtin_registry, scene::SceneNode, theme::Theme, widget_tree::WidgetTree},
            platform::font_manager_text_engine::FontManagerTextEngine,
            widgets::{
                scroll_area::ScrollArea,
                tabular_view::column::{Column, ColumnModel},
            },
        };
        fn captions(nodes: &[SceneNode], out: &mut Vec<(String, f32)>) {
            for node in nodes {
                match node {
                    SceneNode::Text(n) => out.push((n.text.clone(), n.position.x)),
                    SceneNode::RetainedFragment(n) => captions(&n.children, out),
                    SceneNode::Clip(n) => captions(&n.children, out),
                    SceneNode::Scroll(n) => captions(&n.children, out),
                    SceneNode::Layer(n) => captions(&n.children, out),
                    _ => {}
                }
            }
        }
        for theme in [Theme::light(), Theme::dark()] {
            for row_height in [20.0, 30.0] {
                let mut view = TreeView::new();
                view.set_row_height(row_height);
                let nodes = (0..12)
                    .map(|id| NodeMeta {
                        node_id:      id,
                        parent_index: (id > 0).then_some(0),
                        depth:        if id == 0 { 0 } else { 1 },
                        has_children: id == 0,
                        label:        if id == 0 { "Root".into() } else { format!("Child{id}") },
                    })
                    .collect();
                view.set_tree_data(nodes);
                view.expand(0);
                let mut columns = ColumnModel::new();
                let tree_column = Column::new(170.0);
                let tree_id = tree_column.id;
                let data_column = Column::new(140.0);
                let data_id = data_column.id;
                columns.push(tree_column);
                columns.push(data_column);
                view.set_columns(columns);
                view.set_tree_column(tree_id);
                view.set_column_title(tree_id, "Tree");
                view.set_column_title(data_id, "Value");
                let link = view.horizontal_scroll_link();
                let body = view.create_body_widget();
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(view), None, 0);
                let scroll = tree.add_child(root, Box::new(ScrollArea::new_unwired().with_horizontal_scroll_link(link)), None, 0);
                let body = tree.add_child(scroll, Box::new(body), None, 0);
                tree.node_mut(scroll)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<ScrollArea>()
                    .unwrap()
                    .wire_content(body);
                let mut frames = RetainedSceneTestHarness::new();
                let mut text = FontManagerTextEngine::new();
                for (width, offset) in [(320.0, 0.0), (250.0, row_height * 2.0), (320.0, 0.0)] {
                    tree.node_mut(scroll)
                        .unwrap()
                        .widget
                        .as_any_mut()
                        .downcast_mut::<ScrollArea>()
                        .unwrap()
                        .scroll_to(0.0, offset);
                    tree.mark_layout_dirty(root);
                    let frame = frames.frame(&mut tree, root, Constraints::tight(Size::new(width, 120.0)), &theme, &mut text, &builtin_registry());
                    let mut ink = Vec::new();
                    captions(&frame.scene_root, &mut ink);
                    let title = ink.iter().find(|(s, _)| s == "Tree").unwrap().1;
                    let (step, padding) = (theme.tree_indent_step(20.0), theme.data_view_text_padding());
                    let checks = if row_height >= theme.geometry.checkbox.size { theme.geometry.checkbox.size + 12.0 } else { 0.0 };
                    assert_eq!(title, checks + tree_label_inset(row_height, step));
                    assert_eq!(ink.iter().find(|(s, _)| s == "Value").unwrap().1, 170.0 + padding);
                    if offset == 0.0 {
                        assert_eq!(ink.iter().find(|(s, _)| s == "Root").unwrap().1, title);
                        assert_eq!(ink.iter().find(|(s, _)| s == "Child1").unwrap().1, title + step);
                    } else {
                        assert!(
                            tree.node(scroll)
                                .unwrap()
                                .widget
                                .as_any()
                                .downcast_ref::<ScrollArea>()
                                .unwrap()
                                .target_scroll_y()
                                >= row_height
                        );
                    }
                    let view = tree.node(root).unwrap().widget.as_any().downcast_ref::<TreeView>().unwrap();
                    let rows = view.core.borrow().cms.hts_mut().visible_rows();
                    let measured = view.compute_auto_size_width(tree_id, &rows, &mut text);
                    let header = shape_stock_data_caption(&mut text, "Tree", theme.data_view_title_style().as_ref()).unwrap();
                    assert!(measured >= title + header.width + padding);
                    assert_eq!(view.core.borrow().cms.hts().row_height(), row_height);
                }
                let quiet = frames.frame(&mut tree, root, Constraints::tight(Size::new(320.0, 120.0)), &theme, &mut text, &builtin_registry());
                assert!(!quiet.scene_built && !quiet.needs_next_frame);
            }
        }
    }

    #[test]
    fn hal371_treeview_focus_owned_node_activation_callback_borrows() {
        let mut view = TreeView::new();
        let weak = Rc::downgrade(&view.core);
        let output = Rc::new(Cell::new(None));
        let seen = Rc::clone(&output);
        view.set_activation_callback(move |id| {
            let core = weak.upgrade().unwrap();
            let core = core.borrow();
            let _ = core.selection.focus_key;
            let _ = core.cms.hts().revision();
            seen.set(Some(id));
        });
        // This is the borrow-release proof only. Public delivery is exercised by
        // the mounted, qualified raw-input tests in treeview_smoke.
        assert!(emit_activation(&view.core, 42));
        assert_eq!(output.get(), Some(42));
        assert!(view.core.borrow().activation_callback.is_some());
    }

    #[test]
    fn tree_view_horizontal_scroll_freeze_uses_shared_core_flag() {
        let tree_view = TreeView::new();
        let freeze = tree_view.horizontal_scroll_freeze();

        assert!(!freeze.get());
        freeze.set(true);
        assert!(
            tree_view
                .core
                .borrow()
                .horizontal_scroll_freeze
                .as_ref()
                .is_some_and(|core_freeze| core_freeze.get())
        );
    }

    #[test]
    fn tree_view_finalize_resize_clears_horizontal_scroll_freeze() {
        let mut tree_view = TreeView::new();
        let freeze = tree_view.horizontal_scroll_freeze();

        freeze.set(true);
        tree_view.finalize_resize();

        assert!(!freeze.get());
    }
}

impl Default for TreeView {
    /// Creates the same internally constructed TreeView as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TreeView {
    /// Drains the current deferred topology-intent batch before ordinary Layout.
    ///
    /// Compares the broad HTS revision before/after application. Only a changed
    /// revision triggers one visible-focus repair and focus-reveal request for that
    /// batch. Existing input paths own dirty requests; this callback adds no
    /// independent invalidation or observer.
    fn update(&mut self, _dt: f32, _cx: &mut UpdateContext) {
        // Take and apply one queued batch; no queue means no topology work here.
        let mut core = self.core.borrow_mut();
        core.reconcile_node_checks();
        if core.node_checks.geometry_dirty {
            _cx.invalidate_layout();
        }

        if core.topology_intents.is_empty() {
            return;
        }

        let intents = std::mem::take(&mut core.topology_intents);
        let rev_before = core.cms.hts().revision();

        for intent in intents {
            match intent {
                TreeTopologyIntent::Toggle { node_id } => {
                    core.cms.hts_mut().toggle_by_id(node_id);
                }
                TreeTopologyIntent::Expand { node_id } => {
                    core.cms.hts_mut().expand_by_id(node_id);
                }
                TreeTopologyIntent::Collapse { node_id } => {
                    core.cms.hts_mut().collapse_by_id(node_id);
                }
                TreeTopologyIntent::ExpandSubtree { node_id } => {
                    core.cms.hts_mut().expand_subtree_by_id(node_id);
                }
                TreeTopologyIntent::CollapseSubtree { node_id } => {
                    core.cms.hts_mut().collapse_subtree_by_id(node_id);
                }
            }
        }

        // Use the broad revision to gate one focus/reveal pass for the whole batch.
        if core.cms.hts().revision() != rev_before {
            let fresh = core.cms.hts_mut().visible_rows();
            ensure_focus_visible(&mut core, &fresh);
            request_scroll_to_focus(&mut core);
        }
    }

    /// Resolves facade column geometry and lays out the ordinary ScrollArea/footer roles.
    ///
    /// Uses supplied maximum width/height directly, caching body and theme metrics.
    /// Resolves columns with the stored scene scale before child layout. The first
    /// child receives a tight body allocation below the header; the optional second
    /// child receives the raw footer-height allocation. Returns the supplied full
    /// size, without a finite-value fallback.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[crate::core::widget_tree::NodeId]) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;
        self.visible_header_height = cx.theme.data_view_header_height(DEFAULT_HEADER_HEIGHT);
        self.header_height = if self.header_visible { self.visible_header_height } else { 0.0 };
        let header_h = self.header_height;
        let body_h = (h - header_h - self.footer_height).max(0.0);

        self.body_width = w;
        self.body_height = body_h;

        // Cache theme values for event-path use (auto-size measurement).
        self.body_font = cx.theme.ui_body(cx.theme.typography.font_size);
        self.header_title_style = cx.theme.data_view_title_style();
        self.data_title_padding = cx.theme.data_view_text_padding();

        // Resolve column geometry at composite level — before child layout.
        // Body (TreeViewBody) is a pure consumer; resolution happens exactly once here.
        {
            let mut core = self.core.borrow_mut();
            core.indent_step = cx.theme.tree_indent_step(TREE_INDENT_STEP);
            if self.ownership == HtsOwnership::Internal {
                core.cms
                    .hts_mut()
                    .resolve_inherited_row_height(cx.theme.data_view_row_height(DEFAULT_ROW_HEIGHT));
            }
            let sf = core.scale_factor;
            core.cms.hts_mut().resolve_geometry(w, sf);
            core.node_checks.size = cx.theme.geometry.checkbox.size;
            let inset = {
                let hts = core.cms.hts();
                core.tree_column_id
                    .and_then(|id| {
                        hts.column_layout()
                            .body_slots()
                            .find(|slot| slot.column_id == id)
                            .map(|slot| core.node_check_inset(slot.width))
                    })
                    .unwrap_or(0.0)
            };
            self.tree_title_padding = tree_label_inset(core.cms.hts().row_height(), core.indent_step) + inset;
            core.node_checks.geometry_dirty = false;
        }

        // The ordinary first child is ScrollArea, below the stored header band.
        if !children.is_empty() {
            let c = Constraints::new(w, w, body_h, body_h);
            cx.layout_child(children[0], c);
            cx.set_child_rect(children[0], RectF::new(0.0, header_h, w, body_h));
        }

        // The ordinary second child is the footer, below that body allocation.
        if children.len() > 1 {
            let fc = Constraints::new(w, w, self.footer_height, self.footer_height);
            cx.layout_child(children[1], fc);
            cx.set_child_rect(children[1], RectF::new(0.0, header_h + body_h, w, self.footer_height));
        }

        let size = Size::new(w, h);
        LayoutResult::new(size, size)
    }

    /// Paints the header face, clipped titles, scroll-domain separators and border.
    ///
    /// First publishes the current scene scale into the shared core, even when the
    /// header is hidden and painting then returns. Rows/footer retain ordinary child
    /// painting; this method is not a mutation-free read of core state.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[crate::core::widget_tree::NodeId]) {
        let theme = cx.theme;
        let header_h = self.header_height;

        // Publish scene scale before the hidden-header early return.
        self.core.borrow_mut().scale_factor = cx.scene.scale_factor();

        if !self.header_visible() {
            return;
        }

        // Header face and optional recipe highlight.
        let header_rect = RectF::new(rect.x, rect.y, rect.width, header_h);
        let bands = theme.data_view_band_recipe();
        if let Some(recipe) = &bands {
            cx.scene.push_gradient_rect(header_rect, 0.0, &recipe.header, LAYER_CONTENT, None);

            crate::widgets::section_surfaces::paint_header_rim(cx, header_rect, recipe.header_highlight, LAYER_CONTENT + 1);
        } else {
            cx.scene.push_rect(header_rect, theme.colors.list.header_background, LAYER_CONTENT, None);
        }

        // Collect column slots, titles, scroll_x, and separator state in a single borrow.
        let core = self.core.borrow();
        let slots: Vec<_> = core.cms.hts().column_layout().header_slots().collect();
        let titles: Vec<_> = slots.iter().map(|s| core.column_titles.get(&s.column_id).cloned()).collect();
        let scroll_x = core.horizontal_scroll_link.as_ref().map_or(0.0, |l| l.get());
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        let tree_col_id = core.tree_column_id;
        drop(core);

        let title_style = theme.data_view_title_style();
        let header_text_color = if title_style.is_some() { theme.data_view_title_ink() } else { theme.colors.typography.secondary };
        let separator_color = theme.colors.borders.default;

        // Clip header content (matches ListView header clip).
        cx.scene.begin_clip(header_rect, None);
        let sf = cx.scene.scale_factor();
        let snapped_x = snap_to_physical(rect.x, sf);

        let slot_count = slots.len();
        for (i, (slot, title)) in slots.iter().zip(titles.iter()).enumerate() {
            // Scroll-domain-aware X: subtract scroll_x for scrollable columns.
            let visual_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                snapped_x + slot.x - scroll_x
            } else {
                snapped_x + slot.x
            };

            // Per-slot separator X: snap in content space, subtract scroll raw.
            let sep_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                snap_to_physical(snapped_x + slot.x + slot.width - 1.0, sf) - scroll_x
            } else {
                snap_to_physical(snapped_x + slot.x + slot.width - 1.0, sf)
            };

            // Per-slot clip: constrain title text to column boundary.
            // Clip right edge = separator X, ensuring consistent rounding.
            let cell_clip_w = (sep_x - visual_x).max(0.0);
            cx.scene.begin_clip(RectF::new(visual_x, rect.y, cell_clip_w, header_h), None);

            // Column title text.
            if let Some(title) = title {
                let styled = shape_stock_data_caption(cx.text_engine, title, title_style.as_ref());
                let (run, text_y) = match styled {
                    Some(run) => {
                        let y = rect.y
                            + crate::core::text_engine::compute_control_text_baseline_y(header_h, run.ascent, run.descent, theme.typography.baseline_offset)
                            - run.ascent;
                        (run, y)
                    }
                    styled => {
                        let regular = self.body_font.shape(cx.text_engine, title);
                        let y = rect.y + (header_h - regular.height) / 2.0;
                        if let Some(run) = styled {
                            let baseline_offset = regular.ascent - run.ascent;
                            (run, y + baseline_offset)
                        } else {
                            (regular, y)
                        }
                    }
                };

                let padding = if tree_col_id == Some(slot.column_id) { self.tree_title_padding } else { self.data_title_padding };
                let text_x = visual_x + padding;
                cx.text_engine.draw(&run, text_x, text_y, header_text_color, LAYER_CONTENT + 2, cx.scene);
            }

            cx.scene.end_clip();

            // Column separator (right edge, outside per-slot text clip). Skip after last column.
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

        // Header bottom border (outside clip, full width — matches ListView).
        let sf = cx.scene.scale_factor();
        let border_y = snap_to_physical(rect.y + header_h - 1.0, sf);
        cx.scene
            .push_rect(RectF::new(rect.x, border_y, rect.width, 1.0), separator_color, LAYER_CONTENT + 1, None);
    }

    /// Handles delivered Target keys and the existing branch-specific resize gestures.
    ///
    /// Text payloads are ignored rather than converted into a second navigation key.
    /// Idle hover/arming use Target or Bubble without current pointer capture. Armed
    /// Move begins Dragging without an additional phase gate; Dragging Move accepts
    /// Capture or Target. Primary Up finalizes under the matching state's phase checks.
    ///
    /// Primary DoubleClick in Target/Bubble auto-sizes visible tree labels/header
    /// without consulting the resizable flag in that branch. Key navigation,
    /// selection, deferred topology and fresh focused-leaf Enter retain their own
    /// checks and consumption; framework routing/input authority remains external.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if let Event::Key(ke) = event {
            // This branch delegates only Target delivery; other phases remain unhandled.
            if phase == EventPhase::Target {
                return self.handle_keyboard(cx, ke);
            }
            return false;
        }

        // Text payloads are not another navigation path. Character shortcuts use
        // the delivered Key branch above; this branch neither reconstructs keys
        // nor suppresses paired delivery elsewhere.
        if let Event::Text(_) = event {
            return false;
        }

        let Event::Pointer(pe) = event else {
            return false;
        };

        match pe.kind {
            // Hover, arm and active-drag admission remain distinct branches.
            PointerEventKind::Move => match self.resize_state {
                ResizeState::Idle => {
                    // INV-SEPARATOR-HITTEST-EXCLUDES-SCROLLBAR: Idle hover uses
                    // Target/Bubble and excludes an already captured pointer.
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
                    let hit_sep = self.hit_test_separator(local_x);
                    let hit_sep = hit_sep.filter(|hit| self.separator_target_resizable(*hit));
                    self.core.borrow_mut().hovered_separator = hit_sep.map(|hit| hit.column_id);

                    if hit_sep.is_some() {
                        cx.request_cursor(CursorIcon::ColResize);
                    }
                    false
                }
                ResizeState::Armed {
                    column_id,
                    start_x,
                    initial_width,
                } => {
                    // The armed Move has no additional phase gate; request capture as it starts Dragging.
                    self.resize_state = ResizeState::Dragging {
                        column_id,
                        start_x,
                        initial_width,
                    };
                    cx.capture_pointer(PointerButton::Primary);

                    let delta_x = pe.global_pos.0 - start_x;
                    self.apply_column_width(column_id, initial_width + delta_x);
                    cx.invalidate_layout();
                    if let Some(body_id) = self.core.borrow().body_widget_id {
                        cx.invalidate_layout_by_id(body_id);
                    }
                    cx.request_continuous_frames();
                    cx.request_cursor(CursorIcon::ColResize);
                    true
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
                    self.apply_column_width(column_id, initial_width + delta_x);
                    cx.invalidate_layout();
                    if let Some(body_id) = self.core.borrow().body_widget_id {
                        cx.invalidate_layout_by_id(body_id);
                    }
                    cx.request_continuous_frames();
                    cx.request_cursor(CursorIcon::ColResize);
                    true
                }
            },

            // Arm only a primary, resizable separator through this branch's existing guards.
            PointerEventKind::Down => {
                if pe.button != Some(PointerButton::Primary) {
                    return false;
                }

                if !matches!(self.resize_state, ResizeState::Idle) {
                    return false;
                }

                // INV-SEPARATOR-HITTEST-EXCLUDES-SCROLLBAR: Only arm resize in
                // Target/Bubble phases (matches ListView). Capture-phase events
                // may be destined for ScrollArea's scrollbar overlay.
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

                // Hit and resizable checks apply to arming; auto-size has its own branch below.
                let Some(hit) = self.hit_test_separator(local_x) else {
                    return false;
                };

                if !self.separator_target_resizable(hit) {
                    return false;
                }

                let Some(initial_width) = self.get_column_width(hit.column_id) else {
                    return false;
                };

                self.resize_state = ResizeState::Armed {
                    column_id: hit.column_id,
                    start_x: pe.global_pos.0,
                    initial_width,
                };

                {
                    let mut core = self.core.borrow_mut();
                    core.active_resize_separator = Some(hit.column_id);
                    if let Some(ref freeze) = core.horizontal_scroll_freeze {
                        freeze.set(true);
                    }
                }

                cx.request_cursor(CursorIcon::ColResize);
                true
            }

            // Primary Up retires the matching Armed/Dragging state with its own phase checks.
            PointerEventKind::Up => {
                if pe.button != Some(PointerButton::Primary) {
                    return false;
                }

                match self.resize_state {
                    ResizeState::Dragging { .. } => {
                        if phase == EventPhase::Capture || phase == EventPhase::Target {
                            cx.release_pointer();
                            self.finalize_resize();
                            return true;
                        }
                        false
                    }
                    ResizeState::Armed { .. } => {
                        if phase == EventPhase::Target || phase == EventPhase::Bubble {
                            self.finalize_resize();
                            return true;
                        }
                        false
                    }
                    ResizeState::Idle => false,
                }
            }

            // INV-AUTOSIZE-VISIBLE / INV-AUTOSIZE-SAME-PATH: auto-size uses
            // visible content and the same HTS user-resize operation.
            PointerEventKind::DoubleClick if pe.button == Some(PointerButton::Primary) => {
                // Only auto-size from Idle or Armed state (not during drag).
                if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                    return false;
                }

                // INV-SEPARATOR-HITTEST-EXCLUDES-SCROLLBAR: Only autosize in
                // Target/Bubble phases (matches ListView).
                if phase != EventPhase::Target && phase != EventPhase::Bubble {
                    return false;
                }

                let Some(rect) = cx.widget_global_rect() else {
                    return false;
                };

                let local_x = pe.global_pos.0 - rect.x;
                let hit_sep = self.hit_test_separator(local_x);

                if let Some(hit) = hit_sep {
                    let column_id = hit.column_id;

                    // Collect visible rows; the shared borrow ends before resize/framework effects.
                    let visible_rows = {
                        let core = self.core.borrow_mut();
                        core.cms.hts_mut().visible_rows()
                    };

                    // Commit auto-size through HTS, then retire any arm from the prior click.
                    let auto_width = self.compute_auto_size_width(column_id, &visible_rows, cx.text_engine());

                    self.apply_column_width(column_id, auto_width);

                    self.finalize_resize();

                    cx.invalidate_layout();
                    if let Some(body_id) = self.core.borrow().body_widget_id {
                        cx.invalidate_layout_by_id(body_id);
                    }
                    return true;
                }

                false
            }

            _ => false,
        }
    }

    /// Returns the stable widget identity created with this facade.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns the concrete `TreeView` name for widget diagnostics.
    fn debug_type_name(&self) -> &'static str {
        "TreeView"
    }

    /// Reports that the facade can participate in ordinary framework focus.
    ///
    /// This does not itself assign focus, Capture or keyboard delivery.
    fn focusable(&self) -> bool {
        true
    }

    /// Marks the shared facade focus projection active and requests Layout invalidation.
    ///
    /// Actual focus ownership remains with the framework lifecycle that invokes this callback.
    fn on_focus(&mut self, cx: &mut EventContext) {
        self.core.borrow_mut().focused = true;
        cx.invalidate_layout();
    }

    /// Clears facade focus and removes a pending leaf press before requesting checked
    /// descendant-capture retirement.
    ///
    /// Dragging resize reapplies its armed width through the existing HTS path;
    /// Armed/Dragging state and freeze are retired, then Layout is invalidated.
    /// EventRouter validates and settles the exact descendant retirement after
    /// lifecycle borrows end.
    fn on_blur(&mut self, cx: &mut EventContext) {
        let press = {
            let mut core = self.core.borrow_mut();
            core.focused = false;
            core.activation_press.take()
        };

        // Request the checked lifecycle effect only after the core borrow has ended.
        if let Some(press) = press {
            cx.retire_descendant_pointer_capture(press.pointer, press.body);
        }

        // INV-RESIZE-CLEAN-EXIT: Focus loss cancels resize (rollback, not commit).
        if !matches!(self.resize_state, ResizeState::Idle) {
            if matches!(self.resize_state, ResizeState::Dragging { .. }) {
                cx.release_pointer();
            }

            self.cancel_resize();
        }

        cx.invalidate_layout();
    }

    /// Clears the pending leaf-activation press when this facade unmounts.
    ///
    /// Actual tree teardown and Capture cleanup remain with their framework owners.
    fn on_unmount(&mut self) {
        self.core.borrow_mut().activation_press = None;
    }
}

// Concrete downcast access required by the existing Widget interface.
impl crate::core::widget::WidgetDowncast for TreeView {
    /// Borrows this concrete facade through the shared widget downcast interface.
    fn as_any(&self) -> &dyn Any {
        self
    }

    /// Borrows this concrete facade mutably through the widget downcast interface.
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
