use super::*;
use crate::{
    core::{
        app::{AppContext, AppRoot, app_root_overlay_input_tests::dispatch_physical_raw, settle_test_widget_availability},
        event::{InteractionDomains, KeyState, PhysicalKeyCode, RawButtonState, RawInputEvent},
        input_fusion::InputFusion,
        layout::{Alignment, EdgeInsets},
        text_engine::TextEngine,
        theme::ControlChromeState,
        widget::Widget,
    },
    model::date_value::DateValue,
    widgets::{
        date_picker_field::DatePickerField,
        date_time_picker::{DateTimePicker, DateTimeSelection},
        spin_box::SpinBox,
        tag_input::TagCreationMode,
        text_area::TextArea,
        text_field::TextField,
        time_picker::{TimePicker, TimeValue},
    },
};
use std::io::Write;

#[test]
fn desktop_type_real_metal_keeps_bound_faces_and_visible_ink() {
    use crate::{
        core::composition::{console, mount},
        platform::font_manager::DesktopFont,
        renderer::TextRealizationOutcome,
        widgets::{
            button::Button,
            console::Console,
            label::Label,
            readout::{ReadoutCell, ReadoutColumn, ReadoutTable, StatusGrid, StatusGridCell, StatusGridTone},
            segmented_control::{Segment, SegmentedControl},
        },
    };

    fn find<'a>(nodes: &'a [SceneNode], text: &str) -> Option<&'a TextNode> {
        nodes.iter().find_map(|node| match node {
            SceneNode::Text(run) if run.text == text => Some(run),
            SceneNode::RetainedFragment(fragment) => find(&fragment.children, text),
            SceneNode::Clip(clip) => find(&clip.children, text),
            SceneNode::Scroll(scroll) => find(&scroll.children, text),
            SceneNode::Layer(layer) => find(&layer.children, text),
            _ => None,
        })
    }

    fn remove_text(nodes: &mut Vec<SceneNode>) {
        nodes.retain(|node| !matches!(node, SceneNode::Text(_)));
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(fragment) => {
                    let mut children = fragment.children.to_vec();
                    remove_text(&mut children);
                    fragment.children = children.into();
                }
                SceneNode::Clip(clip) => remove_text(&mut clip.children),
                SceneNode::Scroll(scroll) => remove_text(&mut scroll.children),
                SceneNode::Layer(layer) => remove_text(&mut layer.children),
                _ => {}
            }
        }
    }

    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/desktop-type-metal/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let (width, height) = (320_u32, 300_u32);
    for scale in [1.0, 2.0] {
        let theme = Theme::default();
        assert!(theme.is_dark());
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("native renderer");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let engine = renderer.text_engine_mut();
        let catalog = engine.font_face_catalog().unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(6.0).with_padding(EdgeInsets::all(12.0))), None, 0);
        let label = tree.add_child(root, Box::new(Label::new("Station status")), None, 0);
        let field = tree.add_child(root, Box::new(TextField::new().with_text("Live entry")), None, 0);
        let button = tree.add_child(root, Box::new(Button::with_text("Apply changes")), None, 0);
        let control = SegmentedControl::new(vec![Segment::new("Active segment"), Segment::new("Other")], 0);
        let segment = tree.add_child(root, Box::new(control), None, 0);
        let table = ReadoutTable::new(vec![ReadoutColumn::new("Pressure", 160.0)], vec![vec![ReadoutCell::new("Normal", true)]]);
        let table = tree.add_child(root, Box::new(table), None, 0);
        let alarms = StatusGrid::new(vec![StatusGridCell::new("Alarms", "079").with_tone(StatusGridTone::Error)]).with_columns(1);
        let alarm = tree.add_child(root, Box::new(alarms), None, 0);
        let log = Console::new();
        log.push_text("LOG 1234567890", None);
        let console = mount(&mut tree, root, console(log).with_flex(FlexParams::fixed(30.0)).capture()).unwrap();
        let console = tree.resolve_widget(&console).unwrap();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let frame = frames.frame_with_appearance(
            &mut tree,
            root,
            Constraints::tight(Size::new(width as f32, height as f32)),
            &theme,
            engine,
            &builtin_registry(),
            &InteractionDomains::new(),
            WindowId::PRIMARY,
        );
        assert!(frame.scene_built);
        let mut regions = Vec::new();
        for (node, text, role, size) in [
            (label, "Station status", DesktopFont::Regular, 13.0),
            (field, "Live entry", DesktopFont::Regular, 13.0),
            (button, "Apply changes", DesktopFont::Medium, 13.0),
            (segment, "Active segment", DesktopFont::SemiBold, 13.0),
            (table, "Pressure", DesktopFont::Medium, 12.0),
            (alarm, "079", DesktopFont::Bold, 12.0),
            (console, "LOG 1234567890", DesktopFont::Mono, 12.0),
        ] {
            let run = find(&frame.scene_root, text).unwrap_or_else(|| panic!("missing mounted caption {text}"));
            let face = catalog.desktop_binding(role, Default::default()).unwrap();
            assert_eq!(run.binding.as_ref().map(|binding| binding.face()), Some(face.face()));
            assert_eq!(run.font_size, size);
            assert!(run.position.x.is_finite() && run.position.y.is_finite());
            regions.push((text, tree.get_absolute_paint_rect(node).unwrap()));
        }
        let mut scene = SceneGraph::new();
        scene.clear_color = theme.colors.surfaces.base0.into();
        scene.root = frame.scene_root;
        let mut no_text = SceneGraph::new();
        no_text.clear_color = scene.clear_color;
        no_text.root = scene.root.clone();
        remove_text(&mut no_text.root);
        let scenes = HashMap::from([(surface, scene)]);
        let plan = DrawPlanBuilder::new()
            .build_multi(&scenes, compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
            .unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("Metal frame");
        assert!(matches!(compiled.text_realization(surface).unwrap().outcome(), TextRealizationOutcome::Complete { .. }));
        let pixels = read_compiled_surface(&renderer, &compiled, surface).unwrap();
        let background = render_scene_at_scale(&mut renderer, &compositor, surface, no_text, scale);
        let pixel_width = (width as f32 * scale) as usize;
        let pixel_height = (height as f32 * scale) as usize;
        for (caption, rect) in regions {
            let mut ink = 0;
            for y in (rect.y * scale).ceil() as usize..((rect.bottom() * scale).floor() as usize).min(pixel_height) {
                for x in (rect.x * scale).ceil() as usize..((rect.right() * scale).floor() as usize).min(pixel_width) {
                    let offset = (y * pixel_width + x) * 4;
                    ink += usize::from(pixels[offset..offset + 3] != background[offset..offset + 3]);
                }
            }
            assert!(ink >= 16, "{caption}: {ink} painted pixels at {scale}x");
            eprintln!("{caption} painted {ink} pixels at {scale}x");
        }
        let mut ppm = format!("P6\n{pixel_width} {pixel_height}\n255\n").into_bytes();
        for rgba in pixels.chunks_exact(4) {
            ppm.extend_from_slice(&rgba[..3]);
        }
        std::fs::write(output.join(format!("stock-dark-{scale}x.ppm")), ppm).unwrap();
    }
}

#[test]
fn color_picker_material_shell_markers_and_operations_real_metal() {
    use crate::{
        core::paint::Color,
        widgets::{color_picker::ColorPicker, color_picker_field::ColorPickerField},
    };
    fn leaves<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a SceneNode>) {
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(n) => leaves(&n.children, out),
                SceneNode::Clip(n) => leaves(&n.children, out),
                SceneNode::Scroll(n) => leaves(&n.children, out),
                SceneNode::Layer(n) => leaves(&n.children, out),
                _ => out.push(node),
            }
        }
    }
    fn without_sv_markers(nodes: &mut Vec<SceneNode>) {
        nodes.retain(|node| {
            !matches!(node, SceneNode::BorderRect(n)
            if n.rect.width == n.rect.height && n.rect.width <= 10.0 && n.radius > 0.0)
        });
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(_) => unreachable!("render the expanded published scene"),
                SceneNode::Clip(n) => without_sv_markers(&mut n.children),
                SceneNode::Scroll(n) => without_sv_markers(&mut n.children),
                SceneNode::Layer(n) => without_sv_markers(&mut n.children),
                _ => {}
            }
        }
    }
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/color-picker-material/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    for dark in [false, true] {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let theme = if dark { Theme::dark() } else { Theme::light() };
            let (width, height) = (480_u32, 320_u32);
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).unwrap();
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            let initial = Color::from_hex(0xe3a322);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(
                    Flex::row()
                        .with_spacing(220.0)
                        .with_padding(EdgeInsets::all(12.0))
                        .with_align_items(Alignment::Start),
                ),
                None,
                0,
            );
            let bounded = tree.add_child(root, Box::new(crate::widgets::container::Container::empty().with_width(52.0).with_height(36.0)), None, 0);
            let scroll = tree.add_child(bounded, Box::new(ScrollArea::new_unwired().with_scrollbars(false)), None, 0);
            let cancels = Rc::new(Cell::new(0_usize));
            let commits = Rc::new(Cell::new(0_usize));
            let mut field_widget = ColorPickerField::new().with_color(initial);
            let sink = cancels.clone();
            field_widget.set_on_cancelled(move || sink.set(sink.get() + 1));
            let sink = commits.clone();
            field_widget.set_on_committed(move |_| sink.set(sink.get() + 1));
            let field = tree.add_child(scroll, Box::new(field_widget), None, 0);
            tree.node_mut(scroll)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<ScrollArea>()
                .unwrap()
                .wire_content(field);
            let mut inline_picker = ColorPicker::new();
            inline_picker.set_color(initial);
            let inline = tree.add_child(root, Box::new(inline_picker), None, 1);
            let owner = tree.widget_id_for_node(field).unwrap();
            let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            let mut fusion = InputFusion::new();
            let icons = builtin_registry();
            let bounds = Constraints::tight(Size::new(width as f32, height as f32));
            frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let trigger = tree.get_absolute_paint_rect(field).unwrap();
            let inline_rect = tree.get_absolute_paint_rect(inline).unwrap();
            let mount = tree.concrete_mount(owner).unwrap();
            router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
            frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let focus = frames.local_fragment(owner).unwrap();
            let mut focused_items = Vec::new();
            leaves(&focus, &mut focused_items);
            assert!(focused_items.iter().any(|node| matches!(node, SceneNode::BorderRect(n)
                if n.z_index == 3 && n.border_color == theme.control_focus_color(false).into())));
            for state in [RawButtonState::Pressed, RawButtonState::Released] {
                dispatch_physical_raw(
                    &mut app,
                    &mut tree,
                    &mut router,
                    domains.primary_state_mut(),
                    &mut fusion,
                    &mut text,
                    RawInputEvent::PointerButton {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        state,
                        position: trigger.center(),
                    },
                );
            }
            let frame = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            assert!(frame.scene_built);
            let overlay = frames.overlay_fragment(owner).unwrap();
            let captured = frames.local_fragment(owner).unwrap();
            let mut captured_items = Vec::new();
            leaves(&captured, &mut captured_items);
            assert!(captured_items.iter().any(|node| matches!(node, SceneNode::BorderRect(n)
                if n.z_index == 3 && n.border_color == theme.control_focus_color(true).into())));
            let mut items = Vec::new();
            leaves(&overlay, &mut items);
            let popup = items
                .iter()
                .find_map(|node| match node {
                    SceneNode::RoundedRect(n) if n.z_index == LAYER_OVERLAY + 1 => Some(n.rect),
                    _ => None,
                })
                .unwrap();
            assert!(
                tree.get_absolute_paint_rect(scroll).unwrap().bottom() + 100.0 < popup.bottom(),
                "the real window popup must escape its small scrolling ancestor"
            );
            let target = Point::new(popup.x + 30.0, popup.bottom() - 30.0);
            assert_eq!(
                tree.hit_test(target.x, target.y).unwrap().widget_id,
                owner,
                "the same retained popup keeps its existing input owner outside the viewport"
            );
            let recipe = theme.color_picker_popup_recipe().unwrap();
            assert!(items.iter().any(|node| matches!(node, SceneNode::GradientRect(n)
                if n.z_index == LAYER_OVERLAY + 3 && n.gradient.stops[0].color == recipe.surface.face.stops[0].color)));
            let labels: Vec<_> = items
                .iter()
                .filter_map(|node| match node {
                    SceneNode::Text(n) => Some(n),
                    _ => None,
                })
                .collect();
            assert_eq!(labels.len(), 2);
            for label in labels {
                assert!(label.backgrounds.is_empty());
                assert_eq!(label.color, theme.colors.typography.primary.into());
                assert_eq!(label.z_index, LAYER_OVERLAY + 8);
            }
            let mut rings = Vec::new();
            for (fragment, base) in [
                (&*overlay, LAYER_OVERLAY + 5),
                (&*frames.local_fragment(tree.widget_id_for_node(inline).unwrap()).unwrap(), LAYER_CONTENT),
            ] {
                let mut local = Vec::new();
                leaves(fragment, &mut local);
                let sv = local
                    .iter()
                    .find_map(|n| match n {
                        SceneNode::BorderRect(n) if n.z_index == base + 2 && n.rect.width == 10.0 => Some(n.clone()),
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(sv.radius, 5.0);
                assert_eq!(sv.fill_color, Color::TRANSPARENT.into());
                assert_eq!(sv.border_color, Color::BLACK.into());
                assert_eq!(sv.border_width, 1.0 / scale);
                assert!(local.iter().any(|n| matches!(n, SceneNode::BorderRect(n)
                    if n.z_index == base + 3 && n.border_color == Color::WHITE.into()
                        && n.border_width == 2.0 / scale && n.fill_color == Color::TRANSPARENT.into())));
                assert_eq!(
                    local
                        .iter()
                        .filter(|n| matches!(n, SceneNode::BorderRect(n)
                    if n.z_index == base + 1 && n.border_width == 1.0 / scale))
                        .count(),
                    2
                );
                rings.push(sv.rect.center());
            }
            let mut scene = SceneGraph::new();
            scene.clear_color = theme.colors.surfaces.base0.into();
            scene.root = frame.scene_root.clone();
            let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene.clone(), scale);
            // Compare against the same genuine GPU gradient with only the ring
            // decoration removed, so the center must retain its selected color.
            fn expand(nodes: &[SceneNode]) -> Vec<SceneNode> {
                nodes
                    .iter()
                    .flat_map(|node| match node {
                        SceneNode::RetainedFragment(n) => expand(&n.children),
                        SceneNode::Clip(n) => {
                            let mut n = n.clone();
                            n.children = expand(&n.children);
                            vec![SceneNode::Clip(n)]
                        }
                        SceneNode::Scroll(n) => {
                            let mut n = n.clone();
                            n.children = expand(&n.children);
                            vec![SceneNode::Scroll(n)]
                        }
                        SceneNode::Layer(n) => {
                            let mut n = n.clone();
                            n.children = expand(&n.children);
                            vec![SceneNode::Layer(n)]
                        }
                        _ => vec![node.clone()],
                    })
                    .collect()
            }
            scene.root = expand(&scene.root);
            without_sv_markers(&mut scene.root);
            let reference = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
            let physical_width = (width as f32 * scale) as u32;
            for center in rings {
                let x = (center.x * scale) as u32;
                let y = (center.y * scale) as u32;
                assert_eq!(pixel_at(&rgba, physical_width, x, y), pixel_at(&reference, physical_width, x, y));
            }
            for origin in [
                Point::new(popup.x + theme.geometry.color_picker.popup_padding, popup.y + theme.geometry.color_picker.popup_padding),
                Point::new(inline_rect.x, inline_rect.y),
            ] {
                let sv = theme.geometry.color_picker.sv_size;
                let sample =
                    |s: f32, v: f32| pixel_at(&rgba, physical_width, ((origin.x + s * sv) * scale) as u32, ((origin.y + (1.0 - v) * sv) * scale) as u32);
                let top = sample(0.7, 0.85);
                let bottom = sample(0.7, 0.15);
                assert!(
                    top[..3].iter().map(|v| u32::from(*v)).sum::<u32>() > bottom[..3].iter().map(|v| u32::from(*v)).sum::<u32>() + 100,
                    "both actual SV shader contributions must remain visible"
                );
                let middle = sample(0.85, 0.5);
                assert!(middle[..3].iter().max().unwrap() - middle[..3].iter().min().unwrap() > 40);
            }
            let edge_x = ((popup.x + popup.width * 0.5) * scale) as u32;
            let edge_y = (popup.bottom() * scale).round() as u32 - 1;
            let edge = pixel_at(&rgba, physical_width, edge_x, edge_y);
            let expected = if dark { [80_u8, 83, 87] } else { [150_u8, 152, 155] };
            assert!(edge[..3].iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1), "lower rim {edge:?}");
            assert_eq!(tree.get_absolute_paint_rect(field), Some(trigger));
            assert_eq!(tree.get_absolute_paint_rect(inline), Some(inline_rect));
            assert_eq!(tree.concrete_mount(owner), Some(mount.clone()));
            let quiet = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            assert!(!quiet.scene_built && !quiet.needs_next_frame);

            macro_rules! pointer {
                ($state:expr, $position:expr) => {
                    dispatch_physical_raw(
                        &mut app,
                        &mut tree,
                        &mut router,
                        domains.primary_state_mut(),
                        &mut fusion,
                        &mut text,
                        RawInputEvent::PointerButton {
                            window_id: WindowId::PRIMARY,
                            time:      Instant::now(),
                            device:    PointerDevice::Mouse,
                            button:    PointerButton::Primary,
                            state:     $state,
                            position:  $position,
                        },
                    )
                };
            }
            macro_rules! click {
                ($point:expr) => {{
                    let point = $point;
                    pointer!(RawButtonState::Pressed, point);
                    pointer!(RawButtonState::Released, point);
                }};
            }
            macro_rules! frame {
                () => {
                    frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY)
                };
            }
            let value = |tree: &WidgetTree| {
                tree.node(field)
                    .unwrap()
                    .widget()
                    .as_any()
                    .downcast_ref::<ColorPickerField>()
                    .unwrap()
                    .hex_string()
            };
            let original = value(&tree);
            let pad = theme.geometry.color_picker.popup_padding;
            let preview = Point::new(popup.x + pad + 54.0, popup.y + pad + 68.0);
            pointer!(RawButtonState::Pressed, preview);
            pointer!(RawButtonState::Released, Point::new(width as f32 - 4.0, height as f32 - 4.0));
            assert_ne!(value(&tree), original);
            assert_eq!(commits.get(), 0);
            // This goes through the actual App/session Category-E Escape route,
            // so cancellation must come from Capture leave, not widget Key handling.
            for state in [KeyState::Down, KeyState::Up] {
                dispatch_physical_raw(
                    &mut app,
                    &mut tree,
                    &mut router,
                    domains.primary_state_mut(),
                    &mut fusion,
                    &mut text,
                    RawInputEvent::Key {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        key_code: KeyCode::Escape,
                        physical_key: PhysicalKeyCode::Escape,
                        reservation: None,
                        state,
                        repeat: false,
                        modifiers: Modifiers::default(),
                    },
                );
            }
            assert_eq!(value(&tree), original);
            assert_eq!((cancels.get(), commits.get()), (1, 0));
            assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
            assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
            frame!();
            assert!(frames.overlay_fragment(owner).unwrap().is_empty());

            let inner = theme.geometry.color_picker.sv_size + theme.geometry.color_picker.strip_gap + theme.geometry.color_picker.hue_strip_height;
            let ok = Point::new(popup.right() - pad - 25.0, popup.y + pad + inner + 14.0);
            let cancel = Point::new(ok.x - 56.0, ok.y);
            click!(trigger.center());
            frame!();
            dispatch_physical_raw(
                &mut app,
                &mut tree,
                &mut router,
                domains.primary_state_mut(),
                &mut fusion,
                &mut text,
                RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    position:  Point::new(preview.x + 18.0, preview.y + 21.0),
                    delta:     (18.0, 21.0),
                },
            );
            frame!();
            assert_eq!(value(&tree), original, "re-entry must not revive the retired SV drag");
            click!(preview);
            let accepted = value(&tree);
            pointer!(RawButtonState::Pressed, ok);
            assert_eq!((cancels.get(), commits.get()), (1, 1), "OK commits on down without later cancellation");
            pointer!(RawButtonState::Released, ok);
            frame!();
            assert_eq!(value(&tree), accepted);
            assert!(frames.overlay_fragment(owner).unwrap().is_empty());
            for (dismiss, expected_cancels) in [(cancel, 2), (Point::new(width as f32 - 4.0, height as f32 - 4.0), 3)] {
                click!(trigger.center());
                frame!();
                click!(Point::new(preview.x + 41.0, preview.y + 29.0));
                assert_ne!(value(&tree), accepted);
                click!(dismiss);
                frame!();
                assert_eq!(value(&tree), accepted);
                assert_eq!((cancels.get(), commits.get()), (expected_cancels, 1));
                assert_eq!(
                    domains.primary_state().keyboard_mode,
                    KeyboardAuthorityMode::Navigation,
                    "dismissal {expected_cancels} at {dismiss:?}, dark={dark} {scale}x"
                );
                assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
                assert!(
                    !tree
                        .node(field)
                        .unwrap()
                        .widget()
                        .as_any()
                        .downcast_ref::<ColorPickerField>()
                        .unwrap()
                        .window_popup_open()
                );
                assert!(domains.primary_state().pointer_capture_manager.active_pointers().is_empty());
                assert!(frames.overlay_fragment(owner).unwrap().is_empty());
            }
            assert_eq!(tree.get_absolute_paint_rect(field), Some(trigger));
            assert_eq!(tree.concrete_mount(owner), Some(mount));
            let quiet = frame!();
            assert!(!quiet.scene_built && !quiet.needs_next_frame);
            let mut ppm = format!("P6\n{} {}\n255\n", physical_width, (height as f32 * scale) as u32).into_bytes();
            for p in rgba.chunks_exact(4) {
                ppm.extend_from_slice(&p[..3]);
            }
            std::fs::write(output.join(format!("{}-{scale}x.ppm", if dark { "dark" } else { "light" })), ppm).unwrap();
        }
    }
    for mut custom in [Theme::light(), Theme::dark()] {
        custom.colors.accents.primary = Color::from_hex(0x935732);
        assert!(custom.color_picker_popup_recipe().is_none());
        custom.colors.borders.default = Color::from_hex(0x735124);
        assert_eq!(custom.color_picker_instrument_edge(), custom.colors.borders.default);
    }
    println!("ColorPicker Metal evidence {}", output.display());
}

#[test]
fn color_picker_sv_complete_parameter_identity_and_targets_real_metal() {
    let (width, height, scale) = (320_u32, 240_u32, 1.25_f32);
    let (mut renderer, mut compositor, first) = setup_with_size_and_scale(width, height, scale).unwrap();
    assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
    let clear = Color::from_linear(0.04, 0.07, 0.10, 1.0);
    let base = RectF::new(10.0, 8.0, 296.0, 216.0);
    let hue = 0.11_f32;
    let halves = [RectF::new(0.0, 0.0, 160.0, height as f32), RectF::new(160.0, 0.0, 160.0, height as f32)];
    // Each pair differs in exactly one actual shader parameter; different
    // scissor halves make both draws observable without changing their rects.
    for (rect, h, radius) in [
        (base.translate(7.0, 0.0), hue, 0.0),
        (base.translate(0.0, 11.0), hue, 0.0),
        (RectF::new(base.x, base.y, base.width + 10.0, base.height), hue, 0.0),
        (RectF::new(base.x, base.y, base.width, base.height + 13.0), hue, 0.0),
        (base, hue, 17.0),
        (base, 0.42, 0.0),
    ] {
        let scene = |include: [bool; 2]| {
            let mut b = SceneBuilder::new();
            for (index, (rect, h, radius)) in [(base, hue, 0.0), (rect, h, radius)].into_iter().enumerate() {
                if include[index] {
                    b.begin_clip(halves[index], None);
                    b.push_color_picker_sv(rect, h, radius, LAYER_CONTENT, None);
                    b.end_clip();
                }
            }
            let mut scene = b.build();
            scene.clear_color = clear;
            scene
        };
        let combined = render_scene_at_scale(&mut renderer, &compositor, first, scene([true, true]), scale);
        let left = render_scene_at_scale(&mut renderer, &compositor, first, scene([true, false]), scale);
        let right = render_scene_at_scale(&mut renderer, &compositor, first, scene([false, true]), scale);
        let physical_width = (width as f32 * scale) as usize;
        for (index, pixel) in combined.chunks_exact(4).enumerate() {
            let source = if index % physical_width < (160.0 * scale) as usize { &left } else { &right };
            assert_eq!(pixel, &source[index * 4..index * 4 + 4], "rect={rect:?}, hue={h}, radius={radius}");
        }
    }

    // Shared frame storage must not overwrite an earlier target's parameter
    // slots, including a different target scale with the same logical inputs.
    let second_scale = 2.0;
    let viewport = RectF::new(0.0, 0.0, width as f32, height as f32);
    let second = compositor.create_surface(0, viewport, SceneKey::BASE);
    renderer
        .register_headless_render_target(second, ((width as f32 * second_scale) as u32, (height as f32 * second_scale) as u32), second_scale)
        .unwrap();
    let scene = |rect: RectF| {
        let mut b = SceneBuilder::new();
        b.push_color_picker_sv(rect, hue, 13.0, LAYER_CONTENT, None);
        let mut scene = b.build();
        scene.clear_color = clear;
        scene
    };
    let a = scene(RectF::new(12.0, 14.0, 180.0, 172.0));
    let b = scene(RectF::new(71.0, 39.0, 221.0, 187.0));
    let render = |renderer: &mut WgpuRenderer, scenes: HashMap<SurfaceId, SceneGraph>, id| {
        let plan = DrawPlanBuilder::new()
            .build_multi(&scenes, compositor.snapshot_multi(), &mut MeshCache::new(), |id| if id == second { second_scale } else { scale }, 0)
            .unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("actual SV target parameters");
        read_compiled_surface(renderer, &compiled, id).unwrap()
    };
    let together = HashMap::from([(first, a.clone()), (second, b.clone())]);
    let first_pixels = render(&mut renderer, together.clone(), first);
    let second_pixels = render(&mut renderer, together, second);
    assert_eq!(first_pixels, render(&mut renderer, HashMap::from([(first, a)]), first));
    assert_eq!(second_pixels, render(&mut renderer, HashMap::from([(second, b)]), second));
}

#[test]
fn text_editor_state_material_retained_faces_and_placeholders_real_metal() {
    use crate::core::{
        appearance::InputSurfaceAppearance,
        paint::{Color, ColorStop, GradientDef, GradientKind, SurfaceGradient},
    };
    fn leaves<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a SceneNode>) {
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(n) => leaves(&n.children, out),
                SceneNode::Clip(n) => leaves(&n.children, out),
                SceneNode::Scroll(n) => leaves(&n.children, out),
                SceneNode::Layer(n) => leaves(&n.children, out),
                _ => out.push(node),
            }
        }
    }
    fn face(nodes: &[SceneNode]) -> (RectF, [Color; 2]) {
        let mut out = Vec::new();
        leaves(nodes, &mut out);
        out.into_iter()
            .filter_map(|node| match node {
                SceneNode::GradientRect(n) => Some((n.z_index, n.rect, [n.gradient.stops.first()?.color, n.gradient.stops.last()?.color])),
                SceneNode::RoundedRect(n) if n.z_index == LAYER_CONTENT + 3 => {
                    let c = n.color;
                    Some((n.z_index, n.rect, [Color::from_linear(c.r, c.g, c.b, c.a); 2]))
                }
                _ => None,
            })
            .max_by_key(|(layer, _, _)| *layer)
            .map(|(_, rect, colors)| (rect, colors))
            .unwrap()
    }
    fn encoded(value: f32) -> u8 {
        let encoded = if value <= 0.0031308 { 12.92 * value } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 };
        (encoded.clamp(0.0, 1.0) * 255.0).round() as u8
    }
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/text-editor-state/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    for dark in [false, true] {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let theme = if dark { Theme::dark() } else { Theme::light() };
            let (width, height) = (280, 300);
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).unwrap();
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(
                    Flex::column()
                        .with_spacing(12.0)
                        .with_padding(EdgeInsets::all(12.0))
                        .with_align_items(Alignment::Stretch),
                ),
                None,
                0,
            );
            let custom_color = Color::from_hex(0x446655);
            let gradient = SurfaceGradient::new(GradientDef {
                kind:  GradientKind::Linear,
                p0:    (0.0, 0.0),
                p1:    (0.0, 1.0),
                stops: vec![
                    ColorStop {
                        offset: 0.0,
                        color:  custom_color,
                    },
                    ColorStop {
                        offset: 1.0,
                        color:  custom_color,
                    },
                ],
            })
            .unwrap();
            let custom = InputSurfaceAppearance::try_new(gradient, custom_color, custom_color, custom_color, custom_color, custom_color, 3.0).unwrap();
            let ids = [
                tree.add_child(root, Box::new(TextField::new().with_placeholder("Search")), None, 0),
                tree.add_child(root, Box::new(TextArea::new().with_placeholder("Notes").with_fixed_height(64.0)), None, 0),
                tree.add_child(root, Box::new(TextField::new().with_placeholder("Read only").with_read_only(true)), None, 0),
                tree.add_child(root, Box::new(TextField::new().with_placeholder("Disabled").with_enabled(false)), None, 0),
                tree.add_child(root, Box::new(TextField::new().with_placeholder("Custom").with_input_surface_appearance(custom)), None, 0),
            ];
            let owners = ids.map(|id| tree.widget_id_for_node(id).unwrap());
            let mounts = owners.map(|owner| tree.concrete_mount(owner).unwrap());
            let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            let mut fusion = InputFusion::new();
            let icons = builtin_registry();
            let bounds = Constraints::tight(Size::new(width as f32, height as f32));
            let mut frame = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let geometry = ids.map(|id| tree.get_absolute_paint_rect(id).unwrap());
            let mut last_scene = frame.scene_root.clone();
            let mut render = |nodes: Vec<SceneNode>| {
                let mut scene = SceneGraph::new();
                scene.clear_color = theme.colors.surfaces.base0.into();
                scene.root = nodes;
                render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale)
            };
            for (index, label) in ["Search", "Notes", "Read only", "Disabled", "Custom"].into_iter().enumerate() {
                let local = frames.local_fragment(owners[index]).unwrap();
                let mut items = Vec::new();
                leaves(&local, &mut items);
                let glyph = items
                    .into_iter()
                    .find_map(|n| match n {
                        SceneNode::Text(n) if n.text == label => Some(n),
                        _ => None,
                    })
                    .unwrap();
                let expected = if dark && index == 3 {
                    Color::from_hex(0x5c5f62)
                } else if index < 2 && !dark {
                    theme.colors.typography.secondary.with_alpha(0.90)
                } else {
                    theme.colors.typography.muted.with_alpha(theme.typography.placeholder_opacity)
                };
                assert_eq!(glyph.color, crate::core::scene::Color::from(expected));
            }
            assert_eq!(face(&frames.local_fragment(owners[4]).unwrap()).1, [custom_color; 2]);
            let idle = render(last_scene.clone());
            for (index, node) in ids[..2].iter().copied().enumerate() {
                for state in 0..3 {
                    if state == 1 {
                        router.request_focus_for_widget(&mut tree, owners[index], domains.primary_state_mut());
                        assert_eq!(domains.primary_state().focus_manager.focused(), Some(owners[index]));
                    } else if state == 2 {
                        for state in [RawButtonState::Pressed, RawButtonState::Released] {
                            dispatch_physical_raw(
                                &mut app,
                                &mut tree,
                                &mut router,
                                domains.primary_state_mut(),
                                &mut fusion,
                                &mut text,
                                RawInputEvent::PointerButton {
                                    window_id: WindowId::PRIMARY,
                                    time: Instant::now(),
                                    device: PointerDevice::Mouse,
                                    button: PointerButton::Primary,
                                    state,
                                    position: geometry[index].center(),
                                },
                            );
                        }
                        assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
                    }
                    if state > 0 {
                        frame = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                        assert!(frame.scene_built, "authority change must invalidate the actual owner");
                        last_scene = frame.scene_root.clone();
                    }
                    let local = frames.local_fragment(owners[index]).unwrap();
                    let (face, painted) = face(&local);
                    let colors = match (dark, state > 0) {
                        (false, false) => [0xffffff, 0xf2f4f5],
                        (false, true) => [0xffffff, 0xffffff],
                        (true, false) => [0x1b1c1e; 2],
                        (true, true) => [0x161718; 2],
                    }
                    .map(Color::from_hex);
                    assert_eq!(painted, colors);
                    let rgba = if state == 0 { idle.clone() } else { render(last_scene.clone()) };
                    let origin = geometry[index];
                    assert!(origin.contains(face.center()), "the retained fragment keeps its admitted paint coordinates");
                    let physical_width = (width as f32 * scale) as usize;
                    for phase in [0.25, 0.75] {
                        let x = ((face.right() - 10.0) * scale).floor() as usize;
                        let y = ((face.y + face.height * phase) * scale).floor() as usize;
                        let t = (((y as f32 + 0.5) / scale - face.y) / face.height).clamp(0.0, 1.0);
                        let expected = colors[0].lerp(colors[1], t);
                        let expected = [expected.r, expected.g, expected.b].map(encoded);
                        let i = (y * physical_width + x) * 4;
                        assert!(
                            rgba[i..i + 3].iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
                            "dark={dark}, scale={scale}, state={state}, face pixel {:?} != {expected:?}",
                            &rgba[i..i + 3]
                        );
                    }
                    assert_eq!(tree.get_absolute_paint_rect(node).unwrap(), origin);
                    assert_eq!(tree.concrete_mount(owners[index]), Some(mounts[index].clone()));
                    if state == 1 {
                        let quiet = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                        assert!(!quiet.scene_built && !quiet.needs_next_frame, "a static face needs no continuous work");
                    }
                }
                // The original App/session intake, not a local editor or paint flag, owns both Escapes.
                let focus_epoch = domains.primary_state().focus_manager.browser_focus_epoch();
                let focus_memory = domains.primary_state().focus_manager.last_user_focused();
                for press in 0..2 {
                    for state in [KeyState::Down, KeyState::Up] {
                        dispatch_physical_raw(
                            &mut app,
                            &mut tree,
                            &mut router,
                            domains.primary_state_mut(),
                            &mut fusion,
                            &mut text,
                            RawInputEvent::Key {
                                window_id: WindowId::PRIMARY,
                                time: Instant::now(),
                                key_code: KeyCode::Escape,
                                physical_key: PhysicalKeyCode::Escape,
                                reservation: None,
                                state,
                                repeat: false,
                                modifiers: Modifiers::default(),
                            },
                        );
                    }
                    assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
                    assert_eq!(domains.primary_state().focus_manager.focused(), Some(owners[index]));
                    assert_eq!(domains.primary_state().focus_manager.browser_focus_epoch(), focus_epoch);
                    assert_eq!(domains.primary_state().focus_manager.last_user_focused(), focus_memory);
                    frame = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                    assert!(frame.scene_built && !tree.node(node).unwrap().dirty_layout);
                    last_scene = frame.scene_root.clone();
                    let (face, painted) = face(&frames.local_fragment(owners[index]).unwrap());
                    let colors = match (dark, press == 0) {
                        (false, false) => [0xffffff, 0xf2f4f5],
                        (false, true) => [0xffffff, 0xffffff],
                        (true, false) => [0x1b1c1e; 2],
                        (true, true) => [0x161718; 2],
                    }
                    .map(Color::from_hex);
                    assert_eq!(painted, colors);
                    let rgba = render(last_scene.clone());
                    let x = ((face.right() - 10.0) * scale).floor() as usize;
                    let y = ((face.y + face.height * 0.75) * scale).floor() as usize;
                    let t = (((y as f32 + 0.5) / scale - face.y) / face.height).clamp(0.0, 1.0);
                    let expected = colors[0].lerp(colors[1], t);
                    let expected = [expected.r, expected.g, expected.b].map(encoded);
                    let offset = (y * (width as f32 * scale) as usize + x) * 4;
                    assert!(rgba[offset..offset + 3].iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1));
                    let quiet = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                    assert!(!quiet.scene_built && !quiet.needs_next_frame);
                    assert_eq!(tree.concrete_mount(owners[index]), Some(mounts[index].clone()));
                    assert_eq!(tree.get_absolute_paint_rect(node).unwrap(), geometry[index]);
                }
                router.clear_focus(&mut tree, domains.primary_state_mut());
                frame = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                assert!(frame.scene_built);
                last_scene = frame.scene_root;
            }
            assert_eq!(render(last_scene.clone()), idle, "rest is restored after real authority loss");
            for enabled in [false, true] {
                tree.request_widget_enabled(ids[0], enabled).unwrap();
                let report =
                    settle_test_widget_availability(&mut tree, &mut router, &mut fusion, domains.primary_state_mut(), &mut BindingRegistry::new(), &mut text);
                assert!(report.rejected.is_empty());
                frame = frames.frame_with_appearance(&mut tree, root, bounds, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
                assert!(frame.scene_built);
                if enabled {
                    assert_eq!(render(frame.scene_root), idle);
                } else {
                    let face = face(&frames.local_fragment(owners[0]).unwrap());
                    assert_eq!(face.1[0], Color::from_hex(if dark { 0x242527 } else { 0xfafafa }));
                }
                assert_eq!(ids.map(|id| tree.get_absolute_paint_rect(id).unwrap()), geometry);
            }
            let mut ppm = format!("P6\n{} {}\n255\n", (width as f32 * scale) as usize, (height as f32 * scale) as usize).into_bytes();
            for p in idle.chunks_exact(4) {
                ppm.extend_from_slice(&p[..3]);
            }
            std::fs::write(output.join(format!("{}-{scale}x.ppm", if dark { "dark" } else { "light" })), ppm).unwrap();
        }
    }
    println!("Text editor Metal evidence {}", output.display());
}

#[test]
fn text_editor_state_material_preserves_theme_placeholder_overrides() {
    use crate::core::paint::Color;
    for mut theme in [Theme::light(), Theme::dark()] {
        theme.typography.placeholder_opacity = 0.31;
        let stock = if theme.is_dark() { theme.colors.typography.muted } else { theme.colors.typography.secondary };
        assert_eq!(theme.text_editor_placeholder_color(true), stock.with_alpha(0.31));
        theme.colors.typography.muted = Color::from_hex(0x786040);
        assert_eq!(theme.text_editor_placeholder_color(true), theme.colors.typography.muted.with_alpha(0.31));
        theme.colors.surfaces.content = Color::from_hex(0x405060);
        let style = theme.ordinary_input_chrome(ControlChromeState::Focused);
        assert!(theme.text_editor_surface_recipe(&style, ControlChromeState::Focused).is_none());
    }
}

#[test]
fn range_slider_dark_track_reserves_full_thumbs_on_metal() {
    use crate::{
        core::{layout::FlexParams, theme::DensityMode},
        widgets::{control_alignment_group::ControlAlignmentGroup, range_slider::RangeSlider},
    };

    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/range-thumbs/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let (width, height) = (248, 116);
    for (density, name) in [(DensityMode::Compact, "compact"), (DensityMode::Regular, "regular")] {
        let theme = Theme::dark_with_density(density);
        for scale in [1.0, 1.25, 2.0] {
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("native Metal");
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column().with_padding(EdgeInsets::all(12.25)).with_spacing(12.0)), None, 0);
            let widget = || Box::new(RangeSlider::new(0.0, 100.0, 25.0, 75.0));
            let ordinary = tree.add_child(root, widget(), None, 0);
            let group = tree.add_child(root, Box::new(ControlAlignmentGroup::column()), None, 0);
            let aligned = tree.add_child(group, widget(), None, 0);
            tree.set_control_alignment_member(aligned, true);
            let constrained = tree.add_child(root, widget(), None, 0);
            tree.set_flex(constrained, FlexParams::fixed(10.0));

            let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
            let frame = frames.frame(
                &mut tree,
                root,
                Constraints::tight(Size::new(width as f32, height as f32)),
                &theme,
                renderer.text_engine_mut(),
                &builtin_registry(),
            );
            assert!(frame.scene_built);
            let mut scene = SceneGraph::new();
            scene.clear_color = theme.colors.surfaces.base0.into();
            scene.root = frame.scene_root;
            let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
            let physical_width = (width as f32 * scale) as usize;
            let physical_height = rgba.len() / (physical_width * 4);
            let pixel = |x: f32, y: f32| {
                let offset = (((y * scale).floor() as usize) * physical_width + (x * scale).floor() as usize) * 4;
                <[u8; 4]>::try_from(&rgba[offset..offset + 4]).unwrap()
            };

            for (node, expected_height) in [(ordinary, 16.0), (aligned, 16.0), (constrained, 10.0)] {
                let bounds = tree.get_absolute_paint_rect(node).unwrap();
                assert_eq!(bounds.height, expected_height, "{density:?} {scale}x");
                let fragment = frames.local_fragment(tree.widget_id_for_node(node).unwrap()).unwrap();
                let mut thumbs = fragment
                    .iter()
                    .filter_map(|node| match node {
                        SceneNode::Rect(rect) if rect.color == Color::from_hex(0xd5d8da) => Some((rect.rect, rect.z_index)),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                thumbs.sort_by(|(left, _), (right, _)| left.x.total_cmp(&right.x));
                let [(low, low_z), (high, high_z)] = thumbs.as_slice() else {
                    panic!("{density:?} {scale}x: two visible stock endpoints");
                };
                assert!(low_z > high_z);
                let hit = theme.geometry.slider.thumb_diameter;
                for (thumb, fraction) in [(*low, 0.25), (*high, 0.75)] {
                    assert_eq!(thumb.size(), Size::new(8.0, expected_height));
                    assert_eq!(thumb.intersection(&bounds), Some(thumb));
                    assert_eq!(thumb.center().y, bounds.center().y);
                    let center_x = bounds.x + hit * 0.5 + fraction * (bounds.width - hit);
                    assert!((thumb.center().x - center_x).abs() <= 1.0 / scale);
                    let x = thumb.center().x;
                    let top = bounds.y * scale;
                    let bottom = bounds.bottom() * scale;
                    for y in [(top.ceil() + 0.5) / scale, (bottom.floor() - 0.5) / scale] {
                        assert_eq!(pixel(x, y), [213, 216, 218, 255]);
                    }
                    for y in [(top.floor() - 0.5) / scale, (bottom.ceil() + 0.5) / scale] {
                        assert_eq!(pixel(x, y), [17, 18, 19, 255]);
                    }
                }
            }

            let mut ppm = format!("P6\n{physical_width} {physical_height}\n255\n").into_bytes();
            for pixel in rgba.chunks_exact(4) {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(output.join(format!("{name}-{scale}x.ppm")), ppm).unwrap();
        }
    }
}

#[test]
fn mechanical_selector_silhouettes_and_retained_output_real_metal() {
    use crate::{
        core::scene::GradientRectNode,
        model::{breadcrumbs::breadcrumbs_sink, tab_bar::tab_bar_sink, tooltip::TooltipPayload},
        platform::font_manager::FontWeight,
        widgets::{
            breadcrumbs::{Breadcrumbs, CrumbId},
            checkbox::Checkbox,
            radio_group::RadioId,
            radio_group_widget::{RadioGroup, RadioGroupId},
            range_slider::RangeSlider,
            segmented_control::{Segment, SegmentedControl},
            slider::Slider,
            switch::Switch,
            tab_bar::{TabBar, TabId},
            tooltip_surface::TooltipSurface,
        },
    };

    fn gradients(nodes: &[SceneNode], out: &mut Vec<GradientRectNode>) {
        for node in nodes {
            match node {
                SceneNode::GradientRect(node) => out.push(node.clone()),
                SceneNode::RetainedFragment(node) => gradients(&node.children, out),
                SceneNode::Clip(node) => gradients(&node.children, out),
                SceneNode::Scroll(node) => gradients(&node.children, out),
                SceneNode::Layer(node) => gradients(&node.children, out),
                _ => {}
            }
        }
    }

    fn captions(nodes: &[SceneNode], out: &mut Vec<(String, FontWeight, Color)>) {
        for node in nodes {
            match node {
                SceneNode::Text(label) => out.push((label.text.clone(), label.binding.as_ref().unwrap().face().weight(), label.color)),
                SceneNode::Clip(clip) => captions(&clip.children, out),
                _ => {}
            }
        }
    }

    fn focus_outlines(nodes: &[SceneNode], clip: Option<RectF>, out: &mut Vec<(RectF, Color, f32, RectF)>) {
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(fragment) => focus_outlines(&fragment.children, clip, out),
                SceneNode::Clip(clip) => focus_outlines(&clip.children, Some(clip.rect), out),
                SceneNode::BorderRect(border)
                    if [0x77797b, 0x55585b, 0x86c1dc, 0xd5d8da].map(Color::from_hex).contains(&border.border_color) =>
                {
                    out.push((border.rect, border.border_color, border.border_width, clip.unwrap_or(border.rect)));
                }
                _ => {}
            }
        }
    }

    fn center_marks(nodes: &[SceneNode], out: &mut Vec<(RectF, Color)>) {
        for node in nodes {
            match node {
                SceneNode::RetainedFragment(n) => center_marks(&n.children, out),
                SceneNode::Clip(n) => center_marks(&n.children, out),
                SceneNode::Rect(n) if matches!(n.z_index, 8 | 11) && n.rect.width <= 4.0 => out.push((n.rect, n.color)),
                SceneNode::RoundedRect(n) if matches!(n.z_index, 8 | 11) && n.rect.width <= 4.0 => out.push((n.rect, n.color)),
                _ => {}
            }
        }
    }

    fn outlines(nodes: &[SceneNode], color: Color, out: &mut Vec<RectF>) {
        for node in nodes {
            match node {
                SceneNode::RoundedRect(edge) if edge.color == color => out.push(edge.rect),
                SceneNode::Rect(fill) if fill.color == color => out.push(fill.rect),
                SceneNode::BorderRect(edge) if edge.border_color == color => out.push(edge.rect),
                SceneNode::Clip(clip) => outlines(&clip.children, color, out),
                SceneNode::RetainedFragment(fragment) => outlines(&fragment.children, color, out),
                _ => {}
            }
        }
    }

    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/mechanical-controls/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let (width, height) = (440, 400);
    for (dark, scale) in [false, true]
        .into_iter()
        .flat_map(|dark| [1.0_f32, 1.25, 1.5, 2.0].into_iter().map(move |scale| (dark, scale)))
    {
        let theme = if dark { Theme::dark() } else { Theme::light() };
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("native Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_spacing(10.0).with_padding(EdgeInsets::all(12.0))), None, 0);
        let mut ids = Vec::new();
        for selected in [0, 2, 1] {
            let segments = vec![Segment::new("First"), Segment::new("Disabled").with_enabled(false), Segment::new("Last")];
            ids.push(tree.add_child(root, Box::new(SegmentedControl::new(segments, selected).with_fill_width(true)), None, 0));
        }
        let slider = Slider::new(0.0, 100.0).with_value(42.0);
        let slider = if dark { slider.with_label("Speed").with_value_display() } else { slider };
        ids.push(tree.add_child(root, Box::new(slider), None, 0));
        let row = tree.add_child(root, Box::new(Flex::row().with_spacing(14.0)), None, 0);
        ids.push(tree.add_child(row, Box::new(Checkbox::checked(true).with_label("Checked")), None, 0));
        ids.push(tree.add_child(row, Box::new(Switch::on(true).with_label("On")), None, 1));
        ids.push(tree.add_child(row, Box::new(Switch::on(false).with_label("Off")), None, 2));
        let mut tabs = TabBar::new(tab_bar_sink());
        tabs.set_tabs(&[(TabId(1), "Active tab", true), (TabId(2), "Other tab", true), (TabId(3), "Disabled tab", false)]);
        tabs.set_active_tab(Some(TabId(1)));
        ids.push(tree.add_child(root, Box::new(tabs), None, 0));
        let mut crumbs = Breadcrumbs::new(breadcrumbs_sink());
        crumbs.set_crumbs(&[(CrumbId(1), "Project", true), (CrumbId(2), "Current location", true)]);
        crumbs.set_current_crumb(Some(CrumbId(2)));
        ids.push(tree.add_child(root, Box::new(crumbs), None, 0));
        let range = tree.add_child(root, Box::new(RangeSlider::new(0.0, 100.0, 25.0, 75.0)), None, 0);
        let unchecked = tree.add_child(row, Box::new(Checkbox::new().with_label("Unchecked")), None, 3);
        let mut radios = RadioGroup::with_labeled_options(RadioGroupId(1), &[(RadioId(1), "First option"), (RadioId(2), "Current option")]);
        radios.set_selected(Some(RadioId(2)));
        let radio = tree.add_child(root, Box::new(radios), None, 0);
        let stepper = dark.then(|| {
            let row = tree.add_child(root, Box::new(Flex::row().with_spacing(12.0)), None, 0);
            let modes = vec![Segment::new("Live"), Segment::new("Replay"), Segment::new("Canary")];
            ids.push(tree.add_child(row, Box::new(SegmentedControl::new(modes, 0).with_equal_width(true)), None, 0));
            tree.add_child(row, Box::new(SpinBox::new().with_value(7)), None, 1)
        });
        let mut tooltip = TooltipSurface::new();
        tooltip.set_content(TooltipPayload::Text("Sample tooltip".into()));
        tooltip.set_anchor(Point::new(280.0, 365.0));
        tooltip.set_visible(true);
        // A zero-size TooltipSurface participates directly as an overlay root.
        let mut tooltip_tree = WidgetTree::new();
        let tip = tooltip_tree.create_root(Box::new(tooltip), None, 0);
        let mut tooltip_frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let icons = builtin_registry();
        let mut domains = InteractionDomains::new();
        let frame = frames.frame_with_appearance(
            &mut tree,
            root,
            Constraints::tight(Size::new(width as f32, height as f32)),
            &theme,
            &mut text,
            &icons,
            &domains,
            WindowId::PRIMARY,
        );
        assert!(frame.scene_built && !frame.needs_next_frame);
        let tooltip_frame = tooltip_frames.frame(&mut tooltip_tree, tip, Constraints::tight(Size::new(width as f32, height as f32)), &theme, &mut text, &icons);
        assert!(tooltip_frame.scene_built);
        let tooltip_scene = tooltip_frame.scene_root;
        let geometry = ids.iter().map(|id| tree.get_absolute_paint_rect(*id).unwrap()).collect::<Vec<_>>();
        let locals = ids
            .iter()
            .map(|id| frames.local_fragment(tree.widget_id_for_node(*id).unwrap()).unwrap())
            .collect::<Vec<_>>();
        let mut labels = Vec::new();
        captions(&locals[0], &mut labels);
        captions(&locals[7], &mut labels);
        captions(&locals[8], &mut labels);
        for (caption, weight, color) in [
            (
                "First",
                if dark { FontWeight::SemiBold } else { FontWeight::Regular },
                if dark { theme.colors.typography.inverse } else { theme.colors.controls.text },
            ),
            ("Last", FontWeight::Regular, theme.colors.typography.primary),
            ("Disabled", FontWeight::Regular, theme.disabled_control_ink()),
            ("Active tab", if dark { FontWeight::SemiBold } else { FontWeight::Regular }, theme.colors.typography.primary),
            ("Other tab", FontWeight::Regular, theme.colors.typography.primary),
            ("Disabled tab", FontWeight::Regular, theme.colors.typography.muted),
            ("Current location", if dark { FontWeight::SemiBold } else { FontWeight::Medium }, theme.colors.typography.primary),
            ("Project", FontWeight::Regular, theme.colors.typography.primary),
        ] {
            assert!(labels.contains(&(caption.into(), weight, color.into())), "{caption}: {labels:?}");
        }
        let mut painted = Vec::new();
        gradients(&frame.scene_root, &mut painted);
        let mut scene = SceneGraph::new();
        scene.clear_color = theme.colors.surfaces.base0.into();
        scene.root = frame.scene_root;
        scene.root.extend_from_slice(&tooltip_scene);
        let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
        let physical_width = (width as f32 * scale) as usize;
        let physical_height = (height as f32 * scale) as usize;
        let name = if dark { "dark" } else { "light" };
        let save_readback = |suffix: &str, pixels: &[u8]| {
            let mut ppm = format!("P6\n{physical_width} {physical_height}\n255\n").into_bytes();
            for pixel in pixels.chunks_exact(4) {
                ppm.extend_from_slice(&pixel[..3]);
            }
            std::fs::write(output.join(format!("{name}-{scale}x{suffix}.ppm")), ppm).unwrap();
        };
        save_readback("", &rgba);
        let pixel = |x: f32, y: f32| {
            let offset = (((y * scale).floor() as usize) * physical_width + (x * scale).floor() as usize) * 4;
            <[u8; 4]>::try_from(&rgba[offset..offset + 4]).unwrap()
        };
        let check = geometry[4];
        let geom = &theme.geometry.checkbox;
        let check_top = check.center().y - geom.size * 0.5;
        let mut white = false;
        let mut antialiased = false;
        for y in ((check_top + 2.0) * scale).ceil() as usize..((check_top + geom.size - 2.0) * scale).floor() as usize {
            for x in ((check.x + 2.0) * scale).ceil() as usize..((check.x + geom.size - 2.0) * scale).floor() as usize {
                let red = rgba[(y * physical_width + x) * 4];
                white |= red == if dark { 21 } else { 255 };
                antialiased |= if dark { (22..185).contains(&red) } else { (150..245).contains(&red) };
            }
        }
        assert!(white && antialiased, "{scale}x: checkmark needs an opaque core and subpixel coverage");
        let selected = painted
            .iter()
            .filter(|node| {
                node.z_index == LAYER_CONTENT + 1
                    && geometry[..3].iter().any(|rect| {
                        if dark {
                            let y = crate::core::math::snap_to_physical(rect.y, scale);
                            node.rect.y == y && node.rect.height == crate::core::math::snap_to_physical(rect.bottom(), scale) - y
                        } else {
                            rect.y == node.rect.y && rect.height == node.rect.height
                        }
                    })
            })
            .collect::<Vec<_>>();
        assert_eq!(selected.len(), 3);
        for (index, selected) in selected.into_iter().enumerate() {
            let rect = selected.rect;
            assert_eq!(selected.radius, 0.0, "the admitted asymmetric clip owns the end silhouette");
            let top = pixel(rect.x + rect.width * 0.5, rect.y + 2.0);
            let bottom = pixel(rect.x + rect.width * 0.5, rect.bottom() - if dark { 4.0 } else { 3.0 });
            if dark {
                for sample in [top, bottom] {
                    let target = if index == 2 { [45_u8, 47, 49] } else { [91_u8, 98, 104] };
                    assert!(
                        sample[..3].iter().zip(target).all(|(value, expected)| value.abs_diff(expected) <= 1),
                        "flat selected segment {index} at {scale}x: {sample:?}"
                    );
                }
                let marker = if index == 2 { [123, 127, 131, 255] } else { [213, 216, 218, 255] };
                assert_eq!(pixel(rect.center().x, rect.bottom() - 2.0), marker, "a distinct bottom bar for the selected segment");
            } else {
                assert!(top[2] > top[0] && bottom[2] > bottom[0], "blue selected segment {index}");
                assert_ne!(top, bottom, "the actual selected gradient remains visible");
            }
            let rounded_x = if index == 0 { rect.x } else { rect.right() - 1.0 / scale };
            if index < 2 {
                let rounded = pixel(rounded_x, rect.y);
                let square_x = if index == 0 { rect.right() - 1.0 / scale } else { rect.x };
                assert_ne!(rounded, pixel(square_x, rect.y), "only the exterior end is rounded");
            }
        }
        let thumb = if dark {
            let mut fills = Vec::new();
            outlines(&locals[3], Color::from_hex(0xd5d8da), &mut fills);
            assert_eq!(fills.len(), 1);
            assert_eq!((fills[0].width, fills[0].height), (8.0, 16.0));
            fills[0]
        } else {
            painted.iter().find(|node| node.z_index == 6 && node.rect.width == node.rect.height && node.gradient.stops.len() == 2).unwrap().rect
        };
        let shadow = pixel(thumb.center().x, thumb.bottom() + 0.75);
        let background = pixel(thumb.center().x + thumb.width * 2.0, thumb.bottom() + 0.75);
        if dark {
            assert_eq!(shadow, background, "no exterior shadow on the stock Dark thumb");
        } else {
            assert!(shadow[..3].iter().zip(&background[..3]).all(|(a, b)| a < b), "real drop-shadow coverage beyond the resting thumb");
        }
        if dark {
            let has_ramp = |nodes: &[SceneNode], start, end| {
                let mut ramps = Vec::new();
                gradients(nodes, &mut ramps);
                let matches_color = |actual: crate::core::paint::Color, expected| {
                    // Settled selector ramps are still evaluated via linear interpolation.
                    let expected = crate::core::paint::Color::from_hex(expected);
                    (actual.r - expected.r).abs() <= f32::EPSILON
                        && (actual.g - expected.g).abs() <= f32::EPSILON
                        && (actual.b - expected.b).abs() <= f32::EPSILON
                        && actual.a == expected.a
                };
                ramps.iter().any(|ramp| {
                    matches_color(ramp.gradient.stops.first().unwrap().color, start) && matches_color(ramp.gradient.stops.last().unwrap().color, end)
                })
            };
            assert!(has_ramp(&locals[0], 0x3b3d40, 0x3b3d40));
            assert!(has_ramp(&locals[0], 0x5b6268, 0x5b6268));
            assert!(has_ramp(&locals[4], 0xbcc1c5, 0xbcc1c5));
            assert!(has_ramp(&locals[5], 0xbcc1c5, 0xbcc1c5));
            assert!(has_ramp(&locals[6], 0x17181a, 0x17181a));
            assert!(has_ramp(&locals[8], 0x2a2c2e, 0x2a2c2e));
            assert!(has_ramp(&tooltip_scene, 0x17181a, 0x17181a));

            // SPEC-HAL-012 INV-012-FIELD-CAPTION-INK. Both strings are
            // produced by the mounted Slider in the measured control row.
            let mut field = Vec::new();
            captions(&locals[3], &mut field);
            for (name, ink) in [("Speed", 0xa6aaae), ("42.0", 0xe3e5e7)] {
                assert!(field.iter().any(|(s, _, color)| s == name && *color == Color::from_hex(ink)), "{field:?}");
            }

            // SPEC-HAL-012 INV-012-GRAPHITE-MICROCONTRAST. Sample the
            // unselected square and round indicators over their real backing.
            for id in [unchecked, radio] {
                let mut contours = Vec::new();
                let fragment = frames.local_fragment(tree.widget_id_for_node(id).unwrap()).unwrap();
                assert!(has_ramp(&fragment, 0x17181a, 0x17181a));
                outlines(&fragment, Color::from_hex(0x7a7e82), &mut contours);
                let indicator = contours.first().expect("unselected indicator contour");
                let center = indicator.center();
                let face = pixel(center.x, center.y);
                assert!(face.iter().zip([23, 24, 26, 255]).all(|(value, expected)| value.abs_diff(expected) <= 1), "{scale}x {face:?}");
                let edge = pixel(center.x, indicator.y + 0.5 / scale);
                assert!(edge[0].abs_diff(122) <= 2, "{scale}x {indicator:?} {edge:?}");
            }
            // SPEC-HAL-012 INV-012-GRAPHITE-THUMB. Check the actual thumb, edge
            // and inactive track separately from the active extent.
            let mut tracks = Vec::new();
            outlines(&locals[3], Color::from_hex(0x45484b), &mut tracks);
            let track = tracks[0];
            assert_eq!(track.height, 4.0);
            assert_eq!(pixel(track.right() - track.height, track.center().y), [21, 22, 23, 255]);
            for id in [ids[3], range] {
                let fragment = frames.local_fragment(tree.widget_id_for_node(id).unwrap()).unwrap();
                let admitted_height = tree.get_absolute_paint_rect(id).unwrap().height.min(16.0);
                for color in [0xd5d8da, 0x9a9fa3] {
                    let mut fills = Vec::new();
                    outlines(&fragment, Color::from_hex(color), &mut fills);
                    assert!(!fills.is_empty(), "flat stock thumb and filled extent");
                    for fill in fills {
                        let expected = if color == 0x9a9fa3 { [154, 159, 163, 255] } else { [213, 216, 218, 255] };
                        assert_eq!(pixel(fill.center().x, fill.center().y), expected);
                        if color == 0xd5d8da {
                            assert!((fill.width - 8.0).abs() < 0.001);
                            assert!((fill.height - admitted_height).abs() < 0.001);
                            // Probe whole pixels on both sides. A pixel centered on
                            // the exact silhouette edge can belong to the thumb.
                            let physical_top = fill.y * scale;
                            let inside = pixel(fill.center().x, (physical_top.ceil() + 0.5) / scale);
                            let contour = pixel(fill.center().x, (physical_top.floor() - 0.5) / scale);
                            assert_eq!(inside, expected);
                            assert!(contour[0].abs_diff(17) <= 2, "{scale}x {fill:?} {contour:?}");
                        }
                    }
                }
            }
        }
        let tabs = geometry[7];
        let px = 1.0 / scale;
        let [SceneNode::Clip(strip)] = locals[7].as_ref() else {
            panic!("clipped tab strip")
        };
        let recipe = theme.tab_bar_recipe().unwrap();
        if dark {
            assert_eq!(recipe.selected.edge, crate::core::paint::Color::from_hex(0x3a3c3f));
            assert_eq!(recipe.boundary, crate::core::paint::Color::from_hex(0x2c2e30));
        }
        let mut faces = Vec::new();
        let mut inactive_surfaces = 0;
        let mut bevels = 0;
        for node in &strip.children {
            let SceneNode::Clip(clip) = node else { continue };
            let corners = clip.rounded.unwrap();
            assert_eq!((corners.bl, corners.br), (0.0, 0.0));
            assert_eq!(corners.tl, corners.tr);
            match clip.children.as_slice() {
                [SceneNode::Rect(edge)] if edge.z_index == LAYER_CONTENT + 2 => {
                    assert_eq!(edge.rect, clip.rect);
                    assert!(corners.tl > 0.0);
                    let color = if faces.is_empty() { recipe.selected.edge } else { recipe.inactive.edge };
                    assert_eq!(edge.color, color.into());
                    faces.push(clip.rect);
                }
                [SceneNode::GradientRect(gradient)]
                    if gradient.gradient == recipe.inactive.face || recipe.disabled.as_ref().is_some_and(|s| gradient.gradient == s.face) =>
                {
                    if dark && faces.len() == 3 {
                        assert_eq!(gradient.gradient, recipe.disabled.as_ref().unwrap().face);
                    }
                    inactive_surfaces += 1;
                    assert_eq!(clip.rect, gradient.rect);
                    assert!((clip.rect.x - faces.last().unwrap().x - px).abs() < 0.001);
                }
                [SceneNode::GradientRect(side), SceneNode::GradientRect(top)] => {
                    bevels += 1;
                    assert_eq!(side.gradient, recipe.selected_bevel);
                    assert_eq!(top.gradient, recipe.selected_upper_light);
                    if dark {
                        assert!((side.rect.x - clip.rect.x - px).abs() < 0.001);
                        assert!((clip.rect.right() - side.rect.right() - px).abs() < 0.001);
                        assert!((side.rect.y - clip.rect.y - px).abs() < 0.001);
                        assert!((top.rect.height - px).abs() < 0.001);
                    } else {
                        assert_eq!(clip.rect, side.rect);
                    }
                    assert_eq!(top.rect.y, side.rect.y);
                    assert!(top.rect.bottom() < clip.rect.bottom());
                }
                _ => {}
            }
        }
        assert_eq!((faces.len(), inactive_surfaces, bevels), (3, 2, usize::from(!dark)));
        let selected = faces[0];
        let neighbor = faces[1];
        let bevel_width = if dark { px } else { (1.5 * scale).round().max(1.0) * px };
        let in_band = px + bevel_width - px * 0.5;
        let y = selected.center().y;
        let left = pixel(selected.x + in_band, y)[0];
        let right = pixel(selected.right() - in_band, y)[0];
        let top = selected.y + px + 0.5 * bevel_width;
        let base = selected.bottom() - 3.0 * px;
        if dark {
            assert_eq!(left, right, "{scale}x: the tab uses a flat body");
            let mut bars = Vec::new();
            outlines(&locals[7], Color::from_hex(0xd5d8da), &mut bars);
            let [bar] = bars.as_slice() else { panic!("one top selection bar at {scale}x") };
            let height = crate::core::math::snap_to_physical(2.0, scale);
            assert_eq!(*bar, RectF::new(selected.x, selected.y, selected.width, height));
            let x = bar.center().x;
            let body = pixel(x, bar.bottom() + px);
            assert_eq!(body, [38, 40, 42, 255]);
            // The outside contour is antialiased. The inside edge reaches the flat selection ink.
            assert!(pixel(x, bar.y + 0.5 * px)[0] >= 2 * body[0], "{scale}x: the bar reaches the clipped top");
            assert_eq!(pixel(x, bar.bottom() - 0.5 * px), [213, 216, 218, 255]);
        } else {
            assert!(left > right + 35, "{name} {scale}x: directional bevel must be visible in the actual edge pixels");
            assert!(pixel(selected.center().x, top)[0] > pixel(selected.center().x, base)[0] + 8, "{scale}x: the upper edge must catch the light");
        }
        let neutral_top = neighbor.y + 3.0_f32.max(2.5 * px);
        assert!(
            pixel(neighbor.center().x, neutral_top)[0].abs_diff(pixel(neighbor.center().x, base)[0]) <= 8,
            "{scale}x: inactive faces must remain a quiet plane"
        );
        if !dark {
            for face in &faces {
                assert!(pixel(face.center().x, face.bottom() - px * 0.5)[0] > 0xc0, "the face meets the rail without a bottom lip at {scale}x");
            }
        }
        for pair in faces.windows(2) {
            let [left, right] = pair else { unreachable!() };
            assert!(((right.x - left.right()) * scale).abs() < 0.001);
        }
        let tooltip_x = 286.0;
        let tooltip_edge = if dark { [0x4b, 0x4e, 0x51, 0xff] } else { [0xae, 0xb1, 0xb3, 0xff] };
        assert_eq!(pixel(tooltip_x, 365.0 + 0.5 / scale), tooltip_edge);
        let rail_pixel = if dark { [0x2c, 0x2e, 0x30, 0xff] } else { [0xb5, 0xb9, 0xbc, 0xff] };
        let bottom = (tabs.bottom() * scale).round();
        assert!(strip.children.iter().any(|node| matches!(node, SceneNode::Rect(boundary)
            if boundary.color == recipe.boundary.into()
                && (boundary.rect.height * scale - 1.0).abs() < 0.001
                && (boundary.rect.bottom() * scale - bottom).abs() < 0.001)));
        let divider = (bottom - 0.5) / scale;
        // A pixel centered on the strip's fractional clip boundary is excluded.
        if divider < tabs.bottom() {
            assert_eq!(pixel(tabs.right() - 3.0, divider), rail_pixel);
            for face in &faces {
                assert!((face.bottom() - (bottom - 1.0) / scale).abs() < 0.001);
                for x in [face.center().x, face.right() - px * 0.5] {
                    assert_eq!(pixel(x, divider), rail_pixel, "one shared rail at {scale}x");
                }
            }
        }
        let blue = [0x32, 0x99, 0xde, 0xff];
        let tab_x = tabs.x + 8.0;
        let column = (1..=8).map(|row| pixel(tab_x, (bottom - row as f32 + 0.5) / scale)).collect::<Vec<_>>();
        assert!(!column.contains(&blue), "{scale}x: {column:?}");
        let clean = frames.frame_with_appearance(
            &mut tree,
            root,
            Constraints::tight(Size::new(width as f32, height as f32)),
            &theme,
            &mut text,
            &icons,
            &domains,
            WindowId::PRIMARY,
        );
        assert!(!clean.scene_built && !clean.needs_next_frame);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(tree.get_absolute_paint_rect(*id), Some(geometry[i]));
            assert!(std::sync::Arc::ptr_eq(&locals[i], &frames.local_fragment(tree.widget_id_for_node(*id).unwrap()).unwrap()));
        }

        let mut router = EventRouter::new();
        let outside_clip_unchanged = |before: &[u8], after: &[u8], clip: RectF| {
            let mut changed = 0;
            for (i, (a, b)) in before.chunks_exact(4).zip(after.chunks_exact(4)).enumerate() {
                if a != b {
                    changed += 1;
                    let x = ((i % physical_width) as f32 + 0.5) / scale;
                    let y = ((i / physical_width) as f32 + 0.5) / scale;
                    assert!(clip.contains(Point::new(x, y)), "unexpected pixel change at {x},{y}, cue {clip:?}");
                }
            }
            assert!(changed > 0, "the admitted focus cue must actually be visible");
        };
        let render = |renderer: &mut _, frame: crate::core::app::RetainedSceneTestFrame| {
            let mut scene = SceneGraph::new();
            scene.clear_color = theme.colors.surfaces.base0.into();
            scene.root = frame.scene_root;
            scene.root.extend_from_slice(&tooltip_scene);
            render_scene_at_scale(renderer, &compositor, surface, scene, scale)
        };
        let make_frame = |frames: &mut RetainedSceneTestHarness, tree: &mut WidgetTree, domains: &InteractionDomains, text: &mut FontManagerTextEngine| {
            frames.frame_with_appearance(
                tree,
                root,
                Constraints::tight(Size::new(width as f32, height as f32)),
                &theme,
                text,
                &icons,
                domains,
                WindowId::PRIMARY,
            )
        };
        if let Some(stepper) = stepper {
            // SPEC-HAL-012 INV-012-GRAPHITE-FACTS/THUMB. Route real moves with the
            // retained frame's Timeline so a missing terminal sample cannot hide
            // behind the no-animation fallback (SPEC-HAL-021 ANIM-INV-4/5).
            let controls = [ids[3], range, stepper];
            let mut bindings = BindingRegistry::new();
            for (index, node) in controls.into_iter().enumerate() {
                let owner = tree.widget_id_for_node(node).unwrap();
                let bounds = tree.get_absolute_paint_rect(node).unwrap();
                let peers = controls
                    .into_iter()
                    .chain([ids[0]])
                    .filter(|id| *id != node)
                    .map(|id| {
                        let id = tree.widget_id_for_node(id).unwrap();
                        (id, frames.local_fragment(id).unwrap())
                    })
                    .collect::<Vec<_>>();
                let (points, rest, hot) = if node == stepper {
                    let x = bounds.right() - 3.0;
                    let y = ((bounds.y * scale).round() + 4.5) / scale;
                    (vec![Point::new(x, y)], [48, 50, 52, 255], [71, 74, 77, 255])
                } else {
                    let mut disks = Vec::new();
                    outlines(&frames.local_fragment(owner).unwrap(), Color::from_hex(0xd5d8da), &mut disks);
                    assert_eq!(disks.len(), if node == range { 2 } else { 1 });
                    (disks.into_iter().map(|r| r.center()).collect(), [213, 216, 218, 255], [240, 242, 243, 255])
                };
                let colors = |pixels: &[u8]| {
                    points
                        .iter()
                        .map(|p| {
                            let i = ((p.y * scale).floor() as usize * physical_width + (p.x * scale).floor() as usize) * 4;
                            <[u8; 4]>::try_from(&pixels[i..i + 4]).unwrap()
                        })
                        .collect::<Vec<_>>()
                };
                let enter = Some(points[0]);
                let leave = Some(Point::new(-1.0, -1.0));
                let base = index as f64 + 1.0;
                let mut step = |frames: &mut RetainedSceneTestHarness, ms: u32, motion: Option<Point>| {
                    frames.advance_transition_time(base + f64::from(ms) / 1000.0);
                    if let Some(pos) = motion {
                        router.route_input_event(
                            &mut tree,
                            FusedInputEvent::PointerMove {
                                window_id: WindowId::PRIMARY,
                                time: Instant::now(),
                                pos,
                                delta: (0.0, 0.0),
                                device: PointerDevice::Mouse,
                                buttons: PointerButtonsState::default(),
                            },
                            Some(root),
                            &mut text,
                            Some(frames.animation_context()),
                            domains.primary_state_mut(),
                            &mut bindings,
                        );
                        assert_eq!(router.hovered(domains.primary_state()), (motion == enter).then_some(owner));
                        assert!(tree.node(node).unwrap().widget().needs_update(), "expected an admitted hover transition");
                    }
                    let frame = make_frame(frames, &mut tree, &domains, &mut text);
                    assert_eq!(tree.get_absolute_paint_rect(node), Some(bounds));
                    for (peer, local) in &peers {
                        assert!(Arc::ptr_eq(local, &frames.local_fragment(*peer).unwrap()), "hover repainted peer {peer:?}");
                    }
                    if !frame.scene_built {
                        assert!(!frame.needs_next_frame && !tree.node(node).unwrap().widget().needs_update());
                    }
                    frame
                };

                assert_eq!(colors(&rgba), vec![rest; points.len()]);
                step(&mut frames, 0, enter);
                let rising = render(&mut renderer, step(&mut frames, 40, None));
                assert!(colors(&rising).iter().all(|c| rest[0] < c[0] && c[0] < hot[0]));
                let settled = render(&mut renderer, step(&mut frames, 100, None));
                assert_eq!(colors(&settled), vec![hot; points.len()]);
                if node == stepper {
                    let other = Point::new(points[0].x, bounds.y + bounds.height * 0.75);
                    let i = ((other.y * scale).floor() as usize * physical_width + (other.x * scale).floor() as usize) * 4;
                    assert_eq!(&settled[i..i + 4], &rest, "hover paints only the targeted stepper half");
                }
                assert!(!step(&mut frames, 120, None).scene_built);

                // Reverse during the fade. Neither the old target nor its last
                // intermediate value may overwrite the new hover.
                step(&mut frames, 140, leave);
                let falling = render(&mut renderer, step(&mut frames, 180, None));
                assert!(colors(&falling).iter().all(|c| rest[0] < c[0] && c[0] < hot[0]));
                step(&mut frames, 190, enter);
                assert!(render(&mut renderer, step(&mut frames, 290, None)) == settled, "reversal changed the settled frame");

                step(&mut frames, 300, leave);
                step(&mut frames, 340, None);
                // The completion frame passes without a widget sample. At the
                // next admitted Update the handle is Missing, not Completed.
                frames.advance_transition_time(base + 0.400);
                let restored = render(&mut renderer, step(&mut frames, 430, None));
                assert_eq!(colors(&restored), vec![rest; points.len()]);
                assert!(restored == rgba, "leaving must restore the whole idle frame");
                assert!(!step(&mut frames, 500, None).scene_built);
            }
        }
        if dark {
            // SPEC-HAL-012 INV-012-DESKTOP-CONTROLS. Check the selection bar,
            // neighboring hover and single shared seam inside the same strip.
            let strip = *geometry.last().unwrap();
            let stride = (strip.width + theme.geometry.segmented_control.separator_width) / 3.0;
            let live = strip.center().x - stride;
            let replay = strip.center().x;
            let canary = replay + stride;
            let top = (strip.y * scale).round() as usize;
            let bottom = (strip.bottom() * scale).round() as usize;
            let mut separators = Vec::new();
            outlines(locals.last().unwrap(), Color::from_hex(0x45484b), &mut separators);
            separators.retain(|r| r.width == theme.geometry.segmented_control.separator_width && r.height < strip.height);
            assert_eq!(separators.len(), 2);
            for separator in separators {
                assert_eq!(pixel(separator.center().x, separator.center().y), [69, 72, 75, 255]);
            }
            let check_strip = |pixels: &[u8], hovered: bool| {
                let rgb = |x: f32, row: usize| {
                    let i = (row * physical_width + (x * scale).floor() as usize) * 4;
                    &pixels[i..i + 3]
                };
                let at_depth = |depth: f32| (depth * scale).floor() as usize;
                let inner = top + at_depth(3.0);
                assert_eq!(rgb(live, inner), [91, 98, 104], "{scale}x flat selected face");
                assert_eq!(rgb(live, bottom - at_depth(2.0)), [213, 216, 218], "{scale}x Live selection marker");
                for x in [replay, canary] {
                    let face = if hovered && x == replay { [71, 74, 77] } else { [59, 61, 64] };
                    assert_eq!(rgb(x, top), [69, 72, 75], "{scale}x common outer frame");
                    assert_eq!(rgb(x, inner), face, "{scale}x flat face");
                }
            };
            check_strip(&rgba, false);
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            let mut fusion = InputFusion::new();
            for (position, hovered) in [(strip.center(), true), (Point::new(1.0, 1.0), false)] {
                dispatch_physical_raw(
                    &mut app,
                    &mut tree,
                    &mut router,
                    domains.primary_state_mut(),
                    &mut fusion,
                    &mut text,
                    RawInputEvent::PointerMoved {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        device: PointerDevice::Mouse,
                        position,
                        delta: (0.0, 0.0),
                    },
                );
                let frame = make_frame(&mut frames, &mut tree, &domains, &mut text);
                check_strip(&render(&mut renderer, frame), hovered);
                assert_eq!(tree.get_absolute_paint_rect(*ids.last().unwrap()), Some(strip));
            }
        }
        if scale == 1.25 {
            let owner = tree.widget_id_for_node(ids[7]).unwrap();
            router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
            router.route_input_event(
                &mut tree,
                FusedInputEvent::KeyDown {
                    window_id:    WindowId::PRIMARY,
                    time:         Instant::now(),
                    key_code:     KeyCode::Right,
                    physical_key: PhysicalKeyCode::ArrowRight,
                    reservation:  None,
                    modifiers:    Default::default(),
                    repeat:       false,
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut BindingRegistry::new(),
            );
            let focused = make_frame(&mut frames, &mut tree, &domains, &mut text);
            let mut marks = Vec::new();
            if dark {
                let mut cues = Vec::new();
                focus_outlines(&frames.local_fragment(owner).unwrap(), None, &mut cues);
                assert_eq!(cues.len(), 1);
                assert_eq!(cues[0].2, theme.focus_ring.focused_width);
                let expected = faces[1].expand(-px - 1.0);
                assert!((cues[0].0.x - expected.x).abs() < 0.001 && (cues[0].0.y - expected.y).abs() < 0.001);
                assert!((cues[0].0.width - expected.width).abs() < 0.001 && (cues[0].0.height - expected.height).abs() < 0.001);
                marks.push(cues[0].0);
            } else {
                outlines(&frames.local_fragment(owner).unwrap(), Color::from_hex(0x505457), &mut marks);
            }
            assert_eq!(marks.len(), 1);
            assert!(faces[1].contains(marks[0].center()));
            outside_clip_unchanged(&rgba, &render(&mut renderer, focused), marks[0]);
            router.clear_focus(&mut tree, domains.primary_state_mut());
            let blurred = make_frame(&mut frames, &mut tree, &domains, &mut text);
            assert_eq!(render(&mut renderer, blurred), rgba, "selection persists without focus");
        }
        let mut cases = vec![(ids[3], true), (range, true), (ids[4], false), (unchecked, false), (radio, false)];
        if scale == 1.25 {
            cases.extend([ids[5], ids[6]].map(|id| (id, false)));
        }
        for (node, capture) in cases {
            let owner = tree.widget_id_for_node(node).unwrap();
            router.request_focus_for_widget(&mut tree, owner, domains.primary_state_mut());
            let focused = make_frame(&mut frames, &mut tree, &domains, &mut text);
            if node == ids[3] || node == range {
                let expected = if dark { [0x11, 0x12, 0x13] } else { [0xa6, 0xa9, 0xab] };
                let marks_for = |frames: &RetainedSceneTestHarness| {
                    let mut marks = Vec::new();
                    center_marks(&frames.local_fragment(owner).unwrap(), &mut marks);
                    assert_eq!(marks.len(), 1);
                    marks[0]
                };
                let thumbs_for = |frames: &RetainedSceneTestHarness| {
                    let fragment = frames.local_fragment(owner).unwrap();
                    if dark {
                        let mut thumbs = Vec::new();
                        visit_scene_nodes(&fragment, &mut |node| {
                            if let SceneNode::Rect(rect) = node
                                && matches!(rect.z_index, 6 | 9)
                                && (rect.rect.width - 8.0).abs() < 0.001
                            {
                                thumbs.push(rect.rect);
                            }
                        });
                        thumbs.sort_by(|a, b| a.x.total_cmp(&b.x));
                        return thumbs;
                    }
                    let mut ramps = Vec::new();
                    gradients(&frames.local_fragment(owner).unwrap(), &mut ramps);
                    let mut thumbs = ramps
                        .iter()
                        .filter(|n| matches!(n.z_index, 6 | 9) && n.gradient.stops.len() == 2 && n.rect.width == n.rect.height)
                        .map(|n| n.rect)
                        .collect::<Vec<_>>();
                    thumbs.sort_by(|a, b| a.x.total_cmp(&b.x));
                    thumbs
                };
                let check_pixel = |pixels: &[u8], mark: RectF| {
                    let center = mark.center();
                    let i = (((center.y * scale).floor() as usize) * physical_width + (center.x * scale).floor() as usize) * 4;
                    assert!(
                        pixels[i..i + 3].iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
                        "{name} {scale}x actual center mark {:?}",
                        &pixels[i..i + 3]
                    );
                };
                let (mark, color) = marks_for(&frames);
                let thumbs = thumbs_for(&frames);
                let same_center = |mark: RectF, thumb: RectF| {
                    // Rect center arithmetic may differ by one f32 ULP; physical identity cannot.
                    assert!((mark.center().x - thumb.center().x).abs() < 0.0001);
                    assert!((mark.center().y - thumb.center().y).abs() < 0.0001);
                    for (a, b) in [(mark.center().x, thumb.center().x), (mark.center().y, thumb.center().y)] {
                        assert_eq!((a * scale).round(), (b * scale).round());
                    }
                };
                same_center(mark, thumbs[0]);
                assert_eq!(mark.width, 4.0_f32.min(thumbs[0].width * 0.25));
                assert_eq!(color, Color::from_hex(if dark { 0x111213 } else { 0xa6a9ab }));
                let focused_pixels = render(&mut renderer, focused);
                check_pixel(&focused_pixels, mark);
                if dark {
                    if scale == 1.0 && node == ids[3] {
                        save_readback("-slider-focus", &focused_pixels);
                    }
                    let mut cues = Vec::new();
                    focus_outlines(&frames.local_fragment(owner).unwrap(), None, &mut cues);
                    assert_eq!(cues.len(), 1);
                    assert_eq!(cues[0].2, theme.focus_ring.focused_width);
                    assert!(cues[0].0.contains(mark.center()));
                    outside_clip_unchanged(&rgba, &focused_pixels, cues[0].0);
                } else {
                    outside_clip_unchanged(&rgba, &focused_pixels, mark.expand(1.0 / scale));
                }
                let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
                let mut fusion = InputFusion::new();
                let key = |app: &mut AppRoot,
                           tree: &mut WidgetTree,
                           router: &mut EventRouter,
                           domains: &mut InteractionDomains,
                           text: &mut FontManagerTextEngine,
                           fusion: &mut InputFusion,
                           code,
                           physical| {
                    for state in [KeyState::Down, KeyState::Up] {
                        dispatch_physical_raw(
                            app,
                            tree,
                            router,
                            domains.primary_state_mut(),
                            fusion,
                            text,
                            RawInputEvent::Key {
                                window_id: WindowId::PRIMARY,
                                time: Instant::now(),
                                key_code: code,
                                physical_key: physical,
                                reservation: None,
                                state,
                                repeat: false,
                                modifiers: Default::default(),
                            },
                        );
                    }
                };
                key(&mut app, &mut tree, &mut router, &mut domains, &mut text, &mut fusion, KeyCode::Enter, PhysicalKeyCode::Enter);
                assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
                let captured = make_frame(&mut frames, &mut tree, &domains, &mut text);
                assert_eq!(marks_for(&frames), (mark, color));
                if dark {
                    assert_eq!(thumbs_for(&frames), thumbs, "Capture retains endpoint bounds");
                    let mut cues = Vec::new();
                    focus_outlines(&captured.scene_root, None, &mut cues);
                    assert_eq!(cues.len(), 1);
                    assert_eq!(cues[0].1, Color::from_hex(0xd5d8da));
                    assert_eq!(cues[0].2, theme.focus_ring.captured_width);
                    let captured_pixels = render(&mut renderer, captured);
                    check_pixel(&captured_pixels, mark);
                    if scale == 2.0 && node == range {
                        save_readback("-range-capture", &captured_pixels);
                    }
                    assert_ne!(captured_pixels, focused_pixels, "Capture keeps its own ink and width");
                    outside_clip_unchanged(&focused_pixels, &captured_pixels, cues[0].0);
                } else {
                    assert_eq!(render(&mut renderer, captured), focused_pixels, "Capture does not change thumb or mark material");
                }
                if node == range {
                    for endpoint in [1, 0] {
                        let point = thumbs_for(&frames)[endpoint].center();
                        for state in [RawButtonState::Pressed, RawButtonState::Released] {
                            dispatch_physical_raw(
                                &mut app,
                                &mut tree,
                                &mut router,
                                domains.primary_state_mut(),
                                &mut fusion,
                                &mut text,
                                RawInputEvent::PointerButton {
                                    window_id: WindowId::PRIMARY,
                                    time: Instant::now(),
                                    device: PointerDevice::Mouse,
                                    button: PointerButton::Primary,
                                    state,
                                    position: point,
                                },
                            );
                            let frame = make_frame(&mut frames, &mut tree, &domains, &mut text);
                            let (mark, _) = marks_for(&frames);
                            same_center(mark, thumbs_for(&frames)[endpoint]);
                            let pixels = render(&mut renderer, frame);
                            check_pixel(&pixels, mark);
                        }
                    }
                }
                key(&mut app, &mut tree, &mut router, &mut domains, &mut text, &mut fusion, KeyCode::Escape, PhysicalKeyCode::Escape);
                assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
                make_frame(&mut frames, &mut tree, &domains, &mut text);
                let _ = marks_for(&frames);
                key(&mut app, &mut tree, &mut router, &mut domains, &mut text, &mut fusion, KeyCode::Escape, PhysicalKeyCode::Escape);
                let dismissed = make_frame(&mut frames, &mut tree, &domains, &mut text);
                let mut marks = Vec::new();
                center_marks(&frames.local_fragment(owner).unwrap(), &mut marks);
                assert!(marks.is_empty());
                let dismissed_pixels = render(&mut renderer, dismissed);
                if dark && node == range {
                    // The last physical release still hovers the first endpoint.
                    // SPEC-HAL-012 INV-012-GRAPHITE-THUMB changes ink, not bounds.
                    assert_eq!(thumbs_for(&frames), thumbs);
                    let center = thumbs[0].center();
                    let i = (((center.y * scale).floor() as usize) * physical_width + (center.x * scale).floor() as usize) * 4;
                    assert_eq!(&dismissed_pixels[i..i + 4], &[240, 242, 243, 255], "{scale}x hovered thumb");
                }
                let quiet = make_frame(&mut frames, &mut tree, &domains, &mut text);
                assert!(!quiet.scene_built && !quiet.needs_next_frame);
                router.clear_focus(&mut tree, domains.primary_state_mut());
                if node == range {
                    // Leave the range before comparing another control's cue to the idle scene.
                    dispatch_physical_raw(
                        &mut app,
                        &mut tree,
                        &mut router,
                        domains.primary_state_mut(),
                        &mut fusion,
                        &mut text,
                        RawInputEvent::PointerMoved {
                            window_id: WindowId::PRIMARY,
                            time:      Instant::now(),
                            device:    PointerDevice::Mouse,
                            position:  Point::new(1.0, 1.0),
                            delta:     (0.0, 0.0),
                        },
                    );
                }
                make_frame(&mut frames, &mut tree, &domains, &mut text);
                continue;
            }
            let mut marks = Vec::new();
            focus_outlines(&focused.scene_root, None, &mut marks);
            assert_eq!(marks.len(), 1);
            let (indicator, color, focus_width, clip) = marks[0];
            assert_eq!(color, Color::from_hex(if dark { 0x86c1dc } else { 0x77797b }));
            assert!((focus_width - if dark { 2.0 } else { 1.0 / scale }).abs() < 0.001);
            assert_eq!(clip, indicator);
            let focus_pixels = render(&mut renderer, focused);
            outside_clip_unchanged(&rgba, &focus_pixels, indicator);
            let column = (indicator.center().x * scale).floor() as usize;
            let top = indicator.y * scale;
            let bottom = indicator.bottom() * scale;
            // The Dark inset can land on half pixels. Sample the whole cells
            // inside both bands so a pixel centered on a clip edge cannot stand in for the cue.
            let (top, bottom) = if dark { (top.ceil() as usize, bottom.floor() as usize - 1) } else { (top.round() as usize, bottom.round() as usize - 1) };
            for row in [top, bottom] {
                let i = (row * physical_width + column) * 4;
                assert_ne!(rgba[i..i + 4], focus_pixels[i..i + 4], "{scale}x: cue at {indicator:?} row {row} must reach both edges");
            }
            if capture {
                domains.primary_state_mut().keyboard_mode = KeyboardAuthorityMode::Capture;
                let captured = make_frame(&mut frames, &mut tree, &domains, &mut text);
                let mut marks = Vec::new();
                focus_outlines(&captured.scene_root, None, &mut marks);
                assert_eq!(marks.len(), 1);
                assert_eq!(marks[0].0, indicator);
                assert_eq!(marks[0].1, Color::from_hex(if dark { 0xd5d8da } else { 0x55585b }));
                assert!((marks[0].2 * scale - 2.0).abs() < 0.001);
                assert_eq!(marks[0].3, indicator);
                outside_clip_unchanged(&focus_pixels, &render(&mut renderer, captured), indicator);
                domains.primary_state_mut().keyboard_mode = KeyboardAuthorityMode::Navigation;
            }
            router.clear_focus(&mut tree, domains.primary_state_mut());
        }
        let blurred = make_frame(&mut frames, &mut tree, &domains, &mut text);
        assert_eq!(render(&mut renderer, blurred), rgba, "ownership loss must retire the focus outline");
        assert!(!tooltip_tree.node(tip).unwrap().widget().hit_testable());
        tooltip_tree
            .node_mut(tip)
            .unwrap()
            .widget
            .as_any_mut()
            .downcast_mut::<TooltipSurface>()
            .unwrap()
            .set_visible(false);
        tooltip_tree.mark_paint_dirty(tip);
        let hidden = tooltip_frames.frame(&mut tooltip_tree, tip, Constraints::tight(Size::new(width as f32, height as f32)), &theme, &mut text, &icons);
        let mut outlines_after_hide = Vec::new();
        outlines(&hidden.scene_root, Color::from_hex(if dark { 0x4b4e51 } else { 0xaeb1b3 }), &mut outlines_after_hide);
        assert!(outlines_after_hide.is_empty(), "explicit tooltip retires its whole overlay");

        if scale == 1.25 {
            let narrow = Constraints::tight(Size::new(192.0, height as f32));
            frames.frame_with_appearance(&mut tree, root, narrow, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let tab_node = ids[7];
            let tab_owner = tree.widget_id_for_node(tab_node).unwrap();
            let viewport = tree.get_absolute_paint_rect(tab_node).unwrap();
            let before = frames.local_fragment(tab_owner).unwrap();
            router.route_input_event(
                &mut tree,
                FusedInputEvent::Scroll {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    pos:       viewport.center(),
                    delta:     (0.0, -26.0),
                    source:    crate::core::event::ScrollSource::Wheel,
                },
                Some(root),
                &mut text,
                None,
                domains.primary_state_mut(),
                &mut BindingRegistry::new(),
            );
            frames.frame_with_appearance(&mut tree, root, narrow, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let after = frames.local_fragment(tab_owner).unwrap();
            assert!(!Arc::ptr_eq(&before, &after));
            let tab_bar = tree.node(tab_node).unwrap().widget.as_any().downcast_ref::<TabBar>().unwrap();
            assert_eq!(tab_bar.scroll_x(), 26.0);
            assert_eq!(tree.get_absolute_paint_rect(tab_node), Some(viewport));
            assert!(matches!(after.as_ref(), [SceneNode::Clip(clip)] if clip.rect == viewport));
            let mut labels = Vec::new();
            captions(&after, &mut labels);
            let weight = if dark { FontWeight::SemiBold } else { FontWeight::Regular };
            assert!(labels.contains(&("Active tab".into(), weight, theme.colors.typography.primary.into())));
        }
    }
    println!("Mechanical selector Metal evidence {}", output.display());
}

#[test]
fn group_box_recessed_bands_open_under_the_legend_on_metal() {
    use crate::widgets::groupbox::GroupBox;

    let palettes = [
        (Theme::light(), [0xc8c6c3, 0xd0cecb, 0xd8d6d3, 0xf6f5f2, 0xe7e6e3, 0xecebe8]),
        (Theme::dark(), [0x3a3c3f, 0x3a3c3f, 0x111213, 0x111213, 0x111213, 0x111213]),
    ];
    let rgba = |value: u32| {
        let [_, r, g, b] = value.to_be_bytes();
        [r, g, b, 0xff]
    };
    let (width, height) = (200, 80);
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("real Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        for (theme, [outer_top, outer_bottom, inner_top, inner_bottom, fill, canvas]) in &palettes {
            for title in ["Inspector", ""] {
                let mut tree = WidgetTree::new();
                let root = tree.create_root(Box::new(GroupBox::empty(title).with_label_size(13.0)), None, 0);
                let button =
                    (theme.is_dark() && !title.is_empty()).then(|| tree.add_child(root, Box::new(crate::widgets::button::Button::with_text("Apply")), None, 0));
                let mut harness = RetainedSceneTestHarness::new_at_scale(scale);
                let mut text = FontManagerTextEngine::new_with_system_ui();
                let frame = harness.frame_with_appearance(
                    &mut tree,
                    root,
                    Constraints::tight(Size::new(width as f32, height as f32)),
                    theme,
                    &mut text,
                    &builtin_registry(),
                    &InteractionDomains::new(),
                    WindowId::PRIMARY,
                );
                let mut outer = None;
                visit_scene_nodes(&frame.scene_root, &mut |node| {
                    if let SceneNode::Path(path) = node
                        && let Some(gradient) = &path.gradient
                        && gradient.gradient().definition().stops[0].color == crate::core::paint::Color::from_hex(*outer_top)
                    {
                        outer = Some(gradient.mapping_rect());
                    }
                    if theme.is_dark()
                        && let SceneNode::BorderRect(border) = node
                        && border.z_index == 4
                        && border.border_color == crate::core::paint::Color::from_hex(*outer_top).into()
                    {
                        assert_eq!(border.radius, 0.0);
                        assert_eq!(border.border_width, (1.0 * scale).round() / scale);
                        outer = Some(border.rect);
                    }
                });
                let outer = outer.expect("actual section boundary");
                let mut scene = SceneGraph::new();
                scene.clear_color = theme.colors.surfaces.base0.into();
                scene.root = frame.scene_root;
                let pixels = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
                let px = |value: f32| (value * scale).round() as u32;
                let pixel = |x, y| pixel_at(&pixels, px(width as f32), x, y);
                let approx = |sample: [u8; 4], target| {
                    let target = rgba(target);
                    assert!(sample[..3].iter().zip(&target[..3]).all(|(&a, &b)| a.abs_diff(b) <= 3), "{sample:?} vs {target:?}");
                };
                let top = px(outer.y);
                let bottom = px(outer.bottom());
                let x = px(170.0);
                if theme.is_dark() {
                    let stroke = px(1.0);
                    for y in [top, bottom - 1] {
                        assert_eq!(pixel(x, y), rgba(*outer_top));
                    }
                    for y in [top + stroke, bottom - stroke - 1, (top + bottom) / 2] {
                        assert_eq!(pixel(px(5.0), y), rgba(*canvas), "{scale}x the outline leaves the body unfilled");
                    }
                    let gap = px(7.0);
                    assert_eq!(pixel(gap, top), rgba(if title.is_empty() { *outer_top } else { *canvas }));
                    if let Some(button) = button {
                        let bounds = tree.get_absolute_paint_rect(button).unwrap();
                        let x = px(bounds.x + bounds.width * 0.25);
                        let y = px(bounds.y);
                        assert_eq!(pixel(x, y), rgba(0x56595d), "button owns its perimeter");
                        assert_eq!(pixel(x, y + px(4.0)), rgba(0x3b3d40));
                        assert!(pixel(x, y + stroke)[0] > 59, "upper inset remains visible on the real button");
                    }
                    continue;
                }
                approx(pixel(x, top), *outer_top);
                approx(pixel(x, top + 1), *inner_top);
                assert_eq!(pixel(x, top + 3), rgba(*fill));
                approx(pixel(x, bottom - 2), *inner_bottom);
                approx(pixel(x, bottom - 1), *outer_bottom);
                let gap = px(theme.padding.m + 2.0);
                if title.is_empty() {
                    approx(pixel(gap, top), *outer_top);
                    approx(pixel(gap, top + 1), *inner_top);
                } else {
                    for y in [top, top + 1] {
                        assert_eq!(pixel(gap, y), rgba(*canvas), "unpainted legend opening");
                    }
                }
            }
        }
    }
}

#[test]
fn tag_input_groupbox_shell_chip_inline_and_joined_real_metal() {
    use crate::widgets::groupbox::GroupBox;
    fn texts(nodes: &[SceneNode], out: &mut Vec<crate::core::scene::TextNode>) {
        for node in nodes {
            match node {
                SceneNode::Text(text) => out.push(text.clone()),
                SceneNode::RetainedFragment(n) => texts(&n.children, out),
                SceneNode::Clip(n) => texts(&n.children, out),
                SceneNode::Scroll(n) => texts(&n.children, out),
                SceneNode::Layer(n) => texts(&n.children, out),
                _ => {}
            }
        }
    }
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/input-perimeters/tag-groupbox-{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let mut measurements = Vec::new();
    for (dark, scale) in [(false, 2.0_f32), (true, 1.0), (true, 1.25), (true, 1.5), (true, 2.0)] {
        let theme = if dark { Theme::dark() } else { Theme::light() };
        let (width, height) = (348, 260);
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("real Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column().with_padding(EdgeInsets::all(12.0))), None, 0);
        let group = tree.add_child(root, Box::new(GroupBox::empty("Inspector")), None, 0);
        let content = tree.add_child(group, Box::new(Flex::column().with_spacing(12.0)), None, 0);
        tree.replace_widget_only(group, Box::new(GroupBox::new(content, "Inspector").with_padding(6.0).with_label_size(13.0)));
        let name = tree.add_child(content, Box::new(TextField::new().with_text("Name")), None, 0);
        let tags = tree.add_child(
            content,
            Box::new(
                TagInput::new()
                    .with_items(vec![
                        TagItem {
                            id:      1,
                            label:   "Work".into(),
                            group:   None,
                            enabled: true,
                        },
                        TagItem {
                            id:      2,
                            label:   "Alpha".into(),
                            group:   None,
                            enabled: true,
                        },
                        TagItem {
                            id:      3,
                            label:   "Review".into(),
                            group:   None,
                            enabled: false,
                        },
                    ])
                    .with_selection(&[1])
                    .with_tag_creation(TagCreationMode::Hybrid),
            ),
            None,
            0,
        );
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut domains = InteractionDomains::new();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let icons = builtin_registry();
        let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
        let mut router = EventRouter::new();
        let mut fusion = InputFusion::new();
        let mut render = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &InteractionDomains, stage: &str| {
            let frame = frames.frame_with_appearance(
                tree,
                root,
                Constraints::tight(Size::new(width as f32, height as f32)),
                &theme,
                text,
                &icons,
                domains,
                WindowId::PRIMARY,
            );
            let mut labels = Vec::new();
            texts(&frame.scene_root, &mut labels);
            let mut scene = SceneGraph::new();
            scene.clear_color = theme.colors.surfaces.base0.into();
            scene.root = frame.scene_root;
            let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
            let mut ppm = format!("P6\n{} {}\n255\n", (width as f32 * scale) as u32, (height as f32 * scale) as u32).into_bytes();
            for p in rgba.chunks_exact(4) {
                ppm.extend_from_slice(&p[..3]);
            }
            std::fs::write(output.join(format!("{}-{scale}x-{stage}.ppm", if dark { "dark" } else { "light" })), ppm).unwrap();
            (rgba, labels)
        };
        let dispatch = |app: &mut AppRoot,
                        tree: &mut WidgetTree,
                        router: &mut EventRouter,
                        fusion: &mut InputFusion,
                        text: &mut FontManagerTextEngine,
                        domains: &mut InteractionDomains,
                        raw| {
            dispatch_physical_raw(app, tree, router, domains.primary_state_mut(), fusion, text, raw);
        };
        let (idle, labels) = render(&mut tree, &mut text, &domains, "idle");
        assert!(labels.iter().any(|n| n.text == "Work"));
        let name_rect = tree.get_absolute_paint_rect(name).unwrap();
        let tags_rect = tree.get_absolute_paint_rect(tags).unwrap();
        let physical_width = (width as f32 * scale) as usize;
        let edge = |rgba: &[u8], rect: RectF| {
            let x = (rect.x * scale).round() as usize;
            let y = ((rect.y + rect.height * 0.5) * scale).round() as usize;
            [0, 1, 2].map(|dx| {
                let p = (y * physical_width + x + dx) * 4;
                <[u8; 4]>::try_from(&rgba[p..p + 4]).unwrap()
            })
        };
        assert_eq!(edge(&idle, tags_rect)[0], edge(&idle, name_rect)[0], "actual chip/dropdown shell above opaque GroupBox");
        let adjacent = if dark { scale.round() as usize } else { 1 };
        assert_ne!(edge(&idle, tags_rect)[0], edge(&idle, tags_rect)[adjacent]);
        {
            let chip_x = tags_rect.x + theme.geometry.text_field.padding_x;
            let x = (chip_x * scale).round() as usize;
            let y = (tags_rect.center().y * scale).floor() as usize;
            let offset = (y * physical_width + x) * 4;
            let chip_edge = if dark { [0x11, 0x12, 0x13, 255] } else { [0xb5, 0xb9, 0xbc, 255] };
            assert_eq!(&idle[offset..offset + 4], &chip_edge);
        }
        let key = |key_code, physical_key, shift, state| RawInputEvent::Key {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            key_code,
            physical_key,
            reservation: None,
            state,
            repeat: false,
            modifiers: Modifiers { shift, ..Default::default() },
        };
        for _ in 0..2 {
            for state in [KeyState::Down, KeyState::Up] {
                dispatch(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains, key(KeyCode::Tab, PhysicalKeyCode::Tab, false, state));
            }
        }
        assert_eq!(domains.primary_state().focus_manager.focused(), tree.widget_id_for_node(tags));
        let (focused, _) = render(&mut tree, &mut text, &domains, "focus");
        assert_ne!(edge(&focused, tags_rect), edge(&idle, tags_rect));
        let click = |app: &mut AppRoot,
                     tree: &mut WidgetTree,
                     router: &mut EventRouter,
                     fusion: &mut InputFusion,
                     text: &mut FontManagerTextEngine,
                     domains: &mut InteractionDomains,
                     x| {
            for state in [RawButtonState::Pressed, RawButtonState::Released] {
                dispatch(
                    app,
                    tree,
                    router,
                    fusion,
                    text,
                    domains,
                    RawInputEvent::PointerButton {
                        window_id: WindowId::PRIMARY,
                        time: Instant::now(),
                        device: PointerDevice::Mouse,
                        button: PointerButton::Primary,
                        state,
                        position: Point::new(x, tags_rect.y + tags_rect.height * 0.5),
                    },
                );
            }
        };
        click(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains, tags_rect.x + 150.0);
        {
            render(&mut tree, &mut text, &domains, "popup");
            dispatch(
                &mut app,
                &mut tree,
                &mut router,
                &mut fusion,
                &mut text,
                &mut domains,
                RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY,
                    time:      Instant::now(),
                    device:    PointerDevice::Mouse,
                    position:  Point::new(tags_rect.x + 38.0, tags_rect.bottom() + 36.0),
                    delta:     (0.0, 0.0),
                },
            );
            let (_, labels) = render(&mut tree, &mut text, &domains, "checked-and-highlighted");
            let row = |name| labels.iter().find(|label| label.text == name && !label.backgrounds.is_empty()).unwrap();
            let checked = if dark { 0x3c4247 } else { 0xeef6fc };
            assert_eq!(row("Work").backgrounds[0].color, Color::from_hex(checked));
            let popup_chrome = theme.tag_input_chrome(ControlChromeState::Captured, false, true);
            assert_eq!(row("Alpha").backgrounds[0].color, popup_chrome.affordance.into());
            assert_eq!(row("Review").color, theme.colors.typography.muted.into());
        }
        dispatch(
            &mut app,
            &mut tree,
            &mut router,
            &mut fusion,
            &mut text,
            &mut domains,
            RawInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time:      Instant::now(),
                text:      "Al".into(),
                modifiers: Modifiers::default(),
            },
        );
        let (typed, labels) = render(&mut tree, &mut text, &domains, "inline");
        assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        assert!(labels.iter().any(|n| n.text == "Al"), "ordinary delegated inline glyphs");
        assert_ne!(typed, focused);
        for (code, physical, shift) in [(KeyCode::Home, PhysicalKeyCode::Home, false), (KeyCode::End, PhysicalKeyCode::End, true)] {
            for state in [KeyState::Down, KeyState::Up] {
                dispatch(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains, key(code.clone(), physical, shift, state));
            }
        }
        let (selected, _) = render(&mut tree, &mut text, &domains, "selection");
        assert_ne!(selected, typed, "actual selection/caret coverage remains above shell");
        let (joined, labels) = render(&mut tree, &mut text, &domains, "joined");
        assert!(tree.node(tags).unwrap().widget.wants_scroll(), "real capture-entry popup");
        assert!(labels.iter().any(|n| n.text == "Alpha"), "actual popup label");
        assert_ne!(edge(&joined, tags_rect)[0], edge(&idle, tags_rect)[2], "joined control perimeter remains visible");
        click(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains, tags_rect.right() - 8.0);
        assert!(!tree.node(tags).unwrap().widget.wants_scroll(), "actual dropdown closes the capture-entry popup");
        let (closed_capture, _) = render(&mut tree, &mut text, &domains, "closed-capture");
        assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
        assert_ne!(edge(&closed_capture, tags_rect), edge(&idle, tags_rect));
        for id in [name, tags] {
            tree.request_widget_enabled(id, false).unwrap();
        }
        let settled = settle_test_widget_availability(&mut tree, &mut router, &mut fusion, domains.primary_state_mut(), &mut BindingRegistry::new(), &mut text);
        assert!(settled.rejected.is_empty());
        let (disabled, labels) = render(&mut tree, &mut text, &domains, "disabled");
        assert_eq!(edge(&disabled, tags_rect)[0], edge(&disabled, name_rect)[0]);
        if dark {
            let tags = edge(&disabled, tags_rect);
            let name = edge(&disabled, name_rect);
            assert_eq!(&tags[..2], &name[..2], "disabled perimeter");
            assert!(tags[2].iter().zip(name[2]).all(|(a, b)| a.abs_diff(b) <= 1), "disabled interior allows one code value of R-012 physical-position dither");
        }
        assert!(!tree.node(tags).unwrap().widget.wants_scroll());
        assert!(labels.iter().any(|n| n.text == "Work"));
        assert_eq!(tree.node(tags).unwrap().widget.as_any().downcast_ref::<TagInput>().unwrap().committed_ids(), [1]);
        assert_eq!(tree.get_absolute_paint_rect(tags), Some(tags_rect));
        measurements.push(serde_json::json!({"dark":dark,"scale":scale,"name":[name_rect.x,name_rect.y,name_rect.width,name_rect.height],
            "tag":[tags_rect.x,tags_rect.y,tags_rect.width,tags_rect.height],"idle":edge(&idle,tags_rect),"focus":edge(&focused,tags_rect),
            "joined":edge(&joined,tags_rect),"disabled":edge(&disabled,tags_rect)}));
    }
    std::fs::write(output.join("pixels-and-geometry.json"), serde_json::to_vec_pretty(&measurements).unwrap()).unwrap();
    println!("TagInput mounted GroupBox Metal evidence {}", output.display());
}

#[test]
fn default_input_perimeters_real_metal() {
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("target/evidence/input-perimeters/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let (width, height) = (324, 408);
    let mut measurements = Vec::new();
    for dark in [false, true] {
        for scale in [1.0_f32, 1.25, 1.5, 2.0] {
            let theme = if dark { Theme::dark() } else { Theme::light() };
            let (mut renderer, compositor, surface) = setup_with_size_and_scale(width, height, scale).expect("native Metal");
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            let physical_width = (width as f32 * scale) as usize;
            let physical_height = (height as f32 * scale) as usize;
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(
                    Flex::column()
                        .with_align_items(Alignment::Start)
                        .with_spacing(12.0)
                        .with_padding(EdgeInsets::new(12.25, 12.25, 12.25, 12.25)),
                ),
                None,
                0,
            );
            let controls: [Box<dyn Widget>; 8] = [
                Box::new(TextField::new().with_text("Name")),
                Box::new(ComboBox::simple(vec!["Normal".into(), "High".into()])),
                Box::new(DateTimePicker::new(DateTimeSelection::Date(DateValue::new(2026, 11, 30).unwrap())).unwrap()),
                Box::new(TagInput::new().with_tag_creation(TagCreationMode::FreeFormOnly).with_tag_validator(|_| false)),
                Box::new(SpinBox::new().with_value(7)),
                Box::new(TextArea::new().with_fixed_height(64.0).with_text("Notes")),
                Box::new(DatePickerField::new()),
                Box::new(TimePicker::new(TimeValue::new(14, 30, None))),
            ];
            let ids = controls.map(|control| tree.add_child(root, control, None, 0));
            let [_, _, date, tags, _, notes, _, _] = ids;
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut domains = InteractionDomains::new();
            let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
            let icons = builtin_registry();
            let mut render = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &InteractionDomains, stage: &str| {
                let frame = frames.frame_with_appearance(
                    tree,
                    root,
                    Constraints::tight(Size::new(width as f32, height as f32)),
                    &theme,
                    text,
                    &icons,
                    domains,
                    WindowId::PRIMARY,
                );
                assert!(frame.scene_built);
                if stage == "idle" {
                    fn inspect(nodes: &[SceneNode], width: f32, one_px: f32) -> (bool, usize) {
                        let (mut continuous_face, mut separate_frames) = (false, 0);
                        for node in nodes {
                            let children = match node {
                                SceneNode::Clip(n) => Some(n.children.as_ref()),
                                SceneNode::Scroll(n) => Some(n.children.as_ref()),
                                SceneNode::RetainedFragment(n) => Some(n.children.as_ref()),
                                SceneNode::Layer(n) => Some(n.children.as_ref()),
                                SceneNode::GradientRect(n) => {
                                    continuous_face |= n.rect.width >= width - 4.0 * one_px;
                                    None
                                }
                                SceneNode::RoundedRect(n) if n.z_index == LAYER_CONTENT + 3 => {
                                    continuous_face |= n.rect.width >= width - one_px;
                                    None
                                }
                                SceneNode::BorderRect(_) => {
                                    separate_frames += 1;
                                    None
                                }
                                _ => None,
                            };
                            if let Some(children) = children {
                                let (face, frames) = inspect(children, width, one_px);
                                continuous_face |= face;
                                separate_frames += frames;
                            }
                        }
                        (continuous_face, separate_frames)
                    }
                    let spin = ids[4];
                    let owner = tree.widget_id_for_node(spin).unwrap();
                    let fragment = frames.local_fragment(owner).unwrap();
                    let (continuous_face, separate_frames) = inspect(&fragment, tree.get_absolute_paint_rect(spin).unwrap().width, 1.0 / scale);
                    assert!(continuous_face, "one stock SpinBox face spans the complete body");
                    assert_eq!(separate_frames, usize::from(dark), "no independently framed numeric compartment");
                }
                let mut scene = SceneGraph::new();
                // Render stock Dark inputs against the ordinary panel body.
                scene.clear_color = if dark { theme.colors.surfaces.level1 } else { theme.colors.surfaces.base0 }.into();
                scene.root = frame.scene_root;
                let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
                let name = format!("{}-{scale}x-{stage}.ppm", if dark { "dark" } else { "light" });
                let mut file = std::io::BufWriter::new(std::fs::File::create(output.join(name)).unwrap());
                write!(file, "P6\n{physical_width} {physical_height}\n255\n").unwrap();
                for px in rgba.chunks_exact(4) {
                    file.write_all(&px[..3]).unwrap();
                }
                rgba
            };
            let idle = render(&mut tree, &mut text, &domains, "idle");
            let rects = ids.map(|id| tree.get_absolute_paint_rect(id).unwrap());
            let px = |p: f32| (p * scale).round() as usize;
            let pixel = |rgba: &[u8], x: usize, y: usize| -> [u8; 4] {
                let offset = (y * physical_width + x) * 4;
                rgba[offset..offset + 4].try_into().unwrap()
            };
            let edge = |rgba: &[u8], rect: RectF| {
                let x = px(rect.x);
                let y = px(rect.y + rect.height * 0.5);
                [pixel(rgba, x, y), pixel(rgba, x + 1, y), pixel(rgba, x + 2, y)]
            };
            let [name_rect, choice_rect, date_rect, tags_rect, spin_rect, notes_rect, calendar_rect, time_rect] = rects;
            let expected = edge(&idle, name_rect);
            assert_eq!(expected[0], if dark { [0x50, 0x53, 0x57, 255] } else { [0x96, 0x98, 0x9b, 255] });
            let stroke = px(1.0).max(1);
            if !dark {
                assert_ne!(expected[0], expected[1]);
                assert_ne!(expected[1], expected[2]);
            }
            let choice_edge = edge(&idle, choice_rect);
            assert_eq!(choice_edge[0], expected[0], "matching standalone outer frame");
            if dark {
                let close = |sample: [u8; 4], expected: [u8; 3]| {
                    assert!(sample[..3].iter().zip(expected).all(|(value, target)| value.abs_diff(target) <= 1), "{scale}x: {sample:?} vs {expected:?}");
                };
                for rect in [name_rect, choice_rect, spin_rect] {
                    let x = px(rect.x + rect.width * 0.25);
                    let top = px(rect.y);
                    let bottom = px(rect.bottom());
                    for row in [top, top + stroke - 1, bottom - stroke, bottom - 1] {
                        close(pixel(&idle, x, row), [80, 83, 87]);
                    }
                    for row in [top + stroke, top + px(4.0), bottom - stroke - 1] {
                        close(pixel(&idle, x, row), [27, 28, 30]);
                    }
                }
                // The adjoining compartments keep their own ink inside the frame.
                for (rect, x, color) in [
                    (choice_rect, choice_rect.right() - theme.geometry.combo_box.affordance_width * 0.5, [52, 54, 58]),
                    (spin_rect, spin_rect.right() - 3.0, [48, 50, 52]),
                ] {
                    let x = px(x);
                    close(pixel(&idle, x, px(rect.y)), [80, 83, 87]);
                    close(pixel(&idle, x, px(rect.bottom()) - 1), [80, 83, 87]);
                    close(pixel(&idle, x, px(rect.y) + px(4.0)), color);
                }
            }
            // All palettes share the one-physical-pixel inner perimeter.
            for (name, choice) in expected[1..2].iter().zip(&choice_edge[1..2]) {
                // R-012's bounded display-space dither depends on physical position.
                assert!(name.iter().zip(choice).all(|(a, b)| a.abs_diff(*b) <= 1));
            }
            let matching = [
                ("date", date_rect, false),
                ("tags", tags_rect, false),
                ("notes", notes_rect, true),
                ("time", time_rect, false),
                ("calendar", calendar_rect, false),
            ];
            for (name, rect, text_editor_face) in matching {
                let pixels = edge(&idle, rect);
                assert_eq!(pixels[0], expected[0], "{name} outer edge at {scale}x");
                if dark {
                    let x = px(rect.x);
                    let y = px(rect.center().y);
                    assert_eq!(pixel(&idle, x + stroke - 1, y), expected[0]);
                    assert_eq!(pixel(&idle, x + stroke, y), [27, 28, 30, 255], "{name} at {scale}x");
                } else {
                    // The common band follows TextField; ordinary input faces
                    // follow Choice and writable TextArea follows TextField.
                    let y = px(rect.y + rect.height * 0.5) as f32 + 0.5;
                    for inset in 1..=2 {
                        let reference = if inset == 2 && !text_editor_face { choice_rect } else { name_rect };
                        let source_top = (px(rect.y) + inset) as f32;
                        let source_height = (px(rect.bottom()) - px(rect.y) - 2 * inset) as f32;
                        let phase = (y - source_top) / source_height;
                        let name_top = px(reference.y) + inset;
                        let name_height = px(reference.bottom()) - px(reference.y) - 2 * inset;
                        let row = name_top as f32 + phase * name_height as f32 - 0.5;
                        let x = px(reference.x) + inset;
                        let low = pixel(&idle, x, row.floor() as usize);
                        let high = pixel(&idle, x, row.ceil() as usize);
                        let actual = pixels[inset];
                        assert!(
                            actual
                                .iter()
                                .zip(low.into_iter().zip(high))
                                .all(|(a, (lo, hi))| *a >= lo.min(hi).saturating_sub(1) && *a <= lo.max(hi).saturating_add(1)),
                            "{name} at {scale}x inset {inset}: {actual:?} vs {low:?}..{high:?}"
                        );
                    }
                }
                assert_ne!(pixel(&idle, px(rect.x), px(rect.y)), expected[0], "{name} corner");
            }
            let spin_face = edge(&idle, spin_rect);
            let y = px(spin_rect.y + spin_rect.height * 0.5);
            let right = px(spin_rect.right()) - 1;
            assert_eq!(spin_face[0], expected[0]);
            assert_ne!(pixel(&idle, px(spin_rect.x) + if dark { stroke } else { 1 }, y), expected[0]);
            assert_eq!(pixel(&idle, right, y), expected[0]);
            assert_ne!(pixel(&idle, right - if dark { stroke } else { 1 }, y), expected[0]);
            for x in [px(spin_rect.x), right] {
                for y in [px(spin_rect.y), px(spin_rect.bottom()) - 1] {
                    assert_ne!(pixel(&idle, x, y), expected[0], "rounded SpinBox exterior");
                }
            }
            let check_spin_seam = |seam, thickness, row, ink| {
                for x in seam..seam + thickness {
                    assert_eq!(pixel(&idle, x, row), ink);
                }
                assert_ne!(pixel(&idle, seam - 1, row), ink);
                assert_ne!(pixel(&idle, seam + thickness, row), ink);
                for x in seam - 1..=seam + thickness {
                    assert_eq!(pixel(&idle, x, px(spin_rect.y)), expected[0]);
                    assert_eq!(pixel(&idle, x, px(spin_rect.bottom()) - 1), expected[0]);
                }
            };
            if dark {
                let join = px(spin_rect.right() - 16.0);
                let midpoint = px(spin_rect.center().y);
                check_spin_seam(join, stroke, px(spin_rect.y + spin_rect.height * 0.25), [0x4b, 0x4e, 0x51, 255]);
                assert_eq!(pixel(&idle, join, midpoint), [0x4b, 0x4e, 0x51, 255]);
                let x = px(spin_rect.right() - 3.0);
                for row in midpoint..midpoint + stroke {
                    assert_eq!(pixel(&idle, x, row), [0x45, 0x48, 0x4b, 255]);
                }
                for row in [midpoint - 1, midpoint + stroke] {
                    assert_eq!(pixel(&idle, x, row), [48, 50, 52, 255]);
                }
                assert_eq!(pixel(&idle, join - 1, midpoint), [27, 28, 30, 255]);
            } else {
                let button_width = theme.geometry.spin_box.button_width;
                for seam in [px(spin_rect.x + button_width) - 1, px(spin_rect.right() - button_width)] {
                    check_spin_seam(seam, 1, y, [0xe7, 0xe8, 0xe9, 255]);
                }
            }
            measurements.push(serde_json::json!({
                "dark": dark, "scale": scale, "reference": expected,
                "bounds": rects.map(|r| [r.x, r.y, r.width, r.height]),
                "spin_exterior": [spin_face[0], spin_face[1]],
            }));
            let mut router = EventRouter::new();
            if dark {
                // Capture must remain distinct even without a popup. Remove the
                // offers after the ordinary populated ComboBox measurements.
                tree.node_mut(ids[1])
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<ComboBox>()
                    .unwrap()
                    .set_options(&[]);
                for (id, rect, kind) in [(ids[0], name_rect, "field"), (ids[1], choice_rect, "combo"), (notes, notes_rect, "area")] {
                    let owner = tree.widget_id_for_node(id).unwrap();
                    let mount = tree.concrete_mount(owner).unwrap();
                    router.request_focus_with_text_engine(&mut tree, owner, domains.primary_state_mut(), Some(&mut text));
                    assert_eq!(domains.primary_state().focus_manager.focused(), Some(owner));
                    assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
                    let focused = render(&mut tree, &mut text, &domains, &format!("{kind}-focus"));
                    router.enter_capture_with_text_engine(&mut tree, owner, id, domains.primary_state_mut(), Some(&mut text));
                    assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
                    let captured = render(&mut tree, &mut text, &domains, &format!("{kind}-capture"));
                    // SPEC-HAL-012 INV-012-DESKTOP-STATE. Sample each cue
                    // across the two admitted bands, outside glyphs and corners.
                    for (pixels, cue) in [(&focused, [0x86, 0xc1, 0xdc, 255]), (&captured, [0xd5, 0xd8, 0xda, 255])] {
                        let x = px(rect.x);
                        let y = px(rect.center().y);
                        for offset in 0..2 * stroke {
                            assert_eq!(pixel(pixels, x + offset, y), cue, "{kind} {scale}x, offset {offset}");
                        }
                        assert_eq!(pixel(pixels, x + 2 * stroke, y), [22, 23, 24, 255], "{kind} {scale}x field face");
                    }
                    assert_eq!(tree.get_absolute_paint_rect(id), Some(rect));
                    assert_eq!(tree.concrete_mount(owner), Some(mount));
                    router.clear_focus_with_text_engine(&mut tree, domains.primary_state_mut(), Some(&mut text));
                }
            }
            if scale != 2.0 {
                continue;
            }
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            let mut fusion = InputFusion::new();
            let mut dispatch = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &mut InteractionDomains, raw: RawInputEvent| {
                dispatch_physical_raw(&mut app, tree, &mut router, domains.primary_state_mut(), &mut fusion, text, raw);
            };
            let key = |key_code, state| RawInputEvent::Key {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                physical_key: match key_code {
                    KeyCode::Escape => PhysicalKeyCode::Escape,
                    _ => PhysicalKeyCode::Unknown,
                },
                key_code,
                reservation: None,
                state,
                repeat: false,
                modifiers: Modifiers::default(),
            };
            for (id, rect, stage) in [
                (notes, notes_rect, "notes-capture"),
                (date, date_rect, "date-open"),
                (tags, tags_rect, "tag-validation"),
            ] {
                for state in [RawButtonState::Pressed, RawButtonState::Released] {
                    dispatch(
                        &mut tree,
                        &mut text,
                        &mut domains,
                        RawInputEvent::PointerButton {
                            window_id: WindowId::PRIMARY,
                            time: Instant::now(),
                            device: PointerDevice::Mouse,
                            button: PointerButton::Primary,
                            state,
                            position: Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5),
                        },
                    );
                }
                assert_eq!(domains.primary_state().focus_manager.focused(), tree.widget_id_for_node(id), "{stage}",);
                assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
                if id == tags {
                    dispatch(
                        &mut tree,
                        &mut text,
                        &mut domains,
                        RawInputEvent::TextInput {
                            window_id: WindowId::PRIMARY,
                            time:      Instant::now(),
                            text:      "Rejected".into(),
                            modifiers: Modifiers::default(),
                        },
                    );
                    for state in [KeyState::Down, KeyState::Up] {
                        dispatch(&mut tree, &mut text, &mut domains, key(KeyCode::Enter, state));
                    }
                }
                let active = render(&mut tree, &mut text, &domains, stage);
                assert_ne!(active, idle);
                if id == date {
                    assert!(
                        tree.node(id)
                            .unwrap()
                            .widget
                            .as_any()
                            .downcast_ref::<DateTimePicker>()
                            .unwrap()
                            .window_popup_open()
                    );
                } else {
                    let style = if id == tags {
                        theme.tag_input_chrome(ControlChromeState::Captured, true, true)
                    } else {
                        theme.text_area_chrome(ControlChromeState::Captured, true)
                    };
                    let border = style.chrome.border_color;
                    let expected = [border.r, border.g, border.b].map(|linear| {
                        let srgb = if linear <= 0.003_130_8 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 };
                        (255.0 * srgb).round() as u8
                    });
                    let actual = edge(&active, rect)[0];
                    assert_eq!(&actual[..3], &expected, "{stage}");
                }
                for state in [KeyState::Down, KeyState::Up] {
                    dispatch(&mut tree, &mut text, &mut domains, key(KeyCode::Escape, state));
                }
                if id == date {
                    let closed = render(&mut tree, &mut text, &domains, "date-closed");
                    assert_ne!(closed, active);
                    assert!(
                        !tree
                            .node(date)
                            .unwrap()
                            .widget
                            .as_any()
                            .downcast_ref::<DateTimePicker>()
                            .unwrap()
                            .window_popup_open()
                    );
                }
            }
            for id in &ids[..6] {
                tree.request_widget_enabled(*id, false).unwrap();
            }
            let report =
                settle_test_widget_availability(&mut tree, &mut router, &mut fusion, domains.primary_state_mut(), &mut BindingRegistry::new(), &mut text);
            assert!(report.rejected.is_empty());
            let disabled = render(&mut tree, &mut text, &domains, "disabled");
            let disabled_edge = edge(&disabled, name_rect);
            assert_ne!(disabled_edge, expected);
            for rect in [date_rect, tags_rect, notes_rect] {
                assert_eq!(edge(&disabled, rect)[0], disabled_edge[0]);
                if dark {
                    let x = px(rect.x);
                    let y = px(rect.center().y);
                    assert_eq!(pixel(&disabled, x + stroke - 1, y), [54, 56, 58, 255]);
                    assert_eq!(pixel(&disabled, x + stroke, y), [36, 37, 39, 255]);
                }
            }
            assert_eq!(ids.map(|id| tree.get_absolute_paint_rect(id).unwrap()), rects);
            assert_eq!(edge(&disabled, spin_rect)[0], disabled_edge[0]);
        }
    }
    std::fs::write(output.join("pixels-and-geometry.json"), serde_json::to_vec_pretty(&measurements).unwrap()).unwrap();
    println!("Metal input perimeter evidence {}", output.display());
}
