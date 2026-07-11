use crate::core::math::RectF;
use crate::model::tooltip::{TooltipManager, TooltipPayload, TooltipPlacement, TooltipTiming};
use crate::utils::id::TreeWidgetId;

fn tooltip_text(manager: &TooltipManager) -> Option<&str> {
    match manager.content() {
        Some(TooltipPayload::Text(text)) => Some(text.as_str()),
        None => None,
    }
}

#[test]
fn tooltip_manager_distinguishes_regions_owned_by_the_same_widget() {
    let mut manager = TooltipManager::new(TooltipTiming {
        show_delay_ms: 0,
        hide_delay_ms: 0,
        reshow_window_ms: 100,
    });
    let widget_id = TreeWidgetId::from_raw(7);
    let first_rect = RectF::new(0.0, 0.0, 40.0, 20.0);
    let second_rect = RectF::new(44.0, 0.0, 40.0, 20.0);

    manager.hover_enter(
        widget_id,
        first_rect,
        TooltipPayload::Text("first".into()),
        TooltipPlacement::Auto,
        1_000,
    );
    assert!(manager.tick(0.0, 1_000));
    assert_eq!(tooltip_text(&manager), Some("first"));

    manager.hover_enter(
        widget_id,
        second_rect,
        TooltipPayload::Text("second".into()),
        TooltipPlacement::Auto,
        1_001,
    );
    assert!(manager.tick(0.0, 1_001));
    assert_eq!(manager.trigger_rect(), Some(second_rect));
    assert_eq!(tooltip_text(&manager), Some("second"));
}

#[test]
fn tooltip_manager_refreshes_content_for_an_unchanged_trigger_region() {
    let mut manager = TooltipManager::new(TooltipTiming {
        show_delay_ms: 0,
        hide_delay_ms: 0,
        reshow_window_ms: 100,
    });
    let widget_id = TreeWidgetId::from_raw(8);
    let rect = RectF::new(0.0, 0.0, 40.0, 20.0);

    manager.hover_enter(
        widget_id,
        rect,
        TooltipPayload::Text("old".into()),
        TooltipPlacement::Auto,
        1_000,
    );
    assert!(manager.tick(0.0, 1_000));

    manager.hover_enter(
        widget_id,
        rect,
        TooltipPayload::Text("new".into()),
        TooltipPlacement::Below,
        1_001,
    );
    assert_eq!(tooltip_text(&manager), Some("new"));
    assert_eq!(manager.placement(), TooltipPlacement::Below);
}
