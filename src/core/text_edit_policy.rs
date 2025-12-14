// RFC-HAL-108 §13: Text Editing Policy Enforcement
//
// Centralized policy decision function for TextField and TextArea.
// Widgets call this for focused Key/Text events only.

use crate::core::event::{Event, KeyCode, KeyEvent};

/// Policy configuration for text editing widgets.
///
/// This mirrors the conceptual TextEditPolicy from RFC-HAL-108.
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
/// Decision rules (RFC-HAL-108 §13):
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

/// Check if an event represents a mutation (insert/delete/enter/text).
/// Note: IME is explicitly out of scope for policy (separate lifecycle).
fn is_mutation_event(event: &Event) -> bool {
    match event {
        Event::Key(KeyEvent {
            key_code,
            is_down: true,
            ..
        }) => matches!(
            key_code,
            KeyCode::Backspace | KeyCode::Delete | KeyCode::Enter
        ),
        Event::Text(text_event) => {
            // Text input is mutation unless it's a shortcut (ctrl/meta held)
            // Shortcuts like Ctrl+C (copy) are not mutations
            !text_event.modifiers.ctrl && !text_event.modifiers.meta
        }
        _ => false,
    }
}
