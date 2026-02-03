// =============================================================================
// ListViewBody: Row content widget for ListView body region
// =============================================================================
//
// This widget paints rows and is the content of ScrollArea.
// It shares state with ListView via Rc<RefCell<ListViewCore>>.
//
// ScrollArea handles:
// - Scroll state and smooth scrolling
// - Scroll event handling
// - Clipping
// - Scrollbar rendering
//
// ListViewBody handles:
// - Row painting at layout positions (NO scroll math - ScrollArea does that)
// - Row hit-testing
// - Cell rendering
// - Focus highlight rendering
// =============================================================================

use std::cell::RefCell;
use std::rc::Rc;

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::data_adapter::{CellValue, DataSource, ValueState};

use super::core::ListViewCore;

/// Body widget that renders rows inside ScrollArea.
///
/// This widget paints at layout positions WITHOUT scroll arithmetic.
/// ScrollArea handles all scroll transforms via its scroll_offset().
pub struct ListViewBody<S: DataSource> {
    id: WidgetInternalId,
    /// Shared core state with ListView.
    core: Rc<RefCell<ListViewCore<S>>>,

    // =========================================================================
    // RFC-HAL-135: Drag Selection State (mirrors List2)
    // =========================================================================
    /// Drag selection active.
    drag_active: bool,
    /// Drag anchor index (row where drag started).
    drag_anchor: Option<usize>,
    /// Last index during drag (for change detection).
    drag_last_index: Option<usize>,
    /// Whether drag extended selection (moved to different row).
    drag_did_extend: bool,
    /// Whether this drag started with Shift modifier.
    drag_is_shift: bool,
}

impl<S: DataSource> ListViewBody<S> {
    pub fn new(core: Rc<RefCell<ListViewCore<S>>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
            drag_active: false,
            drag_anchor: None,
            drag_last_index: None,
            drag_did_extend: false,
            drag_is_shift: false,
        }
    }

    // =========================================================================
    // Hit Testing
    // =========================================================================

    /// Hit-test to find the row index at a given local Y coordinate.
    /// Returns None if outside content.
    fn hit_test_item(&self, local_y: f32) -> Option<usize> {
        let core = self.core.borrow();
        // Hit-test using substrate (handles scroll offset internally).
        let hit_result = core.substrate.body_hit_test(0.0, local_y)?;
        let row_id = match hit_result {
            crate::widgets::tabular_view::body::BodyHitResult::Cell(cell_id) => cell_id.row_id,
            crate::widgets::tabular_view::body::BodyHitResult::TreeControl { row_index } => {
                core.substrate.row_model().get(row_index)?
            }
        };
        core.row_id_to_index(row_id)
    }

    // =========================================================================
    // Drag State Cleanup
    // =========================================================================

    /// Finalize drag and clean up transient drag state.
    fn finalize_drag(&mut self) {
        self.drag_active = false;
        self.drag_anchor = None;
        self.drag_last_index = None;
        self.drag_did_extend = false;
        self.drag_is_shift = false;
    }
}

impl<S: DataSource + 'static> WidgetDowncast for ListViewBody<S> {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: DataSource + 'static> Widget for ListViewBody<S> {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let core = self.core.borrow();

        // Body fills available width, content height from substrate.
        let available_width = constraints.max_width;
        let content_height = core.substrate.body().content_height();

        // Prepare substrate evaluation for the available width.
        // This must happen here so realized_rows are computed.
        drop(core);
        {
            let mut core = self.core.borrow_mut();
            core.substrate.prepare_evaluation(available_width);
        }

        // Return size: fill width, content height for scrolling.
        let size = Size::new(available_width, content_height);
        LayoutResult::new(size, size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let core = self.core.borrow();

        let list_colors = &cx.theme.colors.list;
        let text_padding = cx.theme.list_geom.padding_x;
        let font_size = cx.theme.typography.font_size;

        // Get realized rows from substrate.
        let realized_rows = core.substrate.body().realized_rows();

        // Whether the ListView has keyboard focus (affects selection appearance).
        let list_focused = core.focused;

        // Paint rows at their layout positions.
        // NO scroll arithmetic here - ScrollArea handles that via scroll_offset().
        // RFC-PM-002: Paint at layout-assigned positions.
        for row_projection in realized_rows {
            // Row position in content space (scroll applied by ScrollArea).
            let row_y = rect.y + row_projection.y_offset;
            let row_height = row_projection.height;
            let row_rect = RectF::new(rect.x, row_y, rect.width, row_height);

            // Check if row is selected.
            let is_selected = core
                .substrate
                .ordered_selection()
                .is_selected(row_projection.row_id);

            // Check if row is focused.
            let is_focused = core.is_row_focused(row_projection.row_id);

            // Background color (matches List2 priority).
            let bg_color = if is_selected {
                if list_focused {
                    list_colors.row_selected
                } else {
                    list_colors.row_selected_inactive
                }
            } else if row_projection.row_index % 2 == 1 {
                list_colors.row_background_alt
            } else {
                list_colors.row_background
            };
            cx.scene.push_rect(row_rect, bg_color, 0, None);

            // Paint focus outline (visible when row is focused, regardless of list focus).
            if is_focused {
                cx.scene
                    .push_border_rect(row_rect, cx.theme.colors.borders.focus, 1.0, 1, None);
            }

            // Text color.
            let text_color = if is_selected {
                list_colors.text_selected
            } else {
                list_colors.text
            };

            // Paint cells using geometry slots.
            for slot in core.substrate.geometry_view().body_slots() {
                let cell_x = rect.x + slot.x;

                // Read cell value.
                let cell_value = core
                    .adapter
                    .read_cell(row_projection.row_id, slot.column_id);
                let text = match cell_value {
                    ValueState::Ready(CellValue::String(s)) => s,
                    ValueState::Ready(CellValue::Int(n)) => format!("{}", n),
                    ValueState::Ready(CellValue::Float(f)) => format!("{:.2}", f),
                    ValueState::Ready(CellValue::Bool(b)) => format!("{}", b),
                    ValueState::Ready(CellValue::Null) => "—".to_string(),
                    ValueState::Pending => "...".to_string(),
                    ValueState::Missing => "".to_string(),
                    ValueState::Denied { .. } => "[denied]".to_string(),
                    ValueState::Error { .. } => "[error]".to_string(),
                };

                // Vertically center text.
                let run = cx.text_engine.shape(&text, font_size);
                let text_y = row_y + (row_height - run.height) / 2.0;

                cx.text_engine
                    .draw(&run, cell_x + text_padding, text_y, text_color, cx.scene);
            }
        }

        // Paint column separators in body region.
        // These are in the same coordinate space as cells, so they align.
        for slot in core.substrate.geometry_view().header_slots() {
            let sep_x = rect.x + slot.x + slot.width - 1.0;
            let sep_rect = RectF::new(sep_x, rect.y, 1.0, rect.height);
            cx.scene
                .push_rect(sep_rect, cx.theme.colors.borders.subtle, 0, None);
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let Some(rect) = cx.widget_global_rect() else {
            return false;
        };

        // Handle pointer events for selection and drag.
        if let Event::Pointer(pe) = event {
            // Compute local coordinates for hit-testing.
            let _local_x = pe.global_pos.0 - rect.x;
            let local_y = pe.global_pos.1 - rect.y;

            match pe.kind {
                // =============================================================
                // Move: Drag selection update (Capture + Target phases)
                // =============================================================
                PointerEventKind::Move => {
                    if phase == EventPhase::Capture || phase == EventPhase::Target {
                        if self.drag_active {
                            let hit_index = self.hit_test_item(local_y);
                            if let (Some(_anchor), Some(current)) = (self.drag_anchor, hit_index) {
                                if self.drag_last_index != hit_index {
                                    // Extend selection to current row.
                                    let mut core = self.core.borrow_mut();
                                    core.action_drag_select(current);
                                    if self.drag_anchor != hit_index {
                                        self.drag_did_extend = true;
                                    }
                                    self.drag_last_index = hit_index;
                                }
                            }
                        }
                    }
                    false
                }

                // =============================================================
                // Down: Start drag session (Target phase for ListViewBody)
                // =============================================================
                PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                    if phase == EventPhase::Target {
                        let hit_index = self.hit_test_item(local_y);

                        if let Some(idx) = hit_index {
                            let is_ctrl_or_cmd = pe.modifiers.ctrl || pe.modifiers.meta;
                            let is_shift = pe.modifiers.shift;

                            let mut core = self.core.borrow_mut();

                            if is_ctrl_or_cmd {
                                // Ctrl+click: toggle selection, no drag.
                                core.action_ctrl_click(idx);
                            } else if is_shift {
                                // Shift+click: set anchor at clicked row, then start drag session.
                                // This anchors the drag at the shift+clicked row, not the previous anchor.
                                core.action_click(idx); // Sets substrate anchor to idx
                                drop(core); // Release borrow before cx call
                                cx.capture_pointer(PointerButton::Primary);
                                self.drag_active = true;
                                self.drag_anchor = Some(idx);
                                self.drag_last_index = Some(idx);
                                self.drag_did_extend = false;
                                self.drag_is_shift = true;
                            } else {
                                // Plain click: select row and set substrate anchor,
                                // then start drag session.
                                core.action_click(idx);
                                // Capture pointer to receive Move/Up events during drag.
                                drop(core); // Release borrow before cx call
                                cx.capture_pointer(PointerButton::Primary);
                                self.drag_active = true;
                                self.drag_anchor = Some(idx);
                                self.drag_last_index = Some(idx);
                                self.drag_did_extend = false;
                                self.drag_is_shift = false;
                            }
                        } else {
                            // Clicked empty space - finalize any drag session.
                            self.finalize_drag();
                        }
                    }
                    false
                }

                // =============================================================
                // Up: End drag session (Capture + Target phases)
                // =============================================================
                PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                    if phase == EventPhase::Capture || phase == EventPhase::Target {
                        if self.drag_active {
                            let did_extend = self.drag_did_extend;
                            let anchor_idx = self.drag_anchor;
                            let was_shift = self.drag_is_shift;

                            // Clear drag state.
                            self.finalize_drag();

                            if was_shift && !did_extend {
                                // Shift+click with no drag movement: perform shift-click.
                                if let Some(idx) = anchor_idx {
                                    let mut core = self.core.borrow_mut();
                                    core.action_shift_click(idx);
                                }
                            }
                            // Shift gestures never activate, return consumed.
                            if was_shift {
                                return true;
                            }
                        }
                    }
                    false
                }

                _ => false,
            }
        } else {
            false
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "ListViewBody"
    }

    /// Sync scroll position from ScrollArea to substrate.
    /// Called by ScrollArea when scroll position changes.
    fn sync_scroll(&mut self, scroll_y: f32) -> bool {
        let mut core = self.core.borrow_mut();
        core.substrate.set_scroll_y(scroll_y);
        core.substrate.update_visible_range_from_scroll(scroll_y)
    }

    /// Take requested scroll Y for focus-driven auto-scroll.
    fn take_requested_scroll_y(&mut self) -> Option<f32> {
        self.core.borrow_mut().take_requested_scroll_y()
    }
}
