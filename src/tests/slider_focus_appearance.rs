// The scene entry requires private engine frame bookkeeping between frames.
use crate::core::app::{build_scene_with_appearance, test_begin_frame_layout_tracking};
use crate::core::event::{InteractionDomains, KeyboardAuthorityMode, WindowId};
use crate::core::icon::IconRegistry;
use crate::core::layout::Constraints;
use crate::core::layout_transition::ActiveLayoutTransitions;
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_FOCUS, LAYER_SCROLLBAR, TrackDisplayStyle, ZIndex};
use crate::core::scene::{Color, SceneNode};
use crate::core::text_engine::TextEngine;
use crate::core::theme::Theme;
use crate::core::transition::TransitionLayer;
use crate::core::widget_tree::{OverflowMode, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::container::Container;
use crate::widgets::slider::{Slider, ValueFieldSide};

#[derive(Debug, PartialEq)]
struct FocusCue {
    rect: RectF,
    color: Color,
    width: f32,
    radius: f32,
    clips: Vec<RectF>,
    z_index: ZIndex,
}

#[derive(Default)]
struct Presentation {
    cues: Vec<FocusCue>,
    texts: Vec<RectF>,
    value_fields: Vec<RectF>,
    dial: Option<RectF>,
    track: Option<RectF>,
    indicator: Option<(RectF, f32)>,
    indicator_z: Option<ZIndex>,
}

fn collect_presentation(
    nodes: &[SceneNode],
    presentation: &mut Presentation,
    text_engine: &mut FontManagerTextEngine,
    field_color: Color,
    clips: &mut Vec<RectF>,
) {
    for node in nodes {
        match node {
            SceneNode::RetainedFragment(fragment) => {
                collect_presentation(
                    &fragment.children,
                    presentation,
                    text_engine,
                    field_color,
                    clips,
                );
            }
            SceneNode::Clip(clip) => {
                clips.push(clip.rect);
                collect_presentation(
                    &clip.children,
                    presentation,
                    text_engine,
                    field_color,
                    clips,
                );
                clips.pop();
            }
            SceneNode::Text(text) => {
                let (width, _) = text_engine.measure(&text.text, text.font_size);
                let metrics = text_engine.font_metrics(text.font_size);
                presentation.texts.push(RectF::new(
                    text.position.x,
                    text.position.y,
                    width,
                    metrics.ascent + metrics.descent,
                ));
            }
            SceneNode::Rect(field) if field.z_index == 3 && field.color == field_color => {
                presentation.value_fields.push(field.rect);
            }
            SceneNode::Rect(track) if track.z_index == 2 && track.color == field_color => {
                presentation.track = Some(track.rect);
            }
            SceneNode::RadialGauge(dial) => {
                presentation.dial = Some(dial.rect);
                presentation.indicator = Some((dial.rect, dial.rect.height * 0.5));
                presentation.indicator_z = Some(dial.z_index);
            }
            SceneNode::RoundedRect(thumb) if thumb.z_index == 5 => {
                presentation.indicator = Some((thumb.rect, thumb.rect.height * 0.5));
                presentation.indicator_z = Some(thumb.z_index);
            }
            SceneNode::Rect(handle) if handle.z_index == 4 => {
                // The edge tab is the only four-unit-wide structural rect.
                if handle.rect.width == 4.0 && handle.rect.height > 4.0 {
                    presentation.indicator = Some((handle.rect, 0.0));
                    presentation.indicator_z = Some(handle.z_index);
                }
            }
            SceneNode::BorderRect(border) if border.z_index >= LAYER_FOCUS => {
                presentation.cues.push(FocusCue {
                    rect: border.rect,
                    color: border.border_color,
                    width: border.border_width,
                    radius: border.radius,
                    clips: clips.clone(),
                    z_index: border.z_index,
                });
            }
            _ => {}
        }
    }
}

fn slider_scene(
    theme: &Theme,
    style: TrackDisplayStyle,
    focus: Option<KeyboardAuthorityMode>,
) -> (Vec<FocusCue>, RectF) {
    let (presentation, rect) = slider_scene_at(theme, style, focus, ValueFieldSide::Right);
    (presentation.cues, rect)
}

fn slider_scene_at(
    theme: &Theme,
    style: TrackDisplayStyle,
    focus: Option<KeyboardAuthorityMode>,
    side: ValueFieldSide,
) -> (Presentation, RectF) {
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
    style: TrackDisplayStyle,
    side: ValueFieldSide,
    value: f32,
    label: bool,
    value_field: bool,
}

fn slider_scene_case(
    theme: &Theme,
    focus: Option<KeyboardAuthorityMode>,
    case: SceneCase,
) -> (Presentation, RectF) {
    slider_scene_case_scaled(theme, focus, case, 1.0)
}

fn slider_scene_case_scaled(
    theme: &Theme,
    focus: Option<KeyboardAuthorityMode>,
    case: SceneCase,
    scale: f32,
) -> (Presentation, RectF) {
    let mut tree = WidgetTree::new();
    let frame_width = if case.style == TrackDisplayStyle::Radial && !case.label && !case.value_field
    {
        theme.geometry.track_bar.bar_height * 2.0
    } else {
        320.0
    };
    let root = tree.create_root(
        Box::new(Container::empty().with_width(frame_width).with_height(32.0)),
        None,
        0,
    );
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
        domains
            .primary_state_mut()
            .focus_manager
            .set_focus(Some(owner));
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
    assert_eq!(
        tree.node(control)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Slider>()
            .unwrap()
            .value(),
        case.value,
    );
    let rect = tree.get_absolute_paint_rect(control).unwrap();
    let mut presentation = Presentation::default();
    collect_presentation(
        &scene.root,
        &mut presentation,
        &mut text_engine,
        theme.colors.surfaces.content.into(),
        &mut Vec::new(),
    );
    presentation
        .value_fields
        .retain(|field| field.height == rect.height);
    (presentation, rect)
}

const STYLES: [TrackDisplayStyle; 4] = [
    TrackDisplayStyle::Track,
    TrackDisplayStyle::Bar,
    TrackDisplayStyle::Pill,
    TrackDisplayStyle::Radial,
];

#[test]
fn slider_focus_appearance_excludes_owned_text_and_value_field() {
    for theme in [Theme::light(), Theme::dark()] {
        for style in STYLES {
            for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
                for mode in [
                    KeyboardAuthorityMode::Navigation,
                    KeyboardAuthorityMode::Capture,
                ] {
                    let (presentation, _) = slider_scene_at(&theme, style, Some(mode), side);
                    assert_eq!(presentation.cues.len(), 1);
                    assert_eq!(presentation.texts.len(), 2);
                    assert_eq!(presentation.value_fields.len(), 1);
                    let cue = &presentation.cues[0];
                    let indicator_z = presentation.indicator_z.unwrap();
                    assert!(
                        cue.z_index > indicator_z,
                        "SPEC-HAL-359 requires strict cue-over-indicator order: {style:?}, cue Z={}, indicator Z={indicator_z}",
                        cue.z_index,
                    );
                    assert!(cue.z_index < LAYER_SCROLLBAR);
                    for region in presentation.texts.iter().chain(&presentation.value_fields) {
                        assert!(
                            cue.rect.intersection(region).is_none(),
                            "indicator-local cue must exclude owned text/value region: {style:?}, {side:?}, {mode:?}, cue={:?}, region={region:?}",
                            cue.rect,
                        );
                    }
                    let expected_color = if style == TrackDisplayStyle::Track {
                        theme.focus_ring.capture_color
                    } else {
                        theme.colors.borders.focus
                    };
                    assert_eq!(cue.color, expected_color.into());
                }
            }
        }
    }
}

#[test]
fn slider_focus_appearance_radial_left_value_field_keeps_dial_available() {
    let (presentation, _) = slider_scene_at(
        &Theme::default(),
        TrackDisplayStyle::Radial,
        Some(KeyboardAuthorityMode::Navigation),
        ValueFieldSide::Left,
    );
    let dial = presentation.dial.unwrap();
    assert_eq!(presentation.value_fields.len(), 1);
    assert!(
        dial.intersection(&presentation.value_fields[0]).is_none(),
        "a dial-local cue cannot exclude a value field that covers its target: dial={dial:?}, field={:?}",
        presentation.value_fields[0],
    );
}

#[test]
fn slider_focus_appearance_capture_is_distinct_without_changing_geometry() {
    for theme in [Theme::light(), Theme::dark()] {
        for style in STYLES {
            let (focused, rect) =
                slider_scene(&theme, style, Some(KeyboardAuthorityMode::Navigation));
            let (captured, captured_rect) =
                slider_scene(&theme, style, Some(KeyboardAuthorityMode::Capture));
            assert_eq!(captured_rect, rect);
            assert_eq!(focused.len(), 1);
            assert_eq!(captured.len(), 1);
            assert_ne!(
                focused, captured,
                "keyboard capture must remain distinguishable: {style:?}"
            );
            assert!(captured[0].width > focused[0].width);
        }
    }
}

#[test]
fn slider_focus_appearance_does_not_paint_an_unowned_cue() {
    for style in STYLES {
        let (cues, _) = slider_scene(&Theme::default(), style, None);
        assert!(cues.is_empty());
    }
}

#[test]
fn slider_focus_appearance_preserves_a_distinct_configured_capture_width() {
    let mut theme = Theme::default();
    theme.focus_ring.captured_width = 3.0;
    for style in STYLES {
        let (cues, _) = slider_scene(&theme, style, Some(KeyboardAuthorityMode::Capture));
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].width, 3.0);
    }
}

fn encloses(bounds: RectF, rect: RectF) -> bool {
    rect.left() >= bounds.left()
        && rect.right() <= bounds.right()
        && rect.top() >= bounds.top()
        && rect.bottom() <= bounds.bottom()
}

fn inside_rounded_rect(rect: RectF, radius: f32, point: (f32, f32)) -> bool {
    if rect.width <= 0.0
        || rect.height <= 0.0
        || point.0 < rect.left()
        || point.0 > rect.right()
        || point.1 < rect.top()
        || point.1 > rect.bottom()
    {
        return false;
    }
    let radius = radius.max(0.0).min(rect.width.min(rect.height) * 0.5);
    let corner_x = point.0.clamp(rect.left() + radius, rect.right() - radius);
    let corner_y = point.1.clamp(rect.top() + radius, rect.bottom() - radius);
    (point.0 - corner_x).powi(2) + (point.1 - corner_y).powi(2) <= radius * radius
}

fn inside_stroke(cue: &FocusCue, point: (f32, f32)) -> bool {
    inside_rounded_rect(cue.rect, cue.radius, point)
        && !inside_rounded_rect(
            cue.rect.expand(-cue.width),
            (cue.radius - cue.width).max(0.0),
            point,
        )
}

#[test]
fn slider_focus_appearance_track_outline_is_separate_from_the_thumb_fill() {
    for theme in [Theme::light(), Theme::dark()] {
        for mode in [
            KeyboardAuthorityMode::Navigation,
            KeyboardAuthorityMode::Capture,
        ] {
            let (presentation, _) = slider_scene_at(
                &theme,
                TrackDisplayStyle::Track,
                Some(mode),
                ValueFieldSide::Right,
            );
            let cue = &presentation.cues[0];
            let (thumb, _) = presentation.indicator.unwrap();
            let center_x = thumb.x + thumb.width * 0.5;
            assert!(
                !inside_stroke(cue, (center_x, thumb.top() - 0.5)),
                "{mode:?}: same-color focus stroke joins the thumb fill without a visible gap"
            );
            assert!(inside_stroke(
                cue,
                (center_x, thumb.top() - 2.0 - cue.width * 0.5)
            ));
        }
    }
}

fn visible_stroke_point(
    cue: &FocusCue,
    indicator: (RectF, f32),
    exclude: Option<&FocusCue>,
) -> Option<(f32, f32)> {
    assert!(cue.color.a > 0.0 && cue.width >= 1.0);
    let mut y = cue.rect.top() + 0.25;
    while y < cue.rect.bottom() {
        let mut x = cue.rect.left() + 0.25;
        while x < cue.rect.right() {
            let point = (x, y);
            if inside_stroke(cue, point)
                && !inside_rounded_rect(indicator.0, indicator.1, point)
                && exclude.is_none_or(|other| !inside_stroke(other, point))
                && cue
                    .clips
                    .iter()
                    .all(|clip| inside_rounded_rect(*clip, 0.0, point))
            {
                return Some(point);
            }
            x += 0.5;
        }
        y += 0.5;
    }
    None
}

#[test]
fn slider_focus_appearance_indicator_local_visibility_and_capture_survive_parent_clip() {
    for theme in [Theme::light(), Theme::dark()] {
        for style in STYLES {
            for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
                for (label, value_field) in
                    [(true, true), (true, false), (false, true), (false, false)]
                {
                    for value in [0.0, 42.0, 100.0] {
                        for capture_width in [theme.focus_ring.focused_width, 3.0] {
                            let mut configured = theme.clone();
                            configured.focus_ring.captured_width = capture_width;
                            let case = SceneCase {
                                style,
                                side,
                                value,
                                label,
                                value_field,
                            };
                            let (focused, rect) = slider_scene_case(
                                &configured,
                                Some(KeyboardAuthorityMode::Navigation),
                                case,
                            );
                            let (captured, captured_rect) = slider_scene_case(
                                &configured,
                                Some(KeyboardAuthorityMode::Capture),
                                case,
                            );
                            assert_eq!(captured_rect, rect);
                            assert_eq!(focused.cues.len(), 1);
                            assert_eq!(captured.cues.len(), 1);
                            assert_eq!(focused.indicator, captured.indicator);
                            let indicator = focused.indicator.unwrap();
                            for presentation in [&focused, &captured] {
                                let cue = &presentation.cues[0];
                                if style == TrackDisplayStyle::Track {
                                    assert!((cue.rect.width - cue.rect.height).abs() < 0.001);
                                    assert!(
                                        (cue.rect.x + cue.rect.width * 0.5
                                            - indicator.0.x
                                            - indicator.0.width * 0.5)
                                            .abs()
                                            < 0.001
                                    );
                                    assert!(
                                        (cue.rect.y + cue.rect.height * 0.5
                                            - indicator.0.y
                                            - indicator.0.height * 0.5)
                                            .abs()
                                            < 0.001
                                    );
                                }
                                assert!(!cue.clips.is_empty());
                                assert!(
                                    encloses(rect, cue.rect),
                                    "{style:?}/{side:?}/{value}: cue exceeds control paint domain"
                                );
                                assert!(
                                    encloses(
                                        indicator.0.expand(
                                            cue.width
                                                + if style == TrackDisplayStyle::Track {
                                                    2.0
                                                } else {
                                                    0.0
                                                },
                                        ),
                                        cue.rect,
                                    ),
                                    "{style:?}/{side:?}/{value}: cue {:?} is not local to indicator {:?}",
                                    cue.rect,
                                    indicator.0
                                );
                                for clip in &cue.clips {
                                    assert!(
                                        encloses(*clip, cue.rect),
                                        "{style:?}/{side:?}/{value}: cue exceeds parent clip"
                                    );
                                }
                                for region in
                                    presentation.texts.iter().chain(&presentation.value_fields)
                                {
                                    assert!(
                                        cue.rect.intersection(region).is_none(),
                                        "{style:?}/{side:?}/{value}: cue intersects text/value region {region:?}"
                                    );
                                }
                                assert!(
                                    visible_stroke_point(cue, indicator, None).is_some(),
                                    "{style:?}/{side:?}/{value}, label={label}, field={value_field}: no visible cue outside indicator fill"
                                );
                            }
                            assert_eq!(focused.cues[0].width, configured.focus_ring.focused_width);
                            assert_eq!(
                                captured.cues[0].width,
                                if capture_width == configured.focus_ring.focused_width {
                                    capture_width + 1.0
                                } else {
                                    capture_width
                                }
                            );
                            assert!(
                                visible_stroke_point(
                                    &captured.cues[0],
                                    indicator,
                                    Some(&focused.cues[0])
                                )
                                .is_some(),
                                "{style:?}/{side:?}/{value}, label={label}, field={value_field}: no Capture coverage distinct from Navigation"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn slider_track_endpoint_cues_remain_complete_at_fractional_density() {
    for side in [ValueFieldSide::Left, ValueFieldSide::Right] {
        for mode in [
            KeyboardAuthorityMode::Navigation,
            KeyboardAuthorityMode::Capture,
        ] {
            let mut endpoint_cues = Vec::new();
            for value in [0.0, 100.0] {
                let (presentation, bounds) = slider_scene_case_scaled(
                    &Theme::light(),
                    Some(mode),
                    SceneCase {
                        style: TrackDisplayStyle::Track,
                        side,
                        value,
                        label: true,
                        value_field: true,
                    },
                    1.5,
                );
                let cue = &presentation.cues[0];
                let thumb = presentation.indicator.unwrap().0;
                let track = presentation.track.unwrap();
                if value == 0.0 {
                    assert!((thumb.x - track.x).abs() < 0.001);
                    assert!(cue.rect.x < track.x);
                } else {
                    assert!((thumb.right() - track.right()).abs() < 0.001);
                    assert!(cue.rect.right() > track.right());
                }
                assert!(cue.rect.x >= bounds.x && cue.rect.right() <= bounds.right());
                assert!((cue.rect.width - cue.rect.height).abs() < 0.001);
                assert!(
                    (cue.rect.x + cue.rect.width * 0.5 - thumb.x - thumb.width * 0.5).abs() < 0.001
                );
                assert!(
                    (cue.rect.y + cue.rect.height * 0.5 - thumb.y - thumb.height * 0.5).abs()
                        < 0.001
                );
                endpoint_cues.push((cue.rect.width, cue.rect.height, cue.radius, thumb.width));
            }
            assert_eq!(endpoint_cues[0], endpoint_cues[1]);
        }
    }
}
