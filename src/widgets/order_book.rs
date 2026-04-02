// RFC-HAL-303: OrderBook Widget — Projection-Only Tabular Ladder
//
// Renders pre-classified BookSide data as a tabular bid/ask ladder.
// Consumer's book engine owns state; this widget renders snapshots.
//
// INV-303-0: Projection-only. No book state ownership.

use crate::core::event::{Event, EventPhase};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::order_book::{BookLevel, BookSide};
use crate::utils::id::WidgetInternalId;
use std::sync::Arc;

/// Price direction for the spread indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceDirection {
    Up,
    Down,
    Unchanged,
}

/// Configuration for the order book display.
#[derive(Clone)]
pub struct OrderBookConfig {
    /// Format a price value. Default: "{:.2}".
    pub price_formatter: Option<Arc<dyn Fn(f64) -> String + Send + Sync>>,
    /// Format a quantity value. Default: "{:.5}".
    pub quantity_formatter: Option<Arc<dyn Fn(f64) -> String + Send + Sync>>,
    /// Format a total (cumulative) value. Default: same as quantity.
    pub total_formatter: Option<Arc<dyn Fn(f64) -> String + Send + Sync>>,
    /// Maximum visible levels per side. Default: 25.
    pub max_visible_per_side: usize,
    /// Ask row background color. Default: red at low alpha.
    pub ask_color: [f32; 4],
    /// Bid row background color. Default: green at low alpha.
    pub bid_color: [f32; 4],
}

impl Default for OrderBookConfig {
    fn default() -> Self {
        Self {
            price_formatter: None,
            quantity_formatter: None,
            total_formatter: None,
            max_visible_per_side: 25,
            ask_color: [0.8, 0.2, 0.2, 0.25],
            bid_color: [0.2, 0.7, 0.3, 0.25],
        }
    }
}

/// RFC-HAL-303: Tabular order book ladder widget.
///
/// INV-303-0: Projection-only. Does not own book state.
pub struct OrderBook {
    id: WidgetInternalId,
    /// Ask levels (sorted ascending — best ask first).
    asks: BookSide,
    /// Bid levels (sorted descending — best bid first).
    bids: BookSide,
    /// Last trade price for spread indicator.
    last_price: f64,
    /// Last trade direction.
    last_direction: PriceDirection,
    /// Display configuration.
    config: OrderBookConfig,
    /// Widget title (e.g., "Order Book").
    title: Option<String>,
    /// Cached layout rect.
    layout_rect: RectF,
}

impl OrderBook {
    pub fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            asks: BookSide::new(),
            bids: BookSide::new(),
            last_price: 0.0,
            last_direction: PriceDirection::Unchanged,
            config: OrderBookConfig::default(),
            title: None,
            layout_rect: RectF::zero(),
        }
    }

    pub fn with_config(mut self, config: OrderBookConfig) -> Self {
        self.config = config;
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Set ask levels (consumer provides sorted ascending, best first).
    pub fn set_asks(&mut self, asks: BookSide) {
        self.asks = asks;
    }

    /// Set bid levels (consumer provides sorted descending, best first).
    pub fn set_bids(&mut self, bids: BookSide) {
        self.bids = bids;
    }

    /// Set both sides atomically.
    pub fn set_book(&mut self, bids: BookSide, asks: BookSide) {
        self.bids = bids;
        self.asks = asks;
    }

    /// Set the last trade price and direction for spread indicator.
    pub fn set_last_price(&mut self, price: f64, direction: PriceDirection) {
        self.last_price = price;
        self.last_direction = direction;
    }

    pub fn with_asks(mut self, asks: BookSide) -> Self {
        self.asks = asks;
        self
    }

    pub fn with_bids(mut self, bids: BookSide) -> Self {
        self.bids = bids;
        self
    }

    pub fn with_last_price(mut self, price: f64, direction: PriceDirection) -> Self {
        self.last_price = price;
        self.last_direction = direction;
        self
    }

    fn format_price(&self, price: f64) -> String {
        if let Some(ref fmt) = self.config.price_formatter {
            fmt(price)
        } else {
            format!("{:.2}", price)
        }
    }

    fn format_quantity(&self, qty: f64) -> String {
        if let Some(ref fmt) = self.config.quantity_formatter {
            fmt(qty)
        } else {
            format!("{:.5}", qty)
        }
    }

    fn format_total(&self, total: f64) -> String {
        if let Some(ref fmt) = self.config.total_formatter {
            fmt(total)
        } else if let Some(ref fmt) = self.config.quantity_formatter {
            fmt(total)
        } else if total >= 1000.0 {
            format!("{:.2}K", total / 1000.0)
        } else {
            format!("{:.2}", total)
        }
    }
}

impl Widget for OrderBook {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let width = constraints.max_width;
        let height = constraints.max_height;
        self.layout_rect = RectF::new(0.0, 0.0, width, height);
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let font_size = cx.theme.typography.font_size;
        let metrics = cx.text_engine.font_metrics(font_size);
        // INV-303-GEOM: row height derived from font metrics + padding
        let row_h = (metrics.ascent + metrics.descent + 8.0).ceil();
        let padding_x = 6.0;

        let text_color = cx.theme.colors.typography.primary;
        let dim_color = cx.theme.colors.typography.secondary;
        let bg_color = cx.theme.colors.surfaces.content;
        let border_color = cx.theme.colors.borders.default;

        // Background
        cx.scene.push_rect(rect, bg_color, LAYER_CONTENT, None);

        let mut y = rect.y;
        let col_price_x = rect.x + padding_x;
        let col_amount_x = rect.x + rect.width * 0.35;
        let col_total_x = rect.x + rect.width * 0.65;

        // ── Title ──
        if let Some(ref title) = self.title {
            let run = cx.text_engine.shape(title, font_size);
            cx.text_engine
                .draw(&run, col_price_x, y + 4.0, text_color, cx.scene);
            y += row_h + 2.0;
        }

        // ── Column headers (uppercase, smaller, dimmer) ──
        let header_font = font_size * 0.85;
        let header_color = cx.theme.colors.typography.muted;
        for (label, x) in [
            ("PRICE", col_price_x),
            ("AMOUNT", col_amount_x),
            ("TOTAL", col_total_x),
        ] {
            let run = cx.text_engine.shape(label, header_font);
            cx.text_engine
                .draw(&run, x, y + 2.0, header_color, cx.scene);
        }
        y += row_h;

        // Separator line
        cx.scene.push_rect(
            RectF::new(rect.x, y, rect.width, 1.0),
            border_color,
            LAYER_CONTENT + 1,
            None,
        );
        y += 1.0;

        // ── Ask rows (reversed: worst ask at top, best ask at bottom) ──
        let ask_count = self.asks.levels.len().min(self.config.max_visible_per_side);
        let ask_display: Vec<&BookLevel> = self.asks.levels[..ask_count].iter().rev().collect();

        // Cumulative totals from best ask upward
        let ask_totals: Vec<f64> = {
            let mut t = Vec::with_capacity(ask_display.len());
            let mut c = 0.0;
            for level in ask_display.iter().rev() {
                c += level.quantity;
                t.push(c);
            }
            t.reverse();
            t
        };

        // Max cumulative for bar scaling
        let max_ask_cum = ask_totals.first().copied().unwrap_or(0.001);
        let bid_count = self.bids.levels.len().min(self.config.max_visible_per_side);
        let max_bid_cum: f64 = self.bids.levels[..bid_count].iter().map(|l| l.quantity).sum();
        let max_cum = max_ask_cum.max(max_bid_cum).max(0.001);

        for (i, level) in ask_display.iter().enumerate() {
            if y + row_h > rect.y + rect.height {
                break;
            }

            // Bar scaled by cumulative total
            let cum = ask_totals.get(i).copied().unwrap_or(0.0);
            let bar_fraction = (cum / max_cum).min(1.0) as f32;
            let bar_width = rect.width * bar_fraction;
            let bar_rect = RectF::new(rect.x + rect.width - bar_width, y, bar_width, row_h);
            // Intensity ramps from 0.08 (near spread) to 0.35 (far)
            let base_alpha = 0.08 + 0.27 * bar_fraction;
            let ask_bar = Color::from_linear(
                self.config.ask_color[0],
                self.config.ask_color[1],
                self.config.ask_color[2],
                base_alpha,
            );
            cx.scene
                .push_rect(bar_rect, ask_bar, LAYER_CONTENT + 1, None);

            // Text — price (red), amount, total
            let text_y = y + (row_h - (metrics.ascent + metrics.descent)) / 2.0;

            let price_text = self.format_price(level.price);
            let ask_text_color = Color::from_linear(0.95, 0.35, 0.35, 1.0);
            let run = cx.text_engine.shape(&price_text, font_size);
            cx.text_engine
                .draw(&run, col_price_x, text_y, ask_text_color, cx.scene);

            let amount_text = self.format_quantity(level.quantity);
            let run = cx.text_engine.shape(&amount_text, font_size);
            cx.text_engine
                .draw(&run, col_amount_x, text_y, text_color, cx.scene);

            let total_text = self.format_total(cum);
            let run = cx.text_engine.shape(&total_text, font_size);
            cx.text_engine
                .draw(&run, col_total_x, text_y, text_color, cx.scene);

            y += row_h;
        }

        // ── Spread indicator ──
        if y + row_h * 1.5 <= rect.y + rect.height {
            let spread_h = row_h * 1.5;

            // Horizontal line above spread
            cx.scene.push_rect(
                RectF::new(rect.x, y, rect.width, 1.0),
                border_color,
                LAYER_CONTENT + 1,
                None,
            );

            let spread_bg = Color::from_linear(0.15, 0.15, 0.2, 0.8);
            cx.scene.push_rect(
                RectF::new(rect.x, y, rect.width, spread_h),
                spread_bg,
                LAYER_CONTENT + 1,
                None,
            );

            let arrow = match self.last_direction {
                PriceDirection::Up => "\u{2191}",   // ↑
                PriceDirection::Down => "\u{2193}", // ↓
                PriceDirection::Unchanged => "",
            };
            let spread_color = match self.last_direction {
                PriceDirection::Up => Color::from_linear(0.3, 0.9, 0.3, 1.0),
                PriceDirection::Down => Color::from_linear(0.9, 0.3, 0.3, 1.0),
                PriceDirection::Unchanged => text_color,
            };

            let spread_text = format!("{}{}", self.format_price(self.last_price), arrow);
            let spread_font = font_size * 1.5;
            let (tw, _) = cx.text_engine.measure(&spread_text, spread_font);
            let run = cx.text_engine.shape(&spread_text, spread_font);
            let text_x = rect.x + (rect.width - tw) / 2.0;
            let text_y = y + (spread_h - spread_font) / 2.0;
            cx.text_engine
                .draw(&run, text_x, text_y, spread_color, cx.scene);

            y += spread_h;

            // Horizontal line below spread
            cx.scene.push_rect(
                RectF::new(rect.x, y, rect.width, 1.0),
                border_color,
                LAYER_CONTENT + 1,
                None,
            );
        }

        // ── Bid rows (best bid at top, worst at bottom) ──
        let mut bid_cum = 0.0;
        for level in self.bids.levels[..bid_count].iter() {
            if y + row_h > rect.y + rect.height {
                break;
            }

            bid_cum += level.quantity;

            // Bar scaled by cumulative total
            let bar_fraction = (bid_cum / max_cum).min(1.0) as f32;
            let bar_width = rect.width * bar_fraction;
            let bar_rect = RectF::new(rect.x + rect.width - bar_width, y, bar_width, row_h);
            // Intensity ramps from 0.08 (near spread) to 0.35 (far)
            let base_alpha = 0.08 + 0.27 * bar_fraction;
            let bid_bar = Color::from_linear(
                self.config.bid_color[0],
                self.config.bid_color[1],
                self.config.bid_color[2],
                base_alpha,
            );
            cx.scene
                .push_rect(bar_rect, bid_bar, LAYER_CONTENT + 1, None);

            // Text — price (green), amount, total
            let text_y = y + (row_h - (metrics.ascent + metrics.descent)) / 2.0;

            let price_text = self.format_price(level.price);
            let bid_text_color = Color::from_linear(0.2, 0.85, 0.4, 1.0);
            let run = cx.text_engine.shape(&price_text, font_size);
            cx.text_engine
                .draw(&run, col_price_x, text_y, bid_text_color, cx.scene);

            let amount_text = self.format_quantity(level.quantity);
            let run = cx.text_engine.shape(&amount_text, font_size);
            cx.text_engine
                .draw(&run, col_amount_x, text_y, text_color, cx.scene);

            let total_text = self.format_total(bid_cum);
            let run = cx.text_engine.shape(&total_text, font_size);
            cx.text_engine
                .draw(&run, col_total_x, text_y, text_color, cx.scene);

            y += row_h;
        }

        // ── Buy/sell ratio bar ──
        // INV-303-GEOM: ratio bar height is a fixed 16px visual element
        let remaining = rect.y + rect.height - y;
        if remaining >= 16.0 {
            let ratio_h = 16.0;
            let ratio_y = rect.y + rect.height - ratio_h;

            let total_bid_qty: f64 = self.bids.levels.iter().map(|l| l.quantity).sum();
            let total_ask_qty: f64 = self.asks.levels.iter().map(|l| l.quantity).sum();
            let total = total_bid_qty + total_ask_qty;

            if total > 0.0 {
                let bid_frac = (total_bid_qty / total) as f32;

                // Bid portion (green)
                let bid_bar_w = rect.width * bid_frac;
                cx.scene.push_rect(
                    RectF::new(rect.x, ratio_y, bid_bar_w, ratio_h),
                    Color::from_linear(0.2, 0.6, 0.3, 0.7),
                    LAYER_CONTENT + 2,
                    None,
                );
                // Ask portion (red)
                cx.scene.push_rect(
                    RectF::new(rect.x + bid_bar_w, ratio_y, rect.width - bid_bar_w, ratio_h),
                    Color::from_linear(0.7, 0.2, 0.2, 0.7),
                    LAYER_CONTENT + 2,
                    None,
                );

                // Labels
                let small_font = font_size * 0.85;
                let bid_label = format!("B {:.1}%", bid_frac * 100.0);
                let ask_label = format!("{:.1}% S", (1.0 - bid_frac) * 100.0);

                let run = cx.text_engine.shape(&bid_label, small_font);
                cx.text_engine
                    .draw(&run, rect.x + 4.0, ratio_y + 2.0, text_color, cx.scene);

                let (aw, _) = cx.text_engine.measure(&ask_label, small_font);
                let run = cx.text_engine.shape(&ask_label, small_font);
                cx.text_engine.draw(
                    &run,
                    rect.x + rect.width - aw - 4.0,
                    ratio_y + 2.0,
                    text_color,
                    cx.scene,
                );
            }
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false // Phase 2: interaction
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "OrderBook"
    }
}

impl WidgetDowncast for OrderBook {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Default for OrderBook {
    fn default() -> Self {
        Self::new()
    }
}
