use crate::core::event::HitTestResult;
use crate::core::widget::Widget;
use crate::utils::id::WidgetId;
use crate::utils::math::RectF;
use std::collections::HashMap;

/// Node ID for internal tree indexing
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

/// Semantic key for dynamic children (lists, tables)
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WidgetKey {
    U64(u64),
    String(String),
}

/// A node in the widget tree
pub struct WidgetNode {
    pub id: WidgetId,
    pub key: Option<WidgetKey>,
    pub widget: Box<dyn Widget>,
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub next_sibling: Option<NodeId>,
    pub rect: RectF,
    pub z_order: i16,
}

impl WidgetNode {
    pub fn new(
        id: WidgetId,
        widget: Box<dyn Widget>,
        key: Option<WidgetKey>,
        z_order: i16,
    ) -> Self {
        Self {
            id,
            key,
            widget,
            parent: None,
            first_child: None,
            next_sibling: None,
            rect: RectF::zero(),
            z_order,
        }
    }
}

/// The widget tree - manages all widgets and their relationships
pub struct WidgetTree {
    pub root: Option<NodeId>,
    nodes: Vec<Option<WidgetNode>>,
    id_to_node: HashMap<WidgetId, NodeId>,
    next_widget_id: u64,
    next_node_id: usize,
    free_list: Vec<usize>,
}

impl WidgetTree {
    pub fn new() -> Self {
        Self {
            root: None,
            nodes: Vec::new(),
            id_to_node: HashMap::new(),
            next_widget_id: 1,
            next_node_id: 0,
            free_list: Vec::new(),
        }
    }

    fn alloc_widget_id(&mut self) -> WidgetId {
        let id = WidgetId(self.next_widget_id);
        self.next_widget_id += 1;
        id
    }

    fn alloc_node_id(&mut self) -> NodeId {
        if let Some(free_id) = self.free_list.pop() {
            NodeId(free_id)
        } else {
            let id = NodeId(self.next_node_id);
            self.next_node_id += 1;
            self.nodes.push(None);
            id
        }
    }

    /// Create root widget
    pub fn create_root(
        &mut self,
        widget: Box<dyn Widget>,
        key: Option<WidgetKey>,
        z_order: i16,
    ) -> NodeId {
        let widget_id = self.alloc_widget_id();
        let node_id = self.alloc_node_id();

        let mut node = WidgetNode::new(widget_id, widget, key, z_order);
        node.widget.on_mount();

        self.nodes[node_id.0] = Some(node);
        self.id_to_node.insert(widget_id, node_id);
        self.root = Some(node_id);

        node_id
    }

    /// Add a child widget to a parent
    pub fn add_child(
        &mut self,
        parent_id: NodeId,
        widget: Box<dyn Widget>,
        key: Option<WidgetKey>,
        z_order: i16,
    ) -> NodeId {
        let widget_id = self.alloc_widget_id();
        let node_id = self.alloc_node_id();

        let mut node = WidgetNode::new(widget_id, widget, key, z_order);
        node.parent = Some(parent_id);
        node.widget.on_mount();

        if let Some(parent) = &mut self.nodes[parent_id.0] {
            if let Some(first_child_id) = parent.first_child {
                let mut last_sibling_id = first_child_id;
                while let Some(sibling) = &self.nodes[last_sibling_id.0] {
                    if let Some(next) = sibling.next_sibling {
                        last_sibling_id = next;
                    } else {
                        break;
                    }
                }
                if let Some(last_sibling) = &mut self.nodes[last_sibling_id.0] {
                    last_sibling.next_sibling = Some(node_id);
                }
            } else {
                parent.first_child = Some(node_id);
            }
        }

        self.nodes[node_id.0] = Some(node);
        self.id_to_node.insert(widget_id, node_id);

        node_id
    }

    /// Remove a node and all its children
    pub fn remove_node(&mut self, node_id: NodeId) {
        let mut to_remove = vec![node_id];

        while let Some(current_id) = to_remove.pop() {
            if let Some(mut node) = self.nodes[current_id.0].take() {
                node.widget.on_unmount();
                self.id_to_node.remove(&node.id);

                let mut child_id = node.first_child;
                while let Some(cid) = child_id {
                    to_remove.push(cid);
                    if let Some(child_node) = &self.nodes[cid.0] {
                        child_id = child_node.next_sibling;
                    } else {
                        break;
                    }
                }

                self.free_list.push(current_id.0);
            }
        }
    }

    /// Get node by NodeId
    pub fn node(&self, node_id: NodeId) -> Option<&WidgetNode> {
        self.nodes.get(node_id.0).and_then(|n| n.as_ref())
    }

    /// Get mutable node by NodeId
    pub fn node_mut(&mut self, node_id: NodeId) -> Option<&mut WidgetNode> {
        self.nodes.get_mut(node_id.0).and_then(|n| n.as_mut())
    }

    /// Find node by WidgetId
    pub fn find_by_id(&self, widget_id: WidgetId) -> Option<NodeId> {
        self.id_to_node.get(&widget_id).copied()
    }

    /// Get children of a node
    pub fn children(&self, parent_id: NodeId) -> Vec<NodeId> {
        let mut result = Vec::new();

        if let Some(parent) = self.node(parent_id) {
            let mut child_id = parent.first_child;
            while let Some(cid) = child_id {
                result.push(cid);
                if let Some(child) = self.node(cid) {
                    child_id = child.next_sibling;
                } else {
                    break;
                }
            }
        }

        result
    }

    /// Get parent of a node
    pub fn parent(&self, node_id: NodeId) -> Option<NodeId> {
        self.node(node_id).and_then(|n| n.parent)
    }

    /// Set rect for a node (called during layout)
    pub fn set_rect(&mut self, node_id: NodeId, rect: RectF) {
        if let Some(node) = self.node_mut(node_id) {
            node.rect = rect;
        }
    }

    /// Get rect of a node
    pub fn get_rect(&self, node_id: NodeId) -> Option<RectF> {
        self.node(node_id).map(|n| n.rect)
    }

    /// Find NodeId by WidgetId (for event routing)
    pub fn find_node_by_widget_id(&self, widget_id: WidgetId) -> Option<NodeId> {
        self.id_to_node.get(&widget_id).copied()
    }

    // ========================================================================
    // RFC-HAL-011: Take/Restore Pattern for Layout/Paint
    // ========================================================================

    /// Temporarily take widget out of tree for layout/paint
    /// Returns (widget, children_ids, rect)
    /// This allows calling widget.layout() with &mut WidgetTree in context
    pub fn take_widget(
        &mut self,
        node_id: NodeId,
    ) -> Option<(Box<dyn Widget>, Vec<NodeId>, RectF)> {
        // Collect children BEFORE taking mutable borrow of node
        let children = self.children(node_id);

        // Now take mutable borrow and extract widget
        let node = self.nodes.get_mut(node_id.0)?.as_mut()?;
        let rect = node.rect;
        let widget = std::mem::replace(&mut node.widget, Box::new(DummyWidget));

        Some((widget, children, rect))
    }

    /// Restore widget back into tree after layout/paint
    pub fn restore_widget(&mut self, node_id: NodeId, widget: Box<dyn Widget>, rect: RectF) {
        if let Some(node) = self.nodes.get_mut(node_id.0).and_then(|n| n.as_mut()) {
            node.widget = widget;
            node.rect = rect;
        }
    }

    // ========================================================================
    // RFC-HAL-009: Hit-Testing
    // ========================================================================

    /// Hit-test a point against the widget tree
    /// Returns the deepest widget that contains the point, along with local coordinates
    pub fn hit_test(&self, x: f32, y: f32) -> Option<HitTestResult> {
        let root_id = self.root?;
        self.hit_test_node(root_id, x, y, 0.0, 0.0)
    }

    /// Recursive hit-test helper
    fn hit_test_node(
        &self,
        node_id: NodeId,
        pointer_x: f32,
        pointer_y: f32,
        parent_abs_x: f32,
        parent_abs_y: f32,
    ) -> Option<HitTestResult> {
        let node = self.node(node_id)?;

        // Compute absolute position by adding parent absolute position to node's relative position
        let abs_x = parent_abs_x + node.rect.x;
        let abs_y = parent_abs_y + node.rect.y;
        let abs_right = abs_x + node.rect.width;
        let abs_bottom = abs_y + node.rect.height;

        tracing::debug!(
            "HIT_TEST: WidgetId({}) parent_abs=({:.1}, {:.1}) rect_rel=({:.1}, {:.1}, {:.1}x{:.1}) abs=({:.1}, {:.1}, {:.1}x{:.1})",
            node.id.0,
            parent_abs_x,
            parent_abs_y,
            node.rect.x,
            node.rect.y,
            node.rect.width,
            node.rect.height,
            abs_x,
            abs_y,
            node.rect.width,
            node.rect.height
        );

        // Check if point is inside this node's absolute bounds
        if pointer_x < abs_x
            || pointer_x >= abs_right
            || pointer_y < abs_y
            || pointer_y >= abs_bottom
        {
            return None;
        }

        // Collect children and sort by z-order (highest z first for top-most)
        let mut children_with_z: Vec<(NodeId, i16)> = Vec::new();
        let mut current_child = node.first_child;
        while let Some(child_id) = current_child {
            if let Some(child_node) = self.node(child_id) {
                children_with_z.push((child_id, child_node.z_order));
                current_child = child_node.next_sibling;
            } else {
                break;
            }
        }

        // Sort by z-order descending (highest z first)
        children_with_z.sort_by(|a, b| b.1.cmp(&a.1));

        // RFC-HAL-030 Section 6: Apply scroll offset when descending into children
        let (child_abs_x, child_abs_y) =
            if let Some((scroll_x, scroll_y)) = node.widget.scroll_offset() {
                (abs_x - scroll_x, abs_y - scroll_y)
            } else {
                (abs_x, abs_y)
            };

        // Try children in reverse z-order (top-most first)
        // Pass scroll-adjusted absolute position as parent position for children
        for (child_id, _) in children_with_z {
            if let Some(result) =
                self.hit_test_node(child_id, pointer_x, pointer_y, child_abs_x, child_abs_y)
            {
                return Some(result);
            }
        }

        // No child hit - check if this node is hit-testable
        if !node.widget.hit_testable() {
            return None; // Skip non-hit-testable widgets
        }

        // This node is the target - compute local coordinates relative to absolute position
        let local_x = pointer_x - abs_x;
        let local_y = pointer_y - abs_y;

        Some(HitTestResult {
            widget_id: node.id,
            local_pos: (local_x, local_y),
            absolute_bounds: (abs_x, abs_y, node.rect.width, node.rect.height),
        })
    }
}

impl Default for WidgetTree {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// DummyWidget - Temporary placeholder for take/restore pattern
// ============================================================================

use crate::core::event::{Event, EventPhase};
use crate::core::layout::Constraints;
use crate::core::widget::{EventCtx, LayoutCtx, PaintCtx};
use crate::utils::math::Size;

/// Dummy widget used as temporary placeholder during take/restore
struct DummyWidget;

impl Widget for DummyWidget {
    fn layout(
        &mut self,
        _ctx: &mut LayoutCtx,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> Size {
        Size::zero()
    }

    fn paint(&self, _ctx: &mut PaintCtx, _rect: RectF, _children: &[NodeId]) {}

    fn id(&self) -> WidgetId {
        WidgetId(0)
    }
}
