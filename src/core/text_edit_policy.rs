// SPEC-HAL-108 §13: Text Editing Policy Enforcement
//
// Centralized policy decision function for TextField and TextArea.
// Widgets call this before ordinary event side effects; lifecycle cleanup is separate.

use crate::core::event::{Event, KeyCode, KeyEvent};

// ============================================================================
// SPEC-HAL-109 Stage F: Single-line vs Multi-line Editing Policy
// ============================================================================

/// Policy governing single-line vs multi-line editing behavior.
///
/// This struct captures all legitimate behavioral differences between
/// TextField and TextArea. INV-F.P1 requires all such differences to
/// consult this policy explicitly.
#[derive(Debug, Clone, Copy)]
pub struct TextEditingPolicy {
    /// True for single-line widgets (TextField), false for multi-line (TextArea).
    pub single_line: bool,
    /// Whether Enter key inserts a newline. False for TextField.
    pub allow_newline: bool,
    /// Whether pasted newlines are normalized to spaces. True for TextField.
    pub normalize_paste_newlines: bool,
    /// Whether Up/Down arrow navigation is enabled. False for TextField.
    pub allow_vertical_navigation: bool,
    /// Whether scroll wheel events are handled. False for TextField.
    pub allow_vertical_scroll: bool,
}

impl TextEditingPolicy {
    /// Policy for single-line text fields.
    pub fn single_line() -> Self {
        Self {
            single_line: true,
            allow_newline: false,
            normalize_paste_newlines: true,
            allow_vertical_navigation: false,
            allow_vertical_scroll: false,
        }
    }

    /// Policy for multi-line text areas.
    pub fn multi_line() -> Self {
        Self {
            single_line: false,
            allow_newline: true,
            normalize_paste_newlines: false,
            allow_vertical_navigation: true,
            allow_vertical_scroll: true,
        }
    }
}

impl Default for TextEditingPolicy {
    fn default() -> Self {
        Self::multi_line()
    }
}

/// Policy configuration for text editing widgets.
///
/// This mirrors the conceptual TextEditPolicy from SPEC-HAL-108.
/// Widgets may construct this from their config fields.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextEditPolicy {
    pub enabled: bool,
    pub read_only: bool,
}

/// Decision outcome from policy evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyDecision {
    /// Event is allowed; widget continues normal routing.
    Allow,
    /// Event is denied; widget returns true (consumed, no mutation).
    DenyConsume,
    /// Event is denied; widget returns false (bubble, no interaction).
    DenyBubble,
}

/// Evaluate policy against an event.
///
/// Decision rules (SPEC-HAL-108 §13):
/// 1. enabled == false → DenyBubble
/// 2. enabled == true AND read_only == true AND event is mutation → DenyConsume
/// 3. Otherwise → Allow
pub fn decide_text_edit_policy(policy: &TextEditPolicy, event: &Event) -> PolicyDecision {
    // Rule 1: Disabled widget denies all interaction
    if !policy.enabled {
        return PolicyDecision::DenyBubble;
    }

    // Rule 2: Read-only widget denies mutations but consumes them
    if policy.read_only && is_mutation_event(event) {
        return PolicyDecision::DenyConsume;
    }

    // Rule 3: Otherwise allow
    PolicyDecision::Allow
}

pub(crate) fn is_primary_shortcut(modifiers: crate::core::event::Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.meta
    } else {
        modifiers.ctrl
    }
}

fn is_mutating_shortcut(text: &str) -> bool {
    ["x", "v", "z", "y"]
        .iter()
        .any(|key| text.eq_ignore_ascii_case(key))
}

/// Classify edits before clipboard, history, composition or caret side effects.
fn is_mutation_event(event: &Event) -> bool {
    match event {
        Event::Key(KeyEvent {
            key_code,
            modifiers,
            is_down: true,
            ..
        }) => {
            matches!(
                key_code,
                KeyCode::Backspace | KeyCode::Delete | KeyCode::Enter | KeyCode::Space
            ) || (is_primary_shortcut(*modifiers)
                && matches!(key_code, KeyCode::Character(ch) if matches!(ch.to_ascii_lowercase(), 'x' | 'v' | 'z' | 'y')))
        }
        Event::Text(text_event) => {
            if is_primary_shortcut(text_event.modifiers) {
                is_mutating_shortcut(&text_event.text)
            } else {
                !text_event.modifiers.ctrl && !text_event.modifiers.meta
            }
        }
        Event::Ime(
            crate::core::event::ImeEvent::PreEdit { .. }
            | crate::core::event::ImeEvent::Commit { .. },
        ) => true,
        _ => false,
    }
}
