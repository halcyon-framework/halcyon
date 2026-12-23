//! Focused owner-local proof using real public tree/layout/router paths.
//! The router activation hook case establishes its explicit engine pulse path;
//! ordinary App raw-key admission requires separate native qualification.

use std::{cell::RefCell, collections::HashSet, rc::Rc, time::Instant};

use halcyon::{
    core::{
        app::{compute_absolute_paint_rects, compute_absolute_positions, layout_tree, paint_tree},
        event::{
            CancellationReason, FusedInputEvent, InteractionDomainState, KeyCode, Modifiers, PhysicalKeyCode, PointerButton, PointerButtonsState,
            PointerDevice, PointerId, WindowId,
        },
        event_router::EventRouter,
        layout::Constraints,
        math::{Point, Size},
        paint::LAYER_CONTENT,
        rect_authority::LayoutAuthorityGuard,
        theme::Theme,
        widget::Widget,
        widget_tree::{ControlSubtreePlacement, NodeId, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    runtime::binding_registry::BindingRegistry,
    widgets::text_field::TextField,
};

use crate::{
    controls::{Discrete, Role, Scalar},
    layout::{FamilyPanel, GalleryLayout},
    model::{Family, Intent, Model},
};

struct Fixture {
    tree:     WidgetTree,
    root:     NodeId,
    router:   EventRouter,
    domain:   InteractionDomainState,
    text:     FontManagerTextEngine,
    bindings: BindingRegistry,
}

impl Fixture {
    fn new(widget: impl Widget + 'static, height: f32) -> Self {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(widget), None, 0);
        let mut text = FontManagerTextEngine::new();
        {
            let _guard = LayoutAuthorityGuard::enter();
            layout_tree(&mut tree, root, Constraints::tight(Size::new(300.0, height)), &Theme::default(), &mut text, None);
            compute_absolute_positions(&mut tree, root, Point::zero());
            compute_absolute_paint_rects(&mut tree, root, Point::zero());
            tree.compute_viewports(root);
        }

        Self {
            tree,
            root,
            router: EventRouter::new(),
            domain: InteractionDomainState::new(),
            text,
            bindings: BindingRegistry::new(),
        }
    }

    fn route(&mut self, event: FusedInputEvent) {
        self.router
            .route_input_event(&mut self.tree, event, Some(self.root), &mut self.text, None, &mut self.domain, &mut self.bindings);
    }

    fn down(&mut self, x: f32, y: f32) {
        self.route(FusedInputEvent::PointerDown {
            window_id:   WindowId::PRIMARY,
            time:        Instant::now(),
            pos:         Point::new(x, y),
            device:      PointerDevice::Mouse,
            button:      PointerButton::Primary,
            click_count: 1,
        });
    }

    fn up(&mut self, x: f32, y: f32) {
        self.route(FusedInputEvent::PointerUp {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       Point::new(x, y),
            device:    PointerDevice::Mouse,
            button:    PointerButton::Primary,
        });
    }

    fn motion(&mut self, x: f32, y: f32) {
        self.route(FusedInputEvent::PointerMove {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            pos:       Point::new(x, y),
            delta:     (0.0, 0.0),
            device:    PointerDevice::Mouse,
            buttons:   PointerButtonsState {
                primary:   true,
                secondary: false,
                auxiliary: false,
            },
        });
    }

    fn drag(&mut self, from: Point, to: Point) {
        self.down(from.x, from.y);
        self.route(FusedInputEvent::DragStart {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            origin:    from,
            button:    PointerButton::Primary,
        });
        self.route(FusedInputEvent::DragUpdate {
            window_id: WindowId::PRIMARY,
            time:      Instant::now(),
            origin:    from,
            current:   to,
            delta:     (to.x - from.x, to.y - from.y),
            button:    PointerButton::Primary,
        });
    }

    fn read<W: Widget, R>(&self, read: impl FnOnce(&W) -> R) -> R {
        let handle = self.tree.widget_handle::<W>(self.root).expect("fixture's actual mounted type");
        self.tree.read_widget(&handle, read).expect("fixture's live handle")
    }
}

#[test]
fn each_family_keeps_independent_values_and_checked_action_counts() {
    assert_eq!(Family::ALL.len(), 27);
    assert_eq!(&Family::ALL[..4], &[Family::Classic, Family::Soft, Family::Web, Family::Instrument]);
    assert_eq!(Family::ALL.iter().map(|f| f.title()).collect::<HashSet<_>>().len(), 27);
    let mut models = Family::ALL.map(Model::new);
    for (index, family) in Family::ALL.iter().enumerate() {
        assert_eq!(family.title(), (index + 1).to_string());
        assert_eq!(models[index].note, format!("Note {}", index + 1));
    }

    let historical = models[4..].iter().map(|m| m.values).collect::<Vec<_>>();
    let unchanged = [models[1].values, models[2].values, models[3].values];
    models[0].apply(Intent::Activate).unwrap();
    models[0].apply(Intent::Toggle).unwrap();
    models[0].apply(Intent::Choose(2)).unwrap();
    models[0].apply(Intent::Level(81.0)).unwrap();
    models[0].note = "Independent text".into();
    assert_eq!(models[0].values.count, 1);
    assert_eq!(models[0].values.level, 81.0);
    assert_eq!(models[0].values.choice, 2);
    assert_eq!([models[1].values, models[2].values, models[3].values], unchanged);
    assert_ne!(models[0].note, models[1].note);
    assert_eq!(models[4..].iter().map(|m| m.values).collect::<Vec<_>>(), historical);

    for index in 1..models.len() {
        let before = models.iter().map(|m| m.values).collect::<Vec<_>>();
        let notes = models.iter().map(|m| m.note.clone()).collect::<Vec<_>>();
        models[index].apply(Intent::Activate).unwrap();
        models[index].apply(Intent::Toggle).unwrap();
        models[index].apply(Intent::Choose(2)).unwrap();
        models[index].apply(Intent::Level(63.5)).unwrap();
        models[index].note = format!("Retained {} note", Family::ALL[index].title());
        for other in 0..models.len() {
            if other != index {
                assert_eq!(models[other].values, before[other]);
                assert_eq!(models[other].note, notes[other]);
            }
        }
        assert_eq!(models[index].values.count, 1);
        assert_eq!(models[index].values.level, 63.5);
    }

    models[0].values.count = u64::MAX;
    assert!(models[0].apply(Intent::Activate).is_err());
    assert_eq!(models[0].values.count, u64::MAX);
}

#[test]
fn mounted_discrete_release_disarm_cancel_and_engine_keyboard_pulse() {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let output = observed.clone();
    let mut fixture =
        Fixture::new(Discrete::new(Family::Classic, Role::Action, Family::Classic.initial(), move |intent| output.borrow_mut().push(intent)), 48.0);
    let original = fixture.tree.node(fixture.root).unwrap().id();
    fixture.down(20.0, 20.0);
    assert!(observed.borrow().is_empty());
    assert!(fixture.read::<Discrete, _>(Discrete::pressed));
    fixture.up(20.0, 20.0);
    assert_eq!(&*observed.borrow(), &[Intent::Activate]);

    fixture.down(20.0, 20.0);
    fixture.motion(320.0, 20.0);
    fixture.motion(20.0, 20.0);
    fixture.up(20.0, 20.0);
    assert_eq!(observed.borrow().len(), 1, "outside-return stays disarmed");

    fixture.down(20.0, 20.0);
    fixture
        .router
        .cancel_pointer_session_with_tree(&mut fixture.tree, PointerId::MOUSE, CancellationReason::SystemCancel, &mut fixture.domain);
    fixture.up(20.0, 20.0);
    assert_eq!(observed.borrow().len(), 1);
    assert!(!fixture.read::<Discrete, _>(Discrete::pressed));

    assert!(fixture.router.activate_focused_widget(&mut fixture.tree, &mut fixture.domain, None));
    assert_eq!(observed.borrow().len(), 1);
    fixture.route(FusedInputEvent::KeyUp {
        window_id:    WindowId::PRIMARY,
        time:         Instant::now(),
        key_code:     KeyCode::Space,
        physical_key: PhysicalKeyCode::Unknown,
        reservation:  None,
        modifiers:    Modifiers::default(),
    });
    assert_eq!(observed.borrow().len(), 2);
    assert_eq!(fixture.tree.node(fixture.root).unwrap().id(), original);
}

#[test]
fn initially_disabled_custom_control_has_no_activation_or_press() {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let output = observed.clone();
    let mut values = Family::Soft.initial();
    values.controls_enabled = false;
    let mut fixture = Fixture::new(Discrete::new(Family::Soft, Role::Toggle, values, move |intent| output.borrow_mut().push(intent)), 48.0);
    fixture.down(20.0, 20.0);
    fixture.up(20.0, 20.0);
    assert!(observed.borrow().is_empty());
    assert!(!fixture.read::<Discrete, _>(Discrete::pressed));
    assert!(!fixture.router.activate_focused_widget(&mut fixture.tree, &mut fixture.domain, None));
}

#[test]
fn scalar_preview_cancel_commit_and_checked_retained_projection_agree() {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let output = observed.clone();
    let family = Family::Soft;
    let mut model = Model::new(family);
    let mut fixture = Fixture::new(Scalar::new(family, model.values, move |intent| output.borrow_mut().push(intent)), 148.0);
    let handle = fixture.tree.widget_handle::<Scalar>(fixture.root).unwrap();
    let original_rect = fixture.tree.get_rect(fixture.root);
    fixture.drag(Point::new(100.0, 75.0), Point::new(140.0, 75.0));
    assert!(fixture.read::<Scalar, _>(Scalar::previewing));
    assert!(fixture.read::<Scalar, _>(Scalar::displayed_level) > model.values.level);
    assert!(observed.borrow().is_empty());

    fixture
        .router
        .cancel_pointer_session_with_tree(&mut fixture.tree, PointerId::MOUSE, CancellationReason::SystemCancel, &mut fixture.domain);
    fixture.up(140.0, 75.0);
    assert!(!fixture.read::<Scalar, _>(Scalar::previewing));
    assert_eq!(fixture.read::<Scalar, _>(Scalar::displayed_level), model.values.level);
    assert!(observed.borrow().is_empty());

    fixture.drag(Point::new(100.0, 75.0), Point::new(160.0, 75.0));
    fixture.up(160.0, 75.0);
    assert_eq!(observed.borrow().len(), 1);
    model.apply(observed.borrow()[0]).unwrap();
    fixture
        .tree
        .update_widget(&handle, |scalar, effects| scalar.project(model.values.level, effects))
        .unwrap();
    assert_eq!(model.values.level, 88.0);
    assert_eq!(fixture.read::<Scalar, _>(Scalar::displayed_level), model.values.level);
    assert!(!fixture.read::<Scalar, _>(Scalar::previewing));
    assert_eq!(fixture.tree.get_rect(fixture.root), original_rect);
    assert_eq!(fixture.tree.resolve_widget(&handle).unwrap(), fixture.root);
}

fn assert_all_panel_mounts_and_layout(width: f32, columns: usize) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(GalleryLayout::new()), None, 0);
    let mut panels = Vec::new();
    for family in Family::ALL {
        let values = family.initial();
        let panel = tree.add_child(root, Box::new(FamilyPanel::new(family, values)), None, 0);
        for role in [Role::Action, Role::Toggle] {
            tree.add_child(panel, Box::new(Discrete::new(family, role, values, |_| {})), None, 0);
        }
        tree.add_child(panel, Box::new(Scalar::new(family, values, |_| {})), None, 0);
        for choice in 0..3 {
            tree.add_child(panel, Box::new(Discrete::new(family, Role::Choice(choice), values, |_| {})), None, 0);
        }
        tree.add_child(panel, Box::new(TextField::new().with_text("Real editor")), None, 0);
        tree.add_child(panel, Box::new(Discrete::new(family, Role::Availability, values, |_| {})), None, 0);
        let members = tree.children(panel);
        assert_eq!(members.len(), 8);
        assert!(tree.widget_handle::<TextField>(members[6]).is_ok());
        tree.set_control_subtree_order(panel, &members, ControlSubtreePlacement::Main { z_index: LAYER_CONTENT })
            .unwrap();
        panels.push(tree.widget_handle::<FamilyPanel>(panel).unwrap());
    }
    assert_eq!(panels.len(), 27);
    let identities: Vec<_> = panels.iter().map(|p| tree.resolve_widget(p).unwrap()).collect();
    let children = identities.iter().flat_map(|&node| tree.children(node)).collect::<HashSet<_>>();
    assert_eq!(children.len(), 27 * 8);
    let mut engine = FontManagerTextEngine::new();
    let theme = Theme::default();

    // One ordinary Layout per attempt; live resize requires the ordinary native App.
    {
        let _guard = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::new(width, width, 0.0, f32::INFINITY), &theme, &mut engine, None);
        for (index, handle) in panels.iter().enumerate() {
            let node = tree.resolve_widget(handle).unwrap();
            assert_eq!(node, identities[index]);
            let panel = tree.get_rect(node).unwrap();
            assert_eq!(tree.children(node).len(), 8);
            for child in tree.children(node) {
                let rect = tree.get_rect(child).unwrap();
                assert!(rect.x >= 0.0 && rect.y >= 0.0);
                assert!(rect.x + rect.width <= panel.width + 0.01);
                assert!(rect.y + rect.height <= panel.height);
            }
            assert_eq!(tree.read_widget(handle, FamilyPanel::values).unwrap(), Family::ALL[index].initial());
        }
        let first = tree.get_rect(identities[0]).unwrap();
        let last = tree.get_rect(identities[Family::ALL.len() - 1]).unwrap();
        assert_eq!(GalleryLayout::columns(width), columns);
        assert!(last.y > first.y);
        assert_eq!(tree.get_rect(identities[columns]).unwrap().x, first.x);
        assert!(tree.get_rect(identities[columns]).unwrap().y > first.y);

        compute_absolute_positions(&mut tree, root, Point::zero());
        compute_absolute_paint_rects(&mut tree, root, Point::zero());
        tree.compute_viewports(root);
    }

    tree.recompute_dirty_flags();
    // Real paint traversal validates current complete declarations; pixels are a separate proof.
    let _ = paint_tree(
        &tree,
        root,
        &theme,
        &mut engine,
        &halcyon::core::icon::IconRegistry::new(&[]),
        0,
        &Default::default(),
        &Default::default(),
        1.0,
        None,
        &mut Vec::new(),
        None,
        None,
        halcyon::core::event::KeyboardAuthorityMode::Navigation,
    );
}

#[test]
fn real_panel_children_fit_two_columns_with_independent_mounts() {
    assert_all_panel_mounts_and_layout(800.0, 2);
}

#[test]
fn all_panels_fit_four_columns_with_current_complete_child_order() {
    assert_all_panel_mounts_and_layout(1360.0, 4);
}

#[test]
fn all_panels_fit_one_column_with_real_editors() {
    assert_all_panel_mounts_and_layout(540.0, 1);
}

#[test]
fn focus_contours_follow_the_actual_recipe_faces() {
    use crate::geometry::{self, FOCUS_GAP};
    let rect = halcyon::core::math::RectF::new(20.0, 30.0, 260.0, 48.0);
    let scalar_rect = halcyon::core::math::RectF::new(20.0, 30.0, 260.0, 148.0);
    for family in Family::ALL {
        for role in [Role::Action, Role::Toggle, Role::Choice(1), Role::Availability] {
            for pressed in [false, true] {
                let face = geometry::discrete(family, role, rect, true, pressed);
                let ring = face.focus_geometry();
                assert_eq!(ring.rect.x, face.rect.x - FOCUS_GAP);
                assert_eq!(ring.rect.y, face.rect.y - FOCUS_GAP);
                assert_eq!(ring.rect.width - face.rect.width, 2.0 * FOCUS_GAP);
                assert_eq!(ring.rect.height - face.rect.height, 2.0 * FOCUS_GAP);
                assert_eq!(ring.radius - face.radius, FOCUS_GAP);
            }
        }
        let thumb = geometry::scalar(family, scalar_rect, 42.5).focus_face();
        let ring = thumb.focus_geometry();
        assert_eq!(ring.radius, thumb.radius + FOCUS_GAP);
    }

    let capsule = geometry::discrete(Family::Soft, Role::Choice(1), rect, true, false);
    assert_eq!(capsule.radius, capsule.rect.height * 0.5);
    assert_eq!(capsule.focus_geometry().radius, capsule.focus_geometry().rect.height * 0.5);
    let knob = geometry::scalar(Family::Instrument, scalar_rect, 42.5).focus_face();
    assert_eq!(knob.rect.width, knob.rect.height);
    assert_eq!(knob.radius, knob.rect.width * 0.5);
    let rest = geometry::discrete(Family::Web, Role::Action, rect, true, false);
    let pressed = geometry::discrete(Family::Web, Role::Action, rect, true, true);
    assert!(pressed.rect.y > rest.rect.y);
    assert_eq!(pressed.focus_geometry().rect.y - rest.focus_geometry().rect.y, pressed.rect.y - rest.rect.y);
}

#[test]
fn historical_absolute_drag_uses_the_visible_rail() {
    let observed = Rc::new(RefCell::new(Vec::new()));
    let output = observed.clone();
    let family = Family::Windows11;
    let mut fixture = Fixture::new(Scalar::new(family, family.initial(), move |intent| output.borrow_mut().push(intent)), 148.0);
    let track = crate::geometry::rail_track(family, halcyon::core::math::RectF::new(0.0, 0.0, 300.0, 148.0));
    let from = Point::new(track.x, track.y + track.height * 0.5);
    let quarter = Point::new(track.x + track.width * 0.25, from.y);
    let end = Point::new(track.x + track.width, from.y);

    fixture.drag(from, quarter);
    assert_eq!(fixture.read::<Scalar, _>(Scalar::displayed_level), 25.0);
    assert!(observed.borrow().is_empty());
    fixture.up(quarter.x, quarter.y);
    assert_eq!(&*observed.borrow(), &[Intent::Level(25.0)]);
    assert!(!fixture.read::<Scalar, _>(Scalar::previewing));

    fixture.drag(quarter, end);
    assert_eq!(fixture.read::<Scalar, _>(Scalar::displayed_level), 100.0);
    assert_eq!(&*observed.borrow(), &[Intent::Level(25.0)]);
    fixture.up(end.x, end.y);
    assert_eq!(&*observed.borrow(), &[Intent::Level(25.0), Intent::Level(100.0)]);
    assert!(!fixture.read::<Scalar, _>(Scalar::previewing));
}
