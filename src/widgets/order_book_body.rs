// RFC-HAL-303: OrderBookBody — Row painter for the order book ladder.
//
// Lives inside a ScrollArea. Paints all ask rows, spread indicator,
// and bid rows. ScrollArea handles clipping and scroll offset.

use crate::core::event::{Event, EventPhase, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::order_book::BookSideKind;
use crate::utils::id::WidgetInternalId;
use crate::widgets::order_book::{
    OrderBookEvent, OrderBookState, PriceDirection, find_flash, format_price, format_qty,
    format_total,
};
use std::cell::RefCell;
use std::rc::Rc;

pub struct OrderBookBody {
    id: WidgetInternalId,
    pub(crate) state: Rc<RefCell<OrderBookState>>,
}

impl OrderBookBody {
    pub(crate) fn new(state: Rc<RefCell<OrderBookState>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            state,
        }
    }
}

impl Widget for OrderBookBody {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let state = self.state.borrow();
        let row_h = state.row_h;
        let spread_h = state.spread_h;

        let ask_rows = state.asks.levels.len();
        let bid_rows = state.bids.levels.len();
        let content_h = ask_rows as f32 * row_h + spread_h + bid_rows as f32 * row_h;

        let width = constraints.max_width;
        LayoutResult::new(Size::new(width, content_h), Size::new(width, content_h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let state = self.state.borrow();
        let row_h = state.row_h;
        let spread_h = state.spread_h;
        let font_size = cx.theme.typography.font_size;
        let metrics = cx.text_engine.font_metrics(font_size);
        let text_color = cx.theme.colors.typography.primary;
        let border_color = cx.theme.colors.borders.default;
        let padding_x = cx.theme.list_geom.padding_x;

        let left_margin = 24.0;
        let col_price_left = rect.x + left_margin + padding_x;
        let col_amount_right = rect.x + rect.width * 0.65;
        let col_total_right = rect.x + rect.width - padding_x;

        let ask_count = state.asks.levels.len();
        let bid_count = state.bids.levels.len();

        // Max cumulative for bar scaling
        let max_ask_cum: f64 = state
            .asks
            .levels
            .iter()
            .map(|l| l.quantity)
            .sum::<f64>()
            .max(0.001);
        let max_bid_cum: f64 = state
            .bids
            .levels
            .iter()
            .map(|l| l.quantity)
            .sum::<f64>()
            .max(0.001);
        let max_cum = max_ask_cum.max(max_bid_cum);

        // Pre-compute ask cumulative (index 0 = best ask)
        let mut ask_cum: Vec<f64> = Vec::with_capacity(ask_count);
        {
            let mut c = 0.0;
            for l in &state.asks.levels {
                c += l.quantity;
                ask_cum.push(c);
            }
        }

        let mut y = rect.y;

        // ── Ask rows (reversed: worst at top, best at bottom) ──
        for display_i in 0..ask_count {
            let ask_idx = ask_count - 1 - display_i;
            let level = &state.asks.levels[ask_idx];
            let cum = ask_cum[ask_idx];

            // Cumulative bar
            let bar_frac = (cum / max_cum).min(1.0) as f32;
            let bar_w = rect.width * bar_frac;
            let alpha = 0.15 + 0.40 * bar_frac;
            let bar_color = state.config.ask_color.with_alpha(alpha);
            cx.scene.push_rect(
                RectF::new(rect.x + rect.width - bar_w, y, bar_w, row_h),
                bar_color,
                LAYER_CONTENT + 1,
                None,
            );

            // Text with flash color lerp
            let text_y = y + (row_h - (metrics.ascent + metrics.descent)) / 2.0;
            let new_t = find_flash(&state.new_flashes, level.price, BookSideKind::Ask);
            let qty_t = find_flash(&state.qty_flashes, level.price, BookSideKind::Ask);

            let ask_text = state.config.ask_color;
            let price_c = if new_t > 0.0 {
                ask_text.lerp(Color::WHITE, new_t)
            } else {
                ask_text
            };
            let amount_c = if qty_t > 0.0 {
                text_color.lerp(Color::WHITE, qty_t)
            } else {
                text_color
            };

            // Price (left-aligned)
            let run = cx
                .text_engine
                .shape(&format_price(&state.config, level.price), font_size);
            cx.text_engine
                .draw(&run, col_price_left, text_y, price_c, cx.scene);

            // Amount (right-aligned)
            let amount_text = format_qty(&state.config, level.quantity);
            let (aw, _) = cx.text_engine.measure(&amount_text, font_size);
            let run = cx.text_engine.shape(&amount_text, font_size);
            cx.text_engine
                .draw(&run, col_amount_right - aw, text_y, amount_c, cx.scene);

            // Total (right-aligned)
            let total_text = format_total(&state.config, cum);
            let (tw, _) = cx.text_engine.measure(&total_text, font_size);
            let run = cx.text_engine.shape(&total_text, font_size);
            cx.text_engine
                .draw(&run, col_total_right - tw, text_y, text_color, cx.scene);

            // Hover
            if state.hovered_row == Some(display_i) {
                cx.scene.push_rect(
                    RectF::new(rect.x, y, rect.width, row_h),
                    Color::WHITE.with_alpha(0.10),
                    LAYER_CONTENT + 4,
                    None,
                );
            }

            y += row_h;
        }

        // ── Spread indicator ──
        cx.scene.push_rect(
            RectF::new(rect.x, y, rect.width, 1.0),
            border_color,
            LAYER_CONTENT + 1,
            None,
        );
        let spread_bg = Color::from_srgb(0.15, 0.15, 0.2, 0.8);
        cx.scene.push_rect(
            RectF::new(rect.x, y, rect.width, spread_h),
            spread_bg,
            LAYER_CONTENT + 1,
            None,
        );

        let spread_color = match state.last_direction {
            PriceDirection::Up => Color::from_hex(0x2ECC71),
            PriceDirection::Down => Color::from_hex(0xF05454),
            PriceDirection::Unchanged => text_color,
        };
        let best_ask = state.asks.levels.first().map(|l| l.price);
        let best_bid = state.bids.levels.first().map(|l| l.price);
        let spread_text = match (best_ask, best_bid) {
            (Some(ask), Some(bid)) => format_price(&state.config, ask - bid),
            _ => "\u{2014}".to_string(),
        };
        let (stw, _) = cx.text_engine.measure(&spread_text, font_size);
        let run = cx.text_engine.shape(&spread_text, font_size);
        cx.text_engine.draw(
            &run,
            rect.x + (rect.width - stw) / 2.0,
            y + (spread_h - font_size) / 2.0,
            spread_color,
            cx.scene,
        );
        y += spread_h;

        cx.scene.push_rect(
            RectF::new(rect.x, y, rect.width, 1.0),
            border_color,
            LAYER_CONTENT + 1,
            None,
        );

        // ── Bid rows (best at top, worst at bottom) ──
        let mut bid_cum = 0.0;
        for display_i in 0..bid_count {
            let level = &state.bids.levels[display_i];
            bid_cum += level.quantity;

            let bar_frac = (bid_cum / max_cum).min(1.0) as f32;
            let bar_w = rect.width * bar_frac;
            let alpha = 0.15 + 0.40 * bar_frac;
            let bar_color = state.config.bid_color.with_alpha(alpha);
            cx.scene.push_rect(
                RectF::new(rect.x + rect.width - bar_w, y, bar_w, row_h),
                bar_color,
                LAYER_CONTENT + 1,
                None,
            );

            let text_y = y + (row_h - (metrics.ascent + metrics.descent)) / 2.0;
            let new_t = find_flash(&state.new_flashes, level.price, BookSideKind::Bid);
            let qty_t = find_flash(&state.qty_flashes, level.price, BookSideKind::Bid);

            let bid_text = state.config.bid_color;
            let price_c = if new_t > 0.0 {
                bid_text.lerp(Color::WHITE, new_t)
            } else {
                bid_text
            };
            let amount_c = if qty_t > 0.0 {
                text_color.lerp(Color::WHITE, qty_t)
            } else {
                text_color
            };

            // Price (left-aligned)
            let run = cx
                .text_engine
                .shape(&format_price(&state.config, level.price), font_size);
            cx.text_engine
                .draw(&run, col_price_left, text_y, price_c, cx.scene);

            // Amount (right-aligned)
            let amount_text = format_qty(&state.config, level.quantity);
            let (aw, _) = cx.text_engine.measure(&amount_text, font_size);
            let run = cx.text_engine.shape(&amount_text, font_size);
            cx.text_engine
                .draw(&run, col_amount_right - aw, text_y, amount_c, cx.scene);

            // Total (right-aligned)
            let total_text = format_total(&state.config, bid_cum);
            let (tw, _) = cx.text_engine.measure(&total_text, font_size);
            let run = cx.text_engine.shape(&total_text, font_size);
            cx.text_engine
                .draw(&run, col_total_right - tw, text_y, text_color, cx.scene);

            let row_idx = ask_count + 1 + display_i;
            if state.hovered_row == Some(row_idx) {
                cx.scene.push_rect(
                    RectF::new(rect.x, y, rect.width, row_h),
                    Color::WHITE.with_alpha(0.10),
                    LAYER_CONTENT + 4,
                    None,
                );
            }

            y += row_h;
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        match event {
            Event::Pointer(pe) => {
                let mut state = self.state.borrow_mut();
                let row_h = state.row_h;
                if row_h <= 0.0 {
                    return false;
                }

                let (_, ly) = pe.local_pos;
                let ask_count = state.asks.levels.len();
                let spread_h = state.spread_h;

                let ask_rows_h = ask_count as f32 * row_h;
                let row_idx = if ly < 0.0 {
                    None
                } else if ly < ask_rows_h {
                    Some((ly / row_h).floor() as usize)
                } else if ly < ask_rows_h + spread_h {
                    None // spread
                } else {
                    let bid_y = ly - ask_rows_h - spread_h;
                    let bid_i = (bid_y / row_h).floor() as usize;
                    if bid_i < state.bids.levels.len() {
                        Some(ask_count + 1 + bid_i)
                    } else {
                        None
                    }
                };

                // Helper: extract level info by row index (copies values to avoid borrow conflict)
                let level_info = row_idx.and_then(|idx| {
                    if idx < ask_count {
                        let ask_idx = ask_count - 1 - idx;
                        let l = &state.asks.levels[ask_idx];
                        Some((l.price, BookSideKind::Ask, l.quantity, l.classification))
                    } else if idx > ask_count {
                        let bid_idx = idx - ask_count - 1;
                        state
                            .bids
                            .levels
                            .get(bid_idx)
                            .map(|l| (l.price, BookSideKind::Bid, l.quantity, l.classification))
                    } else {
                        None
                    }
                });

                match pe.kind {
                    PointerEventKind::Move => {
                        let old = state.hovered_row;
                        state.hovered_row = row_idx;
                        if old != state.hovered_row {
                            if let Some((price, side, qty, _)) = level_info {
                                state.pending_events.push(OrderBookEvent::LevelHoverEnter {
                                    price,
                                    side,
                                    quantity: qty,
                                });
                            } else if old.is_some() {
                                state.pending_events.push(OrderBookEvent::LevelHoverLeave);
                            }
                        }
                        old != state.hovered_row
                    }
                    PointerEventKind::Down => {
                        if let Some((price, side, qty, classification)) = level_info {
                            state.pending_events.push(OrderBookEvent::LevelClicked {
                                price,
                                side,
                                quantity: qty,
                                classification,
                            });
                        }
                        true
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

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "OrderBookBody"
    }
}

impl WidgetDowncast for OrderBookBody {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}
