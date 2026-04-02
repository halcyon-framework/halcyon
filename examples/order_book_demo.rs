// Order Book Demo — tabular bid/ask ladder with mock data

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::model::order_book::{BookLevel, BookSide, LevelClassification};
use halcyon::prelude::*;
use halcyon::widgets::order_book::{OrderBook, OrderBookConfig, PriceDirection};
use std::sync::Arc;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(AppConfig::new("Order Book Demo").with_size(400.0, 800.0));
    app.run(OrderBookScreen::new());
}

struct OrderBookScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl OrderBookScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for OrderBookScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let mid = 66_422.14;
        let tick = 0.01;

        // Generate mock levels
        let mut bids = Vec::new();
        let mut rng = 42u64;
        for i in 0..30 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let r = ((rng >> 33) as f64) / (u32::MAX as f64);
            let price = mid - tick * (i + 1) as f64;
            let qty = 0.01 + r * 0.7;
            let mut level = BookLevel {
                price,
                quantity: qty,
                cumulative: 0.0,
                order_count: None,
                classification: LevelClassification::Normal,
                metadata: Vec::new(),
            };
            // Mark a few special levels
            if i == 8 {
                level.classification = LevelClassification::Wall;
                level.quantity = 0.95;
            }
            if i == 15 {
                level.classification = LevelClassification::OwnOrder;
            }
            bids.push(level);
        }

        let mut asks = Vec::new();
        for i in 0..30 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let r = ((rng >> 33) as f64) / (u32::MAX as f64);
            let price = mid + tick * (i + 1) as f64;
            let qty = 0.01 + r * 0.7;
            let mut level = BookLevel {
                price,
                quantity: qty,
                cumulative: 0.0,
                order_count: None,
                classification: LevelClassification::Normal,
                metadata: Vec::new(),
            };
            if i == 3 {
                level.classification = LevelClassification::SuspectedSpoof;
                level.quantity = 0.90;
            }
            asks.push(level);
        }

        let config = OrderBookConfig {
            price_formatter: Some(Arc::new(|p| format!("{:.2}", p))),
            quantity_formatter: Some(Arc::new(|q| format!("{:.5}", q))),
            max_visible_per_side: 25,
            ..Default::default()
        };

        let book = OrderBook::new()
            .with_config(config)
            .with_title("Order Book")
            .with_bids(BookSide { levels: bids })
            .with_asks(BookSide { levels: asks })
            .with_last_price(mid, PriceDirection::Up);

        cx.mount_child(Box::new(book));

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
