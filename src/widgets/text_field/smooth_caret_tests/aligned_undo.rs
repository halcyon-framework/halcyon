use super::*;
use std::{cell::RefCell, rc::Rc};

fn command() -> Modifiers {
    Modifiers {
        meta: cfg!(target_os = "macos"),
        ctrl: !cfg!(target_os = "macos"),
        ..Default::default()
    }
}

fn history_shortcut(f: &mut Fixture, redo: bool) {
    f.route(FusedInputEvent::TextInput {
        window_id: WindowId::PRIMARY,
        time:      f.time,
        text:      "z".into(),
        modifiers: Modifiers { shift: redo, ..command() },
    });
}

fn routed_history_before_motion_geometry(alignment: TextAlign) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let sink = changes.clone();
    let mut field = TextField::new().with_text("1450").with_text_align(alignment);
    field.set_on_change(move |text| sink.borrow_mut().push(text.to_owned()));
    let mut f = Fixture::with_field(field);
    assert!(f.field().cached_paint_rect_width.get() > 0.0);
    assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
    f.insert("6");
    assert_eq!(f.field().text(), "14506");
    f.tick(0.010);
    // The existing Left-aligned typing reveal owns its leg until it settles.
    f.tick(0.060);
    let before_navigation = f.field().smooth_caret.projection;
    f.key(KeyCode::Left, Modifiers::default());
    f.tick(0.070);
    assert!(
        f.field().smooth_caret.handle.is_some(),
        "{alignment:?}: prior={:?}, current={:?}, fresh={}, snap={}",
        before_navigation.map(|p| (p.destination.x, p.space.metrics)),
        f.field().smooth_caret.projection.map(|p| (p.destination.x, p.space.metrics)),
        f.field().caret_geometry_fresh(),
        f.field().smooth_caret.snap,
    );

    history_shortcut(&mut f, false);
    assert_eq!(f.field().text(), "1450");
    assert_eq!(f.field().state.cursor.pos, 4);
    assert!(f.field().state.selection.is_empty());
    assert!(f.field().state.undo_history.can_redo());
    assert_eq!(&*changes.borrow(), &["14506", "1450"]);
    assert!(f.field().layout_dirty.get(), "Undo legitimately awaits its next Layout");
    f.tick(0.080);
    assert!(f.field().smooth_caret.handle.is_none());
    assert!(f.field().smooth_caret.pending.is_none());
    assert!((f.painted_x() - f.canonical_x()).abs() < 0.01);

    history_shortcut(&mut f, true);
    assert_eq!(f.field().text(), "14506");
    assert_eq!(f.field().state.cursor.pos, 5, "Redo restores the edit's recorded after-cursor");
    assert!(f.field().state.selection.is_empty());
    assert_eq!(&*changes.borrow(), &["14506", "1450", "14506"]);
    f.tick(0.090);
    assert!((f.painted_x() - f.canonical_x()).abs() < 0.01);
    f.tick(0.100);
    assert!(f.field().smooth_caret.handle.is_none(), "fresh requalification is static");
    f.key(KeyCode::Left, Modifiers::default());
    f.tick(0.110);
    assert!(f.field().smooth_caret.handle.is_some(), "later eligible navigation remains smooth");
    assert_eq!(&*changes.borrow(), &["14506", "1450", "14506"]);
}

#[test]
fn aligned_undo_right_routes_history_before_motion_geometry() {
    routed_history_before_motion_geometry(TextAlign::Right);
}

#[test]
fn aligned_undo_center_and_left_keep_the_same_history_and_caret_contract() {
    for alignment in [TextAlign::Center, TextAlign::Left] {
        routed_history_before_motion_geometry(alignment);
    }
}

#[test]
fn aligned_undo_equal_byte_revision_restores_directed_selection_and_callbacks() {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let sink = changes.clone();
    let mut field = TextField::new().with_text("iiii").with_text_align(TextAlign::Right);
    field.set_on_change(move |text| sink.borrow_mut().push(text.to_owned()));
    let mut f = Fixture::with_field(field);
    let original_width = f.field().text_width_from_boundaries();
    let shift = Modifiers {
        shift: true,
        ..Default::default()
    };
    f.key(KeyCode::Left, shift);
    f.key(KeyCode::Left, shift);
    let original_cursor = f.field().state.cursor.pos;
    let original_selection = f.field().state.selection.clone();
    assert!(original_selection.head < original_selection.anchor);

    f.insert("WW");
    assert_eq!(f.field().text(), "iiWW");
    let edited_cursor = f.field().state.cursor.pos;
    let edited_selection = f.field().state.selection.clone();
    assert!(edited_selection.is_empty());
    f.tick(0.010);
    assert!((f.field().text_width_from_boundaries() - original_width).abs() > 0.1);

    history_shortcut(&mut f, false);
    assert_eq!(f.field().text(), "iiii");
    assert_eq!(f.field().state.cursor.pos, original_cursor);
    assert_eq!(f.field().state.selection, original_selection);
    assert!(!f.field().caret_geometry_fresh(), "equal byte length does not qualify an old revision");
    assert!(f.field().state.undo_history.can_redo());
    assert_eq!(&*changes.borrow(), &["iiWW", "iiii"]);
    f.tick(0.020);
    assert_eq!(f.field().state.selection, original_selection);
    assert!(f.field().smooth_caret.handle.is_none());

    history_shortcut(&mut f, true);
    assert_eq!(f.field().text(), "iiWW");
    assert_eq!(f.field().state.cursor.pos, edited_cursor);
    assert_eq!(f.field().state.selection, edited_selection);
    assert!(f.field().state.undo_history.can_undo());
    assert!(!f.field().state.undo_history.can_redo());
    assert_eq!(&*changes.borrow(), &["iiWW", "iiii", "iiWW"]);
    f.tick(0.030);
    assert!((f.painted_x() - f.canonical_x()).abs() < 0.01);
}

#[test]
fn aligned_undo_captured_silent_projection_retires_motion_before_layout() {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let sink = changes.clone();
    let mut field = TextField::new().with_text("iiii").with_text_align(TextAlign::Right);
    field.set_on_change(move |text| sink.borrow_mut().push(text.to_owned()));
    let mut f = Fixture::with_field(field);
    let original_width = f.field().text_width_from_boundaries();
    let handle = f.tree.widget_handle::<TextField>(f.field).unwrap();
    f.key(KeyCode::Left, Modifiers::default());
    f.tick(0.010);
    assert!(f.field().smooth_caret.handle.is_some());

    f.tree
        .update_widget(&handle, |field, effects| {
            field.set_text("WWWW");
            effects.invalidate_layout();
        })
        .unwrap();
    assert_eq!(f.field().text(), "WWWW");
    assert!(!f.field().caret_geometry_fresh());
    assert_eq!(f.domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Capture);
    assert!(changes.borrow().is_empty());
    f.tick(0.020);
    assert_eq!(f.tree.node(f.field).unwrap().id, f.owner);
    assert!(f.field().smooth_caret.handle.is_none());
    assert!(f.field().smooth_caret.pending.is_none());
    assert!((f.field().text_width_from_boundaries() - original_width).abs() > 0.1);
    assert!((f.painted_x() - f.canonical_x()).abs() < 0.01);

    f.tick(0.030);
    assert!(f.field().smooth_caret.handle.is_none(), "fresh cache requalification cannot restart an old leg");
    f.key(KeyCode::Left, Modifiers::default());
    f.tick(0.040);
    assert!(f.field().smooth_caret.handle.is_some());
    assert!(changes.borrow().is_empty(), "rendering and silent projection publish no edit");
}
