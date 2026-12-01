use super::*;
use crate::core::layout::{Alignment, Axis, EdgeInsets};
use crate::widgets::{
    Toolbar, ToolbarAppearance, ToolbarGroup, ToolbarGroupBoundary, ToolbarOverflow,
    button::Button, text_field::TextField,
};

#[test]
fn toolbar_real_metal_material_clip_and_retained_children_follow_the_actual_viewport() {
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/evidence/toolbar");
    std::fs::create_dir_all(&output).unwrap();
    for scale in [1.0_f32, 1.25, 2.0] {
        let (width, height) = (180_u32, 160_u32);
        let (mut renderer, compositor, surface) =
            setup_with_size_and_scale(width, height, scale).expect("ordinary Metal target");
        assert_eq!(
            renderer.headless_adapter_for_test().backend,
            wgpu::Backend::Metal
        );
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Flex::column().with_align_items(Alignment::Stretch)),
            None,
            0,
        );
        let toolbar = Toolbar::new()
            .with_overflow(ToolbarOverflow::Wrap)
            .mount(&mut tree, root);
        let group = tree.add_child(toolbar.content, Box::new(ToolbarGroup::new()), None, 0);
        let button = tree.add_child(group, Box::new(Button::with_text("Run")), None, 0);
        let field = tree.add_child(
            group,
            Box::new(TextField::new().with_text("Retained value")),
            None,
            0,
        );
        tree.set_flex(field, FlexParams::fixed(140.0));
        let next = tree.add_child(
            toolbar.content,
            Box::new(ToolbarGroup::new().with_boundary(ToolbarGroupBoundary::Divider)),
            None,
            0,
        );
        tree.add_child(next, Box::new(Button::with_text("Next operation")), None, 0);
        let transparent = Toolbar::new()
            .with_padding(EdgeInsets::all(8.0))
            .with_appearance(ToolbarAppearance::Transparent)
            .with_attached_edge(None)
            .mount(&mut tree, root);
        tree.add_child(
            transparent.content,
            Box::new(Button::with_text("Transparent")),
            None,
            0,
        );
        let mount = tree
            .concrete_mount(tree.widget_id_for_node(field).unwrap())
            .unwrap();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        for variant in 0..3 {
            let mut theme = if variant == 1 {
                Theme::dark()
            } else {
                Theme::light()
            };
            if variant == 2 {
                theme.colors.surfaces.chrome = crate::core::paint::Color::from_hex(0x536779);
            }
            // The App's theme-change owner invalidates the existing tree;
            // the scene harness deliberately does not own application policy.
            tree.mark_subtree_dirty(root);
            let frame = frames.frame(
                &mut tree,
                root,
                Constraints::tight(Size::new(width as f32, height as f32)),
                &theme,
                &mut text,
                &builtin_registry(),
            );
            assert!(
                frame.scene_built && !frame.needs_next_frame,
                "variant={variant} scale={scale} built={} next={}",
                frame.scene_built,
                frame.needs_next_frame
            );
            assert_eq!(
                tree.concrete_mount(tree.widget_id_for_node(field).unwrap()),
                Some(mount.clone())
            );
            assert_eq!(
                tree.node(field)
                    .unwrap()
                    .widget
                    .as_any()
                    .downcast_ref::<TextField>()
                    .unwrap()
                    .text(),
                "Retained value"
            );
            let viewport = tree.get_absolute_paint_rect(toolbar.scroll).unwrap();
            let clip = tree.node(toolbar.scroll).unwrap().widget.clip_bounds().unwrap();
            assert!((viewport.height - clip.height - theme.scrollbar_geom.thickness
                - theme.scrollbar_geom.hit_expansion).abs() < 0.01,
                "the actual scrollbar's complete interaction coverage is outside the child clip");
            let first = tree.get_absolute_paint_rect(group).unwrap();
            assert!(first.width > viewport.width, "the real oversized group keeps its natural allocation");
            let second = tree.get_absolute_paint_rect(next).unwrap();
            assert!(
                second.y > first.y,
                "a whole group wraps without reconstructing the editor"
            );
            let pos = tree.get_absolute_paint_rect(button).unwrap().center();
            assert_eq!(
                tree.hit_test(pos.x, pos.y).unwrap().widget_id,
                tree.widget_id_for_node(button).unwrap()
            );
            assert!(viewport.contains(Point::new(first.x, first.y)));
            let plate = tree.get_absolute_paint_rect(toolbar.toolbar).unwrap();
            let clear = tree.get_absolute_paint_rect(transparent.toolbar).unwrap();
            let mut scene = SceneGraph::new();
            scene.clear_color = theme.colors.surfaces.base0.into();
            scene.root = frame.scene_root;
            let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
            let physical_width = (width as f32 * scale) as usize;
            let sample = |x: f32, y: f32| {
                let offset = (((y * scale).floor() as usize) * physical_width
                    + (x * scale).floor() as usize)
                    * 4;
                <[u8; 4]>::try_from(&rgba[offset..offset + 4]).unwrap()
            };
            let upper = sample(plate.right() - 3.0, plate.y + 2.0);
            let lower = sample(plate.right() - 3.0, plate.bottom() - 3.0);
            if variant == 0 {
                assert!(
                    upper[0] > lower[0] + 8,
                    "the actual Light band has cross-axis relief"
                );
            } else {
                assert_eq!(
                    upper, lower,
                    "Dark and explicit chrome use their actual flat role"
                );
            }
            let empty = sample(clear.right() - 3.0, clear.center().y);
            assert_eq!(
                empty,
                sample(clear.right() - 3.0, height as f32 - 2.0),
                "transparent composition leaves the parent visible"
            );
            let mut ppm = format!(
                "P6\n{} {}\n255\n",
                physical_width,
                (height as f32 * scale) as usize
            )
            .into_bytes();
            for pixel in rgba.chunks_exact(4) {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(output.join(format!("toolbar-{variant}-{scale}x.ppm")), ppm).unwrap();
            let quiet = frames.frame(
                &mut tree,
                root,
                Constraints::tight(Size::new(width as f32, height as f32)),
                &theme,
                &mut text,
                &builtin_registry(),
            );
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
            let mut published = frames.frame(&mut tree, root, Constraints::tight(Size::new(width as f32, height as f32)),
                &theme, &mut text, &builtin_registry()).scene_root;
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
                let frame = frames.frame(&mut tree, bar.toolbar, Constraints::tight(allocation),
                    &theme, &mut text, &builtin_registry());
                assert!(!frame.needs_next_frame,
                    "axis={axis:?}, allocation={allocation:?}, scale={scale}, built={}, next={}",
                    frame.scene_built, frame.needs_next_frame);
                if frame.scene_built { published = frame.scene_root; }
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
                                for pixel in rgba.chunks_exact(4) { ppm.extend_from_slice(&pixel[..3]); }
                                std::fs::write(output.join("toolbar-geometry-failure.ppm"), ppm).unwrap();
                            }
                            assert_eq!(&rgba[offset..offset + 4], clear,
                                "toolbar ink escapes allocation={allocation:?}, axis={axis:?}, scale={scale}, pixel=({x},{y})");
                        }
                    }
                }
            }
        }
    }
}
