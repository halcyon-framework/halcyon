use super::*;
use crate::core::icons::builtin_registry;
use crate::core::layout::{Alignment, FlexParams};
use crate::plot::{
    Plot,
    tool::{DrawRectTool, HorizontalLineTool, MeasureTool},
};
use crate::runtime::actions::{
    ActionClaim, ActionExposure, ActionId, ActionKey, ActionMark, ActionOutcome, ActionTarget,
};
use crate::widgets::{Toolbar, button::Button, flex::Flex};

fn plot() -> Plot {
    Plot::new()
        .with_tool(Box::new(MeasureTool::new()))
        .with_tool(Box::new(HorizontalLineTool::new()))
        .with_tool(Box::new(DrawRectTool::new()))
}

struct PlotToolbarScreen {
    host: ScreenHost,
    nodes: Rc<Cell<Option<[(NodeId, NodeId); 2]>>>,
}
impl Screen for PlotToolbarScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let column = cx.mount_child(Box::new(
            Flex::column().with_align_items(Alignment::Stretch),
        ));
        let mut nodes = Vec::new();
        for _ in 0..2 {
            let row = cx.tree.add_child(
                column,
                Box::new(Flex::row().with_align_items(Alignment::Stretch)),
                None,
                0,
            );
            cx.tree.set_flex(row, FlexParams::flexible(1.0));
            let plot = cx.tree.add_child(row, Box::new(plot()), None, 0);
            cx.tree.set_flex(plot, FlexParams::flexible(1.0));
            let provider = cx.register_action_provider(plot).unwrap();
            let bar = Toolbar::new()
                .with_axis(crate::core::layout::Axis::Vertical)
                .mount(cx.tree, row);
            let button = cx
                .tree
                .add_child(bar.content, Box::new(Button::with_text("")), None, 0);
            cx.bind_action_button(
                button,
                ActionExposure::new(
                    ActionKey::unit(ActionId::PLOT_TOOL_MEASURE).request(()),
                    ActionTarget::current_subject(provider),
                ),
            )
            .unwrap();
            nodes.push((plot, button));
        }
        self.nodes.set(Some(nodes.try_into().unwrap()));
        &mut self.host
    }
}

#[test]
fn toolbar_plot_commands_pin_two_real_owners_and_retire_replaced_mounts() {
    let nodes = Rc::new(Cell::new(None));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let theme = Theme::light();
    let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
    app.push_screen(Box::new(PlotToolbarScreen {
        host: ScreenHost::new(),
        nodes: nodes.clone(),
    }));
    app.rebuild_active_view(&mut tree);
    app.flush_pending_actions_all(&mut tree);
    let [(first, button), (second, _)] = nodes.get().unwrap();
    let provider = tree.action_provider(first).unwrap();
    let measure = ActionKey::unit(ActionId::PLOT_TOOL_MEASURE).request(());
    let exposure = ActionExposure::new(
        measure.clone(),
        ActionTarget::current_subject(provider.clone()),
    );
    let active = |tree: &WidgetTree, node| {
        tree.node(node)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Plot>()
            .unwrap()
            .active_tool_id()
            .to_owned()
    };
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut frames = RetainedSceneTestHarness::new();
    frames.frame(
        &mut tree,
        root,
        Constraints::tight(Size::new(700.0, 400.0)),
        &theme,
        &mut text,
        &builtin_registry(),
    );
    let mut router = EventRouter::new();
    let mut domain = InteractionDomainState::new();
    // Focus is deliberately in the other document. The toolbar's explicit
    // provider, rather than incidental chrome focus, selects the command owner.
    let other_owner = tree_owner(&tree, second);
    router.request_focus_for_widget(&mut tree, other_owner, &mut domain);
    let pos = tree.get_absolute_paint_rect(button).unwrap().center();
    for event in [
        FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        },
        FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        },
    ] {
        router.route_input_event(
            &mut tree,
            event,
            Some(root),
            &mut text,
            None,
            &mut domain,
            &mut app.context.registry.binding_registry,
        );
        app.flush_pending_actions_with_composite_editors(
            &mut tree,
            &mut router,
            &mut domain,
            &mut text,
        );
    }
    assert_eq!(
        (active(&tree, first), active(&tree, second)),
        ("measure".into(), "pointer".into())
    );
    let ActionClaim::Present { facts, .. } = tree
        .node(first)
        .unwrap()
        .widget
        .evaluate_action(&measure, None)
    else {
        panic!("real tool")
    };
    assert_eq!(facts.mark, ActionMark::On);
    let revision = tree.node(first).unwrap().widget.action_revision();
    app.flush_pending_actions_all(&mut tree);
    assert_eq!(
        tree.node(first).unwrap().widget.action_revision(),
        revision,
        "settled activation never replays"
    );

    // The existing admitted editor key path enters the same checked owner.
    let owner = tree_owner(&tree, second);
    router.request_focus_for_widget(&mut tree, owner, &mut domain);
    assert!(router.handle_engine_action(
        &mut tree,
        ActionId::ENTER_WIDGET,
        Some(root),
        &mut domain,
        &mut text,
        None
    ));
    router.route_input_event(
        &mut tree,
        FusedInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            text: "r".into(),
            modifiers: Modifiers::default(),
        },
        Some(root),
        &mut text,
        None,
        &mut domain,
        &mut app.context.registry.binding_registry,
    );
    assert_eq!(
        active(&tree, second),
        "pointer",
        "the semantic queue settles after routing"
    );
    app.flush_pending_actions_with_composite_editors(
        &mut tree,
        &mut router,
        &mut domain,
        &mut text,
    );
    assert_eq!(active(&tree, second), "rect");
    assert_eq!(active(&tree, first), "measure");
    assert!(tree.queue_component_action(owner, measure.clone(), crate::runtime::actions::ActionSubject::unit()));
    app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
    let pos = tree.get_absolute_paint_rect(second).unwrap().center();
    router.route_input_event(&mut tree, FusedInputEvent::PointerDown {
        window_id: WindowId::PRIMARY, time: Instant::now(), pos,
        device: PointerDevice::Mouse, button: PointerButton::Primary, click_count: 1,
    }, Some(root), &mut text, None, &mut domain, &mut app.context.registry.binding_registry);
    assert!(domain.pointer_capture_manager.is_captured(PointerId::MOUSE));
    let generation = tree.node(second).unwrap().widget.as_any().downcast_ref::<Plot>().unwrap().render_generation_for_test();
    assert!(tree.queue_component_action(owner, ActionKey::unit(ActionId::PLOT_TOOL_RECT).request(()),
        crate::runtime::actions::ActionSubject::unit()));
    app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
    assert_eq!(active(&tree, second), "rect");
    assert!(!domain.pointer_capture_manager.is_captured(PointerId::MOUSE), "a tool transition releases the real gesture lease");
    assert!(tree.node(second).unwrap().widget.as_any().downcast_ref::<Plot>().unwrap().render_generation_for_test() > generation,
        "the existing submission key retires the canceled tool's rendered overlay");
    router.route_input_event(&mut tree, FusedInputEvent::PointerUp {
        window_id: WindowId::PRIMARY, time: Instant::now(), pos,
        device: PointerDevice::Mouse, button: PointerButton::Primary,
    }, Some(root), &mut text, None, &mut domain, &mut app.context.registry.binding_registry);
    assert!(tree.node_mut(second).unwrap().widget.as_any_mut().downcast_mut::<Plot>().unwrap().take_tool_outputs().is_empty(),
        "the retired measurement cannot complete in its replacement mode");
    let mut fusion = InputFusion::new();
    dispatch_physical_raw(&mut app, &mut tree, &mut router, &mut domain, &mut fusion, &mut text,
        crate::core::event::RawInputEvent::Key { window_id: WindowId::PRIMARY, time: Instant::now(),
            key_code: KeyCode::Escape, physical_key: crate::core::event::PhysicalKeyCode::Escape,
            reservation: None, state: crate::core::event::KeyState::Down, modifiers: Modifiers::default(), repeat: false });
    app.flush_pending_actions_with_composite_editors(&mut tree, &mut router, &mut domain, &mut text);
    assert_eq!(domain.keyboard_mode, KeyboardAuthorityMode::Navigation);
    tree.replace_widget_only(first, Box::new(plot()));
    assert_ne!(tree.action_provider(first), Some(provider));
    assert!(matches!(
        app.invoke_action(&mut tree, exposure),
        ActionOutcome::Rejected(crate::runtime::actions::ActionRefusal::ObsoleteLifetime)
    ));
    assert_eq!(
        active(&tree, first),
        "pointer",
        "a retired explicit mount cannot retarget its replacement"
    );
}

fn tree_owner(tree: &WidgetTree, node: NodeId) -> crate::utils::id::TreeWidgetId {
    tree.widget_id_for_node(node).unwrap()
}
