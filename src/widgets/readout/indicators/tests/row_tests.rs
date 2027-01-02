use super::*;

#[test]
fn numeric_value_font_and_baseline_are_continuous_across_tones_and_markers() {
    let mut text = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        for size in [ValueReadoutSize::Summary, ValueReadoutSize::Intermediate, ValueReadoutSize::Large] {
            for row in [false, true] {
                let mut reference = None;
                for emphasis in [ValueEmphasis::Neutral, ValueEmphasis::Warning, ValueEmphasis::Critical] {
                    for direction in [ValueDirection::None, ValueDirection::Above, ValueDirection::Below] {
                        let mut reading = ValueReadout::new("19.40", "kPa").unwrap().with_size(size);
                        if row {
                            reading = reading.with_row();
                        }
                        reading.set_emphasis(emphasis);
                        reading.set_direction(direction);
                        let nodes = text_nodes(&paint_at(&reading, &theme, &mut text, RectF::new(13.25, 7.5, 320.5, 44.0), None));
                        let value = nodes.iter().find(|run| run.text == "19.40").unwrap();
                        let shaped = text.shape_bound_text(&value.text, value.font_size, value.binding.as_ref().unwrap()).unwrap();
                        let preferred = theme
                            .ui_text(value.font_size, DesktopFont::Medium)
                            .binding(&text.font_face_catalog().unwrap())
                            .unwrap();
                        assert_eq!(value.binding.as_ref(), Some(&preferred));
                        let facts = (value.binding.clone(), value.font_size, value.position.y + shaped.ascent);
                        assert_eq!(reference.get_or_insert_with(|| facts.clone()), &facts, "the authored number retains its actual font, size and baseline");

                        let marker = nodes.iter().find(|run| matches!(run.text.as_str(), "▲ " | "▼ "));
                        assert_eq!(marker.is_some(), direction != ValueDirection::None);
                        if let Some(marker) = marker {
                            let shaped_marker = text.shape_bound_text(&marker.text, marker.font_size, marker.binding.as_ref().unwrap()).unwrap();
                            assert_ne!(marker.binding, value.binding);
                            assert!((marker.position.x + shaped_marker.width - value.position.x).abs() < 0.01);
                            assert!((marker.position.y + shaped_marker.ascent - value.position.y - shaped.ascent).abs() < 0.01);
                        }
                    }
                }
            }
        }
    }
}

fn clips(nodes: &[SceneNode]) -> Vec<RectF> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Clip(node) => {
                let mut result = vec![node.rect];
                result.extend(clips(&node.children));
                result
            }
            SceneNode::RetainedFragment(node) => clips(&node.children),
            _ => Vec::new(),
        })
        .collect()
}

fn faces(nodes: &[SceneNode]) -> Vec<(RectF, crate::core::scene::Color, u32)> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Rect(node) => vec![(node.rect, node.color, node.z_index)],
            SceneNode::Clip(node) => faces(&node.children),
            SceneNode::RetainedFragment(node) => faces(&node.children),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn value_readout_row_shared_numeric_direction_unit_slot_and_key_clipping() {
    let mut text = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        for direction in [ValueDirection::Above, ValueDirection::Below, ValueDirection::None] {
            for keyed in [false, true] {
                let mut reading = ValueReadout::new("18.20", "kPa").unwrap().with_row();
                if keyed {
                    reading = reading.with_row_caption("Independent pressure reference").unwrap();
                }
                assert_eq!(reading.set_direction(direction), direction != ValueDirection::None);
                assert!(!reading.set_direction(direction));
                assert!(!reading.set_content("18.20", "kPa").unwrap());
                reading.set_emphasis(ValueEmphasis::Warning);
                let caption = match direction {
                    ValueDirection::Above => "▲ 18.20",
                    ValueDirection::Below => "▼ 18.20",
                    ValueDirection::None => "18.20",
                };
                for width in [320.5, 118.25, 28.0, 0.0] {
                    let rect = RectF::new(13.25, 7.5, width, 22.0);
                    let nodes = paint_at(&reading, &theme, &mut text, rect, Some(theme.colors.surfaces.level1));
                    if width == 0.0 {
                        assert!(text_nodes(&nodes).is_empty());
                        continue;
                    }
                    let emitted = text_nodes(&nodes);
                    let unit = emitted.iter().find(|run| run.text == "kPa").unwrap();
                    assert_eq!(unit.color, theme.colors.typography.secondary.into());
                    let ur = text.shape_bound_text(&unit.text, unit.font_size, unit.binding.as_ref().unwrap()).unwrap();
                    assert!((unit.position.x - (rect.right() - (ur.width + 6.0).min(width))).abs() < 0.001);
                    let all_clips = clips(&nodes);
                    assert!(
                        all_clips
                            .iter()
                            .all(|clip| clip.x >= rect.x && clip.right() <= rect.right() + 0.001 && clip.y >= rect.y && clip.bottom() <= rect.bottom() + 0.001)
                    );
                    if width > 200.0 {
                        let value = emitted.iter().find(|run| run.text == "18.20").unwrap();
                        let marker = emitted.iter().find(|run| matches!(run.text.as_str(), "▲ " | "▼ "));
                        assert_eq!(format!("{}{}", marker.map_or("", |run| run.text.as_str()), value.text), caption);
                        let vr = text.shape_bound_text(&value.text, value.font_size, value.binding.as_ref().unwrap()).unwrap();
                        assert!(((value.position.y + vr.ascent) - (unit.position.y + ur.ascent)).abs() < 0.001);
                        let fill = faces(&nodes)
                            .into_iter()
                            .find(|(_, color, _)| *color == theme.colors.semantic.warning.into())
                            .unwrap();
                        assert!(fill.0.right() + 6.0 <= unit.position.x + 0.001);
                        assert!(value.position.x >= fill.0.x + 6.0 - 0.001 && value.position.x + vr.width <= fill.0.right() - 6.0 + 0.001);
                        assert!(fill.2 < value.z_index, "glyphs are strictly above the shared semantic face");
                        assert_eq!((fill.2, value.z_index), (3, 4));
                        assert!(!vr.glyphs.is_empty());
                        if keyed {
                            let key = emitted.iter().find(|run| run.text == "Independent pressure reference").unwrap();
                            let kr = text.shape_bound_text(&key.text, key.font_size, key.binding.as_ref().unwrap()).unwrap();
                            assert!(((key.position.y + kr.ascent) - (value.position.y + vr.ascent)).abs() < 0.001);
                            assert!(all_clips.iter().any(|clip| clip.x == rect.x && clip.right() <= fill.0.x - 6.0 + 0.001));
                        }
                    }
                    let seams = faces(&nodes)
                        .into_iter()
                        .filter(|(face, color, _)| *color == theme.colors.borders.subtle.into() && face.height == 1.0)
                        .count();
                    assert_eq!(seams, usize::from(keyed));
                }
                assert_eq!(reading.value(), "18.20");
                assert_eq!(reading.direction(), direction);
                assert!(!reading.hit_testable() && !reading.focusable() && !reading.needs_animation());
            }
        }
    }
}

#[test]
fn value_readout_row_single_numeric_owner_retains_text_for_unit_tone_and_refusal() {
    let mut reading = ValueReadout::new("18.20", "kPa").unwrap().with_row();
    let text = reading.value().as_ptr();
    let prepared = reading.presentation.display_text().as_ptr();
    assert!(reading.set_content("18.20", "Pa").unwrap());
    assert_eq!(reading.value().as_ptr(), text);
    assert_eq!(reading.presentation.display_text().as_ptr(), prepared);
    assert!(reading.set_emphasis(ValueEmphasis::Warning));
    assert_eq!(reading.value().as_ptr(), text);
    assert_eq!(reading.presentation.display_text().as_ptr(), prepared);
    assert!(!reading.set_emphasis(ValueEmphasis::Warning));
    assert!(reading.set_direction(ValueDirection::Below));
    assert_eq!(reading.value().as_ptr(), text);
    assert_eq!(reading.presentation.display_text(), "▼ 18.20");
    let prepared = reading.presentation.display_text().as_ptr();
    assert!(reading.set_emphasis(ValueEmphasis::Critical));
    assert_eq!(reading.presentation.display_text().as_ptr(), prepared);
    assert!(reading.set_content("changed", "bad\nunit").is_err());
    assert_eq!((reading.value(), reading.unit(), reading.direction(), reading.presentation.tone()), ("18.20", "Pa", ValueDirection::Below, ValueTone::Error));
    assert_eq!(reading.presentation.display_text().as_ptr(), prepared);
    assert!(!reading.set_content("18.20", "Pa").unwrap());
    for theme in [Theme::dark(), Theme::light()] {
        let nodes = paint_at(&reading, &theme, &mut FontManagerTextEngine::new(), RectF::new(7.5, 9.0, 240.0, 26.0), None);
        let emitted = text_nodes(&nodes);
        assert!(emitted.iter().any(|run| run.text == "▼ "));
        assert!(emitted.iter().any(|run| run.text == "18.20"));
        assert!(emitted.iter().any(|run| run.text == "Pa"));
    }
}

#[test]
fn value_presentation_selected_cell_semantic_fill_and_glyph_order() {
    let tree = WidgetTree::new();
    let icons = crate::core::icons::builtin_registry();
    let timeline = Default::default();
    let interpolated = Default::default();
    let rect = RectF::new(13.5, 8.0, 142.0, 24.0);
    let mut text = FontManagerTextEngine::new();
    for theme in [Theme::dark(), Theme::light()] {
        for tone in [ValueTone::Warning, ValueTone::Error] {
            let mut scene = SceneBuilder::new();
            let mut overlays = Vec::new();
            let mut tips = Vec::new();
            let mut cx = PaintContext::new(
                &tree,
                &mut scene,
                &theme,
                &mut text,
                &icons,
                0,
                &timeline,
                &interpolated,
                &mut overlays,
                &mut tips,
                2.0,
                None,
                crate::core::event::KeyboardAuthorityMode::Navigation,
            );
            cx.scene.push_rect(rect, theme.colors.list.row_selected_inactive, 2, None);
            ValuePresentation::new("42.75", ValueDirection::Above, tone).paint(&mut cx, rect, true, 13.0, 6.0);
            let nodes = scene.build().root;
            let emitted = text_nodes(&nodes);
            let run = emitted.iter().find(|run| run.text == "42.75").unwrap();
            assert!(emitted.iter().any(|run| run.text == "▲ "));
            let shaped = text.shape_bound_text(&run.text, run.font_size, run.binding.as_ref().unwrap()).unwrap();
            assert!(!shaped.glyphs.is_empty());
            let material = match tone {
                ValueTone::Warning => theme.colors.semantic.warning,
                ValueTone::Error => theme.colors.semantic.error,
                _ => unreachable!(),
            };
            let face = faces(&nodes).into_iter().find(|(_, color, _)| *color == material.into()).unwrap();
            assert_eq!(face.0, rect);
            assert_eq!((face.2, run.z_index), (3, 4));
            assert!(2 < face.2 && run.z_index < 5);
        }
    }
}

#[test]
fn value_readout_row_natural_extent_units_empty_and_refused_key() {
    let mut text = FontManagerTextEngine::new();
    let icons = crate::core::icons::builtin_registry();
    let cases = [
        ("—", "", None, false),
        ("0.0012", "m³/h", Some("Output"), false),
        ("Available", "", Some("Standby"), false),
        ("2.38", "bar", Some("Lube oil pressure"), false),
        ("2026-12-28 · Pass", "", Some("Last standby test"), false),
        ("12.50", "bar", Some("Setpoint"), false),
        ("12:54:08", "", Some("Last update"), false),
        ("18.20", "kilonewton metres per second", Some("Measured load"), false),
        ("2.38", "bar", None, true),
        ("Available", "", None, true),
        ("18.20", "kilonewton metres per second", None, true),
    ];
    let mut measurements = 0;
    for mut theme in [Theme::dark(), Theme::light()] {
        let font_size = 15.0;
        theme.typography.font_size = font_size;
        for (value, unit, key, column) in cases {
            let mut display = ValueReadout::new(value, unit).unwrap().with_row();
            if let Some(key) = key {
                display = display.with_row_caption(key).unwrap();
            }
            if column {
                display = display.with_unit_column();
            }

            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(display), None, 0);
            let mut harness = RetainedSceneTestHarness::new_at_scale(1.5);
            harness.frame(&mut tree, root, Constraints::new(0.0, f32::INFINITY, 0.0, f32::INFINITY), &theme, &mut text, &icons);
            let natural = tree.get_rect(root).unwrap();
            let measured = theme.ui_text(font_size, DesktopFont::Medium).shape(&mut text, value);
            assert!(natural.width >= measured.width + 12.0);
            let unit_width = if unit.is_empty() {
                0.0
            } else {
                theme.ui_body((font_size - 1.0).max(10.0)).shape(&mut text, unit).width
            };
            let slot = if column {
                unit_width.max(44.0)
            } else if unit.is_empty() {
                0.0
            } else {
                unit_width + 6.0
            };
            let gap = if slot > 0.0 { 6.0 } else { 0.0 };
            assert!(natural.width >= measured.width + 12.0 + gap + slot);
            assert!(natural.height >= 22.0);
            let display = tree.node(root).unwrap().widget().as_any().downcast_ref::<ValueReadout>().unwrap();
            assert_eq!(display.unit(), unit);

            let rect = RectF::new(13.25, 7.5, 512.5, 28.0);
            let nodes = paint_at(display, &theme, &mut text, rect, None);
            let emitted = text_nodes(&nodes);
            let value_node = emitted.iter().find(|run| run.text == value).unwrap();
            let vr = text
                .shape_bound_text(&value_node.text, value_node.font_size, value_node.binding.as_ref().unwrap())
                .unwrap();
            let value_end = value_node.position.x + vr.width;
            assert!((value_end - (rect.right() - slot - gap - 6.0)).abs() < 0.001);
            let unit_node = emitted.iter().find(|run| run.text == unit);
            let trailing = if unit.is_empty() {
                assert!(unit_node.is_none(), "a reserved empty column emits no unit");
                value_end
            } else {
                let node = unit_node.unwrap();
                let run = text.shape_bound_text(&node.text, node.font_size, node.binding.as_ref().unwrap()).unwrap();
                assert!((node.position.x - (rect.right() - slot)).abs() < 0.001);
                assert!((value_node.position.y + vr.ascent - node.position.y - run.ascent).abs() < 0.001);
                node.position.x + run.width
            };
            if !column {
                assert!((trailing - (rect.right() - 6.0)).abs() < 0.001, "{value}/{unit}: full reading must share the trailing edge");
                measurements += 1;
                eprintln!(
                    "value_readout_row_ dark={} font={font_size} value={value:?} unit={unit:?} unit_advance={unit_width} trailing={trailing} edge={}",
                    theme.is_dark(),
                    rect.right() - 6.0
                );
            }
            if unit == "kilonewton metres per second" {
                assert!(unit_width > 44.0, "this unit must exercise real slot expansion");
            }
        }
    }
    assert_eq!(measurements, 16);
    assert!(matches!(ValueReadout::new("7.0", "V").unwrap().with_row_caption("bad\u{2028}key"), Err(ReadoutContentError::Text)));
}
