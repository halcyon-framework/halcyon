use super::*;
use crate::{
    model::{dropdown_menu::dropdown_menu_handle, menu_item::MenuItem},
    widgets::dropdown_menu::DropdownMenu,
};

#[test]
fn theme_menu_icon_triggers_render_and_route_ordinary_and_sdf_on_metal() {
    use crate::core::icon::IconId;
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/theme-outline-icons/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let key = |trial: &mut ReferenceETrial, code| {
        trial.router.route_input_event(
            &mut trial.tree,
            FusedInputEvent::KeyDown {
                window_id:    WindowId::PRIMARY,
                time:         Instant::now(),
                key_code:     code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation:  None,
                modifiers:    Modifiers::default(),
                repeat:       false,
            },
            Some(trial.root),
            trial.renderer.text_engine_mut(),
            None,
            trial.domains.primary_state_mut(),
            &mut trial.bindings,
        );
    };
    for dark in [false, true] {
        for scale in [1.0, 1.25, 2.0] {
            let bounds = RectF::new(0.0, 0.0, 240.0, 140.0);
            let theme = if dark { Theme::dark() } else { Theme::light() };
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(
                    Flex::row()
                        .with_spacing(12.0)
                        .with_padding(EdgeInsets::all(20.0))
                        .with_align_items(Alignment::Start),
                ),
                None,
                0,
            );
            tree.set_overflow(root, OverflowMode::Clip);
            let mut handles = Vec::new();
            let mut sinks = Vec::new();
            let mut menus = Vec::new();
            for sdf in [false, true] {
                let holder = tree.add_child(root, Box::new(Container::empty().with_width(30.0).with_height(30.0)), None, 0);
                let (handle, sink) = dropdown_menu_handle();
                let mut menu = DropdownMenu::new(handle.clone(), "Theme").with_icon_trigger(IconId::SUN, IconId::MOON);
                if sdf {
                    menu = menu.with_sdf_trigger();
                }
                menu.set_actions(vec![MenuItem::ActionRow {
                    id:       7,
                    label:    "Command".into(),
                    icon:     None,
                    shortcut: None,
                    disabled: false,
                    submenu:  None,
                }]);
                menus.push(tree.add_child(holder, Box::new(menu), None, 0));
                handles.push(handle);
                sinks.push(sink);
            }
            let holder = tree.add_child(root, Box::new(Container::empty().with_width(48.0).with_height(30.0)), None, 0);
            let (missing_handle, _) = dropdown_menu_handle();
            let missing = tree.add_child(holder, Box::new(DropdownMenu::new(missing_handle, "Theme").with_icon_trigger(IconId(999), IconId(999))), None, 0);
            let mut trial = ReferenceETrial::with_tree(tree, root, menus[1], bounds, theme, scale);
            assert_eq!(trial.renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
            let binding = trial.settle(false);
            let pixels = trial.pixels(&binding);
            let width = (bounds.width * scale) as usize;
            let mut ppm = format!("P6\n{width} {}\n255\n", (bounds.height * scale) as usize).into_bytes();
            for pixel in &pixels {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(output.join(format!("{}-{scale}x.ppm", if dark { "dark" } else { "light" })), ppm).unwrap();
            let sample = |x: f32, y: f32| pixels[(y * scale).floor() as usize * width + (x * scale).floor() as usize];
            let brightness = |p: [u8; 4]| (p[0] as i32 + p[1] as i32 + p[2] as i32) / 3;
            for &menu in &menus {
                let owner = trial.tree.node(menu).unwrap().id;
                let geometry = trial.tree.get_absolute_paint_rect(menu).unwrap();
                assert_eq!(geometry.size(), Size::new(30.0, 30.0));
                let fragment = trial.harness.local_fragment(owner).unwrap();
                let paths = leaves(&fragment)
                    .into_iter()
                    .filter_map(|n| if let SceneNode::Path(p) = n { Some(p) } else { None })
                    .collect::<Vec<_>>();
                assert_eq!(paths.len(), if dark { 3 } else { 4 }, "only the chosen monochrome outline layers, no caret");
                for path in paths {
                    let r = path.path.bounds();
                    assert!(r.x >= geometry.x && r.y >= geometry.y && r.right() <= geometry.right() && r.bottom() <= geometry.bottom());
                }
                let center = geometry.center();
                let face = brightness(sample(center.x + 10.0, center.y));
                let mut ink = 0;
                for y in ((center.y - 7.0) * scale).ceil() as usize..((center.y + 7.0) * scale).floor() as usize {
                    for x in ((center.x - 7.0) * scale).ceil() as usize..((center.x + 7.0) * scale).floor() as usize {
                        let value = brightness(pixels[y * width + x]);
                        ink += usize::from(if dark { value > face + 20 } else { value < face - 20 });
                    }
                }
                assert!(ink >= 8, "actual icon ink at DPR {scale}: {ink}");
                let contrast = |vx: f32, vy: f32| {
                    let x = center.x + (vx - 12.0) * 14.0 / 24.0;
                    let y = center.y + (vy - 12.0) * 14.0 / 24.0;
                    // Existing R004 filled paths project contour vertices with Center snapping.
                    // Locate coverage within one physical pixel of the authored feature rather
                    // than treating its unprojected centerline as an exact raster sample.
                    let mut contrast = 0;
                    for py in ((y * scale - 1.0).floor() as usize)..=((y * scale + 1.0).ceil() as usize) {
                        for px in ((x * scale - 1.0).floor() as usize)..=((x * scale + 1.0).ceil() as usize) {
                            if ((px as f32 + 0.5) - x * scale).hypot((py as f32 + 0.5) - y * scale) > 1.0 {
                                continue;
                            }
                            let backing = brightness(sample(center.x + 10.0, (py as f32 + 0.5) / scale));
                            contrast = contrast.max((brightness(pixels[py * width + px]) - backing).abs());
                        }
                    }
                    contrast
                };
                let open = |vx: f32, vy: f32| {
                    let y = center.y + (vy - 12.0) * 14.0 / 24.0;
                    (brightness(sample(center.x + (vx - 12.0) * 14.0 / 24.0, y)) - brightness(sample(center.x + 10.0, y))).abs() <= 3
                };
                if dark {
                    for (x, y) in [
                        (12.0, 3.0),
                        (3.0, 12.0),
                        (12.0, 21.0),
                        (21.0, 12.0),
                        (21.0 - 9.0_f32 / std::f32::consts::SQRT_2, 3.0 + 9.0_f32 / std::f32::consts::SQRT_2),
                    ] {
                        assert!(contrast(x, y) > 20, "actual curved crescent contour/join at ({x},{y}), scale {scale}");
                    }
                    assert!(open(9.0, 14.0), "the crescent body is an outline, not the former filled polygon");
                    assert!(open(18.0, 6.0), "the crescent opening remains empty");
                } else {
                    assert!(open(12.0, 12.0), "the sun center is unfilled");
                    for angle in [0.0_f32, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
                        let (sin, cos) = angle.to_radians().sin_cos();
                        for radius in [4.5, 8.75] {
                            let actual = contrast(12.0 + radius * cos, 12.0 + radius * sin);
                            assert!(
                                actual > 20,
                                "actual sun circle/ray at {angle} degrees, radius {radius}, scale {scale}, center {center:?}, contrast {actual}; {}",
                                output.display()
                            );
                        }
                    }
                }
            }
            let fallback = trial.harness.local_fragment(trial.tree.node(missing).unwrap().id).unwrap();
            assert!(leaves(&fallback).iter().any(|n| matches!(n, SceneNode::Text(t) if t.text == "Theme")));
            for (index, &menu) in menus.iter().enumerate() {
                let rect = trial.tree.get_absolute_paint_rect(menu).unwrap();
                trial.pointer_at(true, rect.center());
                trial.pointer_at(false, rect.center());
                trial.settle(false);
                assert!(handles[index].borrow().is_open());
                assert_eq!(trial.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
                key(&mut trial, KeyCode::Escape);
                trial.settle(false);
                assert!(!handles[index].borrow().is_open() && sinks[index].take().is_none());
                trial.pointer_at(true, rect.center());
                trial.pointer_at(false, rect.center());
                trial.settle(false);
                key(&mut trial, KeyCode::Down);
                key(&mut trial, KeyCode::Enter);
                trial.settle(false);
                assert_eq!(sinks[index].take(), Some(7));
                assert!(!handles[index].borrow().is_open() && sinks[index].take().is_none());
                assert_eq!(trial.tree.get_absolute_paint_rect(menu), Some(rect));
            }
            let owner = trial.tree.node(menus[1]).unwrap().id;
            let fragment = trial.harness.local_fragment(owner).unwrap();
            trial.frame();
            assert!(Arc::ptr_eq(&fragment, &trial.harness.local_fragment(owner).unwrap()), "settled icon trigger reuses its retained output");
            assert!(!trial.tree.any_widget_needs_update());
        }
    }
}

#[test]
fn dropdown_sdf_v3_real_custody_capture_and_pixels_light_dark_1x_2x() {
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/qualification/dropdown-metal");
    std::fs::create_dir_all(&artifact).unwrap();
    for (dark, scale) in [(false, 1.0), (false, 2.0), (true, 1.0), (true, 2.0)] {
        let bounds = RectF::new(0.0, 0.0, 240.0, 140.0);
        let theme = if dark { Theme::dark() } else { Theme::light() };
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_padding(EdgeInsets::all(20.0)).with_align_items(Alignment::Start)), None, 0);
        tree.set_overflow(root, OverflowMode::Clip);
        let holder = tree.add_child(root, Box::new(Container::empty().with_width(120.0).with_height(30.0)), None, 0);
        let (handle, sink) = dropdown_menu_handle();
        let mut menu = DropdownMenu::new(handle.clone(), "Actions").with_sdf_trigger();
        menu.set_actions(vec![MenuItem::ActionRow {
            id:       1,
            label:    "Commands".into(),
            icon:     None,
            shortcut: None,
            disabled: false,
            submenu:  Some(vec![MenuItem::ActionRow {
                id:       7,
                label:    "Command".into(),
                icon:     None,
                shortcut: None,
                disabled: false,
                submenu:  None,
            }]),
        }]);
        let menu = tree.add_child(holder, Box::new(menu), None, 0);
        let owner = tree.node(menu).unwrap().id;
        let peer = tree.add_child(root, Box::new(Label::new("Unchanged peer")), None, 0);
        let peer_owner = tree.node(peer).unwrap().id;
        let mut trial = ReferenceETrial::with_tree(tree, root, menu, bounds, theme, scale);
        assert_eq!(trial.renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        let binding = trial.settle(false);
        let request = trial.request();
        assert_eq!(request.profile, if dark { ButtonSdfRestingProfile::DarkV3 } else { ButtonSdfRestingProfile::LightV3 });
        assert!(!request.pressed, "open is not a fabricated press");
        let input = trial.image();
        let image = input.image.as_ref().expect("actual admitted Image, not fallback");
        assert_eq!(image.binding.identity(), binding.identity());
        assert!(trial.harness.cache.sdf_scene_custody.has_reference(&input.key, binding.identity()));
        assert!(
            leaves(&trial.harness.local_fragment(owner).unwrap())
                .iter()
                .any(|node| matches!(node, SceneNode::Image(image) if image.texture_source == ImageTextureSource::Admitted(binding.identity())))
        );
        let peer_fragment = trial.harness.local_fragment(peer_owner).unwrap();
        let geometry = trial.tree.get_absolute_paint_rect(menu).unwrap();
        assert_eq!(geometry, RectF::new(20.0, 20.0, 120.0, 30.0));
        let rest = trial.pixels(&binding);
        trial.pointer(true);
        trial.pointer(false);
        assert!(handle.borrow().is_open());
        assert_eq!(trial.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        let opened_binding = trial.settle(false);
        assert_eq!(binding.identity(), opened_binding.identity(), "open uses the same real resting V3 material");
        assert_eq!(trial.request(), request);
        trial.hover_at(Point::new(30.0, 62.0));
        trial.settle(false);
        assert_eq!(handle.borrow().surface().level_count(), 2, "real nested surface, one root session");
        let open = trial.pixels(&opened_binding);
        assert_ne!(rest, open, "truthful open accent and actual popup alter real pixels");
        assert_eq!(trial.tree.get_absolute_paint_rect(menu), Some(geometry));
        assert!(Arc::ptr_eq(&peer_fragment, &trial.harness.local_fragment(peer_owner).unwrap()));
        assert!(trial.router.handle_engine_action(
            &mut trial.tree,
            crate::runtime::actions::ActionId::RELEASE_CAPTURE,
            Some(root),
            trial.domains.primary_state_mut(),
            trial.renderer.text_engine_mut(),
            None
        ));
        trial.settle(false);
        assert!(!handle.borrow().is_open());
        assert_eq!(sink.get(), None);
        for (state, pixels) in [("rest", rest), ("open", open)] {
            use std::io::Write;
            let mut file = std::fs::File::create(artifact.join(format!("{}-{}x-{state}.ppm", if dark { "dark" } else { "light" }, scale as u32))).unwrap();
            write!(file, "P6\n{} {}\n255\n", (bounds.width * scale) as u32, (bounds.height * scale) as u32).unwrap();
            for pixel in pixels {
                file.write_all(&pixel[..3]).unwrap();
            }
        }
        trial.tree.remove_node(menu);
        trial.frame();
        assert!(!trial.harness.cache.sdf_scene_custody.references().iter().any(|(key, _)| key.owner() == owner));
        println!("DropdownMenu {:?} DPR {scale}: real ready Image, exact custody/owner, Capture, unchanged resting revision and retirement", request.profile);
    }
}
