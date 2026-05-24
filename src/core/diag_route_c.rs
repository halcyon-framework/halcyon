// TASK-INVESTIGATE-ROUTE-C: per-frame, per-widget-type layout() call accounting.
//
// DIAG-ROUTE-C: temporary investigation instrumentation. Counts widget.layout()
// invocations per widget type within a single frame, keyed by
// Widget::debug_type_name() — the only concrete-type signal available for a
// `dyn Widget` at the dispatch site (std::any::type_name on a trait object
// yields "dyn Widget", not the concrete type, so debug_type_name() is used as
// the runtime type key). Reset at frame start (build_scene), dumped at frame
// end. Gated by HAL_PROFILE_ROUTE_C; zero cost when the env var is unset.
//
// Remove this entire module together with the rest of the DIAG-ROUTE-C
// additions once the investigation report lands.

use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    // DIAG-ROUTE-C: per-frame layout()-call counts, keyed by widget type name.
    static LAYOUT_CALLS: RefCell<HashMap<&'static str, u32>> = RefCell::new(HashMap::new());
}

// DIAG-ROUTE-C: cached env gate, mirrors resize_profiler::is_enabled().
pub fn is_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("HAL_PROFILE_ROUTE_C").is_some())
}

// DIAG-ROUTE-C: record one layout() invocation for `type_name`.
pub fn record(type_name: &'static str) {
    if is_enabled() {
        LAYOUT_CALLS.with(|m| {
            *m.borrow_mut().entry(type_name).or_insert(0) += 1;
        });
    }
}

// DIAG-ROUTE-C: clear per-frame counts at frame start.
pub fn reset_frame() {
    if is_enabled() {
        LAYOUT_CALLS.with(|m| m.borrow_mut().clear());
    }
}

// DIAG-ROUTE-C: emit the top 10 widget types by layout()-call count for the
// frame, in descending order, as a single line.
pub fn dump_frame() {
    if is_enabled() {
        LAYOUT_CALLS.with(|m| {
            let map = m.borrow();
            if map.is_empty() {
                return;
            }
            let mut entries: Vec<(&'static str, u32)> = map.iter().map(|(k, v)| (*k, *v)).collect();
            entries.sort_by(|a, b| b.1.cmp(&a.1));
            let total: u32 = entries.iter().map(|(_, v)| *v).sum();
            let top: Vec<String> = entries
                .iter()
                .take(10)
                .map(|(k, v)| format!("{}={}", k, v))
                .collect();
            eprintln!(
                "[ROUTE_C] layout_calls total={} distinct_types={} | {}",
                total,
                entries.len(),
                top.join(" ")
            );
        });
    }
}
