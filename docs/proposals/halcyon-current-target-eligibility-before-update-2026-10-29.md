# Current target eligibility before timed Update — contract proposal

**Status: PROPOSED / INACTIVE / NOT BINDING.**
**Date:** 2026-10-29.
**Task:** HAL-VIO-ZERO-TARGET-PREUPDATE-CONTRACT-01.
**Author:** JC requirements; documentary preparation by Halcyon Actual under the issuing task.
**Proposed owning authorities:** canonical App/WidgetTree frame owner and EventRouter interaction lifecycle.
**Issuing Daedalus:** .
**Halcyon supervising Daedalus:** .
**Actual:** .
**Final authority:** JC; adoption, engineering admission and veto are reserved.
**Source baseline:** master 9ef3b3d2ff5f48048bb32763eda34670bb52831c, Halcyon 0.227.9-beta.

This document proposes a subordinate public participation/lifecycle contract. It does not amend any accepted SPEC, choose a Rust API or implementation topology, authorize source changes, or establish implementation/native conformance. MUST/MUST NOT below are proposed requirements only. Existing accepted text and statuses remain intact. Viora's consumer requirement identifies the missing outcome; it grants no Halcyon architecture authority.

## Pre-Flight

- Objective: qualify the current public pre-Update target-loss connection and propose only the missing general engine contract.
- Governing material reviewed: HAL-002/002A, applicable HAL-128/151/266A/328/354/355/356/357, and adopted HAL-309. Current source was verified.
- Governing authority and status: HAL-002 Foundational; 002A Permanent; 128 Implemented in its declared scope; 151 Implemented; 328/354 Binding; 266A/355/356/357 adopted in their declared scopes; 309 Adopted. Proposed 363/364 and Draft 018/190 remain inactive. Related PM-019 remains Proposed/inactive.
- Authority change, if any: NONE. This is an inactive candidate for independent Halcyon owner review.
- Target layer and existing state verified: canonical native App, retained WidgetTree, public Screen/EventContext/UpdateContext, capture owner, UI-scale accounting and target preparation; baseline clean before this document.
- Owned mechanisms and files: create only docs/proposals/halcyon-current-target-eligibility-before-update-2026-10-29.md. All existing files are protected.
- Named invariants: engine sovereignty, tree/concrete-mount identity, no peer references, one timed Update, no semantic writes in Layout/preparation/Paint, capture lifetime, current qualification distinct from historical renderer status, no stale re-entry.
- Forbidden behavior: private renderer/tree access, fabricated native FusedResize, primary Absolute-watch reuse for secondary look, consumer timers, second Update/router/phase, GPU-derived semantic permission, Viora-special state, guessed future geometry, paused-time accumulation.
- Existing mechanisms inspected and reuse decision: existing native allocation owner, causal geometry summaries, routed capture teardown, scoped public value access, single Update and G1 cutoff, final target metrics. None currently supplies the complete public join. Existing owners must remain owners.
- Relevant external or dependent boundaries: Viora owns Walk/collision/Scene/G2 and its exact semantic source association. Halcyon owns mechanical target eligibility and lifecycle only. No Viora source is changed or independently certified here.
- Test ownership and placement: existing App retained/native, custom-render preparation, gesture-cancellation and camera-navigation owners; future proof obligations below are not executed tests.
- Exact runnable verification commands and expected proof: Grip ws halcyon; state capsule; inspect UpdateContext facets members limit 100; inspect EventContext::widget_global_rect facets source; read docs/proposals/halcyon-current-target-eligibility-before-update-2026-10-29.md max-lines 700; read docs/proposals/halcyon-current-target-eligibility-before-update-2026-10-29.md hash; git status. Expected proof is one inactive proposal with unchanged existing sources. No Cargo/test/native job is required for this documentary unit.
- Output or artifact completeness boundary: one source-bound inactive contract with timing/lifetime limits, subordinate-owner consistency and explicit native oracles; no implemented API claim.
- SemVer and changelog impact: N/A; no runtime/API/release change.
- Git, history-rewrite, destructive and external effects: no stage/commit/push/ref/delete operations. Delivery is only to the issuing Daedalus, with Halcyon supervisor identified.
- Out of scope: implementation, normative adoption, widget/Showcase/TextField/Appearance/PM changes, Viora physics, new renderer/input transport, broad event bus and unrelated audits.

## Halcyon Pre-Flight

- Governing SPEC and read status: the current source-bound authorities above; Constitution and amendment appendix remain supreme.
- Widget policy or N/A: no ordinary widget policy changes; proposed scope is explicit target-dependent public participation.
- Interaction added and policy authority: none activated. Fresh Capture continues through the existing accepted interaction policy.
- Applicable FORBID rules: no OS authority bleed, peer access, read-phase semantic mutation, stale mount/capture resurrection, second timing authority or 2D contamination.
- Existing framework mechanism inspected: native resize allocation, scoped public geometry/status, captured input, causal dirty/geometry records, timed Update, G1 and participant preparation.
- Reinvention risk: no second target registry, router, clock, semantic bus or renderer is admitted by this document.
- Demo/example compliance: no example or Escape handling change.

## 1. Current qualification and exact gap

**Finding:** no complete current PUBLIC retained path was established on the inspected canonical owners. This is not a universal claim about every conditional callback or alternate/manual loop.

| Current source | Source-proven behavior | Qualification limit |
|---|---|---|
| src/core/app.rs:19394–19427,16759–16814 | Native resize is coalesced; App applies private physical extent, renderer/compositor bounds and root allocation before routing. | Fresh engine truth exists internally; this transaction has no general target-dependent consumer terminal. |
| src/core/app.rs:17570,17662–17668 | Screen post-route flush precedes public base-zero UiScaleTargetOutput::Inactive publication. | That callback cannot reliably consume this frame's zero state. |
| src/core/app.rs:17880,9223,8423 | Later Screen::update runs on retained frames, after zero publication. | Its public argument is only mutable WidgetTree, without current App target state. Conditional build/signal callbacks do not establish the complete retained path. |
| src/core/app.rs:18532–18538,18833 | Same-density positive resize refreshes public effective metrics after scene Update/Layout; submission updates output later. | Earlier public status can be previous positive or previous inactive truth. |
| src/core/widget/mod.rs:2342–2350; src/core/widget_tree.rs:2497–2499 | EventContext::widget_global_rect copies stored absolute_paint_rect for the current widget ID. | It carries no native target/frame qualification. Pre-route projection at app.rs:16840–16851 derives dimensions from existing node.rect at4254–4293. |
| src/core/widget/mod.rs:2461–2756 | Public UpdateContext offers theme, appearance, animation and G1 publication. | No public current target extent/activity; own_presentation_geometry:2542 is crate-private. Appearance window/domain activity is not render-target activity. |
| src/core/app.rs:2981–2999,1541–1544,3094 | Canonical timed Update precedes actual Layout. | Widget::layout and subsequent metrics cannot prevent an already-completed motion step. |
| src/platform/window.rs:380–390; app.rs:19315–19364; event_router.rs:6831–6835 | Converter emits HalcyonEvent::Window resize; canonical conversion intake handles RawInput; FusedResize arm does not route/cancel widgets. | The router comment is not an actual native Screen FusedResize caller. |
| src/core/app.rs:6476–6513 | Actual focus loss cancels pointer sessions, releases keyboard Capture and clears focus. | Zero target extent is not guaranteed to cause that separate lifecycle. |
| HAL-128:524–531,574–593; app.rs:2557–2630 | Complete qualified watches can conservatively retire a primary Drag/Absolute press. | This accepted profile is not a general secondary-look or timed-consumer eligibility channel. |
| app.rs:18446–18459,3264–3272; widget_tree.rs:1377–1419 | Whole-surface inactivity omits the preparation snapshot; final per-participant metrics are produced after Layout when preparation runs. | Earlier prepared status may remain historical; preparation is not semantic input/update authority. |

The missing owner boundary is the PUBLIC, current, source-qualified connection from App/WidgetTree target eligibility to the exact mounted target-dependent input consumer before its next timed Update. The required consumer outcome is no ineligible input/navigation step, prior transient input cleared before that Update, and no automatic movement restoration. This does not transfer collision or other domain validation to Halcyon.

### 1.1 Local collapse is not equivalent to root resize

A target region can collapse while root physical extent stays positive. WidgetTree::mark_layout_dirty:2743–2791 records causal origins before an already-dirty return; checked live-mount summaries are at810–837. These can establish an affecting cause, not the numeric result of arbitrary future Layout. HAL-266A:91–100 and widget_tree.rs:1385–1408 place final geometry/metrics after stabilization.

UpdateContext::invalidate_layout:2727 can introduce a cause during the timed traversal. A later widget may do so after an earlier consumer already updated. No Update-terminal cutoff or preparation callback can retroactively prevent that earlier delta.

A conforming future mechanism must therefore prove complete current positive qualification or conservatively withhold eligibility for unresolved affecting geometry. It must not label uncertainty as measured zero. The implementation-admission proof must explicitly close the reachable same-traversal/later-cause case; this document does not assert that current source already can. If that proof requires a new owner decision, it remains a blocker, not permission for an extra pass or a weaker oracle.

## 2. Source bindings

All SHA-256 values below bind the inspected baseline, not future implementation.

| File | SHA-256 |
|---|---|
| AGENTS.md | 66d3a0842f60bf12b34382b20b877a19dfa778e0a2dac972d3c126e3ad6f13a5 |
| PRE-FLIGHT.md | 12f1bfecccbac7170a88aaa2d55a5c176686d251b40d25bdeb97258b86087636 |
| docs/ENGINEERING.md | 24e9edcccf85d2b0db2f4dac905c943fc234fd217df691e981814c391906b624 |
| PROJECT-ENTRY.md | 1491b06f1fb510ac32663960f154d50d1fdd57d8e98d5be60310052f24cc7e39 |
| SPEC-HAL-002 | 8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db |
| SPEC-HAL-002A | f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56 |
| SPEC-HAL-128 | 3b99b067113ad63c9e8c00d60fc253c9617ffb62a1680f6bc6745def7b902bcb |
| SPEC-HAL-151 | 6a4edd8ed102d326c3ebd24d6a0103cba42cd3dd349cb1f1ea43a141530a9ae8 |
| SPEC-HAL-266A | d9cf0098ad19a2338acb562187ecb079cc0051f3aa2c83c5894ccc7f6ede6232 |
| SPEC-HAL-309 | 883eabdce15a3b6d145a2de788bcb223a0a86e6c784f7ff8497c93d4ac599fc6 |
| SPEC-HAL-328 | 81ee5ab37cfb94561941e90ac9f0ccc071f8d100aeab8a21decd8e2924005027 |
| SPEC-HAL-354 | a142760ba2e9ac44650735101559b1e2ad63513c541388225143c6634a0d8cfe |
| SPEC-HAL-355 | edc1bcb236f9ce104d79841ba2649767e0067aa0d1bc6a979b2c3cabbe6ed585 |
| SPEC-HAL-356 | b0590eba45de02ba5933f7c97766bd4ebe0702e476fd917469f52fd78dfa4fff |
| SPEC-HAL-357 | 2288f2c325c6f4a145a694420ea6d583afdce91ad8184a45787ee9a3bccd451c |
| src/core/app.rs | 9ee5d0f6750ff5d83e5624b9ad1502f86b403114d660f8aac2b124ee309b7136 |
| src/core/widget/mod.rs | c1b509a32ab2e9f1d54488af0d18723b7c2288296458ce5b7bdef8c1ce5f62ea |
| src/core/widget_tree.rs | a08fc3c2e17bb4babfa3f020d5e375aa6feba6c31af06e8b4ffd08b4ec8bb9e2 |
| src/core/event_router.rs | 7729a7dd55118270c0fdc49137046f7b80be9ed04630a31471477c191b957115 |
| src/core/app/ui_scale.rs | ea7130822a19313f2e965795f67ee3a1ab548c1c2e9b13b078b03a43a7957cfa |
| src/platform/window.rs | ac2e8b0f6021da8cb220540de6f22f7c0cfb63134783d7c164496dd1656a12ef |
| src/renderer/wgpu_renderer.rs | 48a853ebdd21cd1c044f27dbf01282df0f31a14e14f15d5055bbbf192deff8c3 |
| src/three_d/viewport.rs | 39621fff482c963d9555654b2ecee9da1fec6b240de8a56ae036ebb83fd5aa6a |
| tests/app_frame_realization_native.rs | 5737eaf55cd499bed8def0aa544c44977edfe6dc7f0fea97d90e8bc3d8149a4f |

## 3. Owner boundary

| Concern | Sole owner; proposed obligation |
|---|---|
| Current admitted native target extent/activity | Canonical App render-target/allocation owner; publish no OS-derived semantic permission. |
| Current tree, consumer and target concrete mounts, causal geometry basis | WidgetTree; explicit identity and currentness, never peer references or inferred nearest viewport. |
| Routed eligibility, keyboard/pointer capture and cursor lease teardown | Existing EventRouter/interaction-domain lifecycle; independent capture domains remain distinct. |
| Held keys, velocity, look operation and application semantic state | Consumer; clear transient input on actual eligibility/capture loss, retain committed domain state. |
| Timed update, dt and G1 cutoff | Existing App/WidgetTree Update owner; one traversal and no accumulated inactive-time debt. |
| Final geometry, preparation, requested/committed front | Existing Layout/HAL-266A/HAL-355 owners; no semantic motion or input callback authority. |
| Admission, public representation, implementation and conformance decision | Halcyon supervisor/JC; none selected by this candidate. |

## 4. Proposed normative body — INACTIVE

### 4.1 Proposed HAL-354 §4.1 subordinate addition: target-dependent participation

**INV-TARGET-EXPLICIT / FORBID-TARGET-INFERRED.** Target-dependent timed/input participation MUST be explicitly admitted for an identified live mounted consumer and its identified presentation target/region. Qualification MUST distinguish App/tree lifetime, consumer and target concrete mount, owning window/interaction domain, and current engine target/geometry basis. Same numeric IDs, a replacement at the same TreeWidgetId, sibling order, payload content, active viewport, HAL-357 domain co-membership or a compatible old front MUST NOT establish that relation or successor authority. This contract grants no widget a peer/tree/renderer borrow.

**INV-TARGET-CURRENT / FORBID-TARGET-HISTORICAL-PERMISSION.** Before admitting target-dependent input or invoking the associated consumer's next timed Widget::update, the canonical owner MUST establish current eligibility or settle ineligibility. A current zero physical extent, empty/inactive associated region, unavailable/retired target, dead association, or unresolved affecting geometry MUST NOT authorize a navigation/input step. The public participation boundary MUST make that settlement effective for the exact mounted consumer before it can apply a further held-input delta. An unconsumed immutable fact alone is insufficient if the required transient-input cleanup has not occurred before that callback. Public API spelling and delivery representation are not selected here.

**INV-TARGET-CAUSAL-CUT / FORBID-TARGET-FUTURE-RECT-GUESS.** Current qualification MUST cover the complete affecting allocation/reflow/clip/scroll/transition basis of the admitted target region, including dependencies outside its immediate subtree where required. A pending affecting cause is uncertainty, not a computed zero rectangle and not continued positive permission. Cached positive geometry may support current qualification only with an engine proof that its relevant basis remains valid; previous frame/preparation identity or unchanged root size alone is insufficient. First-zero-frame and local-collapse claims MUST NOT rely on a later Layout/preparation observation or a retroactive undo of an already executed semantic step. Implementation admission MUST establish how reachable causes introduced during the timed traversal satisfy this rule; absent that proof the full contract is not conformant.

**INV-TARGET-SINGLE-UPDATE / FORBID-TARGET-REPAIR-PASS.** Settlement MUST occur through existing lawful event/deferred/Update ownership before the affected consumer callback, without a second traversal, second router, new UI phase, private tick, Timeline-derived held motion or preparation-side semantic writer. Generic Widget Update remains available for ordinary non-navigation work. Ineligible intervals MUST NOT accumulate application motion debt or be replayed through a later enlarged dt; positive restoration does not grant a catch-up step. Engine cadence and consumer dt admission remain separately governed by existing authorities.

### 4.2 Proposed HAL-128 §6 and HAL-328 §3 subordinate addition: target eligibility loss

This is a separate explicitly admitted target-dependent lifecycle. It does NOT widen HAL-128 §14's static primary Drag/Absolute declaration or repurpose its callbacks.

**INV-TARGET-LOSS-TERMINAL / FORBID-TARGET-STALE-CAPTURE.** On loss of an admitted target-dependent eligibility, the canonical owner MUST retire that qualification and settle its associated pointer and keyboard Capture through their existing owning machinery before the next consumer timed Update and before further affected semantic input. Pointer cancellation alone MUST NOT be treated as keyboard release. The exact capture owner's hidden-cursor lease MUST end with its pointer authority. Live owners receive the existing lawful lifecycle teardown needed to clear their transient held keys, retained navigation velocity, pointer operation and pending entry. Callbacks MUST NOT reset committed application/domain values, fabricate activation, reinterpret Escape, clear unrelated focus or cancel another owner's capture.

**INV-TARGET-LIFETIME / FORBID-TARGET-SUCCESSOR-REPLAY.** Replacement, unmount, destruction, Screen loss, focus/Capture loss, target withdrawal and application shutdown MUST retain their actual cause and original identity. A destroyed old mount MUST NOT receive a callback; an old qualification or pending entry MUST NOT affect its successor. True concrete replacement at the same tree ID is not continuity. Same-instance internal layout take/restore is not replacement. Bounded live owner bookkeeping MUST retire with its owner; no unbounded tombstones or historical target registry is admitted.

**INV-TARGET-FRESH-ENTRY / FORBID-TARGET-AUTO-RESUME.** A positive resize or newly compatible target MUST NOT restore a revoked eligibility/Capture or old held state. Later participation requires current positive qualification and fresh explicit user Capture through the existing accepted interaction policy, completed by the actual engine entry acknowledgement. Old pending requests, repeated keys, restored focus and historical prepared/G1 results supply no new authority. The accepted policy's legitimate fresh entry actions remain available; this contract does not introduce a new key or globally change Tab, pointer, Escape or text-editor behavior.

### 4.3 Proposed HAL-266A/HAL-355/HAL-356 scope clarification

**INV-TARGET-STAGE-TRUTH / FORBID-TARGET-GPU-INPUT-AUTHORITY.** Pre-Update participation eligibility is distinct from final render metrics, request admission, G1 transfer settlement, preparation, committed front, compatible FailedWithLastGood and presentation. HAL-266A/HAL-355 still determine final target compatibility and visibility after Layout. Those read-only/renderer phases MUST NOT clear application held input, fetch consumer semantics, repair a missed pre-Update cutoff or claim to have prevented prior motion. A G1 Transferred/Unchanged receipt remains truthful transfer evidence and is not current input permission or display success. No stale front or view may be relabeled as the new semantic request. HAL-357 committed associations remain independently qualified mechanical evidence.

**INV-TARGET-NO-USE / FORBID-TARGET-2D-CONTAMINATION.** Without explicit target-dependent participation, ordinary text controls, primary-drag policy and other widgets MUST retain existing behavior. A 2D-only application MUST acquire no 3D type/branch/resource/dependency in SceneGraph, SceneNode, Batcher, DrawPlan, SceneCache or RenderGraph. No idle whole-tree target polling, per-frame unbounded queue/history or extra renderer is admitted. General mechanical eligibility MUST contain no Walk, collision, physical-validator or Viora semantic state.

## 5. Compatibility and conflict check

| Accepted owner | Proposed relation; remaining proof |
|---|---|
| HAL-002/002A | IDs, sole tree ownership, sovereignty and original phase order retained. No demonstrated constitutional amendment is necessary; a contradictory implementation must stop, not weaken these rules. |
| HAL-128 §6/§14 | Reuse terminal ownership, but new profile requires explicit adoption. Existing primary-only watcher is not sufficient public admission. |
| HAL-151 | Window/domain focus loss remains distinct from target loss. No fabricated OS focus event or cross-window capture. |
| HAL-328 | Add an explicit scoped loss trigger, preserve focus and committed values where existing release does; preserve current interaction policy and destroyed-widget callback prohibition. |
| HAL-354 | Eligibility precedes consumer motion; G1 cutoff remains after timed traversal and cannot retroactively supply eligibility. Complete geometry-basis/currentness proof is an engineering-admission requirement. |
| HAL-266A | Final metrics remain after Layout and cannot acquire semantic input authority. |
| HAL-355 | Zero-target absence, atomic tuple, target-local last-good and request/commit distinctions unchanged. |
| HAL-356 | Consumer camera-only/transient input cleanup and fresh Capture entry retained; renderer does not become controller. |
| HAL-357 | Composition/domain IDs provide no mounted UI relation, input authority or semantic validity. Flat consumers need no domain metadata. |
| PM-018; related inactive PM-019 | A lifecycle-driven visual change needs narrow retained invalidation; scheduling is not invalidation. Historical transition map membership is not proof of a current geometry effect. PM-019 is not adopted by this proposal. |
| HAL-309 | Proposal remains outside canonical guide reading and carries no implemented API claim; existing guides/specs remain byte-exact. |

The source-order difficulty in §1.1 is not resolved by prose. No claim is made that a pre-Layout owner can compute arbitrary future geometry. If current reachable geometry mutations cannot satisfy the proposed early settlement without violating phase law, exact engineering admission remains BLOCKED for that shape until the governing owner supplies a compatible decision. The first-zero/local-collapse oracle below must not be weakened to make a partial mechanism appear complete.

## 6. Acceptance and oracle matrix — all future, UNEXECUTED

The native oracle must use separately mounted ordinary public producer/input consumer and presentation target under canonical App::run. It must record exact mount/target/frame association, admitted geometry/cause order, Capture teardown/entry acknowledgement, real dt, consumer semantic-step count/state, immutable request revisions and target preparation/output stages. An engine internal manual callback is supplementary evidence only.

| Scenario | Required earliest boundary and observable oracle |
|---|---|
| Stable positive target | Current qualified target and explicit Capture permit one ordinary timed step; existing positive/G1 behavior remains valid. |
| First native zero frame, keys/look held | Coalesced zero is admitted by the real App owner; exact transient state is cleared and eligibility/captures settled BEFORE the first subsequent timed callback; semantic displacement and navigation-view derivation from those held inputs are zero. |
| Native zero with no focus event | Same result without relying on FocusChanged, pointer up, key up, another input or next-frame status. |
| Region collapse while root stays positive | A real owner-mediated local geometry cause invalidates qualification before motion; uncertainty is identified as such. Final zero is later confirmed by real Layout. Root-positive and previous-rect values must not authorize one extra step. |
| Affecting cause introduced in the timed traversal | Trace must prove the fixed early-settlement/no-extra-step outcome. A cutoff after the consumer already moved fails the oracle. No second Update/Layout or rollback may hide failure. This is an explicit admission challenge, not claimed current support. |
| Zero superseded by positive before frame admission | Report actual coalesced engine state; do not invent an intermediate admitted zero or an OS semantic transition. |
| Inactive interval over multiple frames | No held-input movement, stale look, navigation publication or accumulated-motion replay; ordinary unrelated widget work continues. |
| Positive restoration without user action | Target resources/preparation may recover mechanically; no Capture re-entry, held-bit resurrection or movement occurs. |
| Fresh permitted user Capture | Actual current-mount entry acknowledgement plus fresh routed input can resume future steps with ordinary engine dt; old repeat/pending records do not qualify. |
| Keyboard versus secondary pointer cancellation | Both required authorities and owned cursor lease are settled independently; no unowned capture/focus changes. |
| Focus loss, unmount or Screen removal | Actual existing lifecycle settles input; no callbacks to dead mounts, peer access or later step. |
| Replacement/recycled identity | New concrete mount, including same TreeWidgetId, receives no old entry, held state, target permission or callback. |
| G1 receipt / compatible last-good front | Old mechanical truth remains source-qualified; it grants no new interaction permission and is never reported as a new committed semantic view. |
| Unchanged/no-use | No extra work or behavior in unadmitted text controls/primary drag/2D rendering; no new 3D allocations, Timeline demand or polling from this contract. |

Nearest existing owners are src/tests/custom_render_preparation.rs:433 (post-layout inactive allocation), tests/three_d_navigation.rs:740 (explicit cancel_input cleanup), tests/gesture_cancellation_stage4.rs (qualified primary geometry lifetime), src/tests/retained_value_updates.rs (canonical retained order), and tests/app_frame_realization_native.rs:774–1252 (public G1 positive changed/equal). None already proves the complete matrix.

No tests/builds/native jobs ran for this proposal. The preceding focused G1 14/14 is compatibility evidence only. Native G1 remains UNPROVEN: Grip rejected its exact exec build launch before process start because only exec inspect is activated. This proposal does not bypass or resolve that tool boundary.

## 7. Adoption and engineering boundary

Independent Halcyon supervisor/JC review must accept or reject the exact proposed scope and the complete first-zero/local-collapse outcome. Issuing-consumer review is not Halcyon adoption. If accepted, an attributable coordinated subordinate amendment must be integrated without modifying HAL-002/002A or promoting Draft/Proposed material. This file itself remains historical candidate text unless an explicit decision says otherwise.

Before any implementation, a separately authored engineering admission must bind the exact public identity/eligibility/lifecycle representation, capture-owner authentication, complete geometry/currentness proof including §1.1, bounded storage/retirement, and nearest public/native proof surfaces. This proposal selects no API signature, data structure, notification topology or alternative scheduler. No feature work is authorized by its existence or by documentary consistency.

The required endpoint remains public engine-owned timely loss, no ineligible semantic step, cleared transient input and fresh explicit Capture on restore. Until accepted authority, concrete engineering admission and executed conforming native evidence exist, Walk integration and the relevant native lifecycle claim remain OPEN. No source work, SPEC activation, release or push follows automatically.

