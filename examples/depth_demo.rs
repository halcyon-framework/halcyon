// Depth Demo — order book visualization with mock data
//
// Horizontal bars: bids extend left, asks extend right.
// 50 levels each side around mid price 100.0.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::plot::{
    BookLevel, BookSide, DepthBarSeries, LevelClassification, Plot, PlotRenderPool, ViewState,
};
use halcyon::prelude::*;
use std::sync::Arc;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Depth Demo ===");
    println!("Order book visualization with mock data");
    println!("=======================");

    let app = App::new(AppConfig::new("Depth Demo").with_size(800.0, 600.0));
    app.run(DepthScreen::new());
}

struct DepthScreen {
    needs_rebuild: bool,
    placeholder: Label,
    render_pool: Arc<PlotRenderPool>,
}

impl DepthScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            render_pool: Arc::new(PlotRenderPool::new()),
        }
    }
}

impl Screen for DepthScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let gpu = cx
            .app
            .gpu_resources()
            .expect("GpuResources not available")
            .clone();

        let mid = 100.0;
        let tick = 0.01;

        let mut bids = Vec::new();
        for i in 0..50 {
            let price = mid - tick * (i + 1) as f64;
            let qty = 100.0 + (i as f64).sin().abs() * 500.0;
            bids.push(BookLevel {
                price,
                quantity: qty,
                cumulative: 0.0,
                order_count: None,
                classification: LevelClassification::Normal,
                metadata: Vec::new(),
            });
        }

        let mut asks = Vec::new();
        for i in 0..50 {
            let price = mid + tick * (i + 1) as f64;
            let qty = 100.0 + (i as f64 * 1.3).sin().abs() * 500.0;
            asks.push(BookLevel {
                price,
                quantity: qty,
                cumulative: 0.0,
                order_count: None,
                classification: LevelClassification::Normal,
                metadata: Vec::new(),
            });
        }

        let bid_side = BookSide { levels: bids };
        let ask_side = BookSide { levels: asks };
        let max_qty = bid_side.max_quantity().max(ask_side.max_quantity());

        let mut depth = DepthBarSeries::new();
        depth.set_both(bid_side, ask_side);

        let plot = Plot::new()
            .with_gpu_resources(gpu)
            .with_render_pool(self.render_pool.clone())
            .add_series(Box::new(depth))
            .with_view_state(ViewState::new(-max_qty * 1.1, max_qty * 1.1, 99.5, 100.5))
            .with_title("Order Book \u{00b7} MOCK");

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
