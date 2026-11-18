use super::EventRouter;
use crate::core::app::RetainedSceneTestHarness;
use crate::core::event::{
    FusedInputEvent, InteractionDomainState, Modifiers, PointerButton, PointerButtonsState,
    PointerDevice, PointerId, WindowId,
};
use crate::core::icons::builtin_registry;
use crate::core::layout::{Constraints, FlexParams};
use crate::core::math::{Point, RectF, Size};
use crate::core::scene::{SceneNode, TextNode};
use crate::core::text_engine::TextEngine;
use crate::core::theme::Theme;
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::runtime::binding_registry::BindingRegistry;
use crate::widgets::event_log::{EventLog, EventLogConfig, EventLogEntry, EventLogLevel};
use crate::widgets::flex::Flex;
use crate::widgets::scroll_area::ScrollArea;
use crate::widgets::text_block::TextBlock;
use web_time::Instant;

fn gather_text<'a>(nodes: &'a [SceneNode], output: &mut Vec<&'a TextNode>) {
    for node in nodes {
        match node {
            SceneNode::Text(text) => output.push(text),
            SceneNode::Clip(clip) => gather_text(&clip.children, output),
            SceneNode::RetainedFragment(fragment) => gather_text(&fragment.children, output),
            _ => {}
        }
    }
}

#[test]
fn eventlog_expanded_detail_select_copy_routes_to_textblock() {
    const DETAIL: &str = "alpha\n\nβeta\nγ";
    const TARGET_ROW: usize = 3;
    let mut log = EventLog::new(EventLogConfig::default());
    for index in 0..18 {
        let row = EventLogEntry::new(
            EventLogLevel::Info,
            0,
            "source".into(),
            format!("row {index}"),
        );
        log.push(if index == TARGET_ROW {
            row.with_detail(DETAIL.to_owned())
        } else {
            row
        });
    }
    let body_widget = log.create_body_widget();
    let footer = log.create_footer_widget();
    let list_widget = log.take_list_view();
    let list_core = list_widget.test_core_weak().upgrade().unwrap();

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let list = tree.add_child(root, Box::new(list_widget), None, 0);
    tree.set_flex(list, FlexParams::flexible(1.0));
    let scroll = tree.add_child(list, Box::new(ScrollArea::new_unwired()), None, 0);
    let body = tree.add_child(scroll, Box::new(body_widget), None, 0);
    let scroll_area = tree
        .node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap();
    scroll_area.wire_content(body);
    tree.add_child(list, Box::new(footer), None, 0);

    let theme = Theme::light();
    let icons = builtin_registry();
    let mut text_engine = FontManagerTextEngine::new();
    let metrics = text_engine.metrics("", 13.0);
    let line_height = metrics.ascent + metrics.descent;
    let mut frames = RetainedSceneTestHarness::new();
    let mut router = EventRouter::new();
    router
        .clipboard
        .as_mut()
        .unwrap()
        .use_memory_transport_for_test("sentinel");
    let mut domain = InteractionDomainState::new();
    let mut bindings = BindingRegistry::new();

    macro_rules! frame {
        ($width:expr) => {
            frames.frame(
                &mut tree,
                root,
                Constraints::tight(Size::new($width, 232.0)),
                &theme,
                &mut text_engine,
                &icons,
            )
        };
    }
    macro_rules! route {
        ($event:expr) => {
            router.route_input_event(
                &mut tree,
                $event,
                Some(root),
                &mut text_engine,
                None,
                &mut domain,
                &mut bindings,
            )
        };
    }
    let down = |pos, click_count| FusedInputEvent::PointerDown {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        pos,
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
        click_count,
    };
    let drag_to = |pos| FusedInputEvent::PointerMove {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        pos,
        delta: (0.0, 0.0),
        device: PointerDevice::Mouse,
        buttons: PointerButtonsState {
            primary: true,
            ..Default::default()
        },
    };
    let up = |pos| FusedInputEvent::PointerUp {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        pos,
        device: PointerDevice::Mouse,
        button: PointerButton::Primary,
    };
    let copy = || FusedInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        time: Instant::now(),
        text: "c".into(),
        modifiers: Modifiers {
            meta: cfg!(target_os = "macos"),
            ctrl: !cfg!(target_os = "macos"),
            ..Default::default()
        },
    };

    frame!(420.0);
    let row_height = list_core.borrow().item_height;
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .scroll_to(0.0, 2.0 * row_height);
    tree.mark_layout_dirty(scroll);
    frame!(420.0);

    let body_rect = tree.get_absolute_paint_rect(body).unwrap();
    let (_, scroll_y) = tree.cumulative_scroll_offset(body);
    assert!(scroll_y > 0.0);
    let header = Point::new(
        body_rect.x + 80.0,
        body_rect.y + (TARGET_ROW as f32 + 0.5) * row_height - scroll_y,
    );
    assert_eq!(
        tree.hit_test(header.x, header.y).unwrap().widget_id,
        tree.widget_id_for_node(body).unwrap()
    );
    route!(down(header, 1));
    route!(up(header));
    let row = list_core.borrow().focused_row().unwrap();
    assert!(list_core.borrow().is_selected(row));
    assert_eq!(
        log.format_rows_for_copy(&[row]),
        "[00:00:00.000] [INFO] [source] row 3"
    );
    let row_focus = domain.focus_manager.focused().unwrap();
    route!(down(header, 2));
    route!(up(header));
    frame!(420.0);

    let detail = tree
        .children(body)
        .into_iter()
        .find(|&id| {
            tree.node(id)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<TextBlock>()
                .is_some_and(|block| block.text() == DETAIL)
        })
        .expect("expanded EventLog detail must mount its selectable TextBlock");
    let owner = tree.widget_id_for_node(detail).unwrap();
    let displayed_detail = |tree: &WidgetTree| {
        let geometry = tree.own_presentation_geometry(detail, 1.0).unwrap();
        let (x, y) = geometry.cumulative_scroll;
        assert!(y > 0.0);
        let rect = geometry.rect;
        RectF::new(rect.x - x, rect.y - y, rect.width, rect.height)
    };
    let rect = displayed_detail(&tree);
    let first = Point::new(rect.x + 0.1, rect.y + line_height * 0.5);
    let blank = Point::new(rect.x + 7.0, rect.y + line_height * 1.5);
    let last = Point::new(rect.x + 20.0, rect.y + line_height * 3.5);
    assert_eq!(tree.hit_test(blank.x, blank.y).unwrap().widget_id, owner);
    route!(down(blank, 1));
    assert_eq!(domain.focus_manager.focused(), Some(owner));
    assert_eq!(
        domain
            .pointer_capture_manager
            .current_capture(PointerId::MOUSE),
        Some(owner)
    );
    route!(drag_to(last));
    route!(up(last));
    route!(copy());
    assert_eq!(
        router.clipboard.as_mut().unwrap().get_text().as_deref(),
        Some("\nβeta\nγ")
    );

    frame!(420.0);
    let fragment = frames.local_fragment(owner).unwrap();
    let mut runs = Vec::new();
    gather_text(&fragment, &mut runs);
    assert_eq!(
        runs.iter().map(|run| run.text.as_str()).collect::<Vec<_>>(),
        ["alpha", "βeta", "γ"]
    );
    assert!(runs[0].backgrounds.is_empty());
    assert!(
        runs[1..]
            .iter()
            .all(|run| run.backgrounds.iter().any(|span| span.width > 0.0))
    );

    route!(down(first, 1));
    route!(drag_to(header));
    assert_eq!(
        domain
            .pointer_capture_manager
            .current_capture(PointerId::MOUSE),
        Some(owner)
    );
    assert_eq!(list_core.borrow().focused_row(), Some(row));
    assert!(list_core.borrow().is_selected(row));
    let outside = Point::new(rect.x + rect.width + 10.0, rect.y + rect.height + 6.0);
    route!(drag_to(outside));
    route!(up(outside));
    assert_eq!(
        domain
            .pointer_capture_manager
            .current_capture(PointerId::MOUSE),
        None
    );
    route!(copy());
    assert_eq!(
        router.clipboard.as_mut().unwrap().get_text().as_deref(),
        Some(DETAIL)
    );

    frame!(49.0);
    let wrapped_rect = displayed_detail(&tree);
    assert!(wrapped_rect.height > rect.height);
    assert_eq!(tree.widget_id_for_node(detail), Some(owner));
    let fragment = frames.local_fragment(owner).unwrap();
    let mut wrapped_runs = Vec::new();
    gather_text(&fragment, &mut wrapped_runs);
    assert!(wrapped_runs.len() > runs.len());
    assert!(wrapped_runs.iter().all(|run| !run.backgrounds.is_empty()));
    let wrapped_first = Point::new(wrapped_rect.x + 0.1, wrapped_rect.y + line_height * 0.5);
    let wrapped_end = Point::new(
        wrapped_rect.x + wrapped_rect.width + 10.0,
        wrapped_rect.y + wrapped_rect.height + 6.0,
    );
    route!(down(wrapped_first, 1));
    route!(drag_to(wrapped_end));
    route!(up(wrapped_end));
    route!(copy());
    assert_eq!(
        router.clipboard.as_mut().unwrap().get_text().as_deref(),
        Some(DETAIL)
    );

    frame!(420.0);
    route!(down(header, 1));
    route!(up(header));
    assert_eq!(domain.focus_manager.focused(), Some(row_focus));
    assert!(list_core.borrow().is_selected(row));
    router
        .clipboard
        .as_mut()
        .unwrap()
        .use_memory_transport_for_test("row clipboard");
    route!(copy());
    assert_eq!(
        router.clipboard.as_mut().unwrap().get_text().as_deref(),
        Some("row clipboard")
    );
    assert_eq!(
        log.format_rows_for_copy(&[row]),
        "[00:00:00.000] [INFO] [source] row 3"
    );
}
