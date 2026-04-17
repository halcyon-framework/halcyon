# Renderer demo backgrounds disappear at rest

**Status:** open

## Symptom

In `renderer_*` example demos, dark backgrounds (painted at z=0) are visible during window resize but disappear when the window is at rest. Test shapes (z=1+) remain visible, blending against the light theme clear_color instead of the intended dark background.

## Reproduction

```bash
cargo run --release --example renderer_alpha_probe
cargo run --release --example renderer_opacity_reference
cargo run --release --example renderer_path_rect_parity
```

1. Run any of the above demos
2. Observe: light theme background with test shapes
3. Begin resizing the window
4. Observe: dark background appears behind test shapes
5. Stop resizing
6. Observe: dark background disappears, test shapes remain

## Confirmed Facts

- Issue exists in all three `renderer_*` demos
- Issue predates SPEC-HAL-159 commits (present in older history)
- Other demos (not `renderer_*`) do not exhibit this behavior
- Dark background rect is painted at z=0 in widget's `paint()` method
- Test shapes are painted at z=1 in the same `paint()` call
- Both should render or neither should render (same paint call)
- During resize: `FrameReason::Forced`, `EngineActivity::Active`
- At rest: `FrameReason::Tick`, `EngineActivity::Idle` after 2 consecutive ticks

## Investigation Notes

- Dirty flag optimization (`recompute_dirty_flags`) is defined but never called, so all nodes remain dirty (LayoutAndPaint) - not the cause
- `should_throttle()` skips frames when idle, but frames that DO render should go through identical pipeline
- Scene clear_color is set correctly from theme (verified via debug logging)
- Scene node count is correct (verified via debug logging)
- No z-index filtering found in batcher or renderer
- Platform: Windows (win32), may be platform-specific

## Suspected Areas

1. Scene batching - z=0 primitives from custom widgets may be batched differently
2. Render pass execution - something different between Active vs Idle frame rendering
3. Surface/present timing - Windows compositor behavior during resize vs rest
4. Frame throttling side effects - some state not properly maintained across throttled frames

## Unique Characteristics of Affected Demos

- Paint explicit dark backgrounds (Color::from_srgb(0.1, 0.1, 0.1, 1.0)) at z=0
- Simple custom widgets doing direct `push_rect`/`push_rounded_rect` calls
- Minimal widget trees (no complex nesting)
- Full-window widgets that paint their own background over clear_color

## Fix Strategy

**NOT IMPLEMENTED**

Root cause not yet identified. Requires deeper investigation into why z=0 primitives from these specific demos don't render at rest while z=1+ primitives do.
