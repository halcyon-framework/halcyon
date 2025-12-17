// RFC-HAL-109 Stage A: Event Routing & Acceptance Tests
//
// These tests validate the Stage A invariants for TextArea:
// - Focus gate (INV-A.1)
// - Policy decision gate (INV-A.2)
// - Navigation routing (INV-A.10-A.16)
// - Consume/bubble rules (INV-A.30-A.34)

use halcyon::core::editing::{ClusterBoundary, Selection, TextCursor};
use halcyon::core::event::{Event, EventPhase, KeyCode, KeyEvent, Modifiers, TextInputEvent};
use halcyon::core::widget::{EventContext, Widget};
use halcyon::widgets::text_area::{TextArea, TextAreaConfig};
use halcyon::widgets::text_widget_test_harness::TextWidgetTestHarness;

// ============================================================================
// Test Helpers
// ============================================================================

/// Create a minimal EventContext for testing.
/// Uses null pointers - only safe for tests that don't access tree/clipboard.
fn test_event_context() -> EventContext<'static> {
    use halcyon::utils::id::TreeWidgetId;
    EventContext::new(
        TreeWidgetId(0), // Dummy ID - not used in these tests
        std::ptr::null_mut(),
        0,
        std::ptr::null_mut(),
    )
}

/// Create boundaries for simple ASCII text (one cluster per char, 10px wide).
fn make_ascii_boundaries(text: &str) -> Vec<ClusterBoundary> {
    let mut boundaries = Vec::new();
    let char_width = 10.0;

    for (byte_idx, ch) in text.char_indices() {
        boundaries.push(ClusterBoundary {
            byte_start: byte_idx,
            byte_end: byte_idx + ch.len_utf8(),
            line_index: 0,
            x_logical: byte_idx as f32 * char_width,
        });
    }

    // Sentinel at end
    boundaries.push(ClusterBoundary {
        byte_start: text.len(),
        byte_end: text.len(),
        line_index: 0,
        x_logical: text.len() as f32 * char_width,
    });

    boundaries
}

/// Create a KeyEvent for a key press.
fn key_down(key_code: KeyCode, modifiers: Modifiers) -> Event {
    Event::Key(KeyEvent {
        key_code,
        is_down: true,
        is_repeat: false,
        modifiers,
        text: None,
    })
}

/// Create a Text input event.
fn text_input(text: &str) -> Event {
    Event::Text(TextInputEvent {
        text: text.to_string(),
        modifiers: Modifiers::default(),
    })
}

/// Policy config: enabled and writable.
fn policy_enabled_writable() -> TextAreaConfig {
    TextAreaConfig {
        placeholder: None,
        is_read_only: false,
        is_enabled: true,
        ..Default::default()
    }
}

/// Policy config: disabled.
fn policy_disabled() -> TextAreaConfig {
    TextAreaConfig {
        placeholder: None,
        is_read_only: false,
        is_enabled: false,
        ..Default::default()
    }
}

/// Policy config: read-only.
fn policy_read_only() -> TextAreaConfig {
    TextAreaConfig {
        placeholder: None,
        is_read_only: true,
        is_enabled: true,
        ..Default::default()
    }
}

// ============================================================================
// T1 — Focus Gate
// ============================================================================

/// INV-A.1: Unfocused widget must not process keyboard/text input.
/// All events must return false (bubble), state unchanged.
#[test]
fn t1_focus_gate_key_left() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(false);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let cursor_before = textarea.text().len(); // cursor starts at end by default
    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Left, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        !result,
        "Unfocused TextArea must return false for KeyCode::Left"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

#[test]
fn t1_focus_gate_backspace() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(false);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Backspace, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        !result,
        "Unfocused TextArea must return false for KeyCode::Backspace"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

#[test]
fn t1_focus_gate_text_input() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(false);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(&mut cx, &text_input("x"), EventPhase::Target);

    assert!(
        !result,
        "Unfocused TextArea must return false for Text input"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

// ============================================================================
// T2 — Policy DenyBubble (disabled)
// ============================================================================

/// INV-A.2: Disabled widget with PolicyDecision::DenyBubble must return false.
#[test]
fn t2_policy_deny_bubble_key_left() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_disabled());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Left, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        !result,
        "Disabled TextArea must return false (DenyBubble) for KeyCode::Left"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

#[test]
fn t2_policy_deny_bubble_backspace() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_disabled());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Backspace, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        !result,
        "Disabled TextArea must return false (DenyBubble) for KeyCode::Backspace"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

// ============================================================================
// T3 — Policy DenyConsume (read-only mutation)
// ============================================================================

/// INV-A.2: Read-only widget with mutation must return true (DenyConsume) but not mutate.
#[test]
fn t3_policy_deny_consume_backspace() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_read_only());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Backspace, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        result,
        "Read-only TextArea must return true (DenyConsume) for Backspace"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

#[test]
fn t3_policy_deny_consume_delete() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_read_only());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Delete, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        result,
        "Read-only TextArea must return true (DenyConsume) for Delete"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

#[test]
fn t3_policy_deny_consume_enter() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_read_only());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Enter, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        result,
        "Read-only TextArea must return true (DenyConsume) for Enter"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

#[test]
fn t3_policy_deny_consume_text_input() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_read_only());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(&mut cx, &text_input("x"), EventPhase::Target);

    assert!(
        result,
        "Read-only TextArea must return true (DenyConsume) for Text input"
    );
    assert_eq!(textarea.text(), "abc", "Document must be unchanged");
}

// ============================================================================
// T4 — Policy Allow (navigation)
// ============================================================================

/// INV-A.10, INV-A.30: Navigation keys on focused+enabled widget must return true.
#[test]
fn t4_policy_allow_navigation_left() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Left, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        result,
        "Focused+enabled TextArea must return true for KeyCode::Left"
    );
    assert_eq!(
        textarea.text(),
        "abc",
        "Document must be unchanged for navigation"
    );
}

#[test]
fn t4_policy_allow_navigation_right() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Right, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        result,
        "Focused+enabled TextArea must return true for KeyCode::Right"
    );
    assert_eq!(
        textarea.text(),
        "abc",
        "Document must be unchanged for navigation"
    );
}

#[test]
fn t4_policy_allow_navigation_home() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Home, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        result,
        "Focused+enabled TextArea must return true for KeyCode::Home"
    );
    assert_eq!(
        textarea.text(),
        "abc",
        "Document must be unchanged for navigation"
    );
}

#[test]
fn t4_policy_allow_navigation_end() {
    let mut textarea = TextArea::new().with_text("abc");
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries("abc"));

    let mut cx = test_event_context();

    let result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::End, Modifiers::default()),
        EventPhase::Target,
    );

    assert!(
        result,
        "Focused+enabled TextArea must return true for KeyCode::End"
    );
    assert_eq!(
        textarea.text(),
        "abc",
        "Document must be unchanged for navigation"
    );
}

// ============================================================================
// T5 — Word Navigation (expected FAIL - missing routing)
// ============================================================================

/// INV-A.12: Word navigation with word-mod must move cursor to word boundary.
///
/// EXPECTED TO FAIL: Word navigation routing is missing from TextArea.
/// This test documents the expected behavior and will pass once routing is implemented.
///
/// Text: "abc def ghi" (byte positions, ASCII):
/// - a=0, b=1, c=2, space=3
/// - d=4, e=5, f=6, space=7
/// - g=8, h=9, i=10
/// - end=11
///
/// Test: From position 11, word-nav-left should move to 8, then to 4.
/// This proves word navigation, not char navigation (which would move 11→10→9...).
#[test]
fn t5_word_navigation_alt_left() {
    let text = "abc def ghi";
    let mut textarea = TextArea::new().with_text(text);
    textarea.set_focused_for_test(true);
    textarea.set_config_for_test(policy_enabled_writable());
    textarea.set_boundaries_for_test(make_ascii_boundaries(text));

    let mut cx = test_event_context();

    // Position cursor at end using End key
    let end_result = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::End, Modifiers::default()),
        EventPhase::Target,
    );
    assert!(end_result, "End key should be consumed");
    assert_eq!(
        textarea.cursor_byte_pos_for_test(),
        11,
        "Cursor should be at end (11)"
    );

    // Word-mod: Alt on macOS, Ctrl on others
    #[cfg(target_os = "macos")]
    let word_mod = Modifiers {
        alt: true,
        ..Default::default()
    };
    #[cfg(not(target_os = "macos"))]
    let word_mod = Modifiers {
        ctrl: true,
        ..Default::default()
    };

    // First word-nav-left: 11 → 8 (start of "ghi")
    let result1 = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Left, word_mod),
        EventPhase::Target,
    );
    assert!(
        result1,
        "Word navigation (word-mod + Left) must return true"
    );
    assert_eq!(
        textarea.cursor_byte_pos_for_test(),
        8,
        "First word-nav-left: cursor should move from 11 to 8 (start of 'ghi')"
    );

    // Second word-nav-left: 8 → 4 (start of "def")
    let result2 = textarea.handle_event(
        &mut cx,
        &key_down(KeyCode::Left, word_mod),
        EventPhase::Target,
    );
    assert!(
        result2,
        "Word navigation (word-mod + Left) must return true"
    );
    assert_eq!(
        textarea.cursor_byte_pos_for_test(),
        4,
        "Second word-nav-left: cursor should move from 8 to 4 (start of 'def')"
    );
}
