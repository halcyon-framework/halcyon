// RFC-HAL-107-V
// Any failing test indicates a violation of RFC-HAL-107.
// Demo behavior is non-authoritative.

#[test]
fn move_left_goes_to_previous_boundary() {
    // TODO: assert exact boundary movement
}

#[test]
fn move_right_goes_to_next_boundary() {
    // TODO: assert exact boundary movement
}

#[test]
fn horizontal_movement_never_skips_characters() {
    // TODO: step through boundaries
}

#[test]
fn move_right_at_eol_lands_on_newline() {
    // TODO: assert landing on newline boundary
}

#[test]
fn horizontal_movement_clears_vertical_intent() {
    // TODO: assert preferred column reset
}
