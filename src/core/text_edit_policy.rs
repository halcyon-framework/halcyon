// SPEC-HAL-108 §13: Text Editing Policy Enforcement
//
// Centralized policy decision function for TextField and TextArea.
// Widgets call this before ordinary event side effects; lifecycle cleanup is separate.

use crate::core::event::{Event, KeyCode, KeyEvent};

/// Explicit syntax admission for new single-line user insertion (HAL108).
///
/// This constraint accepts editing prefixes, not committed domain values. It
/// does not parse, round, enforce ranges, or alter authoritative text projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TextInputMode {
    /// Unrestricted text, subject to the field's existing availability and limits.
    #[default]
    Text,

    /// ASCII digits with an optional leading sign, including an empty/sign prefix.
    Integer,

    /// A signed decimal mantissa and optional scientific exponent, including prefixes.
    Decimal,
}

impl TextInputMode {
    pub(crate) fn accepts(self, text: &str) -> bool {
        if self == Self::Text {
            return true;
        }

        let bytes = text.trim().as_bytes();
        let mut next = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
        let first_digit = next;
        while bytes.get(next).is_some_and(u8::is_ascii_digit) {
            next += 1;
        }
        let mut mantissa_digits = next - first_digit;

        if self == Self::Decimal && bytes.get(next) == Some(&b'.') {
            next += 1;
            let fraction = next;
            while bytes.get(next).is_some_and(u8::is_ascii_digit) {
                next += 1;
            }
            mantissa_digits += next - fraction;
        }

        if self == Self::Decimal && mantissa_digits > 0 && matches!(bytes.get(next), Some(b'e' | b'E')) {
            next += 1;
            if matches!(bytes.get(next), Some(b'+' | b'-')) {
                next += 1;
            }

            while bytes.get(next).is_some_and(u8::is_ascii_digit) {
                next += 1;
            }
        }

        next == bytes.len()
    }
}

// ============================================================================
// SPEC-HAL-109 Stage F: Single-line vs Multi-line Editing Policy
// ============================================================================

/// Flags for single-line and multi-line editing.
///
/// Widgets consult these flags for the editing differences covered by
/// INV-F.P1. The default uses the `multi_line` preset.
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
            single_line:               true,
            allow_newline:             false,
            normalize_paste_newlines:  true,
            allow_vertical_navigation: false,
            allow_vertical_scroll:     false,
        }
    }

    /// Policy for multi-line text areas.
    pub fn multi_line() -> Self {
        Self {
            single_line:               false,
            allow_newline:             true,
            normalize_paste_newlines:  false,
            allow_vertical_navigation: true,
            allow_vertical_scroll:     true,
        }
    }
}

impl Default for TextEditingPolicy {
    fn default() -> Self {
        Self::multi_line()
    }
}

/// Flags for admitting editing operations under SPEC-HAL-108.
///
/// The default sets both flags to `false`. Widgets supply their enabled and
/// read-only state when evaluating an event.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextEditPolicy {
    /// The policy returns `DenyBubble` when this flag is false.
    pub enabled: bool,

    /// Whether to return `DenyConsume` for classified mutations on an enabled widget.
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

/// Decide whether the widget may handle an event under its editing policy.
///
/// Disabled widgets receive `DenyBubble` before the event is classified.
/// Enabled read-only widgets receive `DenyConsume` for classified mutations.
/// Other events receive `Allow`.
///
/// The caller applies the decision before clipboard, caret, composition,
/// snapshot, history, or document changes.
pub fn decide_text_edit_policy(policy: &TextEditPolicy, event: &Event) -> PolicyDecision {
    decide_text_edit_operation(policy, || is_mutation_event(event))
}

pub(crate) fn decide_text_edit_operation(policy: &TextEditPolicy, mutates_document: impl FnOnce() -> bool) -> PolicyDecision {
    // Resolve disabled input before evaluating the mutation classifier.
    if !policy.enabled {
        return PolicyDecision::DenyBubble;
    }

    // Read-only input consumes document mutations without applying them.
    if policy.read_only && mutates_document() {
        return PolicyDecision::DenyConsume;
    }

    PolicyDecision::Allow
}

pub(crate) fn is_primary_shortcut(modifiers: crate::core::event::Modifiers) -> bool {
    primary_shortcut_for_target(modifiers, cfg!(target_arch = "wasm32"), cfg!(target_os = "macos"))
}

fn primary_shortcut_for_target(modifiers: crate::core::event::Modifiers, browser: bool, macos: bool) -> bool {
    // A browser target does not identify the host OS. Both conventional editing
    // modifiers remain qualified by the original widget's keyboard Capture.
    if browser {
        modifiers.meta || modifiers.ctrl
    } else if macos {
        modifiers.meta
    } else {
        modifiers.ctrl
    }
}

pub(crate) fn is_redo_shortcut(modifiers: crate::core::event::Modifiers, text: &str) -> bool {
    redo_shortcut_for_target(modifiers, text, cfg!(target_arch = "wasm32"), cfg!(target_os = "macos"))
}

fn redo_shortcut_for_target(modifiers: crate::core::event::Modifiers, text: &str, browser: bool, macos: bool) -> bool {
    (modifiers.meta && (browser || macos) && modifiers.shift && text.eq_ignore_ascii_case("z"))
        || (modifiers.ctrl && (browser || !macos) && (text.eq_ignore_ascii_case("y") || (modifiers.shift && text.eq_ignore_ascii_case("z"))))
}

fn is_mutating_shortcut(text: &str) -> bool {
    ["x", "v", "z", "y"].iter().any(|key| text.eq_ignore_ascii_case(key))
}

// Classify document mutations for the read-only admission gate.
fn is_mutation_event(event: &Event) -> bool {
    match event {
        Event::Key(KeyEvent {
            key_code,
            modifiers,
            is_down: true,
            ..
        }) => {
            matches!(key_code, KeyCode::Backspace | KeyCode::Delete | KeyCode::Enter | KeyCode::Space)
                || (is_primary_shortcut(*modifiers) && matches!(key_code, KeyCode::Character(ch) if matches!(ch.to_ascii_lowercase(), 'x' | 'v' | 'z' | 'y')))
        }
        Event::Text(text_event) => {
            if is_primary_shortcut(text_event.modifiers) {
                is_mutating_shortcut(&text_event.text)
            } else {
                !text_event.modifiers.ctrl && !text_event.modifiers.meta
            }
        }
        Event::Ime(crate::core::event::ImeEvent::PreEdit { .. } | crate::core::event::ImeEvent::Commit { .. }) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{is_primary_shortcut, is_redo_shortcut, primary_shortcut_for_target, redo_shortcut_for_target};
    use crate::core::event::Modifiers;

    #[test]
    fn numeric_input_modes_admit_complete_replacements_and_editing_prefixes() {
        use super::TextInputMode;

        for text in ["", "+", "-", "0", "-42", "+123", "  -17  "] {
            assert!(TextInputMode::Integer.accepts(text), "integer {text:?}");
            assert!(TextInputMode::Decimal.accepts(text), "decimal {text:?}");
        }

        for text in [".", "-.", "+.", "1.", ".5", "-.5", "1e", "1e-", "+1.25E+", "-2.5e-12", "  6.02e23\t"] {
            assert!(TextInputMode::Decimal.accepts(text), "decimal {text:?}");
            assert!(!TextInputMode::Integer.accepts(text), "integer {text:?}");
        }

        for text in ["word", "12word", "NaN", "inf", "1 2", "--1", "1.2.3", "e1", ".e", "1e2e3", "1e-+2", "１２"] {
            assert!(!TextInputMode::Integer.accepts(text), "integer {text:?}");
            assert!(!TextInputMode::Decimal.accepts(text), "decimal {text:?}");
            assert!(TextInputMode::Text.accepts(text), "free text {text:?}");
        }
    }

    #[test]
    fn safari_shortcut_primary_preserves_native_platform_policy() {
        let cases = [
            (false, false, false, [false, false, false]),
            (true, false, false, [true, false, true]),
            (false, true, false, [true, true, false]),
            (true, true, false, [true, true, true]),
            (false, false, true, [false, false, false]),
        ];
        for (ctrl, meta, alt, expected) in cases {
            let modifiers = Modifiers {
                ctrl,
                meta,
                alt,
                ..Default::default()
            };
            for (index, (browser, macos)) in [(true, false), (false, true), (false, false)].into_iter().enumerate() {
                assert_eq!(
                    primary_shortcut_for_target(modifiers, browser, macos),
                    expected[index],
                    "ctrl={ctrl} meta={meta} alt={alt} browser={browser} macos={macos}"
                );
            }
            assert_eq!(is_primary_shortcut(modifiers), primary_shortcut_for_target(modifiers, cfg!(target_arch = "wasm32"), cfg!(target_os = "macos")));
        }
    }

    #[test]
    fn safari_shortcut_redo_preserves_native_platform_policy() {
        let cases = [
            (false, true, true, "z", [true, true, false]),
            (false, true, true, "Z", [true, true, false]),
            (true, false, false, "y", [true, false, true]),
            (true, false, true, "Y", [true, false, true]),
            (true, false, true, "z", [true, false, true]),
            (false, true, false, "z", [false, false, false]),
            (true, false, false, "z", [false, false, false]),
            (false, true, false, "y", [false, false, false]),
            (false, false, true, "z", [false, false, false]),
            (true, true, true, "z", [true, true, true]),
            (true, true, true, "zz", [false, false, false]),
        ];
        for (ctrl, meta, shift, text, expected) in cases {
            let modifiers = Modifiers {
                ctrl,
                meta,
                shift,
                ..Default::default()
            };
            for (index, (browser, macos)) in [(true, false), (false, true), (false, false)].into_iter().enumerate() {
                assert_eq!(
                    redo_shortcut_for_target(modifiers, text, browser, macos),
                    expected[index],
                    "ctrl={ctrl} meta={meta} shift={shift} text={text:?} browser={browser} macos={macos}"
                );
            }
            assert_eq!(is_redo_shortcut(modifiers, text), redo_shortcut_for_target(modifiers, text, cfg!(target_arch = "wasm32"), cfg!(target_os = "macos")));
        }
    }
}
