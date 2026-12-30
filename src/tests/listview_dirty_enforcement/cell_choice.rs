use super::*;
use crate::model::selection_resolver::OptionId;

#[test]
fn hal201_cell_integrated_popup_retains_current_beside_candidate_and_commits_through_its_source() {
    for theme in [Theme::dark(), Theme::light()] {
        let mut f = MountedList::new();
        let row = f.rows[0];
        let owner = f.cells()[&row.raw().to_string()];
        f.compose_with_theme(&theme);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(1)));
        let (point, _) = f.open_popup(owner);
        let geometry = f.tree.combo_popup_input_geometry(owner).unwrap();
        let node = f.tree.find_by_id(owner).unwrap();
        let trigger = f.tree.get_absolute_paint_rect(node).unwrap();
        assert_eq!(geometry.rows.y, trigger.height + 3.0, "integrated menus keep the full cell anchor and detached gap");
        f.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       point,
            device:    PointerDevice::Mouse,
            delta:     (0.0, 0.0),
            buttons:   Default::default(),
        });
        let frame = f.compose_with_theme(&theme);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(1)));
        let nodes = f.published_nodes(&frame);
        assert!(scene_contains(&nodes, &|node| matches!(node, SceneNode::Rect(face) if face.color == theme.colors.list.row_selected.into())));
        assert!(f.writes().is_empty());

        f.route(FusedInputEvent::KeyDown {
            window_id:    WindowId::PRIMARY,
            time:         Instant::now(),
            key_code:     KeyCode::Escape,
            physical_key: PhysicalKeyCode::Escape,
            reservation:  None,
            modifiers:    Modifiers::default(),
            repeat:       false,
        });
        f.frame();
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(1)));
        let (point, _) = f.open_popup(owner);
        f.pointer_down(point);
        f.pointer_up(point);
        f.frame();
        assert_eq!(f.writes(), vec![(row, f.choice_column, CellValue::String(PICKED.into()))]);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(0)));
        f.open_popup(owner);
        assert_eq!(f.combo(owner).selected_option(), Some(OptionId::from_raw(0)));
    }
}
