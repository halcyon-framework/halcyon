use super::*;

#[test]
fn control_room_window_dropdown_has_the_selector_face_in_each_palette() {
    for (theme, face, disabled) in [(Theme::dark(), 0x34363a, 0x242527), (Theme::light(), 0xefefef, 0xeaeaea)] {
        for state in [
            ControlChromeState::Hovered,
            ControlChromeState::Focused,
            ControlChromeState::Pressed,
            ControlChromeState::Disabled,
        ] {
            let appearance = StatePaint::resolve(&theme, Kind::Dropdown, state);
            assert_eq!(appearance.face, Color::from_hex(if state == ControlChromeState::Disabled { disabled } else { face }));
            assert_eq!(
                appearance.ink,
                if state == ControlChromeState::Disabled {
                    theme
                        .control_chrome(ControlChromeCategory::RecessedEditable, state, ControlValidationState::Neutral)
                        .content_color
                } else {
                    theme.colors.typography.primary
                }
            );
        }
    }
}

#[test]
fn control_room_comparative_tones_have_distinct_faces_and_readable_state_ink() {
    let states = [ControlChromeState::Hovered, ControlChromeState::Focused, ControlChromeState::Pressed];
    for (kind, faces, edges, ink) in [
        (Kind::Primary, [0xd3d7da, 0xb9bec2, 0x9a9fa3], [0xcfd3d6; 3], 0x121314),
        (Kind::Destructive, [0x5e2c29, 0x4a2624, 0x2a1c1c], [0xd65a50, 0xb8483f, 0xb8483f], 0xf4a59f),
    ] {
        for (index, state) in states.into_iter().enumerate() {
            assert_eq!(
                StatePaint::resolve(&Theme::dark(), kind, state),
                StatePaint {
                    face: Color::from_hex(faces[index]),
                    edge: Color::from_hex(edges[index]),
                    ink:  Color::from_hex(ink),
                }
            );
        }
    }

    let light = Theme::light();
    for (index, state) in states.into_iter().enumerate() {
        let primary = StatePaint::resolve(&light, Kind::Primary, state);
        assert_eq!(
            primary.face,
            [
                light.colors.accents.hover,
                light.colors.accents.primary,
                light.colors.accents.primary.lerp(light.colors.typography.primary, 0.18)
            ][index]
        );
        assert_eq!((primary.edge, primary.ink), (light.colors.accents.primary, Color::WHITE));
        let destructive = StatePaint::resolve(&light, Kind::Destructive, state);
        let (base, amount) = [
            (light.colors.controls.background_hover, 0.18),
            (light.colors.controls.background, 0.10),
            (light.colors.controls.background_pressed, 0.24),
        ][index];
        assert_eq!(destructive.face, base.lerp(light.colors.semantic.error, amount));
        assert_eq!((destructive.edge, destructive.ink), (light.colors.semantic.error, Color::from_hex(0xa9231d)));
    }

    for theme in [Theme::dark(), light] {
        for kind in [Kind::Primary, Kind::Destructive] {
            let colors = states.map(|state| StatePaint::resolve(&theme, kind, state).face);
            assert!(colors[0] != colors[1] && colors[1] != colors[2] && colors[0] != colors[2]);
            let disabled = StatePaint::resolve(&theme, kind, ControlChromeState::Disabled);
            let ordinary = theme.control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Disabled, ControlValidationState::Neutral);
            assert_eq!((disabled.face, disabled.edge, disabled.ink), (ordinary.fill.unwrap(), ordinary.border_color, ordinary.content_color));
            assert_ne!(disabled.ink, StatePaint::resolve(&theme, kind, ControlChromeState::Focused).ink);
        }
    }
}

#[test]
fn control_room_comparative_numeric_marks_are_filled_seven_by_four_triangles() {
    let number = Specimen::new(Kind::Number, ControlChromeState::Focused, "1450");
    assert!(!number.hit_testable());
    assert_eq!(number.parts[0].0.text, "rpm");
    for arrow in number.arrows.as_ref().unwrap() {
        assert_eq!((arrow.viewbox_width, arrow.viewbox_height), (8.0, 8.0));
        assert_eq!(arrow.layers.len(), 1);
        assert_eq!(arrow.layers[0].path.bounds(), RectF::new(0.5, 2.0, 7.0, 4.0));
        assert_eq!(arrow.default_mode, halcyon::core::icon::IconRenderMode::Fill);
    }
}
