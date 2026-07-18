use crate::core::paint::Color;
use crate::core::widget::{UpdateContext, Widget};
use crate::model::order_book::{BookLevel, BookSide, BookSideKind, LevelClassification};
use crate::plot::{
    AxisAuthority, AxisKind, MarketDetailConfig, MarketDetailLink, MarketDetailProjector,
    PriceTransform, Transform, ViewState, VisibleDepthScale,
};
use crate::widgets::AlignedOrderBook;
use crate::widgets::order_book::OrderBookConfig;
use crate::widgets::order_book::OrderBookUpdate;

fn level(price: f64, quantity: f64, metadata: &str) -> BookLevel {
    BookLevel {
        price,
        quantity,
        cumulative: 0.0,
        order_count: None,
        classification: LevelClassification::Normal,
        metadata: vec![metadata.to_owned()],
    }
}

fn dense_book(mid: f64, count: usize, tick: f64) -> (BookSide, BookSide) {
    let bids = BookSide {
        levels: (0..count)
            .map(|index| {
                level(
                    mid - (index + 1) as f64 * tick,
                    1.0 + (index % 7) as f64,
                    &format!("bid-{index}"),
                )
            })
            .collect(),
    };
    let asks = BookSide {
        levels: (0..count)
            .map(|index| {
                level(
                    mid + (index + 1) as f64 * tick,
                    1.0 + (index % 11) as f64,
                    &format!("ask-{index}"),
                )
            })
            .collect(),
    };
    (bids, asks)
}

#[test]
fn plot_and_market_detail_use_the_same_price_transform() {
    let view = ViewState::new(10.0, 20.0, 99.0, 101.0);
    let plot = Transform::from_view_state_with_axes(
        &view,
        800.0,
        420.0,
        AxisKind::Linear,
        AxisKind::Linear,
    );
    let detail = PriceTransform::new(99.0, 101.0, AxisKind::Linear, 420.0);

    for price in [99.0, 99.25, 100.0, 100.75, 101.0] {
        assert_eq!(plot.y_to_px_checked(price), detail.price_to_px(price));
    }
}

#[test]
fn dense_projection_is_pixel_bounded_and_retains_exact_hover_source() {
    let (bids, asks) = dense_book(100.0, 1_000, 0.001);
    let mut projector = MarketDetailProjector::default();
    projector.replace_book(bids, asks);
    let config = MarketDetailConfig {
        min_bucket_height: 10.0,
        ..MarketDetailConfig::default()
    };
    let projection = projector.project(
        PriceTransform::new(99.9, 100.1, AxisKind::Linear, 100.0),
        config,
    );

    assert!(projection.levels.len() <= 20);
    assert!(projection.above.level_count > 0);
    assert!(projection.below.level_count > 0);
    assert!(
        projection
            .levels
            .iter()
            .any(|level| level.source_level_count > 1)
    );

    let exact = projector
        .nearest_exact(BookSideKind::Ask, 100.0374, 99.9, 100.1)
        .expect("visible ask source level");
    assert_eq!(exact.price, 100.037);
    assert_eq!(exact.metadata, vec!["ask-36"]);
}

#[test]
fn visible_depth_scale_rejects_one_transient_outlier_and_releases_smoothly() {
    let mut projector = MarketDetailProjector::default();
    projector.replace_book(
        BookSide {
            levels: (0..10)
                .map(|index| {
                    level(
                        99.0 + index as f64 * 0.01,
                        if index == 9 { 10_000.0 } else { 10.0 },
                        "bid",
                    )
                })
                .collect(),
        },
        BookSide::new(),
    );
    let config = MarketDetailConfig {
        min_bucket_height: 10.0,
        ..MarketDetailConfig::default()
    };
    let projection = projector.project(
        PriceTransform::new(98.9, 99.2, AxisKind::Linear, 200.0),
        config,
    );
    let mut scale = VisibleDepthScale::default();
    scale.set_visible_levels(&projection.levels, config);
    for _ in 0..120 {
        scale.advance(1.0 / 120.0, config);
    }

    assert!(scale.current() <= 40.0);
}

#[test]
fn unchanged_axis_ranges_do_not_invalidate_or_reproject_aligned_mode() {
    let mut axis = AxisAuthority::new(99.0, 101.0);
    axis.set_range(99.0, 101.0);
    assert_eq!(axis.generation(), 0);
    axis.set_range(99.5, 100.5);
    assert_eq!(axis.generation(), 1);
    axis.set_range(99.5, 100.5);
    assert_eq!(axis.generation(), 1);

    let link = MarketDetailLink::new(99.0, 101.0);
    let (bids, asks) = dense_book(100.0, 100, 0.01);
    let mut ladder = AlignedOrderBook::new(link.clone()).with_book(bids, asks);
    ladder.project_viewport_for_test(300.0, 200.0);
    let initial_count = ladder.projection_count();

    ladder.poll_projection_for_test();
    ladder.poll_projection_for_test();
    assert_eq!(ladder.projection_count(), initial_count);

    link.set_price_range_for_test(99.5, 100.5);
    ladder.poll_projection_for_test();
    assert_eq!(ladder.projection_count(), initial_count + 1);

    link.set_price_range_for_test(99.5, 100.5);
    ladder.poll_projection_for_test();
    assert_eq!(ladder.projection_count(), initial_count + 1);
}

#[test]
fn aligned_mode_preserves_explicit_consumer_side_colors() {
    let bid = Color::from_hex(0x0066CC);
    let ask = Color::from_hex(0xCC5500);
    let config = OrderBookConfig {
        bid_color: bid,
        ask_color: ask,
        ..OrderBookConfig::default()
    };
    let ladder = AlignedOrderBook::new(MarketDetailLink::new(99.0, 101.0)).with_config(config);

    assert_eq!(ladder.config_for_test().bid_color, bid);
    assert_eq!(ladder.config_for_test().ask_color, ask);
}

#[test]
fn rapid_snapshot_bursts_rebuild_the_source_index_once_per_update() {
    let link = MarketDetailLink::new(99.0, 101.0);
    let (mut ladder, tx) = AlignedOrderBook::new(link).with_update_channel();
    ladder.project_viewport_for_test(300.0, 200.0);

    for count in [10, 20, 30, 40] {
        let (bids, asks) = dense_book(100.0, count, 0.01);
        tx.send(OrderBookUpdate::Snapshot { bids, asks })
            .expect("snapshot send");
    }

    let mut update = UpdateContext::new(None);
    ladder.update(1.0 / 120.0, &mut update);

    assert_eq!(ladder.source_generation_for_test(), 1);
    assert!(!ladder.projection().levels.is_empty());
}
