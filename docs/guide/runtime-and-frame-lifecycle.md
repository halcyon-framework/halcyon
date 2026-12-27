---
doc-id: halcyon-guide-runtime
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-001
  - SPEC-HAL-002
  - SPEC-HAL-018
  - SPEC-HAL-026
  - SPEC-HAL-030
  - SPEC-HAL-042
  - SPEC-HAL-043
  - SPEC-HAL-083
  - SPEC-HAL-354
  - SPEC-HAL-407
  - SPEC-HAL-408
  - SPEC-HAL-410
  - SPEC-HAL-425F
---

# Runtime and Frame Lifecycle

## What survives a click?

Use the native `0.292.0-beta` checkout at
`b6945ecbf40837cd08723d8a7588f087657851c2` with default features.

Open [Hello World](../../examples/hello_world.rs#L58-L110). Run
`cargo run --locked --example hello_world` and click three times. If
using a debugger, break on the assignment to `self.status`, the call
to `increment` and the label write. During this ordinary sequence expect
one mount, three increments and three writes. Now imagine constructing
a fresh label at each write. Which identity would the screen hold?

| What you encounter | Lifetime and purpose |
| --- | --- |
| `widget(Label::new(...)).capture()` | A construction recipe. Executing it installs the label and returns a typed handle. You do not retain the recipe for each click. |
| The mounted `Label` | A concrete widget owned by the tree. It can keep text and interaction state across frames. |
| `self.status` | An optional handle held by this screen. It identifies that installation, including its type. It keeps no widget borrowed or alive. |
| `self.counter` | The state this example chooses to keep with the screen. The text can be derived again from it. |
| The label's drawn text | Output produced for the scene. The renderer can replace it while the same widget stays mounted. |

If you are looking for an *Element* type, first ask which of those
jobs you need. A recipe describes how to construct this part of the UI.
A mounted widget supplies behavior. A handle lets the view address it
later. There is no second application-authored element tree to submit
on every click.

### Which hook should run now?

The [`0.296.0-beta` Screen trait](../../src/core/app/screen.rs#L26)
separates three decisions. The following trace covers the active base
screen. It omits navigation and modal processing.

1. **Do I need structure?** The first traversal calls `Screen::mount` to
   install one root. The default construction hook bridges older `build`
   implementations. Later traversals retain the root unless there is a
   structural request. Hello World uses that default for its constant
   controls and writes only the count.
2. **Does later input need the result now?** Use `flush_pending_actions`
   to consume editor values and settle pending actions. A second input
   in the same frame can require another such checkpoint. If Clear is
   followed by typing “b”, the editor must already be empty when “b”
   arrives. Waiting for the next screen update would lose that ordering.
3. **What else should the retained view show?** `Screen::update` can
   project nonstructural changes on the retained traversal, even when
   construction was skipped. It runs after the entry's construction
   decision. Hello World needs no extra work here. A
   [screen with changing row geometry](../../examples/timeline_bound.rs#L38-L49)
   does.

These are opportunities, not a loop to run yourself. A flush can have
nothing to drain. Two flushes do not imply two updates or two visible
frames. The [native frame path](../../src/core/app/run.rs) owns timing.

### Where does diffing happen?

In the counter, the application writes to the label it already has.
An equal write adds no dirty work. Changed text can change measured
width, so the setter invalidates layout. Paint can then contribute new
output. If a scene is available, the [scene cache comparison](../../src/core/app/run.rs#L2938-L2954)
uses scene keys to distinguish inserts, removals and updates. Those
counts describe rendering work. They cannot tell you how many times a
button fired or how many widget instances were replaced.

Compare two experiments from the checkout root.

~~~sh
cargo test --locked --lib hello_world_routes_real_clicks_retains_output_and_shows_checked_overflow
cargo test --locked --test typed_widget_access_tests hal407_true_same_type_replacement_and_reused_slot_never_revive_old_handles
~~~

The first resolves the same label identity before and after three
clicks. The second replaces a widget with the same type and checks that
the old handle fails. A rebuild can remove an entire old root before
mounting its replacement, as [AppRoot](../../src/core/app/app_root.rs#L425-L498)
does here. Capture the new handles then. For a changing child inside a
stable view, use the [editor replacement example](application-structure.md#replace-an-editor-without-losing-the-one-that-is-open).

The examples and tests cover the implemented scope of HAL-407, 408,
410 and 425F. The earlier reference below predates the new mount hook
and multiple action checkpoints. In particular its “once per frame”
description of `flush_pending_actions` does not apply to this checkout.

## Earlier frame reference

This document traces the live production frame path — `App::run`'s event-loop
closure in `src/core/app.rs` — at revision
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`. Two-axis claim tags per
SPEC-HAL-309 §7. The four dirty working-tree files
(`examples/showcase/tab_plot.rs`, `src/tests/market_detail.rs`,
`src/widgets/aligned_order_book.rs`, `src/widgets/mod.rs`) are not cited.

Governing authority split:

- Phase order is constitutional [authority: binding — SPEC-HAL-002 §5].
- Frame timing belongs to SPEC-HAL-041/042/043; SPEC-HAL-030 explicitly no
  longer owns "frame timing, pacing loops, redraw cadence, or animation
  clocks" and is narrowed to presentation policy
  [authority: binding — SPEC-HAL-030:20-24].
- Retained value updates and scene fragments are governed by SPEC-HAL-354
  [authority: binding — SPEC-HAL-354:12].
- Dirty-flag layout invalidation is governed by SPEC-HAL-026
  [authority: binding — SPEC-HAL-026:5 (`Status: Final`)], extended by 354
  which "forbids using layout dirtiness as a generic value-refresh signal"
  [authority: binding — SPEC-HAL-026:8].

## 1. Actors and Ownership

Constructed in `App::run` before the loop [implementation: implemented —
`src/core/app.rs:9115-9210`]:

| Owner | Decision it owns | Evidence |
|---|---|---|
| `EngineTicker` | Frame admission, reason, activity, throttling | `src/core/app.rs:739-752` (SPEC-HAL-042/043) |
| `ContinuousFramePacer` | The stable platform deadline for continuous work | `src/core/app.rs:692-718` |
| `AppRoot` | Screen/modal stacks, navigation queue, conditional rebuild | `src/core/app.rs:5611-5690`, `:10593`, `:10626` |
| `WidgetTree` | Node identity, dirty marks, structure generation, pending removals | `src/core/widget_tree.rs:205-251` |
| `EventRouter` + `InteractionDomains` | Focus, capture, routing state per domain (SPEC-HAL-151) | `src/core/app.rs:9199-9201` |
| `InputFusion` | Raw OS events → fused input | `src/core/app.rs:9208` |
| `build_scene_reusing` | Layout + retained scene composition, `visual_changed` verdict | `src/core/app.rs:1641-1664` |
| `RetainedSceneCache` | Fragment retention keyed by `TreeWidgetId` | `src/core/app.rs:2617-2622` |
| SceneGraph diff + `SceneCache` | Identity diff and cache dispatch at UI→render handoff | `src/core/app.rs:11200-11236` (SPEC-HAL-083) |
| `DrawPlanBuilder` | Build phase: scenes → DrawPlan | `src/core/app.rs:9135-9137`, `:11240-11242` (SPEC-HAL-084) |
| `WgpuRenderer` + `Compositor` | GPU execution and surface topology | `src/core/app.rs:9126-9133`, `src/compositor/mod.rs:16-25` |
| Presentation gate | Whether this frame is presented at all | `src/core/app.rs:11193-11198` |

## 2. The Screen Contract

The [live `Screen` trait](../../src/core/app/screen.rs#L26) provides these
hooks.

- `mount(&mut ScreenFrameContext)` installs one root at first construction
  and on rebuild. Its default calls legacy `build` once per construction.
  Navigation belongs outside those hooks.
- `update(&mut WidgetTree)` projects nonstructural values after each
  construction decision, including retained traversals. App updates the
  active base first, then each mounted modal bottom to top.
- `handle_input(FusedInputEvent, cx)` — modals top-first, then base screen,
  before widget-tree routing and global shortcuts; navigation allowed here
  (SPEC-HAL-018 Stage 7 doc on the trait).
- `flush_pending_actions(cx)` runs at the action checkpoint after input
  routing. Later dependent input can require another checkpoint in the
  same frame.
- `handle_app_event`, `handle_signal` — app-level events; signals arrive in
  the Signal Delivery Phase after input routing and before layout/scene/paint
  (trait doc; SPEC-HAL-161/162 machinery).
- Modal-only: `covers_point` (hit-test shielding, Stage 8),
  `dismiss_policy` (SPEC-HAL-127 Stage 4: OverlayRoot decides dismissal, the
  modal must not).
- `mark_rebuild` defaults to an empty hook. AppRoot keeps a separate entry
  flag and calls `take_rebuild_flag` once per considered entry before the
  mount decision, including when that entry flag is set. The default
  returns `false` under [HAL-410 §3.1](../specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md#31-rebuild-policy-binding-amendment-2026-12-27).
  An override can consume a screen-owned flag or return `true` every time.
- `paint_child_window_scene` — bounded surface-scoped render path for
  runtime child OS windows (SPEC-HAL-151 keeps the retained tree
  primary-window-only; trait doc).

Divergence note: SPEC-HAL-018 (Draft) sketches
`Screen::build(&mut ScreenContext)` and an `AppRoot` implementing an `App`
trait with `build_scene()` left `unimplemented!()`
[authority: draft-intent — SPEC-HAL-018:102-109, :283-325]. The live trait
takes `ScreenFrameContext`, adds input/signal/update/modal hooks, and
`AppRoot` does not implement any `App` trait — `App` is a config facade
[implementation: implemented — `src/core/app.rs:9060-9074`]. Classified
draft-intent + implemented-divergent; recorded in §8.

## 3. Frame Admission and Cadence

- `FrameTime { now, dt, frame_index, reason }` is the single per-frame time
  snapshot [authority: binding — SPEC-HAL-042 per code doc |
  implementation: implemented — `src/core/app.rs:721-734`].
- `EngineTicker` carries pending `FrameReason`, engine activity, and last
  render time for throttling; non-Tick reasons mark the engine Active
  [implementation: implemented — `src/core/app.rs:739-780`].
- Idle throttle interval is 33 ms; continuous update/animation work targets
  ~120 Hz (`ACTIVE_FRAME_INTERVAL` = 8 333 µs, doc-tagged SPEC-HAL-354)
  [implementation: implemented — `src/core/app.rs:680-684`].
- `ContinuousFramePacer` owns one stable deadline that persists across
  event-loop callbacks. The doc comment states the failure it prevents:
  recomputing `now + interval` at callback entry and immediately requesting
  redraw from `AboutToWait` "bypasses `WaitUntil` and permits an update-only
  widget to spin the loop." `take_due` advances from observed time so a
  stalled loop never emits catch-up bursts
  [implementation: implemented — `src/core/app.rs:686-718`].
- Linux-specific redraw law: compositor-injected `RedrawRequested` events are
  gated; `request_redraw()` is forbidden inside `RedrawRequested` on Linux —
  all redraw scheduling goes through `AboutToWait`
  (INV-LINUX-REDRAW-1/2) [implementation: implemented —
  `src/core/app.rs:9368-9374`, `:9399-9415`, `:9801-9802`].
- Widget-side signals: `Widget::update(dt, cx)` +
  `Widget::needs_update()` (poll gate) and `Widget::needs_animation()`
  (unsettled visual effect only) [implementation: implemented —
  `src/core/widget/mod.rs:2105-2114`, `:2345`]. SPEC-HAL-354 assigns
  `needs_update` to attached receivers and reserves `needs_animation` for
  actually-unsettled effects [authority: binding — SPEC-HAL-354:195-200].
- The loop re-arms itself only while work exists:
  `any_widget_needs_update()` / active transitions set
  `FrameReason::Animation` and `animation_needed` before the throttle check
  [implementation: implemented — `src/core/app.rs:10705-10720`], and
  `animation_needed` is recomputed after scene build because routing or
  build may newly arm `needs_update`
  [implementation: implemented — `src/core/app.rs:11186-11191`].

Cadence invariants: one admitted engine frame performs at most one
update/layout/scene/presentation sequence per surface (INV-354-FRAME-1);
data ingress frequency cannot raise presentation above engine cadence
(INV-354-FRAME-2) [authority: binding — SPEC-HAL-354:232-235].

## 4. The Production Frame Sequence

Inside the primary window's `RedrawRequested` arm, after input routing
[implementation: implemented; each step cites its live line]:

1. Cursor defaulting honoring sticky-hidden state — `src/core/app.rs:10580-10590`.
2. Navigation queue processed — `app_root.process_nav_queue()`, `:10593`;
   exit request check `:10596-10599`.
3. SPEC-HAL-248 navigation frame projection pulled into `ScreenHost` —
   `:10601-10623`.
4. **Rebuild phase** — `app_root.rebuild_active_view(&mut widget_tree)`,
   [construction owner](../../src/core/app/app_root.rs#L442). It drains
   pending teardowns, reads the screen flag once, then checks the entry and
   screen requests. On construction it retires the previous root, calls
   `Screen::mount`, checks for one installed root and marks layout dirty.
   Otherwise it keeps the root and handles. The base updates after its own
   decision, followed by each modal's construction decision and update.
5. Lifecycle cleanup — destroyed widgets drain to `EventRouter`
   (`on_widgets_destroyed`) with focus-chain recovery if the focused widget
   died; removed nodes drop signal subscriptions (SPEC-HAL-031); primary-
   window-only asserted (INV-151-PRIMARY-ONLY) — `:10628-10672`.
6. Focus scope sync against the modal stack — `:10674-10694`.
7. Activity arming — tooltip timer (SPEC-HAL-226A), `any_widget_needs_update`,
   active transitions → `notify_reason` + `animation_needed` — `:10696-10715`.
8. Throttle gate — `ticker.should_throttle(now)` may end the frame here —
   `:10717-10720`.
9. Runtime theme switch — `take_theme_changed()` swaps the local theme and
   `mark_subtree_dirty(active_root)` — `:10722-10726`.
10. SPEC-HAL-031 signal-driven dirty marks applied before layout —
    `:10728-10732`.
11. **Deferred Mutation Phase** (SPEC-HAL-190 §15.1) —
    `run_deferred_mutation_phase`: intents emitted during event routing are
    delivered to authority owners exactly once per frame if non-empty
    (INV-INTENT-PROCESS-1/2, best-effort on removed owners) —
    `:10734-10738`, contract at `:1288-1297`.
12. Pending composition actions (agent-driven structural tree mutation,
    SPEC-HAL-319 under SPEC-HAL-002 §3.8/§4.2: structural mutations happen
    here, never during event processing) — `:10740-10760`.
13. Layout-transition frame buffer swap
    (`begin_layout_transition_frame`, SPEC-HAL-078 Stage 0; prevents
    O(total_frames × widgets) candidate scans) — `:11052-11057`.
14. **Critical section + scene build** — `FrameCriticalSectionGuard`
    (SPEC-HAL-161: signal delivery forbidden during layout/scene/paint,
    same guard as `run_single_frame`) — `:11109-11111`; then
    `build_scene_reusing(...)` with the persistent `RetainedSceneCache` and
    recycled scene storage; `force_scene` only when runtime child windows
    exist — `:11113-11136`. Details in §5-§6.
15. SPEC-HAL-260 deferred focus + capture from the layout phase (widgets
    that mount children during layout, e.g. PropertyEditor's embedded
    TextField) — `:11139-11162`.
16. Tooltip manager updated from this frame's paint-emitted triggers —
    `:11164-11184`.
17. **Presentation gate** —
    `should_present = scene_outcome.visual_changed || !runtime_child_windows.is_empty()`;
    a presented frame must have produced a scene — `:11193-11198`.
18. If presenting: SPEC-HAL-083 identity diff
    (`extract_scene_keys` → `compute_diff_from_keys`) with debug identity-
    stability assertions, then `dispatch_cache_operations` (diff before
    render) — `:11200-11238`; SPEC-HAL-081B/163 Build phase over
    `compositor.snapshot_multi()` with per-surface scene ownership: the
    primary surface takes the scene by move — "SceneGraphs must NEVER be
    cloned across surfaces" (INV-SCENE-001) — child-window surfaces get
    scenes painted via `paint_child_window_scene_modal_first`, all others
    empty valid scenes — `:11240-11330`; then the live multi-surface
    tail, traced 2026-07-24: SPEC-HAL-295 deferred texture registrations
    drain (`renderer.drain_pending_image_registrations()`, `:11337`) →
    `draw_plan_builder.build_multi` over the surface scenes (`:11346`)
    with the primary scene recycled into storage (`:11358-11360`) →
    SPEC-HAL-081B compile phase (`renderer.compile_multi`, `:11366`) →
    execute phase (`renderer.render_multi`, `:11373`) → per-target
    platform submission (`submit_and_present`, INV-RG-013, `:11380`) →
    `advance_frame` (`:11385`) → `ticker.mark_rendered` (`:11406`) and
    the SPEC-HAL-317 `FrameRendered` agent event + frame counter
    (`:11409-11419`)
    [authority: binding — SPEC-HAL-084 per code docs `:1982-1983`, `:2056` |
    implementation: implemented].

`run_single_frame` (`:1989-2060`) is the canonical single-shot variant of
steps 14-18 (SPEC-HAL-042 Phase-2: layout → paint → render), used where no
ticker exists.

## 5. Update Phase and Invalidation Classes

The recursive update pass runs each widget's `update(dt, cx)` and then reads
the narrowest invalidation the widget reported:

```text
layout_invalidated          -> tree.mark_layout_dirty(node)
else subtree_paint          -> tree.mark_subtree_paint_dirty(node)
else paint || needs_anim    -> tree.mark_paint_dirty(node)
```

[implementation: implemented — `src/core/app.rs:1251-1282`, symbol
`update_widget_recursive`; linked-scroll projections sync first at `:1246`].

This is the live form of SPEC-HAL-354's invalidation domains: paint-only
must not claim geometry change; layout dirtiness is not a value-refresh
signal [authority: binding — SPEC-HAL-354:63-127, SPEC-HAL-026:8]. The
consumer contract is: update model → classify effect → mark paint-only or
layout+paint → return control; never call the renderer or request one frame
per data event [authority: binding — SPEC-HAL-354:283-296].

## 6. Retained Fast Path vs Full Rebuild — Not the Same Thing

Three distinct reuse levels, each with its own gate:

1. **Screen construction** runs on the first traversal or an explicit
   request (§4 step 4). Both `mount` and legacy `build` retain the installed
   widgets by default thereafter. Property writes use checked setters
   and their narrow invalidation. An explicit rebuild gets fresh handles.
2. **Layout** is a no-op reusing the last completed geometry generation when
   the root is layout-clean and root constraints are unchanged
   [authority: binding — SPEC-HAL-354:202-206]. The retained paint path
   debug-asserts it only runs against valid completed geometry
   (`layout_epoch > 0 && !dirty_layout`)
   [implementation: implemented — `src/core/app.rs:2666-2671`]. Inside a
   layout pass, SPEC-HAL-026's five rules govern which nodes recompute
   [authority: binding — SPEC-HAL-026:192-218]. The in-scene-build pipeline
   ordering is engine law (SPEC-HAL-131A/C): pre-layout scroll sync →
   `layout_tree` → input projections → scroll anchors → focus reveal →
   list scroll sync → `paint_tree`
   [implementation: implemented — `src/core/app.rs:1665-1677`].
3. **Scene composition** replaces only dirty local fragments and recomposes
   only dirty ancestor paths. `RetainedSceneCache` holds
   `RetainedWidgetScene` entries keyed by `TreeWidgetId` plus a context key,
   structure generation, and transient drag/tooltip state
   [implementation: implemented — `src/core/app.rs:2617-2638`]. A clean
   node returns its cached fragment (`dirty_composition` gate,
   `:2673-2678`); recomposition is counted and
   `visual_changed = recomposed_fragments > 0 || transient_changed`
   [implementation: implemented — `src/core/app.rs:3139`]. An unchanged
   frame reuses the previous presented snapshot and is not presented
   (§4 step 17; INV-354-FRAME-3
   [authority: binding — SPEC-HAL-354:237-238]).

The fresh path exists too: `build_scene` wraps `build_scene_reusing` with a
throwaway cache and `force_scene = true` — "fresh build_scene must produce a
scene" [implementation: implemented — `src/core/app.rs:1580-1633`].

## 7. Presentation Semantics

- What is implemented: unchanged-frame suppression (§4 step 17), bounded
  update-only cadence with one stable non-Linux 120 Hz deadline, and the
  full retained pipeline — SPEC-HAL-354's own status section says so,
  records the 0.189.3-beta closure of the retained ListView selection
  dependency (pointer/keyboard/focus/hover changes invalidate the exact
  `ListViewBody` paint fragment; unchanged selection stays paint-clean),
  and names the remaining gap: "fragment-granular prepared draw-plan
  reuse is not claimed by this version"; a visually changed surface still
  traverses the full composed scene during draw-plan construction
  [authority: binding — SPEC-HAL-354:364-380 |
  implementation: partial — per that same section].
- Present-mode policy: SPEC-HAL-030 defines `PresentIntent`
  (LowLatency/BalancedVsync/StableVsync) and interactive present-mode
  overrides, and its own §10 declares explicit present-mode selection,
  the PresentIntent abstraction, swapchain mode switching, and
  platform-specific override logic **Not Implemented**
  [authority: binding-narrowed (`Status: Design — Partially Implemented`,
  SPEC-HAL-030:5) | implementation: absent — SPEC-HAL-030:224-230].
  Do not write consumer code assuming present-mode control exists.

## 8. Contradictions and Divergences (recorded, not harmonized)

1. SPEC-HAL-004 §3.4 narrates an every-frame loop
   (`app.handle_event` → `app.build_scene()` → present, SPEC-HAL-004:120-146)
   and §4.4 an unconditional render loop. Live code gates rebuild, layout,
   scene, and presentation independently (§4, §6). SPEC-HAL-004 is Draft
   (SPEC-HAL-004:5); SPEC-HAL-030:11-24 already records that timing moved to
   SPEC-HAL-041/042/043. Classification: draft-intent + superseded-in-part.
2. SPEC-HAL-018's Screen/App trait shapes vs the live `Screen` trait and
   `App` facade (§2). Classification: draft-intent + implemented-divergent.
3. SPEC-HAL-002 §5's six phases remain visible in the live sequence, with
   additional bounded stages (signal delivery, navigation projection,
   composition actions, deferred focus) inserted around them. SPEC-HAL-354
   authorizes phases proving no-op, not reordering
   (SPEC-HAL-354:192-193). Classification: binding + implemented
   (refinement, no observed order violation at the cited lines).
4. SPEC-HAL-030 PresentIntent machinery: binding-narrowed authority +
   absent implementation (its own §10). No consumer surface exists.

## 9. Executable Evidence (executed at this revision)

`src/tests/retained_value_updates.rs` (453 lines) holds the SPEC-HAL-354
proof set; exact test functions at this revision:

- `clean_root_and_paint_only_invalidation_reuse_completed_layout_geometry` (:140)
- `paint_invalidation_reaches_ancestor_composition_without_dirtying_sibling_layout` (:176)
- `update_context_distinguishes_paint_from_layout_invalidation` (:218)
- `retained_scene_repaints_only_the_dirty_widget_and_recomposes_its_ancestors` (:235)
- `unchanged_retained_frame_skips_scene_assembly_and_cache_is_bounded_by_tree_topology` (:301)
- `burst_data_publications_coalesce_into_one_paint_generation_without_layout` (:334)
- `update_only_polling_is_admitted_at_engine_cadence_under_event_loop_pressure` (:384)
- `retained_fragment_flattens_identically_to_fresh_scene_nodes` (:431)

Executed 2026-07-24 against a clean checkout of
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` (scratch `git worktree`,
`git status --porcelain` empty; rustc 1.97.1), command
`cargo test -p halcyon --lib retained_value_updates`: **8 passed,
0 failed** (1809 filtered out). Result axis for all eight pointers is
PASS at this revision (SPEC-HAL-309 §7: tests are executable evidence
only when run against the cited revision — this run satisfies that rule).
The full run record and the crate-wide test census live in
`audits/implementation-status.md` §3.
