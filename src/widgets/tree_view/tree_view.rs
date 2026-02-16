// =============================================================================
// RFC-HAL-259: TreeView — Composite Widget (ListView-Style Composition)
// =============================================================================
//
// Thin composite wrapper. Delegates body rendering to TreeViewBody
// inside ScrollArea. Mirrors ListView's composition pattern exactly.
//
// TreeView (composite)
//   └── ScrollArea (scroll state, scrollbars, clipping, smooth scroll)
//         └── TreeViewBody (layout, paint, expand/collapse)
//
// INV-TV-1: HTS is sole topology authority (via TreeViewCore).
// INV-TV-2: Widget does not store expansion state.
// =============================================================================

use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::LAYER_CONTENT;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetContentKey};
use crate::engines::hierarchical::{HierarchicalTabularSubstrate, NodeMeta};
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::column::{ColumnId, ColumnModel};

use super::body::{TreeViewBody, TreeViewCore};

/// TreeView — composite hierarchical widget driven by RFC-HAL-259 engines.
///
/// Owns shared state via `Rc<RefCell<TreeViewCore>>` (mirrors ListView's
/// `Rc<RefCell<ListViewCore>>` pattern). Creates TreeViewBody for tree
/// construction; caller wraps it in ScrollArea.
///
/// INV-TV-1: HTS is sole topology authority.
/// INV-TV-2: Widget does not store expansion state.
pub struct TreeView {
    id: WidgetInternalId,
    core: Rc<RefCell<TreeViewCore>>,
}

impl TreeView {
    /// Create a new TreeView.
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            core: Rc::new(RefCell::new(TreeViewCore {
                hts: HierarchicalTabularSubstrate::new(),
                tree_column_id: None,
                selection_column_id: None,
            })),
        }
    }

    /// Create the body content widget (TreeViewBody).
    ///
    /// Call this before adding TreeView to the widget tree.
    /// Add the returned TreeViewBody as content of a ScrollArea,
    /// then add that ScrollArea as a child of TreeView.
    ///
    /// Mirrors ListView::create_body_widget().
    pub fn create_body_widget(&self) -> TreeViewBody {
        TreeViewBody::new(self.core.clone())
    }

    /// Set tree data (nodes with parent/child relationships).
    pub fn set_tree_data(&mut self, nodes: Vec<NodeMeta>) {
        self.core.borrow_mut().hts.set_tree_data(nodes);
    }

    /// Set columns.
    pub fn set_columns(&mut self, model: ColumnModel) {
        self.core.borrow_mut().hts.set_columns(model);
    }

    /// Set which column is the tree column.
    ///
    /// This column receives indentation, disclosure triangles, guide lines,
    /// and node labels. Other columns render as standard cells.
    pub fn set_tree_column(&mut self, column_id: ColumnId) {
        self.core.borrow_mut().tree_column_id = Some(column_id);
    }

    /// Set which column is the selection column.
    ///
    /// This column renders a checkbox visual (no toggle logic yet).
    pub fn set_selection_column(&mut self, column_id: ColumnId) {
        self.core.borrow_mut().selection_column_id = Some(column_id);
    }

    /// Set row height.
    pub fn set_row_height(&mut self, height: f32) {
        self.core.borrow_mut().hts.set_row_height(height);
    }

    /// Expand a node.
    pub fn expand(&mut self, row_index: usize) {
        self.core.borrow_mut().hts.expand(row_index);
    }

    /// Collapse a node.
    pub fn collapse(&mut self, row_index: usize) {
        self.core.borrow_mut().hts.collapse(row_index);
    }

    /// Toggle a node's expansion state.
    pub fn toggle(&mut self, row_index: usize) {
        self.core.borrow_mut().hts.toggle(row_index);
    }

    /// Get revision counter.
    pub fn revision(&self) -> u64 {
        self.core.borrow().hts.revision()
    }

    /// Access HTS (immutable).
    pub fn hts(&self) -> std::cell::Ref<'_, HierarchicalTabularSubstrate> {
        std::cell::Ref::map(self.core.borrow(), |c| &c.hts)
    }

    /// Access HTS (mutable).
    pub fn hts_mut(&self) -> std::cell::RefMut<'_, HierarchicalTabularSubstrate> {
        std::cell::RefMut::map(self.core.borrow_mut(), |c| &mut c.hts)
    }
}

impl Default for TreeView {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TreeView {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[crate::core::widget_tree::NodeId],
    ) -> LayoutResult {
        let w = constraints.max_width;
        let h = constraints.max_height;

        // Delegate to ScrollArea child with tight constraints.
        if !children.is_empty() {
            let c = Constraints::new(w, w, h, h);
            cx.layout_child(children[0], c);
            cx.set_child_rect(children[0], RectF::new(0.0, 0.0, w, h));
        }

        let size = Size::new(w, h);
        LayoutResult::new(size, size)
    }

    fn paint(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _children: &[crate::core::widget_tree::NodeId],
    ) {
        // Background only. Tree traversal paints ScrollArea and TreeViewBody automatically.
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, LAYER_CONTENT, None);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        // No scroll handling, no click handling.
        // TreeViewBody handles clicks. ScrollArea handles scroll.
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "TreeView"
    }

    fn content_key(&self) -> Option<WidgetContentKey> {
        Some(WidgetContentKey(self.core.borrow().hts.revision()))
    }
}

// Sealed WidgetDowncast impl (required by Widget trait).
impl crate::core::widget::WidgetDowncast for TreeView {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
