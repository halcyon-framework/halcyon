use super::*;
use crate::model::selection_resolver::OptionId;

fn assert_current_cue(f: &MountedList, frame: &RetainedSceneTestFrame, theme: &Theme, owner: TreeWidgetId, accepted_row: usize) {
    let geometry = f.tree.combo_popup_input_geometry(owner).unwrap();
    let trigger = f.tree.get_absolute_paint_rect(f.tree.find_by_id(owner).unwrap()).unwrap();
    let top = trigger.y + geometry.rows.y + 4.0 + accepted_row as f32 * ROW_HEIGHT;
    let expected = RectF::new(trigger.x + geometry.rows.x + 2.0, top + 4.0, 3.0, ROW_HEIGHT - 8.0);
    let nodes = f.published_nodes(frame);
    let cue_layer = std::cell::Cell::new(None);

    assert!(
        scene_contains(&nodes, &|node| match node {
            SceneNode::Rect(face) if face.rect == expected && face.color == theme.colors.typography.secondary.into() => {
                cue_layer.set(Some(face.z_index));
                true
            }
            _ => false,
        }),
        "the actual resident popup publishes its accepted current bar at {expected:?}"
    );

    let cue_layer = cue_layer.get().unwrap();
    assert!(
        !scene_contains(&nodes, &|node| {
            let face = match node {
                SceneNode::Rect(face) => Some((face.rect, face.color.a, face.z_index)),
                SceneNode::RoundedRect(face) => Some((face.rect, face.color.a, face.z_index)),
                _ => None,
            };

            face.is_some_and(|(rect, alpha, layer)| alpha > 0.0 && rect.width > expected.width && rect.contains(expected.center()) && layer >= cue_layer)
        }),
        "the accepted cell cue stays above opaque candidate faces"
    );
}

#[test]
fn hal201_cell_integrated_popup_retains_current_beside_candidate_and_commits_through_its_source() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = MountedList::new();
        let row = f.rows[0];
        let owner = f.cells()[&row.raw().to_string()];
        f.tree.invalidate_theme(f.root, &Theme::light(), &theme);
        f.compose_with_theme(&theme);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(1)));

        // Keep this palette through the same provider and presentation checkpoints.
        // The general fixture's frame/open helpers explicitly use Light.
        let open = |f: &mut MountedList| {
            let trigger = f.tree.get_absolute_paint_rect(f.tree.find_by_id(owner).unwrap()).unwrap();
            f.pointer_down(trigger.center());
            f.pointer_up(trigger.center());
            f.phase_two();
            f.compose_with_theme(&theme);
            f.animation_time_secs += 0.25;
            f.frames.advance_transition_time(f.animation_time_secs);
            f.phase_two();
            let frame = f.compose_with_theme(&theme);
            let geometry = f
                .tree
                .combo_popup_input_geometry(owner)
                .expect("ordinary pointer opening publishes the real popup");
            let trigger = f.tree.get_absolute_paint_rect(f.tree.find_by_id(owner).unwrap()).unwrap();
            let point = Point::new(trigger.x + geometry.rows.x + 5.0, trigger.y + geometry.rows.y + 5.0);

            (point, frame)
        };

        let (point, frame) = open(&mut f);
        assert_current_cue(&f, &frame, &theme, owner, 1);

        let geometry = f.tree.combo_popup_input_geometry(owner).unwrap();
        let node = f.tree.find_by_id(owner).unwrap();
        let trigger = f.tree.get_absolute_paint_rect(node).unwrap();
        assert_eq!(geometry.rows.y, trigger.height + 3.0, "integrated menus keep the full cell anchor and detached gap");

        for pos in [
            trigger.center(),
            point,
            Point::new(point.x, point.y + ROW_HEIGHT),
            Point::new(f.view_width - 1.0, VIEW_HEIGHT - 1.0),
            point,
        ] {
            f.route(FusedInputEvent::PointerMove {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                delta: (0.0, 0.0),
                buttons: Default::default(),
            });
            let frame = f.compose_with_theme(&theme);

            assert!(f.combo(owner).is_popup_visible());
            assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(1)));
            assert_current_cue(&f, &frame, &theme, owner, 1);
            assert!(f.writes().is_empty());
        }

        let frame = f.compose_with_theme(&theme);
        let nodes = f.published_nodes(&frame);
        assert!(scene_contains(&nodes, &|node| matches!(node, SceneNode::Rect(face) if face.color == theme.colors.list.row_selected.into())));

        f.route(FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         Instant::now(),
            key_code:     KeyCode::Escape,
            physical_key: PhysicalKeyCode::Escape,
            reservation:  None,
            modifiers:    Modifiers::default(),
            repeat:       false,
        });
        f.phase_two();
        f.compose_with_theme(&theme);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(1)));
        let (point, _) = open(&mut f);
        f.pointer_down(point);
        f.pointer_up(point);
        f.phase_two();
        f.compose_with_theme(&theme);
        assert_eq!(f.writes(), vec![(row, f.choice_column, CellValue::String(PICKED.into()))]);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(0)));
        let (_, frame) = open(&mut f);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(0)));
        assert_current_cue(&f, &frame, &theme, owner, 0);
    }
}
