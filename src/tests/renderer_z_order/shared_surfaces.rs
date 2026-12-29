use super::*;
#[path = "../../../examples/showcase/main.rs"]
#[allow(dead_code)]
mod actual_showcase;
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

#[cfg(target_os = "macos")]
#[test]
fn listview_choice_current_window_showcase_actual_metal() {
    use crate::{
        core::{
            app::{AppContext, ModalStack, Screen, ScreenContext, ScreenFrameContext, ScreenStack},
            event::{InteractionDomains, PhysicalKeyCode, ScrollSource},
        },
        widgets::screen_host::ScreenHost,
    };
    use std::{io::Write, sync::Arc};

    fn save(dir: &std::path::Path, name: &str, width: u32, height: u32, pixels: &[u8]) {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(format!("{name}.ppm")))
            .unwrap();
        write!(file, "P6\n{width} {height}\n255\n").unwrap();
        for rgba in pixels.chunks_exact(4) {
            file.write_all(&rgba[..3]).unwrap();
        }
    }
    fn without(nodes: &[SceneNode], owners: &[Arc<[SceneNode]>], text: bool, inside: bool) -> Vec<SceneNode> {
        nodes
            .iter()
            .filter_map(|node| {
                if inside && (text && matches!(node, SceneNode::Text(_)) || !text && matches!(node, SceneNode::Path(path) if path.is_stroke)) {
                    return None;
                }
                let mut node = node.clone();
                match &mut node {
                    SceneNode::RetainedFragment(fragment) => {
                        let inside = inside || owners.iter().any(|owner| Arc::ptr_eq(owner, &fragment.children));
                        fragment.children = without(&fragment.children, owners, text, inside).into();
                    }
                    SceneNode::Clip(clip) => clip.children = without(&clip.children, owners, text, inside),
                    SceneNode::Layer(layer) => layer.children = without(&layer.children, owners, text, inside),
                    SceneNode::Scroll(scroll) => scroll.children = without(&scroll.children, owners, text, inside),
                    _ => {}
                }
                Some(node)
            })
            .collect()
    }
    fn pixels(renderer: &mut WgpuRenderer, compositor: &Compositor, target: SurfaceId, nodes: Vec<SceneNode>) -> Vec<u8> {
        let mut scene = SceneBuilder::new();
        scene.push_retained_fragment(nodes.into());
        let plan = DrawPlanBuilder::new()
            .build_multi(&HashMap::from([(target, scene.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0)
            .unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual first-frame Choice");
        read_compiled_surface(renderer, &compiled, target).unwrap()
    }
    fn changed(a: &[u8], b: &[u8], width: u32, region: RectF) -> usize {
        let mut changed = 0;
        for y in region.y.ceil().max(0.0) as u32..region.bottom().floor().max(0.0) as u32 {
            for x in region.x.ceil().max(0.0) as u32..region.right().floor().min(width as f32).max(0.0) as u32 {
                if distance(pixel_at(a, width, x, y), pixel_at(b, width, x, y)) > 8 {
                    changed += 1;
                }
            }
        }
        changed
    }
    fn has_text(nodes: &[SceneNode], expected: &str) -> bool {
        nodes.iter().any(|node| match node {
            SceneNode::Text(text) => text.text == expected,
            SceneNode::RetainedFragment(fragment) => has_text(&fragment.children, expected),
            SceneNode::Clip(clip) => has_text(&clip.children, expected),
            SceneNode::Layer(layer) => has_text(&layer.children, expected),
            SceneNode::Scroll(scroll) => has_text(&scroll.children, expected),
            _ => false,
        })
    }
    fn vertical_thumb(nodes: &[SceneNode]) -> Option<RectF> {
        nodes.iter().find_map(|node| match node {
            SceneNode::Rect(rect) if rect.z_index == LAYER_SCROLLBAR && rect.rect.width < rect.rect.height => Some(rect.rect),
            SceneNode::RetainedFragment(fragment) => vertical_thumb(&fragment.children),
            SceneNode::Clip(clip) => vertical_thumb(&clip.children),
            SceneNode::Layer(layer) => vertical_thumb(&layer.children),
            SceneNode::Scroll(scroll) => vertical_thumb(&scroll.children),
            _ => None,
        })
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let output = std::env::temp_dir().join(format!("halcyon-choice-current-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&output).unwrap();
    eprintln!("choice_current_metal evidence_dir={}", output.display());
    let (width, height) = (1280u32, 720u32);
    let (mut renderer, compositor, target) = setup_with_size_and_scale(width, height, 1.0).expect("ordinary Showcase Metal");
    assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
    let mut failures = Vec::new();
    let mut publications = 0;
    for theme in [Theme::light(), Theme::dark()] {
        let theme_name = if theme.is_dark() { "dark" } else { "light" };
        let mut app = AppContext::new(theme.clone());
        app.set_gpu_resources(renderer.gpu_resources());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut screen = actual_showcase::ShowcaseScreen::new();
        Screen::mount(
            &mut screen,
            &mut ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            },
        );
        let mut retained = RetainedSceneTestHarness::new();
        let icons = builtin_registry();
        let constraints = Constraints::tight(Size::new(width as f32, height as f32));
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        let (bar, steps) = tree
            .iter_nodes()
            .find_map(|(node, n)| {
                n.widget
                    .as_any()
                    .downcast_ref::<TabBar>()
                    .and_then(|bar| bar.entries().iter().position(|tab| tab.label == "List View").map(|steps| (node, steps)))
            })
            .expect("actual Showcase List View tab");
        let bar_owner = tree.widget_id_for_node(bar).unwrap();
        router.request_focus_for_widget(&mut tree, bar_owner, domains.primary_state_mut());
        for (key_code, physical_key) in
            std::iter::repeat_n((KeyCode::Right, PhysicalKeyCode::ArrowRight), steps).chain([(KeyCode::Enter, PhysicalKeyCode::Enter)])
        {
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyDown {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    key_code,
                    physical_key,
                    reservation: None,
                    modifiers: Modifiers::default(),
                    repeat: false,
                },
                Some(root),
                renderer.text_engine_mut(),
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
        }
        screen.flush_pending_actions(&mut ScreenContext::new(&mut app, &mut ScreenStack::new(), &mut ModalStack::new(), Some(&mut tree)));
        assert!(screen.take_rebuild_flag());
        for child in tree.children(root) {
            tree.remove_node(child);
        }
        Screen::mount(
            &mut screen,
            &mut ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            },
        );
        // Genuine cold discovery still uses the ordinary following Phase 2.
        for tick in 0..3 {
            tree.process_composite_choice_work_in_root(&mut router, domains.primary_state_mut(), renderer.text_engine_mut(), tick * 16, Some(root));
            retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        }
        let body = tree
            .iter_nodes()
            .find_map(|(node, n)| (n.widget.debug_type_name() == "ListViewBody").then_some(node))
            .unwrap();
        let scroll = tree.node(body).unwrap().parent.unwrap();
        let mut previous = HashMap::new();
        let mut thumb: Option<RectF> = None;
        let mut drag_origin = Point::new(0.0, 0.0);
        let offsets = [0.0, 24.0, 96.0, 720.0, 1440.0, 360.0, 48.0, 1200.0, 240.0, 1536.0, 144.0, 0.0];
        for index in 0..20 {
            let event = if index < offsets.len() {
                tree.node_mut(scroll)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<ScrollArea>()
                    .unwrap()
                    .scroll_to(0.0, offsets[index]);
                tree.mark_layout_dirty(body);
                None
            } else if index < 16 {
                Some(FusedInputEvent::Scroll {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       tree.get_absolute_paint_rect(scroll).unwrap().center(),
                    delta:     (0.0, [-180.0, -240.0, 120.0, 240.0][index - 12]),
                    source:    ScrollSource::Wheel,
                })
            } else if index == 16 {
                drag_origin = thumb.expect("actual painted scrollbar thumb").center();
                Some(FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        Instant::now(),
                    pos:         drag_origin,
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 1,
                })
            } else if index < 19 {
                let dy = if index == 17 { 180.0 } else { 50.0 };
                Some(FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       Point::new(drag_origin.x, drag_origin.y + dy),
                    delta:     (0.0, dy),
                    device:    PointerDevice::Mouse,
                    buttons:   PointerButtonsState {
                        primary: true,
                        ..Default::default()
                    },
                })
            } else {
                Some(FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       Point::new(drag_origin.x, drag_origin.y + 50.0),
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                })
            };
            if let Some(event) = event {
                router.route_input_event(
                    &mut tree,
                    event,
                    Some(root),
                    renderer.text_engine_mut(),
                    Some(retained.animation_context()),
                    domains.primary_state_mut(),
                    &mut bindings,
                );
            }
            {
                let _update = crate::core::rect_authority::UpdateAuthorityGuard::enter();
                tree.update_scroll_animations(1.0 / 60.0);
            }
            tree.process_composite_choice_work_in_root(
                &mut router,
                domains.primary_state_mut(),
                renderer.text_engine_mut(),
                64 + index as u64 * 16,
                Some(root),
            );
            let ready = retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            let (expected, targets) = {
                let mut owner = tree.node_mut(body).unwrap().widget.composite_choice_owner_mut().unwrap();
                (owner.owner_mut().test_realized_choice_cells(), owner.owner_mut().mounted_composite_choice_targets())
            };
            let current: HashMap<_, _> = targets.iter().map(|(key, target)| (*key, target.owner())).collect();
            assert!(current.len() < 50, "10,000 rows must retain only the existing bounded window");
            for (key, owner) in &current {
                if let Some(old) = previous.get(key) {
                    assert_eq!(old, owner);
                }
            }
            previous = current.clone();
            let mut fragments = Vec::new();
            for (_, target) in &targets {
                let id = tree.composite_editor_id(target.owner()).unwrap();
                for owner in [id.host, id.child] {
                    if let Some(fragment) = retained.local_fragment(owner) {
                        fragments.push(fragment);
                    }
                }
            }
            let actual = render(&mut renderer, &compositor, target, 1.0, &ready);
            thumb = vertical_thumb(&ready.scene_root);
            save(&output, &format!("{theme_name}-{index:02}"), width, height, &actual);
            let no_text = pixels(&mut renderer, &compositor, target, without(&ready.scene_root, &fragments, true, false));
            let no_arrow = pixels(&mut renderer, &compositor, target, without(&ready.scene_root, &fragments, false, false));
            let viewport = tree.get_viewport(body).unwrap();
            let origin = tree.get_absolute_paint_rect(body).unwrap();
            let transform = tree.cumulative_scroll_offset(body);
            let mut checked = 0;
            for (key, cell, value) in expected {
                let cell = cell.translate(origin.x - transform.0, origin.y - transform.1);
                if cell.y >= viewport.bottom() || cell.bottom() <= viewport.y {
                    continue;
                }
                checked += 1;
                let Some(&owner) = current.get(&key) else {
                    failures.push(format!("{theme_name}/{index}: missing {key:?}"));
                    continue;
                };
                let id = tree.composite_editor_id(owner).unwrap();
                let host = tree.find_by_id(id.host).unwrap();
                let child = tree.find_by_id(id.child).unwrap();
                assert!(tree.get_rect(host).unwrap().width > 0.0 && tree.get_rect(child).unwrap().height > 0.0);
                assert_eq!(tree.node(host).unwrap().widget.as_any().downcast_ref::<ComboBox>().unwrap().input_text(), value);
                assert!(
                    [id.child, id.host]
                        .into_iter()
                        .any(|owner| retained.local_fragment(owner).is_some_and(|fragment| has_text(&fragment, &value)))
                );
                if cell.y < viewport.y || cell.bottom() > viewport.bottom() {
                    // The actual clip may legitimately cut the glyph/caret away;
                    // partially visible rows still require the live current pair.
                    continue;
                }
                let label = RectF::new(cell.x + 5.0, cell.y + 2.0, cell.width - theme.geometry.combo_box.affordance_width - 10.0, cell.height - 4.0);
                let arrow = RectF::new(
                    cell.right() - theme.geometry.combo_box.affordance_width + 3.0,
                    cell.y + 3.0,
                    theme.geometry.combo_box.affordance_width - 6.0,
                    cell.height - 6.0,
                );
                assert!(changed(&actual, &no_text, width, label) > 2, "current label must reach Metal {theme_name}/{index}/{key:?}");
                assert!(changed(&actual, &no_arrow, width, arrow) > 2, "actual caret must reach Metal {theme_name}/{index}/{key:?}");
            }
            assert!(checked > 10, "actual current window must be nonempty");
            publications += 1;
            assert!(!tree.has_pending_composite_choice_work(), "a final applied window supersedes intermediate measurement manifests");
            let visual = tree
                .node(scroll)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<ScrollArea>()
                .unwrap()
                .visual_scroll_y();
            if (16..19).contains(&index) {
                assert_eq!(domains.primary_state().pointer_capture_manager.current_capture(PointerId::MOUSE), Some(tree.node(scroll).unwrap().id));
            }
            eprintln!(
                "choice_current_metal dark={} frame={index} visual={visual} checked={checked} residents={} pending={}",
                theme.is_dark(),
                current.len(),
                tree.has_pending_composite_choice_work()
            );
        }
    }
    eprintln!("choice_current_metal publications={publications} failures={failures:?}");
    assert!(failures.is_empty(), "every first scrolled Showcase frame must have its actual current Choice");
}

#[cfg(target_os = "macos")]
#[test]
fn panel_data_body_order_actual_metal() {
    use crate::{
        core::composition::{list_view, tree_view},
        engines::hierarchical::NodeMeta,
        widgets::{tabular_view::column::ColumnModel, tree_view::TreeView},
    };
    use std::io::Write;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let output = std::env::temp_dir().join(format!("halcyon-panel-data-order-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&output).unwrap();
    eprintln!("panel_data_order evidence_dir={}", output.display());
    for (width, height) in [(720u32, 260u32), (733, 281)] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(width, height, 1.0).expect("ordinary Panel/data Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        for theme in [Theme::light(), Theme::dark()] {
            let mut list = ListView::new(ComboListSource::new(2));
            list.add_column_raw("Value", Column::new(220.0).with_flex(1.0));
            list.set_footer_height(0.0);
            let mut source = TreeView::new();
            source.set_tree_data(vec![NodeMeta {
                node_id:      1,
                parent_index: None,
                depth:        0,
                has_children: false,
                label:        "Actual tree row".into(),
            }]);
            let column = Column::new(220.0).with_flex(1.0);
            let id = column.id;
            let mut columns = ColumnModel::new();
            columns.push(column);
            source.set_columns(columns);
            source.set_tree_column(id);
            source.set_column_title(id, "Source");
            source.set_footer_height(0.0);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
            let (panel, (source, list)) = mount(
                &mut tree,
                root,
                panel(flex(
                    Flex::row().with_align_items(Alignment::Stretch),
                    (
                        tree_view(source).with_flex(FlexParams::flexible(1.0)).capture_with_body(),
                        list_view(list).with_flex(FlexParams::flexible(1.0)).capture(),
                    ),
                ))
                .with_padding(Padding::zero())
                .with_border(crate::core::paint::Color::TRANSPARENT, 0.0)
                .with_flex(FlexParams::flexible(1.0)),
            )
            .unwrap();
            let panel_node = tree.resolve_widget(&panel).unwrap();
            let members = tree.control_subtree_children(panel_node);
            assert_eq!(members.len(), 1);
            let member = members[0].1.as_ref().expect("Panel recipe declares its complete body interval");
            assert_eq!(member.z_index, LAYER_CONTENT);
            assert_eq!(member.member_index, 0);
            let mut retained = RetainedSceneTestHarness::new();
            let ready = frame(&mut tree, root, &mut retained, &mut renderer, &theme, width as f32, height as f32);
            let pixels = render(&mut renderer, &compositor, target, 1.0, &ready);
            let name = format!("{}-{width}x{height}.ppm", if theme.is_dark() { "dark" } else { "light" });
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(output.join(name)).unwrap();
            write!(file, "P6\n{width} {height}\n255\n").unwrap();
            for rgba in pixels.chunks_exact(4) {
                file.write_all(&rgba[..3]).unwrap();
            }
            let mut samples = Vec::new();
            for body in [source.body_node(&tree).unwrap(), list.body_node(&tree).unwrap()] {
                let rect = tree.get_absolute_paint_rect(body).unwrap();
                let scroll = tree.cumulative_scroll_offset(body);
                let rect = rect.translate(-scroll.0, -scroll.1);
                for y in [rect.y + 12.0, rect.bottom() - 20.0] {
                    samples.push(at(&pixels, width, 1.0, rect.right() - 25.0, y));
                }
            }
            eprintln!("panel_data_order dark={} width={width} panel={:?} samples={samples:?}", theme.is_dark(), rect(&tree, &panel));
            let expected = theme.colors.list.row_background;
            let expected = [
                crate::core::scene::linear_to_srgb(expected.r),
                crate::core::scene::linear_to_srgb(expected.g),
                crate::core::scene::linear_to_srgb(expected.b),
                expected.a,
            ]
            .map(|v| (v * 255.0).round() as u8);
            for pixel in samples {
                assert!(
                    pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
                    "actual row and blank body must cover Panel underlay: {pixel:?} vs {expected:?}"
                );
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[cfg(target_os = "macos")]
#[test]
fn desktop_data_tree_guides_follow_scrolled_disclosures_on_metal() {
    use crate::{
        core::event::InteractionDomains,
        engines::hierarchical::NodeMeta,
        widgets::{
            disclosure_toggle::DisclosureToggle,
            tabular_view::column::ColumnModel,
            tree_view::{TreeView, TreeViewBody},
        },
    };
    use std::io::Write;

    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/desktop-data-tree-{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    eprintln!("desktop_data_tree Metal evidence {}", output.display());
    let [width, height] = [300, 112];
    let theme = Theme::dark();
    let icons = builtin_registry();

    for scale in [1.0, 1.25, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("actual TreeView Metal");
        assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        let mut view = TreeView::new();
        let tree_col = Column::new(204.0);
        let tree_id = tree_col.id;
        let mut columns = ColumnModel::new();
        columns.push(tree_col);
        columns.push(Column::new(160.0));
        view.set_columns(columns);
        view.set_tree_column(tree_id);
        view.set_column_title(tree_id, "Structure");
        view.set_tree_data(
            [
                (None, 0, true, "Research"),
                (Some(0), 1, true, "Measurements"),
                (Some(1), 2, true, "Station 1"),
                (Some(2), 3, false, "Baseline"),
                (Some(2), 3, false, "Repeat"),
                (Some(1), 2, false, "Station 2"),
                (Some(0), 1, false, "Archive"),
                (None, 0, false, "Overview"),
            ]
            .into_iter()
            .enumerate()
            .map(|(index, (parent_index, depth, has_children, label))| NodeMeta {
                node_id: index as u64 + 1,
                parent_index,
                depth,
                has_children,
                label: label.to_owned(),
            })
            .collect(),
        );
        let link = view.horizontal_scroll_link();
        let body = view.create_body_widget();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(view), None, 0);
        let scroll = tree.add_child(
            root,
            Box::new(
                ScrollArea::new_unwired()
                    .with_horizontal_scroll_link(link.clone())
                    .enable_horizontal_scrollbar(true)
                    .with_content_owned_vertical_translation(),
            ),
            None,
            0,
        );
        let body = tree.add_child(scroll, Box::new(body), None, 0);
        tree.node_mut(scroll)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(body);
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let bounds = Constraints::tight(Size::new(width as f32, height as f32));
        frames.frame_with_appearance(&mut tree, root, bounds, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        tree.node_mut(scroll)
            .unwrap()
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .scroll_to(4.0, 43.0);
        tree.mark_layout_dirty(body);
        frames.frame_with_appearance(&mut tree, root, bounds, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        assert_eq!(link.get(), 4.0);

        let body_rect = tree.get_absolute_paint_rect(body).unwrap();
        assert_eq!(body_rect.y, 26.0);
        let view_body = tree.node(body).unwrap().widget().as_any().downcast_ref::<TreeViewBody>().unwrap();
        let probe = view_body.test_indentation_geometry_probe_entries();
        let station = probe.iter().find(|row| row.node_id == 3).unwrap();
        assert_eq!(station.indent_x, 36.0);
        let allocation = station.control_rect.unwrap();
        assert_eq!(allocation, RectF::new(37.0, 5.0, 16.0, 24.0));
        let toggle = tree.hit_test(41.0, body_rect.y + 17.0).expect("visible scrolled disclosure");
        let toggle_node = tree.find_by_id(toggle.widget_id).unwrap();
        assert!(tree.node(toggle_node).unwrap().widget().as_any().is::<DisclosureToggle>());

        let pos = Point::new(137.0, body_rect.y + 40.0);
        let body_owner = tree.widget_id_for_node(body).unwrap();
        assert_eq!(tree.hit_test(pos.x, pos.y).unwrap().widget_id, body_owner);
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
            router.route_input_event(&mut tree, event, Some(root), renderer.text_engine_mut(), None, domains.primary_state_mut(), &mut BindingRegistry::new());
        }
        let view = tree.node(root).unwrap().widget().as_any().downcast_ref::<TreeView>().unwrap();
        assert!(view.selection_state().is_selected(4));
        let selected = frames.frame_with_appearance(&mut tree, root, bounds, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        let pixels = render(&mut renderer, &compositor, surface, scale, &selected);
        let is_guide = |x, y| distance(at(&pixels, width, scale, x, y), [0x7a, 0x7e, 0x82, 255]) <= 4;
        let in_lane = |center, y| (-2..=2).any(|dx| is_guide(center + dx as f32 * 0.25, y));
        for depth in [1, 2] {
            let center = (depth as f32 + 0.5) * 18.0 - 4.0;
            let marks = (57..76).filter(|y| in_lane(center, *y as f32 + 0.5)).count();
            assert!(marks >= 4 && marks <= 15, "guide lane {depth} at {scale}× has {marks} painted dash rows");
            assert!(!(19..26).any(|y| in_lane(center, y as f32 + 0.5)), "partial first row cannot paint into the header");
        }
        let dark_well = at(&pixels, width, scale, 165.0, 35.0);
        assert!(distance(dark_well, [0x17, 0x18, 0x1a, 255]) <= 4);
        let selected_ink = at(&pixels, width, scale, 165.0, 64.0);
        assert!(distance(selected_ink, [0x3c, 0x42, 0x47, 255]) <= 4);
        let selection_mark = at(&pixels, width, scale, 1.5, 64.0);
        assert!(distance(selection_mark, [0xd5, 0xd8, 0xda, 255]) <= 4);
        assert!(!(40..47).any(|y| in_lane(41.0, y as f32 + 0.5)), "the guide must leave clearance through the real disclosure");

        let mut image = std::fs::File::create(output.join(format!("tree-{scale}x.ppm"))).unwrap();
        write!(image, "P6\n{} {}\n255\n", (width as f32 * scale) as u32, (height as f32 * scale) as u32).unwrap();
        for rgba in pixels.chunks_exact(4) {
            image.write_all(&rgba[..3]).unwrap();
        }
    }
}

#[test]
fn workbench_data_surfaces_actual_metal() {
    use crate::{
        core::{
            app::{AppContext, ModalStack, Screen, ScreenContext, ScreenFrameContext, ScreenStack},
            event::{InteractionDomains, Modifiers, PhysicalKeyCode},
            widget_tree::ControlSubtreePlacement,
        },
        widgets::{property_editor::PropertyEditor, screen_host::ScreenHost, tree_view::TreeViewBody},
    };
    use std::io::Write;
    fn save(dir: &std::path::Path, name: &str, width: u32, height: u32, pixels: &[u8]) {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dir.join(format!("{name}.ppm")))
            .unwrap();
        write!(file, "P6\n{width} {height}\n255\n").unwrap();
        for rgba in pixels.chunks_exact(4) {
            file.write_all(&rgba[..3]).unwrap();
        }
    }
    fn expected_color(color: crate::core::paint::Color) -> [u8; 4] {
        [
            crate::core::scene::linear_to_srgb(color.r),
            crate::core::scene::linear_to_srgb(color.g),
            crate::core::scene::linear_to_srgb(color.b),
            color.a,
        ]
        .map(|c| (c * 255.0).round() as u8)
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let output = std::env::temp_dir().join(format!("halcyon-workbench-data-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&output).unwrap();
    eprintln!("workbench_data evidence_dir={}", output.display());
    let mut ordinary_failures = Vec::new();
    for (width, height) in [(1280u32, 900u32), (1100, 823)] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(width, height, 1.0).expect("ordinary Workbench Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        for theme in [Theme::light(), Theme::dark()] {
            let theme_name = if theme.is_dark() { "dark" } else { "light" };
            let mut app = AppContext::new(theme.clone());
            app.set_gpu_resources(renderer.gpu_resources());
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
            let mut screen = actual_showcase::ShowcaseScreen::new();
            Screen::mount(
                &mut screen,
                &mut ScreenFrameContext {
                    app:         &mut app,
                    tree:        &mut tree,
                    parent_node: root,
                },
            );
            let mut retained = RetainedSceneTestHarness::new();
            let icons = builtin_registry();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut bindings = BindingRegistry::new();
            let constraints = Constraints::tight(Size::new(width as f32, height as f32));
            retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            let (bar, steps) = tree
                .iter_nodes()
                .find_map(|(node, n)| {
                    n.widget
                        .as_any()
                        .downcast_ref::<TabBar>()
                        .and_then(|bar| bar.entries().iter().position(|tab| tab.id == TabId(15)).map(|steps| (node, steps)))
                })
                .expect("actual Showcase Workbench tab");
            let bar_owner = tree.widget_id_for_node(bar).unwrap();
            router.request_focus_for_widget(&mut tree, bar_owner, domains.primary_state_mut());
            for (key_code, physical_key) in
                std::iter::repeat_n((KeyCode::Right, PhysicalKeyCode::ArrowRight), steps).chain([(KeyCode::Enter, PhysicalKeyCode::Enter)])
            {
                router.route_input_event(
                    &mut tree,
                    FusedInputEvent::KeyDown {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        key_code,
                        physical_key,
                        reservation: None,
                        modifiers: Modifiers::default(),
                        repeat: false,
                    },
                    Some(root),
                    renderer.text_engine_mut(),
                    None,
                    domains.primary_state_mut(),
                    &mut bindings,
                );
            }
            let mut screens = ScreenStack::new();
            let mut modals = ModalStack::new();
            screen.flush_pending_actions(&mut ScreenContext::new(&mut app, &mut screens, &mut modals, Some(&mut tree)));
            assert!(screen.take_rebuild_flag(), "actual tab intent must select Workbench at its Screen owner");
            for child in tree.children(root) {
                tree.remove_node(child);
            }
            Screen::mount(
                &mut screen,
                &mut ScreenFrameContext {
                    app:         &mut app,
                    tree:        &mut tree,
                    parent_node: root,
                },
            );
            let ready = retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            let before = render(&mut renderer, &compositor, target, 1.0, &ready);
            let name = format!("{theme_name}-{width}x{height}");
            save(&output, &format!("{name}-ordinary"), width, height, &before);
            let bodies: Vec<_> = tree
                .iter_nodes()
                .filter_map(|(node, n)| matches!(n.widget.debug_type_name(), "ListViewBody" | "TreeViewBody").then_some(node))
                .collect();
            assert_eq!(bodies.len(), 3, "actual Source, Preset and Pipeline bodies");
            assert_eq!(tree.iter_nodes().filter(|(_, n)| n.widget.as_any().is::<PropertyEditor>()).count(), 1);
            let mut points = Vec::new();
            for &body in &bodies {
                let rect = tree.get_absolute_paint_rect(body).unwrap();
                let scroll = tree.cumulative_scroll_offset(body);
                let rect = rect.translate(-scroll.0, -scroll.1);
                let clip = tree.get_viewport(body).unwrap();
                let rect = rect.intersection(&clip).expect("visible Workbench body");
                points.push(Point::new(rect.right() - 25.0, rect.y + 22.0));
                points.push(Point::new(rect.right() - 25.0, rect.bottom() - 12.0));
            }
            let panel_bodies: Vec<_> = tree
                .iter_nodes()
                .filter_map(|(node, n)| {
                    n.widget
                        .as_any()
                        .downcast_ref::<Panel>()
                        .filter(|panel| tree.node(panel.child).unwrap().widget.as_any().is::<SplitPane>())
                        .map(|panel| (node, panel.child))
                })
                .collect();
            assert_eq!(panel_bodies.len(), 2, "actual full-bleed Navigator and Workspace Panel recipes");
            let local: Vec<_> = bodies
                .iter()
                .map(|&body| retained.local_fragment(tree.widget_id_for_node(body).unwrap()).unwrap())
                .collect();
            let geometry: Vec<_> = bodies.iter().map(|&body| tree.get_absolute_paint_rect(body).unwrap()).collect();
            for &(panel, body) in &panel_bodies {
                assert_eq!(tree.children(panel), [body]);
                tree.set_control_subtree_order(panel, &[body], ControlSubtreePlacement::Main { z_index: LAYER_CONTENT })
                    .unwrap();
            }
            // Redeclaring the already installed order is intentionally a no-op.
            // Request a scene publication rather than rendering the harness's
            // empty idle/no-publication result as a new black framebuffer.
            tree.mark_paint_dirty(root);
            let ordered = retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            assert!(ordered.scene_built);
            let reference = render(&mut renderer, &compositor, target, 1.0, &ordered);
            save(&output, &format!("{name}-ordered-reference"), width, height, &reference);
            for (i, &body) in bodies.iter().enumerate() {
                assert_eq!(tree.get_absolute_paint_rect(body).unwrap(), geometry[i]);
                assert!(
                    Arc::ptr_eq(&local[i], &retained.local_fragment(tree.widget_id_for_node(body).unwrap()).unwrap()),
                    "closed order retains the actual data painter"
                );
            }
            let expected = expected_color(theme.colors.list.row_background);
            let tree_well = expected_color(if theme.is_dark() { crate::core::paint::Color::from_hex(0x17181a) } else { theme.colors.list.row_background });
            let observed: Vec<_> = points.iter().map(|p| at(&before, width, 1.0, p.x, p.y)).collect();
            let corrected: Vec<_> = points.iter().map(|p| at(&reference, width, 1.0, p.x, p.y)).collect();
            eprintln!("workbench_data {name} points={points:?} ordinary={observed:?} ordered={corrected:?} expected={expected:?}");
            let alternate = expected_color(theme.list_view_alternate_background());
            for (index, pixel) in corrected.iter().enumerate() {
                let matches = |color: [u8; 4]| pixel.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 1);
                let is_tree = tree.node(bodies[index / 2]).unwrap().widget().as_any().is::<TreeViewBody>();
                let base = if is_tree { tree_well } else { expected };
                assert!(
                    matches(base) || (!is_tree && index % 2 == 1 && matches(alternate)),
                    "actual first-row/blank-or-terminal-row pixels: {pixel:?} vs {base:?}/{alternate:?}"
                );
            }
            if observed != corrected {
                ordinary_failures.push(name);
            }
            let pipeline = bodies
                .iter()
                .copied()
                .max_by(|a, b| {
                    tree.get_absolute_paint_rect(*a)
                        .unwrap()
                        .x
                        .total_cmp(&tree.get_absolute_paint_rect(*b).unwrap().x)
                })
                .unwrap();
            let rect = tree.get_absolute_paint_rect(pipeline).unwrap();
            let point = Point::new(rect.x + 95.0, rect.y + 54.0);
            let pipeline_owner = tree.widget_id_for_node(pipeline).unwrap();
            assert_eq!(tree.hit_test(point.x, point.y).unwrap().widget_id, pipeline_owner, "real Workbench row hit survives ordering");
            for event in [
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       point,
                    delta:     (1.0, 0.0),
                    device:    crate::core::event::PointerDevice::Mouse,
                    buttons:   crate::core::event::PointerButtonsState {
                        primary:   false,
                        secondary: false,
                        auxiliary: false,
                    },
                },
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        Instant::now(),
                    pos:         point,
                    device:      crate::core::event::PointerDevice::Mouse,
                    button:      crate::core::event::PointerButton::Primary,
                    click_count: 1,
                },
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       point,
                    device:    crate::core::event::PointerDevice::Mouse,
                    button:    crate::core::event::PointerButton::Primary,
                },
            ] {
                router.route_input_event(&mut tree, event, Some(root), renderer.text_engine_mut(), None, domains.primary_state_mut(), &mut bindings);
            }
            let selected =
                retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            let selected_pixels = render(&mut renderer, &compositor, target, 1.0, &selected);
            save(&output, &format!("{theme_name}-{width}x{height}-selected"), width, height, &selected_pixels);
            assert_ne!(selected_pixels, reference, "real row selection and hover remain visible");
            let property = tree
                .iter_nodes()
                .find_map(|(id, n)| n.widget.as_any().is::<PropertyEditor>().then_some(id))
                .unwrap();
            let property_geometry = tree.get_absolute_paint_rect(property);
            let before_scroll = tree.cumulative_scroll_offset(pipeline);
            router.route_input_event(
                &mut tree,
                FusedInputEvent::Scroll {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       point,
                    delta:     (0.0, -72.0),
                    source:    crate::core::event::ScrollSource::Wheel,
                },
                Some(root),
                renderer.text_engine_mut(),
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            let scrolled =
                retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            assert!(tree.cumulative_scroll_offset(pipeline).1 > before_scroll.1, "actual enclosing ListView ScrollArea retains scrolling");
            assert_eq!(tree.get_absolute_paint_rect(property), property_geometry, "neighboring inspector remains allocated in place");
            let scroll_pixels = render(&mut renderer, &compositor, target, 1.0, &scrolled);
            save(&output, &format!("{theme_name}-{width}x{height}-scrolled"), width, height, &scroll_pixels);
            assert_ne!(selected_pixels, scroll_pixels);
        }
    }
    assert!(ordinary_failures.is_empty(), "ordinary Panel recipe must already order its real body above underlay: {ordinary_failures:?}");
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

#[cfg(target_os = "macos")]
#[test]
fn tab_chrome_vertical_states_actual_metal() {
    use crate::{
        core::event::{FusedInputEvent, InteractionDomains, PointerButtonsState, PointerDevice, WindowId},
        widgets::tab_bar::{TabEntries, TabEntry},
    };
    use std::{io::Write, time::Instant};
    fn inactive_face(nodes: &[SceneNode], gradient: &crate::core::paint::GradientDef) -> Option<RectF> {
        nodes.iter().find_map(|node| match node {
            SceneNode::GradientRect(g) if &g.gradient == gradient => Some(g.rect),
            SceneNode::Clip(n) => inactive_face(&n.children, gradient),
            SceneNode::RetainedFragment(n) => inactive_face(&n.children, gradient),
            SceneNode::Scroll(n) => inactive_face(&n.children, gradient),
            SceneNode::Layer(n) => inactive_face(&n.children, gradient),
            _ => None,
        })
    }
    fn outer_faces(nodes: &[SceneNode], out: &mut Vec<(RectF, [f32; 4])>) {
        for node in nodes {
            match node {
                SceneNode::Clip(c) => {
                    if c.children
                        .iter()
                        .any(|n| matches!(n, SceneNode::Rect(r) if r.z_index == crate::core::paint::LAYER_CONTENT + 2 && r.rect == c.rect))
                    {
                        out.push((c.rect, c.rounded.map_or([0.0; 4], |r| [r.tl, r.tr, r.bl, r.br])));
                    }
                    outer_faces(&c.children, out);
                }
                SceneNode::RetainedFragment(n) => outer_faces(&n.children, out),
                SceneNode::Scroll(n) => outer_faces(&n.children, out),
                SceneNode::Layer(n) => outer_faces(&n.children, out),
                _ => {}
            }
        }
    }
    fn corner_pixels(pixels: &[u8], scale: f32, face: RectF, first: bool, last: bool, selected_rule: bool) {
        let pixel = 1.0 / scale;
        let rule_left = at(pixels, 260, scale, face.x + 0.5 * pixel, face.center().y);
        if selected_rule {
            let columns = (2.0 * scale).round() as u32;
            let ink = [0xd5, 0xd8, 0xda, 0xff];
            for col in 0..columns {
                let center = face.x + (col as f32 + 0.5) * pixel;
                let actual = at(pixels, 260, scale, center, face.center().y);
                assert!(distance(actual, ink) <= 3, "opaque selected rule at {scale}×, column {col}: {actual:?}");
            }
            let adjacent = face.x + (columns as f32 + 0.5) * pixel;
            assert!(distance(at(pixels, 260, scale, adjacent, face.center().y), ink) > 3, "rule has the exact snapped extent");
        }
        // A nonterminal bottom joint is open: its following row owns that
        // separator. Only a terminal bottom has an edge to compare corners to.
        for (y, rounded) in [(face.y + 0.5 / scale, first), (face.bottom() - 0.5 / scale, true)]
            .into_iter()
            .take(if last { 2 } else { 1 })
        {
            let edge = at(pixels, 260, scale, face.x + 4.5, y);
            let left = at(pixels, 260, scale, face.x + 0.5 / scale, y);
            let right = at(pixels, 260, scale, face.right() - 0.5 / scale, y);
            if rounded {
                let straight = if selected_rule { rule_left } else { edge };
                assert!(distance(left, straight) > 3, "actual left corner cutout differs from the straight edge: {left:?} {straight:?}");
            } else {
                assert!(left.iter().zip(edge).all(|(a, b)| a.abs_diff(b) <= 1), "internal left corner remains square");
            }
            // Same edge color permits one RGBA8 quantization unit per channel.
            assert!(right.iter().zip(edge).all(|(a, b)| a.abs_diff(b) <= 1), "the common right rail side remains square: {right:?} {edge:?}");
        }
    }
    fn save_pixels(output: &std::path::Path, pixels: &[u8], name: &str) {
        let path = output.join(name);
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
        write!(file, "P6\n260 112\n255\n").unwrap();
        for p in pixels.chunks_exact(4) {
            file.write_all(&p[..3]).unwrap();
        }
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let output = std::env::temp_dir().join(format!("halcyon-tab-chrome-vertical-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&output).unwrap();
    eprintln!("tab_chrome_vertical evidence_dir={}", output.display());
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(260, 112, scale).expect("ordinary vertical tabs require Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        for (theme, name) in [(Theme::light(), "light"), (Theme::dark(), "dark")] {
            let mut tabs = TabBar::new(tab_bar_sink()).with_axis(Axis::Vertical);
            let mut disabled = TabEntry::new(TabId(3), "Unavailable");
            disabled.enabled = false;
            tabs.set_entries(TabEntries::try_new(vec![TabEntry::new(TabId(1), "Selected"), TabEntry::new(TabId(2), "Hovered"), disabled]).unwrap());
            tabs.set_active_tab(Some(TabId(1)));
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(tabs), None, 0);
            let owner = tree.widget_id_for_node(root).unwrap();
            let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
            let mut domains = InteractionDomains::new();
            let icons = builtin_registry();
            let constraints = Constraints::tight(Size::new(260.0, 112.0));
            retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            let mut router = crate::core::event_router::EventRouter::new();
            router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
            let row = tree
                .node(root)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<TabBar>()
                .unwrap()
                .primary_rect(TabId(2))
                .unwrap();
            let mut bindings = crate::runtime::binding_registry::BindingRegistry::new();
            router.route_input_event(
                &mut tree,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       row.center(),
                    delta:     (0.0, 0.0),
                    device:    PointerDevice::Mouse,
                    buttons:   PointerButtonsState {
                        primary:   false,
                        secondary: false,
                        auxiliary: false,
                    },
                },
                Some(root),
                renderer.text_engine_mut(),
                None,
                domains.primary_state_mut(),
                &mut bindings,
            );
            let ready = retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            let pixels = render(&mut renderer, &compositor, surface, scale, &ready);
            let bar = tree.node(root).unwrap().widget.as_any().downcast_ref::<TabBar>().unwrap();
            let enabled = [1, 2].map(|i| bar.primary_rect(TabId(i)).unwrap());
            assert!(enabled.iter().all(|r| r.width == 260.0));
            assert!(bar.primary_rect(TabId(3)).is_none(), "disabled entry is not an eligible navigation target");
            let recipe = theme.tab_bar_recipe().unwrap();
            let disabled = recipe.disabled.as_ref().unwrap_or(&recipe.inactive);
            let inactive = inactive_face(&ready.scene_root, &disabled.face).expect("actual disabled face emission");
            assert!((inactive.right() - (260.0 - 1.0 / scale)).abs() < 0.001);
            let cells = [enabled[0], enabled[1], inactive];
            assert!(distance(at(&pixels, 260, scale, 200.0, cells[0].center().y), at(&pixels, 260, scale, 200.0, cells[1].center().y)) > 3);
            assert!(distance(at(&pixels, 260, scale, 200.0, cells[1].center().y), at(&pixels, 260, scale, 200.0, cells[2].center().y)) > 3);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
            let mut faces = Vec::new();
            outer_faces(&ready.scene_root, &mut faces);
            let radius = if theme.is_dark() { 2.0 } else { 3.0 };
            assert_eq!(faces.iter().map(|(_, r)| *r).collect::<Vec<_>>(), vec![[radius, 0.0, 0.0, 0.0], [0.0; 4], [0.0, 0.0, radius, 0.0]]);
            for (index, (face, _)) in faces.iter().enumerate() {
                corner_pixels(&pixels, scale, *face, index == 0, index == 2, theme.is_dark() && index == 0);
            }
            if scale == 1.0 {
                save_pixels(&output, &pixels, &format!("vertical-{name}-states.ppm"));
            }
            let mut single = TabBar::new(tab_bar_sink()).with_axis(Axis::Vertical);
            single.set_tabs(&[(TabId(1), "Single", true)]);
            single.set_active_tab(Some(TabId(1)));
            let mut single_tree = WidgetTree::new();
            let single_root = single_tree.create_root(Box::new(single), None, 0);
            let single_frame = RetainedSceneTestHarness::new_at_scale(scale).frame_with_appearance(
                &mut single_tree,
                single_root,
                constraints,
                &theme,
                renderer.text_engine_mut(),
                &icons,
                &InteractionDomains::new(),
                WindowId::PRIMARY,
            );
            let single_pixels = render(&mut renderer, &compositor, surface, scale, &single_frame);
            faces.clear();
            outer_faces(&single_frame.scene_root, &mut faces);
            assert_eq!(faces.len(), 1);
            assert_eq!(faces[0].1, [radius, 0.0, radius, 0.0]);
            corner_pixels(&single_pixels, scale, faces[0].0, true, true, theme.is_dark());
            if scale == 1.0 {
                save_pixels(&output, &single_pixels, &format!("vertical-{name}-single.ppm"));
            }
        }
    }
}

#[test]
fn shared_surfaces_actual_tab_panel_full_partial_zero_resize_and_themes_gpu() {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(360, 180, scale).expect("native GPU adapter");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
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
            let panel_owner = tree.widget_id_for_node(tree.resolve_widget(&panel).unwrap()).unwrap();
            assert_eq!(has_shadow(&retained.local_fragment(panel_owner).unwrap()), !theme.is_dark(), "only Light casts the ordinary card shadow");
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
            let separator_y = if theme.is_dark() { p.y + 30.0 - 0.5 / scale } else { p.y + theme.borders.b1 + theme.typography.font_size + 8.0 };
            assert_ne!(
                at(&pixels, 360, scale, x, separator_y),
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
    for scale in [1.25, 1.5, 2.0] {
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
                // At 1.5x the snapped three-unit crown occupies five pixels.
                // Sample two full pixels below it and above the caption.
                let below_crown = if scale == 1.5 { 7.5 / scale } else { 4.0 };
                for y in [bar_rect.y + below_crown, bar_rect.bottom() - 0.5 / scale] {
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
    use crate::{
        core::{event::InteractionDomains, text_engine::TextEngine},
        platform::font_manager::DesktopFont,
    };

    fn observed(nodes: &[SceneNode], text: &mut Vec<TextNode>, contours: &mut Vec<crate::core::scene::RectNode>, cues: &mut Vec<(RectF, f32)>) {
        for node in nodes {
            match node {
                SceneNode::Text(value) => text.push(value.clone()),
                SceneNode::Rect(value) if value.z_index == LAYER_CONTENT + 2 => contours.push(value.clone()),
                SceneNode::RoundedRect(value) if value.z_index == LAYER_CONTENT + 7 => cues.push((value.rect, 0.0)),
                SceneNode::BorderRect(value) if value.z_index == LAYER_CONTENT + 7 => cues.push((value.rect, value.border_width)),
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

    fn check_caption(renderer: &mut WgpuRenderer, caption: &TextNode, cell: RectF, theme: &Theme, active: bool) {
        let size = theme.typography.font_size;
        let engine = renderer.text_engine_mut();
        let shaped = if theme.is_dark() {
            let role = if active { DesktopFont::SemiBold } else { DesktopFont::Regular };
            let catalog = engine.font_face_catalog().unwrap();
            let binding = catalog.desktop_binding(role, Default::default()).unwrap();
            engine.shape_bound_text(&caption.text, size, &binding).unwrap()
        } else {
            engine.shape(&caption.text, size)
        };
        assert_eq!(caption.font_size, size);
        assert!(caption.binding == shaped.binding, "resolved tab face for {:?}, active={active}", caption.text);
        assert!((caption.position.x - (cell.x + (cell.width - shaped.width) * 0.5)).abs() < 0.001);
        assert!((caption.position.y - (cell.y + (cell.height - shaped.height) * 0.5)).abs() < 0.001);
        assert!(shaped.width <= cell.width && shaped.height <= cell.height);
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
            let neutral = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let neutral_pixels = render(&mut renderer, &compositor, target, scale, &neutral);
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
            let tab_cells = [TabId(1), TabId(2), TabId(3)].map(|id| {
                tree.read_widget(&bar, |bar| bar.primary_rect(id).unwrap()).unwrap().translate(geometry[0].x, geometry[0].y)
            });
            let cell_for = |name: &str| match name {
                "Property Editor" => tab_cells[0],
                "Gauges" => tab_cells[1],
                _ => tab_cells[2],
            };
            for caption in &captions {
                check_caption(&mut renderer, caption, cell_for(&caption.text), &theme, caption.text == "Gauges");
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
            let pixel = 1.0 / scale;
            let (cue, stroke) = cues[0];
            if theme.is_dark() {
                assert_eq!(stroke, theme.focus_ring.focused_width);
                let inside = cue.expand(-stroke);
                assert!(inside.x <= caption.x && inside.right() >= caption.right());
                assert!(inside.y <= caption.y && inside.bottom() >= caption.bottom(), "caption clears the entire perimeter: {inside:?} {caption:?}");
            } else {
                assert!(!cue.intersects(&caption), "ordinary caption preserves caption/cue clearance");
            }
            let rows = ((if theme.is_dark() { 2.0 } else { 3.0 }) * scale).round() as u32;
            let stripe = RectF::new(face.x, face.y, face.width, rows as f32 * pixel);
            assert!(stripe.bottom() < caption.y, "stripe clears the measured caption: {stripe:?}, {caption:?}");
            assert!(!stripe.intersects(&cue));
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
            let stripe_ink = if theme.is_dark() { theme.desktop_selection_ink() } else { theme.colors.accents.primary };
            assert_eq!(cap.color, stripe_ink.into());
            assert!(
                interiors
                    .iter()
                    .any(|r| r.x == face.x + pixel && r.y == stripe.bottom() && r.width == face.width - 2.0 * pixel),
                "surface starts directly below the stripe with one-physical-pixel sides"
            );
            let accent = stripe_ink.to_array().map(|v| (crate::core::scene::linear_to_srgb(v) * 255.0).round() as u8);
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
                assert_eq!(at(&neutral_pixels, 360, scale, x, y), fill, "same full surface, lateral interior and open lower join");
                if !cue.contains(Point::new(x, y)) {
                    assert_eq!(at(&pixels, 360, scale, x, y), fill, "focus stays inside its own cue");
                }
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
                check_caption(&mut renderer, after, cell_for(&after.text), &theme, after.text == "Property Editor");
                if theme.is_dark() && matches!(after.text.as_str(), "Property Editor" | "Gauges") {
                    assert!(before.binding != after.binding, "selection switches the face inside the settled cell");
                } else {
                    same_caption(&mut renderer, before, after);
                }
            }
            assert_eq!(tab_cells, [TabId(1), TabId(2), TabId(3)].map(|id| {
                tree.read_widget(&bar, |bar| bar.primary_rect(id).unwrap()).unwrap().translate(geometry[0].x, geometry[0].y)
            }));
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
        // Adjacent logical coordinates can differ by one f32 rounding unit
        // after new caption widths change the order of the width arithmetic.
        let pixel = |x: f32| (x * scale).round();
        assert_eq!(pixel(top[0].right()), pixel(selected.x));
        assert_eq!(pixel(top[1].right()), pixel(footprint.x));
        assert_eq!(pixel(top[2].x), pixel(footprint.right()));
        let pixels = render(&mut renderer, &compositor, target, scale, &ready);
        let y = panel_rect.y + 0.5 / scale;
        let through_x = footprint.x + footprint.width * 0.5;
        assert_eq!(
            at(&pixels, 360, scale, through_x, y),
            at(&pixels, 360, scale, through_x, y + 20.0),
            "same true divider/through stroke owns junction and outside span"
        );
        assert_eq!(
            pixel(top.iter().map(|r| r.width).sum::<f32>() + footprint.width),
            pixel(panel_rect.width - selected.width),
            "only selected interior and exact divider footprint are removed"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn document_tabs_shared_surface_aperture_withdraws_during_live_drag_and_restores_actual_metal() {
    use crate::{
        core::{
            event::{InteractionDomainId, InteractionDomains, PointerButton, PointerDevice, RawButtonState, RawInputEvent, WindowId},
            event_router::EventRouter,
            input_fusion::InputFusion,
        },
        model::tab_bar::tab_reorder_sink,
        runtime::binding_registry::BindingRegistry,
        widgets::button::Button,
    };
    use std::time::{Duration, Instant};
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (mut renderer, compositor, target) = setup_with_size_and_scale(360, 180, scale).expect("ordinary Metal renderer");
        for theme in [Theme::light(), Theme::dark()] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
            let owner = tree.widget_handle::<Flex>(root).unwrap();
            // This existing shared-edge profile admits direct siblings. Use its
            // ordinary legacy mount with the same closed declared Close role;
            // the real ScrollArea recipe is covered by the workspace frames.
            let bar = mount(&mut tree, root, widget(tabs().with_reorder_sink(tab_reorder_sink())).capture()).unwrap();
            let bar_node = tree.resolve_widget(&bar).unwrap();
            let first = tree.add_child(bar_node, Box::new(Button::with_text("Close")), None, 0);
            let close_node = tree.add_child(bar_node, Box::new(Button::with_text("Close")), None, 0);
            tree.update_widget(&bar, |bar, effects| {
                bar.set_close_roles(vec![(TabId(1), first), (TabId(2), close_node)]);
                effects.invalidate_layout();
            })
            .unwrap();
            tree.set_control_subtree_order(bar_node, &[first, close_node], crate::prelude::ControlSubtreePlacement::Main { z_index: 16 })
                .unwrap();
            let (panel, ()) = mount(&mut tree, root, surface().with_flex(FlexParams::flexible(1.0))).unwrap();
            shared_surface(&mut tree, SharedSurfaceEdge::tabs(&owner, &bar, &panel)).unwrap();
            let mut retained = RetainedSceneTestHarness::new_at_scale(scale);
            let initial = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let baseline = render(&mut renderer, &compositor, target, scale, &initial);
            let b = rect(&tree, &bar);
            let pane = rect(&tree, &panel);
            assert_eq!(b.bottom(), pane.y);
            let span = tree
                .read_widget(&bar, |bar| bar.selected_contact_span(b, scale, theme.ordinary_tab_bar()))
                .unwrap()
                .unwrap();
            let center = span.x + span.width * 0.5;
            let interior = at(&baseline, 360, scale, center, pane.y + 16.0);
            assert!(distance(at(&baseline, 360, scale, center, pane.y + 0.5 / scale), interior) <= 3);
            let epoch = tree.node(bar_node).unwrap().layout_epoch;
            let point = |id| {
                tree.read_widget(&bar, |bar| bar.primary_rect(id).unwrap())
                    .unwrap()
                    .translate(b.x, b.y)
                    .center()
            };
            let (from, to) = (point(TabId(2)), point(TabId(1)));
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut fusion = InputFusion::new();
            let mut bindings = BindingRegistry::new();
            let mut now = Instant::now();
            let mut input = |tree: &mut WidgetTree, raw| {
                let mut events = Vec::new();
                fusion.process_raw_with_gesture_sessions(
                    raw,
                    InteractionDomainId::PRIMARY,
                    &mut domains.primary_state_mut().gesture_registry,
                    tree,
                    None,
                    &mut events,
                );
                fusion.flush_with_gesture_sessions(&mut events);
                for event in events {
                    router.route_session_input_event(tree, event, Some(root), renderer.text_engine_mut(), None, domains.primary_state_mut(), &mut bindings);
                }
            };
            input(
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
            for position in [to, crate::core::math::Point::new(to.x + 0.25, to.y)] {
                now += Duration::from_millis(16);
                input(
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
            drop(input);
            let moving = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            assert!(tree.read_widget(&bar, TabBar::reorder_preview_active).unwrap());
            assert!(
                tree.read_widget(&bar, |bar| bar.selected_contact_span(b, scale, theme.ordinary_tab_bar()))
                    .unwrap()
                    .is_none()
            );
            let moving = render(&mut renderer, &compositor, target, scale, &moving);
            assert_eq!(rect(&tree, &panel), pane);
            assert_eq!(tree.node(bar_node).unwrap().layout_epoch, epoch, "drag motion does not perform Layout");
            assert_eq!(at(&moving, 360, scale, center, pane.y + 16.0), interior, "actual pane fill stays unchanged");
            for x in 10..350 {
                assert!(
                    distance(at(&moving, 360, scale, x as f32, pane.y + 0.5 / scale), interior) > 3,
                    "the ordinary Panel owns its entire top interval during preview: {x}"
                );
            }
            router.cancel_pointer_session_with_tree(
                &mut tree,
                crate::core::event::PointerId::MOUSE,
                crate::core::event::CancellationReason::SystemCancel,
                domains.primary_state_mut(),
            );
            let restored = frame(&mut tree, root, &mut retained, &mut renderer, &theme, 360.0, 180.0);
            let restored = render(&mut renderer, &compositor, target, scale, &restored);
            assert_eq!(
                tree.read_widget(&bar, |bar| bar.selected_contact_span(b, scale, theme.ordinary_tab_bar()))
                    .unwrap(),
                Some(span)
            );
            assert_eq!(at(&restored, 360, scale, center, pane.y + 0.5 / scale), at(&baseline, 360, scale, center, pane.y + 0.5 / scale));
            assert_eq!(rect(&tree, &panel), pane);
        }
    }
}
