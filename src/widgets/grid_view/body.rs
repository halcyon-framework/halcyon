// RFC-HAL-310: GridViewBody — Card painter for the grid.
//
// Lives inside a ScrollArea. Paints all card rows.
// ScrollArea handles clipping and scroll offset.
// Phase 1: paints ALL cards; ScrollArea clips. Optimize in later phase if needed.
// Phase 2: Selection via OrderedSelectionState + pointer event handling.
// Phase 3: Focus ring rendering.
// Phase 4: Hover, double-click.

use crate::core::event::{Event, EventPhase, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::ordered_selection::{OrderedSelectionAction, reduce_ordered_selection};
use crate::core::paint::{Color, LAYER_CONTENT, RoundedCorners};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::data_adapter::DataSource;
use crate::widgets::tabular_view::row::RowId;

use super::grid_view::{GridAlignment, GridViewEvent, GridViewPolicy, GridViewState, RowIdOracle};

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

/// Snapshot of config values needed during paint, extracted from GridViewState
/// to avoid holding the RefCell borrow during painter callbacks.
struct PaintSnapshot {
    cols: usize,
    item_count: usize,
    col_stride: f32,
    row_stride: f32,
    left_pad: f32,
    card_width: f32,
    card_height: f32,
    card_radius: f32,
    card_bg: Option<Color>,
    card_border: Option<Color>,
    card_border_width: f32,
    row_ids: Vec<RowId>,
    selected_keys: HashSet<RowId>,
    focus_key: Option<RowId>,
    focused: bool,
    hovered_index: Option<usize>,
    painter: Rc<dyn super::card_painter::CardPainter>,
}

pub struct GridViewBody<S: DataSource> {
    id: WidgetInternalId,
    pub(crate) state: Rc<RefCell<GridViewState>>,
    source: Rc<RefCell<S>>,
}

impl<S: DataSource> GridViewBody<S> {
    pub(crate) fn new(state: Rc<RefCell<GridViewState>>, source: Rc<RefCell<S>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state,
            source,
        }
    }

    /// Hit test: given a local position, return the card index if hit.
    fn hit_test_card(&self, px: f32, py: f32, state: &GridViewState) -> Option<usize> {
        let cfg = &state.config;
        let cols = state.columns.max(1);
        let col_stride = cfg.card_width + cfg.gap_x;
        let row_stride = cfg.card_height + cfg.gap_y;

        let total_w = cols as f32 * cfg.card_width + (cols as f32 - 1.0).max(0.0) * cfg.gap_x;
        let left_pad = match cfg.alignment {
            GridAlignment::Center => ((state.available_width - total_w) / 2.0).max(0.0),
            GridAlignment::Left => 0.0,
        };

        let col = ((px - left_pad) / col_stride).floor() as isize;
        let row = (py / row_stride).floor() as isize;

        if col < 0 || col >= cols as isize || row < 0 {
            return None;
        }

        // Check pointer is inside card, not in gap
        let card_x = left_pad + col as f32 * col_stride;
        let card_y = row as f32 * row_stride;
        if px < card_x || px > card_x + cfg.card_width {
            return None;
        }
        if py < card_y || py > card_y + cfg.card_height {
            return None;
        }

        let idx = row as usize * cols + col as usize;
        if idx < state.row_ids.len() {
            Some(idx)
        } else {
            None
        }
    }
}

impl<S: DataSource + 'static> WidgetDowncast for GridViewBody<S> {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl<S: DataSource + 'static> Widget for GridViewBody<S> {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let state = self.state.borrow();
        let cfg = &state.config;
        let item_count = state.row_ids.len();
        let cols = state.columns.max(1);
        let rows = (item_count + cols - 1) / cols;
        let content_h = if rows == 0 {
            0.0
        } else {
            rows as f32 * (cfg.card_height + cfg.gap_y) - cfg.gap_y
        };
        let width = constraints.max_width;
        LayoutResult::new(Size::new(width, content_h), Size::new(width, content_h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Extract everything from state into a snapshot, then drop the borrow
        // so painter.paint_card can be called without RefCell conflicts.
        let snap = {
            let state = self.state.borrow();
            let cfg = &state.config;
            let cols = state.columns.max(1);
            let item_count = state.row_ids.len();
            let col_stride = cfg.card_width + cfg.gap_x;
            let row_stride = cfg.card_height + cfg.gap_y;

            let total_cards_w =
                cols as f32 * cfg.card_width + (cols as f32 - 1.0).max(0.0) * cfg.gap_x;
            let left_pad = match cfg.alignment {
                GridAlignment::Center => ((rect.width - total_cards_w) / 2.0).max(0.0),
                GridAlignment::Left => 0.0,
            };

            PaintSnapshot {
                cols,
                item_count,
                col_stride,
                row_stride,
                left_pad,
                card_width: cfg.card_width,
                card_height: cfg.card_height,
                card_radius: cfg.card_radius,
                card_bg: cfg.card_background,
                card_border: cfg.card_border,
                card_border_width: cfg.card_border_width,
                row_ids: state.row_ids.clone(),
                selected_keys: state.selection.selected_keys.clone(),
                focus_key: state.selection.focus_key,
                focused: state.focused,
                hovered_index: state.hovered_index,
                painter: state.painter.clone(),
            }
        };

        let source = self.source.borrow();

        for item_idx in 0..snap.item_count {
            let row = item_idx / snap.cols;
            let col = item_idx % snap.cols;

            let card_x = rect.x + snap.left_pad + col as f32 * snap.col_stride;
            let card_y = rect.y + row as f32 * snap.row_stride;
            let card_rect = RectF::new(card_x, card_y, snap.card_width, snap.card_height);

            // Card background
            let bg = snap.card_bg.unwrap_or(cx.theme.colors.surfaces.level1);
            cx.scene.push_rounded_rect(
                card_rect,
                bg,
                RoundedCorners::uniform(snap.card_radius),
                LAYER_CONTENT,
                None,
            );

            // Card border
            if let Some(bc) = snap.card_border {
                cx.scene.push_border_rounded_rect(
                    card_rect,
                    bc,
                    snap.card_border_width,
                    RoundedCorners::uniform(snap.card_radius),
                    LAYER_CONTENT + 1,
                    None,
                );
            }

            // Hover highlight (Phase 4)
            let is_hovered = snap.hovered_index == Some(item_idx);
            if is_hovered {
                cx.scene.push_rounded_rect(
                    card_rect,
                    cx.theme.colors.list.row_hover.with_alpha(0.5),
                    RoundedCorners::uniform(snap.card_radius),
                    LAYER_CONTENT + 1,
                    None,
                );
            }

            // Selection highlight (Phase 2)
            let row_id = snap.row_ids[item_idx];
            let is_selected = snap.selected_keys.contains(&row_id);
            if is_selected {
                cx.scene.push_rounded_rect(
                    card_rect,
                    cx.theme.colors.accents.primary.with_alpha(0.15),
                    RoundedCorners::uniform(snap.card_radius),
                    LAYER_CONTENT + 2,
                    None,
                );
                cx.scene.push_border_rounded_rect(
                    card_rect,
                    cx.theme.colors.accents.primary,
                    2.0,
                    RoundedCorners::uniform(snap.card_radius),
                    LAYER_CONTENT + 3,
                    None,
                );
            }

            // Focus ring (Phase 3)
            if snap.focused && snap.focus_key == Some(row_id) {
                cx.scene.push_border_rounded_rect(
                    card_rect,
                    cx.theme.colors.borders.focus,
                    2.0,
                    RoundedCorners::uniform(snap.card_radius),
                    LAYER_CONTENT + 4,
                    None,
                );
            }

            // Delegate to CardPainter for interior
            let pad = snap.card_border_width + 4.0;
            let interior = RectF::new(
                card_x + pad,
                card_y + pad,
                snap.card_width - pad * 2.0,
                snap.card_height - pad * 2.0,
            );
            snap.painter
                .paint_card(cx, interior, row_id, is_selected, is_hovered, &*source);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let state = self.state.borrow();
                if matches!(state.config.policy, GridViewPolicy::DisplayOnly) {
                    // Still track hover in DisplayOnly mode
                    drop(state);
                    if let PointerEventKind::Move = pe.kind {
                        let state = self.state.borrow();
                        let new_hover = self.hit_test_card(pe.local_pos.0, pe.local_pos.1, &state);
                        drop(state);
                        let mut state = self.state.borrow_mut();
                        state.hovered_index = new_hover;
                    }
                    return false;
                }
                let hit_index = self.hit_test_card(pe.local_pos.0, pe.local_pos.1, &state);
                drop(state);

                match pe.kind {
                    PointerEventKind::Move => {
                        let state = self.state.borrow();
                        let new_hover = self.hit_test_card(pe.local_pos.0, pe.local_pos.1, &state);
                        drop(state);
                        let mut state = self.state.borrow_mut();
                        state.hovered_index = new_hover;
                        false // don't consume move events
                    }
                    PointerEventKind::Down => {
                        if pe.button != Some(PointerButton::Primary) {
                            return false;
                        }
                        if let Some(idx) = hit_index {
                            let mut state = self.state.borrow_mut();
                            let row_id = state.row_ids[idx];

                            // Double-click detection (Phase 4)
                            let now = std::time::Instant::now();
                            let is_double = state
                                .last_click
                                .map(|(prev_idx, prev_time)| {
                                    prev_idx == idx
                                        && now.duration_since(prev_time).as_millis() < 400
                                })
                                .unwrap_or(false);

                            if is_double {
                                state
                                    .pending_events
                                    .push(GridViewEvent::ItemDoubleClicked(row_id));
                                state.last_click = None;
                                return true;
                            }
                            state.last_click = Some((idx, now));

                            // Normal click selection logic
                            let row_ids_snapshot = state.row_ids.clone();
                            let oracle = RowIdOracle {
                                row_ids: &row_ids_snapshot,
                            };

                            let action = if pe.modifiers.ctrl || pe.modifiers.meta {
                                OrderedSelectionAction::Toggle { key: row_id }
                            } else if pe.modifiers.shift {
                                OrderedSelectionAction::ExtendTo { key: row_id }
                            } else {
                                OrderedSelectionAction::Select { key: row_id }
                            };

                            let result =
                                reduce_ordered_selection(&mut state.selection, action, &oracle);

                            if result.selection_changed {
                                state.pending_events.push(GridViewEvent::SelectionChanged);
                            }
                            state
                                .pending_events
                                .push(GridViewEvent::ItemClicked(row_id));

                            true
                        } else {
                            false
                        }
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "GridViewBody"
    }
}
