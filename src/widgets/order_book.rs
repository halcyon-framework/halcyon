// RFC-HAL-303: OrderBook Widget — Projection-Only Tabular Ladder
//
// Renders pre-classified BookSide data as a tabular bid/ask ladder.
// Consumer's book engine owns state; this widget renders snapshots.
//
// INV-303-0: Projection-only. No book state ownership.

use crate::core::event::{Event, EventPhase, KeyCode, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{Color, LAYER_CONTENT};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::order_book::{BookLevel, BookSide, BookSideKind, LevelClassification};
use crate::utils::id::WidgetInternalId;
use crossbeam_channel::Receiver;
use std::sync::Arc;

/// Price direction for the spread indicator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceDirection {
    Up,
    Down,
    Unchanged,
}

/// Events emitted by the order book widget.
#[derive(Debug, Clone)]
pub enum OrderBookEvent {
    LevelClicked {
        price: f64,
        side: BookSideKind,
        quantity: f64,
        classification: LevelClassification,
    },
    LevelHoverEnter {
        price: f64,
        side: BookSideKind,
        quantity: f64,
    },
    LevelHoverLeave,
}

/// Data update for the order book widget (sent via channel).
pub enum OrderBookUpdate {
    Bids(BookSide),
    Asks(BookSide),
    Snapshot {
        bids: BookSide,
        asks: BookSide,
    },
    LastPrice {
        price: f64,
        direction: PriceDirection,
    },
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

    /// New level flash ages: (price, side, age).
    /// age starts at 1.0, decays toward 0.0. Removed when <= 0.
    new_flashes: Vec<(f64, BookSideKind, f32)>,
    /// Consumed level ghosts: (price, side, quantity, age).
    /// age starts at 1.0, decays toward 0.0. Removed when <= 0.
    ghosts: Vec<(f64, BookSideKind, f64, f32)>,
    /// Quantity change flashes: (price, side, age).
    qty_flashes: Vec<(f64, BookSideKind, f32)>,
    /// Sweep brackets: (start_price, end_price, side, age).
    /// Connects adjacent consumed levels. Fades with ghosts.
    sweeps: Vec<(f64, f64, BookSideKind, f32)>,

    /// Index of currently hovered row (0-based from first ask row).
    hovered_row: Option<usize>,
    /// Cached row height (set in layout, used in handle_event).
    cached_row_h: f32,
    /// Cached Y offset where data rows start (after headers).
    cached_rows_start_y: f32,

    /// Scroll offset in rows (float for smooth scroll).
    /// 0.0 = centered on spread. Positive = scrolled toward asks.
    /// Negative = scrolled toward bids.
    scroll_offset: f32,
    /// True when user has manually scrolled (disables auto-center).
    manual_scroll: bool,

    /// Pending events for consumer to drain.
    pending_events: Vec<OrderBookEvent>,
    /// Data update channel receiver.
    update_rx: Option<Receiver<OrderBookUpdate>>,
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
            new_flashes: Vec::new(),
            ghosts: Vec::new(),
            qty_flashes: Vec::new(),
            sweeps: Vec::new(),
            hovered_row: None,
            cached_row_h: 0.0,
            cached_rows_start_y: 0.0,
            scroll_offset: 0.0,
            manual_scroll: false,
            pending_events: Vec::new(),
            update_rx: None,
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
        let old: Vec<(f64, f64)> = self
            .asks
            .levels
            .iter()
            .map(|l| (l.price, l.quantity))
            .collect();
        self.detect_changes(BookSideKind::Ask, &old, &asks.levels);
        self.asks = asks;
    }

    /// Set bid levels (consumer provides sorted descending, best first).
    pub fn set_bids(&mut self, bids: BookSide) {
        let old: Vec<(f64, f64)> = self
            .bids
            .levels
            .iter()
            .map(|l| (l.price, l.quantity))
            .collect();
        self.detect_changes(BookSideKind::Bid, &old, &bids.levels);
        self.bids = bids;
    }

    /// Set both sides atomically.
    pub fn set_book(&mut self, bids: BookSide, asks: BookSide) {
        let old_bids: Vec<(f64, f64)> = self
            .bids
            .levels
            .iter()
            .map(|l| (l.price, l.quantity))
            .collect();
        let old_asks: Vec<(f64, f64)> = self
            .asks
            .levels
            .iter()
            .map(|l| (l.price, l.quantity))
            .collect();
        self.detect_changes(BookSideKind::Bid, &old_bids, &bids.levels);
        self.detect_changes(BookSideKind::Ask, &old_asks, &asks.levels);
        self.bids = bids;
        self.asks = asks;
    }

    fn detect_changes(&mut self, side: BookSideKind, old: &[(f64, f64)], new: &[BookLevel]) {
        let new_set: Vec<(f64, f64)> = new.iter().map(|l| (l.price, l.quantity)).collect();

        // ── Consumed: in old, not in new ──
        let mut consumed_prices = Vec::new();
        for &(price, qty) in old {
            if !new_set.iter().any(|&(p, _)| (p - price).abs() < 1e-12) {
                if !self
                    .ghosts
                    .iter()
                    .any(|(p, s, _, _)| (p - price).abs() < 1e-12 && *s == side)
                {
                    self.ghosts.push((price, side, qty, 1.0));
                }
                consumed_prices.push(price);
            }
        }

        if consumed_prices.len() >= 2 {
            let min_p = consumed_prices
                .iter()
                .cloned()
                .fold(f64::INFINITY, f64::min);
            let max_p = consumed_prices
                .iter()
                .cloned()
                .fold(f64::NEG_INFINITY, f64::max);
            self.sweeps.push((min_p, max_p, side, 1.0));
        }

        // ── New: in new, not in old ──
        for &(price, _) in &new_set {
            if !old.iter().any(|&(p, _)| (p - price).abs() < 1e-12) {
                if !self
                    .new_flashes
                    .iter()
                    .any(|(p, s, _)| (p - price).abs() < 1e-12 && *s == side)
                {
                    self.new_flashes.push((price, side, 1.0));
                }
            }
        }

        // ── Quantity changes: threshold + dedup + bulk guard ──
        let mut qty_changes = Vec::new();
        let mut total_matched = 0usize;
        for &(price, new_qty) in &new_set {
            if let Some(&(_, old_qty)) = old.iter().find(|&&(p, _)| (p - price).abs() < 1e-12) {
                total_matched += 1;
                let rel = if old_qty.abs() > 1e-15 {
                    ((new_qty - old_qty) / old_qty).abs()
                } else {
                    0.0
                };
                if rel > 0.05 || (new_qty - old_qty).abs() > 0.01 {
                    qty_changes.push(price);
                }
            }
        }

        // Bulk guard: >30% of matched levels changed = snapshot, skip qty flashes
        let is_bulk = total_matched > 0 && qty_changes.len() > total_matched * 3 / 10;
        if !is_bulk {
            for price in qty_changes {
                if let Some(existing) = self
                    .qty_flashes
                    .iter_mut()
                    .find(|(p, s, _)| (p - price).abs() < 1e-12 && *s == side)
                {
                    existing.2 = 1.0;
                } else {
                    self.qty_flashes.push((price, side, 1.0));
                }
            }
        }
    }

    /// Mark a sweep event across the given price range.
    /// Consumer calls this when a transaction consumed multiple levels.
    pub fn mark_sweep(&mut self, min_price: f64, max_price: f64, side: BookSideKind) {
        self.sweeps.push((min_price, max_price, side, 1.0));
    }

    /// Create an update channel for feeding data from a background thread.
    pub fn with_update_channel(mut self) -> (Self, crossbeam_channel::Sender<OrderBookUpdate>) {
        let (tx, rx) = crossbeam_channel::unbounded();
        self.update_rx = Some(rx);
        (self, tx)
    }

    /// Drain pending events (consumer calls this each frame).
    pub fn take_events(&mut self) -> Vec<OrderBookEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Map a visible row index to the (price, side, quantity, classification).
    /// row_index is 0-based from the first visible row in the viewport.
    fn row_to_level(
        &self,
        row_index: usize,
    ) -> Option<(f64, BookSideKind, f64, LevelClassification)> {
        let ask_count = self.asks.levels.len().min(self.config.max_visible_per_side);
        let bid_count = self.bids.levels.len().min(self.config.max_visible_per_side);
        let spread_row = ask_count;
        let total_rows = ask_count + 1 + bid_count;

        // Recompute vis_start (same logic as paint)
        let row_h = self.cached_row_h;
        if row_h <= 0.0 {
            return None;
        }
        let spread_h = row_h * 1.5;
        let ratio_h = 16.0_f32;
        let data_area = self.layout_rect.height - self.cached_rows_start_y - ratio_h;
        let viewport_rows = ((data_area - spread_h) / row_h).floor().max(2.0) as usize;
        let half = viewport_rows / 2;
        let center_row = spread_row as isize + self.scroll_offset.round() as isize;
        let vis_start = (center_row - half as isize).max(0) as usize;

        let logical_row = vis_start + row_index;
        if logical_row >= total_rows {
            return None;
        }

        if logical_row < ask_count {
            let ask_idx = ask_count - 1 - logical_row;
            let level = &self.asks.levels[ask_idx];
            Some((
                level.price,
                BookSideKind::Ask,
                level.quantity,
                level.classification,
            ))
        } else if logical_row == spread_row {
            None // spread row
        } else {
            let bid_idx = logical_row - ask_count - 1;
            if bid_idx < bid_count {
                let level = &self.bids.levels[bid_idx];
                Some((
                    level.price,
                    BookSideKind::Bid,
                    level.quantity,
                    level.classification,
                ))
            } else {
                None
            }
        }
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
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let width = constraints.max_width;
        let height = constraints.max_height;
        self.layout_rect = RectF::new(0.0, 0.0, width, height);

        // Cache row geometry for handle_event (EventContext lacks theme/text_engine)
        let font_size = cx.theme.typography.font_size;
        let metrics = cx.text_engine.font_metrics(font_size);
        let row_h = (metrics.ascent + metrics.descent + 8.0).ceil();
        self.cached_row_h = row_h;
        let mut header_h: f32 = 0.0;
        if self.title.is_some() {
            header_h += row_h + 2.0;
        }
        header_h += row_h; // column headers
        header_h += 1.0; // separator
        self.cached_rows_start_y = header_h;

        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let font_size = cx.theme.typography.font_size;
        let metrics = cx.text_engine.font_metrics(font_size);
        // INV-303-GEOM: row height derived from font metrics + padding
        let row_h = (metrics.ascent + metrics.descent + 8.0).ceil();
        let padding_x = 6.0;

        let text_color = cx.theme.colors.typography.primary;
        let _dim_color = cx.theme.colors.typography.secondary;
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

        // ── Unified logical-row scroll model ──
        let ask_count = self.asks.levels.len().min(self.config.max_visible_per_side);
        let bid_count = self.bids.levels.len().min(self.config.max_visible_per_side);
        let spread_row = ask_count; // spread is after all asks
        let total_rows = ask_count + 1 + bid_count;

        // Viewport: how many data rows fit (excluding header + ratio bar)
        let spread_h = row_h * 1.5;
        let ratio_h = 16.0_f32;
        let data_area = rect.height - (y - rect.y) - ratio_h;
        let viewport_rows = ((data_area - spread_h) / row_h).floor().max(2.0) as usize;

        // Center on spread; scroll_offset shifts the center
        let half = viewport_rows / 2;
        let center_row = spread_row as isize + self.scroll_offset.round() as isize;
        let vis_start = (center_row - half as isize).max(0) as usize;
        let vis_end = (vis_start + viewport_rows).min(total_rows);

        // Max cumulative for bar scaling (full data)
        let max_ask_cum: f64 = self.asks.levels[..ask_count]
            .iter()
            .map(|l| l.quantity)
            .sum::<f64>()
            .max(0.001);
        let max_bid_cum: f64 = self.bids.levels[..bid_count]
            .iter()
            .map(|l| l.quantity)
            .sum::<f64>()
            .max(0.001);
        let max_cum = max_ask_cum.max(max_bid_cum);

        // Pre-compute ask cumulative totals (index 0 = best ask, reversed for display)
        let mut ask_cum_from_best: Vec<f64> = Vec::with_capacity(ask_count);
        {
            let mut c = 0.0;
            for level in &self.asks.levels[..ask_count] {
                c += level.quantity;
                ask_cum_from_best.push(c);
            }
        }

        let mut paint_y = y;
        let mut row_index: usize = 0;
        let data_start_y = y;

        for logical_row in vis_start..vis_end {
            if logical_row < ask_count {
                // Ask row: logical_row 0 = worst ask = asks[ask_count-1]
                let ask_idx = ask_count - 1 - logical_row;
                let level = &self.asks.levels[ask_idx];
                let cum = ask_cum_from_best.get(ask_idx).copied().unwrap_or(0.0);

                if paint_y + row_h > rect.y + rect.height - ratio_h {
                    break;
                }

                // Bar
                let bar_fraction = (cum / max_cum).min(1.0) as f32;
                let bar_width = rect.width * bar_fraction;
                let base_alpha = 0.15 + 0.40 * bar_fraction;
                let ask_bar = Color::from_linear(
                    self.config.ask_color[0],
                    self.config.ask_color[1],
                    self.config.ask_color[2],
                    base_alpha,
                );
                cx.scene.push_rect(
                    RectF::new(rect.x + rect.width - bar_width, paint_y, bar_width, row_h),
                    ask_bar,
                    LAYER_CONTENT + 1,
                    None,
                );

                // Flash state for text-color flashing
                let new_flash_t = self
                    .new_flashes
                    .iter()
                    .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Ask)
                    .map(|(_, _, age)| *age)
                    .unwrap_or(0.0);
                let qty_flash_t = self
                    .qty_flashes
                    .iter()
                    .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Ask)
                    .map(|(_, _, age)| *age)
                    .unwrap_or(0.0);

                // Text
                let text_y = paint_y + (row_h - (metrics.ascent + metrics.descent)) / 2.0;
                let side_color = Color::from_linear(0.95, 0.35, 0.35, 1.0);
                let price_color = if new_flash_t > 0.0 {
                    let t = new_flash_t;
                    Color::from_linear(
                        1.0 * t + side_color.r * (1.0 - t),
                        1.0 * t + side_color.g * (1.0 - t),
                        1.0 * t + side_color.b * (1.0 - t),
                        1.0,
                    )
                } else {
                    side_color
                };
                let run = cx
                    .text_engine
                    .shape(&self.format_price(level.price), font_size);
                cx.text_engine
                    .draw(&run, col_price_x, text_y, price_color, cx.scene);

                let amount_color = if qty_flash_t > 0.0 {
                    let t = qty_flash_t;
                    Color::from_linear(
                        1.0 * t + text_color.r * (1.0 - t),
                        1.0 * t + text_color.g * (1.0 - t),
                        1.0 * t + text_color.b * (1.0 - t),
                        1.0,
                    )
                } else {
                    text_color
                };
                let run = cx
                    .text_engine
                    .shape(&self.format_quantity(level.quantity), font_size);
                cx.text_engine
                    .draw(&run, col_amount_x, text_y, amount_color, cx.scene);

                let run = cx.text_engine.shape(&self.format_total(cum), font_size);
                cx.text_engine
                    .draw(&run, col_total_x, text_y, text_color, cx.scene);

                // Hover
                if self.hovered_row == Some(row_index) {
                    cx.scene.push_rect(
                        RectF::new(rect.x, paint_y, rect.width, row_h),
                        Color::from_linear(1.0, 1.0, 1.0, 0.06),
                        LAYER_CONTENT + 4,
                        None,
                    );
                }

                row_index += 1;
                paint_y += row_h;
            } else if logical_row == ask_count {
                // ── Spread indicator ──
                if paint_y + spread_h > rect.y + rect.height - ratio_h {
                    break;
                }

                cx.scene.push_rect(
                    RectF::new(rect.x, paint_y, rect.width, 1.0),
                    border_color,
                    LAYER_CONTENT + 1,
                    None,
                );
                let spread_bg = Color::from_linear(0.15, 0.15, 0.2, 0.8);
                cx.scene.push_rect(
                    RectF::new(rect.x, paint_y, rect.width, spread_h),
                    spread_bg,
                    LAYER_CONTENT + 1,
                    None,
                );

                let arrow = match self.last_direction {
                    PriceDirection::Up => "\u{2191}",
                    PriceDirection::Down => "\u{2193}",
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
                cx.text_engine.draw(
                    &run,
                    rect.x + (rect.width - tw) / 2.0,
                    paint_y + (spread_h - spread_font) / 2.0,
                    spread_color,
                    cx.scene,
                );

                paint_y += spread_h;
                cx.scene.push_rect(
                    RectF::new(rect.x, paint_y, rect.width, 1.0),
                    border_color,
                    LAYER_CONTENT + 1,
                    None,
                );

                row_index += 1; // spread occupies one row_index slot
            } else {
                // Bid row
                let bid_idx = logical_row - ask_count - 1;
                if bid_idx >= bid_count {
                    break;
                }
                let level = &self.bids.levels[bid_idx];

                if paint_y + row_h > rect.y + rect.height - ratio_h {
                    break;
                }

                // Cumulative from best bid
                let bid_cum: f64 = self.bids.levels[..=bid_idx]
                    .iter()
                    .map(|l| l.quantity)
                    .sum();

                // Bar
                let bar_fraction = (bid_cum / max_cum).min(1.0) as f32;
                let bar_width = rect.width * bar_fraction;
                let base_alpha = 0.15 + 0.40 * bar_fraction;
                let bid_bar = Color::from_linear(
                    self.config.bid_color[0],
                    self.config.bid_color[1],
                    self.config.bid_color[2],
                    base_alpha,
                );
                cx.scene.push_rect(
                    RectF::new(rect.x + rect.width - bar_width, paint_y, bar_width, row_h),
                    bid_bar,
                    LAYER_CONTENT + 1,
                    None,
                );

                // Flash state for text-color flashing
                let new_flash_t = self
                    .new_flashes
                    .iter()
                    .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Bid)
                    .map(|(_, _, age)| *age)
                    .unwrap_or(0.0);
                let qty_flash_t = self
                    .qty_flashes
                    .iter()
                    .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Bid)
                    .map(|(_, _, age)| *age)
                    .unwrap_or(0.0);

                // Text
                let text_y = paint_y + (row_h - (metrics.ascent + metrics.descent)) / 2.0;
                let side_color = Color::from_linear(0.2, 0.85, 0.4, 1.0);
                let price_color = if new_flash_t > 0.0 {
                    let t = new_flash_t;
                    Color::from_linear(
                        1.0 * t + side_color.r * (1.0 - t),
                        1.0 * t + side_color.g * (1.0 - t),
                        1.0 * t + side_color.b * (1.0 - t),
                        1.0,
                    )
                } else {
                    side_color
                };
                let run = cx
                    .text_engine
                    .shape(&self.format_price(level.price), font_size);
                cx.text_engine
                    .draw(&run, col_price_x, text_y, price_color, cx.scene);

                let amount_color = if qty_flash_t > 0.0 {
                    let t = qty_flash_t;
                    Color::from_linear(
                        1.0 * t + text_color.r * (1.0 - t),
                        1.0 * t + text_color.g * (1.0 - t),
                        1.0 * t + text_color.b * (1.0 - t),
                        1.0,
                    )
                } else {
                    text_color
                };
                let run = cx
                    .text_engine
                    .shape(&self.format_quantity(level.quantity), font_size);
                cx.text_engine
                    .draw(&run, col_amount_x, text_y, amount_color, cx.scene);

                let run = cx.text_engine.shape(&self.format_total(bid_cum), font_size);
                cx.text_engine
                    .draw(&run, col_total_x, text_y, text_color, cx.scene);

                // Hover
                if self.hovered_row == Some(row_index) {
                    cx.scene.push_rect(
                        RectF::new(rect.x, paint_y, rect.width, row_h),
                        Color::from_linear(1.0, 1.0, 1.0, 0.06),
                        LAYER_CONTENT + 4,
                        None,
                    );
                }

                row_index += 1;
                paint_y += row_h;
            }
        }

        let _ = data_start_y; // used by row_to_level via cached fields

        // ── Buy/sell ratio bar ──
        // INV-303-GEOM: ratio bar height is a fixed 16px visual element
        {
            let ratio_y = rect.y + rect.height - ratio_h;
            let total_bid_qty: f64 = self.bids.levels.iter().map(|l| l.quantity).sum();
            let total_ask_qty: f64 = self.asks.levels.iter().map(|l| l.quantity).sum();
            let total = total_bid_qty + total_ask_qty;

            if total > 0.0 {
                let bid_frac = (total_bid_qty / total) as f32;
                let bid_bar_w = rect.width * bid_frac;
                cx.scene.push_rect(
                    RectF::new(rect.x, ratio_y, bid_bar_w, ratio_h),
                    Color::from_linear(0.2, 0.6, 0.3, 0.7),
                    LAYER_CONTENT + 2,
                    None,
                );
                cx.scene.push_rect(
                    RectF::new(rect.x + bid_bar_w, ratio_y, rect.width - bid_bar_w, ratio_h),
                    Color::from_linear(0.7, 0.2, 0.2, 0.7),
                    LAYER_CONTENT + 2,
                    None,
                );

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

    fn update(&mut self, dt: f32) {
        // Drain update channel (collect first to avoid borrow conflict)
        let updates: Vec<OrderBookUpdate> = self
            .update_rx
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for update in updates {
            match update {
                OrderBookUpdate::Bids(bids) => self.set_bids(bids),
                OrderBookUpdate::Asks(asks) => self.set_asks(asks),
                OrderBookUpdate::Snapshot { bids, asks } => self.set_book(bids, asks),
                OrderBookUpdate::LastPrice { price, direction } => {
                    self.set_last_price(price, direction);
                }
            }
        }

        // Auto-center when not manually scrolled
        if !self.manual_scroll {
            self.scroll_offset = 0.0;
        }

        // Decay flashes
        let decay_new = 1.0 / 0.15; // 150ms
        let decay_ghost = 1.0 / 0.20; // 200ms
        let decay_qty = 1.0 / 0.12; // 120ms

        for flash in &mut self.new_flashes {
            flash.2 -= dt * decay_new;
        }
        self.new_flashes.retain(|f| f.2 > 0.0);

        for ghost in &mut self.ghosts {
            ghost.3 -= dt * decay_ghost;
        }
        self.ghosts.retain(|g| g.3 > 0.0);

        for flash in &mut self.qty_flashes {
            flash.2 -= dt * decay_qty;
        }
        self.qty_flashes.retain(|f| f.2 > 0.0);

        for sweep in &mut self.sweeps {
            sweep.3 -= dt * decay_ghost; // same rate as ghosts
        }
        self.sweeps.retain(|s| s.3 > 0.0);
    }

    fn needs_animation(&self) -> bool {
        self.update_rx.is_some()
            || !self.new_flashes.is_empty()
            || !self.ghosts.is_empty()
            || !self.qty_flashes.is_empty()
            || !self.sweeps.is_empty()
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                let (lx, ly) = pe.local_pos;
                let inside = lx >= 0.0
                    && lx <= self.layout_rect.width
                    && ly >= 0.0
                    && ly <= self.layout_rect.height;

                match pe.kind {
                    PointerEventKind::Move => {
                        if !inside {
                            if self.hovered_row.is_some() {
                                self.hovered_row = None;
                                self.pending_events.push(OrderBookEvent::LevelHoverLeave);
                            }
                            return false;
                        }
                        let row_h = self.cached_row_h;
                        if row_h <= 0.0 {
                            return false;
                        }
                        let row_index = ((ly - self.cached_rows_start_y) / row_h).floor() as usize;
                        let old = self.hovered_row;
                        self.hovered_row = Some(row_index);
                        if old != self.hovered_row {
                            if let Some((price, side, qty, _)) = self.row_to_level(row_index) {
                                self.pending_events.push(OrderBookEvent::LevelHoverEnter {
                                    price,
                                    side,
                                    quantity: qty,
                                });
                            }
                        }
                        old != self.hovered_row
                    }
                    PointerEventKind::Scroll { delta_y, .. } => {
                        if !inside {
                            return false;
                        }
                        // delta_y is in pixels — convert to rows
                        let row_h = self.cached_row_h.max(1.0);
                        self.scroll_offset += delta_y / row_h;
                        self.manual_scroll = true;
                        // Clamp: keep at least half the viewport on each side
                        let ask_count = self.asks.levels.len() as f32;
                        let bid_count = self.bids.levels.len() as f32;
                        let max_scroll = ask_count * 0.5;
                        let min_scroll = -bid_count * 0.5;
                        self.scroll_offset = self.scroll_offset.clamp(min_scroll, max_scroll);
                        true
                    }
                    PointerEventKind::Down => {
                        if !inside {
                            return false;
                        }
                        let row_h = self.cached_row_h;
                        if row_h <= 0.0 {
                            return false;
                        }
                        let row_index = ((ly - self.cached_rows_start_y) / row_h).floor() as usize;
                        if let Some((price, side, qty, classification)) =
                            self.row_to_level(row_index)
                        {
                            self.pending_events.push(OrderBookEvent::LevelClicked {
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
            Event::Key(ke) if ke.is_down && !ke.is_repeat => match ke.key_code {
                KeyCode::Space => {
                    self.scroll_offset = 0.0;
                    self.manual_scroll = false;
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn wants_scroll(&self) -> bool {
        true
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
