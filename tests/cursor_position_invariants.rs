// RFC-HAL-107-V
// Any failing test indicates a violation of RFC-HAL-107.
// Demo behavior is non-authoritative.

#[test]
fn cursor_is_byte_index() {
    // TODO: assert cursor.pos is byte index
}

#[test]
fn cursor_is_always_within_bounds() {
    // TODO: assert 0 <= cursor <= text.len()
}

#[test]
fn cursor_never_splits_utf8_codepoint() {
    // TODO: assert cursor only at UTF-8 boundaries
}

#[test]
fn cursor_independent_of_layout_state() {
    // TODO: rebuild layout, assert cursor unchanged
}

#[test]
fn cursor_moves_only_on_explicit_command() {
    // TODO: perform no-op, assert cursor unchanged
}
