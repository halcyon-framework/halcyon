// RFC-HAL-310: GridViewBody — Card painter for the grid.
//
// Lives inside a ScrollArea. Paints all card rows.
// ScrollArea handles clipping and scroll offset.
// Phase 1: paints ALL cards; ScrollArea clips. Optimize in later phase if needed.

use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT, RoundedCorners};
use crate::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::utils::id::WidgetInternalId;
use crate::widgets::tabular_view::data_adapter::DataSource;
use crate::widgets::tabular_view::row::RowId;

use super::card_painter::CardPainter;
use super::grid_view::{GridAlignment, GridViewState};

use std::cell::RefCell;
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
    painter: Rc<dyn CardPainter>,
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

            // Delegate to CardPainter for interior
            let row_id = snap.row_ids[item_idx];
            let pad = snap.card_border_width + 4.0;
            let interior = RectF::new(
                card_x + pad,
                card_y + pad,
                snap.card_width - pad * 2.0,
                snap.card_height - pad * 2.0,
            );
            snap.painter
                .paint_card(cx, interior, row_id, false, false, &*source);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn debug_type_name(&self) -> &'static str {
        "GridViewBody"
    }
}
