use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::FlexParams;
use halcyon::core::paint::Color;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::plot::{
    BarPoint, BarSeries, BarStyle, CandleSeries, DataBounds, LabelConfig, LineSeries, LineStyle,
    Plot, PlotRegion, PlotRenderPool, PlotTag, PriceLevel, PriceLevelLine, RenderCandle, TagAnchor,
    TagLine, ViewState,
};
use std::sync::Arc;

use super::*;

// Deterministic candle generation — mirrors examples/plot_live.rs so the tab
// reproduces that chart's exact shape and price range (the fixed price-level
// annotations below depend on this generator).
const HISTORY_COUNT: usize = 200;
const CANDLE_INTERVAL: f64 = 60.0;
const EMA_PERIOD: usize = 20;
const VISIBLE_COUNT: usize = 100;

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E3779B97F4A7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
    z ^ (z >> 31)
}

fn rand_f64(state: &mut u64) -> f64 {
    (splitmix64(state) >> 11) as f64 / ((1u64 << 53) as f64)
}

/// Returns (candles, last_close).
fn generate_candles() -> (Vec<RenderCandle>, f64) {
    let mut rng: u64 = 0xDEAD_BEEF_CAFE_1234;
    let mut price = 100.0;
    let mut candles = Vec::with_capacity(HISTORY_COUNT);

    for i in 0..HISTORY_COUNT {
        let x_open = i as f64 * CANDLE_INTERVAL;
        let x_close = x_open + CANDLE_INTERVAL;

        let r = rand_f64(&mut rng);
        let volatility = 0.005 + rand_f64(&mut rng) * 0.015;
        let open = price;
        let close = open * (1.0 + (r - 0.5) * volatility);
        let body_top = open.max(close);
        let body_bottom = open.min(close);
        let body_size = (body_top - body_bottom).abs().max(price * 0.0001);
        let high = body_top + body_size * rand_f64(&mut rng) * 2.0;
        let low = body_bottom - body_size * rand_f64(&mut rng) * 2.0;

        candles.push(RenderCandle {
            x_open,
            x_close,
            high,
            low,
            body_top,
            body_bottom,
            is_up: close >= open,
            volume: 0.0,
            body_color_override: None,
        });

        price = close;
    }

    (candles, price)
}

/// Volume bars with buy/sell ratio-gradient color encoding (green=buy,
/// grey=balanced, red=sell). Height = total volume.
fn compute_volumes(candles: &[RenderCandle]) -> Vec<BarPoint> {
    candles
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let idx = i as u64;
            let mut z1 = idx
                .wrapping_mul(0x9E3779B97F4A7C15)
                .wrapping_add(0x6A09E667F3BCC908);
            z1 = (z1 ^ (z1 >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z1 = (z1 ^ (z1 >> 27)).wrapping_mul(0x94D049BB133111EB);
            z1 = z1 ^ (z1 >> 31);

            let mut z2 = idx
                .wrapping_mul(0x517CC1B727220A95)
                .wrapping_add(0x9E3779B97F4A7C15);
            z2 = (z2 ^ (z2 >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z2 = (z2 ^ (z2 >> 27)).wrapping_mul(0x94D049BB133111EB);
            z2 = z2 ^ (z2 >> 31);

            let rand_vol = (z1 % 1000000) as f64 / 1000000.0;
            let rand_ratio = (z2 % 1000000) as f64 / 1000000.0;

            let vol = 0.1 + rand_vol * 0.9;
            let buy_ratio = if c.is_up {
                0.4 + rand_ratio * 0.5
            } else {
                0.1 + rand_ratio * 0.5
            };

            let (r, g, b) = if buy_ratio >= 0.5 {
                let t = (buy_ratio - 0.5) * 2.0;
                (0.4 * (1.0 - t), 0.3 + 0.5 * t, 0.4 * (1.0 - t) * 0.3)
            } else {
                let t = buy_ratio * 2.0;
                (0.7 - 0.3 * t, 0.1 + 0.2 * t, 0.1 * t * 0.3)
            };

            let mid_x = (c.x_open + c.x_close) / 2.0;
            BarPoint {
                x: mid_x,
                y: vol,
                color: Some(Color::from_linear(r as f32, g as f32, b as f32, 0.6)),
            }
        })
        .collect()
}

fn compute_ema(candles: &[RenderCandle]) -> Vec<halcyon::plot::LinePoint> {
    if candles.is_empty() {
        return Vec::new();
    }
    let k = 2.0 / (EMA_PERIOD as f64 + 1.0);
    let mut ema = (candles[0].body_top + candles[0].body_bottom) / 2.0;
    candles
        .iter()
        .map(|c| {
            let mid = (c.body_top + c.body_bottom) / 2.0;
            ema = mid * k + ema * (1.0 - k);
            halcyon::plot::LinePoint {
                x: (c.x_open + c.x_close) / 2.0,
                y: ema,
            }
        })
        .collect()
}

/// Static view: the last VISIBLE_COUNT candles with 8% vertical padding.
/// No `follow_latest` — this is a fixed snapshot, not a live feed.
fn static_view_state(candles: &[RenderCandle]) -> ViewState {
    let n = candles.len();
    let start = if n > VISIBLE_COUNT {
        n - VISIBLE_COUNT
    } else {
        0
    };
    let x_min = candles[start].x_open;
    let x_max = candles.last().unwrap().x_close + CANDLE_INTERVAL * 2.0;
    let y_min = candles[start..]
        .iter()
        .map(|c| c.low)
        .fold(f64::INFINITY, f64::min);
    let y_max = candles[start..]
        .iter()
        .map(|c| c.high)
        .fold(f64::NEG_INFINITY, f64::max);
    let y_pad = (y_max - y_min) * 0.08;
    ViewState::new(x_min, x_max, y_min - y_pad, y_max + y_pad)
}

impl ShowcaseScreen {
    pub(super) fn build_plot(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        // Static candlestick chart on the Plot widget. Candles + EMA-20 +
        // ratio-gradient volume + BUY/SELL/last price levels + active-range
        // region + signal tags. No live ticker / data channel: the showcase
        // rebuilds on tab switch, so a per-build PlotRenderPool is created
        // (matching examples/plot_quad.rs static charts) and no thread is
        // spawned. The Plot is still interactive (pan/zoom).
        let gpu = cx
            .app
            .gpu_resources()
            .expect("GpuResources not available")
            .clone();
        let render_pool = Arc::new(PlotRenderPool::new());

        let (candles, last_price) = generate_candles();
        let view_state = static_view_state(&candles);

        let mut candle_series = CandleSeries::new();
        candle_series.set_candles(candles.clone());

        let mut vol_bars = BarSeries::new()
            .with_style(BarStyle {
                color: Color::from_srgb(0.3, 0.5, 1.0, 0.4),
                width_fraction: 0.8,
                baseline: 0.0,
                viewport_fraction: Some(0.12),
            })
            .with_z_order(50)
            .with_auto_scale_y(false);
        vol_bars.set_points(compute_volumes(&candles));

        let mut ema_line = LineSeries::new()
            .with_style(LineStyle {
                color: Color::from_hex(0xE6B422).with_alpha(0.9),
                width: 1.5,
            })
            .with_z_order(10);
        ema_line.set_points(compute_ema(&candles));

        let label_config = LabelConfig {
            font_size: 11.0,
            y_tick_count: 5,
            x_tick_count: 6,
            y_formatter: None,
            x_formatter: Some(Arc::new(|ctx: halcyon::plot::axis::AxisFormatContext| {
                let val = ctx.value;
                let total_mins = (val / 60.0) as i64;
                let hours = total_mins / 60;
                let mins = total_mins % 60;
                if hours > 0 {
                    format!("{}h{:02}", hours, mins)
                } else {
                    format!("{}m", mins)
                }
            })),
            ..LabelConfig::default()
        };

        let plot = Plot::new()
            .with_gpu_resources(gpu)
            .with_view_state(view_state)
            .with_data_bounds(DataBounds {
                x_min: None,
                x_max: None,
                y_min: None,
                y_max: None,
            })
            .with_render_pool(render_pool)
            .add_series(Box::new(vol_bars))
            .add_series(Box::new(candle_series))
            .add_series(Box::new(ema_line))
            .with_label_config(Some(label_config))
            .with_title("MOCK \u{00b7} 1s")
            .with_price_level(PriceLevel {
                id: 1,
                y: 101.0,
                color: Color::from_hex(0x2ECC71).with_alpha(0.85),
                line_style: PriceLevelLine::Dashed,
                tag: vec![
                    TagLine::new("BUY 101.00"),
                    TagLine::new("Grid-A #1").dimmed(),
                ],
                draggable: true,
                ..Default::default()
            })
            .with_price_level(PriceLevel {
                id: 2,
                y: 98.5,
                color: Color::from_hex(0xF05454).with_alpha(0.85),
                line_style: PriceLevelLine::Solid,
                tag: vec![
                    TagLine::new("SELL 98.50"),
                    TagLine::new("Stop Loss").dimmed(),
                ],
                draggable: true,
                ..Default::default()
            })
            .with_price_level(PriceLevel {
                id: 10,
                y: last_price,
                color: Color::WHITE.with_alpha(0.5),
                line_style: PriceLevelLine::Dotted,
                tag: vec![TagLine::new(format!("{:.2}", last_price))],
                draggable: false,
                ..Default::default()
            })
            .with_region(PlotRegion {
                id: 1000,
                x_min: None,
                x_max: None,
                y_min: Some(99.0),
                y_max: Some(101.0),
                fill_color: Color::from_srgb(0.3, 0.5, 1.0, 0.06),
                border_color: Some(Color::from_srgb(0.3, 0.5, 1.0, 0.15)),
                label: Some("Active Range".into()),
                group: Some("ranges".into()),
            })
            .with_tag(PlotTag {
                id: 100,
                x: 7200.0,
                y: 100.5,
                tag: vec![TagLine::new("Entry"), TagLine::new("100.50").dimmed()],
                color: Color::from_hex(0x2ECC71).with_alpha(0.9),
                anchor: TagAnchor::Above,
            })
            .with_tag(PlotTag {
                id: 101,
                x: 9000.0,
                y: 99.0,
                tag: vec![TagLine::new("Signal: RSI Div")],
                color: Color::from_hex(0xE6B422).with_alpha(0.9),
                anchor: TagAnchor::Below,
            });

        let plot_id = cx.tree.add_child(parent, Box::new(plot), None, 0);
        cx.tree.set_flex(plot_id, FlexParams::flexible(1.0));
    }
}
