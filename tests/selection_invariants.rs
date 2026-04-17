// SPEC-HAL-107-V
// Any failing test indicates a violation of SPEC-HAL-107.
// Demo behavior is non-authoritative.

#[test]
fn collapsed_selection_anchor_equals_head() {
    // TODO: assert anchor == head
}

#[test]
fn selection_order_is_irrelevant() {
    // TODO: assert min/max logic
}

#[test]
fn extending_selection_moves_head_only() {
    // TODO: assert anchor unchanged
}

#[test]
fn collapsing_selection_sets_anchor_and_head() {
    // TODO: assert both equal cursor
}

#[test]
fn selection_never_exits_document_bounds() {
    // TODO: assert bounds
}
