// The scene entry requires private engine frame bookkeeping between frames.
use crate::{
    core::{
        app::{RetainedSceneTestHarness, build_scene_with_appearance, test_begin_frame_layout_tracking},
        event::{
            Event, EventPhase, InteractionDomains, KeyboardAuthorityMode, Modifiers, PointerButton, PointerEvent, PointerEventKind, PointerId, PointerType,
            WindowId,
        },
        icon::IconRegistry,
        layout::Constraints,
        layout_transition::ActiveLayoutTransitions,
        math::{RectF, Size},
        paint::{LAYER_FOCUS, TrackDisplayStyle, ZIndex},
        scene::{Color, SceneNode},
        text_engine::TextEngine,
        theme::Theme,
        transition::TransitionLayer,
        widget::EventContext,
        widget_tree::{OverflowMode, WidgetTree},
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{
        container::Container,
        slider::{Slider, ValueFieldSide},
    },
};

#[derive(Debug, PartialEq)]
struct FocusCue {
    rect:    RectF,
    color:   Color,
    width:   f32,
    radius:  f32,
    clips:   Vec<RectF>,
    z_index: ZIndex,
}

#[derive(Default)]
struct Presentation {
    cues:            Vec<FocusCue>,
    texts:           Vec<RectF>,
    value_fields:    Vec<RectF>,
    dial:            Option<RectF>,
    track:           Option<RectF>,
    track_fill:      Option<Vec<(f32, Color)>>,
    flat_track_fill: Option<(RectF, Color)>,
    indicator:       Option<(RectF, f32)>,
    indicator_color: Option<Color>,
    dial_thickness:  Option<f32>,
    indicator_z:     Option<ZIndex>,
}

fn collect_presentation(
    nodes: &[SceneNode],
    presentation: &mut Presentation,
    text_engine: &mut FontManagerTextEngine,
    field_color: Color,
    style: TrackDisplayStyle,
    clips: &mut Vec<RectF>,
) {
    for node in nodes {
        match node {
            SceneNode::RetainedFragment(fragment) => {
                collect_presentation(&fragment.children, presentation, text_engine, field_color, style, clips);
            }
            SceneNode::Clip(clip) => {
                clips.push(clip.rect);
                collect_presentation(&clip.children, presentation, text_engine, field_color, style, clips);
                clips.pop();
            }
            SceneNode::Text(text) => {
                let (width, _) = text_engine.measure(&text.text, text.font_size);
                let metrics = text_engine.font_metrics(text.font_size);
                presentation
                    .texts
                    .push(RectF::new(text.position.x, text.position.y, width, metrics.ascent + metrics.descent));
            }
            SceneNode::Rect(field) if field.z_index == 3 && field.color == field_color => {
                presentation.value_fields.push(field.rect);
            }
            SceneNode::Rect(track) if track.z_index == 2 && track.color == field_color => {
                presentation.track = Some(track.rect);
            }
            SceneNode::Rect(track) if style == TrackDisplayStyle::Track && track.z_index == 2 => {
                presentation.track = Some(track.rect);
            }
            SceneNode::Rect(fill) if style == TrackDisplayStyle::Track && fill.z_index == 4 => {
                presentation.flat_track_fill = Some((fill.rect, fill.color));
            }
            SceneNode::Rect(thumb) if style == TrackDisplayStyle::Track && thumb.z_index == 6 => {
                presentation.indicator = Some((thumb.rect, 0.0));
                presentation.indicator_z = Some(thumb.z_index);
                presentation.indicator_color = Some(thumb.color);
            }
            SceneNode::RadialGauge(dial) => {
                presentation.dial = Some(dial.rect);
                presentation.dial_thickness = Some(dial.thickness);
                presentation.indicator = Some((dial.rect, dial.rect.height * 0.5));
                presentation.indicator_z = Some(dial.z_index);
            }
            SceneNode::RoundedRect(field) if field.z_index == 5 && [0x1b1c1e, 0x161718, 0xfcfcfc, 0xf4f4f4].map(Color::from_hex).contains(&field.color) => {
                presentation.value_fields.push(field.rect);
            }
            SceneNode::RoundedRect(thumb) if thumb.z_index == 5 => {
                presentation.indicator = Some((thumb.rect, thumb.rect.height * 0.5));
                presentation.indicator_z = Some(thumb.z_index);
                presentation.indicator_color = Some(thumb.color);
            }
            SceneNode::RoundedRect(field) if field.z_index == 2 || field.z_index == 3 => {
                presentation.value_fields.push(field.rect);
            }
            SceneNode::GradientRect(gradient) if gradient.z_index == 2 => {
                presentation.track = Some(gradient.rect);
            }
            SceneNode::GradientRect(fill) if fill.z_index == 4 && fill.gradient.stops.len() == 4 => {
                presentation.track_fill = Some(fill.gradient.stops.iter().map(|stop| (stop.offset, stop.color.into())).collect());
            }
            SceneNode::GradientRect(thumb) if thumb.radius > 0.0 && thumb.rect.width == thumb.rect.height && (5..=7).contains(&thumb.z_index) => {
                if presentation.indicator.is_none() {
                    presentation.indicator = Some((thumb.rect, thumb.rect.height * 0.5));
                    presentation.indicator_z = Some(thumb.z_index);
                }
                if let Some(core) = thumb.gradient.stops.iter().find(|stop| stop.offset == 0.45) {
                    presentation.indicator_color = Some(core.color.into());
                }
            }
            SceneNode::Rect(handle) if handle.z_index == 4 => {
                // Keep the indicator already found before the owned value-field chrome.
                if presentation.indicator.is_none() && handle.rect.height > handle.rect.width {
                    presentation.indicator = Some((handle.rect, 0.0));
                    presentation.indicator_z = Some(handle.z_index);
                    presentation.indicator_color = Some(handle.color);
                }
            }
            SceneNode::RoundedRect(mark) if mark.z_index == crate::core::paint::LAYER_CONTENT + 6 => {
                presentation.cues.push(FocusCue {
                    rect:    mark.rect,
                    color:   mark.color,
                    width:   0.0,
                    radius:  mark.radius,
                    clips:   clips.clone(),
                    z_index: mark.z_index,
                });
            }
            SceneNode::Rect(mark) if style == TrackDisplayStyle::Track && mark.z_index == crate::core::paint::LAYER_CONTENT + 6 => {
                presentation.cues.push(FocusCue {
                    rect:    mark.rect,
                    color:   mark.color,
                    width:   0.0,
                    radius:  0.0,
                    clips:   clips.clone(),
                    z_index: mark.z_index,
                });
            }
            SceneNode::BorderRect(border)
                if border.z_index >= LAYER_FOCUS
                    && !presentation
                        .value_fields
                        .iter()
                        .any(|field| field.intersection(&border.rect) == Some(border.rect)) =>
            {
                presentation.cues.push(FocusCue {
                    rect:    border.rect,
                    color:   border.border_color,
                    width:   border.border_width,
                    radius:  border.radius,
                    clips:   clips.clone(),
                    z_index: border.z_index,
                });
            }
            _ => {}
        }
    }
}

fn slider_scene_at(theme: &Theme, style: TrackDisplayStyle, focus: Option<KeyboardAuthorityMode>, side: ValueFieldSide) -> (Presentation, RectF) {
    slider_scene_case(
        theme,
        focus,
        SceneCase {
            style,
            side,
            value: 42.0,
            label: true,
            value_field: true,
        },
    )
}

#[derive(Clone, Copy)]
struct SceneCase {
    style:       TrackDisplayStyle,
    side:        ValueFieldSide,
    value:       f32,
    label:       bool,
    value_field: bool,
}

fn slider_scene_case(theme: &Theme, focus: Option<KeyboardAuthorityMode>, case: SceneCase) -> (Presentation, RectF) {
    slider_scene_case_scaled(theme, focus, case, 1.0)
}

fn slider_scene_case_scaled(theme: &Theme, focus: Option<KeyboardAuthorityMode>, case: SceneCase, scale: f32) -> (Presentation, RectF) {
    let mut tree = WidgetTree::new();
    let frame_width = if case.style == TrackDisplayStyle::Radial && !case.label && !case.value_field {
        theme.geometry.track_bar.bar_height * 2.0
    } else {
        320.0
    };
    let root = tree.create_root(Box::new(Container::empty().with_width(frame_width).with_height(32.0)), None, 0);
    tree.set_overflow(root, OverflowMode::Clip);
    let mut slider = Slider::new(0.0, 100.0)
        .with_value(case.value)
        .with_value_field_side(case.side)
        .with_display_style(case.style);
    if case.label {
        slider = slider.with_label("Alpha");
    }
    if case.value_field {
        slider = slider.with_value_display();
    }
    let control = tree.add_child(root, Box::new(slider), None, 0);
    let owner = tree.widget_id_for_node(control).unwrap();
    let mut domains = InteractionDomains::new();
    if let Some(mode) = focus {
        domains.primary_state_mut().focus_manager.set_focus(Some(owner));
        domains.primary_state_mut().keyboard_mode = mode;
    }
    let mode = domains.primary_state().keyboard_mode;
    test_begin_frame_layout_tracking();
    let mut text_engine = FontManagerTextEngine::new();
    let scene = build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(frame_width, 32.0)),
        theme,
        &mut text_engine,
        &IconRegistry::new(&[]),
        0,
        0.0,
        &mut TransitionLayer::new(),
        &mut ActiveLayoutTransitions::new(),
        None,
        scale,
        None,
        None,
        false,
        &mut Vec::new(),
        None,
        &domains,
        WindowId::PRIMARY,
    );
    assert_eq!(tree.widget_id_for_node(control), Some(owner));
    assert_eq!(domains.primary_state().keyboard_mode, mode);
    assert_eq!(tree.node(control).unwrap().widget.as_any().downcast_ref::<Slider>().unwrap().value(), case.value,);
    let rect = tree.get_absolute_paint_rect(control).unwrap();
    let mut presentation = Presentation::default();
    collect_presentation(&scene.root, &mut presentation, &mut text_engine, theme.colors.surfaces.content.into(), case.style, &mut Vec::new());
    presentation.value_fields.retain(|field| field.height == rect.height);
    (presentation, rect)
}

// HAL-210: Track indicates keyboard authority independently of its material.
// The other styles retain their shape-based Capture treatment.
#[test]
fn slider_focus_appearance_capture_modulates_the_existing_shape() {
    let theme = Theme::light();
    for style in [
        TrackDisplayStyle::Track,
        TrackDisplayStyle::Bar,
        TrackDisplayStyle::Pill,
        TrackDisplayStyle::Radial,
    ] {
        let (focused, bounds) = slider_scene_at(&theme, style, Some(KeyboardAuthorityMode::Navigation), ValueFieldSide::Right);
        let (captured, captured_bounds) = slider_scene_at(&theme, style, Some(KeyboardAuthorityMode::Capture), ValueFieldSide::Right);
        let (resting, resting_bounds) = slider_scene_at(&theme, style, None, ValueFieldSide::Right);
        assert_eq!(bounds, captured_bounds);
        assert_eq!(bounds, resting_bounds);
        assert!(!focused.cues.is_empty());
        assert!(focused.cues.iter().all(|cue| cue.color != Color::from(theme.focus_ring.capture_color)));
        assert!(resting.cues.is_empty());
        assert_eq!(captured.track, resting.track);
        assert_eq!(captured.value_fields, resting.value_fields);
        let idle = resting.indicator.unwrap().0;
        let active = captured.indicator.unwrap().0;
        assert_eq!(idle.center(), active.center());
        if style == TrackDisplayStyle::Track {
            assert_eq!(captured.indicator, resting.indicator);
            assert_eq!(focused.indicator_color, resting.indicator_color);
            assert_eq!(captured.indicator_color, resting.indicator_color);
            assert_eq!(captured.track_fill, resting.track_fill);
            assert_eq!(captured.cues.len(), 2);
            assert_eq!(focused.cues.len(), 2);
            assert_eq!(focused.cues[0].color, theme.colors.borders.focus.into());
            assert_eq!(captured.cues[0].color, theme.focus_ring.capture_color.into());
            assert_eq!(focused.cues[0].width, 2.0);
            assert_eq!(captured.cues[0].width, 1.0);
            for cue in [&focused.cues[1], &captured.cues[1]] {
                assert_eq!(cue.rect.center(), idle.center());
                assert_eq!(cue.rect.size(), Size::new(2.0, 2.0));
                assert_eq!(cue.radius, 0.0);
                assert_eq!(cue.width, 0.0);
                assert!(cue.z_index > captured.indicator_z.unwrap());
            }
        } else if style == TrackDisplayStyle::Radial {
            assert!(captured.cues.is_empty());
            assert_eq!(idle, active);
            assert!(captured.dial_thickness.unwrap() > resting.dial_thickness.unwrap());
        } else {
            assert!(captured.cues.is_empty());
            assert!(active.width > idle.width && active.height > idle.height);
            assert_eq!(captured.indicator_color, Some(theme.track_accent_colors(true).0.into()));
        }
        for region in &captured.value_fields {
            assert!(active.intersection(region).is_none(), "active {style:?} overlaps its editor");
        }
    }
}

#[test]
fn slider_focus_appearance_radial_left_value_field_keeps_dial_available() {
    let (presentation, _) = slider_scene_at(&Theme::default(), TrackDisplayStyle::Radial, Some(KeyboardAuthorityMode::Navigation), ValueFieldSide::Left);
    assert!(presentation.dial.unwrap().intersection(&presentation.value_fields[0]).is_none());
}

// At fractional scale the authority cue fits the reserved track endpoints.
#[test]
fn slider_focus_appearance_stock_endpoints_keep_center_and_track() {
    let theme = Theme::dark();
    let mut custom = theme.clone();
    custom.focus_ring.capture_color = crate::core::paint::Color::from_hex(0x13a67f);
    custom.focus_ring.captured_width = 3.0;
    let scale = 1.5;
    for value in [0.0, 100.0] {
        let case = SceneCase {
            style: TrackDisplayStyle::Track,
            side: ValueFieldSide::Left,
            value,
            label: true,
            value_field: true,
        };
        let (resting, bounds) = slider_scene_case_scaled(&theme, None, case, scale);
        let thumb = resting.indicator.unwrap().0;
        let track = resting.track.unwrap();
        let (fill, color) = resting.flat_track_fill.unwrap();
        assert!(resting.track_fill.is_none());
        assert_eq!(color, Color::from_hex(0x9a9fa3));
        assert!((fill.right() + 1.0 - thumb.center().x).abs() < 0.0001);
        assert_eq!(track.intersection(&fill), Some(fill));
        assert_eq!(resting.indicator_color, Some(Color::from_hex(0xd5d8da)));
        assert_eq!(thumb.size(), Size::new(8.0, 16.0));
        assert_eq!(bounds.intersection(&thumb), Some(thumb));
        assert!(resting.cues.is_empty());

        for (mode, edge, width) in [(KeyboardAuthorityMode::Navigation, 0x86c1dc, 2.0), (KeyboardAuthorityMode::Capture, 0xd5d8da, 1.0)] {
            let (active, active_bounds) = slider_scene_case_scaled(&theme, Some(mode), case, scale);
            assert_eq!(bounds, active_bounds);
            assert_eq!(resting.track, active.track);
            assert_eq!(resting.flat_track_fill, active.flat_track_fill);
            assert_eq!(resting.indicator, active.indicator);
            assert_eq!(resting.indicator_color, active.indicator_color);
            let [outline, mark] = active.cues.as_slice() else { panic!("the track has an outline and center mark") };
            assert_eq!((outline.color, outline.width), (Color::from_hex(edge), width));
            assert_eq!(thumb.intersection(&outline.rect), Some(outline.rect));
            assert_eq!(outline.clips.last(), Some(&outline.rect));
            assert_eq!((mark.color, mark.width, mark.radius), (Color::from_hex(0x111213), 0.0, 0.0));
            assert_eq!(mark.rect.size(), Size::new(2.0, 2.0));
            assert!((mark.rect.center().x - thumb.center().x).abs() < 0.0001);
            assert!((mark.rect.center().y - thumb.center().y).abs() < 0.0001);
            assert!(active.cues.iter().all(|cue| cue.z_index > active.indicator_z.unwrap() && cue.clips.contains(&bounds)));
        }

        let (captured, custom_bounds) = slider_scene_case_scaled(&custom, Some(KeyboardAuthorityMode::Capture), case, scale);
        let [cue] = captured.cues.as_slice() else { panic!("explicit Capture ink owns a single cue") };
        assert_eq!(cue.color, custom.focus_ring.capture_color.into());
        assert_eq!(cue.width, 3.0);
        assert_eq!(custom_bounds.intersection(&cue.rect), Some(cue.rect));
    }
}

// Existing scene proof did not exercise the two distinct live owners: track drag
// and the embedded editor. Observe their real events and ordinary retained frames.
#[test]
fn slider_focus_appearance_drag_release_and_editor_keep_authority_truthful() {
    let theme = Theme::default();
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Slider::new(0.0, 100.0).with_value(50.0).with_value_display()), None, 0);
    let owner = tree.widget_id_for_node(root).unwrap();
    let mut domains = InteractionDomains::new();
    let mut harness = RetainedSceneTestHarness::new();
    let mut text_engine = FontManagerTextEngine::new();
    let mut frame = |tree: &mut WidgetTree, domains: &InteractionDomains, text_engine: &mut FontManagerTextEngine| {
        let frame = harness.frame_with_appearance(
            tree,
            root,
            Constraints::tight(Size::new(320.0, 32.0)),
            &theme,
            text_engine,
            &IconRegistry::new(&[]),
            domains,
            WindowId::PRIMARY,
        );
        let mut projection = Presentation::default();
        collect_presentation(&frame.scene_root, &mut projection, text_engine, theme.colors.surfaces.content.into(), TrackDisplayStyle::Track, &mut Vec::new());
        let bounds = tree.get_absolute_paint_rect(root).unwrap();
        projection.value_fields.retain(|field| field.height == bounds.height);
        (projection, harness.local_fragment(owner).unwrap())
    };
    let pointer = |tree: &mut WidgetTree, text_engine: &mut FontManagerTextEngine, point: crate::core::math::Point, kind, captured, mode| {
        let tree_ptr = tree as *mut WidgetTree;
        let mut cx = EventContext::new(owner, tree_ptr, 0, std::ptr::null_mut(), Some(text_engine), None, captured, false, mode);
        assert!(tree.node_mut(root).unwrap().widget.handle_event(
            &mut cx,
            &Event::Pointer(PointerEvent {
                id: PointerId(1),
                global_pos: (point.x, point.y),
                local_pos: (point.x, point.y),
                kind,
                button: Some(PointerButton::Primary),
                modifiers: Modifiers {
                    ctrl:  false,
                    alt:   false,
                    shift: false,
                    meta:  false,
                },
                pointer_type: PointerType::Mouse,
            }),
            EventPhase::Target
        ));
        let keyboard_requested = cx.is_keyboard_capture_requested();
        // Direct owner callbacks do not run EventRouter's handled-event invalidation.
        tree.mark_paint_dirty(root);
        keyboard_requested
    };
    let (resting, _) = frame(&mut tree, &domains, &mut text_engine);
    let center = resting.indicator.unwrap().0.center();
    pointer(&mut tree, &mut text_engine, center, PointerEventKind::Down, false, KeyboardAuthorityMode::Navigation);
    let (dragging, _) = frame(&mut tree, &domains, &mut text_engine);
    assert_eq!(domains.primary_state().keyboard_mode, KeyboardAuthorityMode::Navigation);
    assert_eq!(dragging.indicator, resting.indicator);
    assert_eq!(dragging.indicator_color, resting.indicator_color);
    assert_eq!(dragging.track_fill, resting.track_fill);
    assert_eq!(dragging.flat_track_fill, resting.flat_track_fill);
    pointer(&mut tree, &mut text_engine, center, PointerEventKind::Up, true, KeyboardAuthorityMode::Navigation);
    let (released, fragment) = frame(&mut tree, &domains, &mut text_engine);
    assert_eq!(released.indicator, resting.indicator);
    let (_, settled) = frame(&mut tree, &domains, &mut text_engine);
    assert!(std::sync::Arc::ptr_eq(&fragment, &settled));
    let value_before_editor = tree.node(root).unwrap().widget.as_any().downcast_ref::<Slider>().unwrap().value();

    domains.primary_state_mut().focus_manager.set_focus(Some(owner));
    domains.primary_state_mut().keyboard_mode = KeyboardAuthorityMode::Capture;
    let (captured, _) = frame(&mut tree, &domains, &mut text_engine);
    assert_eq!(captured.indicator, resting.indicator);
    assert_eq!(captured.cues.len(), 2);
    assert!(
        pointer(&mut tree, &mut text_engine, resting.value_fields[0].center(), PointerEventKind::Down, false, KeyboardAuthorityMode::Capture,),
        "numeric-field Down must actually enter its editor"
    );
    let (editing, _) = frame(&mut tree, &domains, &mut text_engine);
    assert_eq!(editing.indicator, resting.indicator, "editor Capture must not activate the track");
    assert!(editing.cues.is_empty());
    assert_eq!(tree.node(root).unwrap().widget.as_any().downcast_ref::<Slider>().unwrap().value(), value_before_editor);
}
