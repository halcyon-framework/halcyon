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
    prelude::TreeWidgetId,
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
fn readout_numeric_segmented_fit_hits_ranges_and_copy_share_source_offsets() {
    use crate::core::{event::KeyboardAuthorityMode, scene::SceneBuilder};

    let source = "▲ 19.40";
    let mut engine = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        for overflow in [ReadoutTextOverflow::Clip, ReadoutTextOverflow::Ellipsis] {
            for width in [200.5, 50.25, 4.0, 0.0] {
                let mut table = ReadoutTable::new(
                    vec![ReadoutColumn::numeric("Reading", 1.0)],
                    vec![vec![ReadoutCell::reading(ValuePresentation::new(
                        "19.40",
                        ValueDirection::Above,
                        ValueTone::Warning,
                    ))]],
                )
                .with_density(DensityMode::Regular)
                .with_overflow(overflow);
                let mut tree = WidgetTree::new();
                table.layout(&mut LayoutContext::new(&mut tree, &mut engine, &theme), Constraints::tight(Size::new(width, 48.0)), &[]);
                let geometry = table.table_geometry(width);
                let mut region = table.region(&geometry, 0, Some(0));
                region.rect.x += 31.5;
                region.rect.y += 47.25;
                let fitted = fit_readout_text_measured(source, region.rect.width, overflow, |candidate, length| {
                    numeric::PreparedNumeric::shape(&mut engine, candidate, region.font, ValueDirection::Above, length).width
                });
                assert!(source.is_char_boundary(fitted.source_len));
                let prepared = numeric::PreparedNumeric::shape(&mut engine, &fitted.display, region.font, ValueDirection::Above, fitted.source_len);
                let origin = text_origin(region.rect, prepared.width, TextAlign::Right);
                if overflow == ReadoutTextOverflow::Clip && region.rect.width > 0.0 {
                    assert_eq!(fitted.source_len, source.len());
                }

                let mut hit = ReadoutTextRegion::new(region.key, region.rect, source, region.font, overflow);
                hit.alignment = TextAlign::Right;
                hit.numeric = Some(ValueDirection::Above);
                let mut event = EventContext::new(
                    TreeWidgetId(1),
                    std::ptr::null_mut(),
                    1,
                    std::ptr::null_mut(),
                    Some(&mut engine),
                    None,
                    false,
                    false,
                    KeyboardAuthorityMode::Navigation,
                );
                if !fitted.display.is_empty() {
                    assert_eq!(text_offset_for_region(&mut event, &hit, origin), 0);
                    assert_eq!(text_offset_for_region(&mut event, &hit, region.rect.right()), source.len());
                    if prepared.value_start == 4 && fitted.source_len > 4 {
                        assert_eq!(text_offset_for_region(&mut event, &hit, origin + prepared.marker.as_ref().unwrap().width), 4);
                    }
                }
                drop(event);

                let mut selection = ReadOnlyTextSelection::new(TextSelectionPolicy::Enabled, source.into());
                selection.select_all();
                let mut scene = SceneBuilder::new();
                let icons = builtin_registry();
                let timeline = Default::default();
                let animations = Default::default();
                let mut overlays = Vec::new();
                let mut tips = Vec::new();
                let mut paint = PaintContext::new(
                    &tree,
                    &mut scene,
                    &theme,
                    &mut engine,
                    &icons,
                    0,
                    &timeline,
                    &animations,
                    &mut overlays,
                    &mut tips,
                    1.25,
                    None,
                    KeyboardAuthorityMode::Navigation,
                );
                draw_region(&mut paint, &region, overflow, Color::BLACK, Some(&selection), true);
                let output = captions(&scene.build().root);
                assert_eq!(output.iter().map(|text| text.text.as_str()).collect::<String>(), fitted.display);
                for text in &output {
                    let run = engine.shape_bound_text(&text.text, text.font_size, text.binding.as_ref().unwrap()).unwrap();
                    assert!(
                        (text.position.x
                            - if text.text.starts_with('▲') {
                                origin
                            } else {
                                origin + prepared.marker.as_ref().map_or(0.0, |run| run.width)
                            })
                        .abs()
                            < 0.01
                    );
                    if fitted.source_len == 0 {
                        assert!(text.backgrounds.is_empty(), "a synthetic suffix has no source selection");
                    } else if !run.glyphs.is_empty() && fitted.source_len == source.len() {
                        assert!(!text.backgrounds.is_empty(), "each genuine selected run has its own backgrounds");
                    }
                }
                assert_eq!(selection.copy_to_clipboard().as_deref(), Some(source));
            }
        }
    }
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
            for literal in ["Channel", "Reading", "Unit", "Station C", "▲ ", "19.40", "kPa", "Station F", "—"] {
                assert!(output.iter().any(|text| text.text == literal), "actual caption {literal}");
            }
            let marker = output.iter().find(|text| text.text == "▲ ").unwrap();
            let value = output.iter().find(|text| text.text == "19.40").unwrap();
            assert_eq!(value.color, Color::BLACK.into());
            let run = text.shape_bound_text(&value.text, value.font_size, value.binding.as_ref().unwrap()).unwrap();
            let marker_run = text.shape_bound_text(&marker.text, marker.font_size, marker.binding.as_ref().unwrap()).unwrap();
            assert_ne!(marker.binding, value.binding, "only the uncovered marker uses fallback");
            assert!((marker.position.x + marker_run.width - value.position.x).abs() < 0.02);
            assert!((marker.position.y + marker_run.ascent - value.position.y - run.ascent).abs() < 0.02);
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
