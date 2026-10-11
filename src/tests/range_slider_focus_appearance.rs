use crate::core::app::{build_scene_with_appearance, test_begin_frame_layout_tracking};
use crate::core::event::{
    Event, EventPhase, InteractionDomains, KeyCode, KeyEvent, KeyboardAuthorityMode, Modifiers,
    WindowId,
};
use crate::core::icon::IconRegistry;
use crate::core::layout::Constraints;
use crate::core::layout_transition::ActiveLayoutTransitions;
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_FOCUS, TrackDisplayStyle};
use crate::core::scene::{Color, SceneNode};
use crate::core::theme::Theme;
use crate::core::transition::TransitionLayer;
use crate::core::widget::EventContext;
use crate::core::widget_tree::{OverflowMode, WidgetTree};
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::container::Container;
use crate::widgets::range_slider::{RangeHandle, RangeSlider};

#[derive(Debug, PartialEq)]
struct FocusCue {
    rect: RectF,
    color: Color,
    width: f32,
    radius: f32,
    clips: Vec<RectF>,
}

#[derive(Default)]
struct Presentation {
    cues: Vec<FocusCue>,
    focused_thumbs: Vec<(RectF, Color)>,
    bar_handles: Vec<(RectF, Color)>,
}

fn collect_presentation(
    nodes: &[SceneNode],
    presentation: &mut Presentation,
    clips: &mut Vec<RectF>,
) {
    for node in nodes {
        match node {
            SceneNode::RetainedFragment(fragment) => {
                collect_presentation(&fragment.children, presentation, clips);
            }
            SceneNode::Clip(clip) => {
                clips.push(clip.rect);
                collect_presentation(&clip.children, presentation, clips);
                clips.pop();
            }
            SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS => {
                presentation.cues.push(FocusCue {
                    rect: border.rect,
                    color: border.border_color,
                    width: border.border_width,
                    radius: border.radius,
                    clips: clips.clone(),
                });
            }
            SceneNode::RoundedRect(thumb) if thumb.z_index == 5 => {
                presentation.focused_thumbs.push((thumb.rect, thumb.color));
            }
            SceneNode::Rect(handle) if handle.z_index == 4 => {
                presentation.bar_handles.push((handle.rect, handle.color));
            }
            _ => {}
        }
    }
}

fn range_scene(
    theme: &Theme,
    style: TrackDisplayStyle,
    mode: Option<KeyboardAuthorityMode>,
) -> (Presentation, RectF) {
    range_scene_at(theme, style, mode, 25.0, 75.0, RangeHandle::Low, false)
}

fn range_scene_at(
    theme: &Theme,
    style: TrackDisplayStyle,
    mode: Option<KeyboardAuthorityMode>,
    low: f32,
    high: f32,
    handle: RangeHandle,
    parent_clip: bool,
) -> (Presentation, RectF) {
    let mut tree = WidgetTree::new();
    let slider = Box::new(RangeSlider::new(0.0, 100.0, low, high).with_display_style(style));
    let (root, control) = if parent_clip {
        let root = tree.create_root(
            Box::new(Container::empty().with_width(320.0).with_height(32.0)),
            None,
            0,
        );
        tree.set_overflow(root, OverflowMode::Clip);
        let control = tree.add_child(root, slider, None, 0);
        (root, control)
    } else {
        let root = tree.create_root(slider, None, 0);
        (root, root)
    };
    let owner = tree.widget_id_for_node(control).unwrap();
    let mut domains = InteractionDomains::new();
    if let Some(mode) = mode {
        domains
            .primary_state_mut()
            .focus_manager
            .set_focus(Some(owner));
        let initial_mode = if handle == RangeHandle::High {
            KeyboardAuthorityMode::Capture
        } else {
            mode
        };
        domains.primary_state_mut().keyboard_mode = initial_mode;
        let tree_ptr = &mut tree as *mut WidgetTree;
        let mut cx = EventContext::new(
            owner,
            tree_ptr,
            0,
            std::ptr::null_mut(),
            None,
            None,
            false,
            false,
            initial_mode,
        );
        let widget = &mut tree.node_mut(control).unwrap().widget;
        widget.on_focus(&mut cx);
        if initial_mode == KeyboardAuthorityMode::Capture {
            widget.on_capture_enter(&mut cx);
        }
        if handle == RangeHandle::High {
            assert!(widget.handle_event(
                &mut cx,
                &Event::Key(KeyEvent {
                    key_code: KeyCode::Tab,

                    physical_key: crate::core::event::PhysicalKeyCode::Unknown,
                    is_down: true,
                    is_repeat: false,
                    modifiers: Modifiers {
                        ctrl: false,
                        alt: false,
                        shift: false,
                        meta: false,
                    },
                    text: None,
                }),
                EventPhase::Target,
            ));
            if mode == KeyboardAuthorityMode::Navigation {
                cx.keyboard_mode = mode;
                widget.on_capture_leave(&mut cx);
            }
        }
        domains.primary_state_mut().keyboard_mode = mode;
    }
    let authority_mode = domains.primary_state().keyboard_mode;
    test_begin_frame_layout_tracking();
    let scene = build_scene_with_appearance(
        &mut tree,
        root,
        Constraints::tight(Size::new(320.0, 32.0)),
        theme,
        &mut FontManagerTextEngine::new(),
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
    assert_eq!(tree.widget_id_for_node(control), Some(owner));
    assert_eq!(domains.primary_state().keyboard_mode, authority_mode);
    let widget = &tree.node(control).unwrap().widget;
    assert!(widget.capture_eligible());
    let value = widget
        .as_any()
        .downcast_ref::<RangeSlider>()
        .unwrap()
        .value();
    assert_eq!((value.low, value.high), (low, high));
    let rect = tree.get_absolute_paint_rect(control).unwrap();
    let mut presentation = Presentation::default();
    collect_presentation(&scene.root, &mut presentation, &mut Vec::new());
    (presentation, rect)
}

fn assert_distinct_capture(styles: &[TrackDisplayStyle]) {
    for theme in [Theme::light(), Theme::dark()] {
        for &style in styles {
            let (focused, rect) =
                range_scene(&theme, style, Some(KeyboardAuthorityMode::Navigation));
            let (captured, captured_rect) =
                range_scene(&theme, style, Some(KeyboardAuthorityMode::Capture));
            assert_eq!(captured_rect, rect);
            assert_eq!(focused.cues.len(), 1);
            assert_eq!(captured.cues.len(), 1);
            assert_ne!(
                focused.cues, captured.cues,
                "RangeSlider capture must remain distinguishable: {style:?}"
            );
        }
    }
}

#[test]
fn range_slider_focus_appearance_track_capture_differs_from_navigation() {
    assert_distinct_capture(&[TrackDisplayStyle::Track, TrackDisplayStyle::Radial]);
}

#[test]
fn range_slider_focus_appearance_bar_capture_differs_from_navigation() {
    assert_distinct_capture(&[TrackDisplayStyle::Bar, TrackDisplayStyle::Pill]);
}

#[test]
fn range_slider_focus_appearance_is_visible_around_the_filled_thumb() {
    for theme in [Theme::light(), Theme::dark()] {
        let (presentation, _) = range_scene(
            &theme,
            TrackDisplayStyle::Track,
            Some(KeyboardAuthorityMode::Navigation),
        );
        assert_eq!(presentation.cues.len(), 1);
        assert_eq!(presentation.focused_thumbs.len(), 1);
        let cue = &presentation.cues[0];
        let (thumb, fill) = presentation.focused_thumbs[0];
        if cue.color == fill {
            assert!(
                cue.rect.left() < thumb.left()
                    || cue.rect.right() > thumb.right()
                    || cue.rect.top() < thumb.top()
                    || cue.rect.bottom() > thumb.bottom(),
                "an equal-color stroke wholly inside the resting fill cannot indicate focus"
            );
        }
    }
}

#[test]
fn range_slider_focus_appearance_preserves_a_distinct_configured_capture_width() {
    let mut theme = Theme::default();
    theme.focus_ring.captured_width = 3.0;
    for style in [TrackDisplayStyle::Track, TrackDisplayStyle::Bar] {
        let (presentation, _) = range_scene(&theme, style, Some(KeyboardAuthorityMode::Capture));
        assert_eq!(presentation.cues.len(), 1);
        assert_eq!(presentation.cues[0].width, 3.0);
    }
}

#[test]
fn range_slider_focus_appearance_does_not_paint_an_unowned_cue() {
    for style in [TrackDisplayStyle::Track, TrackDisplayStyle::Bar] {
        let (presentation, _) = range_scene(&Theme::default(), style, None);
        assert!(presentation.cues.is_empty());
    }
}

#[test]
fn range_slider_focus_appearance_outset_stays_inside_the_existing_parent_clip() {
    let mut clipped = Vec::new();
    for theme in [Theme::light(), Theme::dark()] {
        for style in [
            TrackDisplayStyle::Track,
            TrackDisplayStyle::Radial,
            TrackDisplayStyle::Bar,
            TrackDisplayStyle::Pill,
        ] {
            for mode in [
                KeyboardAuthorityMode::Navigation,
                KeyboardAuthorityMode::Capture,
            ] {
                for (low, high) in [(25.0, 75.0), (0.0, 100.0)] {
                    let (presentation, rect) = range_scene_at(
                        &theme,
                        style,
                        Some(mode),
                        low,
                        high,
                        RangeHandle::Low,
                        true,
                    );
                    assert_eq!(presentation.cues.len(), 1);
                    let cue = &presentation.cues[0];
                    assert_eq!(cue.clips, vec![rect]);
                    for clip in &cue.clips {
                        if cue.rect.left() < clip.left()
                            || cue.rect.right() > clip.right()
                            || cue.rect.top() < clip.top()
                            || cue.rect.bottom() > clip.bottom()
                        {
                            clipped.push(format!(
                                "{style:?} {mode:?} ({low}, {high}): cue {:?} exceeds canonical clip {clip:?}",
                                cue.rect,
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(clipped.is_empty(), "{}", clipped.join("\n"));
}

#[test]
fn range_slider_focus_appearance_bounded_endpoints_keep_visible_distinct_cues() {
    for theme in [Theme::light(), Theme::dark()] {
        for style in [
            TrackDisplayStyle::Track,
            TrackDisplayStyle::Radial,
            TrackDisplayStyle::Bar,
            TrackDisplayStyle::Pill,
        ] {
            for handle in [RangeHandle::Low, RangeHandle::High] {
                for capture_width in [theme.focus_ring.focused_width, 3.0] {
                    let mut configured_theme = theme.clone();
                    configured_theme.focus_ring.captured_width = capture_width;
                    let (focused, rect) = range_scene_at(
                        &configured_theme,
                        style,
                        Some(KeyboardAuthorityMode::Navigation),
                        0.0,
                        100.0,
                        handle,
                        true,
                    );
                    let (captured, captured_rect) = range_scene_at(
                        &configured_theme,
                        style,
                        Some(KeyboardAuthorityMode::Capture),
                        0.0,
                        100.0,
                        handle,
                        true,
                    );
                    assert_eq!(captured_rect, rect);
                    assert_eq!(focused.cues.len(), 1);
                    assert_eq!(captured.cues.len(), 1);
                    assert_eq!(
                        focused.cues[0].width,
                        configured_theme.focus_ring.focused_width
                    );
                    assert_eq!(
                        captured.cues[0].width,
                        if capture_width == configured_theme.focus_ring.focused_width {
                            capture_width + 1.0
                        } else {
                            capture_width
                        },
                    );
                    for presentation in [&focused, &captured] {
                        let fill = match style {
                            TrackDisplayStyle::Track | TrackDisplayStyle::Radial => {
                                assert_eq!(presentation.focused_thumbs.len(), 1);
                                presentation.focused_thumbs[0].0
                            }
                            TrackDisplayStyle::Bar | TrackDisplayStyle::Pill => {
                                assert_eq!(presentation.bar_handles.len(), 2);
                                let compare = |a: &&(RectF, Color), b: &&(RectF, Color)| {
                                    a.0.left().total_cmp(&b.0.left())
                                };
                                let selected = if handle == RangeHandle::Low {
                                    presentation.bar_handles.iter().min_by(compare)
                                } else {
                                    presentation.bar_handles.iter().max_by(compare)
                                };
                                selected.unwrap().0
                            }
                        };
                        let cue = &presentation.cues[0];
                        assert_eq!(cue.clips, vec![rect]);
                        assert!(cue.rect.intersection(&fill).is_some());
                        let point = top_stroke_point(cue);
                        assert!(
                            point.1 < fill.top(),
                            "{style:?} {handle:?}: no stroke coverage outside the selected fill",
                        );
                        for clip in &cue.clips {
                            assert!(encloses(*clip, cue.rect), "{style:?} {handle:?}");
                        }
                    }
                    let capture_point = top_stroke_point(&captured.cues[0]);
                    assert!(
                        capture_point.1 < focused.cues[0].rect.top(),
                        "{style:?} {handle:?}: Capture has no coverage beyond Navigation",
                    );
                }
            }
        }
    }
}

fn encloses(bounds: RectF, rect: RectF) -> bool {
    rect.left() >= bounds.left()
        && rect.right() <= bounds.right()
        && rect.top() >= bounds.top()
        && rect.bottom() <= bounds.bottom()
}

fn top_stroke_point(cue: &FocusCue) -> (f32, f32) {
    // The top midpoint lies in the straight/tangent border of a valid rounded rect.
    assert!(cue.color.a > 0.0);
    assert!(cue.width >= 1.0);
    assert!(cue.radius <= cue.rect.width.min(cue.rect.height) * 0.5);
    assert!(cue.rect.height > 1.0);
    (cue.rect.x + cue.rect.width * 0.5, cue.rect.top() + 0.5)
}
