use super::*;
use crate::core::app::app_root_overlay_input_tests::dispatch_physical_raw;
use crate::core::app::{AppContext, AppRoot, settle_test_widget_availability};
use crate::core::event::{
    InteractionDomains, KeyState, PhysicalKeyCode, RawButtonState, RawInputEvent,
};
use crate::core::input_fusion::InputFusion;
use crate::core::layout::{EdgeInsets, Alignment};
use crate::core::theme::ControlChromeState;
use crate::core::widget::Widget;
use crate::model::date_value::DateValue;
use crate::widgets::{
    date_picker_field::DatePickerField,
    date_time_picker::{DateTimePicker, DateTimeSelection},
    spin_box::SpinBox,
    tag_input::TagCreationMode,
    text_area::TextArea,
    text_field::TextField,
    time_picker::{TimePicker, TimeValue},
};
use std::io::Write;

#[test]
fn mechanical_selector_silhouettes_and_retained_output_real_metal() {
    use crate::core::scene::GradientRectNode;
    use crate::model::{breadcrumbs::breadcrumbs_sink, tab_bar::tab_bar_sink};
    use crate::platform::font_manager::FontWeight;
    use crate::widgets::breadcrumbs::{Breadcrumbs, CrumbId};
    use crate::widgets::checkbox::Checkbox;
    use crate::widgets::segmented_control::{Segment, SegmentedControl};
    use crate::widgets::slider::Slider;
    use crate::widgets::switch::Switch;
    use crate::widgets::tab_bar::{TabBar, TabId};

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
                SceneNode::Text(label) => out.push((
                    label.text.clone(), label.binding.as_ref().unwrap().face().weight(), label.color,
                )),
                SceneNode::Clip(clip) => captions(&clip.children, out),
                _ => {}
            }
        }
    }

    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("target/evidence/mechanical-controls/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let theme = Theme::light();
    let (width, height) = (440, 272);
    for scale in [1.0_f32, 1.25, 2.0] {
        let (mut renderer, compositor, surface) =
            setup_with_size_and_scale(width, height, scale).expect("native Metal");
        assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(Flex::column().with_spacing(10.0).with_padding(EdgeInsets::all(12.0))),
            None, 0,
        );
        let mut ids = Vec::new();
        for selected in [0, 2, 1] {
            let segments = vec![
                Segment::new("First"), Segment::new("Disabled").with_enabled(false),
                Segment::new("Last"),
            ];
            ids.push(tree.add_child(root,
                Box::new(SegmentedControl::new(segments, selected).with_fill_width(true)), None, 0));
        }
        ids.push(tree.add_child(root, Box::new(Slider::new(0.0, 100.0).with_value(42.0)), None, 0));
        let row = tree.add_child(root, Box::new(Flex::row().with_spacing(14.0)), None, 0);
        ids.push(tree.add_child(row, Box::new(Checkbox::checked(true).with_label("Checked")), None, 0));
        ids.push(tree.add_child(row, Box::new(Switch::on(true).with_label("On")), None, 1));
        ids.push(tree.add_child(row, Box::new(Switch::on(false).with_label("Off")), None, 2));
        let mut tabs = TabBar::new(tab_bar_sink());
        tabs.set_tabs(&[(TabId(1), "Active tab", true), (TabId(2), "Other tab", true),
            (TabId(3), "Disabled tab", false)]);
        tabs.set_active_tab(Some(TabId(1)));
        ids.push(tree.add_child(root, Box::new(tabs), None, 0));
        let mut crumbs = Breadcrumbs::new(breadcrumbs_sink());
        crumbs.set_crumbs(&[(CrumbId(1), "Project", true), (CrumbId(2), "Current location", true)]);
        crumbs.set_current_crumb(Some(CrumbId(2)));
        ids.push(tree.add_child(root, Box::new(crumbs), None, 0));
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let icons = builtin_registry();
        let domains = InteractionDomains::new();
        let frame = frames.frame_with_appearance(&mut tree, root,
            Constraints::tight(Size::new(width as f32, height as f32)),
            &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(frame.scene_built && !frame.needs_next_frame);
        let geometry = ids.iter().map(|id| tree.get_absolute_paint_rect(*id).unwrap()).collect::<Vec<_>>();
        let locals = ids.iter().map(|id| frames.local_fragment(tree.widget_id_for_node(*id).unwrap()).unwrap()).collect::<Vec<_>>();
        let mut labels = Vec::new();
        captions(&locals[0], &mut labels);
        captions(&locals[7], &mut labels);
        captions(&locals[8], &mut labels);
        for (caption, weight, color) in [
            ("First", FontWeight::Medium, theme.colors.controls.text),
            ("Last", FontWeight::Regular, theme.colors.typography.primary),
            ("Disabled", FontWeight::Regular, theme.colors.typography.muted),
            ("Active tab", FontWeight::Medium, theme.colors.typography.primary),
            ("Other tab", FontWeight::Regular, theme.colors.typography.primary),
            ("Disabled tab", FontWeight::Regular, theme.colors.typography.muted),
            ("Current location", FontWeight::Medium, theme.colors.typography.primary),
            ("Project", FontWeight::Regular, theme.colors.typography.primary),
        ] {
            assert!(labels.contains(&(caption.into(), weight, color.into())), "{caption}: {labels:?}");
        }
        let mut painted = Vec::new();
        gradients(&frame.scene_root, &mut painted);
        let mut scene = SceneGraph::new();
        scene.clear_color = theme.colors.surfaces.base0.into();
        scene.root = frame.scene_root;
        let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
        let physical_width = (width as f32 * scale) as usize;
        let physical_height = (height as f32 * scale) as usize;
        let pixel = |x: f32, y: f32| {
            let offset = (((y * scale).floor() as usize) * physical_width
                + (x * scale).floor() as usize) * 4;
            <[u8; 4]>::try_from(&rgba[offset..offset + 4]).unwrap()
        };
        let selected = painted.iter().filter(|node| node.z_index == LAYER_CONTENT + 1
            && geometry[..3].iter().any(|rect| rect.y == node.rect.y && rect.height == node.rect.height))
            .collect::<Vec<_>>();
        assert_eq!(selected.len(), 3);
        for (index, selected) in selected.into_iter().enumerate() {
            let rect = selected.rect;
            assert_eq!(selected.radius, 0.0, "the admitted asymmetric clip owns the end silhouette");
            let top = pixel(rect.x + rect.width * 0.5, rect.y + 2.0);
            let bottom = pixel(rect.x + rect.width * 0.5, rect.bottom() - 3.0);
            assert!(top[2] > top[0] && bottom[2] > bottom[0], "blue selected segment {index}");
            assert_ne!(top, bottom, "the actual selected gradient remains visible");
            let rounded_x = if index == 0 { rect.x } else { rect.right() - 1.0 / scale };
            if index < 2 {
                let rounded = pixel(rounded_x, rect.y);
                let square_x = if index == 0 { rect.right() - 1.0 / scale } else { rect.x };
                assert_ne!(rounded, pixel(square_x, rect.y), "only the exterior end is rounded");
            }
        }
        let thumb = painted.iter().find(|node| node.z_index == 6
            && node.rect.width == node.rect.height && node.gradient.stops.len() == 2).unwrap();
        let shadow = pixel(thumb.rect.center().x, thumb.rect.bottom() + 0.75);
        let background = pixel(thumb.rect.center().x + thumb.rect.width * 2.0, thumb.rect.bottom() + 0.75);
        assert!(shadow[..3].iter().zip(&background[..3]).all(|(a, b)| a < b),
            "real drop-shadow coverage beyond the resting thumb");
        let tabs = geometry[7];
        let divider = tabs.bottom() - 0.5 / scale;
        assert_eq!(pixel(tabs.right() - 3.0, divider), [0xb5, 0xb9, 0xbc, 0xff]);
        let blue = [0x32, 0x99, 0xde, 0xff];
        let tab_x = tabs.x + 8.0;
        let bottom = (tabs.bottom() * scale).round();
        let column = (1..=8).map(|row| pixel(tab_x, (bottom - row as f32 + 0.5) / scale))
            .collect::<Vec<_>>();
        assert_eq!(column.iter().filter(|pixel| **pixel == blue).count(), 2, "{scale}x: {column:?}");
        let mut ppm = format!("P6\n{physical_width} {physical_height}\n255\n").into_bytes();
        for pixel in rgba.chunks_exact(4) { ppm.extend_from_slice(&pixel[..3]); }
        std::fs::write(output.join(format!("light-{scale}x.ppm")), ppm).unwrap();
        let clean = frames.frame_with_appearance(&mut tree, root,
            Constraints::tight(Size::new(width as f32, height as f32)),
            &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
        assert!(!clean.scene_built && !clean.needs_next_frame);
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(tree.get_absolute_paint_rect(*id), Some(geometry[i]));
            assert!(std::sync::Arc::ptr_eq(&locals[i],
                &frames.local_fragment(tree.widget_id_for_node(*id).unwrap()).unwrap()));
        }
    }
    println!("Mechanical selector Metal evidence {}", output.display());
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
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("target/evidence/input-perimeters/tag-groupbox-{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let mut measurements = Vec::new();
    for (dark, scale) in [(false, 2.0_f32), (true, 1.0)] {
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
        let tags = tree.add_child(content, Box::new(TagInput::new().with_items(vec![
            TagItem { id: 1, label: "Work".into(), group: None, enabled: true },
            TagItem { id: 2, label: "Alpha".into(), group: None, enabled: true },
            TagItem { id: 3, label: "Review".into(), group: None, enabled: false },
        ]).with_selection(&[1]).with_tag_creation(TagCreationMode::Hybrid)), None, 0);
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut domains = InteractionDomains::new();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let icons = builtin_registry();
        let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
        let mut router = EventRouter::new();
        let mut fusion = InputFusion::new();
        let mut render = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine, domains: &InteractionDomains, stage: &str| {
            let frame = frames.frame_with_appearance(tree, root, Constraints::tight(Size::new(width as f32, height as f32)),
                &theme, text, &icons, domains, WindowId::PRIMARY);
            let mut labels = Vec::new(); texts(&frame.scene_root, &mut labels);
            let mut scene = SceneGraph::new(); scene.clear_color = theme.colors.surfaces.base0.into(); scene.root = frame.scene_root;
            let rgba = render_scene_at_scale(&mut renderer, &compositor, surface, scene, scale);
            let mut ppm = format!("P6\n{} {}\n255\n", (width as f32 * scale) as u32, (height as f32 * scale) as u32).into_bytes();
            for p in rgba.chunks_exact(4) { ppm.extend_from_slice(&p[..3]); }
            std::fs::write(output.join(format!("{}-{scale}x-{stage}.ppm", if dark { "dark" } else { "light" })), ppm).unwrap();
            (rgba, labels)
        };
        let dispatch = |app: &mut AppRoot, tree: &mut WidgetTree, router: &mut EventRouter,
                        fusion: &mut InputFusion, text: &mut FontManagerTextEngine, domains: &mut InteractionDomains, raw| {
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
            [0, 1, 2].map(|dx| { let p = (y * physical_width + x + dx) * 4; <[u8; 4]>::try_from(&rgba[p..p + 4]).unwrap() })
        };
        assert_eq!(edge(&idle, tags_rect)[0], edge(&idle, name_rect)[0], "actual chip/dropdown shell above opaque GroupBox");
        if dark {
            assert_eq!(edge(&idle, tags_rect), edge(&idle, name_rect));
        }
        assert_ne!(edge(&idle, tags_rect)[0], edge(&idle, tags_rect)[1]);
        if !dark {
            let chip_x = tags_rect.x + theme.geometry.text_field.padding_x;
            let x = (chip_x * scale).round() as usize;
            let y = (tags_rect.center().y * scale).floor() as usize;
            let offset = (y * physical_width + x) * 4;
            assert_eq!(&idle[offset..offset + 4], &[0xb5, 0xb9, 0xbc, 0xff]);
        }
        let key = |key_code, physical_key, shift, state| RawInputEvent::Key { window_id: WindowId::PRIMARY, time: Instant::now(),
            key_code, physical_key, reservation: None, state, repeat: false,
            modifiers: Modifiers { shift, ..Default::default() } };
        for _ in 0..2 {
            for state in [KeyState::Down, KeyState::Up] {
                dispatch(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains, key(KeyCode::Tab, PhysicalKeyCode::Tab, false, state));
            }
        }
        assert_eq!(domains.primary_state().focus_manager.focused(), tree.widget_id_for_node(tags));
        let (focused, _) = render(&mut tree, &mut text, &domains, "focus");
        assert_ne!(edge(&focused, tags_rect), edge(&idle, tags_rect));
        let click = |app: &mut AppRoot, tree: &mut WidgetTree, router: &mut EventRouter,
                     fusion: &mut InputFusion, text: &mut FontManagerTextEngine, domains: &mut InteractionDomains, x| {
            for state in [RawButtonState::Pressed, RawButtonState::Released] {
                dispatch(app, tree, router, fusion, text, domains, RawInputEvent::PointerButton {
                    window_id: WindowId::PRIMARY, time: Instant::now(), device: PointerDevice::Mouse,
                    button: PointerButton::Primary, state, position: Point::new(x, tags_rect.y + tags_rect.height * 0.5),
                });
            }
        };
        click(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains, tags_rect.x + 150.0);
        if !dark {
            render(&mut tree, &mut text, &domains, "popup");
            dispatch(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains,
                RawInputEvent::PointerMoved {
                    window_id: WindowId::PRIMARY, time: Instant::now(), device: PointerDevice::Mouse,
                    position: Point::new(tags_rect.x + 38.0, tags_rect.bottom() + 36.0),
                    delta: (0.0, 0.0),
                });
            let (_, labels) = render(&mut tree, &mut text, &domains, "checked-and-highlighted");
            let row = |name| labels.iter().find(|label| label.text == name && !label.backgrounds.is_empty()).unwrap();
            assert_eq!(row("Work").backgrounds[0].color, Color::from_hex(0xeef6fc));
            let popup_chrome = theme.tag_input_chrome(ControlChromeState::Captured, false, true);
            assert_eq!(row("Alpha").backgrounds[0].color, popup_chrome.affordance.into());
            assert_eq!(row("Review").color, theme.colors.typography.muted.into());
        }
        dispatch(&mut app, &mut tree, &mut router, &mut fusion, &mut text, &mut domains, RawInputEvent::TextInput {
            window_id: WindowId::PRIMARY, time: Instant::now(), text: "Al".into(), modifiers: Modifiers::default(),
        });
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
        for id in [name, tags] { tree.request_widget_enabled(id, false).unwrap(); }
        let settled = settle_test_widget_availability(&mut tree, &mut router, &mut fusion,
            domains.primary_state_mut(), &mut BindingRegistry::new(), &mut text);
        assert!(settled.rejected.is_empty());
        let (disabled, labels) = render(&mut tree, &mut text, &domains, "disabled");
        assert_eq!(edge(&disabled, tags_rect)[0], edge(&disabled, name_rect)[0]);
        if dark {
            assert_eq!(edge(&disabled, tags_rect), edge(&disabled, name_rect));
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
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("target/evidence/input-perimeters/{}", std::process::id()));
    std::fs::create_dir_all(&output).unwrap();
    let (width, height) = (324, 408);
    let mut measurements = Vec::new();
    for dark in [false, true] {
        for scale in [1.0_f32, 1.25, 2.0] {
            let theme = if dark { Theme::dark() } else { Theme::light() };
            let (mut renderer, compositor, surface) =
                setup_with_size_and_scale(width, height, scale).expect("native Metal");
            assert_eq!(renderer.headless_adapter_for_test().backend, wgpu::Backend::Metal);
            let physical_width = (width as f32 * scale) as usize;
            let physical_height = (height as f32 * scale) as usize;
            let mut tree = WidgetTree::new();
            let root = tree.create_root(
                Box::new(Flex::column()
                    .with_align_items(Alignment::Start)
                    .with_spacing(12.0)
                    .with_padding(EdgeInsets::new(12.25, 12.25, 12.25, 12.25))),
                None,
                0,
            );
            let controls: [Box<dyn Widget>; 8] = [
                Box::new(TextField::new().with_text("Name")),
                Box::new(ComboBox::simple(vec!["Normal".into(), "High".into()])),
                Box::new(DateTimePicker::new(DateTimeSelection::Date(
                    DateValue::new(2026, 11, 30).unwrap(),
                )).unwrap()),
                Box::new(TagInput::new()
                    .with_tag_creation(TagCreationMode::FreeFormOnly)
                    .with_tag_validator(|_| false)),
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
            let mut render = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine,
                              domains: &InteractionDomains, stage: &str| {
                let frame = frames.frame_with_appearance(
                    tree, root, Constraints::tight(Size::new(width as f32, height as f32)),
                    &theme, text, &icons, domains, WindowId::PRIMARY,
                );
                assert!(frame.scene_built);
                let mut scene = SceneGraph::new();
                scene.clear_color = theme.colors.surfaces.base0.into();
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
            assert_ne!(expected[0], expected[1]);
            assert_ne!(expected[1], expected[2]);
            let choice_edge = edge(&idle, choice_rect);
            assert_eq!(choice_edge[0], expected[0], "matching standalone outer frame");
            for (name, choice) in expected[1..].iter().zip(&choice_edge[1..]) {
                // R-012's bounded display-space dither depends on physical position.
                assert!(name.iter().zip(choice).all(|(a, b)| a.abs_diff(*b) <= 1));
            }
            let mut matching = vec![("date", date_rect), ("tags", tags_rect), ("notes", notes_rect)];
            if !dark {
                matching.extend([("calendar", calendar_rect), ("time", time_rect)]);
            }
            for (name, rect) in matching {
                let pixels = edge(&idle, rect);
                assert_eq!(pixels[0], expected[0], "{name} outer edge at {scale}x");
                if dark {
                    assert_eq!(pixels, expected, "{name} Dark material");
                } else {
                    // Compare the actual AA-composited ramp at the equivalent
                    // physical-row phase of the TextField, allowing its dither.
                    let y = px(rect.y + rect.height * 0.5) as f32 + 0.5;
                    for inset in 1..=2 {
                        let source_top = (px(rect.y) + inset) as f32;
                        let source_height = (px(rect.bottom()) - px(rect.y) - 2 * inset) as f32;
                        let phase = (y - source_top) / source_height;
                        let name_top = px(name_rect.y) + inset;
                        let name_height = px(name_rect.bottom()) - px(name_rect.y) - 2 * inset;
                        let row = name_top as f32 + phase * name_height as f32 - 0.5;
                        let x = px(name_rect.x) + inset;
                        let low = pixel(&idle, x, row.floor() as usize);
                        let high = pixel(&idle, x, row.ceil() as usize);
                        let actual = pixels[inset];
                        assert!(actual.iter().zip(low.into_iter().zip(high)).all(|(a, (lo, hi))|
                            *a >= lo.min(hi).saturating_sub(1) && *a <= lo.max(hi).saturating_add(1)),
                            "{name} at {scale}x inset {inset}: {actual:?} vs {low:?}..{high:?}");
                    }
                }
                assert_ne!(pixel(&idle, px(rect.x), px(rect.y)), expected[0], "{name} corner");
            }
            let spin_face = edge(&idle, spin_rect);
            let y = px(spin_rect.y + spin_rect.height * 0.5);
            let right = px(spin_rect.right()) - 1;
            assert_eq!(spin_face[0], expected[0]);
            assert_ne!(spin_face[1], expected[0]);
            assert_eq!(pixel(&idle, right, y), expected[0]);
            assert_ne!(pixel(&idle, right - 1, y), expected[0]);
            for x in [px(spin_rect.x), right] {
                for y in [px(spin_rect.y), px(spin_rect.bottom()) - 1] {
                    assert_ne!(pixel(&idle, x, y), expected[0], "rounded SpinBox exterior");
                }
            }
            let button_width = theme.geometry.spin_box.button_width;
            let leading_seam = px(spin_rect.x + button_width);
            let trailing_seam = px(spin_rect.right() - button_width);
            if dark {
                assert_eq!(pixel(&idle, leading_seam, y), expected[0]);
                assert_ne!(pixel(&idle, leading_seam - 1, y), expected[0]);
                assert_eq!(pixel(&idle, trailing_seam - 1, y), expected[0]);
                assert_ne!(pixel(&idle, trailing_seam, y), expected[0]);
            } else {
                for seam in [leading_seam - 1, trailing_seam] {
                    assert_eq!(pixel(&idle, seam, y), [0xe7, 0xe8, 0xe9, 255]);
                    assert_ne!(pixel(&idle, seam - 1, y), expected[0]);
                    assert_ne!(pixel(&idle, seam + 1, y), expected[0]);
                    for x in seam - 1..=seam + 1 {
                        assert_eq!(pixel(&idle, x, px(spin_rect.y)), expected[0]);
                        assert_eq!(pixel(&idle, x, px(spin_rect.bottom()) - 1), expected[0]);
                    }
                }
            }
            measurements.push(serde_json::json!({
                "dark": dark, "scale": scale, "reference": expected,
                "bounds": rects.map(|r| [r.x, r.y, r.width, r.height]),
                "spin_exterior": [spin_face[0], spin_face[1]],
            }));
            if scale != 2.0 {
                continue;
            }
            let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
            let mut router = EventRouter::new();
            let mut fusion = InputFusion::new();
            let mut dispatch = |tree: &mut WidgetTree, text: &mut FontManagerTextEngine,
                                domains: &mut InteractionDomains, raw: RawInputEvent| {
                dispatch_physical_raw(&mut app, tree, &mut router, domains.primary_state_mut(),
                    &mut fusion, text, raw);
            };
            let key = |key_code, state| RawInputEvent::Key {
                window_id: WindowId::PRIMARY, time: Instant::now(),
                physical_key: match key_code {
                    KeyCode::Escape => PhysicalKeyCode::Escape,
                    _ => PhysicalKeyCode::Unknown,
                },
                key_code,
                reservation: None, state, repeat: false, modifiers: Modifiers::default(),
            };
            for (id, rect, stage) in [(notes, notes_rect, "notes-capture"), (date, date_rect, "date-open"), (tags, tags_rect, "tag-validation")] {
                for state in [RawButtonState::Pressed, RawButtonState::Released] {
                    dispatch(&mut tree, &mut text, &mut domains, RawInputEvent::PointerButton {
                        window_id: WindowId::PRIMARY, time: Instant::now(), device: PointerDevice::Mouse,
                        button: PointerButton::Primary, state,
                        position: Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5),
                    });
                }
                assert_eq!(
                    domains.primary_state().focus_manager.focused(),
                    tree.widget_id_for_node(id),
                    "{stage}",
                );
                assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
                if id == tags {
                    dispatch(&mut tree, &mut text, &mut domains, RawInputEvent::TextInput {
                        window_id: WindowId::PRIMARY, time: Instant::now(), text: "Rejected".into(),
                        modifiers: Modifiers::default(),
                    });
                    for state in [KeyState::Down, KeyState::Up] {
                        dispatch(&mut tree, &mut text, &mut domains, key(KeyCode::Enter, state));
                    }
                }
                let active = render(&mut tree, &mut text, &domains, stage);
                assert_ne!(active, idle);
                if id == date {
                    assert!(tree.node(id).unwrap().widget.as_any()
                        .downcast_ref::<DateTimePicker>().unwrap().window_popup_open());
                } else {
                    let style = if id == tags {
                        theme.tag_input_chrome(ControlChromeState::Captured, true, true)
                    } else {
                        theme.text_area_chrome(ControlChromeState::Captured, true)
                    };
                    let border = style.chrome.border_color;
                    let expected = [border.r, border.g, border.b].map(|linear| {
                        let srgb = if linear <= 0.003_130_8 {
                            linear * 12.92
                        } else {
                            1.055 * linear.powf(1.0 / 2.4) - 0.055
                        };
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
                    assert!(!tree.node(date).unwrap().widget.as_any()
                        .downcast_ref::<DateTimePicker>().unwrap().window_popup_open());
                }
            }
            for id in &ids[..6] {
                tree.request_widget_enabled(*id, false).unwrap();
            }
            let report = settle_test_widget_availability(
                &mut tree, &mut router, &mut fusion, domains.primary_state_mut(),
                &mut BindingRegistry::new(), &mut text,
            );
            assert!(report.rejected.is_empty());
            let disabled = render(&mut tree, &mut text, &domains, "disabled");
            let disabled_edge = edge(&disabled, name_rect);
            assert_ne!(disabled_edge, expected);
            for rect in [date_rect, tags_rect, notes_rect] {
                assert_eq!(edge(&disabled, rect)[0], disabled_edge[0]);
                if dark {
                    assert_eq!(edge(&disabled, rect), disabled_edge);
                }
            }
            assert_eq!(ids.map(|id| tree.get_absolute_paint_rect(id).unwrap()), rects);
            assert_eq!(edge(&disabled, spin_rect)[0], disabled_edge[0]);
        }
    }
    std::fs::write(output.join("pixels-and-geometry.json"), serde_json::to_vec_pretty(&measurements).unwrap()).unwrap();
    println!("Metal input perimeter evidence {}", output.display());
}
