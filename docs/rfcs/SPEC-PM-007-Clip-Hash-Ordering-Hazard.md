# SPEC-PM-007: **Clip-Hash Ordering Hazard — Z-Index Discipline**

### *Preventing Draw Order Instability Across Clip Boundaries*

**Author:** Daedalus
**Status:** Post-Mortem + Permanent Rule
**Severity:** P0 — Caused 2+ months of visible flicker in ListView
**Applies to:** All widgets that paint at the same z_index across different clip states

---

# 1. Problem

Halcyon's batcher sorts primitives by `DrawBatchKey`:

```
(z_layer, clip_hash, pipeline, texture_id, shape_type_id)
```

When two primitives share the same `z_layer` but exist in
**different clip states** (e.g., one inside a clip region,
one outside it), they land in different batches. The relative
order of these batches is determined by `clip_hash` — a u64
hash of the clip rect coordinates.

**The hazard:** clip rects change during window resize. The
hash changes every frame. The comparison between two
different hashes can flip on every tick, causing the two
batches to alternate draw order. If one batch contains a
background and the other contains a separator or border
painted on top of it, the background alternates between
rendering before (separator visible) and after (separator
covered). The visual result is a separator that flickers
in and out of existence every frame during resize.

This is not a theoretical concern. It caused the ListView
column separator flicker bug that persisted for 2+ months.

---

# 2. Root Cause Analysis

**Widget:** ListView header + body

**Structure:**
```
Header clip: [header_rect]
  ├── Header background (z=0)
  ├── Scrollable clip: [header_rect, scrollable_rect]
  │     ├── Cell text (clipped)
  │     └── Column separators (z=0)  ← DIFFERENT clip state
  └── Pinned cells (z=0)
Header bottom border (z=0)  ← OUTSIDE header clip
```

**Failure:** Background batch (clip_hash_A) and separator
batch (clip_hash_B) both at z_layer=0. During resize,
clip_hash_A < clip_hash_B on frame N (separators paint
after background → visible), clip_hash_A > clip_hash_B on
frame N+1 (background paints after separators → covered).

**Why width doesn't matter:** Even at 3px width, if the
background renders AFTER the separator, it covers it
completely. This is a draw order bug, not a subpixel bug.

---

# 3. The Rule (Permanent)

**INV-PAINT-Z-ACROSS-CLIPS:** Any primitive that MUST
render on top of another primitive MUST use a strictly
higher `z_layer` value, regardless of whether they share
the same clip state.

Relying on clip_hash ordering for visual layering is
**forbidden**. Clip hash determines batch grouping for
GPU efficiency — it has NO semantic meaning for draw
order and MUST NOT be relied upon for visual correctness.

### Z-Index Allocation Convention

| z_index | Purpose |
|---------|---------|
| 0 | Backgrounds, fills, tints |
| 1 | Borders, separators, dividers |
| 2+ | LAYER_CONTENT and above — widget content |
| LAYER_FOCUS | Focus rings |
| LAYER_SCROLLBAR | Scrollbar affordances |
| LAYER_OVERLAY | System overlays |

Widgets that paint backgrounds AND borders/separators in
the same paint method MUST use different z_index values
even if the primitives are in the same clip context. This
prevents the bug from reappearing if clip structure changes
during refactoring.

### Specific Affected Patterns

1. **Column separators painted inside nested clips with
   backgrounds outside:** separators MUST be z=1+, backgrounds
   z=0.

2. **Horizontal borders (header bottom, footer top) painted
   outside clip regions with backgrounds inside:** borders
   MUST be z=1+, backgrounds z=0.

3. **Any widget that opens/closes clips between painting
   background and foreground elements:** foreground z MUST
   be strictly greater than background z.

---

# 4. Invariants

**INV-PM-007-1:** Primitives that must visually layer on
top of other primitives MUST use a strictly higher z_index.
Same z_index across different clip states is a draw order
hazard.

**INV-PM-007-2:** clip_hash in DrawBatchKey is for GPU
batch grouping only. It MUST NOT be relied upon for visual
ordering semantics.

**INV-PM-007-3:** Backgrounds/fills use z_index 0. Borders/
separators/dividers use z_index >= 1. Content uses
LAYER_CONTENT (2) or higher. This allocation is mandatory
for all new widgets.

---

# 5. Forbidden Behaviors

**FORBID-PM-007-1:** Painting a background and a separator
at the same z_index when they are in different clip states.

**FORBID-PM-007-2:** Assuming that insertion order guarantees
draw order across clip boundaries. Insertion order only
guarantees order within the same batch (same DrawBatchKey).

**FORBID-PM-007-3:** Using z_index 0 for separators, borders,
or any element that must render on top of a background.

---

# 6. Affected Widgets (Audit Required)

| Widget | File | Status |
|--------|------|--------|
| ListView body separators | list_view/body.rs | FIX: z 0→1 |
| ListView header separators | list_view/list_view.rs | FIX: z 0→1 |
| ListView header bottom border | list_view/list_view.rs:1509 | FIX: z 0→1 |
| ListView footer separators | list_view/footer.rs | FIX: z 0→1 |
| ListView footer top border | list_view/footer.rs:248 | FIX: z 0→1 |
| TreeView header separators | tree_view/tree_view.rs | FIX: z LAYER_CONTENT→LAYER_CONTENT+1 |
| TreeView header bottom border | tree_view/tree_view.rs:874 | FIX: z LAYER_CONTENT→LAYER_CONTENT+1 |
| DisclosureToggle | tree_view/disclosure_toggle.rs | INVESTIGATE: child widget, may not be affected |
| OrderBook separators | order_book/ | AUDIT |
| Any widget with nested clips | all | AUDIT per rule |

---

# 7. Detection

New widgets should be audited during SPEC review for this
pattern. The check is: "Does this widget paint primitives
at the same z_index in different clip states?" If yes, the
lower-layer primitives must use a lower z_index.

A compile-time or runtime check is not feasible (clip state
is dynamic). This is a design-time discipline enforced by
review and by this SPEC.

---

# 8. Consistency Matrix (SPEC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode | N/A (renderer concern) |
| B — Phase Separation | Preserved. Paint-phase only. |
| C — ID-based Identity | N/A |
| D — Pure Data | Preserved. z_index is declarative. |
| E — GPU-First | **Strengthened.** Eliminates a GPU ordering hazard. |
| F — Sovereignty | N/A |
