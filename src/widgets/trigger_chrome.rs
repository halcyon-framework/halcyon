// SPEC-HAL-225: TriggerChrome — Shared Trigger Painting Primitive
// Pure visual helper for button-like trigger controls.
// Stateless. No caching. No allocations. No behavior.
//
// INV-225-A1: No internal state.
// INV-225-A2: No caching between calls.
// INV-225-A3: No allocations per paint call.
// INV-225-A4: All geometry derived from inputs only.
// INV-225-A5: Deterministic output.
// INV-225-A6: Zero references to ComboBox, DropdownMenu, MenuSurface, MenuItem.

use crate::core::{
    icon::{IconId, IconSize},
    math::{RectF, snap_to_physical},
    paint::{LAYER_CONTENT, RoundedCorners},
    text_engine::{GlyphRun, TextMetrics, compute_control_text_baseline_y},
    theme::{ControlChromeCategory, ControlChromeState, ControlValidationState, RadiusSpec},
    widget::PaintContext,
};

const LAYER_FOCUS: u32 = LAYER_CONTENT + 4;

/// Visual flags for trigger chrome rendering.
/// All flags are explicit inputs — never inferred from widget state.
#[derive(Copy, Clone, Debug)]
pub struct TriggerChromeFlags {
    pub enabled: bool,
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub open:    bool,
}

/// Adornment configuration for trigger chrome.
#[derive(Copy, Clone, Debug)]
pub struct TriggerChromeAdornments {
    pub caret: bool,
}

pub(super) fn shape_trigger_caption(cx: &mut PaintContext, label: &str) -> (GlyphRun, TextMetrics) {
    let size = cx.theme.typography.font_size;
    let font = cx.theme.ui_value(size);
    let run = font.shape(cx.text_engine, label);
    let metrics = font.run_metrics(cx.text_engine, &run, None).expect("trigger caption metrics");

    (run, metrics)
}

/// Paint a trigger chrome control surface.
/// Pure visual — no state, no caching, no behavior.
pub fn paint_trigger_chrome(cx: &mut PaintContext, rect: RectF, label: &str, flags: &TriggerChromeFlags, adornments: &TriggerChromeAdornments) {
    let padding_x = cx.theme.geometry.button.padding_x;
    let state = if !flags.enabled {
        ControlChromeState::Disabled
    } else if flags.pressed || flags.open {
        ControlChromeState::Pressed
    } else if flags.hovered {
        ControlChromeState::Hovered
    } else {
        ControlChromeState::Idle
    };
    // INV-225-STANDARD-CHROME: the existing raised palette and standard
    // rounded-control perimeter, without acquiring Button appearance identity.
    let desktop = cx.theme.desktop_button();
    let chrome = if desktop {
        cx.theme.desktop_button_chrome(state)
    } else {
        cx.theme
            .control_chrome(ControlChromeCategory::RaisedClickable, state, ControlValidationState::Neutral)
    };
    let face = if desktop {
        let snap = |value| snap_to_physical(value, cx.scale_factor);
        let (left, top) = (snap(rect.x), snap(rect.y));
        RectF::new(left, top, snap(rect.right()) - left, snap(rect.bottom()) - top)
    } else {
        rect
    };
    let radius = cx
        .theme
        .chrome_radius(ControlChromeCategory::RaisedClickable, cx.theme.radii.s, false)
        .min(face.width.max(0.0) * 0.5)
        .min(face.height.max(0.0) * 0.5);
    let corners = RoundedCorners::uniform(radius);
    let content_color = chrome.content_color;
    if let Some(fill) = chrome.fill {
        cx.scene.push_rounded_rect(face, fill, corners, LAYER_CONTENT, None);
    }
    cx.scene
        .push_border_rounded_rect(face, chrome.border_color, chrome.border_width, corners, LAYER_CONTENT + 1, None);

    // Label text
    let (label_run, metrics) = shape_trigger_caption(cx, label);
    let label_x = rect.x + padding_x;
    // NOTE: Control captions share Button's glyph baseline; a shaped run's height may include line gap.
    let baseline_y = rect.y + compute_control_text_baseline_y(rect.height, metrics.ascent, metrics.descent, cx.theme.typography.baseline_offset);
    let label_y = baseline_y - metrics.ascent;
    let caret_width = if adornments.caret { IconSize::S.logical_px() + padding_x } else { 0.0 };
    cx.scene
        .begin_clip(RectF::new(label_x, rect.y, (rect.width - padding_x - caret_width - padding_x).max(0.0), rect.height), None);
    cx.text_engine.draw(&label_run, label_x, label_y, content_color, LAYER_CONTENT + 2, cx.scene);
    cx.scene.end_clip();

    // Caret adornment
    if adornments.caret {
        if let Some(icon) = cx.icon_registry.get(IconId::CHEVRON_DOWN) {
            let size = IconSize::S.logical_px();
            cx.scene.begin_clip(rect, Some(corners));
            cx.scene
                .push_icon(cx.icon_registry.presentation(icon, size), rect.x + rect.width - padding_x - size, rect.y + (rect.height - size) * 0.5, size, content_color, LAYER_CONTENT + 3);
            cx.scene.end_clip();
        }
    }

    // Focus ring
    if flags.enabled && flags.focused {
        if desktop && cx.theme.ordinary_control_focus() && cx.theme.radii.s == RadiusSpec::default().s {
            let inset = 1.0_f32.min(face.width.min(face.height).max(0.0) * 0.125);
            let cue = face.expand(-inset);
            let width = chrome.focus_width.min(cue.width.min(cue.height).max(0.0) * 0.5);
            cx.scene
                .push_border_rounded_rect(cue, chrome.focus_color, width, RoundedCorners::uniform((radius - inset).max(0.0)), LAYER_FOCUS, None);
        } else {
            let focus = cx
                .theme
                .control_chrome(ControlChromeCategory::RaisedClickable, ControlChromeState::Focused, ControlValidationState::Neutral);
            cx.scene
                .push_border_rounded_rect(face, focus.focus_color, focus.focus_width, corners, LAYER_FOCUS, None);
        }
    }
}
