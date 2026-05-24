# INVESTIGATION-ROUTE-C: Where the per-frame budget goes during SplitPane drag

**Status: PARTIAL — evidence-grounded, with measured gaps explicitly marked.**

This report is built from two real evidence sources:

1. **On-disk trace logs from this session's drag verification runs** — `trace-filtered.log`
   (459 KB), `trace-full.log`, `trace.log` (9.9 MB), captured 2026-05-24 ~09:54 while
   dragging the showcase Layout-tab separators. State confirmed by the logs themselves:
   **0 `[LC-LEFTOVER]` / 0 `[LN-LEFTOVER]` and 0 `h 0.0..0.0`** → the SPEC-HAL-026 §8
   canonical-descent fixes and the PM-005/PM-005B zero-cascade fixes were active.
2. **Static analysis of the layout code at current HEAD**, cited by `file:line`.

**What is NOT in this report, and why:** §1–§4 require microsecond timing from the
`resize_profiler` (`[HAL_PROFILE_RESIZE]` / `[HAL_PROFILE_RESIZE_PERFRAME]`). **All three
on-disk logs were captured with `HAL_PROFILE_RESIZE` unset** (`grep -c '\[HAL_PROFILE_RESIZE\]'
trace*.log` → 0, 0, 0). No µs data exists yet. Those numbers come only from running
`./diag-route-c-capture.sh` (the instrumentation built in EDIT 1–4 of this task). They are
left as PENDING rather than fabricated — per the project verification law, an unmeasured µs
figure must not be invented.

Every numeric claim below cites the exact `grep` over the named log that produced it.

---

## §1. Baseline frame cost (idle, no drag)

**Q: What does an idle frame cost (build_scene / layout / paint / post_layout / draw_plan /
compile / render / submit, in µs)?**

**PENDING CAPTURE.** No µs timing in any on-disk log (`HAL_PROFILE_RESIZE` unset). Obtain via
`./diag-route-c-capture.sh`, step (1)/(3) idle windows; read `[HAL_PROFILE_RESIZE_PERFRAME]`
lines emitted while idle. The instrumentation now records `build_scene`, `layout`, `paint`,
`post_layout`, `draw_plan`, `compile`, `render`, `submit` per frame.

**Structural note (not a measurement):** §6 shows the tree is **fully re-laid-out every frame
even when idle** (see §8 candidate 1), so the idle frame is *not* free — idle layout cost ≈
slow-drag layout cost. The capture will quantify this.

---

## §2. Frame cost during slow drag

**Q: What does a single SP drag tick cost (µs averages + max)?**

**PENDING CAPTURE.** Same reason as §1. Obtain from `[HAL_PROFILE_RESIZE_PERFRAME]` lines
during capture steps (4)/(6) (slow drags). Cross-reference each drag frame with its
`[SP-DRAG] move …` line (125 such moves exist in the reference log — see §5).

---

## §3. Frame cost during rapid drag

**Q: Does cost change under rapid drag (coalescing)?**

**PENDING CAPTURE.** Obtain from capture step (10) (rapid back-and-forth). Compare per-frame
`[SP-DRAG]` move count vs frame count to measure input coalescing.

---

## §4. Budget overrun frequency

**Q: How often does a drag-tick frame exceed 11.1 ms (90 fps)? Worst frame breakdown?**

**PENDING CAPTURE.** Requires per-frame µs totals (§2). Method once captured:
`awk` the `build_scene`+`draw_plan`+`compile`+`render`+`submit` sum per
`[HAL_PROFILE_RESIZE_PERFRAME]` line, count lines > 11100 µs, report the max line verbatim.

---

## §5. Layout-call accounting per drag session

**Q: How many `widget.layout()` calls, and which widget types dominate?**

**MEASURED (reference log = `trace-filtered.log`):**

| Metric | Value | Source |
|---|---|---|
| `[SP-LAYOUT]` (SplitPane.layout entered) | **4930** | `grep -cE '\[SP-LAYOUT\]' trace-filtered.log` |
| … in measure mode (`h 0.0..inf`) | **870** | `grep -c 'SP-LAYOUT\] entered:.*h 0.0\.\.inf'` |
| … bounded (`h 0.0..<finite>`) | **4060** | `4930 − 870` |
| `[SP-DRAG] move` events | **125** | `grep -cE '\[SP-DRAG\]' trace-filtered.log` |

**Finding:** SplitPane.layout ran **4930×** across a session containing only **125** drag
moves. The ratio (~39 SP-layouts per drag move) is not explained by drag input — it is
explained by §8 candidate 1: the tree is re-laid-out **every frame** (idle frames included),
and each full pass lays out all SplitPanes. The 870:4060 measure:bounded split is the
fingerprint of Flex's two-pass layout (§8 candidate 2): one unbounded measure
(`h 0.0..inf`) followed by bounded relayouts.

**PENDING CAPTURE — per-widget-type top-10:** the `[ROUTE_C]` per-frame, per-widget-type
counter (EDIT 3) was not active when these logs were taken (`grep -c '\[ROUTE_C\]'` → 0).
Run `./diag-route-c-capture.sh` to get the descending top-10 `layout()` callers per frame.
**Caveat (see §9):** that counter keys on `Widget::debug_type_name()`; widget types that do
not override it report as `"Widget"`.

---

## §6. Invalidation pattern

**Q: How many `mark_layout_dirty` walks per drag tick? Any invalidation during layout?**

**MEASURED (`trace-filtered.log`):**

| Metric | Value | Source |
|---|---|---|
| Total `[INV-WALK]` lines | **954** | `grep -cE '\[INV-WALK\]' trace-filtered.log` |
| Non-root walk starts (real invalidations) | **127** | `grep 'INV-WALK\] start node=NodeId(' \| grep -vc 'NodeId(0)'` |
| Walk-up parent steps | **699** | `grep -cE 'INV-WALK\]   parent='` |
| Root `NodeId(0)` walk starts | **2** | `grep -cE 'INV-WALK\] start node=NodeId\(0\)'` |
| Top invalidation origin `NodeId(40)` | **75×** | `grep -oE 'start node=NodeId\(40\)' \| wc -l` |
| Next origin `NodeId(32)` | **52×** | same pattern |

**Finding:** ~127 real invalidation walks for 125 drag moves → **~1 `invalidate_layout()` per
drag move**, as expected (`split_pane.rs:242/249/255/285`). Each walk climbs **~5.5 parents**
on average (699/127) to reach root — the SplitPane→…→root chain
(`NodeId(40)→32→14→18→…`, seen verbatim in the log). Invalidation origin is dominated by two
nodes on the SplitPane/PropertyEditor chain (`NodeId(40)` 75×, `NodeId(32)` 52×).

Only **2** walks start at root `NodeId(0)` — confirming commit `654ae9b4` (this session): the
Phase-3 safety net now sets `root.dirty_layout` **directly** (`app.rs:2040`), bypassing
`mark_layout_dirty`, so it no longer floods `[INV-WALK]`. **This is why the safety net's cost
is invisible in §6 yet dominant in §5/§8** — it dirties root without walking.

**`invalidation_during_layout`:** not recorded in these logs (needs `HAL_PROFILE_RESIZE`).
Expected 0 in a healthy system; the capture will confirm.

---

## §7. Comparison: drag-tick vs TreeView-click reflow

**Q: Is SP-drag work proportional to its visible effect vs a TreeView click?**

**PARTIAL.** Invalidation *origin* differs structurally: SP drag invalidations originate at
the SplitPane node and walk to root (§6); a TreeView disclosure click originates at the tree
node. But a clean **per-frame cost** contrast (drag tick vs the single click frame) needs the
per-frame µs capture — the reference log has no frame delimiters or µs to isolate the click
frame. `trace.log` contains only 3 tree-related lines, insufficient to isolate.

**PENDING CAPTURE:** capture step (8) is the dedicated TreeView-click control; contrast its
`[HAL_PROFILE_RESIZE_PERFRAME]` line against a slow-drag tick's.

---

## §8. Identified redundancy candidates (prioritized)

Ranked by structural impact from the measured evidence. **µs estimates are PENDING the capture**
(§1–§4); ranking is by call-count evidence and code structure, which is sufficient to order them.

### 1. Phase-3 safety net forces a full-tree relayout EVERY frame — *highest impact*
- **What:** `app.rs` `layout_tree` unconditionally sets `root_node.dirty_layout = true` every
  frame (`src/core/app.rs:2040`). Because the layout pass honors the dirty flag from root down,
  this defeats dirty-skip entirely: the whole tree is laid out every frame whether or not
  anything changed.
- **Evidence:** §5 — 4930 SP-LAYOUT for 125 drag moves; SplitPanes are re-laid-out on idle
  frames too. The "~39 layouts per drag move" ratio is the safety net relaying the full tree
  every frame, not drag-proportional work.
- **Owner:** layout engine (SPEC-HAL-026 Phase-3 safety net).
- **µs impact:** PENDING — equals (idle `layout` µs from §1) × (frames), since idle and drag
  layout cost are nearly identical under this candidate. This is the single biggest lever.
- **Note:** the safety net exists to mask incomplete SPEC-HAL-026 §8 compliance. With the §8
  canonical-descent fixes now landed (0 LEFTOVER in the reference log), the safety net's
  original justification may be reducible — but that is a *fix decision*, out of scope here.

### 2. Flex two-pass layout re-lays out every child — *second*
- **What:** `Flex::layout_no_wrap` measures each child unbounded
  (`cx.layout_child`, `src/widgets/flex.rs:237`) then **relayouts every child** with tight
  constraints in pass 2 (`cx.relayout_child_with_constraints`, `src/widgets/flex.rs:483`).
  Every Flex child is laid out at least twice per Flex layout.
- **Evidence:** §5 — the 870 measure-mode (`h 0.0..inf`) vs 4060 bounded SP-LAYOUT split is
  exactly this measure-then-relayout pattern propagating through nested SplitPanes/Flex.
- **Owner:** `Flex` widget. Note PM-005B (`flex.rs:478`) already suppresses pass-2 in unbounded
  measurement mode; the remaining pass-2 cost is in the bounded (real) layout.
- **µs impact:** PENDING — proportional to (Flex child count) × (per-child layout µs); the
  per-widget `[ROUTE_C]` capture will identify which child types dominate the doubling.

### 3. Deep invalidation walk-ups on every drag move — *minor*
- **What:** each `[SP-DRAG]` move calls `invalidate_layout()`
  (`src/widgets/split_pane.rs:242`), which walks ~5.5 parents to root (§6).
- **Evidence:** §6 — 699 parent steps over 127 walks.
- **Owner:** `mark_layout_dirty` walk + SplitPane drag handler.
- **µs impact:** PENDING but expected small (pointer-chase up ~6 nodes, 127×/session). Likely
  negligible vs candidates 1–2; listed for completeness. *Largely moot* while candidate 1 is
  active (the safety net dirties root regardless, so the walk-up's reachability is redundant).

---

## §9. Open questions (need additional capture/instrumentation)

1. **The entire µs budget (§1–§4).** No `HAL_PROFILE_RESIZE` data on disk. Run
   `./diag-route-c-capture.sh`; the per-frame line now reports build_scene/layout/paint/
   post_layout/draw_plan/compile/render/submit µs.
2. **Per-widget-type `layout()` top-10 (§5).** The `[ROUTE_C]` counter (EDIT 3) was not active
   in the on-disk logs. The capture provides it.
3. **`debug_type_name` vs concrete type.** The `[ROUTE_C]` counter keys on
   `Widget::debug_type_name()` — the only concrete-type signal for a `dyn Widget` at the
   dispatch site (`std::any::type_name` on a trait object yields `"dyn Widget"`). Widget types
   that don't override `debug_type_name` aggregate under `"Widget"`. Confirming which concrete
   types those are would require a `type_id`→name registry (a Widget-trait change, out of scope).
4. **`invalidation_during_layout` (§6).** Needs `HAL_PROFILE_RESIZE`; expected 0.
5. **Quantifying candidate 1's removability.** Whether the safety net can be removed now that
   §8 canonical descent has landed needs a capture *with the safety net disabled* — a fix
   experiment, explicitly out of scope for this investigation.
6. **Provenance of the reference log.** `trace-filtered.log` reflects a post-PM-005B session
   state (0 LEFTOVER, 0 `h 0.0..0.0`), but the exact commit is not stamped in the log. The
   fresh capture pins it to current HEAD.
