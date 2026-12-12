use super::*;
use crate::{
    core::{
        app::RetainedSceneTestFrame,
        composition::{SeparatorOwner, SharedEdgeRole, SharedSurfaceEdge, flex, mount, panel, shared_surface, split_pane, widget},
        layout::{Alignment, Axis, Padding},
        widget_tree::{NodeId, WidgetHandle},
    },
    model::tab_bar::tab_bar_sink,
    widgets::{
        panel::Panel,
        split_pane::{SplitPane, SplitPaneDividerVisibility, SplitPaneInteractionPolicy},
        tab_bar::{TabBar, TabId},
    },
};

fn frame(
    tree: &mut WidgetTree,
    root: NodeId,
    retained: &mut RetainedSceneTestHarness,
    renderer: &mut WgpuRenderer,
    theme: &Theme,
    width: f32,
    height: f32,
) -> RetainedSceneTestFrame {
    retained.frame(tree, root, Constraints::tight(Size::new(width, height)), theme, renderer.text_engine_mut(), &builtin_registry())
}
fn render(renderer: &mut WgpuRenderer, compositor: &Compositor, surface: SurfaceId, scale: f32, frame: &RetainedSceneTestFrame) -> Vec<u8> {
    let mut scene = SceneBuilder::new();
    scene.push_retained_fragment(frame.scene_root.clone().into());
    let plan = DrawPlanBuilder::new()
        .build_multi(&HashMap::from([(surface, scene.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
        .unwrap();
    let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual shared surface widgets");
    read_compiled_surface(renderer, &compiled, surface).expect("actual GPU shared-surface readback")
}
fn at(bytes: &[u8], width: u32, scale: f32, x: f32, y: f32) -> [u8; 4] {
    pixel_at(bytes, (width as f32 * scale) as u32, (x * scale) as u32, (y * scale) as u32)
}
fn distance(a: [u8; 4], b: [u8; 4]) -> u16 {
    a[..3].iter().zip(&b[..3]).map(|(a, b)| u16::from(a.abs_diff(*b))).sum()
}
fn tabs() -> TabBar {
    let mut tabs = TabBar::new(tab_bar_sink());
    tabs.set_tabs(&[
        (TabId(1), "First document", true),
        (TabId(2), "Second document", true),
        (TabId(3), "Third document", true),
        (TabId(4), "Fourth document", true),
    ]);
    tabs.set_active_tab(Some(TabId(1)));
    tabs
}
fn surface() -> crate::core::composition::PanelRecipe<crate::core::composition::FlexRecipe<()>> {
    panel(flex(Flex::column(), ()))
        .with_padding(Padding::zero())
        .with_border(crate::core::paint::Color::TRANSPARENT, 0.0)
        .with_theme_border()
}
fn rect<W: crate::core::widget::Widget>(tree: &WidgetTree, handle: &WidgetHandle<W>) -> RectF {
    tree.get_absolute_paint_rect(tree.resolve_widget(handle).unwrap()).unwrap()
}

#[test]
fn shared_surfaces_actual_tab_panel_full_partial_zero_resize_and_themes_gpu() {
    for scale in [1.0, 1.25, 2.0] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(360, 180, scale).expect("native GPU adapter");
        for theme in [Theme::light(), Theme::dark()] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
            let owner = tree.widget_handle::<Flex>(root).unwrap();
            let bar = mount(&mut tree, root, widget(tabs()).capture()).unwrap();
            let (panel, ()) = mount(&mut tree, root, surface().with_flex(FlexParams::flexible(1.0))).unwrap();
            shared_surface(&mut tree, SharedSurfaceEdge::tabs(&owner, &bar, &panel)).unwrap();
            let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
            for (width, selected, scroll) in [
                (360.0, Some(TabId(1)), 0.0),
                (180.0, Some(TabId(2)), 0.0),
                (180.0, Some(TabId(1)), 42.0),
                (180.0, Some(TabId(1)), 10000.0),
                (360.0, None, 0.0),
            ] {
                tree.update_widget(&bar, |bar, effects| {
                    bar.set_active_tab(selected);
                    bar.set_scroll_x(scroll);
                    effects.invalidate_layout();
                })
                .unwrap();
                let ready = frame(&mut tree, root, &mut retained, &mut renderer, &theme, width, 180.0);
                assert!(ready.scene_built);
                let pixels = render(&mut renderer, &compositor, target, scale, &ready);
                let bounds = rect(&tree, &bar);
                let panel_bounds = rect(&tree, &panel);
                assert_eq!(bounds.bottom(), panel_bounds.y, "real sibling placement, without external spacer");
                let span = tree
                    .read_widget(&bar, |bar| bar.selected_contact_span(bounds, scale, theme.ordinary_tab_bar()))
                    .unwrap()
                    .and_then(|r| r.intersection(&bounds));
                let interior = at(&pixels, 360, scale, width * 0.5, panel_bounds.y + 16.0);
                let mut joined_pixels = 0;
                for x in 10..(width * scale) as u32 - 10 {
                    let x = (x as f32 + 0.5) / scale;
                    let top = at(&pixels, 360, scale, x, panel_bounds.y + 0.5 / scale);
                    if span.is_some_and(|r| x >= r.x && x < r.right()) {
                        assert!(distance(top, interior) <= 3, "selected contact has no frame: {x} {top:?} {interior:?}");
                        let foot = at(&pixels, 360, scale, x, panel_bounds.y - 0.5 / scale);
                        assert!(distance(foot, interior) <= 3, "actual face and panel share contact fill");
                        joined_pixels += 1;
                    } else {
                        assert!(distance(top, interior) > 3, "the admitted Panel owns the remaining separator at {x}");
                    }
                }
                if scroll == 10000.0 || selected.is_none() {
                    assert_eq!(joined_pixels, 0);
                } else {
                    assert!(joined_pixels > 0);
                }
                assert_eq!(tree.resolve_widget(&bar).unwrap(), tree.children(root)[0]);
                assert_eq!(tree.resolve_widget(&panel).unwrap(), tree.children(root)[1]);
                let quiet = frame(&mut tree, root, &mut retained, &mut renderer, &theme, width, 180.0);
                assert!(!quiet.scene_built, "unchanged resolved decoration reuses retained scene");
            }
            // A real margin separates the declared surfaces: ordinary chrome restores.
            tree.update_widget(&panel, |panel, effects| {
                panel.margin.top = 4.0;
                effects.invalidate_layout();
            })
            .unwrap();
            let exposed = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let exposed_pixels = render(&mut renderer, &compositor, target, scale, &exposed);
            let p = rect(&tree, &panel);
            assert_ne!(at(&exposed_pixels, 360, scale, 40.0, p.y + 4.0), at(&exposed_pixels, 360, scale, 40.0, p.y + 16.0));
            tree.update_widget(&panel, |panel, effects| {
                panel.margin.top = 0.0;
                panel.title = Some("Card".into());
                effects.invalidate_layout();
            })
            .unwrap();
            tree.update_widget(&bar, |bar, effects| {
                bar.set_active_tab(Some(TabId(1)));
                effects.invalidate_paint();
            })
            .unwrap();
            let card = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let pixels = render(&mut renderer, &compositor, target, scale, &card);
            let span = tree
                .read_widget(&bar, |control| control.selected_contact_span(rect(&tree, &bar), scale, theme.ordinary_tab_bar()))
                .unwrap()
                .unwrap();
            let x = span.right() - 6.0;
            let p = rect(&tree, &panel);
            assert_eq!(
                at(&pixels, 360, scale, x, p.y - 0.5 / scale),
                at(&pixels, 360, scale, x, p.y + 16.0),
                "actual elevated Panel contact fill, without its former top shadow/border"
            );
            assert_ne!(
                at(&pixels, 360, scale, x, p.y + theme.borders.b1 + theme.typography.font_size + 8.0),
                at(&pixels, 360, scale, x, p.y + 16.0),
                "Card's independent internal title separator is retained"
            );
        }
    }
}

#[test]
fn shared_surfaces_existing_chassis_keeps_workspace_and_perimeter_without_a_tab_ledge_gpu() {
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(360, 180, scale).expect("native GPU adapter");
        for theme in [Theme::light(), Theme::dark()] {
            let make = |bound| {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
                let (chassis, (owner, (tabs, (body, ())))) = mount(
                    &mut tree,
                    root,
                    panel(
                        flex(
                            Flex::column().with_align_items(Alignment::Stretch),
                            (
                                widget(tabs()).capture(),
                                flex(Flex::column().with_padding(Padding::new(4.0, 0.0, 0.0, 0.0)), ())
                                    .with_flex(FlexParams::flexible(1.0))
                                    .capture(),
                            ),
                        )
                        .capture(),
                    )
                    .with_padding(Padding::zero())
                    .with_border(crate::core::paint::Color::TRANSPARENT, 0.0)
                    .with_flex(FlexParams::flexible(1.0)),
                )
                .unwrap();
                if bound {
                    shared_surface(&mut tree, SharedSurfaceEdge::tabs_in_panel(&owner, &tabs, &chassis, &body)).unwrap();
                }
                (tree, root, chassis, tabs, body)
            };
            let (mut baseline, base_root, _, _, base_body) = make(false);
            let original = frame(&mut baseline, base_root, &mut RetainedSceneTestHarness::new_at_scale(scale), &mut renderer, &theme, 360.0, 180.0);
            let original_pixels = render(&mut renderer, &compositor, target, scale, &original);
            let (mut tree, root, chassis, tabs, body) = make(true);
            let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
            let ready = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let pixels = render(&mut renderer, &compositor, target, scale, &ready);
            let plane = rect(&tree, &body);
            assert_eq!(rect(&baseline, &base_body), plane);
            let stride = (360.0 * scale) as usize * 4;
            let start = (plane.y * scale).ceil() as usize * stride;
            assert_eq!(&pixels[start..], &original_pixels[start..], "the complete existing workspace and perimeter remain byte-identical");
            assert_eq!(tree.iter_nodes().filter(|(_, n)| n.widget.as_any().is::<Panel>()).count(), 1, "no new workspace Panel");
            let span = tree
                .read_widget(&tabs, |bar| bar.selected_contact_span(rect(&tree, &tabs), scale, theme.ordinary_tab_bar()))
                .unwrap()
                .unwrap();
            let x = span.x + span.width * 0.5;
            let fill = at(&pixels, 360, scale, x, plane.y + 8.0);
            assert!(
                distance(at(&pixels, 360, scale, x, rect(&tree, &tabs).y + 4.0), fill) <= 3,
                "the entire attached face uses the selected surface, without a separate bevel material"
            );
            println!(
                "chassis scale {scale} dark {} fill {fill:?} tail {:?}",
                theme.is_dark(),
                [-4.5, -3.5, -2.5, -1.5, -0.5, 0.5, 1.5, 2.5].map(|row| at(&pixels, 360, scale, x, plane.y + row / scale))
            );
            let mut previous = at(&pixels, 360, scale, x, plane.y - 4.5 / scale);
            for row in [-3.5, -2.5, -1.5, -0.5] {
                let pixel = at(&pixels, 360, scale, x, plane.y + row / scale);
                for channel in 0..3 {
                    assert!(
                        (previous[channel].min(fill[channel])..=previous[channel].max(fill[channel])).contains(&pixel[channel]),
                        "the original face gradient must approach the contact fill without a bottom shadow dip: {previous:?}, {pixel:?}, {fill:?}"
                    );
                }
                previous = pixel;
            }
            for row in [-0.5, 0.5, 1.5, 2.5] {
                assert!(
                    distance(at(&pixels, 360, scale, x, plane.y + row / scale), fill) <= 3,
                    "no dark bottom AA ledge/strip at row {row} in {}",
                    if theme.is_dark() { "Dark" } else { "Light" }
                );
            }
            let mut rail = Vec::new();
            let owner = tree.widget_id_for_node(tree.resolve_widget(&tabs).unwrap()).unwrap();
            rects_at_layer(&retained.local_fragment(owner).unwrap(), LAYER_CONTENT + 1, &mut rail);
            assert_eq!(rail.len(), 2);
            assert!(rail.iter().all(|r| r.height == 1.0 / scale && r.intersection(&span).is_none()));
            let mut contours = Vec::new();
            rects_at_layer(&retained.local_fragment(owner).unwrap(), LAYER_CONTENT + 2, &mut contours);
            let contour = contours.iter().find(|r| r.x <= span.x && r.right() >= span.right()).unwrap();
            assert_eq!(span.x, contour.x + 1.0 / scale);
            assert_eq!(span.right(), contour.right() - 1.0 / scale, "no bevel-width ledge or cap left at the lower corner");
            assert_eq!(tree.read_widget(&chassis, |p| p.child).unwrap(), tree.parent(tree.resolve_widget(&tabs).unwrap()).unwrap());
        }
    }
}

fn move_to(router: &mut EventRouter, tree: &mut WidgetTree, root: NodeId, renderer: &mut WgpuRenderer, state: &mut InteractionDomainState, x: f32, y: f32) {
    router.route_input_event(
        tree,
        FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       Point::new(x, y),
            delta:     (0.0, 0.0),
            device:    PointerDevice::Mouse,
            buttons:   PointerButtonsState::new(),
        },
        Some(root),
        renderer.text_engine_mut(),
        None,
        state,
        &mut BindingRegistry::new(),
    );
}

#[test]
fn shared_surfaces_real_split_visibility_only_joined_divided_and_collapse_gpu() {
    use SplitPaneDividerVisibility::{Always, OnInteraction};
    for (axis, role, visibility) in [
        (Axis::Horizontal, SharedEdgeRole::Joined, OnInteraction),
        (Axis::Vertical, SharedEdgeRole::Divided, OnInteraction),
        (Axis::Horizontal, SharedEdgeRole::Joined, Always),
    ] {
        let scale = 1.25;
        let (mut renderer, compositor, target) = setup_with_size_and_scale(320, 180, scale).expect("native GPU adapter");
        let theme = Theme::light();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let (split, ((first, ()), (second, ()))) = mount(
            &mut tree,
            root,
            split_pane(axis, surface(), surface())
                .with_interaction_policy(SplitPaneInteractionPolicy {
                    divider_visibility: visibility,
                })
                .with_flex(FlexParams::flexible(1.0))
                .capture(),
        )
        .unwrap();
        shared_surface(&mut tree, SharedSurfaceEdge::split(&split, &first, &second, role, SeparatorOwner::Second)).unwrap();
        let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::default();
        let idle = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 320.0, 180.0);
        let original = [rect(&tree, &split), rect(&tree, &first), rect(&tree, &second)];
        let axis_rect = tree.read_widget(&split, SplitPane::shared_divider_geometry).unwrap().unwrap();
        let visible = tree.read_widget(&split, SplitPane::shared_divider_footprint).unwrap();
        assert_eq!(visible.is_some(), visibility == Always);
        let center = (axis_rect.x + axis_rect.width * 0.5, axis_rect.y + axis_rect.height * 0.5);
        let idle_pixels = render(&mut renderer, &compositor, target, scale, &idle);
        let hidden_color = at(&idle_pixels, 320, scale, center.0, center.1);
        let interior = at(&idle_pixels, 320, scale, 20.0, 20.0);
        assert_eq!(distance(hidden_color, interior) <= 3, visibility != Always && role == SharedEdgeRole::Joined);
        move_to(&mut router, &mut tree, root, &mut renderer, &mut state, center.0, center.1);
        let hovered = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 320.0, 180.0);
        assert!(hovered.scene_built);
        let visible = tree.read_widget(&split, SplitPane::shared_divider_footprint).unwrap().unwrap();
        let pixels = render(&mut renderer, &compositor, target, scale, &hovered);
        assert!(distance(at(&pixels, 320, scale, center.0, center.1), interior) > 3);
        assert_eq!([rect(&tree, &split), rect(&tree, &first), rect(&tree, &second)], original, "visibility has no allocation effect");
        let f = tree.resolve_widget(&first).unwrap();
        let s = tree.resolve_widget(&second).unwrap();
        assert_eq!(tree.children(tree.resolve_widget(&split).unwrap()), [f, s]);
        assert!(visible.width > 0.0 && visible.height > 0.0);
        move_to(&mut router, &mut tree, root, &mut renderer, &mut state, 20.0, 20.0);
        let restored = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 320.0, 180.0);
        let restored_pixels = render(&mut renderer, &compositor, target, scale, &restored);
        assert_eq!(tree.read_widget(&split, SplitPane::shared_divider_footprint).unwrap().is_some(), visibility == Always);
        assert_eq!(at(&restored_pixels, 320, scale, center.0, center.1), hidden_color);
        let split_owner = tree.widget_id_for_node(tree.resolve_widget(&split).unwrap()).unwrap();
        router.request_focus_for_widget(&mut tree, split_owner, &mut state);
        let focused = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 320.0, 180.0);
        assert!(focused.scene_built);
        assert!(tree.read_widget(&split, SplitPane::shared_divider_footprint).unwrap().is_some());
        assert!(has_shadow(&retained.local_fragment(split_owner).unwrap()), "independent genuine SplitPane focus decoration remains");
        use crate::widgets::split_pane::{SplitPanePlacement, SplitPaneSide};
        tree.request_split_pane_placement(
            &split,
            SplitPanePlacement {
                side:      if axis == Axis::Horizontal { SplitPaneSide::Right } else { SplitPaneSide::Bottom },
                collapsed: true,
            },
        )
        .unwrap();
        crate::core::app::settle_test_widget_availability_in_root(
            &mut tree,
            &mut router,
            &mut crate::core::input_fusion::InputFusion::new(),
            &mut state,
            renderer.text_engine_mut(),
            root,
            true,
        );
        let collapsed = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 320.0, 180.0);
        assert!(tree.read_widget(&split, SplitPane::shared_divider_footprint).unwrap().is_none());
        assert_eq!(rect(&tree, &first), rect(&tree, &split));
        let pixels = render(&mut renderer, &compositor, target, scale, &collapsed);
        assert!(distance(at(&pixels, 320, scale, 319.2, 80.0), at(&pixels, 320, scale, 20.0, 80.0)) > 3, "collapsed side restores exposed Panel frame");
    }
}

fn has_shadow(nodes: &[SceneNode]) -> bool {
    nodes.iter().any(|node| match node {
        SceneNode::Shadow(_) => true,
        SceneNode::Clip(n) => has_shadow(&n.children),
        SceneNode::Scroll(n) => has_shadow(&n.children),
        SceneNode::Layer(n) => has_shadow(&n.children),
        SceneNode::RetainedFragment(n) => has_shadow(&n.children),
        _ => false,
    })
}

fn rects_at_layer(nodes: &[SceneNode], layer: crate::core::paint::ZIndex, out: &mut Vec<RectF>) {
    for node in nodes {
        match node {
            SceneNode::Rect(r) if r.z_index == layer => out.push(r.rect),
            SceneNode::Clip(n) => rects_at_layer(&n.children, layer, out),
            SceneNode::Scroll(n) => rects_at_layer(&n.children, layer, out),
            SceneNode::Layer(n) => rects_at_layer(&n.children, layer, out),
            SceneNode::RetainedFragment(n) => rects_at_layer(&n.children, layer, out),
            _ => {}
        }
    }
}

#[test]
fn shared_surfaces_custom_theme_and_fractional_origin_use_the_painted_face_gpu() {
    let mut failures = Vec::new();
    for scale in [1.25, 2.0] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(240, 160, scale).expect("native GPU adapter");
        for customized in [false, true] {
            let mut theme = Theme::light();
            if customized {
                theme.colors.controls.background_pressed = crate::core::paint::Color::from_hex(0xb02030);
                theme.colors.borders.focus = crate::core::paint::Color::from_hex(0xff00ff);
            }
            assert_eq!(theme.ordinary_tab_bar(), !customized);
            for (origin, scroll) in [(0.24, 0.26), (0.37, 0.61), (0.61, 0.37)] {
                let make = |bound| {
                    let mut tree = WidgetTree::new();
                    let root = tree.create_root(
                        Box::new(
                            Flex::column()
                                .with_padding(Padding::new(0.0, 0.0, 0.0, origin))
                                .with_align_items(Alignment::Stretch),
                        ),
                        None,
                        0,
                    );
                    let owner = tree.widget_handle::<Flex>(root).unwrap();
                    let mut control = tabs();
                    control.set_scroll_x(scroll);
                    let bar = mount(&mut tree, root, widget(control).capture()).unwrap();
                    let (surface, ()) = mount(&mut tree, root, surface().with_flex(FlexParams::flexible(1.0))).unwrap();
                    tree.update_widget(&surface, |p, effects| {
                        p.background = Some(crate::core::paint::Color::from_hex(0x244d57));
                        effects.invalidate_paint();
                    })
                    .unwrap();
                    if bound {
                        shared_surface(&mut tree, SharedSurfaceEdge::tabs(&owner, &bar, &surface)).unwrap();
                    }
                    (tree, root, bar, surface)
                };
                let (mut baseline, base_root, base_bar, _) = make(false);
                let base_frame = frame(&mut baseline, base_root, &mut RetainedSceneTestHarness::new_at_scale(scale), &mut renderer, &theme, 240.0, 160.0);
                let base_pixels = render(&mut renderer, &compositor, target, scale, &base_frame);
                let (mut tree, root, bar, surface) = make(true);
                let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
                let ready = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 240.0, 160.0);
                let pixels = render(&mut renderer, &compositor, target, scale, &ready);
                let bar_rect = rect(&tree, &bar);
                let panel_rect = rect(&tree, &surface);
                assert_eq!(bar_rect.x, origin);
                assert_eq!(bar_rect, rect(&baseline, &base_bar));
                let bar_owner = tree.widget_id_for_node(tree.resolve_widget(&bar).unwrap()).unwrap();
                let mut faces = Vec::new();
                rects_at_layer(&retained.local_fragment(bar_owner).unwrap(), if customized { LAYER_CONTENT } else { LAYER_CONTENT + 2 }, &mut faces);
                let face = *faces.iter().min_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
                let inset = if customized { 0.0 } else { 1.0 / scale };
                let left = face.x + inset;
                let right = face.right() - inset;
                let center = (left + right) * 0.5;
                let fill = at(&pixels, 240, scale, center, panel_rect.y + 12.0);
                for y in [bar_rect.y + 4.0, bar_rect.bottom() - 0.5 / scale] {
                    let actual = at(&pixels, 240, scale, center, y);
                    if distance(actual, fill) > 3 {
                        failures
                            .push(format!("face fill: custom={customized} scale={scale} origin={origin} scroll={scroll}, pixel={actual:?}, surface={fill:?}"));
                    }
                }
                let mut separators = Vec::new();
                let panel_owner = tree.widget_id_for_node(tree.resolve_widget(&surface).unwrap()).unwrap();
                rects_at_layer(&retained.local_fragment(panel_owner).unwrap(), 1, &mut separators);
                let contact_left = (bar_rect.x.max(panel_rect.x) * scale).ceil() as u32;
                let contact_right = (bar_rect.right().min(panel_rect.right()) * scale).floor() as u32;
                for px in contact_left..contact_right {
                    let x = (px as f32 + 0.5) / scale;
                    let actual = separators.iter().any(|r| x >= r.x && x < r.right());
                    let expected = !(x >= left && x < right);
                    if actual != expected {
                        failures.push(format!("paint/prepare footprint: custom={customized} scale={scale} origin={origin} scroll={scroll}, physical x={px}, painted={face:?}, separators={separators:?}"));
                        break;
                    }
                }
                let inactive_x = (face.right() + 10.0).min(bar_rect.right() - 4.0);
                assert_eq!(
                    at(&pixels, 240, scale, inactive_x, bar_rect.y + 4.0),
                    at(&base_pixels, 240, scale, inactive_x, bar_rect.y + 4.0),
                    "inactive presentation remains unchanged"
                );
                if customized {
                    let original = at(&base_pixels, 240, scale, center, bar_rect.y + 4.0);
                    let indicator = at(&base_pixels, 240, scale, center, bar_rect.bottom() - 0.5 / scale);
                    assert!(distance(original, fill) > 64, "unbound custom pressed fill remains independent");
                    assert!(
                        indicator[0] > indicator[1].saturating_add(64) && indicator[2] > indicator[1].saturating_add(64),
                        "unbound custom selection indicator remains"
                    );
                }
                assert_eq!(tree.children(root), [tree.resolve_widget(&bar).unwrap(), tree.resolve_widget(&surface).unwrap()]);
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn shared_surfaces_attached_active_contour_and_caption_keep_the_existing_allocation_gpu() {
    use crate::core::{event::InteractionDomains, text_engine::TextEngine};

    fn observed(nodes: &[SceneNode], text: &mut Vec<TextNode>, contours: &mut Vec<crate::core::scene::RectNode>, cues: &mut Vec<RectF>) {
        for node in nodes {
            match node {
                SceneNode::Text(value) => text.push(value.clone()),
                SceneNode::Rect(value) if value.z_index == LAYER_CONTENT + 2 => contours.push(value.clone()),
                SceneNode::RoundedRect(value) if value.z_index == LAYER_CONTENT + 7 => cues.push(value.rect),
                SceneNode::Clip(value) => observed(&value.children, text, contours, cues),
                SceneNode::Scroll(value) => observed(&value.children, text, contours, cues),
                SceneNode::Layer(value) => observed(&value.children, text, contours, cues),
                SceneNode::RetainedFragment(value) => observed(&value.children, text, contours, cues),
                _ => {}
            }
        }
    }

    fn same_caption(renderer: &mut WgpuRenderer, before: &TextNode, after: &TextNode) {
        assert_eq!(after.text, before.text);
        assert_eq!(after.font_size, before.font_size, "selection preserves caption size");
        assert_eq!(after.binding.as_ref().unwrap().face(), before.binding.as_ref().unwrap().face(), "selection preserves the actual face and weight");
        assert_eq!(after.position, before.position, "selection preserves caption placement within the fixed tab");
        let before_run = renderer
            .text_engine_mut()
            .shape_bound_text(&before.text, before.font_size, before.binding.as_ref().unwrap())
            .unwrap();
        let after_run = renderer
            .text_engine_mut()
            .shape_bound_text(&after.text, after.font_size, after.binding.as_ref().unwrap())
            .unwrap();
        assert_eq!(
            (after_run.width, after_run.height, after_run.ascent, after_run.descent),
            (before_run.width, before_run.height, before_run.ascent, before_run.descent),
            "selection preserves actual shaped metrics"
        );
        let glyphs = |run: &crate::core::text_engine::GlyphRun| run.glyphs.iter().map(|glyph| (glyph.id, glyph.x, glyph.y, glyph.advance)).collect::<Vec<_>>();
        assert_eq!(glyphs(&after_run), glyphs(&before_run), "selection preserves glyph identities, offsets and advances");
    }

    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(360, 180, scale).expect("native GPU adapter");
        for theme in [Theme::light(), Theme::dark()] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
            let owner = tree.widget_handle::<Flex>(root).unwrap();
            let mut control = TabBar::new(tab_bar_sink());
            control.set_tabs(&[
                (TabId(1), "Property Editor", true),
                (TabId(2), "Gauges", true),
                (TabId(3), "Additional controls with a deliberately long caption occupying the rest of the scrolling strip", true),
            ]);
            control.set_active_tab(Some(TabId(2)));
            let bar = mount(&mut tree, root, widget(control).capture()).unwrap();
            let (panel, ()) = mount(&mut tree, root, surface().with_flex(FlexParams::flexible(1.0))).unwrap();
            shared_surface(&mut tree, SharedSurfaceEdge::tabs(&owner, &bar, &panel)).unwrap();
            let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
            frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let identities = tree.children(root);
            let geometry = [rect(&tree, &bar), rect(&tree, &panel)];
            let bar_owner = tree.widget_id_for_node(tree.resolve_widget(&bar).unwrap()).unwrap();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            router.request_focus_for_widget(&mut tree, bar_owner, domains.primary_state_mut());
            let ready = retained.frame_with_appearance(
                &mut tree,
                root,
                Constraints::tight(Size::new(360.0, 180.0)),
                &theme,
                renderer.text_engine_mut(),
                &builtin_registry(),
                &domains,
                WindowId::PRIMARY,
            );
            let pixels = render(&mut renderer, &compositor, target, scale, &ready);
            let (mut captions, mut contours, mut cues) = (Vec::new(), Vec::new(), Vec::new());
            observed(&retained.local_fragment(bar_owner).unwrap(), &mut captions, &mut contours, &mut cues);
            let selected = captions.iter().find(|value| value.text == "Gauges").unwrap();
            let binding = selected.binding.as_ref().unwrap();
            for caption in &captions {
                let ordinary = renderer.text_engine_mut().shape(&caption.text, theme.typography.font_size);
                assert_eq!(caption.font_size, ordinary.font_size, "actual ordinary caption size");
                assert_eq!(
                    caption.binding.as_ref().unwrap().face(),
                    ordinary.binding.as_ref().unwrap().face(),
                    "every caption uses the actual ordinary shaping face"
                );
            }
            eprintln!(
                "scale={scale} dark={} actual selected font weight={} family={}",
                theme.is_dark(),
                ttf_parser::Face::parse(binding.face().data(), 0).unwrap().weight().to_number(),
                binding.face().family_name()
            );
            let face = contours.iter().find(|value| value.color == theme.colors.borders.strong.into()).unwrap().rect;
            let measured = renderer
                .text_engine_mut()
                .shape_bound_text(&selected.text, selected.font_size, binding)
                .unwrap();
            let caption = RectF::new(selected.position.x, selected.position.y, measured.width, measured.height);
            assert_eq!(cues.len(), 1, "ordinary focus cue remains available");
            assert!(!cues[0].intersects(&caption), "ordinary caption preserves caption/cue clearance");
            let pixel = 1.0 / scale;
            let rows = (3.0 * scale).round() as u32;
            let stripe = RectF::new(face.x, face.y, face.width, rows as f32 * pixel);
            assert!(stripe.bottom() < caption.y, "stripe clears the measured caption: {stripe:?}, {caption:?}");
            assert!(!stripe.intersects(&cues[0]));
            let center = face.center().x;
            let fill = at(&pixels, 360, scale, center, geometry[1].y + 12.0);
            let mut interiors = Vec::new();
            let fragment = retained.local_fragment(bar_owner).unwrap();
            rects_at_layer(&fragment, LAYER_CONTENT + 3, &mut interiors);
            let [SceneNode::Clip(viewport)] = fragment.as_ref() else {
                panic!("ordinary tab viewport")
            };
            let cap = viewport
                .children
                .iter()
                .find_map(|node| {
                    let SceneNode::Clip(clip) = node else { return None };
                    let [SceneNode::RoundedRect(cap)] = clip.children.as_slice() else {
                        return None;
                    };
                    (clip.rect == stripe).then_some(cap)
                })
                .expect("one snapped stripe across the selected face");
            assert_eq!(cap.rect, face);
            assert_eq!(cap.color, theme.colors.accents.primary.into());
            assert!(
                interiors
                    .iter()
                    .any(|r| r.x == face.x + pixel && r.y == stripe.bottom() && r.width == face.width - 2.0 * pixel),
                "surface starts directly below the stripe with one-physical-pixel sides"
            );
            let accent = theme
                .colors
                .accents
                .primary
                .to_array()
                .map(|v| (crate::core::scene::linear_to_srgb(v) * 255.0).round() as u8);
            for x in [face.x + 5.0, center, face.right() - 5.0] {
                for row in 0..rows {
                    let actual = at(&pixels, 360, scale, x, stripe.y + (row as f32 + 0.5) * pixel);
                    assert!(distance(actual, accent) <= 3, "solid primary stripe at {scale}x, x={x}, row={row}: {actual:?} vs {accent:?}");
                }
                assert_eq!(at(&pixels, 360, scale, x, stripe.bottom() + 0.5 * pixel), fill);
            }
            assert_ne!(at(&pixels, 360, scale, face.x, face.y), at(&pixels, 360, scale, center, face.y), "rounded top corner");
            let mut previous_edge = theme.clone();
            previous_edge.colors.borders.strong = theme.tab_bar_recipe().unwrap().selected.edge;
            assert!(previous_edge.ordinary_tab_bar());
            tree.update_widget(&bar, |_, effects| effects.invalidate_paint()).unwrap();
            let control_frame = retained.frame_with_appearance(
                &mut tree,
                root,
                Constraints::tight(Size::new(360.0, 180.0)),
                &previous_edge,
                renderer.text_engine_mut(),
                &builtin_registry(),
                &domains,
                WindowId::PRIMARY,
            );
            let control_pixels = render(&mut renderer, &compositor, target, scale, &control_frame);
            for (x, y) in [
                (face.x + 0.5 * pixel, face.bottom() - 4.0 * pixel),
                (face.right() - 0.5 * pixel, face.bottom() - 4.0 * pixel),
            ] {
                assert!(
                    distance(at(&pixels, 360, scale, x, y), fill) > distance(at(&control_pixels, 360, scale, x, y), fill),
                    "both sides retain the strong contour"
                );
            }
            for (x, y) in [
                (center, stripe.bottom() + 2.0 * pixel),
                (face.x + 2.5 * pixel, face.bottom() - 4.0 * pixel),
                (face.right() - 2.5 * pixel, face.bottom() - 4.0 * pixel),
                (center, geometry[1].y - 0.5 * pixel),
                (center, geometry[1].y + 0.5 * pixel),
            ] {
                assert_eq!(at(&pixels, 360, scale, x, y), fill, "same full surface, lateral interior and open lower join");
            }
            assert_eq!(tree.children(root), identities);
            assert_eq!([rect(&tree, &bar), rect(&tree, &panel)], geometry);

            for scroll in [10000.0, 0.0] {
                tree.update_widget(&bar, |bar, effects| {
                    bar.set_scroll_x(scroll);
                    effects.invalidate_paint();
                })
                .unwrap();
                frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
                let visible = tree
                    .read_widget(&bar, |bar| bar.selected_contact_span(geometry[0], scale, true))
                    .unwrap()
                    .and_then(|span| span.intersection(&geometry[0]));
                assert_eq!(visible.is_some(), scroll == 0.0, "actual selected face enters and leaves the viewport");
                let (mut text, mut contours, mut cues) = (Vec::new(), Vec::new(), Vec::new());
                observed(&retained.local_fragment(bar_owner).unwrap(), &mut text, &mut contours, &mut cues);
                let selected = text.iter().find(|value| value.text == "Gauges").unwrap();
                assert_eq!(selected.binding.as_ref().unwrap().face(), binding.face(), "clipping a joined active caption preserves its ordinary face");
                assert_eq!([rect(&tree, &bar), rect(&tree, &panel)], geometry);
            }

            router.clear_focus(&mut tree, domains.primary_state_mut());
            tree.update_widget(&bar, |bar, effects| {
                bar.set_active_tab(Some(TabId(1)));
                effects.invalidate_paint();
            })
            .unwrap();
            let changed = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let moved = render(&mut renderer, &compositor, target, scale, &changed);
            let (mut changed_captions, mut changed_contours, mut changed_cues) = (Vec::new(), Vec::new(), Vec::new());
            observed(&retained.local_fragment(bar_owner).unwrap(), &mut changed_captions, &mut changed_contours, &mut changed_cues);
            assert_eq!(changed_captions.len(), captions.len());
            for before in &captions {
                let after = changed_captions.iter().find(|value| value.text == before.text).unwrap();
                same_caption(&mut renderer, before, after);
            }
            let editor_x = captions.iter().find(|value| value.text == "Property Editor").unwrap().position.x;
            let y = stripe.center().y;
            assert!(distance(at(&pixels, 360, scale, editor_x, y), accent) > 3);
            assert!(distance(at(&moved, 360, scale, editor_x, y), accent) <= 3, "selection follows the active identity without focus");
            assert!(distance(at(&moved, 360, scale, center, y), accent) > 3, "previous tab loses its stripe");
            assert_eq!(at(&moved, 360, scale, editor_x, geometry[1].y - 0.5 * pixel), fill);
            assert_eq!([rect(&tree, &bar), rect(&tree, &panel)], geometry);

            let long = "M".repeat(256);
            tree.update_widget(&bar, |bar, effects| {
                bar.set_tabs(&[(TabId(2), &long, true)]);
                bar.set_active_tab(Some(TabId(2)));
                effects.invalidate_layout();
            })
            .unwrap();
            let _ = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let (mut captions, mut contours, mut cues) = (Vec::new(), Vec::new(), Vec::new());
            observed(&retained.local_fragment(bar_owner).unwrap(), &mut captions, &mut contours, &mut cues);
            let actual = captions.iter().find(|value| value.text == long).unwrap();
            let mut baseline = WidgetTree::new();
            let base_root = baseline.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
            let mut control = TabBar::new(tab_bar_sink());
            control.set_tabs(&[(TabId(2), &long, true)]);
            control.set_active_tab(Some(TabId(2)));
            let base_bar = mount(&mut baseline, base_root, widget(control).capture()).unwrap();
            mount(&mut baseline, base_root, surface().with_flex(FlexParams::flexible(1.0))).unwrap();
            let mut base_retained = RetainedSceneTestHarness::new_at_scale(scale);
            frame(&mut baseline, base_root, &mut base_retained, &mut renderer, &theme, 360.0, 180.0);
            assert_eq!(rect(&tree, &bar), rect(&baseline, &base_bar));
            let base_owner = baseline.widget_id_for_node(baseline.resolve_widget(&base_bar).unwrap()).unwrap();
            let base_fragment = base_retained.local_fragment(base_owner).unwrap();
            let fragment = retained.local_fragment(bar_owner).unwrap();
            let ([SceneNode::Clip(clip)], [SceneNode::Clip(base_clip)]) = (fragment.as_ref(), base_fragment.as_ref()) else {
                panic!("ordinary tab viewport clips");
            };
            assert_eq!(clip.rect, base_clip.rect, "long title retains actual ordinary clipping");
            let (mut text, mut base_contours, mut cues) = (Vec::new(), Vec::new(), Vec::new());
            observed(&base_fragment, &mut text, &mut base_contours, &mut cues);
            same_caption(&mut renderer, text.iter().find(|value| value.text == long).unwrap(), actual);
            assert_eq!(contours[0].rect, base_contours[0].rect, "same long measured tab allocation");
            assert!(contours[0].rect.width > clip.rect.width, "real long title remains clipped, without a new allocation policy");
            assert_eq!(tree.children(root), identities);
        }
    }
}

#[test]
fn shared_surfaces_fractional_t_gives_only_actual_overlap_to_through_separator_gpu() {
    let scale = 1.25;
    for (role, visibility) in [
        (SharedEdgeRole::Joined, SplitPaneDividerVisibility::Always),
        (SharedEdgeRole::Divided, SplitPaneDividerVisibility::OnInteraction),
    ] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(360, 180, scale).expect("native GPU adapter");
        let theme = Theme::dark();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let owner = tree.widget_handle::<Flex>(root).unwrap();
        let mut tabs = tabs();
        tabs.set_active_tab(Some(TabId(1)));
        let tabs = mount(&mut tree, root, widget(tabs).capture()).unwrap();
        let (outer, (split, ((first, ()), (second, ())))) = mount(
            &mut tree,
            root,
            panel(
                split_pane(
                    Axis::Horizontal,
                    surface().with_border(crate::core::paint::Color::TRANSPARENT, 0.0),
                    surface().with_border(crate::core::paint::Color::TRANSPARENT, 0.0),
                )
                .initial_ratio(0.7)
                .with_interaction_policy(SplitPaneInteractionPolicy {
                    divider_visibility: visibility,
                })
                .capture(),
            )
            .with_padding(Padding::zero())
            .with_border(crate::core::paint::Color::TRANSPARENT, 0.0)
            .with_theme_border()
            .with_flex(FlexParams::flexible(1.0)),
        )
        .unwrap();
        shared_surface(&mut tree, SharedSurfaceEdge::split(&split, &first, &second, role, SeparatorOwner::First)).unwrap();
        shared_surface(&mut tree, SharedSurfaceEdge::tabs(&owner, &tabs, &outer).with_divider(&split)).unwrap();
        let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
        let ready = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
        let actual = tree.read_widget(&split, SplitPane::shared_boundary_runs).unwrap();
        assert_eq!(actual.iter().count(), 1, "visible divider or exactly one declared through separator");
        let footprint = actual.iter().next().unwrap();
        let panel_rect = rect(&tree, &outer);
        let mut top = Vec::new();
        rects_at_layer(
            &retained
                .local_fragment(tree.widget_id_for_node(tree.resolve_widget(&outer).unwrap()).unwrap())
                .unwrap(),
            1,
            &mut top,
        );
        assert_eq!(top.len(), 3, "keep the selected face's exposed side cap and both runs outside the T footprint");
        for r in &top {
            assert!(r.intersection(&footprint).is_none(), "no duplicate T pixel: {r:?} / {footprint:?}");
        }
        let selected = tree
            .read_widget(&tabs, |bar| bar.selected_contact_span(rect(&tree, &tabs), scale, theme.ordinary_tab_bar()))
            .unwrap()
            .unwrap();
        assert_eq!(top[0].right(), selected.x);
        assert_eq!(top[1].right(), footprint.x);
        assert_eq!(top[2].x, footprint.right());
        let pixels = render(&mut renderer, &compositor, target, scale, &ready);
        let y = panel_rect.y + 0.5 / scale;
        let through_x = footprint.x + footprint.width * 0.5;
        assert_eq!(
            at(&pixels, 360, scale, through_x, y),
            at(&pixels, 360, scale, through_x, y + 20.0),
            "same true divider/through stroke owns junction and outside span"
        );
        assert_eq!(
            top.iter().map(|r| r.width).sum::<f32>() + footprint.width,
            panel_rect.width
                - tree
                    .read_widget(&tabs, |bar| bar.selected_contact_span(rect(&tree, &tabs), scale, theme.ordinary_tab_bar()))
                    .unwrap()
                    .unwrap()
                    .width,
            "only selected interior and exact divider footprint are removed"
        );
    }
}
