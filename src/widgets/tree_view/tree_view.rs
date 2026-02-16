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
use std::collections::HashMap;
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

/// Pixel-snap for filled rects (rounds to nearest integer).
#[inline]
fn snap(v: f32) -> f32 {
    v.round()
}

/// Pixel-snap for 1px stroke rects/lines (centers on half-pixel).
#[inline]
fn snap_half(v: f32) -> f32 {
    v.floor() + 0.5
}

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
    header_height: f32,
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
                column_titles: HashMap::new(),
            })),
            header_height: 24.0,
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

    /// Set a column title (rendered in the header).
    pub fn set_column_title(&mut self, column_id: ColumnId, title: impl Into<String>) {
        self.core
            .borrow_mut()
            .column_titles
            .insert(column_id, title.into());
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
        let header_h = self.header_height;
        let body_h = (h - header_h).max(0.0);

        // Delegate to ScrollArea child, positioned below header.
        if !children.is_empty() {
            let c = Constraints::new(w, w, body_h, body_h);
            cx.layout_child(children[0], c);
            cx.set_child_rect(
                children[0],
                RectF::new(snap(0.0), snap(header_h), snap(w), snap(body_h)),
            );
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
        let theme = cx.theme;
        let header_h = self.header_height;

        // Background.
        cx.scene
            .push_rect(rect, theme.colors.list.row_background, LAYER_CONTENT, None);

        // --- Header ---
        let header_rect = RectF::new(rect.x, rect.y, rect.width, header_h);
        cx.scene.push_rect(
            header_rect,
            theme.colors.list.header_background,
            LAYER_CONTENT,
            None,
        );

        // Collect column slots and titles while holding borrow, then drop.
        let core = self.core.borrow();
        let slots: Vec<_> = core.hts.column_layout().body_slots().collect();
        let titles: Vec<_> = slots
            .iter()
            .map(|s| core.column_titles.get(&s.column_id).cloned())
            .collect();
        drop(core);

        let font_size = theme.typography.font_size;
        let text_padding = theme.list_geom.padding_x;
        let header_text_color = theme.colors.typography.secondary;
        let separator_color = theme.colors.borders.default;

        for (slot, title) in slots.iter().zip(titles.iter()) {
            // Column title text.
            if let Some(title) = title {
                let run = cx.text_engine.shape(title, font_size);
                let text_y = rect.y + (header_h - run.height) / 2.0;
                let text_x = rect.x + slot.x + text_padding;
                cx.text_engine
                    .draw(&run, text_x, text_y, header_text_color, cx.scene);
            }

            // Column separator (right edge).
            let sep_x = snap_half(rect.x + slot.x + slot.width);
            cx.scene.push_rect(
                RectF::new(sep_x - 0.5, rect.y, 1.0, header_h),
                separator_color,
                LAYER_CONTENT,
                None,
            );
        }

        // Header bottom border.
        cx.scene.push_rect(
            RectF::new(rect.x, snap_half(rect.y + header_h - 1.0), rect.width, 1.0),
            separator_color,
            LAYER_CONTENT,
            None,
        );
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
