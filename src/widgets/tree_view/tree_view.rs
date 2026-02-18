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

use crate::core::event::{CursorIcon, Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::scroll_container::HorizontalScrollLink;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget};
use crate::engines::hierarchical::{HierarchicalTabularSubstrate, NodeMeta};
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::column::{ColumnId, ColumnModel, ColumnScrollDomain};

use super::body::{TreeViewBody, TreeViewCore};
use super::footer::TreeViewFooter;

/// Hit-test slop for column separator detection (pixels, each side).
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

/// Column resize state machine (mirrors ListView's ResizeState).
///
/// States: Idle → Armed → Dragging → Idle
#[derive(Debug, Clone, Copy, PartialEq)]
enum ResizeState {
    Idle,
    Armed {
        column_id: ColumnId,
        start_x: f32,
        initial_width: f32,
    },
    Dragging {
        column_id: ColumnId,
        start_x: f32,
        initial_width: f32,
    },
}

impl Default for ResizeState {
    fn default() -> Self {
        Self::Idle
    }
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
    footer_height: f32,
    footer_taken: bool,
    resize_state: ResizeState,
}

impl TreeView {
    /// Create a new TreeView.
    pub fn new() -> Self {
        let link = HorizontalScrollLink::new();
        Self {
            id: WidgetInternalId::new(),
            core: Rc::new(RefCell::new(TreeViewCore {
                hts: HierarchicalTabularSubstrate::new(),
                tree_column_id: None,
                column_titles: HashMap::new(),
                selected_node: None,
                focused_node: None,
                hovered_separator: None,
                active_resize_separator: None,
                horizontal_scroll_link: Some(link),
            })),
            header_height: 24.0,
            footer_height: 0.0,
            footer_taken: false,
            resize_state: ResizeState::Idle,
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

    /// Set footer height (0 = no footer).
    pub fn set_footer_height(&mut self, h: f32) {
        self.footer_height = h;
    }

    /// Create the footer widget (TreeViewFooter).
    ///
    /// Call this before adding TreeView to the widget tree.
    /// Add the returned TreeViewFooter as a second child of TreeView
    /// (after the ScrollArea child).
    ///
    /// Panics if called more than once.
    pub fn create_footer_widget(&mut self) -> TreeViewFooter {
        assert!(
            !self.footer_taken,
            "create_footer_widget() called more than once"
        );
        self.footer_taken = true;
        TreeViewFooter::new(self.core.clone())
    }

    /// Get the horizontal scroll link for wiring to ScrollArea.
    ///
    /// Caller should pass `link.clone()` to `ScrollArea::with_horizontal_scroll_link()`.
    /// ScrollArea writes scroll_x; TreeView header reads it.
    pub fn horizontal_scroll_link(&self) -> HorizontalScrollLink {
        self.core
            .borrow()
            .horizontal_scroll_link
            .clone()
            .unwrap_or_default()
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

    // =========================================================================
    // Column resize internals
    // =========================================================================

    /// Hit-test header separators. Returns column whose right-edge separator is near `local_x`.
    ///
    /// `local_x` is viewport-local (pe.global_pos.0 - rect.x).
    /// Scrollable columns convert to content-local by adding scroll_x.
    /// Skips last column (no separator after rightmost column).
    fn hit_test_separator(&self, local_x: f32) -> Option<ColumnId> {
        let core = self.core.borrow();
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        let slots: Vec<_> = core.hts.try_column_layout()?.header_slots().collect();
        drop(core);

        if slots.is_empty() {
            return None;
        }

        for slot in &slots[..slots.len().saturating_sub(1)] {
            let sep_x = slot.x + slot.width - 1.0;
            let test_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                local_x + scroll_x
            } else {
                local_x
            };
            if (test_x - sep_x).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return Some(slot.column_id);
            }
        }
        None
    }

    /// Get resolved width for a column.
    fn get_column_width(&self, column_id: ColumnId) -> Option<f32> {
        let core = self.core.borrow();
        core.hts
            .try_column_layout()?
            .get(column_id)
            .map(|s| s.width)
    }

    /// Apply column width change via HTS.
    fn apply_column_width(&mut self, column_id: ColumnId, width: f32) {
        self.core
            .borrow_mut()
            .hts
            .set_column_width(column_id, width);
    }

    /// Finalize resize: clear all resize state.
    fn finalize_resize(&mut self) {
        self.resize_state = ResizeState::Idle;
        let mut core = self.core.borrow_mut();
        core.active_resize_separator = None;
        core.hovered_separator = None;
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
        let body_h = (h - header_h - self.footer_height).max(0.0);

        // Resolve column geometry at composite level — before child layout.
        // Body (TreeViewBody) is a pure consumer; resolution happens exactly once here.
        self.core.borrow_mut().hts.resolve_geometry(w);

        // Delegate to ScrollArea child (children[0]), positioned below header.
        if !children.is_empty() {
            let c = Constraints::new(w, w, body_h, body_h);
            cx.layout_child(children[0], c);
            cx.set_child_rect(children[0], RectF::new(0.0, header_h, w, body_h));
        }

        // Layout footer (children[1]) below body.
        if children.len() > 1 {
            let fc = Constraints::new(w, w, self.footer_height, self.footer_height);
            cx.layout_child(children[1], fc);
            cx.set_child_rect(
                children[1],
                RectF::new(0.0, header_h + body_h, w, self.footer_height),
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

        // Collect column slots, titles, scroll_x, and separator state in a single borrow.
        let core = self.core.borrow();
        let slots: Vec<_> = core.hts.column_layout().header_slots().collect();
        let titles: Vec<_> = slots
            .iter()
            .map(|s| core.column_titles.get(&s.column_id).cloned())
            .collect();
        let scroll_x = core
            .horizontal_scroll_link
            .as_ref()
            .map_or(0.0, |l| l.get());
        let hovered_sep = core.hovered_separator;
        let active_sep = core.active_resize_separator;
        drop(core);

        let font_size = theme.typography.font_size;
        let text_padding = theme.list_geom.padding_x;
        let header_text_color = theme.colors.typography.secondary;
        let separator_color = theme.colors.borders.default;
        // DEBUG: bright red separator highlight for visual validation.
        let separator_highlight = Color::from_srgb(1.0, 0.0, 0.0, 1.0);

        // Clip header content (matches ListView header clip).
        cx.scene.begin_clip(header_rect, None);

        let slot_count = slots.len();
        for (i, (slot, title)) in slots.iter().zip(titles.iter()).enumerate() {
            // Scroll-domain-aware X: subtract scroll_x for scrollable columns.
            let visual_x = if slot.scroll_domain == ColumnScrollDomain::Scrollable {
                rect.x + slot.x - scroll_x
            } else {
                rect.x + slot.x
            };

            // Column title text.
            if let Some(title) = title {
                let run = cx.text_engine.shape(title, font_size);
                let text_y = rect.y + (header_h - run.height) / 2.0;
                let text_x = visual_x + text_padding;
                cx.text_engine
                    .draw(&run, text_x, text_y, header_text_color, cx.scene);
            }

            // Column separator (right edge). Skip after last column.
            if i < slot_count - 1 {
                let is_active = active_sep == Some(slot.column_id);
                let is_hovered = hovered_sep == Some(slot.column_id);
                // DEBUG: 2px during active drag, 1px otherwise.
                let (sep_width, sep_color) = if is_active {
                    (2.0, separator_highlight)
                } else if is_hovered {
                    (1.0, separator_highlight)
                } else {
                    (1.0, separator_color)
                };
                let sep_x = (visual_x + slot.width - sep_width).round();
                cx.scene.push_rect(
                    RectF::new(sep_x, rect.y, sep_width, header_h),
                    sep_color,
                    LAYER_CONTENT,
                    None,
                );
            }
        }

        cx.scene.end_clip();

        // Header bottom border (outside clip, full width — matches ListView).
        cx.scene.push_rect(
            RectF::new(rect.x, rect.y + header_h - 1.0, rect.width, 1.0),
            separator_color,
            LAYER_CONTENT,
            None,
        );
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let Event::Pointer(pe) = event else {
            return false;
        };

        match pe.kind {
            // =================================================================
            // PointerMove: hover detection (Idle) or resize tracking (Armed/Dragging)
            // =================================================================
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

                    // Accept separator hover in header or footer band; reject body band.
                    let local_y = pe.global_pos.1 - rect.y;
                    let in_header = local_y >= 0.0 && local_y < self.header_height;
                    let body_h = (rect.height - self.header_height - self.footer_height).max(0.0);
                    let in_footer = self.footer_height > 0.0
                        && local_y >= self.header_height + body_h
                        && local_y < self.header_height + body_h + self.footer_height;
                    if !in_header && !in_footer {
                        if self.core.borrow().hovered_separator.is_some() {
                            self.core.borrow_mut().hovered_separator = None;
                        }
                        return false;
                    }

                    let local_x = pe.global_pos.0 - rect.x;
                    let hit_sep = self.hit_test_separator(local_x);
                    self.core.borrow_mut().hovered_separator = hit_sep;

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
                    // First move after arm → transition to Dragging + capture.
                    self.resize_state = ResizeState::Dragging {
                        column_id,
                        start_x,
                        initial_width,
                    };
                    cx.capture_pointer(PointerButton::Primary);

                    let delta_x = pe.global_pos.0 - start_x;
                    let new_width = (initial_width + delta_x).max(0.0);
                    self.apply_column_width(column_id, new_width);
                    cx.invalidate_layout();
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
                    let new_width = (initial_width + delta_x).max(0.0);
                    self.apply_column_width(column_id, new_width);
                    cx.invalidate_layout();
                    cx.request_continuous_frames();
                    cx.request_cursor(CursorIcon::ColResize);
                    true
                }
            },

            // =================================================================
            // PointerDown: arm resize if on separator
            // =================================================================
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

                // Arm resize in header or footer band; reject body band.
                let local_y = pe.global_pos.1 - rect.y;
                let in_header = local_y >= 0.0 && local_y < self.header_height;
                let body_h = (rect.height - self.header_height - self.footer_height).max(0.0);
                let in_footer = self.footer_height > 0.0
                    && local_y >= self.header_height + body_h
                    && local_y < self.header_height + body_h + self.footer_height;
                if !in_header && !in_footer {
                    return false;
                }

                let local_x = pe.global_pos.0 - rect.x;
                let Some(column_id) = self.hit_test_separator(local_x) else {
                    return false;
                };

                let initial_width = self.get_column_width(column_id).unwrap_or(100.0);
                self.resize_state = ResizeState::Armed {
                    column_id,
                    start_x: pe.global_pos.0,
                    initial_width,
                };
                self.core.borrow_mut().active_resize_separator = Some(column_id);
                cx.request_cursor(CursorIcon::ColResize);
                true
            }

            // =================================================================
            // PointerUp: finalize resize
            // =================================================================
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

            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "TreeView"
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
