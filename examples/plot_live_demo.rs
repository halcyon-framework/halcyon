// Plot Live Demo — real-time candle formation
//
// Single chart with 200 candles of history. Every 50ms the current
// candle's close price updates (random walk). Every 2 seconds a new
// candle opens. An EMA-20 line recomputes on each tick.
// Auto-follow keeps the latest candle visible.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::plot::{
    BarPoint, BarSeries, BarStyle, CandleSeries, DataBounds, LabelConfig, LineSeries, LineStyle,
    Plot, PlotRenderPool, RenderCandle, ViewState,
};
use halcyon::prelude::*;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Plot Live Demo ===");
    println!("Real-time candle formation");
    println!("50ms tick updates, 2s candle period");
    println!("Watch the rightmost candle form in real-time");
    println!("=======================");

    let app = App::new(AppConfig::new("Plot Live Demo").with_size(1200.0, 700.0));
    app.run(LiveScreen::new());
}

// -- PRNG ----------------------------------------------------------------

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

// -- Live state ----------------------------------------------------------

const CANDLE_INTERVAL: f64 = 60.0;
const CANDLE_PERIOD_MS: u128 = 2000;
const TICK_INTERVAL_MS: u128 = 50;
const HISTORY_COUNT: usize = 200;
const EMA_PERIOD: usize = 20;

struct LiveState {
    candles: Vec<RenderCandle>,
    volumes: Vec<BarPoint>,
    ema_points: Vec<halcyon::plot::LinePoint>,
    rng: u64,
    last_tick: Instant,
    last_candle: Instant,
    price: f64,
}

impl LiveState {
    fn new() -> Self {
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
            });

            price = close;
        }

        let volumes = Self::compute_volumes(&candles, &mut rng);
        let ema_points = Self::compute_ema(&candles);

        let now = Instant::now();
        Self {
            candles,
            volumes,
            ema_points,
            rng,
            last_tick: now,
            last_candle: now,
            price,
        }
    }

    fn compute_volumes(candles: &[RenderCandle], rng: &mut u64) -> Vec<BarPoint> {
        candles
            .iter()
            .map(|c| {
                let vol = 0.1 + rand_f64(rng) * 0.9;
                let mid_x = (c.x_open + c.x_close) / 2.0;
                let (r, g, b) = if c.is_up {
                    (0.1, 0.6, 0.2)
                } else {
                    (0.6, 0.15, 0.1)
                };
                BarPoint {
                    x: mid_x,
                    y: vol,
                    color: Some([r as f32, g as f32, b as f32, 0.5]),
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

    fn tick(&mut self) -> bool {
        let now = Instant::now();
        let since_tick = now.duration_since(self.last_tick).as_millis();
        if since_tick < TICK_INTERVAL_MS {
            return false;
        }
        self.last_tick = now;

        let since_candle = now.duration_since(self.last_candle).as_millis();

        if since_candle >= CANDLE_PERIOD_MS {
            self.last_candle = now;
            let last = self.candles.last().unwrap();
            let x_open = last.x_close;
            let x_close = x_open + CANDLE_INTERVAL;
            let open = self.price;
            self.candles.push(RenderCandle {
                x_open,
                x_close,
                high: open,
                low: open,
                body_top: open,
                body_bottom: open,
                is_up: true,
            });

            let vol = 0.1 + rand_f64(&mut self.rng) * 0.9;
            let mid_x = (x_open + x_close) / 2.0;
            self.volumes.push(BarPoint {
                x: mid_x,
                y: vol,
                color: Some([0.1, 0.6, 0.2, 0.5]),
            });
        }

        let r = rand_f64(&mut self.rng);
        let step = self.price * 0.002 * (r - 0.5);
        self.price += step;

        let candle = self.candles.last_mut().unwrap();
        let open = if candle.is_up {
            candle.body_bottom
        } else {
            candle.body_top
        };
        let close = self.price;
        let body_top = open.max(close);
        let body_bottom = open.min(close);
        candle.body_top = body_top;
        candle.body_bottom = body_bottom;
        candle.is_up = close >= open;
        if close > candle.high {
            candle.high = close;
        }
        if close < candle.low {
            candle.low = close;
        }

        if let Some(vol) = self.volumes.last_mut() {
            let (r, g, b) = if candle.is_up {
                (0.1, 0.6, 0.2)
            } else {
                (0.6, 0.15, 0.1)
            };
            vol.color = Some([r as f32, g as f32, b as f32, 0.5]);
        }

        self.ema_points = Self::compute_ema(&self.candles);

        true
    }

    fn view_state_for_latest(&self) -> ViewState {
        let visible_count = 80usize;
        let n = self.candles.len();
        let start = if n > visible_count {
            n - visible_count
        } else {
            0
        };

        let x_min = self.candles[start].x_open;
        let x_max = self.candles.last().unwrap().x_close + CANDLE_INTERVAL * 2.0;

        let y_min = self.candles[start..]
            .iter()
            .map(|c| c.low)
            .fold(f64::INFINITY, f64::min);
        let y_max = self.candles[start..]
            .iter()
            .map(|c| c.high)
            .fold(f64::NEG_INFINITY, f64::max);
        let y_pad = (y_max - y_min) * 0.08;

        ViewState::new(x_min, x_max, y_min - y_pad, y_max + y_pad)
    }

    fn data_x_max(&self) -> f64 {
        self.candles
            .last()
            .map(|c| c.x_close)
            .unwrap_or(CANDLE_INTERVAL)
    }
}

// -- Screen --------------------------------------------------------------

struct LiveScreen {
    needs_rebuild: bool,
    placeholder: Label,
    render_pool: Arc<PlotRenderPool>,
}

impl LiveScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            render_pool: Arc::new(PlotRenderPool::new()),
        }
    }
}

impl Screen for LiveScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let gpu = cx
            .app
            .gpu_resources()
            .expect("GpuResources not available")
            .clone();

        let live = LiveState::new();
        let view_state = live.view_state_for_latest();
        let data_x_max = live.data_x_max();

        let mut candle_series = CandleSeries::new();
        candle_series.set_candles(live.candles.clone());

        let mut vol_bars = BarSeries::new()
            .with_style(BarStyle {
                color: [0.3, 0.5, 1.0, 0.4],
                width_fraction: 0.8,
                baseline: 0.0,
                viewport_fraction: Some(0.12),
            })
            .with_z_order(50)
            .with_auto_scale_y(false);
        vol_bars.set_points(live.volumes.clone());

        let mut ema_line = LineSeries::new()
            .with_style(LineStyle {
                color: [1.0, 0.8, 0.0, 0.9],
                width: 1.5,
            })
            .with_z_order(10);
        ema_line.set_points(live.ema_points.clone());

        let label_config = LabelConfig {
            font_size: 11.0,
            y_tick_count: 5,
            x_tick_count: 6,
            y_formatter: None,
            x_formatter: Some(Arc::new(|val: f64| {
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
                x_min: Some(0.0),
                x_max: Some(data_x_max + CANDLE_INTERVAL * 10.0),
                y_min: None,
                y_max: None,
            })
            .with_render_pool(self.render_pool.clone())
            .add_series(Box::new(vol_bars))
            .add_series(Box::new(candle_series))
            .add_series(Box::new(ema_line))
            .with_label_config(Some(label_config));

        // Mount as the sole child — this is a single-chart demo
        cx.mount_child(Box::new(plot));

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
