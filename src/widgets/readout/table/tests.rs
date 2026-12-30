use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        icons::builtin_registry,
        scene::{SceneNode, TextNode},
        theme::DensityMode,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::list_view::cell_painter::{ValueDirection, ValueTone},
};

fn captions(nodes: &[SceneNode]) -> Vec<TextNode> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Text(node) => vec![node.clone()],
            SceneNode::Clip(node) => captions(&node.children),
            SceneNode::Scroll(node) => captions(&node.children),
            SceneNode::Layer(node) => captions(&node.children),
            SceneNode::RetainedFragment(node) => captions(&node.children),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn readout_table_dense_geometry_numeric_roles_and_current_regions() {
    for theme in [Theme::dark(), Theme::light()] {
        for (density, height) in [(DensityMode::Compact, 20.0), (DensityMode::Regular, 24.0), (DensityMode::Comfortable, 28.0)] {
            let reading = ValuePresentation::new("19.40", ValueDirection::Above, ValueTone::Warning);
            let table = ReadoutTable::new(
                vec![
                    ReadoutColumn::new("Channel", 150.0),
                    ReadoutColumn::numeric("Reading", 90.0),
                    ReadoutColumn::new("Unit", 60.0),
                ],
                vec![
                    vec![ReadoutCell::strong("Station C"), ReadoutCell::reading(reading), ReadoutCell::plain("kPa")],
                    vec![
                        ReadoutCell::strong("Station F"),
                        ReadoutCell::reading(ValuePresentation::new("—", ValueDirection::None, ValueTone::Neutral)),
                        ReadoutCell::plain("kPa"),
                    ],
                ],
            )
            .with_density(density)
            .with_overflow(ReadoutTextOverflow::Clip)
            .with_selection_policy(TextSelectionPolicy::Enabled);
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(table), None, 0);
            let mut text = FontManagerTextEngine::new();
            let mut frames = RetainedSceneTestHarness::new_at_scale(1.25);
            let size = Size::new(350.25, height * 3.0);
            let frame = frames.frame(&mut tree, root, Constraints::tight(size), &theme, &mut text, &builtin_registry());
            assert_eq!(tree.get_rect(root).unwrap().height, height * 3.0);
            let table = tree.node(root).unwrap().widget().as_any().downcast_ref::<ReadoutTable>().unwrap();
            let geometry = table.table_geometry(size.width);
            assert_eq!(geometry.header, height);
            assert_eq!(geometry.cell(2, Some(1)).bottom(), height * 3.0);
            assert!((geometry.cell(2, None).right() - size.width).abs() < 0.02);
            let output = captions(&frame.scene_root);
            for literal in ["Channel", "Reading", "Unit", "Station C", "▲ 19.40", "kPa", "Station F", "—"] {
                assert!(output.iter().any(|text| text.text == literal), "actual caption {literal}");
            }
            let value = output.iter().find(|text| text.text == "▲ 19.40").unwrap();
            assert_eq!(value.color, Color::BLACK.into());
            let run = text.shape_bound_text(&value.text, value.font_size, value.binding.as_ref().unwrap()).unwrap();
            let region = table.text_region_by_key(readout_table_key(1, 0, 1)).unwrap();
            assert_eq!(region.alignment, TextAlign::Right);
            assert!((value.position.x + run.width - region.rect.right()).abs() < 0.02);
            assert_eq!(table.text_region_at(region.rect.center().x, region.rect.center().y).unwrap().text, "▲ 19.40");
            assert!(table.text_region_at(region.rect.x, height * 3.0 + 1.0).is_none());
            let identity = table.id();
            use crate::{
                core::{
                    event::{FusedInputEvent, InteractionDomainState, PointerDevice, WindowId},
                    event_router::EventRouter,
                    math::Point,
                },
                runtime::binding_registry::BindingRegistry,
            };
            let mut router = EventRouter::new();
            let mut domain = InteractionDomainState::new();
            let mut bindings = BindingRegistry::new();
            let position = Point::new(value.position.x + run.width / 2.0, value.position.y + run.height / 2.0);
            for event in [
                FusedInputEvent::PointerDown {
                    window_id:   WindowId::PRIMARY,
                    time:        web_time::Instant::now(),
                    pos:         position,
                    device:      PointerDevice::Mouse,
                    button:      PointerButton::Primary,
                    click_count: 3,
                },
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time:      web_time::Instant::now(),
                    pos:       position,
                    device:    PointerDevice::Mouse,
                    button:    PointerButton::Primary,
                },
            ] {
                router.route_input_event(&mut tree, event, Some(root), &mut text, None, &mut domain, &mut bindings);
            }
            let table = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<ReadoutTable>().unwrap();
            assert_eq!(table.active_selection_key, Some(readout_table_key(1, 0, 1)));
            assert_eq!(table.text_selection.copy_to_clipboard().as_deref(), Some("▲ 19.40"));
            table.set_rows(vec![vec![
                ReadoutCell::strong("Station C"),
                ReadoutCell::reading(ValuePresentation::new("18.00", ValueDirection::None, ValueTone::Neutral)),
                ReadoutCell::plain("kPa"),
            ]]);
            assert_eq!(table.text_region_by_key(readout_table_key(1, 0, 1)).unwrap().text, "18.00");
            assert_eq!(table.id(), identity);
        }
    }
}
