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
    date_time_picker::{DateTimePicker, DateTimeSelection},
    spin_box::SpinBox,
    tag_input::TagCreationMode,
    text_area::TextArea,
    text_field::TextField,
};
use std::io::Write;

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
            let controls: [Box<dyn Widget>; 6] = [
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
            ];
            let ids = controls.map(|control| tree.add_child(root, control, None, 0));
            let [_, _, date, tags, _, notes] = ids;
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
            let [name_rect, choice_rect, date_rect, tags_rect, spin_rect, notes_rect] = rects;
            let expected = edge(&idle, name_rect);
            assert_ne!(expected[0], expected[1]);
            assert_ne!(expected[1], expected[2]);
            for (name, rect) in [("Choice", choice_rect), ("date", date_rect), ("tags", tags_rect), ("notes", notes_rect)] {
                assert_eq!(edge(&idle, rect), expected, "{name}, dark={dark}, scale={scale}");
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
            // The numeric field alone contributes the vertical edges at its two seams.
            let button_width = theme.geometry.spin_box.button_width;
            let leading_seam = px(spin_rect.x + button_width);
            let trailing_seam = px(spin_rect.right() - button_width);
            assert_eq!(pixel(&idle, leading_seam, y), expected[0]);
            assert_ne!(pixel(&idle, leading_seam - 1, y), expected[0]);
            assert_eq!(pixel(&idle, trailing_seam - 1, y), expected[0]);
            assert_ne!(pixel(&idle, trailing_seam, y), expected[0]);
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
                        theme.tag_input_chrome(ControlChromeState::Captured, true)
                    } else {
                        theme.text_area_chrome(ControlChromeState::Captured)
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
            for id in ids {
                tree.request_widget_enabled(id, false).unwrap();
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
                assert_eq!(edge(&disabled, rect), disabled_edge);
            }
            assert_eq!(ids.map(|id| tree.get_absolute_paint_rect(id).unwrap()), rects);
            assert_eq!(edge(&disabled, spin_rect)[0], disabled_edge[0]);
        }
    }
    std::fs::write(output.join("pixels-and-geometry.json"), serde_json::to_vec_pretty(&measurements).unwrap()).unwrap();
    println!("Metal input perimeter evidence {}", output.display());
}
