// =============================================================================
// RFC-HAL-187/188/189/192: ListView — Closed Composite with ScrollArea Body
// =============================================================================
//
// ListView is a closed composite with three regions:
// - Header: Painted directly by ListView, fixed at top
// - Body: ScrollArea child containing ListViewBody (handles scrolling)
// - Footer: Painted directly by ListView, fixed at bottom
//
// ScrollArea handles all scroll mechanics for the body:
// - Scroll state and smooth scrolling
// - Event coalescing, frame loop, scheduler, animation
// - Clipping
// - Scrollbar rendering
//
// This avoids reimplementing scroll infrastructure and follows RFC-PM-002:
// scroll transform applied exactly once by ScrollArea.
// =============================================================================

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::event::{Event, EventPhase, KeyCode, KeyEvent};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::scroll_area::ScrollArea;
use crate::widgets::tabular_view::column::ColumnId;
use crate::widgets::tabular_view::data_adapter::DataSource;

use super::body::ListViewBody;
use super::core::ListViewCore;

// =============================================================================
// ListView Widget
// =============================================================================

/// ListView: Closed composite with Header + Body (ScrollArea) + Footer.
///
/// ## Architecture
///
/// ```text
/// ListView (composite)
/// ├── Header region (painted directly, fixed)
/// ├── Body region (ScrollArea child)
/// │   └── ListViewBody (row content)
/// └── Footer region (painted directly, fixed)
/// ```
///
/// ScrollArea handles body scrolling. Header/footer are outside ScrollArea
/// so they don't scroll.
/// Separator hit zone half-width (±3px from separator center).
const SEPARATOR_HIT_HALF_WIDTH: f32 = 3.0;

pub struct ListView<S: DataSource> {
    /// Widget internal ID.
    id: WidgetInternalId,

    /// Shared core state (substrate, adapter, column_titles).
    /// Shared with ListViewBody via Rc.
    core: Rc<RefCell<ListViewCore<S>>>,

    /// Header region height.
    header_height: f32,

    /// Footer region height (not implemented, always 0).
    footer_height: f32,

    /// Cached body rect for layout.
    body_rect: RectF,

    /// Whether body widget has been taken (for tree construction).
    body_taken: bool,

    /// Cached root_inset from theme (set during layout for event hit-testing).
    root_inset: f32,
}

impl<S: DataSource> ListView<S> {
    /// Create a new ListView with a data source.
    ///
    /// After creation, configure columns via `add_column()`, then call
    /// `take_body_scroll_area()` to get the ScrollArea for the body region.
    /// Add that as a child of ListView in the widget tree.
    pub fn new(source: S) -> Self {
        let core = Rc::new(RefCell::new(ListViewCore::new(source)));

        Self {
            id: WidgetInternalId::new(),
            core,
            header_height: 24.0,
            footer_height: 0.0,
            body_rect: RectF::zero(),
            body_taken: false,
            root_inset: 0.0,
        }
    }

    /// Add a column with title and width. Returns the ColumnId.
    pub fn add_column(&mut self, title: &str, width: f32) -> ColumnId {
        self.core.borrow_mut().add_column(title, width)
    }

    /// Get mutable access to the data adapter.
    pub fn adapter_mut(
        &mut self,
    ) -> std::cell::RefMut<'_, crate::widgets::tabular_view::data_adapter::DataAdapter<S>> {
        std::cell::RefMut::map(self.core.borrow_mut(), |c| &mut c.adapter)
    }

    /// Take the body ScrollArea widget for tree construction.
    ///
    /// Call this once after configuring columns, then add the returned
    /// ScrollArea as a child of ListView in the widget tree.
    ///
    /// # Panics
    /// Panics if called more than once.
    pub fn take_body_scroll_area(&mut self) -> ScrollArea {
        if self.body_taken {
            panic!("ListView::take_body_scroll_area() called more than once");
        }
        self.body_taken = true;

        // Create body widget with shared core.
        let body = ListViewBody::new(self.core.clone());

        // Create ScrollArea (unwired - will be wired when added to tree).
        // The body widget will be added as ScrollArea's content child.
        ScrollArea::new_unwired()
    }

    /// Create the body content widget (ListViewBody).
    ///
    /// This is separate from ScrollArea creation so the tree can wire them.
    pub fn create_body_widget(&self) -> ListViewBody<S> {
        ListViewBody::new(self.core.clone())
    }

    /// Get total row count.
    pub fn row_count(&self) -> usize {
        self.core.borrow().row_count()
    }

    // =========================================================================
    // Keyboard Handling
    // =========================================================================

    fn handle_keyboard(&mut self, event: &KeyEvent) -> bool {
        if !event.is_down {
            return false;
        }

        let shift = event.modifiers.shift;
        let ctrl_or_cmd = event.modifiers.ctrl || event.modifiers.meta;

        let mut core = self.core.borrow_mut();

        match event.key_code {
            KeyCode::Up => {
                core.handle_nav_up(shift, ctrl_or_cmd);
                true
            }
            KeyCode::Down => {
                core.handle_nav_down(shift, ctrl_or_cmd);
                true
            }
            KeyCode::Home => {
                core.handle_nav_home(shift, ctrl_or_cmd);
                true
            }
            KeyCode::End => {
                core.handle_nav_end(shift, ctrl_or_cmd);
                true
            }
            KeyCode::PageUp => {
                core.handle_nav_page_up(shift, ctrl_or_cmd);
                true
            }
            KeyCode::PageDown => {
                core.handle_nav_page_down(shift, ctrl_or_cmd);
                true
            }
            _ => false,
        }
    }

    // =========================================================================
    // Separator Hit Testing
    // =========================================================================

    /// Hit-test for separator hover. Returns ColumnId if pointer is over a separator.
    ///
    /// INV-HOVER-NO-CAPTURE: This is detection only, no capture.
    /// INV-HOVER-NO-DRAG: This does not arm any drag state.
    fn hit_test_separator(&self, local_x: f32) -> Option<ColumnId> {
        // No Y restriction: separator is active along full column height.
        // Separators visually extend through header and body rows.

        let core = self.core.borrow();

        // Check each column separator (at right edge of column).
        // Use same geometry as paint: root_inset + slot.x + slot.width - 1.0
        for slot in core.substrate.geometry_view().header_slots() {
            let sep_x_local = self.root_inset + slot.x + slot.width - 1.0;

            // Check if within hit zone.
            if (local_x - sep_x_local).abs() <= SEPARATOR_HIT_HALF_WIDTH {
                return Some(slot.column_id);
            }
        }

        None
    }
}

impl<S: DataSource + 'static> WidgetDowncast for ListView<S> {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: DataSource + 'static> Widget for ListView<S> {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        let available_width = constraints.max_width;
        let available_height = constraints.max_height;

        // Get header height from substrate.
        self.header_height = self.core.borrow().substrate.header().height();

        // Cache root_inset for event hit-testing (must match paint coordinates).
        self.root_inset = cx.theme.geometry.root_inset;

        // Body height: remaining space after header and footer.
        let body_height = (available_height - self.header_height - self.footer_height).max(0.0);
        self.body_rect = RectF::new(0.0, self.header_height, available_width, body_height);

        // Configure substrate body viewport and cache viewport height.
        {
            let mut core = self.core.borrow_mut();
            let body_viewport = RectF::new(0.0, 0.0, available_width, body_height);
            core.substrate.set_body_viewport(body_viewport);
            core.viewport_height = body_height;
        }

        // Layout ScrollArea child (body) with body constraints.
        // Position it at the body region (below header).
        if !children.is_empty() {
            let body_constraints =
                Constraints::new(available_width, available_width, body_height, body_height);
            cx.layout_child(children[0], body_constraints);

            // Position child at body region (y = header_height).
            let child_rect = RectF::new(0.0, self.header_height, available_width, body_height);
            cx.set_child_rect(children[0], child_rect);
        }

        // ListView fills allocated space.
        let size = Size::new(available_width, available_height);
        LayoutResult::new(size, size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, children: &[NodeId]) {
        let core = self.core.borrow();

        // Paint overall background.
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.content, 0, None);

        let font_size = cx.theme.typography.font_size;
        let text_padding = cx.theme.list_geom.padding_x;

        // ScrollArea positions body content at root_inset. Apply same offset to header
        // so columns align with body cells.
        let root_inset = cx.theme.geometry.root_inset;

        // =====================================================================
        // HEADER PAINTING (fixed at top)
        // =====================================================================
        let header_y = rect.y;
        let header_rect = RectF::new(rect.x, header_y, rect.width, self.header_height);
        cx.scene
            .push_rect(header_rect, cx.theme.colors.surfaces.level2, 0, None);

        // Paint header cells (offset by root_inset to align with body).
        for slot in core.substrate.geometry_view().header_slots() {
            let cell_rect = RectF::new(
                rect.x + root_inset + slot.x,
                header_y,
                slot.width,
                self.header_height,
            );

            if let Some(title) = core.column_titles.get(&slot.column_id) {
                let run = cx.text_engine.shape(title, font_size);
                let text_y = header_y + (self.header_height - run.height) / 2.0;
                cx.text_engine.draw(
                    &run,
                    cell_rect.x + text_padding,
                    text_y,
                    cx.theme.colors.typography.secondary,
                    cx.scene,
                );
            }
            // Column separators painted in paint_overlay for full height.
        }

        // Header bottom border.
        let header_border_rect =
            RectF::new(rect.x, header_y + self.header_height - 1.0, rect.width, 1.0);
        cx.scene
            .push_rect(header_border_rect, cx.theme.colors.borders.subtle, 0, None);

        // =====================================================================
        // BODY REGION (painted by ScrollArea child via tree traversal)
        // =====================================================================
        // Children are painted by the tree traversal, not here.
        // The ScrollArea child handles body clipping and scrolling.
        let _ = children; // Children painted by traversal

        // =====================================================================
        // FOOTER PAINTING (fixed at bottom, not implemented)
        // =====================================================================
        // Footer would be painted here if implemented.
    }

    fn paint_overlay(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _tree_widget_id: crate::utils::id::TreeWidgetId,
    ) {
        let core = self.core.borrow();

        // Same root_inset offset as header painting to align separators.
        let root_inset = cx.theme.geometry.root_inset;

        // Paint column separators spanning header only.
        // Body separators are painted by ListViewBody (inside ScrollArea clipping).
        for slot in core.substrate.geometry_view().header_slots() {
            let sep_x = rect.x + root_inset + slot.x + slot.width - 1.0;

            // INV-HOVER-VISUAL-ONLY: Subtle highlight when hovered.
            // INV-HOVER-VISUAL-CONSISTENCY: Header and body render identically.
            // Hovered separator gets slightly thicker and brighter.
            let is_hovered = core.hovered_separator == Some(slot.column_id);
            let (sep_width, sep_color) = if is_hovered {
                // Hovered: 2px width, stronger color (default border color).
                (2.0, cx.theme.colors.borders.default)
            } else {
                // Normal: 1px width, subtle color.
                (1.0, cx.theme.colors.borders.subtle)
            };

            let sep_rect = RectF::new(sep_x, rect.y, sep_width, self.header_height);
            cx.scene.push_rect(sep_rect, sep_color, 0, None);
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        match event {
            Event::Key(ke) => {
                // Keyboard only in Target phase.
                if phase != EventPhase::Target {
                    return false;
                }
                // Keyboard navigation handled here; scroll reveal happens in post_layout phase
                // via ListViewBody's take_requested_scroll_y() being checked in
                // post_layout_resolve_scroll_anchors().
                self.handle_keyboard(ke)
            }
            Event::Pointer(pe) => {
                // =========================================================================
                // Separator Hover Detection (Target + Bubble phases)
                //
                // Target phase: Pointer directly over ListView header region.
                // Bubble phase: Pointer over body (bubbles from ScrollArea child).
                //
                // INV-HOVER-NO-CAPTURE: Detection only, no pointer capture.
                // INV-HOVER-NO-DRAG: Does not arm drag or resize.
                // INV-HOVER-FORWARD-STABLE: Body events arrive via Bubble from ScrollArea.
                // =========================================================================
                match pe.kind {
                    crate::core::event::PointerEventKind::Move => {
                        // Handle in both Target (header) and Bubble (body) phases.
                        if phase != EventPhase::Target && phase != EventPhase::Bubble {
                            return false;
                        }

                        // INV-HOVER-FORWARD-NO-CAPTURE: Skip hover during capture.
                        if cx.has_pointer_capture() {
                            return false;
                        }

                        let Some(rect) = cx.widget_global_rect() else {
                            return false;
                        };

                        // Compute local X for hit-testing.
                        let local_x = pe.global_pos.0 - rect.x;

                        // Hit-test separator (no Y restriction - active along full height).
                        let hit_sep = self.hit_test_separator(local_x);

                        // Update hover state in shared core (for ListViewBody paint).
                        // INV-HOVER-SHARED-READONLY: Only ListView mutates; body observes.
                        self.core.borrow_mut().hovered_separator = hit_sep;

                        // Request cursor if hovering separator.
                        // INV-HOVER-VISUAL-ONLY: Cursor is the primary affordance.
                        if hit_sep.is_some() {
                            cx.request_cursor(crate::core::event::CursorIcon::ColResize);
                        }

                        false // Don't consume - allow other handlers to process.
                    }
                    _ => {
                        // Other pointer events only in Target phase.
                        if phase != EventPhase::Target {
                            return false;
                        }
                        false
                    }
                }
            }
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.core.borrow_mut().focused = true;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.core.borrow_mut().focused = false;
    }

    fn debug_type_name(&self) -> &'static str {
        "ListView"
    }
}
