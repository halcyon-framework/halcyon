use crate::core::event::{
    Event, EventPhase, KeyboardAuthorityMode, Modifiers, PointerEvent, PointerEventKind, PointerId,
    PointerType,
};
use crate::core::layout::Constraints;
use crate::core::theme::Theme;
use crate::core::widget::{EventContext, LayoutContext, UpdateContext, Widget};
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::plot::{DataUpdate, Plot, RenderCandle, ViewState};
use crate::utils::id::TreeWidgetId;

fn candle(x_open: f64, x_close: f64) -> RenderCandle {
    RenderCandle {
        x_open,
        x_close,
        high: 101.0,
        low: 99.0,
        body_top: 100.5,
        body_bottom: 99.5,
        is_up: true,
        volume: 1.0,
        body_color_override: None,
    }
}

#[test]
fn live_channel_polling_invalidates_paint_only_when_a_visual_update_is_consumed() {
    let (mut plot, data_tx) = Plot::new()
        .with_candles(vec![candle(0.0, 1.0)])
        .with_data_channel();
    let theme = Theme::dark();
    let mut update_cx = UpdateContext::with_theme(None, &theme);

    assert!(plot.needs_update());
    assert!(
        !plot.needs_animation(),
        "a live receiver is update work, not a continuously changing visual"
    );

    update_cx.begin_widget_update();
    plot.update(1.0 / 120.0, &mut update_cx);
    assert_eq!(update_cx.take_widget_invalidations(), (false, false, false));

    for index in 0..440 {
        data_tx
            .send(DataUpdate::UpdateLastCandle {
                series_index: 0,
                candle: candle(index as f64, index as f64 + 1.0),
            })
            .unwrap();
    }
    update_cx.begin_widget_update();
    plot.update(1.0 / 120.0, &mut update_cx);
    assert_eq!(
        update_cx.take_widget_invalidations(),
        (true, false, false),
        "one engine update coalesces the burst into paint-only invalidation"
    );

    update_cx.begin_widget_update();
    plot.update(1.0 / 120.0, &mut update_cx);
    assert_eq!(update_cx.take_widget_invalidations(), (false, false, false));
}

#[test]
fn pointer_scroll_zoom_suspends_live_channel_auto_follow_until_reset() {
    let mut view = ViewState::new(0.0, 100.0, 90.0, 110.0);
    view.follow_latest = true;
    let (mut plot, data_tx) = Plot::new()
        .with_view_state(view)
        .with_candles(vec![candle(0.0, 1.0)])
        .with_data_channel();

    let theme = Theme::dark();
    let mut layout_tree = WidgetTree::new();
    let mut text_engine = FontManagerTextEngine::new();
    let mut layout_cx = LayoutContext::new(&mut layout_tree, &mut text_engine, &theme);
    plot.layout(
        &mut layout_cx,
        Constraints::tight(crate::core::math::Size::new(800.0, 500.0)),
        &[],
    );

    let mut event_tree = WidgetTree::new();
    let mut event_cx = EventContext::new(
        TreeWidgetId::from_raw(1),
        &mut event_tree as *mut WidgetTree,
        0,
        std::ptr::null_mut(),
        None,
        None,
        false,
        false,
        KeyboardAuthorityMode::Navigation,
    );
    let handled = plot.handle_event(
        &mut event_cx,
        &Event::Pointer(PointerEvent {
            id: PointerId::MOUSE,
            global_pos: (400.0, 250.0),
            local_pos: (400.0, 250.0),
            kind: PointerEventKind::Scroll {
                delta_x: 0.0,
                delta_y: 1.0,
            },
            button: None,
            modifiers: Modifiers::default(),
            pointer_type: PointerType::Mouse,
        }),
        EventPhase::Target,
    );

    assert!(handled);
    assert!(!plot.view_state().follow_latest);
    let manual_x = (plot.view_state().x_min, plot.view_state().x_max);

    data_tx
        .send(DataUpdate::AppendCandle {
            series_index: 0,
            candle: candle(150.0, 151.0),
        })
        .unwrap();
    let mut update_cx = UpdateContext::with_theme(None, &theme);
    plot.update(0.0, &mut update_cx);

    assert_eq!(
        (plot.view_state().x_min, plot.view_state().x_max),
        manual_x,
        "a live append must not re-enable or apply auto-follow after manual scroll zoom"
    );
}
