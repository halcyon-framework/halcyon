// =============================================================================
// SPEC-HAL-260A §4.1, §6.1: PropertyEditorBody — body region content widget
// =============================================================================
//
// PropertyEditorBody is the row-content widget inside the ScrollArea inside
// the PE Outer composite (§4.1). It owns layout, paint, and body pointer
// events. PE Outer owns keyboard handling, column resize, focus scope, and
// capture coordination — Body does NOT.
//
// Body shares state with PE Outer through `Rc<RefCell<PropertyEditorCore>>`
// (§8.3). All HTS topology, selection, edit session, and policy live in
// `core`; Body holds only layout-cached fields and child-pool storage.
//
// Child mounting strategy (SPEC §6.1):
//
//   | Mechanism                  | Storage                                  |
//   |----------------------------|------------------------------------------|
//   | Disclosure-toggle pool     | HashMap<u64, NodeId>                     |
//   | Always-mounted Bool editor | HashMap<(u64, ColumnId), NodeId>         |
//   | Active edit session        | core.edit_session: Option<EditSession>   |
//
// `current_edit_node` tracks the NodeId of the currently-mounted edit
// editor child, used by B6's edit-session reconciliation to remove the
// editor when `core.edit_session` clears (deferred tree-structural
// mutation — INV-PE-TREE-DEFERRED).
//
// Structural parallel: TreeViewBody (`src/widgets/tree_view/body.rs:134`).
// PE Body diverges by carrying two pools (TreeView has one — disclosure)
// and an edit-session tracking field.
//
// B1 establishes only the struct and Widget trait skeleton. Real bodies
// for layout, paint, child reconciliation, and pointer events land in
// B2–B7.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::engines::hierarchical::VisibleRow;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::column::ColumnId;

use super::core::PropertyEditorCore;

/// SPEC-HAL-260A §4.1, §6.1: row-content widget inside PE Outer's
/// ScrollArea. Shares `PropertyEditorCore` with PE Outer through
/// `Rc<RefCell<...>>`. Owns layout, paint, body pointer events; does NOT
/// own keyboard handling, focus scope, or capture coordination.
pub(crate) struct PropertyEditorBody {
    id: WidgetInternalId,
    core: Rc<RefCell<PropertyEditorCore>>,

    // ------------------------------------------------------------------------
    // Cached from layout (§14.2). Read by paint, hit-test, and child
    // reconciliation. Populated in B2.
    // ------------------------------------------------------------------------
    /// Visible rows snapshot from the last layout pass.
    visible_rows: Vec<VisibleRow>,
    /// Index of the first visible row in the sorted enumeration, computed
    /// during layout from `scroll_offset / row_height`. Read by paint and
    /// hit-test (B3 / B7) — never recomputed from scroll offset.
    first_sorted: usize,
    /// Viewport height from the last layout pass.
    viewport_height: f32,
    /// Content height (total scrollable extent) from the last layout pass.
    content_height: f32,
    /// Tree-column clip rect in widget-local coordinates. Used by
    /// `clip_bounds()` to constrain disclosure-toggle children to the tree
    /// column boundary. Populated in B2.
    tree_col_clip: Option<RectF>,

    // ------------------------------------------------------------------------
    // Child pools (SPEC §6.1). Reconciled every layout pass in B4 / B5.
    // ------------------------------------------------------------------------
    /// Disclosure-toggle child widget NodeIds keyed by stable node_id.
    /// Mounted when the row has children AND is visible; unmounted otherwise.
    /// Identical pattern to TreeViewBody. Reconciled in B4.
    disclosure_toggles: HashMap<u64, NodeId>,
    /// Always-mounted Bool editor (Checkbox) NodeIds keyed by `(node_id,
    /// column_id)`. Mounted when the cell is `Bool` AND visible AND
    /// `permission_check(Edit)` permits; unmounted otherwise. Reconciled
    /// in B5.
    always_mounted_editors: HashMap<(u64, ColumnId), NodeId>,

    // ------------------------------------------------------------------------
    // Active edit-session tracking (SPEC §6.3, §6.5, §14.2 step 6).
    // ------------------------------------------------------------------------
    /// NodeId of the currently-mounted edit-session editor child, if any.
    /// Used by B6 to remove the editor from the tree when
    /// `core.edit_session` clears (INV-PE-TREE-DEFERRED — tree-structural
    /// mutations happen in layout, not in event handlers).
    current_edit_node: Option<NodeId>,
}

impl PropertyEditorBody {
    /// Construct a new PropertyEditorBody sharing the given core with PE
    /// Outer. Called from PE Outer's constructor in Phase O.
    pub(crate) fn new(core: Rc<RefCell<PropertyEditorCore>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            visible_rows: Vec::new(),
            first_sorted: 0,
            viewport_height: 0.0,
            content_height: 0.0,
            tree_col_clip: None,
            disclosure_toggles: HashMap::new(),
            always_mounted_editors: HashMap::new(),
            current_edit_node: None,
        }
    }
}

impl Widget for PropertyEditorBody {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        // SPEC §14.2 steps 1–3 + step 7 (partial): pull all HTS-derived
        // values inside one mut borrow, derive cached state outside.
        //
        // PE Outer (Phase O) is responsible for calling
        // `hts.resolve_geometry(width, scale_factor)` BEFORE this layout
        // runs (mirrors TreeView's composite-level resolve at
        // `tree_view.rs:805`). `column_layout()` and `total_width()` would
        // panic in debug otherwise (assert_resolved_for_epoch).
        let mut core = self.core.borrow_mut();
        core.hts.set_viewport_height(available_height);
        let (visible, total_count) = core.hts.visible_rows_with_total();
        let row_height = core.hts.row_height();
        let scroll_offset = core.hts.scroll_offset();
        let content_width = core.hts.column_layout().total_width();
        let tree_col_id = core.tree_column_id;
        let tree_slot_geom = core
            .hts
            .column_layout()
            .body_slots()
            .find(|s| s.column_id == tree_col_id)
            .map(|s| (s.x, s.width));
        drop(core);

        // SPEC §14.2 step 3: derive cached state.
        self.visible_rows = visible;
        self.viewport_height = available_height;
        let content_height = total_count as f32 * row_height;
        self.content_height = content_height;
        self.first_sorted = if row_height > 0.0 {
            (scroll_offset / row_height).floor() as usize
        } else {
            0
        };

        // SPEC §14.2 steps 4–6: child reconciliation. Deferred:
        //   step 4 → B4 (disclosure_toggles)
        //   step 5 → B5 (always_mounted_editors)
        //   step 6 → B6 (current_edit_node + edit-session mount/unmount)

        // SPEC §14.2 step 7: tree_col_clip in widget-local coordinates.
        // Height = content_height (not viewport) because the clip lives
        // inside ScrollArea's ScrollNode and must cover the full Y range;
        // the batcher intersects with ScrollArea's viewport clip. None if
        // the tree column has not been registered yet — Phase O guards
        // this in production composition; safe-empty during partial setup.
        self.tree_col_clip = tree_slot_geom.map(|(x, w)| RectF::new(x, 0.0, w, content_height));

        // SPEC §14.2 step 8: return LayoutResult — size is viewport-
        // constrained; content_size is total extent for ScrollArea's
        // scroll domain.
        let size = Size::new(available_width, available_height);
        let content_size = Size::new(content_width, content_height);
        LayoutResult::new(size, content_size)
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {
        // B3 implements per SPEC-HAL-260A §14.3 (Z-ordered paint pass:
        // row background → selection → focus border → tree guides → cell
        // content → hover → column separators).
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn needs_viewport_constraint(&self) -> bool {
        // Body is a content widget inside ScrollArea; needs the viewport
        // height to drive HTS visible-row enumeration in B2.
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "PropertyEditorBody"
    }

    fn clip_bounds(&self) -> Option<RectF> {
        // Constrains disclosure-toggle children to the tree column.
        // `tree_col_clip` is populated in B2; None until then.
        self.tree_col_clip
    }
}

impl WidgetDowncast for PropertyEditorBody {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
