/// SPEC-PM-004 Grep Guard: Ensures `add_rounded_rect` and `add_rounded_border`
/// never call `apply_scroll_to_rect` or `current_scroll()` in their path branches.
/// Scroll must be applied exactly once by `add_path`.

const BATCHER_SRC: &str = include_str!("../src/renderer/batcher.rs");

/// Extract the body text between a function start marker and the next `pub fn` or end of file.
fn extract_fn_body(source: &str, fn_name: &str) -> String {
    let marker = format!("fn {fn_name}");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("Could not find `{marker}` in batcher.rs"));
    let rest = &source[start..];
    let body_end = rest[1..]
        .find("\n    pub fn")
        .map(|i| i + 1)
        .unwrap_or(rest.len());
    rest[..body_end].to_string()
}

#[test]
fn test_pm004_grep_guard_rounded_rect_no_scroll_calls() {
    let body = extract_fn_body(BATCHER_SRC, "add_rounded_rect");

    // Isolate the path branch (before else) — this is the PM-004 contract surface.
    // The else branch (flat rect fallback) legitimately uses apply_scroll_to_rect via add_rect.
    let else_pos = body
        .find("} else {")
        .expect("add_rounded_rect must have an else branch");
    let path_branch = &body[..else_pos];

    // Path branch must not call apply_scroll_to_rect — no exceptions.
    assert!(
        !path_branch.contains("apply_scroll_to_rect("),
        "PM-004 grep guard: add_rounded_rect path branch must not call apply_scroll_to_rect.\n\
         Scroll is applied by add_path for all path draws."
    );

    // Path branch must not call current_scroll().
    assert!(
        !path_branch.contains("current_scroll()"),
        "PM-004 grep guard: add_rounded_rect path branch must not call current_scroll()"
    );
}

#[test]
fn test_pm004_grep_guard_rounded_border_no_scroll_calls() {
    let body = extract_fn_body(BATCHER_SRC, "add_rounded_border");
    assert!(
        !body.contains("apply_scroll_to_rect("),
        "PM-004 grep guard: add_rounded_border must not call apply_scroll_to_rect.\n\
         Scroll is applied by add_path for all path draws."
    );
    assert!(
        !body.contains("current_scroll()"),
        "PM-004 grep guard: add_rounded_border must not call current_scroll()"
    );
}
