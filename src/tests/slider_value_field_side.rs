// Production scene construction needs the engine's private frame bookkeeping.
use crate::core::app::{build_scene_with_appearance, test_begin_frame_layout_tracking};
use crate::core::event::{
    Event, EventPhase, InteractionDomains, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers,
    PointerButton, PointerEvent, PointerEventKind, PointerId, PointerType, TextInputEvent,
    WindowId,
};
use crate::core::icon::IconRegistry;
use crate::core::layout::Constraints;
use crate::core::layout_transition::ActiveLayoutTransitions;
use crate::core::math::{Point, RectF, Size};
use crate::core::paint::TrackDisplayStyle;
use crate::core::scene::{Color, SceneNode};
use crate::core::text_engine::TextEngine;
use crate::core::theme::Theme;
use crate::core::transition::TransitionLayer;
use crate::core::widget::EventContext;
use crate::core::widget_tree::{NodeId, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::slider::{Slider, ValueFieldSide};

#[derive(Default)]
struct Geometry {
    body: Option<RectF>,
    field: Option<RectF>,
    label: Option<RectF>,
    thumb: Option<RectF>,
}

fn collect_geometry(
    nodes: &[SceneNode],
    geometry: &mut Geometry,
    style: TrackDisplayStyle,
    bounds: RectF,
    field_color: Color,
    text_engine: &mut FontManagerTextEngine,
) {
    for node in nodes {
        match node {
            SceneNode::RetainedFragment(fragment) => collect_geometry(
                &fragment.children,
                geometry,
                style,
                bounds,
                field_color,
                text_engine,
            ),
            SceneNode::Clip(clip) => collect_geometry(
                &clip.children,
                geometry,
                style,
                bounds,
                field_color,
                text_engine,
            ),
            SceneNode::RadialGauge(gauge) => geometry.body = Some(gauge.rect),
            SceneNode::RoundedRect(thumb) if thumb.z_index == 5 => {
                geometry.thumb = Some(thumb.rect)
            }
            SceneNode::Rect(rect) if rect.color == field_color => {
                if rect.z_index == 3 && rect.rect.height == bounds.height {
                    assert!(geometry.field.replace(rect.rect).is_none());
                } else if (style == TrackDisplayStyle::Track && rect.z_index == 2)
                    || (matches!(style, TrackDisplayStyle::Bar | TrackDisplayStyle::Pill)
                        && rect.z_index == 1)
                {
                    geometry.body = Some(rect.rect);
                }
            }
            SceneNode::Text(text) if text.text == "Alpha" => {
                let (width, _) = text_engine.measure(&text.text, text.font_size);
                let metrics = text_engine.font_metrics(text.font_size);
                geometry.label = Some(RectF::new(
                    text.position.x,
                    text.position.y,
                    width,
                    metrics.ascent + metrics.descent,
                ));
            }
            _ => {}
        }
    }
}

struct Fixture {
    tree: WidgetTree,
    root: NodeId,
    text_engine: FontManagerTextEngine,
}

struct Requests {
    handled: bool,
    pointer: Option<PointerButton>,
    keyboard: bool,
}

impl Fixture {
    fn new(style: TrackDisplayStyle, side: ValueFieldSide, label: bool, field: bool) -> Self {
        let mut slider = Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_display_style(style)
            .with_value_field_side(side);
        if label {
            slider = slider.with_label("Alpha");
        }
        if field {
            slider = slider.with_value_display();
        }
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(slider), None, 0);
        Self {
            tree,
            root,
            text_engine: FontManagerTextEngine::new(),
        }
    }

    fn scene(&mut self, theme: &Theme, style: TrackDisplayStyle) -> (Geometry, RectF) {
        let owner = self.tree.widget_id_for_node(self.root).unwrap();
        let value = self.value();
        let domains = InteractionDomains::new();
        test_begin_frame_layout_tracking();
        let scene = build_scene_with_appearance(
            &mut self.tree,
            self.root,
            Constraints::tight(Size::new(320.0, 32.0)),
            theme,
            &mut self.text_engine,
            &IconRegistry::new(&[]),
            0,
            0.0,
            &mut TransitionLayer::new(),
            &mut ActiveLayoutTransitions::new(),
            None,
            1.0,
            None,
            None,
            false,
            &mut Vec::new(),
            None,
            &domains,
            WindowId::PRIMARY,
        );
        assert_eq!(self.tree.widget_id_for_node(self.root), Some(owner));
        assert_eq!(self.value(), value);
        assert_eq!(domains.primary_state().focus_manager.focused(), None);
        let bounds = self.tree.get_absolute_paint_rect(self.root).unwrap();
        let mut geometry = Geometry::default();
        collect_geometry(
            &scene.root,
            &mut geometry,
            style,
            bounds,
            theme.colors.surfaces.content.into(),
            &mut self.text_engine,
        );
        (geometry, bounds)
    }

    fn value(&self) -> f32 {
        self.tree
            .node(self.root)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Slider>()
            .unwrap()
            .value()
    }

    fn focused(&self) -> bool {
        self.tree
            .node(self.root)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Slider>()
            .unwrap()
            .state()
            .focused
    }

    fn event(&mut self, event: Event, captured: bool, mode: KeyboardAuthorityMode) -> Requests {
        let owner = self.tree.widget_id_for_node(self.root).unwrap();
        let bounds = self.tree.get_absolute_paint_rect(self.root).unwrap();
        let tree_ptr = &mut self.tree as *mut WidgetTree;
        let mut cx = EventContext::new(
            owner,
            tree_ptr,
            0,
            std::ptr::null_mut(),
            Some(&mut self.text_engine),
            None,
            captured,
            false,
            mode,
        );
        let handled = self.tree.node_mut(self.root).unwrap().widget.handle_event(
            &mut cx,
            &event,
            EventPhase::Target,
        );
        let requests = Requests {
            handled,
            pointer: cx.is_capture_requested(),
            keyboard: cx.is_keyboard_capture_requested(),
        };
        assert_eq!(self.tree.widget_id_for_node(self.root), Some(owner));
        assert_eq!(self.tree.get_absolute_paint_rect(self.root), Some(bounds));
        requests
    }

    fn pointer(&mut self, kind: PointerEventKind, x: f32, y: f32, captured: bool) -> Requests {
        self.event(
            Event::Pointer(PointerEvent {
                id: PointerId(1),
                global_pos: (x, y),
                local_pos: (x, y),
                kind,
                button: Some(PointerButton::Primary),
                modifiers: modifiers(),
                pointer_type: PointerType::Mouse,
            }),
            captured,
            KeyboardAuthorityMode::Navigation,
        )
    }
}

fn modifiers() -> Modifiers {
    Modifiers {
        ctrl: false,
        alt: false,
        shift: false,
        meta: false,
    }
}

fn assert_inside(inner: RectF, outer: RectF) {
    let epsilon = 1.0;
    assert!(inner.x >= outer.x - epsilon && inner.y >= outer.y - epsilon);
    assert!(inner.x + inner.width <= outer.x + outer.width + epsilon);
    assert!(inner.y + inner.height <= outer.y + outer.height + epsilon);
}

fn assert_placement(geometry: &Geometry, bounds: RectF, side: ValueFieldSide, gap: f32) {
    let painted_body = geometry.body.unwrap();
    let field = geometry.field.unwrap();
    let body = if geometry.thumb.is_some() {
        let slot_left = match side {
            ValueFieldSide::Left => field.x + field.width + gap,
            ValueFieldSide::Right => bounds.x,
        };
        let slot_right = geometry.label.map_or_else(
            || match side {
                ValueFieldSide::Left => bounds.x + bounds.width,
                ValueFieldSide::Right => field.x - gap,
            },
            |label| label.x - gap,
        );
        let left_clearance = painted_body.x - slot_left;
        let right_clearance = slot_right - painted_body.x - painted_body.width;
        assert!(left_clearance > 0.0 && right_clearance > 0.0);
        assert!((left_clearance - right_clearance).abs() <= 1.0);
        RectF::new(
            slot_left,
            painted_body.y,
            slot_right - slot_left,
            painted_body.height,
        )
    } else {
        painted_body
    };
    assert!(
        body.intersection(&field).is_none(),
        "body {body:?} overlaps field {field:?}"
    );
    assert_inside(body, bounds);
    assert_inside(field, bounds);
    let after_body = if let Some(label) = geometry.label {
        assert!(body.intersection(&label).is_none());
        assert!(field.intersection(&label).is_none());
        assert!((label.x - body.x - body.width - gap).abs() <= 1.0);
        assert_inside(label, bounds);
        label.x + label.width
    } else {
        body.x + body.width
    };
    match side {
        ValueFieldSide::Left => {
            assert!((field.x - bounds.x).abs() <= 1.0);
            assert!((body.x - field.x - field.width - gap).abs() <= 1.0);
        }
        ValueFieldSide::Right => {
            assert!((body.x - bounds.x).abs() <= 1.0);
            assert!((field.x - after_body - gap).abs() <= 1.0);
        }
    }
}

#[test]
fn slider_label_pointer_click_does_not_change_value_or_start_drag() {
    let theme = Theme::light();
    for (style, side) in [
        (TrackDisplayStyle::Track, ValueFieldSide::Right),
        (TrackDisplayStyle::Bar, ValueFieldSide::Right),
        (TrackDisplayStyle::Pill, ValueFieldSide::Right),
        (TrackDisplayStyle::Radial, ValueFieldSide::Right),
        (TrackDisplayStyle::Track, ValueFieldSide::Left),
    ] {
        let mut fixture = Fixture::new(style, side, true, true);
        let (geometry, _) = fixture.scene(&theme, style);
        let label = geometry.label.unwrap();
        let requests = fixture.pointer(
            PointerEventKind::Down,
            label.x + label.width * 0.5,
            label.y + label.height * 0.5,
            false,
        );
        assert!(requests.handled, "{style:?}: label remains hit-testable");
        assert!(fixture.focused(), "{style:?}: label did not focus Slider");
        assert_eq!(
            fixture.value(),
            42.0,
            "{style:?}: label click changed value"
        );
        assert_eq!(requests.pointer, None, "{style:?}: label started capture");
        assert!(!requests.keyboard);
        let body = geometry.body.unwrap();
        let moved = fixture.pointer(
            PointerEventKind::Move,
            body.x + body.width * 0.75,
            body.y + body.height * 0.5,
            false,
        );
        assert!(!moved.handled, "{style:?}: label click started a drag");
        assert_eq!(fixture.value(), 42.0);

        let down = fixture.pointer(
            PointerEventKind::Down,
            body.x + body.width * 0.25,
            body.y + body.height * 0.5,
            false,
        );
        assert!(down.handled);
        assert_eq!(down.pointer, Some(PointerButton::Primary));
        let initial = fixture.value();
        assert_ne!(initial, 42.0, "{style:?}: body click did not change value");
        let moved = fixture.pointer(
            PointerEventKind::Move,
            body.x + body.width * 0.75,
            body.y + body.height * 0.5,
            true,
        );
        assert!(moved.handled);
        assert_ne!(
            fixture.value(),
            initial,
            "{style:?}: body drag did not move"
        );
    }
}

#[test]
fn slider_label_pointer_outside_actual_label_preserves_slider_input() {
    for (style, side) in [
        (TrackDisplayStyle::Track, ValueFieldSide::Left),
        (TrackDisplayStyle::Radial, ValueFieldSide::Right),
    ] {
        let mut fixture = Fixture::new(style, side, true, true);
        let (geometry, bounds) = fixture.scene(&Theme::light(), style);
        let body = geometry.body.unwrap();
        let label = geometry.label.unwrap();
        let (x, y) = match style {
            TrackDisplayStyle::Track => (
                (body.x + body.width + label.x) * 0.5,
                label.y + label.height * 0.5,
            ),
            _ => (label.x + label.width * 0.5, bounds.y + bounds.height - 1.0),
        };
        let point = Point::new(x, y);
        assert!(bounds.contains(point));
        assert!(x > body.x + body.width);
        assert!(!label.contains(point));
        assert!(!geometry.field.unwrap().contains(point));
        let down = fixture.pointer(PointerEventKind::Down, x, y, false);
        assert!(down.handled && fixture.focused());
        assert_eq!(down.pointer, Some(PointerButton::Primary));
        assert_ne!(
            fixture.value(),
            42.0,
            "{style:?}: non-label click was swallowed"
        );
    }
}

#[test]
fn slider_label_pointer_absence_preserves_track_drag() {
    let style = TrackDisplayStyle::Track;
    let mut fixture = Fixture::new(style, ValueFieldSide::Right, false, false);
    let (geometry, _) = fixture.scene(&Theme::light(), style);
    assert!(geometry.label.is_none());
    let body = geometry.body.unwrap();
    let down = fixture.pointer(
        PointerEventKind::Down,
        body.x + body.width * 0.25,
        body.y + body.height * 0.5,
        false,
    );
    assert!(down.handled);
    assert_eq!(down.pointer, Some(PointerButton::Primary));
    let initial = fixture.value();
    let moved = fixture.pointer(
        PointerEventKind::Move,
        body.x + body.width * 0.75,
        body.y + body.height * 0.5,
        true,
    );
    assert!(moved.handled);
    assert!(initial > 0.0 && fixture.value() > initial && fixture.value() < 100.0);
}

#[test]
fn radial_value_field_side_geometry_uses_reserved_width() {
    for theme in [Theme::light(), Theme::dark()] {
        for label in [false, true] {
            let mut widths = Vec::new();
            for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
                let mut fixture = Fixture::new(TrackDisplayStyle::Radial, side, label, true);
                let (geometry, bounds) = fixture.scene(&theme, TrackDisplayStyle::Radial);
                assert_placement(&geometry, bounds, side, theme.geometry.slider.label_gap);
                assert_eq!(geometry.label.is_some(), label);
                widths.push(bounds.width);
            }
            assert_eq!(widths[0], widths[1]);
        }
    }
}

#[test]
fn radial_pointer_mapping_uses_the_painted_dial_origin() {
    for theme in [Theme::light(), Theme::dark()] {
        for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
            let mut fixture = Fixture::new(TrackDisplayStyle::Radial, side, true, true);
            let (geometry, _) = fixture.scene(&theme, TrackDisplayStyle::Radial);
            let dial = geometry.body.unwrap();
            let x = dial.x + dial.width * 0.5;
            let y = dial.y + dial.height * 0.5;
            let radius = dial.width * 0.35;
            let positions = [
                (x, y - radius, 0.0),
                (x + radius, y, 25.0),
                (x, y + radius, 50.0),
                (x - radius, y, 75.0),
            ];
            for (index, (px, py, expected)) in positions.into_iter().enumerate() {
                let kind = if index == 0 {
                    PointerEventKind::Down
                } else {
                    PointerEventKind::Move
                };
                let requests = fixture.pointer(kind, px, py, index != 0);
                assert!(requests.handled);
                assert!(!requests.keyboard);
                if index == 0 {
                    assert_eq!(requests.pointer, Some(PointerButton::Primary));
                }
                assert!(
                    (fixture.value() - expected).abs() < 0.001,
                    "{side:?}: painted point ({px}, {py}) mapped to {}, expected {expected}",
                    fixture.value()
                );
            }
        }
    }
}

#[test]
fn radial_value_field_hit_region_enters_the_existing_editor() {
    for theme in [Theme::light(), Theme::dark()] {
        for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
            let mut fixture = Fixture::new(TrackDisplayStyle::Radial, side, true, true);
            let (geometry, _) = fixture.scene(&theme, TrackDisplayStyle::Radial);
            let field = geometry.field.unwrap();
            let x = field.x + field.width - 1.0;
            let y = field.y + field.height * 0.5;
            let single = fixture.pointer(PointerEventKind::Down, x, y, false);
            assert!(single.handled);
            assert_eq!(single.pointer, None);
            assert!(single.keyboard);
            assert_eq!(fixture.value(), 42.0);
            assert!(fixture.pointer(PointerEventKind::Up, x, y, false).handled);
            let text = fixture.event(
                Event::Text(TextInputEvent {
                    text: "73".into(),
                    modifiers: modifiers(),
                }),
                false,
                KeyboardAuthorityMode::Capture,
            );
            assert!(text.handled);
            assert_eq!(fixture.value(), 42.0);
            let commit = fixture.event(
                Event::Key(KeyEvent {
                    key_code: KeyCode::Enter,

                    physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                    is_down: true,
                    is_repeat: false,
                    modifiers: modifiers(),
                    text: None,
                }),
                false,
                KeyboardAuthorityMode::Capture,
            );
            assert!(commit.handled);
            assert_eq!(fixture.value(), 73.0);
        }
    }
}

#[test]
fn slider_label_edges_keep_logical_hits_when_the_track_origin_is_snapped() {
    for style in [
        TrackDisplayStyle::Track,
        TrackDisplayStyle::Bar,
        TrackDisplayStyle::Pill,
        TrackDisplayStyle::Radial,
    ] {
        for edge in [0.01, -0.01] {
            let mut fixture = Fixture::new(style, ValueFieldSide::Left, true, true);
            let (geometry, _) = fixture.scene(&Theme::light(), style);
            let label = geometry.label.unwrap();
            let x = if edge > 0.0 {
                label.x + edge
            } else {
                label.right() + edge
            };
            let down = fixture.pointer(
                PointerEventKind::Down,
                x,
                label.y + label.height * 0.5,
                false,
            );
            assert!(down.handled);
            assert_eq!(down.pointer, None, "{style:?}: label edge starts a drag");
            assert!(!down.keyboard);
            assert_eq!(fixture.value(), 42.0, "{style:?}: label edge changes value");
        }
    }
}

#[test]
fn slider_track_thumb_centers_map_to_exact_endpoints_with_cue_clearance() {
    for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
        for value in [0.0, 100.0] {
            let mut fixture = Fixture::new(TrackDisplayStyle::Track, side, true, true);
            fixture
                .tree
                .node_mut(fixture.root)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<Slider>()
                .unwrap()
                .set_value(value);
            let (geometry, _) = fixture.scene(&Theme::light(), TrackDisplayStyle::Track);
            let thumb = geometry.thumb.unwrap();
            let track = geometry.body.unwrap();
            if value == 0.0 {
                assert!((thumb.x - track.x).abs() < 0.001);
            } else {
                assert!((thumb.right() - track.right()).abs() < 0.001);
            }
            let down = fixture.pointer(
                PointerEventKind::Down,
                thumb.x + thumb.width * 0.5,
                thumb.y + thumb.height * 0.5,
                false,
            );
            assert!(down.handled && down.pointer == Some(PointerButton::Primary));
            assert_eq!(
                fixture.value(),
                value,
                "{side:?}: endpoint moved on its thumb"
            );
        }
    }
}

#[test]
fn radial_left_without_value_field_preserves_the_right_origin() {
    for theme in [Theme::light(), Theme::dark()] {
        let mut geometries = Vec::new();
        for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
            let mut fixture = Fixture::new(TrackDisplayStyle::Radial, side, true, false);
            let (geometry, bounds) = fixture.scene(&theme, TrackDisplayStyle::Radial);
            assert_eq!(geometry.body.unwrap().x, bounds.x);
            assert!(geometry.field.is_none());
            geometries.push((geometry.body, geometry.label, bounds));
        }
        assert_eq!(geometries[0], geometries[1]);
    }
}

#[test]
fn track_bar_pill_value_field_side_preserves_geometry_and_pointer_mapping() {
    for theme in [Theme::light(), Theme::dark()] {
        for style in [
            TrackDisplayStyle::Track,
            TrackDisplayStyle::Bar,
            TrackDisplayStyle::Pill,
        ] {
            for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
                let mut fixture = Fixture::new(style, side, true, true);
                let (geometry, bounds) = fixture.scene(&theme, style);
                assert_placement(&geometry, bounds, side, theme.geometry.slider.label_gap);
                let body = geometry.body.unwrap();
                let requests = fixture.pointer(
                    PointerEventKind::Down,
                    body.x + body.width * 0.5,
                    body.y + body.height * 0.5,
                    false,
                );
                assert!(requests.handled && !requests.keyboard);
                assert_eq!(requests.pointer, Some(PointerButton::Primary));
                // The scene body is pixel-snapped; input retains logical geometry.
                assert!(
                    (fixture.value() - 50.0).abs() <= 100.0 / body.width,
                    "{style:?}/{side:?}: midpoint mapped to {}",
                    fixture.value()
                );
            }
        }
    }
}
