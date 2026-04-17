// SPEC-HAL-107-V
// Any failing test indicates a violation of SPEC-HAL-107.
// Demo behavior is non-authoritative.

#[test]
fn newline_splits_logical_lines() {
    // TODO: insert '\n', assert line count +1
}

#[test]
fn empty_lines_are_valid() {
    // TODO: insert consecutive '\n', assert empty lines exist
}

#[test]
fn first_line_starts_at_zero() {
    // TODO: assert first line start == 0
}

#[test]
fn last_line_may_or_may_not_end_with_newline() {
    // TODO: test both cases
}

#[test]
fn cursor_allowed_on_newline_boundary() {
    // TODO: place cursor on '\n', assert valid
}
