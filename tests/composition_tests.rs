//! Public construction API: real external Widgets and ordinary tree ownership.

use halcyon::{
    core::{
        composition::{
            FormFieldFeedback, Mount, MountError, ReplaceError, build, button, console, flex, form_field, group_box, list_view, modal_frame, mount,
            property_editor, remove_mounted_flex, replace_single_child, scroll_area, split_pane, tree_view, try_mount_flex, try_mount_flex_under, widget,
        },
        layout::{Alignment, Axis, Constraints, FlexParams, LayoutResult},
        math::RectF,
        paint::Color,
        rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetTree},
    },
    utils::id::WidgetInternalId,
    widgets::{button::Button, flex::Flex, groupbox::GroupBox, label::Label, text_block::TextBlock, text_field::TextField},
};
use std::{any::Any, cell::Cell, rc::Rc};

#[test]
fn toolbar_recipe_outputs_direct_children_placement_and_reserved_roots() {
    use halcyon::{
        core::composition::{panel, toolbar, toolbar_group},
        widgets::{
            panel::Panel,
            scroll_area::ScrollArea,
            toolbar::{Toolbar, ToolbarGroup},
        },
    };
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let borrowed = String::from("Borrowed group caption");
        let (bar, ((group, (label,)), direct)) = mount(
            &mut tree,
            root,
            toolbar(
                Toolbar::new().with_axis(axis),
                (
                    toolbar_group(
                        ToolbarGroup::with_axis(axis),
                        build(|scope| {
                            let h = scope.mount(widget(Label::new(&borrowed)).capture())?;
                            Ok((h,))
                        }),
                    )
                    .capture()
                    .with_z_order(7),
                    widget(Button::with_text("Direct")).capture(),
                ),
            )
            .with_flex(FlexParams::fixed(31.0))
            .with_z_order(-2)
            .capture()
            .with_flex(FlexParams::fixed(47.0))
            .with_z_order(3),
        )
        .unwrap();
        let b = tree.resolve_widget(&bar).unwrap();
        let scroll = tree.children(b)[0];
        let strip = tree.children(scroll)[0];
        let g = tree.resolve_widget(&group).unwrap();
        assert_eq!(tree.children(b), [scroll]);
        assert_eq!(tree.node(scroll).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap().content(), strip);
        assert_eq!(tree.children(strip), [g, tree.resolve_widget(&direct).unwrap()]);
        assert_eq!(tree.children(g), [tree.resolve_widget(&label).unwrap()]);
        assert_eq!(tree.node(b).unwrap().flex, FlexParams::fixed(47.0));
        assert_eq!(tree.node(b).unwrap().z_order, 3);
        assert_eq!(tree.node(g).unwrap().z_order, 7);
        let (surface, (nested, ())) = mount(&mut tree, root, panel(toolbar(Toolbar::new().with_axis(axis), toolbar_children()).capture())).unwrap();
        let p = tree.resolve_widget(&surface).unwrap();
        let n = tree.resolve_widget(&nested).unwrap();
        assert_eq!(tree.read_widget(&surface, |p: &Panel| p.child).unwrap(), n);
        assert_eq!(tree.children(p), [n]);
        let (pane, ((left, ()), (right, ()))) =
            mount(&mut tree, root, split_pane(axis, toolbar(Toolbar::new(), ()).capture(), toolbar_group(ToolbarGroup::new(), ()).capture()).capture())
                .unwrap();
        assert_eq!(tree.children(tree.resolve_widget(&pane).unwrap()), [tree.resolve_widget(&left).unwrap(), tree.resolve_widget(&right).unwrap()]);
        let () = mount(&mut tree, root, toolbar_group(ToolbarGroup::with_axis(axis), ())).unwrap();
    }
    fn toolbar_children() -> impl halcyon::core::composition::Children<Output = ()> {
        ()
    }
}

#[test]
fn toolbar_recipe_complete_replacement_prepares_before_retiring_and_cleans_failed_candidate() {
    use halcyon::{
        core::composition::{toolbar, toolbar_group},
        widgets::toolbar::{Toolbar, ToolbarGroup},
    };
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let original = External::new();
    let life = (original.mounts.clone(), original.unmounts.clone(), original.drops.clone());
    let (owner, (pinned, (slot, (previous, (probe,))))) = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            (
                widget(Button::with_text("Persistent pinned")).capture(),
                flex(Flex::column(), build(|scope| scope.mount(toolbar(Toolbar::new(), (widget(original).capture(),)).capture()))).capture(),
            ),
        )
        .capture(),
    )
    .unwrap();
    let count = tree.node_count();
    let pinned_node = tree.resolve_widget(&pinned).unwrap();
    let partial = External::new();
    let partial_life = (partial.mounts.clone(), partial.unmounts.clone(), partial.drops.clone());
    let failure = replace_single_child(
        &mut tree,
        &owner,
        &slot,
        &previous,
        toolbar(
            Toolbar::new(),
            build(|scope| -> Result<(), MountError> {
                assert_eq!(life.1.get(), 0);
                scope.mount(widget(partial).capture())?;
                assert_eq!(life.1.get(), 0);
                Err(MountError::WrongPhase)
            }),
        )
        .capture(),
    );
    assert!(matches!(failure, Err(ReplaceError::Mount(MountError::WrongPhase))));
    assert_eq!(tree.node_count(), count);
    assert!(tree.resolve_widget(&previous).is_ok() && tree.resolve_widget(&probe).is_ok());
    assert_eq!((life.0.get(), life.1.get(), life.2.get()), (1, 0, 0));
    assert_eq!((partial_life.0.get(), partial_life.1.get(), partial_life.2.get()), (1, 1, 1));
    let (next, (group, (label,))) = replace_single_child(
        &mut tree,
        &owner,
        &slot,
        &previous,
        toolbar(
            Toolbar::new().with_axis(Axis::Vertical),
            build(|scope| {
                assert_eq!(life.1.get(), 0);
                scope.mount(
                    toolbar_group(ToolbarGroup::with_axis(Axis::Vertical), (widget(Label::new("Complete successor")).capture(),))
                        .with_z_order(2)
                        .capture()
                        .with_z_order(6),
                )
            }),
        )
        .capture(),
    )
    .unwrap();
    assert_eq!((life.0.get(), life.1.get(), life.2.get()), (1, 1, 1));
    assert_eq!(tree.resolve_widget(&previous), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&probe), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&pinned), Ok(pinned_node));
    assert_eq!(tree.children(tree.resolve_widget(&slot).unwrap()), [tree.resolve_widget(&next).unwrap()]);
    assert_eq!(tree.node(tree.resolve_widget(&group).unwrap()).unwrap().z_order, 6);
    assert_eq!(tree.read_widget(&label, |l| l.text.clone()).unwrap(), "Complete successor");
}

fn document_tabs_entries(ids: &[u32]) -> halcyon::widgets::TabEntries {
    halcyon::widgets::TabEntries::try_new(
        ids.iter()
            .map(|id| halcyon::widgets::TabEntry::new(halcyon::widgets::TabId(*id), "Repeated caption"))
            .collect(),
    )
    .unwrap()
}

#[test]
fn document_tabs_live_drag_keeps_current_declared_members_until_checked_projection() {
    use halcyon::{
        core::{
            app::build_scene_with_appearance,
            composition::document_tabs,
            event::{InteractionDomainId, InteractionDomains, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WindowId},
            event_router::EventRouter,
            input_fusion::InputFusion,
            layout_transition::ActiveLayoutTransitions,
            math::{Point, Size},
            scene::SceneNode,
            theme::Theme,
            transition::TransitionLayer,
        },
        model::tab_bar::{tab_bar_sink, tab_reorder_sink},
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        widgets::{TabBar, TabId},
    };
    use std::time::{Duration, Instant};
    fn text_and_members(nodes: &[SceneNode], captions: &mut Vec<(String, u32)>, members: &mut Vec<()>) {
        for node in nodes {
            match node {
                SceneNode::Text(n) => captions.push((n.text.clone(), n.z_index)),
                SceneNode::RetainedFragment(n) => {
                    if n.control_subtree_member.is_some() {
                        members.push(());
                    }
                    text_and_members(&n.children, captions, members);
                }
                SceneNode::Clip(n) => text_and_members(&n.children, captions, members),
                SceneNode::Scroll(n) => text_and_members(&n.children, captions, members),
                SceneNode::Layer(n) => text_and_members(&n.children, captions, members),
                _ => {}
            }
        }
    }
    let selection = tab_bar_sink();
    let reorder = tab_reorder_sink();
    let mut bar = TabBar::new(selection.clone()).with_reorder_sink(reorder.clone());
    bar.set_entries(document_tabs_entries(&[1, 2]));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut strip =
        mount(&mut tree, root, document_tabs(bar, vec![(TabId(1), Button::with_text("Close one")), (TabId(2), Button::with_text("Close two"))]).unwrap())
            .unwrap();
    let viewport = tree.children(root)[0];
    let selector = tree.children(viewport)[0];
    let handles = [strip.close_handle(TabId(1)).unwrap(), strip.close_handle(TabId(2)).unwrap()];
    let nodes = handles.each_ref().map(|h| tree.resolve_widget(h).unwrap());
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut ticker = halcyon::core::app::EngineTicker::new(Instant::now());
    let mut transitions = TransitionLayer::new();
    let mut layouts = ActiveLayoutTransitions::new();
    let theme = Theme::light();
    let icons = halcyon::core::icons::builtin_registry();
    let mut triggers = Vec::new();
    let mut domains = InteractionDomains::new();
    ticker.begin_frame();
    build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(700.0, 100.0)),
        &theme,
        &mut text,
        &icons,
        0,
        0.0,
        &mut transitions,
        &mut layouts,
        None,
        1.0,
        None,
        None,
        false,
        &mut triggers,
        None,
        &domains,
        WindowId::PRIMARY,
    );
    let rect = tree.get_absolute_paint_rect(selector).unwrap();
    let from = Point::new(rect.x + 10.25, rect.center().y);
    let to = tree.get_absolute_paint_rect(nodes[1]).unwrap().center();
    let mut router = EventRouter::new();
    let mut fusion = InputFusion::new();
    let mut bindings = BindingRegistry::new();
    let mut now = Instant::now();
    let mut deliver = |tree: &mut WidgetTree, raw: RawInputEvent| {
        let mut events = Vec::new();
        fusion.process_raw_with_gesture_sessions(raw, InteractionDomainId::PRIMARY, &mut domains.primary_state_mut().gesture_registry, tree, None, &mut events);
        fusion.flush_with_gesture_sessions(&mut events);
        for event in events {
            router.route_session_input_event(tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
        }
    };
    deliver(
        &mut tree,
        RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time:      now,
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
            state:     RawButtonState::Pressed,
            position:  from,
        },
    );
    for position in [to, Point::new(to.x + 0.5, to.y)] {
        now += Duration::from_millis(16);
        deliver(
            &mut tree,
            RawInputEvent::PointerMoved {
                window_id: WindowId::PRIMARY,
                time: now,
                device: PointerDevice::Mouse,
                position,
                delta: (position.x - from.x, 0.0),
            },
        );
    }
    assert!(selection.take().is_none() && reorder.take().is_none());
    let mut entries = document_tabs_entries(&[1, 2]).entries().to_vec();
    entries[0].label = "Current source".into();
    strip
        .project(&mut tree, halcyon::widgets::TabEntries::try_new(entries).unwrap(), &[TabId(1), TabId(2)], Vec::new())
        .unwrap();
    assert_eq!(tree.children(selector), nodes);
    drop(deliver);
    ticker.begin_frame();
    let retained = build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(700.0, 100.0)),
        &theme,
        &mut text,
        &icons,
        16,
        0.0,
        &mut transitions,
        &mut layouts,
        None,
        1.0,
        None,
        None,
        true,
        &mut triggers,
        None,
        &domains,
        WindowId::PRIMARY,
    );
    ticker.begin_frame();
    let fresh = build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(700.0, 100.0)),
        &theme,
        &mut text,
        &icons,
        32,
        0.0,
        &mut transitions,
        &mut layouts,
        None,
        1.0,
        None,
        None,
        true,
        &mut triggers,
        None,
        &domains,
        WindowId::PRIMARY,
    );
    for (scene_name, scene) in [("current", &retained), ("stationary", &fresh)] {
        let (mut captions, mut members) = (Vec::new(), Vec::new());
        text_and_members(&scene.root, &mut captions, &mut members);
        assert_eq!(captions.iter().filter(|(label, z)| label == "Current source" && *z == 30).count(), 1);
        assert_eq!(captions.iter().filter(|(label, _)| label == "Close one").count(), 1, "{scene_name}: {captions:?}");
        assert_eq!(captions.iter().filter(|(label, _)| label == "Close two").count(), 1, "{scene_name}: {captions:?}");
        assert_eq!(members.len(), 3, "{scene_name}: two ordinary opaque memberships and the single current lift wrapper");
    }
    for handle in &handles {
        assert!(tree.resolve_widget(handle).is_ok());
    }
    let mut events = Vec::new();
    now += Duration::from_millis(16);
    fusion.process_raw_with_gesture_sessions(
        RawInputEvent::PointerButton {
            window_id: WindowId::PRIMARY,
            time:      now,
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
            state:     RawButtonState::Released,
            position:  to,
        },
        InteractionDomainId::PRIMARY,
        &mut domains.primary_state_mut().gesture_registry,
        &tree,
        None,
        &mut events,
    );
    fusion.flush_with_gesture_sessions(&mut events);
    for event in events {
        router.route_session_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
    }
    let request = reorder.take().expect("one typed owner reorder at release");
    assert_eq!((request.dragged, request.before, request.order), (TabId(1), None, vec![TabId(1), TabId(2)]));
    assert!(reorder.take().is_none() && selection.take().is_none());
    strip
        .project(&mut tree, document_tabs_entries(&[2, 1]), &[TabId(2), TabId(1)], Vec::new())
        .unwrap();
    ticker.begin_frame();
    build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(700.0, 100.0)),
        &theme,
        &mut text,
        &icons,
        48,
        0.0,
        &mut transitions,
        &mut layouts,
        None,
        1.0,
        None,
        None,
        false,
        &mut triggers,
        None,
        &domains,
        WindowId::PRIMARY,
    );
    assert_eq!(tree.children(selector), [nodes[1], nodes[0]]);
    for handle in &handles {
        let node = tree.resolve_widget(handle).unwrap();
        let rect = tree.get_absolute_paint_rect(node).unwrap();
        assert_eq!(tree.hit_test(rect.center().x, rect.center().y).unwrap().widget_id, tree.widget_id_for_node(node).unwrap());
    }
}

#[test]
fn document_tabs_projection_preserves_mounts_state_and_actual_tab_traversal_order() {
    use halcyon::{
        core::{composition::document_tabs, event::InteractionDomainState, event_router::EventRouter},
        model::tab_bar::tab_bar_sink,
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::actions::ActionId,
        widgets::{TabBar, TabId},
    };
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut bar = TabBar::new(tab_bar_sink()).with_axis(axis);
        bar.set_entries(document_tabs_entries(&[1, 2, 3]));
        let mut strip = mount(
            &mut tree,
            root,
            document_tabs(
                bar,
                vec![
                    (TabId(3), Button::with_text("3")),
                    (TabId(1), Button::with_text("1")),
                    (TabId(2), Button::with_text("2").with_enabled(false)),
                ],
            )
            .unwrap(),
        )
        .unwrap();
        let viewport = tree.children(root)[0];
        let selector = tree.children(viewport)[0];
        assert_eq!(tree.children(root), [viewport]);
        let handles: Vec<_> = (1..=3).map(|id| strip.close_handle(TabId(id)).unwrap()).collect();
        let old_nodes: Vec<_> = handles.iter().map(|handle| tree.resolve_widget(handle).unwrap()).collect();
        assert_eq!(tree.children(selector), old_nodes);
        let snapshot = tree.node_count();
        assert!(
            strip
                .project(&mut tree, document_tabs_entries(&[3, 1, 2]), &[TabId(2), TabId(3), TabId(1)], Vec::new())
                .unwrap()
                .is_empty()
        );
        assert_eq!(tree.node_count(), snapshot);
        assert_eq!(tree.children(selector), [old_nodes[2], old_nodes[0], old_nodes[1]]);
        assert!(!tree.read_widget(&handles[1], Button::is_enabled).unwrap());
        for (index, handle) in handles.iter().enumerate() {
            assert_eq!(strip.close_handle(TabId(index as u32 + 1)).as_ref(), Some(handle));
            assert_eq!(tree.parent(tree.resolve_widget(handle).unwrap()), Some(selector));
        }
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        state.focus_manager.rebuild_focus_chain(&tree, root);
        let mut text = FontManagerTextEngine::new();
        let selector_owner = tree.widget_id_for_node(selector).unwrap();
        router.request_focus_for_widget(&mut tree, selector_owner, &mut state);
        assert!(router.handle_engine_action(&mut tree, ActionId::FOCUS_NEXT, Some(root), &mut state, &mut text, None));
        assert_eq!(state.focus_manager.focused(), tree.widget_id_for_node(old_nodes[2]));
        assert!(router.handle_engine_action(&mut tree, ActionId::FOCUS_NEXT, Some(root), &mut state, &mut text, None));
        assert_eq!(state.focus_manager.focused(), tree.widget_id_for_node(old_nodes[0]));
        strip
            .project(&mut tree, document_tabs_entries(&[3, 1, 2]), &[TabId(3), TabId(1)], Vec::new())
            .unwrap();
        assert_eq!(tree.resolve_widget(&handles[1]), Err(WidgetAccessError::RetiredMount));
        let new = strip
            .project(&mut tree, document_tabs_entries(&[3, 1, 2]), &[TabId(3), TabId(1), TabId(2)], vec![(TabId(2), Button::with_text("fresh"))])
            .unwrap();
        assert_eq!(new.len(), 1);
        assert_ne!(new[0].1, handles[1]);
        assert_eq!(tree.resolve_widget(&new[0].1), Ok(old_nodes[1]), "same recycled slot has a fresh concrete mount");
        assert_eq!(tree.resolve_widget(&handles[1]), Err(WidgetAccessError::RetiredMount));
        assert!(tree.read_widget(&new[0].1, Button::is_enabled).unwrap());
    }
}

#[test]
fn document_tabs_complete_set_topology_phase_and_stale_refusal_are_atomic() {
    use halcyon::{
        core::composition::{DocumentTabsError, document_tabs},
        model::tab_bar::tab_bar_sink,
        widgets::{TabBar, TabId},
    };
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut bar = TabBar::new(tab_bar_sink());
    bar.set_entries(document_tabs_entries(&[1, 2]));
    assert!(matches!(
        document_tabs(bar, vec![(TabId(1), Button::with_text("a")), (TabId(1), Button::with_text("b"))]),
        Err(DocumentTabsError::DuplicateClose(TabId(1)))
    ));
    let mut bar = TabBar::new(tab_bar_sink());
    bar.set_entries(document_tabs_entries(&[1, 2]));
    let mut strip = mount(&mut tree, root, document_tabs(bar, vec![(TabId(1), Button::with_text("Close"))]).unwrap()).unwrap();
    let handle = strip.close_handle(TabId(1)).unwrap();
    let viewport = tree.children(root)[0];
    let selector = tree.children(viewport)[0];
    let children = tree.children(selector);
    assert_eq!(
        strip
            .project(&mut tree, document_tabs_entries(&[1, 2]), &[TabId(1), TabId(2)], Vec::new())
            .unwrap_err(),
        DocumentTabsError::NewRolesMismatch
    );
    assert_eq!(
        strip
            .project(&mut tree, document_tabs_entries(&[1, 2]), &[TabId(1), TabId(1)], Vec::new())
            .unwrap_err(),
        DocumentTabsError::DuplicateClose(TabId(1))
    );
    assert_eq!(strip.project(&mut tree, document_tabs_entries(&[1, 2]), &[TabId(7)], Vec::new()).unwrap_err(), DocumentTabsError::UnknownEntry(TabId(7)));
    assert_eq!(tree.children(selector), children);
    {
        let _phase = LayoutAuthorityGuard::enter();
        assert!(matches!(
            strip.project(&mut tree, document_tabs_entries(&[1]), &[], Vec::new()),
            Err(DocumentTabsError::Access(WidgetAccessError::WrongPhase))
        ));
    }
    let foreign = &mut WidgetTree::new();
    assert!(matches!(strip.set_active_tab(foreign, Some(TabId(1))), Err(DocumentTabsError::Access(WidgetAccessError::WrongTree))));
    let unexpected = tree.add_child(selector, Box::new(Label::new("foreign chrome")), None, 0);
    assert!(matches!(strip.project(&mut tree, document_tabs_entries(&[1]), &[], Vec::new()), Err(DocumentTabsError::InvalidTopology)));
    assert_eq!(tree.children(selector), [children[0], unexpected]);
    tree.remove_node(unexpected);
    tree.remove_node(viewport);
    let replacement = tree.add_child(root, Box::new(Button::with_text("replacement")), None, 0);
    assert!(matches!(strip.project(&mut tree, document_tabs_entries(&[1]), &[], Vec::new()), Err(DocumentTabsError::Access(WidgetAccessError::RetiredMount))));
    assert_eq!(tree.resolve_widget(&handle), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.children(root), [replacement]);
}

#[test]
fn document_tabs_recipe_enclosing_refusal_cleans_only_new_candidates() {
    use halcyon::{
        core::composition::document_tabs,
        model::tab_bar::tab_bar_sink,
        widgets::{TabBar, TabId},
    };
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let existing = mount(&mut tree, root, widget(Label::new("existing")).capture()).unwrap();
    let mut bar = TabBar::new(tab_bar_sink());
    bar.set_entries(document_tabs_entries(&[1]));
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("refuse capture"));
    let mut candidate = None;
    let result = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            build(|scope| {
                let strip = scope.mount(document_tabs(bar, vec![(TabId(1), Button::with_text("Close"))]).unwrap())?;
                candidate = strip.close_handle(TabId(1));
                scope.mount(widget(bad).capture())
            }),
        ),
    );
    assert!(matches!(result, Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
    assert_eq!(tree.children(root), [tree.resolve_widget(&existing).unwrap()]);
    assert_eq!(tree.resolve_widget(&candidate.unwrap()), Err(WidgetAccessError::RetiredMount));
}

use halcyon::{
    core::scroll_link::ScrollAxis,
    engines::hierarchical::NodeMeta,
    widgets::{
        console::{Console, ConsoleBody, ConsoleConfig, ConsoleOverflowMode},
        list_view::{ListView, ListViewBody, ListViewFooter},
        property_editor::{PropertyEditor, PropertyEditorBody, PropertyEditorFooter},
        scroll_area::ScrollArea,
        split_pane::{SplitPaneDividerVisibility, SplitPaneInteractionPolicy, SplitPanePlacement, SplitPaneSide},
        tabular_view::{
            column::{Column, ColumnId, ColumnModel},
            data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
            row::RowId,
            view_config::{ViewConfigKey, ViewConfigStore},
        },
        tree_view::{TreeView, TreeViewBody, TreeViewFooter},
    },
};

#[test]
fn form_field_outputs_and_feedback_preserve_live_control_state() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let () = mount(&mut tree, root, form_field("Plain", widget(Label::new("Body"))).with_help("")).unwrap();
    let plain = tree.children(root)[0];
    assert_eq!(tree.children(plain).len(), 2, "plain fields have no hidden help or feedback block");
    let changes = Rc::new(Cell::new(0));
    let observed = changes.clone();
    let mut field = TextField::new().with_text("Draft");
    field.set_on_change(move |_| observed.set(observed.get() + 1));
    let (input, feedback): (WidgetHandle<TextField>, FormFieldFeedback) = mount(
        &mut tree,
        root,
        form_field("Name", widget(field).with_flex(FlexParams::fixed(30.0)).capture())
            .with_help("A short instruction")
            .with_spacing(3.0)
            .with_align_items(Alignment::Stretch)
            .with_flex(FlexParams::flexible(2.0))
            .with_feedback("")
            .with_error_size(12.0),
    )
    .unwrap();
    let input_node = tree.resolve_widget(&input).unwrap();
    let field_root = tree.parent(input_node).unwrap();
    assert_eq!(tree.get_flex(field_root), FlexParams::flexible(2.0));
    assert_eq!(tree.get_flex(input_node), FlexParams::fixed(30.0));
    let children = tree.children(field_root).to_vec();
    assert_eq!(children.len(), 4);
    assert_eq!(children[1], input_node);
    let message = tree.widget_handle::<TextBlock>(children[3]).unwrap();
    for node in [children[2], children[3]] {
        let block = tree.node(node).unwrap().widget();
        assert!(!block.hit_testable() && !block.focusable() && !block.capture_eligible());
    }
    let peer = mount(&mut tree, root, form_field("Name", widget(TextField::new().with_text("Peer")).capture())).unwrap();
    tree.set_text_field_text(&input, "Edited λ").unwrap();
    tree.update_widget(&input, |input, _| input.select_all()).unwrap();
    let snapshot = |tree: &WidgetTree| {
        tree.read_widget(&input, |input| {
            let state = input.capture_edit_handoff().unwrap();
            (state.text().to_owned(), state.cursor_byte(), state.selection_anchor_byte(), state.selection_head_byte(), input.text().as_ptr() as usize)
        })
        .unwrap()
    };
    let before = snapshot(&tree);
    assert_eq!((before.2, before.3), (0, "Edited λ".len()));
    let clean = |tree: &mut WidgetTree| {
        let nodes: Vec<_> = tree.iter_nodes().map(|(node, _)| node).collect();
        for node in nodes {
            let node = tree.node_mut(node).unwrap();
            node.dirty_layout = false;
            node.dirty_paint = false;
            node.dirty_composition = false;
        }
    };
    clean(&mut tree);
    assert_eq!(feedback.set_error(&mut tree, ""), Ok(false));
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint));
    let error = String::from("An app error λ");
    let buffer = error.as_ptr() as usize;
    assert_eq!(feedback.set_error(&mut tree, error), Ok(true));
    assert_eq!(tree.read_widget(&message, |block| block.text().as_ptr() as usize), Ok(buffer));
    assert!(tree.node(children[3]).unwrap().dirty_layout && tree.node(children[3]).unwrap().dirty_paint);
    assert!(!tree.node(input_node).unwrap().dirty_layout && !tree.node(tree.resolve_widget(&peer).unwrap()).unwrap().dirty_paint);
    assert_eq!(snapshot(&tree), before);
    clean(&mut tree);
    assert_eq!(feedback.set_error(&mut tree, String::from("An app error λ")), Ok(false));
    assert_eq!(tree.read_widget(&message, |block| block.text().as_ptr() as usize), Ok(buffer));
    assert!(tree.iter_nodes().all(|(_, node)| !node.dirty_layout && !node.dirty_paint));
    assert_eq!(feedback.set_error(&mut tree, ""), Ok(true));
    assert_eq!(tree.read_widget(&message, |block| block.text().to_owned()), Ok(String::new()));
    assert_eq!(snapshot(&tree), before);
    assert_eq!(tree.read_widget(&peer, |peer| peer.text().to_owned()).unwrap(), "Peer");
    assert_eq!(changes.get(), 0);
    drop(feedback.clone());
    assert_eq!(tree.resolve_widget(&input), Ok(input_node));
}

#[test]
fn form_field_feedback_refuses_foreign_phase_and_retired_mounts() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (input, old) = mount(&mut tree, root, form_field("Name", widget(TextField::new()).capture()).with_feedback("")).unwrap();
    let peer = mount(&mut tree, root, form_field("Choice", widget(halcyon::widgets::combo_box::ComboBox::simple(vec!["One".into()])).capture())).unwrap();
    let mut foreign = WidgetTree::new();
    assert_eq!(old.set_error(&mut foreign, ""), Err(WidgetAccessError::WrongTree));
    {
        let _phase = LayoutAuthorityGuard::enter();
        assert_eq!(old.set_error(&mut foreign, ""), Err(WidgetAccessError::WrongPhase));
        assert_eq!(old.set_error(&mut tree, ""), Err(WidgetAccessError::WrongPhase));
    }
    {
        let _phase = PaintAuthorityGuard::enter();
        assert_eq!(old.set_error(&mut tree, ""), Err(WidgetAccessError::WrongPhase));
    }
    assert_eq!(old.set_error(&mut tree, ""), Ok(false));
    let field_root = tree.parent(tree.resolve_widget(&input).unwrap()).unwrap();
    let owner = tree.widget_handle::<Flex>(field_root).unwrap();
    remove_mounted_flex(&mut tree, &owner).unwrap();
    let (fresh, current) = mount(&mut tree, root, form_field("Name", widget(TextField::new().with_text("Fresh")).capture()).with_feedback("")).unwrap();
    assert_eq!(old.set_error(&mut tree, ""), Err(WidgetAccessError::RetiredMount));
    assert_eq!(old.set_error(&mut tree, "Late error"), Err(WidgetAccessError::RetiredMount));
    assert_eq!(current.set_error(&mut tree, ""), Ok(false));
    assert_eq!(tree.read_widget(&fresh, |field| field.text().to_owned()).unwrap(), "Fresh");
    assert!(tree.resolve_widget(&peer).is_ok());
}

#[test]
fn form_field_construction_failure_uses_existing_flex_cleanup() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let peer = mount(&mut tree, root, widget(Label::new("Peer")).capture()).unwrap();
    let baseline = tree.node_count();
    let probe = External::new();
    let hooks = probe.mounts.clone();
    {
        let _phase = PaintAuthorityGuard::enter();
        assert!(matches!(mount(&mut tree, NodeId(usize::MAX), form_field("Name", widget(probe).capture()).with_feedback("")), Err(MountError::WrongPhase)));
    }
    assert_eq!(hooks.get(), 0);
    assert!(matches!(mount(&mut tree, NodeId(usize::MAX), form_field("Name", widget(Label::new("Value")))), Err(MountError::ParentMissing { .. })));
    let good = External::new();
    let good_counts = (good.mounts.clone(), good.unmounts.clone(), good.drops.clone());
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("Refused capture"));
    let bad_counts = (bad.mounts.clone(), bad.unmounts.clone(), bad.drops.clone());
    let result = mount(
        &mut tree,
        root,
        form_field("Name", flex(Flex::column(), (widget(good).capture(), widget(bad).capture())))
            .with_help("Help")
            .with_feedback("Error"),
    );
    assert!(matches!(result, Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
    for (mounts, unmounts, drops) in [good_counts, bad_counts] {
        assert_eq!((mounts.get(), unmounts.get(), drops.get()), (1, 1, 1));
    }
    assert_eq!(tree.node_count(), baseline);
    assert_eq!(tree.read_widget(&peer, |peer| peer.text.clone()).unwrap(), "Peer");
}

#[test]
fn desktop_chrome_public_action_appearance_replaces_one_request() {
    use halcyon::{
        core::appearance::ButtonTone,
        model::dialog::DialogHandle,
        prelude::Button,
        widgets::dialog::{Dialog, DialogButton, DialogConfig},
    };

    let mut save = Button::with_text("Save").with_tone(ButtonTone::Primary);
    assert!(!save.set_tone(ButtonTone::Primary));
    assert!(save.set_tone(ButtonTone::Destructive));
    save.use_default_appearance();
    assert!(save.set_tone(ButtonTone::Destructive));

    let config = DialogConfig {
        title:                    "Remove record".into(),
        body:                     "Remove the selected record from this workspace?".into(),
        buttons:                  vec![DialogButton {
            key:        "confirm".into(),
            label:      "Remove".into(),
            is_default: false,
            is_cancel:  false,
        }],
        dismiss_on_escape:        true,
        dismiss_on_outside_click: true,
    };
    assert!(Dialog::new(config, DialogHandle::new()).with_button_tone("confirm", ButtonTone::Danger).is_ok());
}

#[test]
fn desktop_chrome_form_field_messages_wrap_and_follow_current_theme_without_new_targets() {
    use halcyon::{
        core::{
            app::{EngineTicker, build_scene_with_appearance},
            event::{InteractionDomains, WindowId},
            layout_transition::ActiveLayoutTransitions,
            math::Size,
            paint::Color,
            scene::{SceneNode, TextNode},
            theme::Theme,
            transition::TransitionLayer,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    use std::time::Instant;
    fn texts<'a>(nodes: &'a [SceneNode], output: &mut Vec<&'a TextNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => output.push(text),
                SceneNode::RetainedFragment(fragment) => texts(&fragment.children, output),
                SceneNode::Clip(clip) => texts(&clip.children, output),
                SceneNode::Layer(layer) => texts(&layer.children, output),
                SceneNode::Scroll(scroll) => texts(&scroll.children, output),
                _ => {}
            }
        }
    }
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (input, feedback) = mount(
        &mut tree,
        root,
        form_field("Title", widget(TextField::new().with_text("Draft")).capture())
            .with_help("Helpful guidance")
            .with_spacing(3.0)
            .with_align_items(Alignment::Stretch)
            .with_feedback("")
            .with_error_size(12.0),
    )
    .unwrap();
    feedback
        .set_error(&mut tree, "An application supplied message that wraps across several lines at a narrow width.")
        .unwrap();
    let input_node = tree.resolve_widget(&input).unwrap();
    let field_root = tree.parent(input_node).unwrap();
    let message = tree.children(field_root)[3];
    let (stock, _) = mount(
        &mut tree,
        root,
        form_field("Stock caption", widget(TextField::new().with_text("Stock draft")).capture())
            .with_help("Stock help")
            .with_feedback("Stock error"),
    )
    .unwrap();
    let stock_node = tree.resolve_widget(&stock).unwrap();
    let stock_root = tree.parent(stock_node).unwrap();
    let gap = |tree: &WidgetTree, field| {
        let nodes = tree.children(field);
        tree.get_rect(nodes[1]).unwrap().y - tree.get_rect(nodes[0]).unwrap().bottom()
    };
    let mut engine = FontManagerTextEngine::new_with_system_ui();
    let mut frame = |tree: &mut WidgetTree, width: f32, theme: &Theme| {
        EngineTicker::new(Instant::now()).begin_frame();
        build_scene_with_appearance(
            tree,
            root,
            Constraints::tight(Size::new(width, 800.0)),
            theme,
            &mut engine,
            &halcyon::core::icons::builtin_registry(),
            0,
            0.0,
            &mut TransitionLayer::default(),
            &mut ActiveLayoutTransitions::default(),
            None,
            1.0,
            None,
            None,
            false,
            &mut Vec::new(),
            None,
            &InteractionDomains::new(),
            WindowId::PRIMARY,
        )
    };
    let light = Theme::light();
    let scene = frame(&mut tree, 360.0, &light);
    assert_eq!(gap(&tree, stock_root), 0.0);
    let wide = tree.get_absolute_paint_rect(message).unwrap();
    let mut visible = Vec::new();
    texts(&scene.root, &mut visible);
    assert!(
        visible
            .iter()
            .any(|text| !text.text.is_empty() && text.color == light.colors.typography.muted.into())
    );
    assert!(
        visible
            .iter()
            .any(|text| !text.text.is_empty() && text.color == light.colors.semantic.error.into() && text.font_size == 12.0)
    );
    let dark = Theme::dark();
    let scene = frame(&mut tree, 120.0, &dark);
    assert_eq!(gap(&tree, stock_root), 4.0);
    assert_eq!(gap(&tree, field_root), 3.0);
    let narrow = tree.get_absolute_paint_rect(message).unwrap();
    assert!(narrow.width.is_finite() && narrow.height.is_finite() && narrow.width <= 120.0 && narrow.height > wide.height);
    let mut visible = Vec::new();
    texts(&scene.root, &mut visible);
    assert!(
        visible
            .iter()
            .any(|text| !text.text.is_empty() && text.color == dark.colors.typography.muted.into())
    );
    assert!(
        visible
            .iter()
            .any(|text| !text.text.is_empty() && text.color == Color::from_hex(0xf08078).into() && text.font_size == 12.0)
    );
    for (label, color) in [
        ("Stock caption", dark.colors.typography.secondary),
        ("Stock help", dark.colors.typography.muted),
        ("Stock error", Color::from_hex(0xf08078)),
    ] {
        assert!(
            visible
                .iter()
                .any(|text| text.text == label && text.color == color.into() && text.font_size == 12.0)
        );
    }
    assert_eq!(tree.resolve_widget(&input), Ok(input_node));
    feedback.set_error(&mut tree, "").unwrap();
    let scene = frame(&mut tree, 120.0, &dark);
    let mut visible = Vec::new();
    texts(&scene.root, &mut visible);
    assert!(
        !visible
            .iter()
            .any(|text| !text.text.is_empty() && text.color == Color::from_hex(0xf08078).into() && text.text != "Stock error")
    );
    frame(&mut tree, 360.0, &light);
    assert_eq!(gap(&tree, stock_root), 0.0);
    assert_eq!(tree.resolve_widget(&stock), Ok(stock_node));
    assert_eq!(tree.read_widget(&stock, |field| field.text().to_owned()), Ok("Stock draft".to_owned()));
}

fn configured_tree() -> TreeView {
    let mut view = TreeView::new();
    view.set_tree_data(vec![
        NodeMeta {
            node_id:      1,
            parent_index: None,
            depth:        0,
            has_children: true,
            label:        "Root".into(),
        },
        NodeMeta {
            node_id:      2,
            parent_index: Some(0),
            depth:        1,
            has_children: false,
            label:        "First".into(),
        },
        NodeMeta {
            node_id:      3,
            parent_index: Some(0),
            depth:        1,
            has_children: false,
            label:        "Second".into(),
        },
    ]);
    let name = ColumnId::from_raw(1);
    let mut columns = ColumnModel::new();
    columns.push(Column::with_id(name, 240.0).with_min_width(120.0));
    view.set_columns(columns);
    view.set_tree_column(name);
    view.set_column_title(name, "Name");
    view.set_row_height(27.0);
    view.set_footer_height(17.0);
    view.expand(0);
    view
}

fn tree_topology(tree: &WidgetTree, host: NodeId, axis: ScrollAxis) {
    let children = tree.children(host);
    assert_eq!(children.len(), 2);
    let scroll = tree.node(children[0]).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap();
    assert_eq!(scroll.supported_scroll_axis(), axis);
    assert!(tree.node(children[1]).unwrap().widget().as_any().is::<TreeViewFooter>());
    let body = tree.children(children[0]);
    assert_eq!(body.len(), 1);
    assert_eq!(scroll.content(), body[0]);
    assert!(tree.node(body[0]).unwrap().widget().as_any().is::<TreeViewBody>());
    for internal in [children[0], body[0], children[1]] {
        assert_eq!(tree.node(internal).unwrap().z_order, 0);
        assert_eq!(tree.node(internal).unwrap().flex, FlexParams::default());
    }
}

#[test]
fn tree_view_recipe_installs_closed_roles_with_default_and_explicit_placement() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let missing = NodeId(usize::MAX);
    {
        let _phase = PaintAuthorityGuard::enter();
        assert!(matches!(mount(&mut tree, missing, tree_view(configured_tree()).capture()), Err(MountError::WrongPhase)));
    }
    assert!(matches!(mount(&mut tree, missing, tree_view(configured_tree())), Err(MountError::ParentMissing { .. })));
    assert_eq!(tree.node_count(), 1);

    let (layout, ((), captured)) = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            (
                tree_view(configured_tree()),
                tree_view(configured_tree())
                    .with_horizontal_scrollbar(false)
                    .with_z_order(-1)
                    .with_flex(FlexParams::fixed(60.0))
                    .capture()
                    .with_horizontal_scrollbar(true)
                    .with_z_order(7)
                    .with_flex(FlexParams::flexible(1.0)),
            ),
        )
        .capture(),
    )
    .unwrap();
    let hosts = tree.children(tree.resolve_widget(&layout).unwrap());
    assert_eq!(tree.node_count(), 10, "only the two closed assemblies and their ordinary parents");
    tree_topology(&tree, hosts[0], ScrollAxis::Vertical);
    tree_topology(&tree, hosts[1], ScrollAxis::Both);
    assert_eq!(tree.resolve_widget(&captured), Ok(hosts[1]));
    assert_eq!(tree.node(hosts[0]).unwrap().flex, FlexParams::default());
    assert_eq!(tree.node(hosts[0]).unwrap().z_order, 0);
    assert_eq!(tree.node(hosts[1]).unwrap().flex, FlexParams::flexible(1.0));
    assert_eq!(tree.node(hosts[1]).unwrap().z_order, 7);

    let last = mount(
        &mut tree,
        root,
        tree_view(configured_tree())
            .with_horizontal_scrollbar(true)
            .with_horizontal_scrollbar(false)
            .with_z_order(9)
            .with_z_order(2)
            .with_flex(FlexParams::fixed(31.0))
            .capture(),
    )
    .unwrap();
    let host = tree.resolve_widget(&last).unwrap();
    tree_topology(&tree, host, ScrollAxis::Vertical);
    assert_eq!(tree.node_count(), 14);
    assert_eq!(tree.node(host).unwrap().z_order, 2);
    assert_eq!(tree.node(host).unwrap().flex, FlexParams::fixed(31.0));
    drop(last);
    assert!(tree.node(host).is_some(), "dropping identity does not remove the assembly");
}

#[test]
fn tree_view_recipe_preserves_configured_views_shared_substrate_and_retirement() {
    let left = configured_tree();
    left.hts_mut().set_viewport_height(160.0);
    left.selection_state_mut().selected_keys.insert(2);
    left.selection_state_mut().focus_key = Some(2);
    let shared = left.hts_handle();
    let left_id = left.id();
    let link = left.horizontal_scroll_link();
    link.set(37.0);
    let freeze = left.horizontal_scroll_freeze();
    freeze.set(true);
    let mut right = TreeView::with_hts(shared.clone());
    right.set_header_visible(false);
    right.set_tree_column(ColumnId::from_raw(1));
    right.set_column_title(ColumnId::from_raw(1), "Shared hierarchy");
    right.selection_state_mut().selected_keys.insert(3);
    right.selection_state_mut().focus_key = Some(3);
    let right_id = right.id();
    let rows = shared.borrow_mut().visible_rows().into_iter().map(|row| row.node_id).collect::<Vec<_>>();
    assert_eq!(rows, [1, 2, 3], "the authored root is expanded before installation");

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row()), None, 0);
    let (left, right) = mount(&mut tree, root, flex(Flex::row(), (tree_view(left).capture(), tree_view(right).capture()))).unwrap();
    let left_node = tree.resolve_widget(&left).unwrap();
    let right_node = tree.resolve_widget(&right).unwrap();
    assert_ne!(left_node, right_node);
    assert_ne!(left_id, right_id);
    assert_eq!(tree.read_widget(&left, Widget::id), Ok(left_id));
    assert_eq!(tree.read_widget(&right, Widget::id), Ok(right_id));
    for handle in [&left, &right] {
        assert!(tree.read_widget(handle, |view| Rc::ptr_eq(&view.hts_handle(), &shared)).unwrap());
        assert_eq!(tree.read_widget(handle, |view| view.hts().row_height()), Ok(27.0));
        assert_eq!(tree.read_widget(handle, |view| view.hts_mut().visible_rows().into_iter().map(|row| row.node_id).collect::<Vec<_>>()), Ok(rows.clone()));
    }
    assert!(tree.read_widget(&left, TreeView::header_visible).unwrap());
    assert!(!tree.read_widget(&right, TreeView::header_visible).unwrap());
    assert_eq!(tree.read_widget(&left, |view| view.horizontal_scroll_link().get()), Ok(37.0));
    assert_eq!(tree.read_widget(&right, |view| view.horizontal_scroll_link().get()), Ok(0.0));
    assert!(tree.read_widget(&left, |view| Rc::ptr_eq(&view.horizontal_scroll_freeze(), &freeze)).unwrap());
    assert_eq!(tree.read_widget(&left, |view| (view.selection_state().focus_key, view.selection_state().selected_keys.clone())), Ok((Some(2), [2].into())));
    assert_eq!(tree.read_widget(&right, |view| (view.selection_state().focus_key, view.selection_state().selected_keys.clone())), Ok((Some(3), [3].into())));

    tree.remove_node(left_node);
    assert_eq!(tree.resolve_widget(&left), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&right), Ok(right_node));
    assert_eq!(tree.read_widget(&right, Widget::id), Ok(right_id));
    assert!(tree.read_widget(&right, |view| Rc::ptr_eq(&view.hts_handle(), &shared)).unwrap());
    assert_eq!(tree.read_widget(&right, |view| view.selection_state().focus_key), Ok(Some(3)));
    tree_topology(&tree, right_node, ScrollAxis::Vertical);
}

#[test]
fn tree_view_recipe_captures_original_body_and_rejects_recycled_slots() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let first = mount(
        &mut tree,
        root,
        tree_view(configured_tree())
            .with_horizontal_scrollbar(false)
            .with_z_order(-1)
            .with_flex(FlexParams::fixed(60.0))
            .capture_with_body()
            .with_horizontal_scrollbar(true)
            .with_z_order(7)
            .with_flex(FlexParams::fixed(180.0)),
    )
    .unwrap();
    let second = mount(&mut tree, root, tree_view(configured_tree()).capture_with_body()).unwrap();

    let first_host = tree.resolve_widget(first.handle()).unwrap();
    let first_body = first.body_node(&tree).unwrap();
    let second_host = tree.resolve_widget(second.handle()).unwrap();
    let second_body = second.body_node(&tree).unwrap();
    assert_eq!(tree.children(root), [first_host, second_host]);
    assert_ne!(first_body, second_body);
    assert_eq!(tree.node_count(), 9);
    for (host, body, axis) in [(first_host, first_body, ScrollAxis::Both), (second_host, second_body, ScrollAxis::Vertical)] {
        tree_topology(&tree, host, axis);
        let scroll = tree.children(host)[0];
        assert_eq!(tree.children(scroll), [body]);
    }

    assert_eq!(tree.node(first_host).unwrap().z_order, 7);
    assert_eq!(tree.node(first_host).unwrap().flex, FlexParams::fixed(180.0));
    assert_eq!(tree.node(second_host).unwrap().flex, FlexParams::default());
    assert_eq!(second.body_node(&WidgetTree::new()), Err(WidgetAccessError::WrongTree));

    tree.remove_node(first_host);
    assert_eq!(first.body_node(&tree), Err(WidgetAccessError::RetiredMount));
    let replacement = mount(&mut tree, root, tree_view(configured_tree()).capture_with_body()).unwrap();
    let replacement_host = tree.resolve_widget(replacement.handle()).unwrap();
    let replacement_body = replacement.body_node(&tree).unwrap();
    assert!(tree.node(first_host).is_some(), "the original host slot was recycled");
    assert!(tree.node(first_body).is_some(), "the original body slot was recycled");
    assert_eq!(tree.resolve_widget(first.handle()), Err(WidgetAccessError::RetiredMount));
    assert_eq!(first.body_node(&tree), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(second.handle()), Ok(second_host));
    assert_eq!(second.body_node(&tree), Ok(second_body));
    assert_eq!(tree.children(tree.children(replacement_host)[0]), [replacement_body]);
    assert_eq!(tree.node_count(), 9);
}

struct ListSource(Vec<RowId>);
impl DataSource for ListSource {
    fn row_ids(&self) -> &[RowId] {
        &self.0
    }
    fn extent(&self) -> Extent {
        Extent::Exact(self.0.len())
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }
    fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::String("ordinary value".into()))
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}
fn configured_list() -> ListView<ListSource> {
    let mut list = ListView::new(ListSource((0..3).map(|_| RowId::new()).collect()));
    list.add_column("Value", 240.0);
    list.set_footer_height(17.0);
    list
}

fn list_topology(tree: &WidgetTree, host: NodeId, axis: ScrollAxis) -> NodeId {
    let children = tree.children(host);
    assert_eq!(children.len(), 2);
    let scroll = tree.node(children[0]).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap();
    assert_eq!(scroll.supported_scroll_axis(), axis);
    assert!(tree.node(children[1]).unwrap().widget().as_any().is::<ListViewFooter<ListSource>>());
    let body = tree.children(children[0]);
    assert_eq!(body.len(), 1);
    assert_eq!(scroll.content(), body[0]);
    assert!(tree.node(body[0]).unwrap().widget().as_any().is::<ListViewBody<ListSource>>());
    for internal in [children[0], body[0], children[1]] {
        assert_eq!(tree.node(internal).unwrap().z_order, 0);
        assert_eq!(tree.node(internal).unwrap().flex, FlexParams::default());
    }
    body[0]
}

#[test]
fn list_view_recipes_install_exact_closed_roles_with_default_and_explicit_placement() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (layout, ((), captured)) = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            (
                list_view(configured_list()),
                list_view(configured_list())
                    .with_horizontal_scrollbar(false)
                    .with_z_order(-1)
                    .with_flex(FlexParams::fixed(60.0))
                    .capture()
                    .with_horizontal_scrollbar(true)
                    .with_z_order(7)
                    .with_flex(FlexParams::flexible(1.0)),
            ),
        )
        .capture(),
    )
    .unwrap();
    let layout = tree.resolve_widget(&layout).unwrap();
    let hosts = tree.children(layout);
    assert_eq!(tree.node_count(), 10, "no extra runtime/layout nodes");
    list_topology(&tree, hosts[0], ScrollAxis::Vertical);
    let body = list_topology(&tree, hosts[1], ScrollAxis::Both);
    assert_eq!(tree.resolve_widget(captured.handle()), Ok(hosts[1]));
    assert_eq!(captured.body_node(&tree), Ok(body));
    assert_eq!(tree.read_widget(captured.handle(), ListView::row_count), Ok(3));
    assert_eq!(tree.node(hosts[0]).unwrap().flex, FlexParams::default());
    assert_eq!(tree.node(hosts[0]).unwrap().z_order, 0);
    assert_eq!(tree.node(hosts[1]).unwrap().flex, FlexParams::flexible(1.0));
    assert_eq!(tree.node(hosts[1]).unwrap().z_order, 7);

    // The uncaptured builders use the same path and last-call rules too.
    mount(
        &mut tree,
        root,
        list_view(configured_list())
            .with_horizontal_scrollbar(true)
            .with_horizontal_scrollbar(false)
            .with_z_order(9)
            .with_z_order(2)
            .with_flex(FlexParams::fixed(31.0)),
    )
    .unwrap();
    let host = tree.children(root)[1];
    list_topology(&tree, host, ScrollAxis::Vertical);
    assert_eq!(tree.node(host).unwrap().z_order, 2);
    assert_eq!(tree.node(host).unwrap().flex, FlexParams::fixed(31.0));
}

#[test]
fn list_view_mounts_are_independent_and_reject_retired_original_host_before_live_body() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (left, right) = mount(
        &mut tree,
        root,
        flex(Flex::row(), build(|scope| Ok((scope.mount(list_view(configured_list()).capture())?, scope.mount(list_view(configured_list()).capture())?)))),
    )
    .unwrap();
    let left_node = tree.resolve_widget(left.handle()).unwrap();
    let body = left.body_node(&tree).unwrap();
    // This existing pre-layout replacement API retires the host even when the
    // old body slot still exists. It is not a new supported role-rewiring path.
    let body_handle = tree.widget_handle::<ListViewBody<ListSource>>(body).unwrap();
    tree.replace_widget_only(left_node, Box::new(configured_list()));
    assert_eq!(tree.resolve_widget(&body_handle), Ok(body));
    assert_eq!(left.body_node(&tree), Err(WidgetAccessError::RetiredMount));
    tree.remove_node(left_node);
    let replacement = mount(&mut tree, root, list_view(configured_list()).capture()).unwrap();
    assert!(replacement.body_node(&tree).is_ok());
    assert_eq!(tree.resolve_widget(left.handle()), Err(WidgetAccessError::RetiredMount));
    assert_eq!(left.body_node(&tree), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.read_widget(right.handle(), ListView::row_count), Ok(3));
    assert!(right.body_node(&tree).is_ok());
    let mut other = WidgetTree::new();
    other.create_root(Box::new(Flex::column()), None, 0);
    assert!(right.body_node(&other).is_err());
}

#[test]
fn list_view_recipe_does_not_finalize_config_or_mutate_on_phase_and_parent_refusal() {
    struct Store(Rc<Cell<usize>>);
    impl ViewConfigStore for Store {
        fn load(&self, _: &ViewConfigKey) -> Option<serde_json::Value> {
            self.0.set(self.0.get() + 1);
            None
        }
        fn save(&self, _: &ViewConfigKey, _: &serde_json::Value) {}
        fn clear(&self, _: &ViewConfigKey) {}
    }
    let loads = Rc::new(Cell::new(0));
    let configured = || configured_list().with_view_id("recipe-test").with_config_store(Box::new(Store(loads.clone())));
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let missing = NodeId(usize::MAX);
    {
        let _phase = PaintAuthorityGuard::enter();
        assert!(matches!(mount(&mut tree, missing, list_view(configured()).capture()), Err(MountError::WrongPhase)));
    }
    assert!(matches!(mount(&mut tree, missing, list_view(configured()).capture()), Err(MountError::ParentMissing { .. })));
    assert_eq!(tree.node_count(), 1);
    let list = mount(&mut tree, root, list_view(configured()).capture()).unwrap();
    assert_eq!(loads.get(), 0, "recipe must not finalize configuration");
    tree.update_widget(list.handle(), |list, _| list.finalize_config()).unwrap();
    assert_eq!(loads.get(), 1, "existing explicit configuration API remains available");
}

fn assert_property_editor_roles(tree: &WidgetTree, host: NodeId, axis: ScrollAxis, has_footer: bool) {
    assert!(tree.node(host).unwrap().widget().as_any().is::<PropertyEditor>());
    let children = tree.children(host);
    assert_eq!(children.len(), 1 + usize::from(has_footer));
    let scroll = tree.node(children[0]).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap();
    assert_eq!(scroll.supported_scroll_axis(), axis);
    let body = tree.children(children[0]);
    assert_eq!(body.len(), 1);
    assert_eq!(scroll.content(), body[0]);
    assert!(tree.node(body[0]).unwrap().widget().as_any().is::<PropertyEditorBody>());
    if has_footer {
        assert!(tree.node(children[1]).unwrap().widget().as_any().is::<PropertyEditorFooter>());
    }

    for internal in children.into_iter().chain(body) {
        assert_eq!(tree.node(internal).unwrap().z_order, 0);
        assert_eq!(tree.node(internal).unwrap().flex, FlexParams::default());
    }
}

#[test]
fn property_editor_recipe_installs_closed_roles_with_the_configured_optional_footer() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let () = mount(&mut tree, root, property_editor(PropertyEditor::new())).unwrap();

    let mut editor = PropertyEditor::new();
    editor.add_name_column("Field");
    editor.add_value_column("Value");
    editor.set_footer_height(17.0);
    let substrate = editor.hts_handle();
    let id = editor.id();
    let captured = mount(
        &mut tree,
        root,
        property_editor(editor)
            .with_horizontal_scrollbar(false)
            .with_z_order(-1)
            .with_flex(FlexParams::fixed(60.0))
            .capture()
            .with_horizontal_scrollbar(true)
            .with_z_order(7)
            .with_flex(FlexParams::flexible(1.0)),
    )
    .unwrap();

    let hosts = tree.children(root);
    assert_eq!(hosts.len(), 2);
    assert_eq!(tree.node_count(), 8);
    assert_property_editor_roles(&tree, hosts[0], ScrollAxis::Vertical, false);
    assert_property_editor_roles(&tree, hosts[1], ScrollAxis::Both, true);
    assert_eq!(tree.node(hosts[0]).unwrap().z_order, 0);
    assert_eq!(tree.node(hosts[0]).unwrap().flex, FlexParams::default());
    assert_eq!(tree.node(hosts[1]).unwrap().z_order, 7);
    assert_eq!(tree.node(hosts[1]).unwrap().flex, FlexParams::flexible(1.0));
    assert_eq!(tree.resolve_widget(&captured), Ok(hosts[1]));
    assert_eq!(tree.read_widget(&captured, Widget::id), Ok(id));
    assert!(tree.read_widget(&captured, |editor| Rc::ptr_eq(&editor.hts_handle(), &substrate)).unwrap());
    drop(captured);
    assert_property_editor_roles(&tree, hosts[1], ScrollAxis::Both, true);
}

#[test]
fn property_editor_recipe_captures_the_host_without_rebinding_recycled_slots() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let missing = NodeId(usize::MAX);
    {
        let _phase = PaintAuthorityGuard::enter();
        assert!(matches!(mount(&mut tree, missing, property_editor(PropertyEditor::new()).capture()), Err(MountError::WrongPhase)));
    }
    assert!(matches!(
        mount(&mut tree, missing, property_editor(PropertyEditor::new())),
        Err(MountError::ParentMissing { parent }) if parent == missing
    ));
    assert_eq!(tree.node_count(), 1);

    let first = mount(&mut tree, root, property_editor(PropertyEditor::new()).capture()).unwrap();
    let sibling = mount(&mut tree, root, property_editor(PropertyEditor::new()).capture()).unwrap();
    let first_node = tree.resolve_widget(&first).unwrap();
    let sibling_node = tree.resolve_widget(&sibling).unwrap();
    let sibling_children = tree.children(sibling_node);
    assert_eq!(tree.children(root), [first_node, sibling_node]);

    tree.remove_node(first_node);
    assert_eq!(tree.node_count(), 4);
    assert_eq!(tree.resolve_widget(&first), Err(WidgetAccessError::RetiredMount));
    let replacement = mount(&mut tree, root, property_editor(PropertyEditor::new()).capture()).unwrap();
    let replacement_node = tree.resolve_widget(&replacement).unwrap();
    assert!(tree.node(first_node).is_some(), "the original host slot was recycled");
    assert_eq!(tree.resolve_widget(&first), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&sibling), Ok(sibling_node));
    assert_eq!(tree.children(sibling_node), sibling_children);
    assert_eq!(tree.children(root), [sibling_node, replacement_node]);
    assert_eq!(tree.node_count(), 7);
}

fn assert_console_roles(tree: &WidgetTree, host: NodeId, expected_axis: ScrollAxis) {
    assert!(tree.node(host).unwrap().widget().as_any().is::<Console>());
    let children = tree.children(host);
    assert_eq!(children.len(), 1);
    let scroll = tree.node(children[0]).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap();
    assert_eq!(scroll.supported_scroll_axis(), expected_axis);
    let content = tree.children(children[0]);
    assert_eq!(content.len(), 1);
    assert_eq!(scroll.content(), content[0]);
    assert!(tree.node(content[0]).unwrap().widget().as_any().is::<ConsoleBody>());
    for node in [children[0], content[0]] {
        assert_eq!(tree.node(node).unwrap().z_order, 0);
        assert_eq!(tree.node(node).unwrap().flex, FlexParams::default());
    }
}

#[test]
fn console_recipe_uses_configured_scroll_axes_and_captures_only_the_original_host() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let () = mount(&mut tree, root, console(Console::new())).unwrap();

    let wrapped = Console::with_config(ConsoleConfig {
        overflow: ConsoleOverflowMode::Wrap,
        ..Default::default()
    });
    let original_id = wrapped.id();
    let handle = mount(
        &mut tree,
        root,
        console(wrapped)
            .with_flex(FlexParams::fixed(60.0))
            .with_z_order(-1)
            .capture()
            .with_flex(FlexParams::flexible(1.0))
            .with_z_order(5),
    )
    .unwrap();

    let hosts = tree.children(root);
    assert_eq!(hosts.len(), 2);
    assert_eq!(tree.node_count(), 7);
    assert_console_roles(&tree, hosts[0], ScrollAxis::Both);
    assert_console_roles(&tree, hosts[1], ScrollAxis::Vertical);
    assert_eq!(tree.resolve_widget(&handle), Ok(hosts[1]));
    assert_eq!(tree.read_widget(&handle, Widget::id), Ok(original_id));
    assert_eq!(tree.node(hosts[0]).unwrap().z_order, 0);
    assert_eq!(tree.node(hosts[0]).unwrap().flex, FlexParams::default());
    assert_eq!(tree.node(hosts[1]).unwrap().z_order, 5);
    assert_eq!(tree.node(hosts[1]).unwrap().flex, FlexParams::flexible(1.0));
    let sibling = tree.widget_handle::<Console>(hosts[0]).unwrap();
    let sibling_children = tree.children(hosts[0]);

    tree.remove_node(hosts[1]);
    assert_eq!(tree.node_count(), 4);
    assert_eq!(tree.resolve_widget(&handle), Err(WidgetAccessError::RetiredMount));
    let replacement = mount(&mut tree, root, console(Console::new()).capture()).unwrap();
    let new_host = tree.resolve_widget(&replacement).unwrap();
    assert!(tree.node(hosts[1]).is_some(), "the original host slot was recycled");
    assert_eq!(tree.resolve_widget(&handle), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&sibling), Ok(hosts[0]));
    assert_eq!(tree.children(hosts[0]), sibling_children);
    assert_console_roles(&tree, hosts[0], ScrollAxis::Both);
    assert_eq!(tree.children(root), [hosts[0], new_host]);
    assert_eq!(tree.node_count(), 7);
}

struct External {
    id:              WidgetInternalId,
    mounts:          Rc<Cell<usize>>,
    unmounts:        Rc<Cell<usize>>,
    drops:           Rc<Cell<usize>>,
    refused_adapter: Option<Label>,
}
impl External {
    fn new() -> Self {
        Self {
            id:              WidgetInternalId::new(),
            mounts:          Rc::default(),
            unmounts:        Rc::default(),
            drops:           Rc::default(),
            refused_adapter: None,
        }
    }
}
impl Drop for External {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}
impl WidgetDowncast for External {
    fn as_any(&self) -> &dyn Any {
        self.refused_adapter.as_ref().map_or(self, |label| label as &dyn Any)
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
impl Widget for External {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn on_mount(&mut self) {
        self.mounts.set(self.mounts.get() + 1);
    }
    fn on_unmount(&mut self) {
        self.unmounts.set(self.unmounts.get() + 1);
    }
    fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::zero()
    }
    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
}

type ComponentOutput = (WidgetHandle<Flex>, (WidgetHandle<Label>, WidgetHandle<External>));

#[test]
fn panel_recipe_owns_one_real_root_and_cleans_only_its_failed_content() {
    use halcyon::{core::composition::panel, widgets::panel::Panel};
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let peer = mount(&mut tree, root, widget(Label::new("Peer")).capture()).unwrap();
    let (surface, (body, (label,))) = mount(
        &mut tree,
        root,
        panel(flex(Flex::column(), (widget(Label::new("Content")).capture(),)).capture())
            .with_padding(halcyon::core::layout::Padding::zero())
            .with_theme_border(),
    )
    .unwrap();
    let panel_node = tree.resolve_widget(&surface).unwrap();
    let body_node = tree.resolve_widget(&body).unwrap();
    assert_eq!(tree.children(panel_node), [body_node]);
    assert_eq!(tree.read_widget(&surface, |p: &Panel| p.child).unwrap(), body_node);
    assert_eq!(tree.read_widget(&label, |l| l.text.clone()).unwrap(), "Content");
    let original = tree.children(root);
    let count = tree.node_count();
    let mut invalid = External::new();
    invalid.refused_adapter = Some(Label::new("Refused"));
    let lifetime = (invalid.mounts.clone(), invalid.unmounts.clone(), invalid.drops.clone());
    assert!(matches!(mount(&mut tree, root, panel(widget(invalid).capture())), Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 1, 1));
    assert_eq!(tree.children(root), original);
    assert_eq!(tree.node_count(), count);
    assert!(tree.resolve_widget(&surface).is_ok() && tree.resolve_widget(&body).is_ok() && tree.resolve_widget(&peer).is_ok());
    tree.remove_node(panel_node);
    assert_eq!(tree.resolve_widget(&body), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&label), Err(WidgetAccessError::RetiredMount));
    assert!(tree.resolve_widget(&peer).is_ok());
}

fn component(caption: &str, external: External) -> impl Mount<Output = ComponentOutput> {
    flex(Flex::column().with_spacing(7.0), (widget(Label::new(caption)).capture().with_flex(FlexParams::fixed(23.0)), widget(external).capture()))
        .capture()
        .with_flex(FlexParams::flexible(1.0))
}

#[derive(Debug, PartialEq, Eq)]
enum ConstructionFailure {
    Mount(MountError),
    Access(WidgetAccessError),
    Service(String),
}

#[test]
fn remove_mounted_flex_refuses_phase_and_wrong_tree_without_effects() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let probe = External::new();
    let lifetime = (probe.mounts.clone(), probe.unmounts.clone(), probe.drops.clone());
    let (target, (label, child)) = mount(&mut tree, root, component("Target", probe)).unwrap();
    let peer = mount(&mut tree, root, widget(Label::new("Peer")).capture()).unwrap();
    let (retired, ()) = mount(&mut tree, root, flex(Flex::row(), ()).capture()).unwrap();
    remove_mounted_flex(&mut tree, &retired).unwrap();
    let mut other = WidgetTree::new();
    let other_root = other.create_root(Box::new(Flex::column()), None, 0);
    let (foreign, ()) = mount(&mut other, other_root, flex(Flex::row(), ()).capture()).unwrap();
    assert_eq!(tree.resolve_widget(&target).unwrap(), other.resolve_widget(&foreign).unwrap());
    let nodes: Vec<_> = tree.iter_nodes().map(|(node, _)| node).collect();
    for node in nodes {
        let state = tree.node_mut(node).unwrap();
        state.dirty_layout = false;
        state.dirty_paint = false;
        state.dirty_composition = false;
    }
    tree.drain_pending_removals();
    let baseline: Vec<_> = tree
        .iter_nodes()
        .map(|(node, value)| (node, value.widget().id(), value.dirty_layout, value.dirty_paint, value.dirty_composition))
        .collect();
    let child_order = tree.children(root);
    for paint in [false, true] {
        for handle in [&target, &foreign, &retired] {
            let result = if paint {
                let _paint = PaintAuthorityGuard::enter();
                remove_mounted_flex(&mut tree, handle)
            } else {
                let _layout = LayoutAuthorityGuard::enter();
                remove_mounted_flex(&mut tree, handle)
            };
            assert_eq!(result, Err(WidgetAccessError::WrongPhase));
        }
    }
    assert_eq!(remove_mounted_flex(&mut other, &target), Err(WidgetAccessError::WrongTree));
    assert_eq!(remove_mounted_flex(&mut tree, &foreign), Err(WidgetAccessError::WrongTree));
    assert_eq!(remove_mounted_flex(&mut tree, &retired), Err(WidgetAccessError::RetiredMount));
    assert_eq!(
        tree.iter_nodes()
            .map(|(node, value)| (node, value.widget().id(), value.dirty_layout, value.dirty_paint, value.dirty_composition))
            .collect::<Vec<_>>(),
        baseline
    );
    assert_eq!(tree.children(root), child_order);
    assert!(tree.resolve_widget(&target).is_ok());
    assert!(tree.resolve_widget(&label).is_ok());
    assert!(tree.resolve_widget(&child).is_ok());
    assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
    assert!(other.resolve_widget(&foreign).is_ok());
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 0, 0));
    assert!(tree.drain_pending_removals().is_empty());
    assert!(other.drain_pending_removals().is_empty());
}

#[test]
fn remove_mounted_flex_retires_once_without_targeting_a_recycled_slot() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let probe = External::new();
    let lifetime = (probe.mounts.clone(), probe.unmounts.clone(), probe.drops.clone());
    let (target, (label, child)) = mount(&mut tree, root, component("Target", probe)).unwrap();
    let peer = mount(&mut tree, root, widget(Label::new("Peer")).capture()).unwrap();
    let target_node = tree.resolve_widget(&target).unwrap();
    let peer_node = tree.resolve_widget(&peer).unwrap();
    let retired_ids: Vec<_> = [target_node, tree.resolve_widget(&label).unwrap(), tree.resolve_widget(&child).unwrap()]
        .into_iter()
        .map(|node| tree.widget_id_for_node(node).unwrap())
        .collect();
    tree.drain_pending_removals();
    remove_mounted_flex(&mut tree, &target).unwrap();
    assert_eq!(tree.resolve_widget(&target), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&label), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&child), Err(WidgetAccessError::RetiredMount));
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 1, 1));
    assert_eq!(tree.children(root), [peer_node]);
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), 3);
    assert_eq!(removed.into_iter().collect::<std::collections::HashSet<_>>(), retired_ids.into_iter().collect());
    assert_eq!(remove_mounted_flex(&mut tree, &target), Err(WidgetAccessError::RetiredMount));
    let mut fresh = Vec::new();
    for _ in 0..3 {
        fresh.push(mount(&mut tree, root, flex(Flex::column(), ()).capture()).unwrap().0);
    }
    let replacement = fresh.iter().find(|handle| tree.resolve_widget(handle).unwrap() == target_node).unwrap();
    assert_ne!(replacement, &target);
    let before = tree.children(root);
    assert_eq!(remove_mounted_flex(&mut tree, &target), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.children(root), before);
    for handle in fresh {
        assert!(tree.resolve_widget(&handle).is_ok());
    }
    assert_eq!(tree.resolve_widget(&peer), Ok(peer_node));
    assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 1, 1));
    assert!(tree.drain_pending_removals().is_empty());
}

impl From<MountError> for ConstructionFailure {
    fn from(error: MountError) -> Self {
        Self::Mount(error)
    }
}

impl From<WidgetAccessError> for ConstructionFailure {
    fn from(error: WidgetAccessError) -> Self {
        Self::Access(error)
    }
}

#[test]
fn try_mount_flex_under_retains_parent_peers_and_typed_failure() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (parent, (peer,)) = mount(&mut tree, root, flex(Flex::column(), (widget(Label::new("Peer")).capture(),)).capture()).unwrap();
    let parent_node = tree.resolve_widget(&parent).unwrap();
    let peer_node = tree.resolve_widget(&peer).unwrap();
    let calls = Cell::new(0);
    let (candidate, (nested, (label,))) = try_mount_flex_under(&mut tree, &parent, Flex::row(), |scope, root| {
        calls.set(calls.get() + 1);
        let nested = scope.mount(flex(Flex::column(), (widget(Label::new("Ready")).capture(),)).capture())?;
        Ok::<_, ConstructionFailure>((root, nested))
    })
    .unwrap();
    let candidate_node = tree.resolve_widget(&candidate).unwrap();
    assert_eq!(calls.get(), 1);
    assert_eq!(tree.children(parent_node), [peer_node, candidate_node]);
    assert_eq!(tree.children(candidate_node), [tree.resolve_widget(&nested).unwrap()]);
    assert_eq!(tree.children(tree.resolve_widget(&nested).unwrap()), [tree.resolve_widget(&label).unwrap()]);
    assert_eq!(tree.read_widget(&label, |label| label.text.clone()).unwrap(), "Ready");

    let probe = External::new();
    let lifetime = (probe.mounts.clone(), probe.unmounts.clone(), probe.drops.clone());
    let mut failed_root = None;
    let mut failed_leaf = None;
    let residents = tree.node_count();
    tree.drain_pending_removals();
    let failure = try_mount_flex_under(&mut tree, &parent, Flex::row(), |scope, root| {
        calls.set(calls.get() + 1);
        failed_root = Some(root);
        failed_leaf = Some(scope.mount(widget(probe).capture())?);
        Err::<(), _>(ConstructionFailure::Service("Original live-parent refusal".into()))
    });
    assert_eq!(failure, Err(ConstructionFailure::Service("Original live-parent refusal".into())));
    assert_eq!(calls.get(), 2);
    assert_eq!(tree.resolve_widget(&failed_root.unwrap()), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&failed_leaf.unwrap()), Err(WidgetAccessError::RetiredMount));
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 1, 1));
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), 2);
    assert_ne!(removed[0], removed[1]);
    assert_eq!(tree.node_count(), residents);
    assert_eq!(tree.resolve_widget(&parent), Ok(parent_node));
    assert_eq!(tree.resolve_widget(&peer), Ok(peer_node));
    assert_eq!(tree.children(parent_node), [peer_node, candidate_node]);
    assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
    assert_eq!(tree.read_widget(&label, |label| label.text.clone()).unwrap(), "Ready");
}

#[test]
fn try_mount_flex_under_qualifies_phase_tree_and_recycled_parent_before_body() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (parent, ()) = mount(&mut tree, root, flex(Flex::column(), ()).capture()).unwrap();
    let parent_node = tree.resolve_widget(&parent).unwrap();
    let mut other = WidgetTree::new();
    let other_root = other.create_root(Box::new(Flex::column()), None, 0);
    let (foreign, ()) = mount(&mut other, other_root, flex(Flex::column(), ()).capture()).unwrap();
    assert_eq!(other.resolve_widget(&foreign).unwrap(), parent_node);
    let (retired, ()) = mount(&mut tree, root, flex(Flex::row(), ()).capture()).unwrap();
    let retired_node = tree.resolve_widget(&retired).unwrap();
    tree.remove_node(retired_node);
    let (successor, (leaf,)) = mount(&mut tree, root, flex(Flex::column(), (widget(Label::new("Successor peer")).capture(),)).capture()).unwrap();
    assert_eq!(tree.resolve_widget(&successor), Ok(retired_node));
    let baseline: Vec<_> = tree.iter_nodes().map(|(node, widget)| (node, widget.widget().id())).collect();
    let other_count = other.node_count();
    let calls = Cell::new(0);
    tree.drain_pending_removals();
    for paint in [false, true] {
        let body = |_: &mut halcyon::core::composition::MountScope<'_>, _| {
            calls.set(calls.get() + 1);
            Ok::<_, ConstructionFailure>(())
        };
        let result = if paint {
            let _paint = PaintAuthorityGuard::enter();
            try_mount_flex_under(&mut tree, &foreign, Flex::column(), body)
        } else {
            let _layout = LayoutAuthorityGuard::enter();
            try_mount_flex_under(&mut tree, &foreign, Flex::column(), body)
        };
        assert_eq!(result, Err(ConstructionFailure::Mount(MountError::WrongPhase)));
    }
    for (handle, error) in [(&foreign, WidgetAccessError::WrongTree), (&retired, WidgetAccessError::RetiredMount)] {
        assert_eq!(
            try_mount_flex_under(&mut tree, handle, Flex::row(), |_, _| {
                calls.set(calls.get() + 1);
                Ok::<_, ConstructionFailure>(())
            }),
            Err(ConstructionFailure::Access(error))
        );
    }
    assert_eq!(calls.get(), 0, "no application body or service admission");
    assert_eq!(tree.iter_nodes().map(|(node, widget)| (node, widget.widget().id())).collect::<Vec<_>>(), baseline);
    assert_eq!(other.node_count(), other_count);
    assert!(tree.drain_pending_removals().is_empty());
    assert_eq!(tree.resolve_widget(&parent), Ok(parent_node));
    assert_eq!(tree.resolve_widget(&successor), Ok(retired_node));
    assert_eq!(tree.read_widget(&leaf, |label| label.text.clone()).unwrap(), "Successor peer");
}

#[test]
fn try_mount_flex_admission_precedes_root_and_body() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let missing = NodeId(usize::MAX);
    let calls = Cell::new(0);
    let mounts = Rc::new(Cell::new(0));
    for paint in [false, true] {
        let body = |scope: &mut halcyon::core::composition::MountScope<'_>, _| {
            calls.set(calls.get() + 1);
            let mut probe = External::new();
            probe.mounts = mounts.clone();
            scope.mount(widget(probe))?;
            Ok::<_, ConstructionFailure>(())
        };
        let result = if paint {
            let _paint = PaintAuthorityGuard::enter();
            try_mount_flex(&mut tree, missing, Flex::row(), body)
        } else {
            let _layout = LayoutAuthorityGuard::enter();
            try_mount_flex(&mut tree, parent, Flex::row(), body)
        };
        assert_eq!(result, Err(ConstructionFailure::Mount(MountError::WrongPhase)));
    }
    assert_eq!(
        try_mount_flex(&mut tree, missing, Flex::column(), |_, _| {
            calls.set(calls.get() + 1);
            Ok::<_, ConstructionFailure>(())
        }),
        Err(ConstructionFailure::Mount(MountError::ParentMissing { parent: missing }))
    );
    assert_eq!((calls.get(), mounts.get()), (0, 0));
    assert_eq!(tree.node_count(), 1);
    assert!(tree.children(parent).is_empty());
    assert!(tree.drain_pending_removals().is_empty());
}

#[test]
fn try_mount_flex_nested_typed_refusal_can_propagate_or_be_handled() {
    struct Output {
        root:  WidgetHandle<Flex>,
        label: WidgetHandle<Label>,
        probe: WidgetHandle<External>,
    }
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let peer = mount(&mut tree, parent, widget(Label::new("Peer")).capture()).unwrap();
    let peer_node = tree.resolve_widget(&peer).unwrap();
    let baseline = tree.node_count();
    for propagate in [true, false] {
        let outer = External::new();
        let outer_lifetime = (outer.mounts.clone(), outer.unmounts.clone(), outer.drops.clone());
        let inner = External::new();
        let inner_lifetime = (inner.mounts.clone(), inner.unmounts.clone(), inner.drops.clone());
        let mut outer_root = None;
        let mut inner_root = None;
        let mut inner_leaf = None;
        let outer_calls = Cell::new(0);
        let inner_calls = Cell::new(0);
        let result = try_mount_flex(&mut tree, parent, Flex::column().with_spacing(9.0), |scope, root| {
            outer_calls.set(outer_calls.get() + 1);
            outer_root = Some(root.clone());
            let probe = scope.mount(widget(outer).capture())?;
            let refused = scope.try_mount_flex(Flex::row(), |scope, root| {
                inner_calls.set(inner_calls.get() + 1);
                inner_root = Some(root);
                inner_leaf = Some(scope.mount(widget(inner).capture())?);
                Err::<(), _>(ConstructionFailure::Service("Original owned refusal".into()))
            });
            if propagate {
                refused?;
            } else {
                assert_eq!(refused, Err(ConstructionFailure::Service("Original owned refusal".into())));
            }
            let label = scope.mount(widget(Label::new("Ready")).capture())?;
            Ok::<_, ConstructionFailure>(Output { root, label, probe })
        });
        assert_eq!((outer_calls.get(), inner_calls.get()), (1, 1));
        assert_eq!(tree.resolve_widget(&inner_root.unwrap()), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&inner_leaf.unwrap()), Err(WidgetAccessError::RetiredMount));
        assert_eq!((inner_lifetime.0.get(), inner_lifetime.1.get(), inner_lifetime.2.get()), (1, 1, 1));
        let removed = tree.drain_pending_removals();
        assert_eq!(removed.len(), if propagate { 4 } else { 2 });
        assert_eq!(removed.iter().collect::<std::collections::HashSet<_>>().len(), removed.len());
        if propagate {
            assert_eq!(result.err(), Some(ConstructionFailure::Service("Original owned refusal".into())));
            assert_eq!(tree.resolve_widget(&outer_root.unwrap()), Err(WidgetAccessError::RetiredMount));
            assert_eq!((outer_lifetime.0.get(), outer_lifetime.1.get(), outer_lifetime.2.get()), (1, 1, 1));
            assert_eq!(tree.children(parent), [peer_node]);
            assert_eq!(tree.node_count(), baseline);
        } else {
            let output = result.ok().unwrap();
            assert_eq!(Some(output.root.clone()), outer_root);
            let root = tree.resolve_widget(&output.root).unwrap();
            assert_eq!(tree.children(parent), [peer_node, root]);
            assert_eq!(tree.children(root), [tree.resolve_widget(&output.probe).unwrap(), tree.resolve_widget(&output.label).unwrap()]);
            assert_eq!(tree.read_widget(&output.label, |label| label.text.clone()).unwrap(), "Ready");
            assert_eq!((outer_lifetime.0.get(), outer_lifetime.1.get(), outer_lifetime.2.get()), (1, 0, 0));
            tree.remove_node(root);
            assert_eq!((outer_lifetime.0.get(), outer_lifetime.1.get(), outer_lifetime.2.get()), (1, 1, 1));
            assert_eq!(tree.drain_pending_removals().len(), 3);
        }
        assert_eq!(tree.resolve_widget(&peer), Ok(peer_node));
        assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
    }
}

#[test]
fn try_mount_flex_converts_child_capture_failure_and_cleans_once() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::row()), None, 0);
    let peer = mount(&mut tree, parent, widget(Label::new("Peer")).capture()).unwrap();
    let valid = External::new();
    let valid_lifetime = (valid.mounts.clone(), valid.unmounts.clone(), valid.drops.clone());
    let mut invalid = External::new();
    invalid.refused_adapter = Some(Label::new("Refused"));
    let invalid_lifetime = (invalid.mounts.clone(), invalid.unmounts.clone(), invalid.drops.clone());
    let mut outer_root = None;
    let mut leaf = None;
    let result = try_mount_flex(&mut tree, parent, Flex::column(), |scope, root| {
        outer_root = Some(root);
        leaf = Some(scope.mount(widget(valid).capture())?);
        scope.mount(flex(Flex::row(), (widget(invalid).capture(),)).capture())?;
        Ok::<_, ConstructionFailure>(())
    });
    assert!(matches!(result, Err(ConstructionFailure::Mount(MountError::Access(WidgetAccessError::TypeMismatch { .. })))));
    assert_eq!(tree.resolve_widget(&outer_root.unwrap()), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&leaf.unwrap()), Err(WidgetAccessError::RetiredMount));
    for (mounted, unmounted, dropped) in [valid_lifetime, invalid_lifetime] {
        assert_eq!((mounted.get(), unmounted.get(), dropped.get()), (1, 1, 1));
    }
    let removed = tree.drain_pending_removals();
    assert_eq!(removed.len(), 4);
    assert_eq!(removed.iter().collect::<std::collections::HashSet<_>>().len(), 4);
    assert_eq!(tree.children(parent), [tree.resolve_widget(&peer).unwrap()]);
    assert_eq!(tree.node_count(), 2);
    assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
}

#[test]
fn replace_single_child_keeps_old_until_install_and_returns_composite_outputs() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let old = External::new();
    let old_lifetime = (old.mounts.clone(), old.unmounts.clone(), old.drops.clone());
    let (owner, (peer, (slot, (previous, (old_label, old_probe))))) = mount(
        &mut tree,
        root,
        flex(Flex::row(), (widget(Label::new("Peer")).capture(), flex(Flex::column(), build(|scope| scope.mount(component("Old", old)))).capture())).capture(),
    )
    .unwrap();
    let owner_node = tree.resolve_widget(&owner).unwrap();
    let slot_node = tree.resolve_widget(&slot).unwrap();
    let peer_node = tree.resolve_widget(&peer).unwrap();
    let owner_order = tree.children(owner_node);
    let old_node = tree.resolve_widget(&previous).unwrap();
    let old_children = tree.children(old_node);
    let next = External::new();
    let next_lifetime = (next.mounts.clone(), next.unmounts.clone(), next.drops.clone());
    let construction = Cell::new(0);
    let (body, (label, probe)) = replace_single_child(
        &mut tree,
        &owner,
        &slot,
        &previous,
        scroll_area(
            flex(
                Flex::column(),
                build(|scope| {
                    assert_eq!((old_lifetime.0.get(), old_lifetime.1.get(), old_lifetime.2.get()), (1, 0, 0));
                    let label = scope.mount(widget(Label::new("Successor")).capture())?;
                    let probe = scope.mount(widget(next).capture())?;
                    assert_eq!((old_lifetime.0.get(), old_lifetime.1.get(), old_lifetime.2.get()), (1, 0, 0));
                    construction.set(construction.get() + 1);
                    Ok((label, probe))
                }),
            )
            .capture(),
        )
        .with_flex(FlexParams::fixed(123.0))
        .with_z_order(4),
    )
    .unwrap();

    assert_eq!(construction.get(), 1);
    assert_eq!((old_lifetime.0.get(), old_lifetime.1.get(), old_lifetime.2.get()), (1, 1, 1));
    assert_eq!(tree.resolve_widget(&previous), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&old_label), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&old_probe), Err(WidgetAccessError::RetiredMount));
    assert!(old_children.iter().all(|node| tree.node(*node).is_none()));
    assert_eq!(tree.resolve_widget(&owner), Ok(owner_node));
    assert_eq!(tree.resolve_widget(&slot), Ok(slot_node));
    assert_eq!(tree.resolve_widget(&peer), Ok(peer_node));
    assert_eq!(tree.children(root), [owner_node]);
    assert_eq!(tree.children(owner_node), owner_order);
    assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
    let [successor] = <[NodeId; 1]>::try_from(tree.children(slot_node)).unwrap();
    let body_node = tree.resolve_widget(&body).unwrap();
    let scroll = tree.node(successor).unwrap().widget().as_any().downcast_ref::<ScrollArea>().unwrap();
    assert_eq!(scroll.content(), body_node);
    assert_eq!(tree.children(successor), [body_node]);
    assert_eq!(tree.children(body_node), [tree.resolve_widget(&label).unwrap(), tree.resolve_widget(&probe).unwrap()]);
    assert_eq!(tree.read_widget(&label, |label| label.text.clone()).unwrap(), "Successor");
    assert_eq!(tree.node(successor).unwrap().flex, FlexParams::fixed(123.0));
    assert_eq!(tree.node(successor).unwrap().z_order, 4);
    assert_eq!(tree.node_count(), 8, "the replacement has no intermediate wrapper");
    assert_eq!(tree.drain_pending_removals().len(), 3, "only the old Flex and its two leaves retired once");

    let successor_handle = tree.widget_handle::<ScrollArea>(successor).unwrap();
    let () = replace_single_child(&mut tree, &owner, &slot, &successor_handle, scroll_area(widget(Label::new("Uncaptured")))).unwrap();
    assert_eq!(tree.resolve_widget(&successor_handle), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&body), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&label), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&probe), Err(WidgetAccessError::RetiredMount));
    assert_eq!((next_lifetime.0.get(), next_lifetime.1.get(), next_lifetime.2.get()), (1, 1, 1));
    assert_eq!(tree.children(slot_node).len(), 1);
    assert!(tree.node(tree.children(slot_node)[0]).unwrap().widget().as_any().is::<ScrollArea>());
    assert_eq!(tree.children(owner_node), owner_order);
    assert_eq!(tree.resolve_widget(&peer), Ok(peer_node));
    assert_eq!(tree.drain_pending_removals().len(), 4, "same-type replacement also retires exactly the previous assembly");
}

#[test]
fn replace_single_child_refuses_phase_identity_and_topology_before_hooks() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (owner, ((slot, (previous,)), peer)) = mount(
        &mut tree,
        root,
        flex(Flex::row(), (flex(Flex::column(), (widget(Label::new("Old")).capture(),)).capture(), widget(Label::new("Peer")).capture())).capture(),
    )
    .unwrap();
    let owner_node = tree.resolve_widget(&owner).unwrap();
    let slot_node = tree.resolve_widget(&slot).unwrap();
    let root_handle = tree.widget_handle::<Flex>(root).unwrap();
    let (stale_slot, (stale_previous,)) = mount(&mut tree, root, flex(Flex::column(), (widget(Label::new("Retired")).capture(),)).capture()).unwrap();
    tree.remove_node(tree.resolve_widget(&stale_slot).unwrap());
    tree.drain_pending_removals();
    let (other_slot, ()) = mount(&mut tree, root, flex(Flex::column(), ()).capture()).unwrap();
    let mut foreign = WidgetTree::new();
    let foreign_root = foreign.create_root(Box::new(Flex::column()), None, 0);
    let (foreign_owner, ((foreign_slot, (foreign_previous,)), _)) = mount(
        &mut foreign,
        foreign_root,
        flex(Flex::row(), (flex(Flex::column(), (widget(Label::new("Foreign")).capture(),)).capture(), widget(Label::new("Foreign peer")).capture())).capture(),
    )
    .unwrap();
    assert_eq!(foreign.resolve_widget(&foreign_owner), Ok(owner_node));
    assert_eq!(foreign.resolve_widget(&foreign_slot), Ok(slot_node));
    assert_eq!(foreign.resolve_widget(&foreign_previous), tree.resolve_widget(&previous));
    let hooks = Rc::new(Cell::new(0));
    let recipe = || {
        let mut external = External::new();
        external.mounts = hooks.clone();
        widget(external).capture()
    };

    for paint in [false, true] {
        let before = tree.node_count();
        let result = if paint {
            let _paint = PaintAuthorityGuard::enter();
            replace_single_child(&mut tree, &foreign_owner, &stale_slot, &foreign_previous, recipe())
        } else {
            let _layout = LayoutAuthorityGuard::enter();
            replace_single_child(&mut tree, &foreign_owner, &stale_slot, &foreign_previous, recipe())
        };
        assert_eq!(result.err(), Some(ReplaceError::Mount(MountError::WrongPhase)));
        assert_eq!(tree.node_count(), before);
    }

    let refuse = |tree: &mut WidgetTree, owner: &WidgetHandle<Flex>, target: &WidgetHandle<Flex>, old: &WidgetHandle<Label>, expected| {
        let count = tree.node_count();
        let owner_order = tree.children(owner_node);
        let slot_order = tree.children(slot_node);
        assert_eq!(replace_single_child(tree, owner, target, old, recipe()).err(), Some(expected));
        assert_eq!(hooks.get(), 0);
        assert_eq!(tree.node_count(), count);
        assert_eq!(tree.children(owner_node), owner_order);
        assert_eq!(tree.children(slot_node), slot_order);
        assert_eq!(tree.read_widget(&previous, |label| label.text.clone()).unwrap(), "Old");
        assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
        assert!(tree.drain_pending_removals().is_empty());
    };
    refuse(&mut tree, &foreign_owner, &stale_slot, &stale_previous, ReplaceError::Access(WidgetAccessError::WrongTree));
    refuse(&mut tree, &owner, &foreign_slot, &stale_previous, ReplaceError::Access(WidgetAccessError::WrongTree));
    refuse(&mut tree, &owner, &slot, &foreign_previous, ReplaceError::Access(WidgetAccessError::WrongTree));
    refuse(&mut tree, &stale_slot, &foreign_slot, &foreign_previous, ReplaceError::Access(WidgetAccessError::RetiredMount));
    refuse(&mut tree, &owner, &stale_slot, &foreign_previous, ReplaceError::Access(WidgetAccessError::RetiredMount));
    refuse(&mut tree, &owner, &slot, &stale_previous, ReplaceError::Access(WidgetAccessError::RetiredMount));
    refuse(&mut tree, &root_handle, &slot, &previous, ReplaceError::InvalidSlot);
    refuse(&mut tree, &owner, &other_slot, &previous, ReplaceError::InvalidSlot);
    refuse(&mut tree, &owner, &slot, &peer, ReplaceError::InvalidSlot);
    let extra = mount(&mut tree, slot_node, widget(Label::new("Extra")).capture()).unwrap();
    refuse(&mut tree, &owner, &slot, &previous, ReplaceError::InvalidSlot);
    tree.remove_node(tree.resolve_widget(&extra).unwrap());
    assert_eq!(hooks.get(), 0);

    use std::error::Error;
    assert!(ReplaceError::Access(WidgetAccessError::WrongTree).source().unwrap().is::<WidgetAccessError>());
    assert!(ReplaceError::Mount(MountError::WrongPhase).source().unwrap().is::<MountError>());
    assert!(ReplaceError::InvalidSlot.source().is_none());
    assert!(
        ReplaceError::Access(WidgetAccessError::WrongTree)
            .to_string()
            .contains(&WidgetAccessError::WrongTree.to_string())
    );
}

#[test]
fn replace_single_child_partial_capture_failure_retires_only_candidate_once() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row()), None, 0);
    let old = External::new();
    let old_lifetime = (old.mounts.clone(), old.unmounts.clone(), old.drops.clone());
    let (owner, ((slot, (previous, (old_label, old_probe))), peer)) = mount(
        &mut tree,
        root,
        flex(Flex::column(), (flex(Flex::column(), build(|scope| scope.mount(component("Old", old)))).capture(), widget(Label::new("Peer")).capture()))
            .capture(),
    )
    .unwrap();
    let slot_node = tree.resolve_widget(&slot).unwrap();
    let previous_node = tree.resolve_widget(&previous).unwrap();
    let owner_node = tree.resolve_widget(&owner).unwrap();
    let order = tree.children(owner_node);
    let count = tree.node_count();
    let valid = External::new();
    let valid_lifetime = (valid.mounts.clone(), valid.unmounts.clone(), valid.drops.clone());
    let mut invalid = External::new();
    invalid.refused_adapter = Some(Label::new("Refused"));
    let invalid_lifetime = (invalid.mounts.clone(), invalid.unmounts.clone(), invalid.drops.clone());
    let mut intermediate = None;
    let result = replace_single_child(
        &mut tree,
        &owner,
        &slot,
        &previous,
        scroll_area(flex(
            Flex::column(),
            build(|scope| {
                let handle = scope.mount(widget(valid).capture())?;
                intermediate = Some(handle.clone());
                scope.mount(flex(Flex::row(), (widget(invalid).capture(),)).capture())?;
                Ok(handle)
            }),
        )),
    );
    assert!(matches!(result, Err(ReplaceError::Mount(MountError::Access(WidgetAccessError::TypeMismatch { .. })))));
    for (mounted, unmounted, dropped) in [valid_lifetime, invalid_lifetime] {
        assert_eq!((mounted.get(), unmounted.get(), dropped.get()), (1, 1, 1));
    }
    assert_eq!(tree.resolve_widget(&intermediate.unwrap()), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&owner), Ok(owner_node));
    assert_eq!(tree.resolve_widget(&slot), Ok(slot_node));
    assert_eq!(tree.resolve_widget(&previous), Ok(previous_node));
    assert_eq!(tree.read_widget(&old_label, |label| label.text.clone()).unwrap(), "Old");
    assert_eq!(tree.read_widget(&old_probe, Widget::id).is_ok(), true);
    assert_eq!((old_lifetime.0.get(), old_lifetime.1.get(), old_lifetime.2.get()), (1, 0, 0));
    assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "Peer");
    assert_eq!(tree.children(owner_node), order);
    assert_eq!(tree.children(slot_node), [previous_node]);
    assert_eq!(tree.node_count(), count);
    assert_eq!(tree.drain_pending_removals().len(), 5, "only ScrollArea, two Flex and two candidate leaves retire");
}

#[test]
fn consumed_nested_outputs_preserve_values_order_and_exact_tree_membership() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    let external = External::new();
    let id = external.id;
    let mounts = external.mounts.clone();
    let recipe = flex(
        Flex::row(),
        (
            widget(Label::new("static")).with_flex(FlexParams::fixed(19.0)),
            component("status", external),
            widget(Button::with_text("ordinary")),
            flex(Flex::column(), ()).with_flex(FlexParams::fixed(4.0)),
        ),
    )
    .capture();
    assert_eq!(mounts.get(), 0, "preparation has no mounted effects");
    assert!(tree.children(parent).is_empty());
    let (outer, ((), (inner, (status, external)), (), ())) = mount(&mut tree, parent, recipe).unwrap();
    assert_eq!(mounts.get(), 1);
    let outer = tree.resolve_widget(&outer).unwrap();
    let inner = tree.resolve_widget(&inner).unwrap();
    let children = tree.children(outer);
    assert_eq!(children.len(), 4);
    assert_eq!(children[1], inner);
    assert_eq!(tree.children(parent), [outer]);
    assert_eq!(tree.children(inner), [tree.resolve_widget(&status).unwrap(), tree.resolve_widget(&external).unwrap()]);
    assert_eq!(tree.children(children[3]), []);
    assert_eq!(tree.node(children[0]).unwrap().flex, FlexParams::fixed(19.0));
    assert_eq!(tree.node(inner).unwrap().flex, FlexParams::flexible(1.0));
    assert_eq!(tree.read_widget(&external, Widget::id).unwrap(), id, "the supplied object is installed once");
    assert_eq!(tree.read_widget(&status, |label| label.text.clone()).unwrap(), "status");
    drop((status, external));
    assert_eq!(tree.children(inner).len(), 2, "output metadata owns no mounted Widget");
}

#[test]
fn tuple_arity_zero_through_eight_and_uncaptured_flex_outputs_are_owned() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::column()), None, 0);
    macro_rules! children {
        ($($caption:literal),*) => {
            mount(&mut tree, parent, flex(Flex::row(), ($(widget(Label::new($caption)),)*))).unwrap()
        };
    }
    let () = children!();
    let ((),) = children!("1");
    let ((), ()) = children!("1", "2");
    let ((), (), ()) = children!("1", "2", "3");
    let ((), (), (), ()) = children!("1", "2", "3", "4");
    let ((), (), (), (), ()) = children!("1", "2", "3", "4", "5");
    let ((), (), (), (), (), ()) = children!("1", "2", "3", "4", "5", "6");
    let ((), (), (), (), (), (), ()) = children!("1", "2", "3", "4", "5", "6", "7");
    let ((), (), (), (), (), (), (), ()) = children!("1", "2", "3", "4", "5", "6", "7", "8");
    for (count, node) in tree.children(parent).into_iter().enumerate() {
        assert_eq!(tree.children(node).len(), count);
    }
}

#[test]
fn independent_instances_removal_and_same_slot_reuse_never_rebind_handles() {
    let mut tree = WidgetTree::new();
    let parent = tree.create_root(Box::new(Flex::row()), None, 0);
    let (left, (old, _)) = mount(&mut tree, parent, component("left", External::new())).unwrap();
    let (right, (peer, _)) = mount(&mut tree, parent, component("right", External::new())).unwrap();
    let left_node = tree.resolve_widget(&left).unwrap();
    let old_node = tree.resolve_widget(&old).unwrap();
    tree.remove_node(left_node);
    assert_eq!(tree.resolve_widget(&old), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.resolve_widget(&left), Err(WidgetAccessError::RetiredMount));
    // Reoccupy the actual removed slots through the ordinary allocator.
    let mut successors = Vec::new();
    for _ in 0..3 {
        successors.push(mount(&mut tree, parent, widget(Label::new("successor")).capture()).unwrap());
    }
    assert!(successors.iter().any(|handle| tree.resolve_widget(handle) == Ok(old_node)));
    assert_eq!(tree.resolve_widget(&old), Err(WidgetAccessError::RetiredMount));
    tree.update_widget(&peer, |label, effects| {
        label.set_text("right updated");
        effects.invalidate_layout();
    })
    .unwrap();
    assert_eq!(tree.read_widget(&peer, |label| label.text.clone()).unwrap(), "right updated");
    assert_eq!(tree.parent(tree.resolve_widget(&peer).unwrap()), Some(tree.resolve_widget(&right).unwrap()));
}

#[test]
fn phase_then_parent_refusal_precedes_every_mount_hook_and_tree_change() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row()), None, 0);
    let calls = Rc::new(Cell::new(0));
    let external = || {
        let mut w = External::new();
        w.mounts = calls.clone();
        w
    };
    let missing = NodeId(usize::MAX);
    for paint in [false, true] {
        let result = if paint {
            let _paint = PaintAuthorityGuard::enter();
            mount(&mut tree, missing, widget(external()))
        } else {
            let _layout = LayoutAuthorityGuard::enter();
            mount(&mut tree, root, widget(external()))
        };
        assert_eq!(result, Err(MountError::WrongPhase));
    }
    assert_eq!(mount(&mut tree, missing, widget(external())), Err(MountError::ParentMissing { parent: missing }));
    assert_eq!(calls.get(), 0);
    assert!(tree.children(root).is_empty());
}

#[test]
fn failed_nested_capture_retires_only_candidate_once_and_keeps_existing_sibling() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row()), None, 0);
    let sibling = mount(&mut tree, root, widget(Label::new("existing")).capture()).unwrap();
    let valid = External::new();
    let valid_lifetime = (valid.mounts.clone(), valid.unmounts.clone(), valid.drops.clone());
    let mut invalid = External::new();
    invalid.refused_adapter = Some(Label::new("refused"));
    let invalid_lifetime = (invalid.mounts.clone(), invalid.unmounts.clone(), invalid.drops.clone());
    let result = mount(&mut tree, root, flex(Flex::column(), (widget(valid).capture(), flex(Flex::row(), (widget(invalid).capture(),)).capture())).capture());
    assert!(matches!(result, Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
    for (mounted, unmounted, dropped) in [valid_lifetime, invalid_lifetime] {
        assert_eq!((mounted.get(), unmounted.get(), dropped.get()), (1, 1, 1));
    }
    assert_eq!(tree.children(root), [tree.resolve_widget(&sibling).unwrap()]);
    assert_eq!(tree.read_widget(&sibling, |label| label.text.clone()).unwrap(), "existing");
    assert_eq!(tree.drain_pending_removals().len(), 4, "two Flex and two leaves, each retired once");
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("leaf refusal"));
    assert!(matches!(mount(&mut tree, root, widget(bad).capture()), Err(MountError::Access(_))));
    assert_eq!(tree.children(root), [tree.resolve_widget(&sibling).unwrap()]);
    assert_eq!(tree.drain_pending_removals().len(), 1);
}

#[test]
fn scoped_named_outputs_borrow_inputs_run_once_and_install_no_extra_root() {
    struct Outputs {
        captions: Vec<WidgetHandle<Label>>,
        custom:   WidgetHandle<External>,
    }
    fn component<'a>(names: &'a [String], calls: &'a Cell<usize>, custom: External) -> impl Mount<Output = Outputs> + 'a {
        flex(
            Flex::column(),
            build(move |scope| {
                calls.set(calls.get() + 1);
                scope.mount(widget(Label::new("static")))?;
                let captions = scope.mount(flex(
                    Flex::row(),
                    build(|row| {
                        let mut handles = Vec::new();
                        for (i, name) in names.iter().enumerate() {
                            handles.push(row.mount(widget(Label::new(name.as_str())).with_z_order(i as i16).capture())?);
                        }
                        if names.len() == 2 {
                            row.mount(widget(Button::with_text("conditional")))?;
                        }
                        Ok(handles)
                    }),
                ))?;
                let (custom, ()) = scope.mount(flex(Flex::row(), (widget(custom).capture(), widget(Label::new("tuple peer")))))?;
                Ok(Outputs { captions, custom })
            }),
        )
    }
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let calls = Cell::new(0);
    let custom = External::new();
    let mounts = custom.mounts.clone();
    let custom_id = custom.id;
    let output = {
        let names = vec!["one".to_owned(), "two".to_owned()];
        let recipe = component(&names, &calls, custom);
        assert_eq!((calls.get(), mounts.get()), (0, 0));
        assert!(tree.children(root).is_empty());
        mount(&mut tree, root, recipe).unwrap()
    };
    assert_eq!((calls.get(), mounts.get()), (1, 1));
    let &[column] = tree.children(root).as_slice() else {
        panic!("one actual content root")
    };
    let children = tree.children(column);
    assert_eq!(children.len(), 3);
    let row = tree.children(children[1]);
    assert_eq!(row.len(), 3);
    assert_eq!(row[..2], output.captions.iter().map(|h| tree.resolve_widget(h).unwrap()).collect::<Vec<_>>());
    assert_eq!(tree.children(children[2]).len(), 2);
    assert_eq!(tree.read_widget(&output.custom, Widget::id).unwrap(), custom_id);
    assert_eq!(tree.read_widget(&output.captions[1], |w| w.text.clone()).unwrap(), "two");
    let mut count = 0;
    tree.for_each_node_in_stable_order(|_| count += 1);
    assert_eq!(count, 10, "root, actual column and its eight declared descendants; no build nodes");
}

#[test]
fn recipe_z_order_last_value_and_capture_order_preserve_insertion_and_flex() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let (a, (), (b, ()), ()) = mount(
        &mut tree,
        root,
        flex(
            Flex::row(),
            (
                widget(Label::new("a"))
                    .with_z_order(-1)
                    .capture()
                    .with_z_order(9)
                    .with_flex(FlexParams::fixed(21.0)),
                widget(Label::new("static")).with_z_order(4).with_z_order(-7),
                flex(Flex::column(), ())
                    .with_z_order(2)
                    .capture()
                    .with_flex(FlexParams::fixed(22.0))
                    .with_z_order(-3),
                flex(Flex::column(), ()).with_z_order(5).with_z_order(12).with_flex(FlexParams::fixed(23.0)),
            ),
        ),
    )
    .unwrap();
    let parent = tree.children(root)[0];
    let children = tree.children(parent);
    assert_eq!(children[0], tree.resolve_widget(&a).unwrap());
    assert_eq!(children[2], tree.resolve_widget(&b).unwrap());
    assert_eq!(children.iter().map(|&n| tree.node(n).unwrap().z_order).collect::<Vec<_>>(), [9, -7, -3, 12]);
    assert_eq!(tree.node(parent).unwrap().z_order, 0);
    for (index, width) in [(0, 21.0), (2, 22.0), (3, 23.0)] {
        assert_eq!(tree.node(children[index]).unwrap().flex, FlexParams::fixed(width));
    }
    let before_capture = mount(&mut tree, root, widget(Label::new("last")).with_z_order(8).with_flex(FlexParams::fixed(24.0)).capture()).unwrap();
    assert_eq!(tree.node(tree.resolve_widget(&before_capture).unwrap()).unwrap().z_order, 8);
}

#[test]
fn scoped_propagated_child_error_removes_enclosing_candidates_and_prior_children_once() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let peer = mount(&mut tree, root, widget(Label::new("existing")).capture()).unwrap();
    let valid = External::new();
    let valid_life = (valid.unmounts.clone(), valid.drops.clone());
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("refused"));
    let bad_life = (bad.unmounts.clone(), bad.drops.clone());
    let result = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            build(|scope| {
                scope.mount(widget(valid).capture())?;
                scope.mount(flex(
                    Flex::row(),
                    build(|nested| {
                        nested.mount(widget(Label::new("earlier nested child")).capture())?;
                        nested.mount(widget(bad).capture())?;
                        Ok(())
                    }),
                ))?;
                Ok(())
            }),
        ),
    );
    assert!(matches!(result, Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
    assert_eq!(tree.children(root), [tree.resolve_widget(&peer).unwrap()]);
    assert_eq!(tree.drain_pending_removals().len(), 5);
    for (unmounts, drops) in [valid_life, bad_life] {
        assert_eq!((unmounts.get(), drops.get()), (1, 1));
    }
}

#[test]
fn scoped_handled_capture_error_allows_next_mount_without_duplicate_cleanup() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("refused"));
    let lifetime = (bad.unmounts.clone(), bad.drops.clone());
    let output = mount(
        &mut tree,
        root,
        flex(
            Flex::column(),
            build(|scope| {
                assert!(matches!(scope.mount(widget(bad).capture()), Err(MountError::Access(_))));
                scope.mount(widget(Label::new("following child")).capture())
            }),
        ),
    )
    .unwrap();
    let parent = tree.children(root)[0];
    assert_eq!(tree.children(parent), [tree.resolve_widget(&output).unwrap()]);
    assert_eq!(tree.drain_pending_removals().len(), 1);
    assert_eq!(tree.read_widget(&output, |w| w.text.clone()).unwrap(), "following child");
    assert_eq!((lifetime.0.get(), lifetime.1.get()), (1, 1));
}

#[test]
fn public_modal_frame_helper_returns_the_real_external_widget_output() {
    fn form(title: &str, value: External) -> impl Mount<Output = WidgetHandle<External>> {
        modal_frame(title, widget(value).capture()).with_header_icon(halcyon::core::icon::IconId::PLUS)
    }
    let value = External::new();
    let id = value.id;
    let mounts = value.mounts.clone();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let output = mount(&mut tree, root, form("External form", value)).unwrap();
    assert_eq!(mounts.get(), 1);
    assert_eq!(tree.read_widget(&output, Widget::id).unwrap(), id);
    let installed = tree.resolve_widget(&output).unwrap();
    drop(output);
    assert!(tree.node(installed).is_some(), "dropping output metadata does not unmount the form");
}

#[test]
fn group_box_recipe_binds_one_content_root_and_returns_its_exact_output() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let () = mount(&mut tree, root, group_box("Default", widget(Label::new("Static")))).unwrap();
    let value = Label::new("Value");
    let value_id = value.id();
    let background = Color::from_srgb(0.25, 0.5, 0.75, 0.5);
    let (body, (value,)) = mount(
        &mut tree,
        root,
        group_box("Configured", flex(Flex::row(), (widget(value).capture(),)).capture())
            .with_padding(2.0)
            .with_padding(6.0)
            .with_label_size(9.0)
            .with_label_size(13.0)
            .with_background(Color::from_hex(0x125437))
            .with_background(background)
            .with_flex(FlexParams::fixed(20.0))
            .with_flex(FlexParams::fixed(80.0))
            .with_z_order(-1)
            .with_z_order(7),
    )
    .unwrap();

    let [default, configured] = <[NodeId; 2]>::try_from(tree.children(root)).unwrap();
    let [leaf] = <[NodeId; 1]>::try_from(tree.children(default)).unwrap();
    let body_node = tree.resolve_widget(&body).unwrap();
    for (node, content, label, placement, z_order, padding, size, background) in [
        (default, leaf, "Default", FlexParams::default(), 0, 8.0, 14.0, None),
        (configured, body_node, "Configured", FlexParams::fixed(80.0), 7, 6.0, 13.0, Some(background)),
    ] {
        let installed = tree.node(node).unwrap();
        let group = installed.widget().as_any().downcast_ref::<GroupBox>().unwrap();
        assert_eq!(group.label, label);
        assert_eq!(group.content, Some(content));
        assert_eq!(group.label_size, size);
        assert_eq!(group.background, background);
        assert_eq!([group.padding.left, group.padding.top, group.padding.right, group.padding.bottom], [padding; 4]);
        assert_eq!(installed.flex, placement);
        assert_eq!(installed.z_order, z_order);
        assert_eq!(tree.children(node), [content]);
        assert_eq!(tree.parent(content), Some(node));
    }
    let value_node = tree.resolve_widget(&value).unwrap();
    assert_eq!(tree.children(body_node), [value_node]);
    assert_eq!(tree.read_widget(&value, Widget::id).unwrap(), value_id);

    let retained = body.clone();
    drop((body, (value,)));
    assert_eq!(tree.resolve_widget(&retained), Ok(body_node));

    tree.remove_node(configured);
    assert_eq!(tree.resolve_widget(&retained), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.children(root), [default]);
}

#[test]
fn group_box_recipe_content_error_retires_only_its_candidate() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let sibling = mount(&mut tree, root, widget(Label::new("Existing")).capture()).unwrap();
    let valid = External::new();
    let lifetime = (valid.mounts.clone(), valid.unmounts.clone(), valid.drops.clone());
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("Refused"));
    let result = mount(
        &mut tree,
        root,
        group_box(
            "Candidate",
            flex(
                Flex::column(),
                build(|scope| {
                    scope.mount(widget(valid).capture())?;
                    scope.mount(widget(bad).capture())
                }),
            ),
        ),
    );
    assert!(matches!(result, Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 1, 1));
    assert_eq!(tree.drain_pending_removals().len(), 4);
    assert_eq!(tree.children(root), [tree.resolve_widget(&sibling).unwrap()]);
    assert_eq!(tree.read_widget(&sibling, |label| label.text.clone()).unwrap(), "Existing");
}

#[test]
fn button_recipe_binds_caption_output_and_activates_through_pointer_release() {
    use halcyon::{
        core::{
            app::{EngineTicker, build_scene_with_appearance},
            event::{FusedInputEvent, InteractionDomains, PointerButton, PointerDevice, WindowId},
            event_router::EventRouter,
            layout_transition::ActiveLayoutTransitions,
            math::{Point, Size},
            theme::Theme,
            transition::TransitionLayer,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
    };
    use std::time::Instant;

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row().with_spacing(12.0)), None, 0);
    let () = mount(&mut tree, root, button(widget(Label::new("Passive")))).unwrap();
    let clicks = Rc::new(Cell::new(0));
    let superseded = clicks.clone();
    let active = clicks.clone();
    let label = Label::new("Run");
    let label_id = label.id();
    let caption = mount(
        &mut tree,
        root,
        button(widget(label).capture())
            .on_click(move || superseded.set(superseded.get() + 100))
            .on_click(move || active.set(active.get() + 1))
            .with_flex(FlexParams::fixed(48.0))
            .with_flex(FlexParams::fixed(72.0))
            .with_z_order(-1)
            .with_z_order(7),
    )
    .unwrap();

    let [passive, configured] = <[NodeId; 2]>::try_from(tree.children(root)).unwrap();
    let caption_node = tree.resolve_widget(&caption).unwrap();
    let passive_node = tree.children(passive)[0];
    for (host, child, placement, z_order, has_callback) in [
        (passive, passive_node, FlexParams::default(), 0, false),
        (configured, caption_node, FlexParams::fixed(72.0), 7, true),
    ] {
        let entry = tree.node(host).unwrap();
        let button = entry.widget().as_any().downcast_ref::<Button>().unwrap();
        assert_eq!(button.child, Some(child));
        assert!(button.text.is_none());
        assert_eq!(button.on_click.is_some(), has_callback);
        assert_eq!(entry.flex, placement);
        assert_eq!(entry.z_order, z_order);
        assert_eq!(tree.children(host), [child]);
        assert_eq!(tree.parent(child), Some(host));
    }
    assert_eq!(tree.node_count(), 5);
    assert_eq!(tree.read_widget(&caption, Widget::id), Ok(label_id));
    assert!(tree.read_widget(&caption, |label| label.text == "Run").unwrap());

    let theme = Theme::light();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut domains = InteractionDomains::new();
    EngineTicker::new(Instant::now()).begin_frame();
    build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(240.0, 84.0)),
        &theme,
        &mut text,
        &halcyon::core::icons::builtin_registry(),
        0,
        0.0,
        &mut TransitionLayer::default(),
        &mut ActiveLayoutTransitions::default(),
        None,
        1.0,
        None,
        None,
        false,
        &mut Vec::new(),
        None,
        &domains,
        WindowId::PRIMARY,
    );
    let face = tree.get_absolute_paint_rect(configured).unwrap();
    assert!(face.width > 0.0 && face.height > 0.0);
    let pos = Point::new(face.x + face.width * 0.5, face.y + face.height * 0.5);
    assert_eq!(tree.hit_test(pos.x, pos.y).unwrap().widget_id, tree.node(configured).unwrap().id());

    let mut router = EventRouter::new();
    let mut bindings = BindingRegistry::new();
    router.route_input_event(
        &mut tree,
        FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        },
        Some(root),
        &mut text,
        None,
        domains.primary_state_mut(),
        &mut bindings,
    );
    assert_eq!(clicks.get(), 0);
    assert!(domains.primary_state().pointer_capture_manager.is_any_captured());
    router.route_input_event(
        &mut tree,
        FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        },
        Some(root),
        &mut text,
        None,
        domains.primary_state_mut(),
        &mut bindings,
    );
    assert_eq!(clicks.get(), 1);
    assert!(!domains.primary_state().pointer_capture_manager.is_any_captured());
    assert_eq!(tree.resolve_widget(&caption), Ok(caption_node));
}

#[test]
fn button_recipe_caption_error_retires_only_its_candidate() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let sibling = mount(&mut tree, root, button(widget(Label::new("Existing")).capture())).unwrap();
    let owner = tree.parent(tree.resolve_widget(&sibling).unwrap()).unwrap();
    let valid = External::new();
    let lifetime = (valid.mounts.clone(), valid.unmounts.clone(), valid.drops.clone());
    let mut bad = External::new();
    bad.refused_adapter = Some(Label::new("Refused"));
    let mut caption_error = None;
    let result = mount(
        &mut tree,
        root,
        button(flex(
            Flex::row(),
            build(|scope| {
                scope.mount(widget(valid).capture())?;
                scope.mount(widget(bad).capture()).inspect_err(|error| {
                    if let MountError::Access(error) = error {
                        caption_error = Some(error.clone());
                    }
                })
            }),
        )),
    );
    assert!(matches!(caption_error, Some(WidgetAccessError::TypeMismatch { .. })));
    assert_eq!(result.unwrap_err(), MountError::Access(caption_error.unwrap()));
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 1, 1));
    assert_eq!(tree.drain_pending_removals().len(), 4);
    assert_eq!(tree.children(root), [owner]);
    assert_eq!(tree.children(owner), [tree.resolve_widget(&sibling).unwrap()]);
    assert!(tree.read_widget(&sibling, |label| label.text == "Existing").unwrap());
}

#[test]
fn scroll_area_recipe_preserves_vertical_content_and_placement() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let () = mount(&mut tree, root, scroll_area(flex(Flex::column(), ()))).unwrap();

    let body = Flex::column();
    let body_id = body.id();
    let body_flex = FlexParams::fixed(32.0);
    let outer_flex = FlexParams::flexible(1.0);
    let (body, ()) = mount(
        &mut tree,
        root,
        scroll_area(flex(body, ()).with_flex(body_flex).with_z_order(3).capture())
            .with_flex(FlexParams::fixed(50.0))
            .with_flex(outer_flex)
            .with_z_order(-1)
            .with_z_order(7),
    )
    .unwrap();

    let [default, configured] = <[NodeId; 2]>::try_from(tree.children(root)).unwrap();
    let [default_body] = <[NodeId; 1]>::try_from(tree.children(default)).unwrap();
    let body_node = tree.resolve_widget(&body).unwrap();
    assert_eq!(tree.node_count(), 5);
    for (host, child, outer_placement, outer_z, body_placement, body_z) in [
        (default, default_body, FlexParams::default(), 0, FlexParams::default(), 0),
        (configured, body_node, outer_flex, 7, body_flex, 3),
    ] {
        let host_node = tree.node(host).unwrap();
        let scroll = host_node.widget().as_any().downcast_ref::<ScrollArea>().unwrap();
        assert_eq!(scroll.supported_scroll_axis(), ScrollAxis::Vertical);
        assert_eq!(scroll.content(), child);
        assert_eq!(host_node.flex, outer_placement);
        assert_eq!(host_node.z_order, outer_z);
        assert_eq!(tree.children(host), [child]);
        assert_eq!(tree.parent(child), Some(host));

        let child_node = tree.node(child).unwrap();
        assert!(child_node.widget().as_any().is::<Flex>());
        assert_eq!(child_node.flex, body_placement);
        assert_eq!(child_node.z_order, body_z);
    }
    assert_eq!(tree.read_widget(&body, Widget::id), Ok(body_id));
    let retained = body.clone();
    drop(body);
    assert_eq!(tree.resolve_widget(&retained), Ok(body_node));

    tree.remove_node(configured);
    assert_eq!(tree.resolve_widget(&retained), Err(WidgetAccessError::RetiredMount));
    assert_eq!(tree.children(root), [default]);
    assert_eq!(tree.children(default), [default_body]);
}

#[test]
fn scroll_area_recipe_horizontal_opt_in_preserves_vertical_scrolling_and_content_roles() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let configured_flex = FlexParams::flexible(1.0);
    for (recipe, axis, placement, z_order) in [
        (scroll_area(widget(Label::new("Default"))), ScrollAxis::Vertical, FlexParams::default(), 0),
        (
            scroll_area(widget(Label::new("Both")))
                .with_horizontal_scrollbar(true)
                .with_flex(configured_flex)
                .with_z_order(2),
            ScrollAxis::Both,
            configured_flex,
            2,
        ),
        (
            scroll_area(widget(Label::new("Vertical again")))
                .with_horizontal_scrollbar(true)
                .with_horizontal_scrollbar(false),
            ScrollAxis::Vertical,
            FlexParams::default(),
            0,
        ),
    ] {
        let () = mount(&mut tree, root, recipe).unwrap();
        let host = *tree.children(root).last().unwrap();
        let node = tree.node(host).unwrap();
        let scroll = node.widget().as_any().downcast_ref::<ScrollArea>().unwrap();
        let [content] = <[NodeId; 1]>::try_from(tree.children(host)).unwrap();
        assert_eq!(scroll.supported_scroll_axis(), axis);
        assert_eq!(scroll.content(), content);
        assert_eq!(tree.parent(content), Some(host));
        assert_eq!(node.flex, placement);
        assert_eq!(node.z_order, z_order);
        let child = tree.node(content).unwrap();
        assert!(child.widget().as_any().is::<Label>());
        assert_eq!(child.flex, FlexParams::default());
        assert_eq!(child.z_order, 0);
    }
    assert_eq!(tree.children(root).len(), 3);
    assert_eq!(tree.node_count(), 7);
}

#[test]
fn scroll_area_recipe_retires_only_its_candidate_on_content_error() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let sibling = mount(&mut tree, root, widget(Label::new("Existing")).capture()).unwrap();

    let content = External::new();
    let lifetime = (content.mounts.clone(), content.unmounts.clone(), content.drops.clone());
    let mut refused = External::new();
    refused.refused_adapter = Some(Label::new("Refused"));
    let result = mount(
        &mut tree,
        root,
        scroll_area(flex(
            Flex::column(),
            build(|scope| {
                scope.mount(widget(content).capture())?;
                scope.mount(widget(refused).capture())
            }),
        )),
    );
    assert!(matches!(result, Err(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
    assert_eq!((lifetime.0.get(), lifetime.1.get(), lifetime.2.get()), (1, 1, 1));
    assert_eq!(tree.drain_pending_removals().len(), 4);
    assert_eq!(tree.children(root), [tree.resolve_widget(&sibling).unwrap()]);
    assert_eq!(tree.read_widget(&sibling, |label| label.text.clone()).unwrap(), "Existing");
}

#[test]
fn split_pane_recipe_installs_nested_roles_and_retires_the_original_mounts() {
    use halcyon::{
        core::{
            app::{EngineTicker, build_scene_with_appearance},
            event::{FusedInputEvent, InteractionDomains, PointerButton, PointerButtonsState, PointerDevice, WindowId},
            event_router::EventRouter,
            layout_transition::ActiveLayoutTransitions,
            math::{Point, Size},
            theme::Theme,
            transition::TransitionLayer,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        widgets::screen_host::ScreenHost,
    };
    use std::time::Instant;

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
    let probe = External::new();
    let probe_id = probe.id();
    let mounts = probe.mounts.clone();
    let unmounts = probe.unmounts.clone();
    let leading = flex(Flex::column(), (widget(probe).capture(),)).with_z_order(4).capture();
    let trailing = split_pane(Axis::Vertical, widget(Label::new("Upper")).capture(), tree_view(configured_tree()).capture()).capture();
    let superseded = Rc::new(Cell::new(false));
    let invoked = superseded.clone();
    let ratio = Rc::new(Cell::new(None));
    let observed = ratio.clone();
    let recipe = split_pane(Axis::Horizontal, leading, trailing)
        .initial_ratio(0.8)
        .initial_ratio(0.25)
        .leading_min(180.0)
        .trailing_min(200.0)
        .with_compact_gutter(true)
        .with_interaction_policy(SplitPaneInteractionPolicy {
            divider_visibility: SplitPaneDividerVisibility::Always,
        })
        .on_ratio_changed(move |_| invoked.set(true))
        .on_ratio_changed(move |ratio| observed.set(Some(ratio)))
        .with_flex(FlexParams::fixed(50.0))
        .with_z_order(-1)
        .capture()
        .with_flex(FlexParams::flexible(1.0))
        .with_z_order(7);

    assert_eq!(mounts.get(), 0);
    assert_eq!(tree.node_count(), 1);
    let (main, ((left, (probe,)), (stacked, (upper, lower)))) = mount(&mut tree, root, recipe).unwrap();
    let main_node = tree.resolve_widget(&main).unwrap();
    let left_node = tree.resolve_widget(&left).unwrap();
    let stacked_node = tree.resolve_widget(&stacked).unwrap();
    let upper_node = tree.resolve_widget(&upper).unwrap();
    let lower_node = tree.resolve_widget(&lower).unwrap();
    for (split, node, side, leading, trailing) in [
        (&main, main_node, SplitPaneSide::Right, left_node, stacked_node),
        (&stacked, stacked_node, SplitPaneSide::Bottom, upper_node, lower_node),
    ] {
        assert_eq!(
            tree.read_widget(split, |split| (split.placement(), split.leading, split.trailing)),
            Ok((SplitPanePlacement { side, collapsed: false }, leading, trailing))
        );
        assert_eq!(tree.children(node), [leading, trailing]);
        assert_eq!(tree.parent(leading), Some(node));
        assert_eq!(tree.parent(trailing), Some(node));
    }
    assert_eq!(tree.children(root), [main_node]);
    assert_eq!(tree.children(left_node), [tree.resolve_widget(&probe).unwrap()]);
    assert_eq!(tree.read_widget(&probe, Widget::id), Ok(probe_id));
    assert_eq!(tree.read_widget(&stacked, |split| split.on_ratio_changed.is_none()), Ok(true));
    assert_eq!(tree.node(main_node).unwrap().z_order, 7);
    assert_eq!(tree.get_flex(main_node), FlexParams::flexible(1.0));
    assert_eq!(tree.node(left_node).unwrap().z_order, 4);
    assert_eq!(tree.get_flex(stacked_node), FlexParams::default());
    assert_eq!(tree.node(stacked_node).unwrap().z_order, 0);
    tree_topology(&tree, lower_node, ScrollAxis::Vertical);
    assert_eq!(tree.node_count(), 10);
    assert_eq!(mounts.get(), 1);

    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut domains = InteractionDomains::new();
    EngineTicker::new(Instant::now()).begin_frame();
    build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(600.0, 403.0)),
        &Theme::light(),
        &mut text,
        &halcyon::core::icons::builtin_registry(),
        0,
        0.0,
        &mut TransitionLayer::default(),
        &mut ActiveLayoutTransitions::default(),
        None,
        1.0,
        None,
        None,
        false,
        &mut Vec::new(),
        None,
        &domains,
        WindowId::PRIMARY,
    );
    let rect = |node| tree.get_absolute_paint_rect(node).unwrap();
    let left_rect = rect(left_node);
    assert_eq!(left_rect, RectF::new(0.0, 0.0, 180.0, 403.0));
    assert_eq!(rect(stacked_node), RectF::new(180.0, 0.0, 420.0, 403.0));
    assert_eq!(rect(upper_node), RectF::new(180.0, 0.0, 420.0, 200.0));
    assert_eq!(rect(lower_node), RectF::new(180.0, 203.0, 420.0, 200.0));

    let start = Point::new(left_rect.right(), 70.0);
    let end = Point::new(start.x + 60.0, start.y);
    let time = Instant::now();
    let mut router = EventRouter::new();
    let mut bindings = BindingRegistry::new();
    for event in [
        FusedInputEvent::PointerDown {
            window_id: WindowId::PRIMARY,
            time,
            pos: start,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
            click_count: 1,
        },
        FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time,
            pos: end,
            delta: (60.0, 0.0),
            device: PointerDevice::Mouse,
            buttons: PointerButtonsState {
                primary: true,
                ..Default::default()
            },
        },
        FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time,
            pos: end,
            device: PointerDevice::Mouse,
            button: PointerButton::Primary,
        },
    ] {
        router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
    }
    assert!(!superseded.get());
    assert!((ratio.get().unwrap() - 0.35).abs() < 0.001);
    assert!(!domains.primary_state().pointer_capture_manager.is_any_captured());

    let mounts = [main.erase(), left.erase(), probe.erase(), stacked.erase(), upper.erase(), lower.erase()];
    drop((main, left, probe, stacked, upper, lower));
    assert_eq!(tree.resolve_widget(&mounts[0]), Ok(main_node));
    tree.remove_node(main_node);
    assert_eq!(tree.children(root), []);
    assert_eq!(tree.node_count(), 1);
    assert_eq!(unmounts.get(), 1);
    for handle in mounts {
        assert_eq!(tree.resolve_widget(&handle), Err(WidgetAccessError::RetiredMount));
    }
}

#[test]
fn split_pane_recipe_round_trips_axis_preferences_and_keeps_authored_reset() {
    use halcyon::{
        core::{
            app::{EngineTicker, build_scene_with_appearance},
            event::{FusedInputEvent, InteractionDomains, PointerButton, PointerDevice, WindowId},
            event_router::EventRouter,
            layout_transition::ActiveLayoutTransitions,
            math::{Point, Size},
            theme::Theme,
            transition::TransitionLayer,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        widgets::{
            screen_host::ScreenHost,
            split_pane::{SplitPane, SplitPaneRatios},
        },
    };
    use std::time::Instant;

    fn frame(
        tree: &mut WidgetTree,
        root: NodeId,
        text: &mut FontManagerTextEngine,
        domains: &InteractionDomains,
        transitions: &mut TransitionLayer,
        active: &mut ActiveLayoutTransitions,
    ) {
        EngineTicker::new(Instant::now()).begin_frame();
        build_scene_with_appearance(
            tree,
            root,
            Constraints::tight(Size::new(803.0, 603.0)),
            &Theme::light(),
            text,
            &halcyon::core::icons::builtin_registry(),
            0,
            0.0,
            transitions,
            active,
            None,
            1.0,
            None,
            None,
            false,
            &mut Vec::new(),
            None,
            domains,
            WindowId::PRIMARY,
        );
    }

    for axis in [Axis::Horizontal, Axis::Vertical] {
        for seed_first in [false, true] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let seed = SplitPaneRatios::new(0.7, 0.3).unwrap();
            let calls = Rc::new(Cell::new(0));
            let observed = calls.clone();
            let last = Rc::new(Cell::new(None));
            let ratio = last.clone();
            let recipe = split_pane(axis, widget(Label::new("Primary")).capture(), widget(Label::new("Auxiliary")).capture());
            let recipe = if seed_first {
                recipe.with_preferred_ratios(seed).initial_ratio(0.25)
            } else {
                recipe.initial_ratio(0.25).with_preferred_ratios(seed)
            };
            let (split, (primary, auxiliary)) = mount(
                &mut tree,
                root,
                recipe
                    .on_ratio_changed(move |value| {
                        observed.set(observed.get() + 1);
                        ratio.set(Some(value));
                    })
                    .capture(),
            )
            .unwrap();
            let node = tree.resolve_widget(&split).unwrap();
            let primary_node = tree.resolve_widget(&primary).unwrap();
            assert_eq!(tree.read_widget(&split, SplitPane::preferred_ratios), Ok(Some(seed)));
            assert_eq!(calls.get(), 0);
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut domains = InteractionDomains::new();
            let mut transitions = TransitionLayer::default();
            let mut active = ActiveLayoutTransitions::default();
            frame(&mut tree, root, &mut text, &domains, &mut transitions, &mut active);
            let rect = tree.get_absolute_paint_rect(primary_node).unwrap();
            assert_eq!(if axis == Axis::Horizontal { rect.width } else { rect.height }, if axis == Axis::Horizontal { 560.0 } else { 180.0 });
            assert_eq!(tree.read_widget(&split, SplitPane::preferred_ratios), Ok(Some(seed)));
            assert_eq!(calls.get(), 0, "seed, layout and checked reads do not call the advisory");
            let pos = if axis == Axis::Horizontal {
                Point::new(rect.right() + 1.0, 40.0)
            } else {
                Point::new(40.0, rect.bottom() + 1.0)
            };
            let time = Instant::now();
            let mut router = EventRouter::new();
            let mut bindings = BindingRegistry::new();
            for event in [
                FusedInputEvent::PointerDown {
                    window_id: WindowId::PRIMARY,
                    time,
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    click_count: 2,
                },
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time,
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                },
            ] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
            }
            frame(&mut tree, root, &mut text, &domains, &mut transitions, &mut active);
            let rect = tree.get_absolute_paint_rect(primary_node).unwrap();
            assert_eq!(if axis == Axis::Horizontal { rect.width } else { rect.height }, if axis == Axis::Horizontal { 200.0 } else { 150.0 });
            assert_eq!((calls.get(), last.get()), (1, Some(0.25)), "the ordinary reset keeps its authored value");
            let saved = tree.read_widget(&split, SplitPane::preferred_ratios).unwrap().unwrap();
            let expected = if axis == Axis::Horizontal {
                SplitPaneRatios::new(0.25, 0.3)
            } else {
                SplitPaneRatios::new(0.7, 0.25)
            };
            assert_eq!(Some(saved), expected);
            tree.remove_node(node);
            assert_eq!(tree.read_widget(&split, SplitPane::preferred_ratios), Err(WidgetAccessError::RetiredMount));
            assert_eq!(tree.resolve_widget(&primary), Err(WidgetAccessError::RetiredMount));
            assert_eq!(tree.resolve_widget(&auxiliary), Err(WidgetAccessError::RetiredMount));
            let (restored, (new_primary, _)) = mount(
                &mut tree,
                root,
                split_pane(axis, widget(Label::new("Primary")).capture(), widget(Label::new("Auxiliary")))
                    .initial_ratio(0.25)
                    .with_preferred_ratios(saved)
                    .capture(),
            )
            .unwrap();
            assert_ne!(restored, split);
            assert_eq!(tree.read_widget(&restored, SplitPane::preferred_ratios), Ok(Some(saved)));
            assert_eq!(tree.read_widget(&split, SplitPane::preferred_ratios), Err(WidgetAccessError::RetiredMount));
            frame(&mut tree, root, &mut text, &domains, &mut transitions, &mut active);
            assert_eq!(tree.get_absolute_paint_rect(tree.resolve_widget(&new_primary).unwrap()).unwrap(), rect);
            assert_eq!(calls.get(), 1);
            assert_eq!(tree.children(root), [tree.resolve_widget(&restored).unwrap()]);
        }
    }
}

#[test]
fn split_pane_recipe_returns_the_original_panel_error_and_removes_only_the_candidate() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let sibling = mount(&mut tree, root, widget(Label::new("Existing sibling")).capture()).unwrap();
    let sibling_node = tree.resolve_widget(&sibling).unwrap();
    for leading_refused in [true, false] {
        let valid = External::new();
        let valid_lifetime = (valid.mounts.clone(), valid.unmounts.clone(), valid.drops.clone());
        let mut refused = External::new();
        refused.refused_adapter = Some(Label::new("Refused"));
        let refused_lifetime = (refused.mounts.clone(), refused.unmounts.clone(), refused.drops.clone());
        let expected = MountError::Access(WidgetAccessError::TypeMismatch {
            expected: std::any::type_name::<External>(),
            actual:   refused.debug_type_name(),
        });
        let (first, second) = if leading_refused { (refused, valid) } else { (valid, refused) };
        let result = mount(&mut tree, root, split_pane(Axis::Horizontal, widget(first).capture(), widget(second).capture()).capture());
        assert_eq!(result.err(), Some(expected));
        assert_eq!((refused_lifetime.0.get(), refused_lifetime.1.get(), refused_lifetime.2.get()), (1, 1, 1));
        let installed = usize::from(!leading_refused);
        assert_eq!((valid_lifetime.0.get(), valid_lifetime.1.get(), valid_lifetime.2.get()), (installed, installed, 1));
        assert_eq!(tree.drain_pending_removals().len(), 2 + installed);
        assert_eq!(tree.children(root), [sibling_node]);
        assert_eq!(tree.node_count(), 2);
        assert_eq!(tree.resolve_widget(&sibling), Ok(sibling_node));
    }
}

mod live_children {
    use super::*;
    use halcyon::{
        core::{
            app::{EngineTicker, layout_tree},
            composition::{ChildEditError, child_handles, clear_children, insert_child, move_child, remove_child, set_child_flex},
            math::Size,
            theme::Theme,
            widget_tree::ControlSubtreePlacement,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::scroll_area::ScrollArea,
    };
    use std::{error::Error, time::Instant};

    fn layout(tree: &mut WidgetTree, root: NodeId, ticker: &mut EngineTicker, text: &mut FontManagerTextEngine) {
        ticker.begin_frame();
        let size = Size::new(720.0, 240.0);
        {
            let _layout = LayoutAuthorityGuard::enter();
            layout_tree(tree, root, Constraints::tight(size), &Theme::default(), text, None);
        }
        tree.rebuild_hit_test_grid(RectF::new(0.0, 0.0, size.width, size.height));
    }

    #[test]
    fn composition_children_edits_preserve_live_fields_and_rederive_geometry() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row().with_spacing(12.0).with_align_items(Alignment::Stretch)), None, 0);
        let root_handle = tree.widget_handle::<Flex>(root).unwrap();
        let section = || Flex::column().with_spacing(6.0).with_align_items(Alignment::Stretch);
        let (source, (heading, footer)) = mount(
            &mut tree,
            root,
            flex(section(), (widget(Label::new("Drafts")).capture(), widget(Label::new("Draft notes")).capture()))
                .with_flex(FlexParams::flexible(1.0))
                .capture(),
        )
        .unwrap();
        let (destination, (review_heading,)) = mount(
            &mut tree,
            root,
            flex(section(), (widget(Label::new("Review")).capture(),))
                .with_flex(FlexParams::flexible(1.0))
                .capture(),
        )
        .unwrap();
        let probe = External::new();
        let lifecycle = (probe.mounts.clone(), probe.unmounts.clone(), probe.drops.clone());
        let original_flex = FlexParams::new(0.0, 1.0, 0.0);
        let (row, (row_layout, (probe,))) =
            insert_child(&mut tree, &source, 1, flex(section(), (widget(probe).capture(),)).with_flex(original_flex).with_z_order(-3).capture()).unwrap();
        let (field_root, field) = insert_child(&mut tree, &row_layout, 0, widget(TextField::new().with_text("Draft")).capture()).unwrap();

        assert_eq!(child_handles(&tree, &source).unwrap(), [heading.erase(), row.clone(), footer.erase()]);
        assert_eq!(child_handles(&tree, &row_layout).unwrap(), [field_root, probe.erase()]);
        assert!(tree.set_text_field_text(&field, "Filled address").unwrap());
        tree.update_widget(&field, |field, effects| {
            field.select_all();
            effects.invalidate_paint();
        })
        .unwrap();
        let edit_before = tree.read_widget(&field, TextField::capture_edit_handoff).unwrap().unwrap();
        assert_ne!(edit_before.selection_anchor_byte(), edit_before.selection_head_byte());

        assert_eq!(move_child(&mut tree, &source, &row, &source, 2), Ok(true));
        assert_eq!(child_handles(&tree, &source).unwrap(), [heading.erase(), footer.erase(), row.clone()]);
        assert_eq!(move_child(&mut tree, &source, &row_layout, &source, 0), Ok(true));
        assert_eq!(child_handles(&tree, &source).unwrap(), [row.clone(), heading.erase(), footer.erase()]);
        assert_eq!(move_child(&mut tree, &source, &row, &source, 0), Ok(false));

        let row_node = tree.resolve_widget(&row).unwrap();
        let field_node = tree.resolve_widget(&field).unwrap();
        let field_identity = tree.widget_id_for_node(field_node).unwrap();
        let source_node = tree.resolve_widget(&source).unwrap();
        let destination_node = tree.resolve_widget(&destination).unwrap();
        let mut ticker = EngineTicker::new(Instant::now());
        let mut text = FontManagerTextEngine::new_with_system_ui();
        layout(&mut tree, root, &mut ticker, &mut text);
        let old_field = tree.get_absolute_paint_rect(field_node).unwrap();
        let old_height = tree.get_rect(row_node).unwrap().height;
        let hit = |tree: &WidgetTree, rect: RectF| {
            tree.hit_test(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
                .map(|result| result.widget_id)
        };
        assert_eq!(hit(&tree, old_field), Some(field_identity));

        assert_eq!(move_child(&mut tree, &source, &row, &destination, 0), Ok(true));
        assert_eq!(tree.parent(row_node), Some(destination_node));
        assert_eq!(tree.parent(field_node), Some(row_node));
        assert_eq!(tree.resolve_widget(&row_layout), Ok(row_node));
        assert_eq!(tree.resolve_widget(&field), Ok(field_node));
        assert_eq!(tree.widget_id_for_node(field_node), Some(field_identity));
        assert_eq!(child_handles(&tree, &source).unwrap(), [heading.erase(), footer.erase()]);
        assert_eq!(child_handles(&tree, &destination).unwrap(), [row.clone(), review_heading.erase()]);
        assert_eq!(tree.node(row_node).unwrap().z_order, -3);
        assert_eq!(tree.get_flex(row_node), original_flex);
        assert_eq!((lifecycle.0.get(), lifecycle.1.get(), lifecycle.2.get()), (1, 0, 0));
        assert!(tree.drain_pending_removals().is_empty());
        assert!(tree.drain_pending_node_removals().is_empty());

        let edit_after = tree.read_widget(&field, TextField::capture_edit_handoff).unwrap().unwrap();
        assert_eq!(edit_after.text(), "Filled address");
        assert_eq!(edit_after.selection_anchor_byte(), edit_before.selection_anchor_byte());
        assert_eq!(edit_after.selection_head_byte(), edit_before.selection_head_byte());

        layout(&mut tree, root, &mut ticker, &mut text);
        let new_field = tree.get_absolute_paint_rect(field_node).unwrap();
        assert!(new_field.x > old_field.x);
        assert_eq!(hit(&tree, new_field), Some(field_identity));
        assert_ne!(hit(&tree, old_field), Some(field_identity));

        let grown = FlexParams::new(1.0, 0.0, 0.0);
        assert_eq!(set_child_flex(&mut tree, &destination, &row, grown), Ok(true));
        assert_eq!(set_child_flex(&mut tree, &destination, &row, grown), Ok(false));
        assert_eq!(tree.get_flex(row_node), grown);
        layout(&mut tree, root, &mut ticker, &mut text);
        assert!(tree.get_rect(row_node).unwrap().height > old_height);

        remove_child(&mut tree, &root_handle, &source).unwrap();
        assert!(tree.node(source_node).is_none());
        assert_eq!(tree.resolve_widget(&heading), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&footer), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&field), Ok(field_node));
        assert_eq!(tree.read_widget(&review_heading, |label| label.text.clone()).unwrap(), "Review");

        remove_child(&mut tree, &row_layout, &field).unwrap();
        let (_, replacement) = insert_child(&mut tree, &row_layout, 1, widget(TextField::new().with_text("New field")).capture()).unwrap();
        assert_eq!(tree.resolve_widget(&replacement), Ok(field_node));
        assert_eq!(remove_child(&mut tree, &row_layout, &field), Err(ChildEditError::Access(WidgetAccessError::RetiredMount)));
        assert_eq!(tree.read_widget(&replacement, |field| field.text().to_owned()).unwrap(), "New field");

        assert_eq!(clear_children(&mut tree, &destination), Ok(2));
        assert_eq!(clear_children(&mut tree, &destination), Ok(0));
        assert_eq!(tree.resolve_widget(&destination), Ok(destination_node));
        assert_eq!(tree.resolve_widget(&row), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&replacement), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&probe), Err(WidgetAccessError::RetiredMount));
        assert_eq!((lifecycle.0.get(), lifecycle.1.get(), lifecycle.2.get()), (1, 1, 1));
    }

    #[test]
    fn composition_children_refuses_before_installing_or_relinking() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let parent = tree.widget_handle::<Flex>(root).unwrap();
        let (_, (branch, ((nested, ()),))) =
            insert_child(&mut tree, &parent, 0, flex(Flex::column(), (flex(Flex::column(), ()).capture(),)).capture()).unwrap();
        let (_, (other, ())) = insert_child(&mut tree, &parent, 1, flex(Flex::column(), ()).capture()).unwrap();
        let initial = child_handles(&tree, &parent).unwrap();

        let mut foreign_tree = WidgetTree::new();
        let foreign_root = foreign_tree.create_root(Box::new(Flex::column()), None, 0);
        let foreign = foreign_tree.widget_handle::<Flex>(foreign_root).unwrap();
        let error = ChildEditError::Access(WidgetAccessError::WrongTree);
        assert!(error.source().unwrap().is::<WidgetAccessError>());
        assert_eq!(move_child(&mut tree, &other, &branch, &foreign, 0), Err(error));
        assert_eq!(remove_child(&mut tree, &other, &branch), Err(ChildEditError::NotAChild));
        assert_eq!(move_child(&mut tree, &parent, &branch, &branch, 0), Err(ChildEditError::Cycle));
        assert_eq!(move_child(&mut tree, &parent, &branch, &nested, 0), Err(ChildEditError::Cycle));
        assert_eq!(move_child(&mut tree, &parent, &branch, &parent, 2), Err(ChildEditError::OutOfBounds { index: 2, len: 1 }));

        let outside = External::new();
        let mount_count = outside.mounts.clone();
        assert_eq!(insert_child(&mut tree, &parent, 3, widget(outside).capture()).err(), Some(ChildEditError::OutOfBounds { index: 3, len: 2 }));
        assert_eq!(mount_count.get(), 0);
        let during_layout = External::new();
        let mount_count = during_layout.mounts.clone();
        {
            let _layout = LayoutAuthorityGuard::enter();
            assert_eq!(
                insert_child(&mut tree, &foreign, 0, widget(during_layout).capture()).err(),
                Some(ChildEditError::Access(WidgetAccessError::WrongPhase))
            );
        }
        assert_eq!(mount_count.get(), 0);
        {
            let _paint = PaintAuthorityGuard::enter();
            assert_eq!(clear_children(&mut tree, &foreign), Err(ChildEditError::Access(WidgetAccessError::WrongPhase)));
            assert_eq!(remove_child(&mut tree, &parent, &foreign), Err(ChildEditError::Access(WidgetAccessError::WrongPhase)));
        }

        for invalid in [
            FlexParams::new(f32::NAN, 1.0, 0.0),
            FlexParams::new(0.0, -1.0, 0.0),
            FlexParams::fixed(f32::INFINITY),
        ] {
            assert_eq!(set_child_flex(&mut tree, &parent, &branch, invalid), Err(ChildEditError::InvalidFlex));
        }
        assert_eq!(tree.get_flex(tree.resolve_widget(&branch).unwrap()), FlexParams::default());

        let order = tree.children(root);
        tree.set_control_subtree_order(root, &order, ControlSubtreePlacement::Main { z_index: 16 })
            .unwrap();
        let protected_insert = External::new();
        let mount_count = protected_insert.mounts.clone();
        assert_eq!(insert_child(&mut tree, &parent, 0, widget(protected_insert)).err(), Some(ChildEditError::ProtectedRole));
        assert_eq!(mount_count.get(), 0);
        assert_eq!(move_child(&mut tree, &parent, &branch, &parent, 1), Err(ChildEditError::ProtectedRole));
        assert_eq!(set_child_flex(&mut tree, &parent, &branch, FlexParams::fixed(50.0)), Err(ChildEditError::ProtectedRole));
        assert_eq!(remove_child(&mut tree, &parent, &branch), Err(ChildEditError::ProtectedRole));
        assert_eq!(clear_children(&mut tree, &parent), Err(ChildEditError::ProtectedRole));
        assert_eq!(child_handles(&tree, &parent).unwrap(), initial);
        assert_eq!(tree.children(root), order);
        assert!(tree.drain_pending_removals().is_empty());
    }

    #[test]
    fn composition_children_installation_failure_cleans_only_the_candidate() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let parent = tree.widget_handle::<Flex>(root).unwrap();
        let (_, established) = insert_child(&mut tree, &parent, 0, widget(Label::new("Established")).capture()).unwrap();
        let initial = child_handles(&tree, &parent).unwrap();

        let good = External::new();
        let good_counts = (good.mounts.clone(), good.unmounts.clone(), good.drops.clone());
        let mut bad = External::new();
        bad.refused_adapter = Some(Label::new("Refused capture"));
        let bad_counts = (bad.mounts.clone(), bad.unmounts.clone(), bad.drops.clone());
        let result = insert_child(&mut tree, &parent, 0, flex(Flex::column(), (widget(good).capture(), widget(bad).capture())).capture());
        let error = result.unwrap_err();
        assert!(matches!(error, ChildEditError::Mount(MountError::Access(WidgetAccessError::TypeMismatch { .. }))));
        assert!(error.source().unwrap().is::<MountError>());
        for counts in [good_counts, bad_counts] {
            assert_eq!((counts.0.get(), counts.1.get(), counts.2.get()), (1, 1, 1));
        }
        assert_eq!(tree.node_count(), 2);
        assert_eq!(child_handles(&tree, &parent).unwrap(), initial);
        assert_eq!(tree.read_widget(&established, |label| label.text.clone()).unwrap(), "Established");
    }

    #[test]
    fn composition_children_edits_wired_content_and_moves_the_component_whole() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::row()), None, 0);
        let ((source, ()), (destination, ())) =
            mount(&mut tree, root, flex(Flex::row(), (flex(Flex::column(), ()).capture(), flex(Flex::column(), ()).capture()))).unwrap();
        let (scroll, (content, (kept,))) =
            insert_child(&mut tree, &source, 0, scroll_area(flex(Flex::column(), (widget(Label::new("Content")).capture(),)).capture())).unwrap();
        let (field_root, field) = insert_child(&mut tree, &content, 0, widget(TextField::new().with_text("Retained")).capture()).unwrap();
        assert_eq!(child_handles(&tree, &content).unwrap(), [field_root.clone(), kept.erase()]);

        let content_node = tree.resolve_widget(&content).unwrap();
        let scroll_handle = tree.typed_widget_handle::<ScrollArea>(&scroll).unwrap();
        assert_eq!(tree.read_widget(&scroll_handle, ScrollArea::content).unwrap(), content_node);
        assert_eq!(move_child(&mut tree, &source, &scroll, &destination, 0), Ok(true));
        assert_eq!(tree.read_widget(&scroll_handle, ScrollArea::content).unwrap(), content_node);
        assert_eq!(tree.parent(content_node), Some(tree.resolve_widget(&scroll).unwrap()));
        assert_eq!(child_handles(&tree, &content).unwrap(), [field_root, kept.erase()]);
        assert_eq!(tree.read_widget(&field, |field| field.text().to_owned()).unwrap(), "Retained");
        remove_child(&mut tree, &destination, &scroll).unwrap();
        assert_eq!(tree.resolve_widget(&content), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.resolve_widget(&field), Err(WidgetAccessError::RetiredMount));
    }
}
