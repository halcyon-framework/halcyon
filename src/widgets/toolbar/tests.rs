use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        event::{FusedInputEvent, InteractionDomains, WindowId},
        event_router::EventRouter,
        icons::builtin_registry,
        layout::{Alignment, FlexParams},
        math::Point,
        theme::Theme,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::{actions::ActionId, binding_registry::BindingRegistry},
    widgets::{fixed_spacer::FixedSpacer, flex_spacer::FlexSpacer, text_field::TextField},
};

#[test]
fn desktop_chrome_toolbar_measures_actual_controls_on_both_axes() {
    use crate::{core::theme::DensityMode, widgets::button::Button};

    let mut text = FontManagerTextEngine::new_with_system_ui();
    let icons = builtin_registry();
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let toolbar = Toolbar::new().with_axis(axis).mount(&mut tree, root);
        let button = tree.add_child(toolbar.content, Box::new(Button::with_text("Apply")), None, 0);
        let live = tree.widget_handle::<Button>(button).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let bounds = Constraints::new(0.0, 340.0, 0.0, 120.0);
        for (density, height) in [(DensityMode::Compact, 22.0), (DensityMode::Regular, 26.0), (DensityMode::Comfortable, 30.0)] {
            let theme = Theme::dark_with_density(density);
            tree.mark_subtree_dirty(root);
            harness.frame(&mut tree, root, bounds, &theme, &mut text, &icons);
            let plate = tree.get_rect(toolbar.toolbar).unwrap();
            let viewport = tree.get_rect(toolbar.scroll).unwrap();
            let control = tree.get_rect(button).unwrap();
            assert_eq!(control.height, height);
            if axis == Axis::Horizontal {
                assert_eq!((viewport.x, viewport.y), (8.0, 5.0));
                assert_eq!(plate.height, height + 10.0);
            } else {
                assert_eq!((viewport.x, viewport.y), (5.0, 8.0));
                assert_eq!(plate.width, viewport.width + 10.0);
            }
            assert_eq!(tree.resolve_widget(&live), Ok(button));
        }
    }
}

fn axes(main: f32, cross: f32, axis: Axis) -> Size {
    if axis == Axis::Horizontal { Size::new(main, cross) } else { Size::new(cross, main) }
}
fn rect_main(rect: RectF, axis: Axis) -> f32 {
    if axis == Axis::Horizontal { rect.x } else { rect.y }
}
fn rect_cross(rect: RectF, axis: Axis) -> f32 {
    if axis == Axis::Horizontal { rect.y } else { rect.x }
}

#[test]
fn toolbar_scroll_wrap_axes_preserve_natural_groups_and_reachable_extent() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        for policy in [ToolbarOverflow::Scroll, ToolbarOverflow::Wrap] {
            let mut tree = WidgetTree::new();
            let container = if axis == Axis::Horizontal { Flex::column() } else { Flex::row() };
            let root = tree.create_root(Box::new(container.with_align_items(Alignment::Stretch)), None, 0);
            let bar = Toolbar::new()
                .with_axis(axis)
                .with_overflow(policy)
                .with_padding(EdgeInsets::zero())
                .with_group_spacing(8.0)
                .mount(&mut tree, root);
            let a = tree.add_child(bar.content, Box::new(ToolbarGroup::with_axis(axis).with_spacing(6.0)), None, 0);
            for main in [40.0, 30.0] {
                let size = axes(main, 20.0, axis);
                tree.add_child(a, Box::new(FixedSpacer::new(size.width, size.height)), None, 0);
            }
            let size = axes(60.0, 20.0, axis);
            tree.add_child(bar.content, Box::new(FixedSpacer::new(size.width, size.height)), None, 0);
            let space = tree.add_child(bar.content, Box::new(FlexSpacer::new()), None, 0);
            tree.set_flex(space, FlexParams::flexible(1.0));
            let b = tree.add_child(bar.content, Box::new(ToolbarGroup::with_axis(axis).with_boundary(ToolbarGroupBoundary::Divider)), None, 0);
            let size = axes(50.0, 30.0, axis);
            let last = tree.add_child(b, Box::new(FixedSpacer::new(size.width, size.height)), None, 0);
            let mount = tree.concrete_mount(tree.widget_id_for_node(last).unwrap()).unwrap();
            let mut harness = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new();
            let theme = Theme::light();
            let icons = builtin_registry();
            for main in [203.0, 202.0, 90.0, 400.0] {
                harness.frame(&mut tree, root, Constraints::tight(axes(main, 80.0, axis)), &theme, &mut text, &icons);
                let ar = tree.get_rect(a).unwrap();
                let br = tree.get_rect(b).unwrap();
                assert_eq!(tree.concrete_mount(tree.widget_id_for_node(last).unwrap()), Some(mount.clone()));
                let group_main = if axis == Axis::Horizontal { ar.width } else { ar.height };
                assert_eq!(group_main, 76.0, "natural children are never compressed");
                if policy == ToolbarOverflow::Wrap && main < 203.0 {
                    assert!(rect_cross(br, axis) > rect_cross(ar, axis));
                    assert_eq!(rect_main(br, axis), 0.0, "wrapped groups have no orphan boundary gap");
                } else {
                    let center = |rect: RectF| rect_cross(rect, axis) + if axis == Axis::Horizontal { rect.height } else { rect.width } * 0.5;
                    assert!((center(ar) - center(br)).abs() < 0.01, "units on one line use ordinary centered cross alignment");
                }
                let rect = tree.get_rect(bar.scroll).unwrap();
                let extent = tree.get_content_size(bar.content).unwrap();
                assert!(rect.width.is_finite() && rect.height.is_finite());
                if policy == ToolbarOverflow::Scroll && main < 203.0 {
                    assert!(if axis == Axis::Horizontal { extent.width > rect.width } else { extent.height > rect.height });
                    tree.node_mut(bar.scroll)
                        .unwrap()
                        .widget
                        .as_any_mut()
                        .downcast_mut::<ScrollArea>()
                        .unwrap()
                        .scroll_to(10_000.0, 10_000.0);
                    let scroll = tree.node(bar.scroll).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
                    assert!(if axis == Axis::Horizontal {
                        scroll.target_scroll_x() > 0.0
                    } else {
                        scroll.target_scroll_y() > 0.0
                    });
                }
                if main == 400.0 {
                    let scroll = tree.node(bar.scroll).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
                    assert_eq!((scroll.target_scroll_x(), scroll.target_scroll_y()), (0.0, 0.0));
                }
            }
            let quiet = harness.frame(&mut tree, root, Constraints::tight(axes(400.0, 80.0, axis)), &theme, &mut text, &icons);
            assert!(!quiet.visual_changed && !quiet.needs_next_frame);
        }
    }
}

#[test]
fn toolbar_mounted_editor_retains_real_capture_and_draft_across_wrap_and_scroll() {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let bar = Toolbar::new()
        .with_overflow(ToolbarOverflow::Wrap)
        .with_padding(EdgeInsets::zero())
        .mount(&mut tree, root);
    let group = tree.add_child(bar.content, Box::new(ToolbarGroup::new()), None, 0);
    let field = tree.add_child(group, Box::new(TextField::new().with_text("draft")), None, 0);
    tree.set_flex(field, FlexParams::fixed(160.0));
    tree.add_child(bar.content, Box::new(FixedSpacer::new(120.0, 70.0)), None, 0);
    let owner = tree.widget_id_for_node(field).unwrap();
    let mount = tree.concrete_mount(owner).unwrap();
    let theme = Theme::light();
    let mut text = FontManagerTextEngine::new();
    let mut domains = InteractionDomains::new();
    let mut router = EventRouter::new();
    let mut frames = RetainedSceneTestHarness::new();
    let icons = builtin_registry();
    frames.frame(&mut tree, root, Constraints::tight(Size::new(400.0, 100.0)), &theme, &mut text, &icons);
    router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
    assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), domains.primary_state_mut(), &mut text, None));
    router.route_input_event(
        &mut tree,
        FusedInputEvent::TextInput {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            text:      " retained".into(),
            modifiers: Default::default(),
        },
        Some(root),
        &mut text,
        None,
        domains.primary_state_mut(),
        &mut BindingRegistry::new(),
    );
    let expected = tree.node(field).unwrap().widget.as_any().downcast_ref::<TextField>().unwrap().text().to_owned();
    assert!(expected.contains("retained"));
    for width in [140.0, 70.0, 400.0] {
        frames.frame_with_appearance(&mut tree, root, Constraints::tight(Size::new(width, 100.0)), &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert_eq!(tree.concrete_mount(owner), Some(mount.clone()));
        assert_eq!(tree.node(field).unwrap().widget.as_any().downcast_ref::<TextField>().unwrap().text(), expected);
        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
    }
}

#[test]
fn toolbar_natural_and_cross_overflow_use_the_same_scroll_owner() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let bar = Toolbar::new().with_axis(axis).with_padding(EdgeInsets::all(5.0)).mount(&mut tree, root);
        let size = axes(180.0, 110.0, axis);
        tree.add_child(bar.content, Box::new(FixedSpacer::new(size.width, size.height)), None, 0);
        let mut frames = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let theme = Theme::light();
        frames.frame(&mut tree, root, Constraints::unbounded(), &theme, &mut text, &builtin_registry());
        let natural = tree.get_rect(bar.toolbar).unwrap();
        assert_eq!((natural.width, natural.height), (size.width + 10.0, size.height + 10.0));
        for allocation in [axes(70.0, 45.0, axis), Size::zero(), axes(250.0, 150.0, axis)] {
            // Tighten the real toolbar itself, as a parent allocation does. The
            // mounted scroll child remains the owner of both overflow axes.
            frames.frame(&mut tree, bar.toolbar, Constraints::tight(allocation), &theme, &mut text, &builtin_registry());
            let viewport = tree.get_rect(bar.scroll).unwrap();
            assert!(viewport.width <= allocation.width && viewport.height <= allocation.height);
            let area = tree.node_mut(bar.scroll).unwrap().widget.as_any_mut().downcast_mut::<ScrollArea>().unwrap();
            area.scroll_to(10_000.0, 10_000.0);
            if allocation.width > size.width && allocation.height > size.height {
                assert_eq!((area.target_scroll_x(), area.target_scroll_y()), (0.0, 0.0));
            } else {
                assert!(area.target_scroll_x() > 0.0 && area.target_scroll_y() > 0.0);
            }
        }
    }
}

#[test]
fn toolbar_focus_reveal_reaches_the_actual_horizontal_child_and_retires_its_hit() {
    use crate::{core::app::post_layout_reveal_focused_widget, widgets::button::Button};
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let bar = Toolbar::new().with_padding(EdgeInsets::zero()).mount(&mut tree, root);
    tree.add_child(bar.content, Box::new(FixedSpacer::horizontal(280.0)), None, 0);
    let button = tree.add_child(bar.content, Box::new(Button::with_text("Last")), None, 0);
    let owner = tree.widget_id_for_node(button).unwrap();
    let mut frames = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let theme = Theme::light();
    let bounds = Constraints::tight(Size::new(150.0, 60.0));
    frames.frame(&mut tree, root, bounds, &theme, &mut text, &builtin_registry());
    post_layout_reveal_focused_widget(&mut tree, owner);
    let area = tree.node_mut(bar.scroll).unwrap().widget.as_any_mut().downcast_mut::<ScrollArea>().unwrap();
    let target = area.target_scroll_x();
    assert!(target > 0.0, "ordinary focus reveal reaches the off-viewport toolbar child");
    area.scroll_to(target, 0.0);
    tree.mark_paint_dirty(bar.scroll);
    frames.frame(&mut tree, root, bounds, &theme, &mut text, &builtin_registry());
    let rect = tree.get_absolute_paint_rect(button).unwrap();
    let pos = Point::new(rect.center().x - target, rect.center().y);
    assert_eq!(tree.hit_test(pos.x, pos.y).unwrap().widget_id, owner);
    let container = tree.get_absolute_paint_rect(bar.scroll).unwrap();
    let rail = Point::new(container.x + 8.0, container.bottom() - 3.0);
    assert_eq!(
        tree.hit_test(rail.x, rail.y).unwrap().widget_id,
        tree.widget_id_for_node(bar.scroll).unwrap(),
        "the clearance preserves the actual scrollbar target"
    );
    let mut router = EventRouter::new();
    let mut domains = InteractionDomains::new();
    let mut bindings = BindingRegistry::new();
    for event in [
        FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        web_time::Instant::now(),
            pos:         rail,
            device:      crate::core::event::PointerDevice::Mouse,
            button:      crate::core::event::PointerButton::Primary,
            click_count: 1,
        },
        FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            pos:       rail,
            device:    crate::core::event::PointerDevice::Mouse,
            button:    crate::core::event::PointerButton::Primary,
        },
    ] {
        router.route_input_event(&mut tree, event, Some(root), &mut text, None, domains.primary_state_mut(), &mut bindings);
    }
    assert!(
        tree.node(bar.scroll)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<ScrollArea>()
            .unwrap()
            .target_scroll_x()
            < target,
        "ordinary track activation scrolls the same owner"
    );
    tree.remove_node(button);
    frames.frame(&mut tree, root, bounds, &theme, &mut text, &builtin_registry());
    assert!(tree.find_node_by_widget_id(owner).is_none());
    assert!(tree.hit_test(pos.x, pos.y).is_none_or(|hit| hit.widget_id != owner));
}

#[test]
fn toolbar_explicit_bounded_slot_reaches_a_real_viewport_dependent_child() {
    use crate::widgets::container::Container;
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let bar = Toolbar::new().with_padding(EdgeInsets::zero()).mount(&mut tree, root);
    let slot = tree.add_child(bar.content, Box::new(Container::empty().with_width(120.0).with_height(50.0)), None, 0);
    let plot = tree.add_child(slot, Box::new(crate::plot::Plot::new()), None, 0);
    assert!(tree.needs_viewport_constraint(plot));
    let mut frames = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    for constraints in [
        Constraints::unbounded(),
        Constraints::tight(Size::new(80.0, 30.0)),
        Constraints::tight(Size::new(220.0, 100.0)),
    ] {
        frames.frame(&mut tree, root, constraints, &Theme::light(), &mut text, &builtin_registry());
        let rect = tree.get_rect(plot).unwrap();
        assert_eq!((rect.width, rect.height), (120.0, 50.0));
        let area = tree.node(bar.scroll).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
        assert!(area.target_scroll_x().is_finite() && area.target_scroll_y().is_finite());
    }
}

#[test]
fn toolbar_real_dropdown_reanchors_after_wrap_and_retires_an_armed_row_on_removal() {
    use crate::{
        core::event::{PointerButton, PointerDevice, PointerRouteOrigin},
        model::{dropdown_menu::dropdown_menu_handle, menu_item::MenuItem},
        widgets::dropdown_menu::DropdownMenu,
    };
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let bar = Toolbar::new()
        .with_overflow(ToolbarOverflow::Wrap)
        .with_padding(EdgeInsets::zero())
        .mount(&mut tree, root);
    tree.add_child(bar.content, Box::new(FixedSpacer::new(220.0, 28.0)), None, 0);
    let (handle, selected) = dropdown_menu_handle();
    let mut dropdown = DropdownMenu::new(handle.clone(), "Commands");
    dropdown.set_actions(vec![MenuItem::ActionRow {
        id:       7,
        label:    "Command".into(),
        icon:     None,
        shortcut: None,
        disabled: false,
        submenu:  None,
    }]);
    let menu = tree.add_child(bar.content, Box::new(dropdown), None, 0);
    let owner = tree.widget_id_for_node(menu).unwrap();
    let mount = tree.concrete_mount(owner).unwrap();
    let theme = Theme::light();
    let mut frames = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let mut domains = InteractionDomains::new();
    let mut router = EventRouter::new();
    let mut bindings = BindingRegistry::new();
    frames.frame(&mut tree, root, Constraints::tight(Size::new(500.0, 180.0)), &theme, &mut text, &builtin_registry());
    router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
    assert!(router.handle_engine_action(&mut tree, ActionId::ENTER_WIDGET, Some(root), domains.primary_state_mut(), &mut text, None));
    assert!(handle.borrow().is_open());
    let old = tree.get_absolute_paint_rect(menu).unwrap();
    frames.frame_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(180.0, 180.0)),
        &theme,
        &mut text,
        &builtin_registry(),
        &domains,
        WindowId::PRIMARY,
    );
    assert_eq!(tree.concrete_mount(owner), Some(mount));
    let current = tree.get_absolute_paint_rect(menu).unwrap();
    assert!(current.y > old.y, "the same open trigger moved to its wrapped line");
    let point = Point::new(current.x + 12.0, current.bottom() + 12.0);
    let (hit, origin) = tree.hit_test_for_routing(point.x, point.y).expect("actual reanchored menu row");
    assert_eq!(hit.widget_id, owner);
    assert_eq!(origin, PointerRouteOrigin::Overlay);
    router.route_input_event(
        &mut tree,
        FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        web_time::Instant::now(),
            pos:         point,
            device:      PointerDevice::Mouse,
            button:      PointerButton::Primary,
            click_count: 1,
        },
        Some(root),
        &mut text,
        None,
        domains.primary_state_mut(),
        &mut bindings,
    );
    tree.remove_node(menu);
    assert!(!handle.borrow().is_open(), "the actual dropdown owner retires its session on unmount");
    frames.frame_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(180.0, 180.0)),
        &theme,
        &mut text,
        &builtin_registry(),
        &domains,
        WindowId::PRIMARY,
    );
    router.route_input_event(
        &mut tree,
        FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time:      web_time::Instant::now(),
            pos:       point,
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
        },
        Some(root),
        &mut text,
        None,
        domains.primary_state_mut(),
        &mut bindings,
    );
    assert_eq!(selected.get(), None, "a removed armed row cannot emit its command");
    assert!(tree.hit_test(point.x, point.y).is_none_or(|hit| hit.widget_id != owner));
}

#[test]
fn toolbar_cross_alignment_is_explicit_and_legacy_centered() {
    use crate::core::composition::{mount, toolbar, toolbar_group, widget};
    for captured in [false, true] {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            for start in [false, true] {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(Flex::column()), None, 0);
                let mut bar = Toolbar::new().with_axis(axis).with_padding(EdgeInsets::zero()).with_group_spacing(8.0);
                if start {
                    bar = bar.with_cross_alignment(Alignment::Start);
                }
                let first = axes(40.0, 20.0, axis);
                let second = axes(70.0, 40.0, axis);
                let (bar, a, b) = if captured {
                    let (bar, ((a, ((),)), (b, ((),)))) = mount(
                        &mut tree,
                        root,
                        toolbar(
                            bar,
                            (
                                toolbar_group(ToolbarGroup::with_axis(axis), (widget(FixedSpacer::new(first.width, first.height)),)).capture(),
                                toolbar_group(
                                    ToolbarGroup::with_axis(axis).with_boundary(ToolbarGroupBoundary::Divider),
                                    (widget(FixedSpacer::new(second.width, second.height)),),
                                )
                                .capture(),
                            ),
                        )
                        .capture(),
                    )
                    .unwrap();
                    (tree.resolve_widget(&bar).unwrap(), tree.resolve_widget(&a).unwrap(), tree.resolve_widget(&b).unwrap())
                } else {
                    let mounted = bar.mount(&mut tree, root);
                    let a = tree.add_child(mounted.content, Box::new(ToolbarGroup::with_axis(axis)), None, 0);
                    tree.add_child(a, Box::new(FixedSpacer::new(first.width, first.height)), None, 0);
                    let b = tree.add_child(mounted.content, Box::new(ToolbarGroup::with_axis(axis).with_boundary(ToolbarGroupBoundary::Divider)), None, 1);
                    tree.add_child(b, Box::new(FixedSpacer::new(second.width, second.height)), None, 0);
                    (mounted.toolbar, a, b)
                };
                let mut frames = RetainedSceneTestHarness::new();
                frames.frame(
                    &mut tree,
                    root,
                    Constraints::tight(axes(160.0, 120.0, axis)),
                    &Theme::light(),
                    &mut FontManagerTextEngine::new(),
                    &builtin_registry(),
                );
                assert!(tree.node(bar).unwrap().widget.deferred_wiring().unwrap().is_sealed());
                let ar = tree.get_rect(a).unwrap();
                let br = tree.get_rect(b).unwrap();
                if start {
                    assert_eq!(rect_cross(ar, axis), rect_cross(br, axis));
                    assert_eq!(rect_cross(ar, axis), 0.0);
                } else {
                    let extent = |r: RectF| if axis == Axis::Horizontal { r.height } else { r.width };
                    assert_eq!(rect_cross(ar, axis) + extent(ar) * 0.5, rect_cross(br, axis) + extent(br) * 0.5);
                    assert_ne!(rect_cross(ar, axis), rect_cross(br, axis), "default remains centered for both direct and captured mounts");
                }
            }
        }
    }
}
