use super::*;
use crate::{
    core::layout::{Alignment, Axis, EdgeInsets},
    widgets::{Toolbar, ToolbarAppearance, ToolbarGroup, ToolbarGroupBoundary, ToolbarOverflow, button::Button, text_field::TextField},
};

#[test]
fn desktop_chrome_ordinary_action_toolbar_real_metal() {
    use crate::{
        core::{
            appearance::{ProductAppearanceOwner, ProductSelectionFact},
            event::InteractionDomains,
        },
        model::tab_bar::tab_bar_sink,
        platform::font_manager::FontWeight,
        widgets::{
            button::{ButtonTone, ToolbarButtonTone},
            tab_bar::{TabBar, TabId},
        },
    };

    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/evidence/desktop-chrome-metal");
    std::fs::create_dir_all(&output).unwrap();
    let (width, height) = (600_u32, 96_u32);
    for scale in [1.0, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("native Metal target");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let toolbar = Toolbar::new().mount(&mut tree, root);
        let group = tree.add_child(toolbar.content, Box::new(ToolbarGroup::new()), None, 0);
        let mut selected = Button::with_text("Checked");
        selected.set_toolbar_chrome(
            ToolbarButtonTone::Neutral,
            Some(ProductSelectionFact {
                owner:    ProductAppearanceOwner(23),
                selected: true,
            }),
        );
        let actions = [
            Button::with_text("Save").with_tone(ButtonTone::Primary),
            Button::with_text("Remove").with_tone(ButtonTone::Destructive),
            Button::with_text("Confirm").with_tone(ButtonTone::Danger),
            Button::with_text("Ordinary"),
            Button::with_text("Disabled").with_enabled(false).with_tone(ButtonTone::Danger),
            selected,
            Button::with_text("Focus"),
        ]
        .map(|button| tree.add_child(group, Box::new(button), None, 0));
        let focus_owner = tree.widget_id_for_node(actions[6]).unwrap();
        let focus_handle = tree.widget_handle::<Button>(actions[6]).unwrap();
        let mut tabs = TabBar::new(tab_bar_sink());
        tabs.set_tabs(&[(TabId(1), "Details", true), (TabId(2), "History", true)]);
        tabs.set_active_tab(Some(TabId(1)));
        let tab = tree.add_child(root, Box::new(tabs), None, 0);
        let tab_handle = tree.widget_handle::<TabBar>(tab).unwrap();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut harness = RetainedSceneTestHarness::new_at_scale(scale);
        let icons = builtin_registry();
        let bounds = Constraints::tight(Size::new(width as f32, height as f32));

        for dark in [true, false] {
            let theme = if dark { Theme::dark() } else { Theme::light() };
            tree.mark_subtree_dirty(root);
            let initial = harness.frame_with_appearance(&mut tree, root, bounds, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY);
            let frame = if dark {
                router.request_focus_for_widget(&mut tree, focus_owner, domains.primary_state_mut());
                harness.frame_with_appearance(&mut tree, root, bounds, &theme, renderer.text_engine_mut(), &icons, &domains, WindowId::PRIMARY)
            } else {
                initial
            };
            if dark {
                let mut weights = [None; 2];
                visit_scene_nodes(&frame.scene_root, &mut |node| {
                    if let SceneNode::Text(label) = node {
                        let index = match label.text.as_str() {
                            "Save" => 0,
                            "Ordinary" => 1,
                            _ => return,
                        };
                        weights[index] = label.binding.as_ref().map(|binding| binding.face().weight());
                    }
                });
                assert_eq!(weights, [Some(FontWeight::SemiBold), Some(FontWeight::Medium)]);
            }
            let mut scene = SceneGraph::new();
            scene.clear_color = theme.colors.surfaces.base0.into();
            scene.root = frame.scene_root;
            let pixels = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
            let w = (width as f32 * scale) as usize;
            let h = (height as f32 * scale) as usize;
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            for rgba in pixels.chunks_exact(4) {
                ppm.extend_from_slice(&rgba[..3]);
            }
            let name = if dark { "dark" } else { "light" };
            std::fs::write(output.join(format!("action-toolbar-{name}-{scale}x.ppm")), ppm).unwrap();

            let sample = |x: f32, y: f32| -> [u8; 3] {
                let offset = ((y * scale).floor() as usize * w + (x * scale).floor() as usize) * 4;
                pixels[offset..offset + 3].try_into().unwrap()
            };
            let bar = tree.get_absolute_paint_rect(toolbar.toolbar).unwrap();
            let strip = tree.get_absolute_paint_rect(tab).unwrap();
            let (active, inactive) = tree
                .read_widget(&tab_handle, |bar| (bar.primary_rect(TabId(1)).unwrap(), bar.primary_rect(TabId(2)).unwrap()))
                .unwrap();
            let rects = actions.map(|node| tree.get_absolute_paint_rect(node).unwrap());
            assert_eq!(tree.resolve_widget(&focus_handle), Ok(actions[6]));
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(focus_owner));
            if dark {
                let close = |color: [u8; 3], expected: [u8; 3]| {
                    assert!(color.into_iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 3), "{scale}x: {color:?} vs {expected:?}");
                };
                assert_eq!(bar.height, 36.0);
                assert_eq!(strip.height, 28.0);
                assert_eq!(rects[0].x - bar.x, 8.0);
                assert_eq!(rects[0].y - bar.y, 5.0);
                assert!(rects.iter().all(|rect| rect.height == 26.0 && rect.right() <= bar.right()));
                close(sample(bar.right() - 3.0, bar.center().y), [0x22, 0x23, 0x25]);
                for (rect, fill) in rects.into_iter().zip([
                    [0xb9, 0xbe, 0xc2],
                    [0x4a, 0x26, 0x24],
                    [0xc8, 0x37, 0x2f],
                    [0x3b, 0x3d, 0x40],
                    [0x2d, 0x2f, 0x31],
                    [0x4a, 0x50, 0x56],
                    [0x3b, 0x3d, 0x40],
                ]) {
                    close(sample(rect.x + 5.0, rect.center().y), fill);
                }
                close(sample(rects[6].x + 1.5, rects[6].center().y), [0x86, 0xc1, 0xdc]);
                // The horizontal face begins one logical pixel below the strip's origin.
                for y in [strip.y + 1.25, strip.y + 2.75] {
                    close(sample(strip.x + active.center().x, y), [0xd5, 0xd8, 0xda]);
                    assert_ne!(sample(strip.x + active.center().x, y), sample(strip.x + inactive.center().x, y));
                }
            } else {
                assert_ne!(sample(rects[0].x + 5.0, rects[0].center().y), sample(rects[3].x + 5.0, rects[3].center().y));
            }
        }
    }
}

#[test]
fn toolbar_real_metal_material_clip_and_retained_children_follow_the_actual_viewport() {
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/evidence/toolbar");
    std::fs::create_dir_all(&output).unwrap();
    for scale in [1.0_f32, 1.25, 2.0] {
        let (width, height) = (180_u32, 160_u32);
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("ordinary Metal target");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
        let toolbar = Toolbar::new().with_overflow(ToolbarOverflow::Wrap).mount(&mut tree, root);
        let group = tree.add_child(toolbar.content, Box::new(ToolbarGroup::new()), None, 0);
        let button = tree.add_child(group, Box::new(Button::with_text("Run")), None, 0);
        let field = tree.add_child(group, Box::new(TextField::new().with_text("Retained value")), None, 0);
        tree.set_flex(field, FlexParams::fixed(140.0));
        let next = tree.add_child(toolbar.content, Box::new(ToolbarGroup::new().with_boundary(ToolbarGroupBoundary::Divider)), None, 0);
        tree.add_child(next, Box::new(Button::with_text("Next operation")), None, 0);
        let transparent = Toolbar::new()
            .with_padding(EdgeInsets::all(8.0))
            .with_appearance(ToolbarAppearance::Transparent)
            .with_attached_edge(None)
            .mount(&mut tree, root);
        tree.add_child(transparent.content, Box::new(Button::with_text("Transparent")), None, 0);
        let mount = tree.concrete_mount(tree.widget_id_for_node(field).unwrap()).unwrap();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        for variant in 0..3 {
            let mut theme = if variant == 1 { Theme::dark() } else { Theme::light() };
            if variant == 2 {
                theme.colors.surfaces.chrome = crate::core::paint::Color::from_hex(0x536779);
            }
            // The App's theme-change owner invalidates the existing tree;
            // the scene harness deliberately does not own application policy.
            tree.mark_subtree_dirty(root);
            let frame = frames.frame(&mut tree, root, Constraints::tight(Size::new(width as f32, height as f32)), &theme, &mut text, &builtin_registry());
            assert!(
                frame.scene_built && !frame.needs_next_frame,
                "variant={variant} scale={scale} built={} next={}",
                frame.scene_built,
                frame.needs_next_frame
            );
            assert_eq!(tree.concrete_mount(tree.widget_id_for_node(field).unwrap()), Some(mount.clone()));
            assert_eq!(tree.node(field).unwrap().widget.as_any().downcast_ref::<TextField>().unwrap().text(), "Retained value");
            let viewport = tree.get_absolute_paint_rect(toolbar.scroll).unwrap();
            let clip = tree.node(toolbar.scroll).unwrap().widget.clip_bounds().unwrap();
            assert!(
                (viewport.height - clip.height - theme.scrollbar_geom.thickness - theme.scrollbar_geom.hit_expansion).abs() < 0.01,
                "the actual scrollbar's complete interaction coverage is outside the child clip"
            );
            let first = tree.get_absolute_paint_rect(group).unwrap();
            assert!(first.width > viewport.width, "the real oversized group keeps its natural allocation");
            let second = tree.get_absolute_paint_rect(next).unwrap();
            assert!(second.y > first.y, "a whole group wraps without reconstructing the editor");
            let pos = tree.get_absolute_paint_rect(button).unwrap().center();
            assert_eq!(tree.hit_test(pos.x, pos.y).unwrap().widget_id, tree.widget_id_for_node(button).unwrap());
            assert!(viewport.contains(Point::new(first.x, first.y)));
            let plate = tree.get_absolute_paint_rect(toolbar.toolbar).unwrap();
            let clear = tree.get_absolute_paint_rect(transparent.toolbar).unwrap();
            let mut scene = SceneGraph::new();
            scene.clear_color = theme.colors.surfaces.base0.into();
            scene.root = frame.scene_root;
            let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
            let physical_width = (width as f32 * scale) as usize;
            let sample = |x: f32, y: f32| {
                let offset = (((y * scale).floor() as usize) * physical_width + (x * scale).floor() as usize) * 4;
                <[u8; 4]>::try_from(&rgba[offset..offset + 4]).unwrap()
            };
            let upper = sample(plate.right() - 3.0, plate.y + 2.0);
            let lower = sample(plate.right() - 3.0, plate.bottom() - 3.0);
            if variant == 0 {
                assert!(upper[0] > lower[0] + 8, "the actual Light band has cross-axis relief");
            } else {
                assert_eq!(upper, lower, "Dark and explicit chrome use their actual flat role");
            }
            let empty = sample(clear.right() - 3.0, clear.center().y);
            assert_eq!(empty, sample(clear.right() - 3.0, height as f32 - 2.0), "transparent composition leaves the parent visible");
            let mut ppm = format!("P6\n{} {}\n255\n", physical_width, (height as f32 * scale) as usize).into_bytes();
            for pixel in rgba.chunks_exact(4) {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(output.join(format!("toolbar-{variant}-{scale}x.ppm")), ppm).unwrap();
            let quiet = frames.frame(&mut tree, root, Constraints::tight(Size::new(width as f32, height as f32)), &theme, &mut text, &builtin_registry());
            assert!(!quiet.scene_built && !quiet.visual_changed && !quiet.needs_next_frame);
        }
        // The fit viewport must also contain the actual GPU output when the
        // overflow is smaller than one logical pixel or no rail can fit.
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let axes = |main, cross| if axis == Axis::Horizontal { Size::new(main, cross) } else { Size::new(cross, main) };
            let main = |size: Size| if axis == Axis::Horizontal { size.width } else { size.height };
            let cross = |size: Size| if axis == Axis::Horizontal { size.height } else { size.width };
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column()), None, 0);
            let bar = Toolbar::new()
                .with_axis(axis)
                .with_padding(EdgeInsets::zero())
                .with_appearance(ToolbarAppearance::Transparent)
                .with_attached_edge(None)
                .mount(&mut tree, root);
            let button = tree.add_child(bar.content, Box::new(Button::with_text("Target")), None, 0);
            let theme = Theme::light();
            let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
            let mut published = frames
                .frame(&mut tree, root, Constraints::tight(Size::new(width as f32, height as f32)), &theme, &mut text, &builtin_registry())
                .scene_root;
            let natural = tree.get_rect(button).unwrap().size();
            let coverage = theme.scrollbar_geom.thickness + theme.scrollbar_geom.hit_expansion;
            let tiny = theme.scrollbar_geom.thickness * 0.5;
            for allocation in [
                natural,
                axes(main(natural) - 0.25, cross(natural) + coverage),
                axes(main(natural) + coverage, cross(natural) - 0.25),
                axes(main(natural) + 0.25, cross(natural) - 0.25),
                Size::new(tiny, tiny),
                Size::zero(),
                natural,
            ] {
                let frame = frames.frame(&mut tree, bar.toolbar, Constraints::tight(allocation), &theme, &mut text, &builtin_registry());
                assert!(
                    !frame.needs_next_frame,
                    "axis={axis:?}, allocation={allocation:?}, scale={scale}, built={}, next={}",
                    frame.scene_built, frame.needs_next_frame
                );
                if frame.scene_built {
                    published = frame.scene_root;
                }
                let rect = tree.get_rect(bar.scroll).unwrap();
                assert_eq!(rect.size(), allocation);
                let mut scene = SceneGraph::new();
                scene.clear_color = theme.colors.surfaces.base0.into();
                scene.root = published.clone();
                let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
                let physical_width = (width as f32 * scale) as usize;
                let physical_height = (height as f32 * scale) as usize;
                let clear = &rgba[rgba.len() - 4..];
                let right = (allocation.width * scale).ceil() as usize;
                let bottom = (allocation.height * scale).ceil() as usize;
                let degenerate = allocation.width <= tiny && allocation.height <= tiny;
                for y in 0..physical_height {
                    for x in 0..physical_width {
                        if degenerate || x >= right || y >= bottom {
                            let offset = (y * physical_width + x) * 4;
                            if &rgba[offset..offset + 4] != clear {
                                let mut ppm = format!("P6\n{physical_width} {physical_height}\n255\n").into_bytes();
                                for pixel in rgba.chunks_exact(4) {
                                    ppm.extend_from_slice(&pixel[..3]);
                                }
                                std::fs::write(output.join("toolbar-geometry-failure.ppm"), ppm).unwrap();
                            }
                            assert_eq!(
                                &rgba[offset..offset + 4],
                                clear,
                                "toolbar ink escapes allocation={allocation:?}, axis={axis:?}, scale={scale}, pixel=({x},{y})"
                            );
                        }
                    }
                }
            }
        }
    }
}
