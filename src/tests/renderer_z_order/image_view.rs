use super::*;
use crate::{
    core::{
        composition::{build, button, flex, mount, scroll_area, widget},
        layout::{Alignment, EdgeInsets},
    },
    renderer::image_binding::ImageBindingFailure,
    widgets::{
        container::Container,
        image_view::{ImageAlign, ImageContent, ImageFit, ImageView},
        label::Label,
    },
};

fn pixels(tall: bool) -> Vec<u8> {
    let (w, h) = if tall { (6, 12) } else { (12, 6) };
    let mut result = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let (x, y) = if tall { (y, x) } else { (x, y) };
            result.extend_from_slice(if y >= 4 {
                &[255, 255, 0, 255]
            } else if x < 3 {
                &[255, 0, 0, 255]
            } else if x >= 9 {
                &[0, 0, 255, 255]
            } else {
                &[0, 255, 0, 255]
            });
        }
    }
    result
}
fn frame(
    tree: &mut WidgetTree,
    root: crate::core::widget_tree::NodeId,
    h: &mut RetainedSceneTestHarness,
    renderer: &mut WgpuRenderer,
    w: f32,
    height: f32,
) -> crate::core::app::RetainedSceneTestFrame {
    h.frame(tree, root, Constraints::tight(Size::new(w, height)), &Theme::light(), renderer.text_engine_mut(), &builtin_registry())
}
fn image_nodes(nodes: &[SceneNode], out: &mut Vec<crate::core::scene::ImageNode>) {
    for node in nodes {
        match node {
            SceneNode::Image(image) => out.push(image.clone()),
            SceneNode::RetainedFragment(n) => image_nodes(&n.children, out),
            SceneNode::Clip(n) => image_nodes(&n.children, out),
            SceneNode::Scroll(n) => image_nodes(&n.children, out),
            SceneNode::Layer(n) => image_nodes(&n.children, out),
            _ => {}
        }
    }
}
fn render(renderer: &mut WgpuRenderer, compositor: &Compositor, surface: SurfaceId, scale: f32, frame: &crate::core::app::RetainedSceneTestFrame) -> Vec<u8> {
    let mut scene = SceneBuilder::new();
    scene.push_retained_fragment(frame.scene_root.clone().into());
    let plan = DrawPlanBuilder::new()
        .build_multi(&HashMap::from([(surface, scene.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
        .unwrap();
    let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("real mounted ImageView");
    read_compiled_surface(renderer, &compiled, surface).expect("actual ImageView GPU submission/readback")
}
fn sample(bytes: &[u8], width: u32, scale: f32, x: f32, y: f32) -> [u8; 4] {
    pixel_at(bytes, (width as f32 * scale) as u32, (x * scale) as u32, (y * scale) as u32)
}

#[test]
fn image_view_actual_container_crop_alignment_scroll_and_parent_hit_gpu_1x_2x() {
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(360, 600, scale).expect("actual ImageView GPU adapter required");
        renderer.register_image_rgba8_srgb(416_001, 12, 6, &pixels(false));
        renderer.register_image_rgba8_srgb(416_002, 6, 12, &pixels(true));
        let wide = ImageContent::new(renderer.admit_image(416_001).unwrap(), Size::new(12.0, 6.0)).unwrap();
        let tall = ImageContent::new(renderer.admit_image(416_002).unwrap(), Size::new(6.0, 12.0)).unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Container::empty()
                    .with_width(360.0)
                    .with_height(600.0)
                    .with_background(crate::core::paint::Color::from_srgb(0.2, 0.2, 0.2, 1.0)),
            ),
            None,
            0,
        );
        let calls = Rc::new(Cell::new(0));
        let (views, content, scroll_image, button_image) = mount(
            &mut tree,
            root,
            flex(
                Flex::column()
                    .with_padding(EdgeInsets::all(10.0))
                    .with_spacing(10.0)
                    .with_align_items(Alignment::Stretch),
                build(|scope| {
                    let mut views = Vec::new();
                    for (image, fit, horizontal) in [
                        (&wide, ImageFit::Contain, false),
                        (&wide, ImageFit::Cover, true),
                        (&tall, ImageFit::Contain, true),
                        (&tall, ImageFit::Cover, false),
                    ] {
                        let row = scope.mount(
                            flex(
                                Flex::row().with_spacing(10.0).with_align_items(Alignment::Stretch),
                                build(|scope| {
                                    let mut row = Vec::new();
                                    for align in [ImageAlign::Start, ImageAlign::Center, ImageAlign::End] {
                                        row.push(
                                            scope.mount(
                                                widget(ImageView::new().with_content(image.clone()).with_fit(fit).with_alignment(
                                                    if horizontal { align } else { ImageAlign::Center },
                                                    if horizontal { ImageAlign::Center } else { align },
                                                ))
                                                .with_flex(FlexParams::fixed(100.0))
                                                .capture(),
                                            )?,
                                        );
                                    }
                                    Ok(row)
                                }),
                            )
                            .with_flex(FlexParams::fixed(100.0)),
                        )?;
                        views.extend(row);
                    }
                    let (content, (scroll_image,)) = scope.mount(
                        scroll_area(
                            flex(
                                Flex::column().with_align_items(Alignment::Stretch),
                                (widget(ImageView::new().with_content(wide.clone()).with_fit(ImageFit::Cover))
                                    .with_flex(FlexParams::fixed(180.0))
                                    .capture(),),
                            )
                            .capture(),
                        )
                        .with_flex(FlexParams::fixed(80.0)),
                    )?;
                    let calls = calls.clone();
                    let button_image = scope.mount(
                        button(widget(ImageView::new().with_content(wide.clone())).capture())
                            .on_click(move || calls.set(calls.get() + 1))
                            .with_flex(FlexParams::fixed(40.0)),
                    )?;
                    Ok((views, content, scroll_image, button_image))
                }),
            ),
        )
        .unwrap();
        let mut h = RetainedSceneTestHarness::new_at_scale(scale);
        let first = frame(&mut tree, root, &mut h, &mut renderer, 360.0, 600.0);
        let bytes = render(&mut renderer, &compositor, surface, scale, &first);
        let rects: Vec<_> = views
            .iter()
            .map(|view| tree.get_absolute_paint_rect(tree.resolve_widget(view).unwrap()).unwrap())
            .collect();
        assert!(rects.iter().all(|r| r.width == 100.0 && r.height == 100.0));
        let color = |i: usize, x, y| sample(&bytes, 360, scale, rects[i].x + x, rects[i].y + y);
        let gray = [51, 51, 51, 255];
        for (i, offset) in [(0, 0.0), (1, 25.0), (2, 50.0)] {
            assert_eq!(color(i, 10.0, offset + 10.0), [255, 0, 0, 255], "image child paints above the actual opaque Container");
            assert_eq!(color(i, 10.0, if offset == 0.0 { 90.0 } else { 10.0 }), gray, "ordinary letterbox retains the Container fill");
        }
        assert_eq!(color(3, 20.0, 20.0), [255, 0, 0, 255]);
        assert_eq!(color(4, 20.0, 20.0), [0, 255, 0, 255]);
        assert_eq!(color(5, 80.0, 20.0), [0, 0, 255, 255]);
        for i in 3..6 {
            assert_eq!(color(i, 50.0, 85.0), [255, 255, 0, 255]);
        }
        for (i, offset) in [(6, 0.0), (7, 25.0), (8, 50.0)] {
            assert_eq!(color(i, offset + 10.0, 10.0), [255, 0, 0, 255]);
            assert_eq!(color(i, if offset == 0.0 { 90.0 } else { 10.0 }, 10.0), gray);
        }
        assert_eq!(color(9, 20.0, 20.0), [255, 0, 0, 255]);
        assert_eq!(color(10, 20.0, 20.0), [0, 255, 0, 255]);
        assert_eq!(color(11, 20.0, 80.0), [0, 0, 255, 255]);
        for i in 9..12 {
            assert_eq!(color(i, 85.0, 50.0), [255, 255, 0, 255]);
        }
        assert_eq!(sample(&bytes, 360, scale, 355.0, 5.0), gray);
        let scroll = tree.parent(tree.resolve_widget(&content).unwrap()).unwrap();
        let scroll_handle = tree.widget_handle::<ScrollArea>(scroll).unwrap();
        let viewport = tree.get_absolute_paint_rect(scroll).unwrap();
        assert_eq!(sample(&bytes, 360, scale, viewport.x + 20.0, viewport.y + 70.0), [255, 0, 0, 255]);
        assert_eq!(sample(&bytes, 360, scale, viewport.x + 20.0, viewport.bottom() + 5.0), gray, "ordinary ScrollArea clip excludes the image overflow");
        tree.update_widget(&scroll_handle, |area, effects| {
            area.scroll_to(0.0, 60.0);
            effects.invalidate_layout();
        })
        .unwrap();
        let scrolled = frame(&mut tree, root, &mut h, &mut renderer, 360.0, 600.0);
        let bytes = render(&mut renderer, &compositor, surface, scale, &scrolled);
        assert_eq!(sample(&bytes, 360, scale, viewport.x + 20.0, viewport.y + 70.0), [255, 255, 0, 255]);
        assert!(tree.resolve_widget(&scroll_image).is_ok());
        let child = tree.resolve_widget(&button_image).unwrap();
        let parent = tree.parent(child).unwrap();
        let r = tree.get_absolute_paint_rect(child).unwrap();
        let p = Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
        assert_eq!(tree.hit_test(p.x, p.y).unwrap().widget_id, tree.node(parent).unwrap().id, "the image has no input target; its real Button parent does");
        let mut fusion = crate::core::input_fusion::InputFusion::new();
        let mut router = EventRouter::new();
        let mut state = InteractionDomainState::new();
        let mut bindings = BindingRegistry::new();
        for button_state in [crate::core::event::RawButtonState::Pressed, crate::core::event::RawButtonState::Released] {
            let mut input = Vec::new();
            fusion.process_raw_with_gesture_sessions(
                crate::core::event::RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                    state:     button_state,
                    position:  p,
                },
                crate::core::event::InteractionDomainId::PRIMARY,
                &mut state.gesture_registry,
                &tree,
                None,
                &mut input,
            );
            for input in input {
                router.route_session_input_event(&mut tree, input, Some(root), renderer.text_engine_mut(), None, &mut state, &mut bindings);
            }
        }
        assert_eq!(calls.get(), 1);
        println!("ImageView geometry DPR {scale}: {:?}, {} actual readback bytes", renderer.gpu_resources().adapter.get_info(), bytes.len());
    }
}

#[test]
fn image_view_retained_checked_effects_and_exact_resource_lifetime() {
    let (mut renderer, compositor, surface) = setup_with_size_and_scale(240, 100, 1.0).expect("actual ImageView resource GPU adapter required");
    renderer.register_image_rgba8_srgb(416_010, 1, 1, &[255, 0, 0, 255]);
    renderer.register_image_rgba8_srgb(416_011, 1, 1, &[0, 255, 0, 255]);
    let a = renderer.admit_image(416_010).unwrap();
    let b = renderer.admit_image(416_011).unwrap();
    for size in [Size::zero(), Size::new(-1.0, 2.0), Size::new(f32::NAN, 1.0), Size::new(1.0, f32::INFINITY)] {
        assert!(ImageContent::new(a.clone(), size).is_err());
    }
    let a_content = ImageContent::new(a.clone(), Size::new(80.0, 40.0)).unwrap();
    let b_content = ImageContent::new(b.clone(), Size::new(80.0, 40.0)).unwrap();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::row().with_align_items(Alignment::Start)), None, 0);
    let (view, peer, label) = mount(
        &mut tree,
        root,
        flex(
            Flex::row().with_align_items(Alignment::Start),
            (
                widget(ImageView::new().with_content(a_content.clone())).capture(),
                widget(ImageView::new().with_content(b_content)).capture(),
                widget(Label::new("Peer")).capture(),
            ),
        ),
    )
    .unwrap();
    let node = tree.resolve_widget(&view).unwrap();
    let peer_node = tree.resolve_widget(&peer).unwrap();
    let owner = tree.node(node).unwrap().id;
    let label_owner = tree.node(tree.resolve_widget(&label).unwrap()).unwrap().id;
    let peer_owner = tree.node(peer_node).unwrap().id;
    let mut h = RetainedSceneTestHarness::new();
    let first = frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    let before_rect = tree.get_absolute_paint_rect(node).unwrap();
    let peer_arc = h.local_fragment(peer_owner).unwrap();
    let label_arc = h.local_fragment(label_owner).unwrap();
    let initial = render(&mut renderer, &compositor, surface, 1.0, &first);
    assert_eq!(sample(&initial, 240, 1.0, 20.0, 20.0), [255, 0, 0, 255]);
    assert_eq!(tree.set_image_view_content(&view, Some(a_content.clone())), Ok(false));
    assert!(!tree.node(node).unwrap().dirty_layout && !tree.node(node).unwrap().dirty_paint);
    let quiet = frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    assert!(!quiet.scene_built && !quiet.visual_changed && !quiet.needs_next_frame);

    renderer.register_image_rgba8_srgb(416_010, 1, 1, &[0, 0, 255, 255]);
    assert_eq!(a.availability(), Err(ImageBindingFailure::Replaced));
    assert!(ImageContent::new(a.clone(), Size::new(80.0, 40.0)).is_ok(), "valid layout facts do not revive or require current renderer admission");
    {
        let _layout = crate::core::rect_authority::LayoutAuthorityGuard::enter();
        assert_eq!(tree.set_image_view_content(&view, Some(a_content.clone())), Err(crate::core::widget_tree::WidgetAccessError::WrongPhase));
    }
    let replaced = frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    assert!(replaced.scene_built);
    let mut images = Vec::new();
    image_nodes(&replaced.scene_root, &mut images);
    assert_eq!(images.len(), 1, "old ImageView cannot redirect itself to the replacement generation");
    assert_eq!(images[0].texture_source, crate::core::scene::ImageTextureSource::Admitted(b.identity()));
    assert_eq!(tree.get_absolute_paint_rect(node), Some(before_rect));
    assert!(Arc::ptr_eq(&peer_arc, &h.local_fragment(peer_owner).unwrap()));
    assert!(Arc::ptr_eq(&label_arc, &h.local_fragment(label_owner).unwrap()));
    let missing = render(&mut renderer, &compositor, surface, 1.0, &replaced);
    assert_ne!(sample(&missing, 240, 1.0, 20.0, 20.0), [0, 0, 255, 255]);
    assert_eq!(tree.set_image_view_content(&view, Some(a_content)), Ok(false), "equal revoked value is still an admitted no-op projection");

    let fresh = renderer.admit_image(416_010).unwrap();
    assert_ne!(fresh.identity(), a.identity());
    let content = ImageContent::new(fresh.clone(), Size::new(80.0, 40.0)).unwrap();
    assert_eq!(tree.set_image_view_content(&view, Some(content.clone())), Ok(true));
    assert!(!tree.node(node).unwrap().dirty_layout && tree.node(node).unwrap().dirty_paint);
    assert!(!tree.node(root).unwrap().dirty_layout && !tree.node(peer_node).unwrap().dirty_paint);
    let current = frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    let current_pixels = render(&mut renderer, &compositor, surface, 1.0, &current);
    assert_eq!(sample(&current_pixels, 240, 1.0, 20.0, 20.0), [0, 0, 255, 255]);
    assert_eq!(tree.widget_handle::<ImageView>(node).unwrap(), view);
    assert!(Arc::ptr_eq(&peer_arc, &h.local_fragment(peer_owner).unwrap()));
    assert_eq!(tree.set_image_view_content(&view, Some(ImageContent::new(fresh.clone(), Size::new(60.0, 30.0)).unwrap())), Ok(true));
    assert!(tree.node(node).unwrap().dirty_layout && tree.node(node).unwrap().dirty_paint);
    frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    assert_eq!(tree.set_image_view_content(&view, None), Ok(true));
    assert!(tree.node(node).unwrap().dirty_layout);
    frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    assert_eq!(tree.get_cached_size(node), Some(Size::zero()));
    assert_eq!(tree.set_image_view_content(&view, Some(content)), Ok(true));
    frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    renderer.unregister_image(416_010);
    assert_eq!(fresh.availability(), Err(ImageBindingFailure::Unregistered));
    let removed = frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    assert!(removed.scene_built);
    let mut images = Vec::new();
    image_nodes(&removed.scene_root, &mut images);
    assert_eq!(images.len(), 1);
    assert_eq!(tree.widget_id_for_node(node), Some(owner));
    let device = renderer.device();
    device.destroy();
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    assert_eq!(b.availability(), Err(ImageBindingFailure::DeviceLost));
    let lost = frame(&mut tree, root, &mut h, &mut renderer, 240.0, 100.0);
    let mut images = Vec::new();
    image_nodes(&lost.scene_root, &mut images);
    assert!(images.is_empty());
    assert!(tree.resolve_widget(&peer).is_ok() && tree.resolve_widget(&view).is_ok());
    assert!(!tree.node(node).unwrap().dirty_layout && !tree.node(peer_node).unwrap().dirty_layout);
    println!("ImageView resource replacement/removal/device-loss used actual renderer owners; mount {:?} retained", owner);
}
