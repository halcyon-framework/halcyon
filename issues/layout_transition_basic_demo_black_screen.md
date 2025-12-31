# layout_transition_basic_demo goes black

**Status:** open

## Symptom

Demo renders black after first frame. Nothing visible on screen after initial paint.

## Reproduction

```bash
cargo run --release --example layout_transition_basic_demo
```

## Confirmed Facts

- Layout runs (verified via debug logging)
- Paint runs (verified via debug logging)
- Widget tree becomes empty after frame 2
- Frame 1: `children=[NodeId(1)]` (correct)
- Frame 2: `children=[]` (empty)

## Confirmed Root Cause

The `rebuild_active_view()` function consumes `entry.needs_rebuild` and `screen.take_rebuild_flag()` across different frames, causing a spurious second rebuild.

Sequence:

1. Frame 1: `entry.needs_rebuild = true` triggers rebuild
2. Screen `build()` runs with `first_build = true`, mounts widgets
3. `entry.needs_rebuild` set to `false` after rebuild
4. Frame 2: `entry.needs_rebuild = false`, so checks `screen.take_rebuild_flag()`
5. Default `take_rebuild_flag()` returns `true` (never consumed on frame 1)
6. Spurious rebuild triggered
7. Screen `build()` runs with `first_build = false`, early-returns
8. Old widget removed, nothing mounted
9. Tree now empty, black screen

## Exact Location

`src/core/app.rs` - `rebuild_active_view()` function (lines ~2960-2970)

```rust
let mut needs = entry.needs_rebuild;
if !needs {
    needs = entry.screen.take_rebuild_flag();  // Only called if entry.needs_rebuild is false
}
```

The screen's rebuild flag is not consumed on the first rebuild cycle.

## Fix Strategy

**NOT IMPLEMENTED**

Must consume screen rebuild flag on first rebuild cycle to prevent spurious second rebuild.
