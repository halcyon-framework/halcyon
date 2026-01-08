# RFC-R-022 — RoundedRect Silhouette Strategy

**Status:** Decision
**Date:** 2026-01-08
**Supersedes:** None
**Related:** RFC-R-020, RFC-R-021, RFC-HAL-093

## Decision

**Option A — Clip/Mask Based** is selected.

## Options Considered

### Option A — Clip/Mask Based (SELECTED)

RoundedRect generates a **clip region** that defines its silhouette. The rect fill pipeline remains unchanged as a dumb quad renderer. The clip is applied once, and all fill layers (base, hover, pressed) inherit the same silhouette.

**Implementation approach:**
1. When rendering a RoundedRect, automatically wrap in a rounded clip matching bounds+radius
2. Render the fill as a plain rect within that clip
3. Subsequent overlays in the same widget inherit the clip
4. Silhouette is owned by clip system, not rect pipeline

**Pros:**
- Rect pipeline stays pure (no shape semantics)
- Uses existing RFC-R-020 rounded clip infrastructure
- Silhouette is invariant across visual states
- Aligns with RFC-HAL-093 clip semantics
- No path pipeline changes needed

**Cons:**
- Requires clip stack management per-primitive
- May add clip push/pop overhead
- Widgets may need paint pattern changes

### Option B — Path Primitive with Per-Batch Scissor (REJECTED)

Route RoundedRect through path pipeline, triangulating the rounded shape. Would require path pipeline to implement identical per-batch GPU scissor semantics.

**Rejection reason:**
- Blocked by RFC-R-021 until path pipeline has per-batch scissor
- Would require significant path pipeline refactoring
- Higher complexity for equivalent result
- Risk of reintroducing clip bleed bug if scissor semantics differ

## Architectural Alignment

Option A aligns with existing RFCs:

- **RFC-R-020:** Rounded clip infrastructure already exists and is proven
- **RFC-R-021:** Rect pipeline remains a dumb fill renderer (no shape semantics)
- **RFC-HAL-093:** Clip ownership model is preserved

## Implementation Notes

The key insight: silhouette must be resolved **before** fill layers are drawn.

Current widget pattern:
```rust
// BAD: Shape embedded in fill
scene.push_rounded_rect(rect, bg_color, radius, 0);
scene.push_rounded_rect(rect, hover_overlay, radius, 1);
```

Target widget pattern:
```rust
// GOOD: Shape defined once, fills inherit
scene.push_clip(RoundedClip { rect, radius });
scene.push_rect(rect, bg_color, 0);      // Plain rect, clipped to silhouette
scene.push_rect(rect, hover_overlay, 1); // Plain rect, same silhouette
scene.pop_clip();
```

Or implemented transparently via scene graph transformation.

## Next Steps (Phase 3+)

1. Add self-clipping variant to scene graph (e.g., `push_clipped_rect`)
2. Or: Transform RoundedRect to clip+rect in batcher
3. Update widget paint patterns if needed
4. Verify silhouette invariance across hover/pressed states
