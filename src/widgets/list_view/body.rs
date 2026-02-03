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
}

impl<S: DataSource> ListViewBody<S> {
    pub fn new(core: Rc<RefCell<ListViewCore<S>>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            core,
        }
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
        if phase != EventPhase::Target {
            return false;
        }

        let Some(rect) = cx.widget_global_rect() else {
            return false;
        };

        // Handle pointer events for selection.
        if let Event::Pointer(pe) = event {
            if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Primary) {
                let local_x = pe.global_pos.0 - rect.x;
                let local_y = pe.global_pos.1 - rect.y;

                let mut core = self.core.borrow_mut();

                // Hit-test using substrate.
                if let Some(hit_result) = core.substrate.body_hit_test(local_x, local_y) {
                    let row_id = match hit_result {
                        crate::widgets::tabular_view::body::BodyHitResult::Cell(cell_id) => {
                            cell_id.row_id
                        }
                        crate::widgets::tabular_view::body::BodyHitResult::TreeControl {
                            row_index,
                        } => {
                            if let Some(row_id) = core.substrate.row_model().get(row_index) {
                                row_id
                            } else {
                                return false;
                            }
                        }
                    };

                    // Get row index for action methods.
                    let Some(index) = core.row_id_to_index(row_id) else {
                        return false;
                    };

                    // Detect modifiers.
                    let is_ctrl_or_cmd = pe.modifiers.ctrl || pe.modifiers.meta;
                    let is_shift = pe.modifiers.shift;

                    // Handle selection based on modifiers.
                    if is_ctrl_or_cmd {
                        core.action_ctrl_click(index);
                    } else if is_shift {
                        core.action_shift_click(index);
                    } else {
                        core.action_click(index);
                    }

                    return true;
                }
            }
        }

        false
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
