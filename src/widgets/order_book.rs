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

        // Consumed: in old, not in new
        let mut consumed_prices = Vec::new();
        for &(price, qty) in old {
            if !new_set.iter().any(|&(p, _)| (p - price).abs() < 1e-12) {
                self.ghosts.push((price, side, qty, 1.0));
                consumed_prices.push(price);
            }
        }

        // Detect sweeps: adjacent consumed prices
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

        // New: in new, not in old
        for &(price, _) in &new_set {
            if !old.iter().any(|&(p, _)| (p - price).abs() < 1e-12) {
                self.new_flashes.push((price, side, 1.0));
            }
        }

        // Changed: in both but quantity differs
        for &(price, new_qty) in &new_set {
            if let Some(&(_, old_qty)) = old.iter().find(|&&(p, _)| (p - price).abs() < 1e-12) {
                if (new_qty - old_qty).abs() > 1e-12 {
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

    /// Map a row index to the (price, side, quantity, classification) at that row.
    /// Uses the visible counts derived from scroll state.
    fn row_to_level(
        &self,
        row_index: usize,
    ) -> Option<(f64, BookSideKind, f64, LevelClassification)> {
        // Recompute visible counts (same logic as paint)
        let ask_count = self.asks.levels.len().min(self.config.max_visible_per_side);
        let bid_count = self.bids.levels.len().min(self.config.max_visible_per_side);
        let row_h = self.cached_row_h;
        if row_h <= 0.0 {
            return None;
        }
        let spread_h = row_h * 1.5;
        let ratio_h = 16.0_f32;
        let data_area = self.layout_rect.height - self.cached_rows_start_y - spread_h - ratio_h;
        let rows_per_half = ((data_area / 2.0) / row_h).floor().max(1.0) as usize;
        let scroll_rows = self.scroll_offset.round() as isize;
        let visible_asks =
            (rows_per_half as isize + scroll_rows).clamp(0, ask_count as isize) as usize;
        let visible_bids =
            (rows_per_half as isize - scroll_rows).clamp(0, bid_count as isize) as usize;

        if row_index < visible_asks {
            // Ask rows are displayed reversed (worst at top)
            let data_idx = visible_asks - 1 - row_index;
            let level = &self.asks.levels[data_idx];
            return Some((
                level.price,
                BookSideKind::Ask,
                level.quantity,
                level.classification,
            ));
        }
        let after_asks = row_index - visible_asks;
        // Skip 1 row for spread
        if after_asks == 0 {
            return None;
        }
        let bid_index = after_asks - 1;
        if bid_index < visible_bids {
            let level = &self.bids.levels[bid_index];
            return Some((
                level.price,
                BookSideKind::Bid,
                level.quantity,
                level.classification,
            ));
        }
        None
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

    /// Find the Y position of the row nearest to a given price in a level list.
    /// `reversed` = true for asks (displayed worst-at-top, best-at-bottom).
    fn find_nearest_row_y(
        &self,
        price: f64,
        levels: &[BookLevel],
        section_start_y: f32,
        row_h: f32,
        reversed: bool,
    ) -> Option<f32> {
        if levels.is_empty() {
            return None;
        }
        // Find closest level by price
        let mut best_idx = 0;
        let mut best_dist = f64::INFINITY;
        for (i, level) in levels.iter().enumerate() {
            let dist = (level.price - price).abs();
            if dist < best_dist {
                best_dist = dist;
                best_idx = i;
            }
        }
        let display_idx = if reversed {
            levels.len() - 1 - best_idx
        } else {
            best_idx
        };
        Some(section_start_y + display_idx as f32 * row_h)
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

        // ── Scroll-aware visible window ──
        let ask_count = self.asks.levels.len().min(self.config.max_visible_per_side);
        let bid_count = self.bids.levels.len().min(self.config.max_visible_per_side);

        // Estimate how many rows fit per half (above/below spread)
        let spread_h = row_h * 1.5;
        let ratio_h = 16.0_f32;
        let data_area = rect.height - (y - rect.y) - spread_h - ratio_h;
        let rows_per_half = ((data_area / 2.0) / row_h).floor().max(1.0) as usize;

        // Apply scroll offset to determine visible slice per side
        let scroll_rows = self.scroll_offset.round() as isize;
        let visible_asks =
            (rows_per_half as isize + scroll_rows).clamp(0, ask_count as isize) as usize;
        let visible_bids =
            (rows_per_half as isize - scroll_rows).clamp(0, bid_count as isize) as usize;

        // Ask display: take only visible_asks from the best end, then reverse for display
        let ask_display: Vec<&BookLevel> = self.asks.levels[..visible_asks].iter().rev().collect();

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

        // Max cumulative for bar scaling (use full data, not just visible)
        let max_ask_cum: f64 = self.asks.levels[..ask_count]
            .iter()
            .map(|l| l.quantity)
            .sum::<f64>()
            .max(0.001);
        let max_bid_cum: f64 = self.bids.levels[..bid_count]
            .iter()
            .map(|l| l.quantity)
            .sum();
        let max_cum = max_ask_cum.max(max_bid_cum).max(0.001);

        let ask_section_start_y = y;
        let mut row_index: usize = 0;
        for (i, level) in ask_display.iter().enumerate() {
            if y + row_h > rect.y + rect.height {
                break;
            }

            // Bar scaled by cumulative total
            let cum = ask_totals.get(i).copied().unwrap_or(0.0);
            let bar_fraction = (cum / max_cum).min(1.0) as f32;
            let bar_width = rect.width * bar_fraction;
            let bar_rect = RectF::new(rect.x + rect.width - bar_width, y, bar_width, row_h);
            // Intensity ramps from 0.12 (near spread) to 0.50 (far)
            let base_alpha = 0.12 + 0.38 * bar_fraction;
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

            // New level flash overlay
            let new_flash_alpha = self
                .new_flashes
                .iter()
                .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Ask)
                .map(|(_, _, age)| age * 0.3)
                .unwrap_or(0.0);
            if new_flash_alpha > 0.0 {
                let flash_color = Color::from_linear(1.0, 1.0, 1.0, new_flash_alpha);
                cx.scene.push_rect(
                    RectF::new(rect.x, y, rect.width, row_h),
                    flash_color,
                    LAYER_CONTENT + 3,
                    None,
                );
            }

            // Quantity change flash on Amount cell
            let qty_flash_alpha = self
                .qty_flashes
                .iter()
                .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Ask)
                .map(|(_, _, age)| age * 0.25)
                .unwrap_or(0.0);
            if qty_flash_alpha > 0.0 {
                let flash_color = Color::from_linear(1.0, 1.0, 1.0, qty_flash_alpha);
                cx.scene.push_rect(
                    RectF::new(col_amount_x - 2.0, y, col_total_x - col_amount_x, row_h),
                    flash_color,
                    LAYER_CONTENT + 3,
                    None,
                );
            }

            // Hover highlight
            if self.hovered_row == Some(row_index) {
                let hover_color = Color::from_linear(1.0, 1.0, 1.0, 0.06);
                cx.scene.push_rect(
                    RectF::new(rect.x, y, rect.width, row_h),
                    hover_color,
                    LAYER_CONTENT + 4,
                    None,
                );
            }

            row_index += 1;
            y += row_h;
        }

        // Ask ghost rows (consumed levels, Option B: flash at adjacent positions)
        for &(price, side, _qty, age) in &self.ghosts {
            if side != BookSideKind::Ask {
                continue;
            }
            // Find nearest ask row Y: the row whose price is closest
            let nearest_y = self.find_nearest_row_y(
                price,
                &self.asks.levels[..visible_asks],
                ask_section_start_y,
                row_h,
                true,
            );
            if let Some(gy) = nearest_y {
                let ghost_alpha = age * 0.4;
                let ghost_color = Color::from_linear(0.9, 0.2, 0.2, ghost_alpha);
                cx.scene.push_rect(
                    RectF::new(rect.x, gy, rect.width, row_h),
                    ghost_color,
                    LAYER_CONTENT + 2,
                    None,
                );
            }
        }

        // Ask sweep brackets
        for &(min_p, max_p, side, age) in &self.sweeps {
            if side != BookSideKind::Ask {
                continue;
            }
            let y1 = self.find_nearest_row_y(
                min_p,
                &self.asks.levels[..visible_asks],
                ask_section_start_y,
                row_h,
                true,
            );
            let y2 = self.find_nearest_row_y(
                max_p,
                &self.asks.levels[..visible_asks],
                ask_section_start_y,
                row_h,
                true,
            );
            if let (Some(y1), Some(y2)) = (y1, y2) {
                let bracket_alpha = age * 0.6;
                let bracket_color = Color::from_linear(0.9, 0.3, 0.3, bracket_alpha);
                let top = y1.min(y2);
                let bot = y1.max(y2) + row_h;
                cx.scene.push_rect(
                    RectF::new(rect.x, top, 3.0, bot - top),
                    bracket_color,
                    LAYER_CONTENT + 4,
                    None,
                );
            }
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
        row_index += 1; // spread row
        let bid_section_start_y = y;
        let mut bid_cum = 0.0;
        for level in self.bids.levels[..visible_bids].iter() {
            if y + row_h > rect.y + rect.height {
                break;
            }

            bid_cum += level.quantity;

            // Bar scaled by cumulative total
            let bar_fraction = (bid_cum / max_cum).min(1.0) as f32;
            let bar_width = rect.width * bar_fraction;
            let bar_rect = RectF::new(rect.x + rect.width - bar_width, y, bar_width, row_h);
            // Intensity ramps from 0.12 (near spread) to 0.50 (far)
            let base_alpha = 0.12 + 0.38 * bar_fraction;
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

            // New level flash overlay
            let new_flash_alpha = self
                .new_flashes
                .iter()
                .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Bid)
                .map(|(_, _, age)| age * 0.3)
                .unwrap_or(0.0);
            if new_flash_alpha > 0.0 {
                let flash_color = Color::from_linear(1.0, 1.0, 1.0, new_flash_alpha);
                cx.scene.push_rect(
                    RectF::new(rect.x, y, rect.width, row_h),
                    flash_color,
                    LAYER_CONTENT + 3,
                    None,
                );
            }

            // Quantity change flash on Amount cell
            let qty_flash_alpha = self
                .qty_flashes
                .iter()
                .find(|(p, s, _)| (p - level.price).abs() < 1e-12 && *s == BookSideKind::Bid)
                .map(|(_, _, age)| age * 0.25)
                .unwrap_or(0.0);
            if qty_flash_alpha > 0.0 {
                let flash_color = Color::from_linear(1.0, 1.0, 1.0, qty_flash_alpha);
                cx.scene.push_rect(
                    RectF::new(col_amount_x - 2.0, y, col_total_x - col_amount_x, row_h),
                    flash_color,
                    LAYER_CONTENT + 3,
                    None,
                );
            }

            // Hover highlight
            if self.hovered_row == Some(row_index) {
                let hover_color = Color::from_linear(1.0, 1.0, 1.0, 0.06);
                cx.scene.push_rect(
                    RectF::new(rect.x, y, rect.width, row_h),
                    hover_color,
                    LAYER_CONTENT + 4,
                    None,
                );
            }

            row_index += 1;
            y += row_h;
        }

        // Bid ghost rows
        for &(price, side, _qty, age) in &self.ghosts {
            if side != BookSideKind::Bid {
                continue;
            }
            let nearest_y = self.find_nearest_row_y(
                price,
                &self.bids.levels[..visible_bids],
                bid_section_start_y,
                row_h,
                false,
            );
            if let Some(gy) = nearest_y {
                let ghost_alpha = age * 0.4;
                let ghost_color = Color::from_linear(0.2, 0.7, 0.3, ghost_alpha);
                cx.scene.push_rect(
                    RectF::new(rect.x, gy, rect.width, row_h),
                    ghost_color,
                    LAYER_CONTENT + 2,
                    None,
                );
            }
        }

        // Bid sweep brackets
        for &(min_p, max_p, side, age) in &self.sweeps {
            if side != BookSideKind::Bid {
                continue;
            }
            let y1 = self.find_nearest_row_y(
                min_p,
                &self.bids.levels[..visible_bids],
                bid_section_start_y,
                row_h,
                false,
            );
            let y2 = self.find_nearest_row_y(
                max_p,
                &self.bids.levels[..visible_bids],
                bid_section_start_y,
                row_h,
                false,
            );
            if let (Some(y1), Some(y2)) = (y1, y2) {
                let bracket_alpha = age * 0.6;
                let bracket_color = Color::from_linear(0.3, 0.9, 0.3, bracket_alpha);
                let top = y1.min(y2);
                let bot = y1.max(y2) + row_h;
                cx.scene.push_rect(
                    RectF::new(rect.x, top, 3.0, bot - top),
                    bracket_color,
                    LAYER_CONTENT + 4,
                    None,
                );
            }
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
                        self.scroll_offset += delta_y * 1.0;
                        self.manual_scroll = true;
                        // Clamp scroll
                        let max_scroll = self.asks.levels.len() as f32;
                        let min_scroll = -(self.bids.levels.len() as f32);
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
