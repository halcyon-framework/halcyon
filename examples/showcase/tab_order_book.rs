use halcyon::core::app::ScreenFrameContext;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::model::order_book::{BookLevel, BookSide, LevelClassification};
use halcyon::prelude::*;
use halcyon::widgets::order_book::{OrderBook, OrderBookConfig, PriceDirection};
use halcyon::widgets::scroll_area::ScrollArea;
use std::sync::Arc;

use super::*;

impl ShowcaseScreen {
    pub(super) fn build_order_book(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        // Static bid/ask ladder — mirrors examples/order_book.rs minus the live
        // ticker. The showcase rebuilds on tab switch, so no update channel and
        // no background thread are created; this renders a fixed snapshot. The
        // OrderBook stays interactive (scroll/auto-center) via its ScrollArea.
        let mid = 66_422.14;
        let tick = 0.01;

        let mut bids = Vec::new();
        let mut rng = 42u64;
        for i in 0..30 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let r = ((rng >> 33) as f64) / (u32::MAX as f64);
            bids.push(BookLevel {
                price: mid - tick * (i + 1) as f64,
                quantity: 0.01 + r * 0.7,
                cumulative: 0.0,
                order_count: None,
                classification: LevelClassification::Normal,
                metadata: Vec::new(),
            });
        }

        let mut asks = Vec::new();
        for i in 0..30 {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            let r = ((rng >> 33) as f64) / (u32::MAX as f64);
            asks.push(BookLevel {
                price: mid + tick * (i + 1) as f64,
                quantity: 0.01 + r * 0.7,
                cumulative: 0.0,
                order_count: None,
                classification: LevelClassification::Normal,
                metadata: Vec::new(),
            });
        }

        let config = OrderBookConfig {
            price_formatter: Some(Arc::new(|p| format!("{:.2}", p))),
            quantity_formatter: Some(Arc::new(|q| format!("{:.5}", q))),
            max_visible_per_side: 25,
            ..Default::default()
        };

        let order_book = OrderBook::new()
            .with_config(config)
            .with_bids(BookSide { levels: bids })
            .with_asks(BookSide { levels: asks })
            .with_last_price(mid, PriceDirection::Up);

        let body = order_book.create_body();

        // Wire tree: OrderBook -> ScrollArea -> OrderBookBody, mounted under the
        // tab content node and filling it (the example mounts it as the window
        // root via mount_child; here it is a flexible child of content_node).
        let ob_id = cx.tree.add_child(parent, Box::new(order_book), None, 0);
        cx.tree.set_flex(ob_id, FlexParams::flexible(1.0));

        let scroll_area = ScrollArea::new_unwired().with_scrollbars(false);
        let sa_id = cx.tree.add_child(ob_id, Box::new(scroll_area), None, 0);

        let body_id = cx.tree.add_child(sa_id, Box::new(body), None, 0);

        if let Some(node) = cx.tree.node_mut(sa_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }

        if let Some(node) = cx.tree.node_mut(ob_id) {
            if let Some(ob) = node.widget.as_any_mut().downcast_mut::<OrderBook>() {
                ob.set_scroll_area(sa_id);
            }
        }
    }
}
