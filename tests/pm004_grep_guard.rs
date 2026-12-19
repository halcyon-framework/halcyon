/// SPEC-PM-004 Grep Guard: Ensures `add_rounded_rect` and `add_rounded_border`
/// keep one scroll owner for their active rendering pipeline.
///
/// SPEC-R-022 routes rounded geometry through `PrimitiveData::SdfRect`, not the
/// path pipeline. The SDF branch emits scroll-adjusted params exactly once.

const BATCHER_SRC: &str = include_str!("../src/renderer/batcher.rs");

/// Extract only this function, including its nested blocks but no later helper.
fn extract_fn_body(source: &str, fn_name: &str) -> String {
    let marker = format!("fn {fn_name}(");
    let start = source.find(&marker).unwrap_or_else(|| panic!("Could not find `{marker}` in batcher.rs"));
    let rest = &source[start..];
    let open = rest.find('{').expect("function body");
    let mut depth = 0;
    for (offset, byte) in rest.bytes().enumerate().skip(open) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return rest[..=offset].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("Unclosed `{marker}` body")
}

fn count_occurrences(haystack: &str, needle: &str) -> usize {
    haystack.match_indices(needle).count()
}

fn assert_shared_sdf_scroll_owner(producer: &str, forwarding: &str) {
    let body = extract_fn_body(BATCHER_SRC, producer);
    let helper = extract_fn_body(BATCHER_SRC, "add_sdf_rect");
    assert_eq!(count_occurrences(&body, forwarding), 1, "{producer}: actual scalar-to-SDF-helper forwarding required");
    assert_eq!(count_occurrences(&body, "apply_scroll_to_rect("), 0, "{producer}: helper owns the only SDF scroll transform");
    assert!(!body.contains("PrimitiveData::SdfRect"), "{producer}: no duplicate SDF emitter");
    assert_eq!(count_occurrences(&helper, "PrimitiveData::SdfRect"), 1, "helper directly emits one ordinary SDF occurrence");
    assert_eq!(count_occurrences(&helper, "apply_scroll_to_rect("), 1, "PM-004: shared SDF owner applies scroll exactly once");
    for (owner, source) in [(producer, &body), ("add_sdf_rect", &helper)] {
        assert!(!source.contains("add_path("), "{owner}: no SDF-to-Path detour");
        assert!(!source.contains("Path::rounded_rect"), "{owner}: no CPU rounded geometry tessellation");
        assert!(!source.contains("current_scroll()"), "{owner}: no second scroll route");
    }
}

#[test]
fn test_pm004_grep_guard_rounded_rect_sdf_scroll_owner() {
    assert_shared_sdf_scroll_owner("add_rounded_rect", "self.add_sdf_rect(rect, color, Color::TRANSPARENT, 0.0, [radius; 4], z_index);");
}

#[test]
fn test_pm004_grep_guard_rounded_border_sdf_scroll_owner() {
    assert_shared_sdf_scroll_owner("add_rounded_border", "self.add_sdf_rect(rect, fill_color, border_color, border_width, [radius; 4], z_index);");
}
