use super::*;
use crate::{
    core::{
        app::paint_tree_with_appearance,
        composition::{mount, underlay, widget},
        event::InteractionDomains,
        layout::{Alignment, LayoutResult, Padding},
        paint::{Color as PaintColor, EffectivePaintOrder},
        rect_authority::{PaintAuthorityGuard, UpdateAuthorityGuard},
        transition::TransitionLayer,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{ControlSubtreePlacement, NodeId},
    },
    renderer::batcher::PrimitiveData,
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::{
        button::Button,
        fixed_spacer::FixedSpacer,
        flex::{SurfaceRole, SurfaceTreatment},
        scrollbar::ScrollbarV,
    },
};
use std::io::Write;

// A passive original-Z overlay witness inside the ordinary content subtree.
struct OverlayProbe(WidgetInternalId);

impl WidgetDowncast for OverlayProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for OverlayProbe {
    fn id(&self) -> WidgetInternalId {
        self.0
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(0.0, 20.0));
        LayoutResult::new(size, size)
    }

    fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, _: TreeWidgetId) {
        cx.scene
            .push_rect(RectF::new(rect.right() - 12.0, rect.y + 4.0, 12.0, 8.0), PaintColor::from_hex(0x2255EE), LAYER_OVERLAY, None);
    }
}

#[derive(Debug, PartialEq)]
struct Geometry {
    thumb:        RectF,
    thumb_clip:   RectF,
    fill:         RectF,
    fill_clip:    RectF,
    overlay:      RectF,
    overlay_clip: RectF,
}

struct Rendered {
    pixels:        Vec<u8>,
    geometry:      Geometry,
    thumb_color:   Color,
    chrome_rects:  Vec<(RectF, Color)>,
    thumb_order:   EffectivePaintOrder,
    fill_order:    EffectivePaintOrder,
    overlay_order: EffectivePaintOrder,
}

fn scene(nodes: Vec<SceneNode>, theme: &Theme) -> SceneGraph {
    let mut builder = SceneBuilder::new();
    builder.set_clear_color(theme.colors.surfaces.base0.into());
    builder.push_retained_fragment(nodes.into());
    builder.build()
}

fn render(renderer: &mut WgpuRenderer, compositor: &Compositor, surface: SurfaceId, scene: SceneGraph) -> Rendered {
    let plan = DrawPlanBuilder::new()
        .build_multi(&HashMap::from([(surface, scene)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0)
        .expect("ordinary mounted scroll content must lower");
    let primitives = &plan.surface_data[&surface].primitives;
    let rect = |z, predicate: &dyn Fn(RectF) -> bool| {
        primitives
            .iter()
            .find_map(|primitive| match primitive.data {
                PrimitiveData::Rect { rect, .. } if primitive.key.z_layer == z && predicate(rect) => Some((rect, primitive)),
                _ => None,
            })
            .expect("actual rectangle in ordinary draw plan")
    };
    let (thumb, thumb_primitive) = rect(LAYER_SCROLLBAR, &|r| r.height > 40.0 && r.width == 10.0);
    let (fill, fill_primitive) = rect(1, &|r| r.height > 300.0);
    let (overlay, overlay_primitive) = rect(LAYER_OVERLAY, &|r| r.width == 12.0 && r.height == 8.0);
    let geometry = Geometry {
        thumb,
        thumb_clip: thumb_primitive.clip_state.rect,
        fill,
        fill_clip: fill_primitive.clip_state.rect,
        overlay,
        overlay_clip: overlay_primitive.clip_state.rect,
    };
    let thumb_color = match thumb_primitive.data {
        PrimitiveData::Rect { color, .. } => color,
        _ => unreachable!("selected rectangular thumb"),
    };
    let orders = (thumb_primitive.key.effective_order(), fill_primitive.key.effective_order(), overlay_primitive.key.effective_order());
    let chrome_rects = primitives
        .iter()
        .filter(|primitive| primitive.key.z_layer == LAYER_SCROLLBAR && primitive.key.effective_order() == orders.0)
        .filter_map(|primitive| match primitive.data {
            PrimitiveData::Rect { rect, color } => Some((rect, color)),
            _ => None,
        })
        .collect();
    let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("real scroll content, thumb and overlay");
    let commands = &compiled.surface_compiled_data(surface).unwrap().draw_commands;
    assert!(commands.windows(2).all(|pair| pair[0].order() <= pair[1].order()));
    let pixels = read_compiled_surface(renderer, &compiled, surface).expect("actual Metal encode and readback");

    Rendered {
        pixels,
        geometry,
        thumb_color,
        chrome_rects,
        thumb_order: orders.0,
        fill_order: orders.1,
        overlay_order: orders.2,
    }
}

// Restore only the former effective order for a same-geometry GPU comparison.
// This is an oracle over emitted scene metadata, not an alternate production traversal.
fn without_content_band(nodes: &[SceneNode], owner: TreeWidgetId) -> Vec<SceneNode> {
    nodes
        .iter()
        .cloned()
        .map(|mut node| {
            match &mut node {
                SceneNode::RetainedFragment(fragment) => {
                    if fragment
                        .control_subtree_member
                        .is_some_and(|member| member.scope == owner && member.z_index == LAYER_CONTENT && member.member_index == 0)
                    {
                        fragment.control_subtree_member = None;
                    }
                    fragment.children = without_content_band(&fragment.children, owner).into();
                }
                SceneNode::Clip(clip) => clip.children = without_content_band(&clip.children, owner),
                SceneNode::Scroll(scroll) => scroll.children = without_content_band(&scroll.children, owner),
                SceneNode::Layer(layer) => layer.children = without_content_band(&layer.children, owner),
                _ => {}
            }

            node
        })
        .collect()
}

fn save_crop(output: &std::path::Path, name: &str, pixels: &[u8], width: u32, rect: RectF) {
    let (left, top, right, bottom) = (rect.x.floor() as u32, rect.y.floor() as u32, rect.right().ceil() as u32, rect.bottom().ceil() as u32);
    let mut file = std::fs::File::create(output.join(format!("{name}.ppm"))).unwrap();
    write!(file, "P6\n{} {}\n255\n", right - left, bottom - top).unwrap();
    for y in top..bottom {
        for x in left..right {
            file.write_all(&pixel_at(pixels, width, x, y)[..3]).unwrap();
        }
    }
}

fn encoded(value: f32) -> u8 {
    let value = if value <= 0.0031308 { 12.92 * value } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[test]
fn scroll_content_overlay_real_metal_fresh_and_retained() {
    let (width, height) = (220, 180);
    let (mut renderer, compositor, surface) = setup_with_size(width, height).expect("a real native GPU adapter is required");
    let adapter = renderer.headless_adapter_for_test();
    assert_eq!(adapter.backend, wgpu::Backend::Metal, "this proof requires Metal");
    assert_ne!(adapter.device_type, wgpu::DeviceType::Cpu);
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/scroll-content-overlay/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    eprintln!("scroll_content_overlay_ adapter={adapter:?} evidence={}", output.display());

    for theme in [Theme::dark(), Theme::light()] {
        let palette = if theme.is_dark() { "dark" } else { "light" };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_padding(Padding::all(12.0)).with_align_items(Alignment::Stretch)), None, 0);
        let scroll = tree.add_child(root, Box::new(ScrollArea::new_unwired()), None, 0);
        tree.set_flex(scroll, FlexParams::flexible(1.0));
        let (background, body) = mount(
            &mut tree,
            scroll,
            underlay(
                widget(Flex::column().with_surface(SurfaceTreatment::new(SurfaceRole::DataWell))).capture(),
                widget(Flex::column().with_align_items(Alignment::Stretch)).capture(),
            ),
        )
        .unwrap();
        let background = tree.resolve_widget(&background).unwrap();
        let body = tree.resolve_widget(&body).unwrap();
        let content = tree.node(body).unwrap().parent.unwrap();
        assert_eq!(tree.children(scroll), vec![content]);
        tree.node_mut(scroll)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .unwrap()
            .wire_content(content);
        tree.set_control_subtree_order(scroll, &[content], ControlSubtreePlacement::Main { z_index: 900 })
            .unwrap();
        let gap = tree.add_child(body, Box::new(FixedSpacer::new(0.0, 12.0)), None, 0);
        tree.set_flex(gap, FlexParams::fixed(12.0));
        let probe = tree.add_child(body, Box::new(OverlayProbe(WidgetInternalId::new())), None, 0);
        tree.set_flex(probe, FlexParams::fixed(20.0));
        let clicks = Rc::new(Cell::new(0));
        let count = clicks.clone();
        let button = tree.add_child(body, Box::new(Button::with_text("Action").on_click(move || count.set(count.get() + 1))), None, 0);
        tree.set_flex(button, FlexParams::fixed(40.0));
        let tail = tree.add_child(body, Box::new(FixedSpacer::new(0.0, 300.0)), None, 0);
        tree.set_flex(tail, FlexParams::fixed(300.0));
        let scroll_owner = tree.node(scroll).unwrap().id;
        let background_owner = tree.node(background).unwrap().id;
        let button_owner = tree.node(button).unwrap().id;
        let icons = builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut retained = RetainedSceneTestHarness::new();
        let constraints = Constraints::tight(Size::new(width as f32, height as f32));
        retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        {
            let _update = UpdateAuthorityGuard::enter();
            tree.node_mut(scroll)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .scroll_to(0.0, 12.0);
        }
        tree.mark_paint_dirty(scroll);
        let first = retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        let allocation = tree.get_absolute_paint_rect(scroll).unwrap();
        let (canonical, clip, offset) = {
            let area = tree.node(scroll).unwrap().widget.as_any().downcast_ref::<ScrollArea>().unwrap();
            let layout = ScrollbarV::new().layout(
                RectF::new(0.0, 0.0, allocation.width, allocation.height),
                allocation.height,
                area.content_extent_height(),
                allocation.height,
                area.visual_scroll_y(),
            );
            (layout, area.clip_bounds().unwrap(), area.scroll_offset().unwrap())
        };
        assert_eq!(offset, (0.0, 12.0));
        assert_eq!(clip, RectF::new(0.0, 0.0, allocation.width, allocation.height));
        let background_arc = retained.local_fragment(background_owner).unwrap();
        let button_arc = retained.local_fragment(button_owner).unwrap();
        let before = render(&mut renderer, &compositor, surface, scene(without_content_band(&first.scene_root, scroll_owner), &theme));
        let after = render(&mut renderer, &compositor, surface, scene(first.scene_root.clone(), &theme));
        let crop = RectF::new(canonical.track.x + allocation.x - 4.0, allocation.y, canonical.track.width + 8.0, canonical.track.height);
        save_crop(&output, &format!("{palette}-former-order"), &before.pixels, width, crop);
        save_crop(&output, &format!("{palette}-corrected"), &after.pixels, width, crop);
        assert_eq!(before.geometry, after.geometry, "ordering changes no primitive or clip rectangle");
        assert_eq!(after.geometry.thumb, canonical.thumb.translate(allocation.x, allocation.y));
        assert_eq!(after.geometry.fill_clip, allocation);
        assert_eq!(after.geometry.fill.y, allocation.y - offset.1, "content translation is applied once");
        assert_eq!(after.geometry.overlay.y, tree.get_absolute_paint_rect(probe).unwrap().y + 4.0 - offset.1);
        assert!(before.thumb_order < before.fill_order, "the former unprefixed order reproduces the defect");
        assert!(after.fill_order < after.thumb_order && after.thumb_order < after.overlay_order);
        let members = after.fill_order.members();
        assert_eq!((members[0].scope, members[0].z_index, members[0].member_index), (scroll_owner, LAYER_CONTENT, 0));
        assert_eq!((members[1].scope, members[1].z_index), (scroll_owner, 900), "the explicit declaration remains nested");
        assert_eq!((members[2].z_index, members[2].member_index), (16, 0), "ordinary underlay order is unchanged");
        assert!(after.thumb_order.members().is_empty(), "owner chrome stays outside its content band");
        assert!(after.overlay_order.members().is_empty(), "original overlay classification ignores Main prefixes");

        let x = (after.geometry.thumb.x + 2.0) as u32;
        assert_ne!(renderer.gpu_resources().format, renderer.gpu_resources().format.remove_srgb_suffix());
        assert_eq!(after.thumb_color.a, 1.0, "the ordinary revealed thumb is opaque");
        let mut visible = 0;
        let mut changed = 0;
        for y in after.geometry.thumb.y.ceil() as u32..after.geometry.thumb.bottom().floor() as u32 {
            if (y as f32) >= after.geometry.overlay.y && (y as f32) < after.geometry.overlay.bottom() {
                continue;
            }
            let actual = pixel_at(&after.pixels, width, x, y);
            // The real ridge pairs are later chrome, not an interruption by content.
            let (_, color) = after
                .chrome_rects
                .iter()
                .rev()
                .find(|(rect, _)| x as f32 + 0.5 >= rect.x && (x as f32 + 0.5) < rect.right() && y as f32 + 0.5 >= rect.y && (y as f32 + 0.5) < rect.bottom())
                .expect("a real thumb or ridge primitive covers this pixel center");
            assert_eq!(color.a, 1.0);
            let expected = [encoded(color.r), encoded(color.g), encoded(color.b), 255];
            assert!(rgb_distance(actual, expected) <= 3, "{palette}: thumb interrupted at row{y}: actual={actual:?}, expected={expected:?}");
            changed += usize::from(rgb_distance(actual, pixel_at(&before.pixels, width, x, y)) > 12);
            visible += 1;
        }
        assert!(visible > 40);
        assert!(changed > 0, "the same opaque fill must visibly cover the former-order thumb");
        eprintln!("scroll_content_overlay_ {palette}: thumb_color={:?} chrome_rects={:?} changed_rows={changed}", after.thumb_color, after.chrome_rects);
        let overlay_point = after
            .geometry
            .overlay
            .intersection(&after.geometry.thumb)
            .expect("overlay must really cross the thumb")
            .center();
        assert_eq!(
            pixel_at(&after.pixels, width, overlay_point.x as u32, overlay_point.y as u32),
            pixel_at(&before.pixels, width, overlay_point.x as u32, overlay_point.y as u32)
        );

        // Exercise the canonical fresh traversal with the same completed geometry and appearance.
        tree.mark_paint_dirty(root);
        let (fresh_scene, hits) = {
            let _paint = PaintAuthorityGuard::enter();
            paint_tree_with_appearance(
                &tree,
                root,
                &theme,
                renderer.text_engine_mut(),
                &icons,
                0,
                TransitionLayer::default().timeline(),
                &HashMap::new(),
                1.0,
                None,
                &mut Vec::new(),
                None,
                &domains,
                WindowId::PRIMARY,
            )
            .unwrap()
        };
        let fresh = render(&mut renderer, &compositor, surface, fresh_scene);
        assert_eq!(fresh.geometry, after.geometry);
        assert_eq!(fresh.pixels, after.pixels, "fresh and retained GPU output must agree");
        let hit = hits.iter().find(|hit| hit.widget_id == scroll_owner).unwrap();
        assert_eq!(hit.abs_rect, canonical.hit_rect.translate(allocation.x, allocation.y));
        assert_eq!(hit.owner_abs_rect, allocation);
        let second = retained.frame_with_appearance(&mut tree, root, constraints, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
        assert!(Arc::ptr_eq(&background_arc, &retained.local_fragment(background_owner).unwrap()));
        assert!(Arc::ptr_eq(&button_arc, &retained.local_fragment(button_owner).unwrap()));
        let reused = render(&mut renderer, &compositor, surface, scene(second.scene_root, &theme));
        assert_eq!(reused.geometry, after.geometry);
        assert_eq!(reused.pixels, after.pixels, "recomposition reuses child output without re-keying");

        let point = tree.get_absolute_paint_rect(button).unwrap().center();
        let point = Point::new(point.x, point.y - offset.1);
        let mut router = EventRouter::new();
        let mut bindings = BindingRegistry::new();
        for event in [
            FusedInputEvent::PointerDown {
                window_id:   WindowId::PRIMARY,
                time:        Instant::now(),
                pos:         point,
                device:      PointerDevice::Mouse,
                button:      PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                pos:       point,
                device:    PointerDevice::Mouse,
                button:    PointerButton::Primary,
            },
        ] {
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
        assert_eq!(clicks.get(), 1, "real routed child activation remains exactly once");
        assert_eq!(tree.node(button).unwrap().id, button_owner);
        assert_eq!(tree.node(scroll).unwrap().id, scroll_owner);
        eprintln!(
            "scroll_content_overlay_ {palette}: allocation={allocation:?} track={:?} thumb={:?} hit={:?} clip={clip:?} offset={offset:?} visible_rows={visible} child_clicks={}",
            canonical.track.translate(allocation.x, allocation.y),
            after.geometry.thumb,
            hit.abs_rect,
            clicks.get()
        );
    }
}
