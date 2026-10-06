// The scene entry requires private engine frame bookkeeping between frames.
use crate::core::app::{build_scene_with_appearance, test_begin_frame_layout_tracking};
use crate::core::event::{InteractionDomains, KeyboardAuthorityMode, WindowId};
use crate::core::icon::IconRegistry;
use crate::core::layout::Constraints;
use crate::core::layout_transition::ActiveLayoutTransitions;
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_FOCUS, TrackDisplayStyle};
use crate::core::scene::{Color, SceneNode};
use crate::core::theme::Theme;
use crate::core::transition::TransitionLayer;
use crate::core::widget_tree::WidgetTree;
use crate::platform::font_manager_text_engine::FontManagerTextEngine;
use crate::widgets::slider::Slider;

#[derive(Debug, PartialEq)]
struct FocusCue {
    rect: RectF,
    color: Color,
    width: f32,
}

fn collect_focus_cues(nodes: &[SceneNode], cues: &mut Vec<FocusCue>) {
    for node in nodes {
        match node {
            SceneNode::RetainedFragment(fragment) => {
                collect_focus_cues(&fragment.children, cues);
            }
            SceneNode::BorderRect(border) if border.z_index == LAYER_FOCUS => {
                cues.push(FocusCue {
                    rect: border.rect,
                    color: border.border_color,
                    width: border.border_width,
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
    let mut tree = WidgetTree::new();
    let root = tree.create_root(
        Box::new(
            Slider::new(0.0, 100.0)
                .with_value(42.0)
                .with_label("Alpha")
                .with_value_display()
                .with_display_style(style),
        ),
        None,
        0,
    );
    let owner = tree.widget_id_for_node(root).unwrap();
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
    assert_eq!(tree.widget_id_for_node(root), Some(owner));
    assert_eq!(domains.primary_state().keyboard_mode, mode);
    assert_eq!(
        tree.node(root)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<Slider>()
            .unwrap()
            .value(),
        42.0,
    );
    let rect = tree.get_absolute_paint_rect(root).unwrap();
    let mut cues = Vec::new();
    collect_focus_cues(&scene.root, &mut cues);
    (cues, rect)
}

const STYLES: [TrackDisplayStyle; 4] = [
    TrackDisplayStyle::Track,
    TrackDisplayStyle::Bar,
    TrackDisplayStyle::Pill,
    TrackDisplayStyle::Radial,
];

#[test]
fn slider_focus_appearance_is_visible_on_the_complete_control() {
    for theme in [Theme::light(), Theme::dark()] {
        for style in STYLES {
            let (cues, rect) = slider_scene(&theme, style, Some(KeyboardAuthorityMode::Navigation));
            assert_eq!(
                cues.len(),
                1,
                "one complete Slider focus projection: {style:?}"
            );
            assert_eq!(
                cues[0].rect, rect,
                "focus cannot hide inside the resting blue thumb"
            );
            assert_eq!(cues[0].color, theme.colors.borders.focus.into());
            assert_eq!(cues[0].width, theme.focus_ring.focused_width);
        }
    }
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
