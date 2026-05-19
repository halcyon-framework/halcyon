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
use crate::core::math::RectF;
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
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        // B2 implements per SPEC-HAL-260A §14.2 steps 1–3 and 7–8.
        // B4 / B5 / B6 add child reconciliation in steps 4–6.
        LayoutResult::zero()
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
