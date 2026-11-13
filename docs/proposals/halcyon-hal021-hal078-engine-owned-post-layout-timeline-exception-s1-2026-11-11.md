# HAL021/HAL078 Engine-Owned Post-Layout Timeline Exception — S1

**Status: PROPOSED / INACTIVE / NON-BINDING.**
**Date:** 2026-11-11.
**Task:** HAL-021-078-POST-LAYOUT-ENGINE-TIMELINE-OWNER-EXCEPTION-PROPOSAL-S1-2026-11-11.
**Decision authority:** JC. This is one prospective subordinate technical amendment package, requiring explicit approval and separately authorized Halcyon S2.

This proposal reconciles both existing engine HAL078 Stage2 start/replace/cancel and the proposed stale-endpoint cancellation with HAL021. It authorizes no source work now. Existing implementation, permissive debug bookkeeping and the back-to-back work instruction do not establish lawful post-layout Timeline access. HAL363/364, the native display-correlation witness and external Image-ID lease remain inactive.

## 1. Pre-Flight

| Field | Qualification |
|---|---|
| 1. Objective | One closed engine-only Timeline exception, covering existing HAL078 binding and invalid-endpoint retirement together. |
| 2. Standing objective | Correct native external application resize presentation while preserving canonical geometry, ordinary animation and framework ownership. |
| 3. Roles | JC admits governing law; Primary selected the exception; sole Halcyon Actual records it without runtime implementation. |
| 4. Continuation | Independent review, explicit package admission, then separate source S2; no automatic continuation into code. |
| 5. Startup | Complete current Grip doctrine, PROJECT-ENTRY, HAL002/002A and governing source/authority read; unchanged reads reused after fingerprint verification. |
| 6. Status | HAL021/042/078/A/B/145 control their declared binding scopes; HAL146/147 declare Satisfied by Enforcement. Proposed 363/364 clauses grant nothing. |
| 7. Authority delta | None now; only the literal prospective clauses in §§3–4 are offered for adoption. |
| 8. Baseline | Current protected Halcyon 0.232.0-beta working source, including the unchanged `ced151…` characterization test. |
| 9. Owned path | This proposal only. No controlling SPEC, runtime, test, Cargo, changelog, other proposal or external application edit. |
| 10. Invariants | One timestamp/advance; immutable Widget Update publication; actual canonical endpoints; exclusive engine owner; no earlier same-frame handle observation; exact terminal states. |
| 11. Forbidden | Generic post-layout Timeline access, widget permission, renderer callback, new phase/clock/scheduler, clip/clamp policy, dormant presentation continuation. |
| 12. Reuse | Existing App final-layout cutoff, LayoutTransitionStore, HAL078A/B resolver, ActiveLayoutTransitions, TransitionLayer and Timeline. |
| 13. Dependencies | HAL021 lifecycle, HAL042 frame order, HAL078 geometry, HAL145/146 temporal reset, HAL147 pure projection; existing input, Plot, Image and scroll owners remain intact. |
| 14. Proof owners | Existing layout-transition, Timeline, retained/App and native HAL fixtures; external application retest is strictly subsequent. |
| 15. Verification | Source/authority readback, exact fingerprints, literal patch/link review and zero changed runtime bytes. No tests/build/native in this unit. |
| 16. Completeness | Closed principal, cutoff, endpoint/read proof, mutation/refusal/no-op paths, dependent clauses and finite P1–P12 gates. |
| 17. Release | None from this inactive document; future source/API impact belongs to separately authorized S2. |
| 18. Effects | One local document; no operational, external or destructive action. |
| 19. Excluded | Runtime repair, new public API, material/SDF/lease work, product changes, display-stamp admission and physical cause attribution. |

### Halcyon Pre-Flight

- **Governing/read status:** authorities above under HAL002/002A and HAL309; source coordinates and hashes below qualify the current read.
- **Widget policy:** unchanged ordinary Button and framework-owned HAL078 only.
- **Interaction:** none added; current capture, focus, hit-testing and scroll rules remain.
- **FORBIDs:** HAL021 generic post-Update mutation ban outside this exact exception; no cross-phase Widget state mutation or public permission.
- **Existing mechanism:** final Layout → current defer gate → HAL078 resolver/binding → pure interpolation → custom preparation/Paint.
- **Reinvention:** no new Timeline, scheduler, renderer, scene primitive, diagnostic mode or general presentation controller.
- **Demo:** none changed; future owned native proof preserves framework Escape and existing execution admission.

## 2. Current contradiction and source evidence

[HAL021 ANIM-INV-2](../specs/SPEC-HAL-021-Animations.md#anim-inv-2--frame-stable-read-only-sampling), lines 105–117, prohibits post-layout Timeline mutation. Its [§6](../specs/SPEC-HAL-021-Animations.md#6-canonical-frame-integration), lines 363–367, requires immutable consumed Update state. [HAL042 §§3.2/6](../specs/SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md#32-ordering-invariants) places read-only post-layout projection after Update/Layout. [HAL147 §A/I](../specs/SPEC-HAL-147-Animation-as-Authorized-State-Interpolation.md#section-a--problem-statement) leaves generic handle lifecycle with HAL021. These clauses currently conflict with **both** existing post-layout binding and the requested additional cancellation.

HAL145/146's reflow-cancellation intent determines that an obsolete geometry interval cannot remain authoritative; it does not supply an exception to HAL021's generic mutation phase. Their expanded 363/364 continuation/reset paragraphs are explicitly Proposed. No instruction to correct endpoints silently activates them or overrides HAL021.

| Source | Current evidence |
|---|---|
| [App final Layout/defer gate](../../src/core/app.rs#L3111), 3111–3190 | Layout authority drops; debug bookkeeping marks layout ended; scroll-sync/availability deferral returns before binding. A debug marker is not normative permission. |
| [App binding/projection](../../src/core/app.rs#L3209), 3209–3300 | New binding is skipped during capture; otherwise actual binding precedes pure interpolation. HAL266A custom preparation is later, after interpolation. |
| [ActiveLayoutTransitions::bind_candidates](../../src/core/layout_transition.rs#L1971), 1971–2015 | Replacement invokes cancel; new animation invokes start. Only surviving new candidates are processed; an old denied member can survive. |
| [TransitionLayer](../../src/core/transition/transition_layer.rs#L78), 78–106 | Exposes generic AnimationContext and forwards cancellation directly to Timeline. Neither function currently proves the proposed closed owner lane. |
| [Timeline start/cancel](../../src/core/animation.rs#L598), 598–665 | Start stores current Timeline time; cancel writes EntryState::Cancelled. Existing binding uses the generic owner-less start path. These are real registry mutations. |
| [Timeline observation](../../src/core/animation.rs#L731), 731–786 | sample/get/is_active expose value/status; Cancelled is distinct from Missing. A status read is an observation for this proposal. |
| [Existing pre-layout cleanup](../../src/core/app.rs#L6994), 6994–7002; [cleanup_completed](../../src/core/layout_transition.rs#L2029) | Cleanup calls Timeline::is_active for retained handles before final Layout. This is a concrete earlier-read gate, not evidence that isolation already holds. |
| [Geometry checkpoint](../../src/core/app.rs#L2579), 2579–2615 | With geometry watches present it also queries transition activity before Layout. Those observations cannot be ignored or retrospectively undone. |
| [Projection](../../src/core/layout_transition.rs#L2110), 2110–2135; [mounted Button test](../../src/core/layout_transition.rs#L2142) | Projection samples retained endpoints without current-target validation. The existing deterministic test establishes 88/568/792 logical-px source escape from an older admitted handle; it supplies no SCK/App-attempt join. |
| [WidgetTree snapshots](../../src/core/widget_tree.rs#L4238), 4238–4269 | Existing previous/current records and collector are the canonical endpoint evidence; a reused numeric slot is not a current concrete owner. |

### Exact control fingerprints — SHA256

All named source files are current local afterimages, not claims about clean base source. This document changes none of them.

| Control file | SHA256 |
|---|---|
| PROJECT-ENTRY.md | `8f9e2e795c0e9fa9766805392a2c52ece421384994973a8cc7559cb13c815c45` |
| HAL002 Constitution | `8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db` |
| HAL002A Amendment Guidelines | `f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56` |
| HAL021 Animations | `9525070acf533edff216e610876b88d20fc7c88d73d5aa98f7518cce01a26e6b` |
| HAL042 Frame Loop | `6950bc5d9d4c17559a592b6ea756b7610e3059f55c4f4f4844f674a013d848c0` |
| HAL078 Layout Transitions | `153bac2c64b3bda964802b861988e814bd072c5ee4498ae7d86895a7b8a23416` |
| HAL078A Authorization | `3c97d2d9f869bae28810e6498ae1b9a994da8840a5cc825ae2a6828adc28554e` |
| HAL078B Conflict Law | `1c4dfa1fc11a861b84a12bbd82e594683eea4e6d22dcef22bd04cee548ec137b` |
| HAL145 Reflow Authority | `531d4d474acd6a389f90d50c37abd48cd0aad9ab331a0406bd6effd588dfda22` |
| HAL146 Temporal Ownership | `4b239f2f9db6e9ab9ded24e09c1f661ee2a3791478b3ea69e84f41c4f425a70a` |
| HAL147 Authorized Interpolation | `7d9ce03854f427fb60fd6bf741b6d67b116680295af63da30f7e6a08b5e4d8f2` |
| src/core/app.rs | `9c43153b870b0cc711ec931849f4283107ca4467219df49f20fb7706ddf9125e` |
| src/core/layout_transition.rs, including existing characterization | `ced15111567d0ce61dfe1bc9d044428171c956a2286389cd3339fe6886b407d0` |
| src/core/transition/transition_layer.rs | `933377d7e3b382dbab126e44fdc3b3c0c4a254b14c569782765c8328b6114671` |
| src/core/animation.rs | `ccbcf5a8c62e39bfc3ef1e4e30d6907ef9a7a25bdaded74216f0f297cb7aa083` |
| src/core/widget_tree.rs | `e7f84e6cd8743d4bd999e2a3e4c750d70818efbca47777d58dc0890547cb8488` |

## 3. Proposed literal HAL021 additions

### 3.1 Insert after ANIM-INV-2's current two paragraphs, before ANIM-INV-3

The following complete block is prospective normative text. The existing paragraphs remain verbatim.

> **ANIM-INV-2-LT — Sole engine-owned ordinary-layout-transition exception.** The preceding post-Update mutation prohibition has exactly one exception: Halcyon's existing framework HAL078 Stage2 owner may perform the operations below at one qualified post-layout admission cutoff. This does not grant post-layout capability to generic Timeline users or change any other handle's state, sample, lifetime or owner publication.
>
> **Closed principal and isolation.** A qualifying handle belongs exclusively to the engine's ordinary HAL078 transition registry for the exact current WidgetTree lifetime, logical identity and concrete mount, on that engine's Timeline. Its private owner proof must survive start, replacement and retirement. Neither the handle nor a start/cancel capability for it may be shared with Widget Update, application/domain code, custom-render participants, SDF/Image owners or renderer callbacks. A public handle number, candidate vector, TreeWidgetId, AnimationOwnerId or debug phase flag alone is not this proof. Calls claiming this exception outside the qualified engine owner/cutoff refuse before mutation; this exception creates no public permission API.
>
> **Unread-frame condition.** Before mutating a qualifying handle, the engine must prove that no earlier same-frame explicit value/status observation of it occurred or is reachable by an earlier consumer. This includes sample/get/is_active, internal cleanup/checkpoint reads and aggregate observations that expose its participation. Endpoint/identity metadata validation and the already-required single Timeline advance are not consumer observations. Unknown observation provenance, possible exposure to an earlier consumer or any earlier observation refuses the mutation; an absent denial log is not proof. No caller may erase a read marker, exempt its own read by name, or retrospectively invalidate an earlier observation. Private proof/storage is bounded by existing admitted handle storage and the current frame, never a history or second scheduler.
>
> **Cutoff and current evidence.** Admission occurs once per affected owner in the existing App post-layout HAL078 cutoff, after atomic final canonical Layout and the existing scroll-sync/availability nondeferred gate, before HAL147 pure interpolation and Paint. A complete current snapshot and exact live owner association must be authenticated. Whole-snapshot unavailability, partial/deferred layout or pending availability grants no mutation. Absence of one owner in a proved complete snapshot is distinct from absence of a complete snapshot. There is no second Layout, Timeline advance, clock, phase, generic callback or registration step. The later HAL266A custom-render preparation remains later and receives no Timeline access.
>
> **A — Retire obsolete intervals.** For each qualifying old HAL078 interval, if the current authoritative record for that same live owner is absent or its rectangle differs bit-for-bit from the stored to_rect, the engine shall explicitly cancel that exact Timeline handle and remove only that interval from ActiveLayoutTransitions before interpolation. Missing/retired/foreign mount identity cannot authenticate an old projection; a number reused by another owner cannot revive it. For this predicate bit identity means equality of the four stored f32 x/y/width/height bit patterns, without epsilon, rounding, clamping or visual-rect substitution. If the authenticated current endpoint is bit-identical, preserve the existing handle, descriptor, start timestamp and progress without restart. The validity pass is linear over existing active members and allocates no new storage.
>
> **B — Admit ordinary Stage2 binding.** A new/replacement interval may start only for actual previous/current canonical records of the same qualifying live owner, with from/to matching those records exactly, after mandatory HAL078A authorization, HAL078B conflict resolution and the current dirty-layout veto. Endpoint proof uses the actual records, never an interpolated prior visual value. Replacing an obsolete eligible interval cancels its exact old handle and admits a distinct non-wrapping new handle; denial never authorizes new binding or survival of obsolete endpoints. A still-current interval is a no-op, not a reason to restart. During pointer capture, A remains eligible under all these proofs but B is disabled: no newly bound layout transitions during capture. No widget, parent-containment, clipping or viewport heuristic is added.
>
> **Time, terminal state and immutable consumers.** Every permitted start/cancel uses only the frame timestamp already captured and advanced once under HAL042. A new numeric HAL078 progress handle samples exact from=0 in that frame; cancellation exposes exact Cancelled through the remainder of the frame under ANIM-INV-4/5 and retires only at the normal terminal boundary. Removing layout bookkeeping cannot turn Cancelled into early Missing. After this cutoff, HAL147 reads the settled immutable engine projection state; all other post-Update Timeline access remains read-only or forbidden as previously specified. Widget/application Update publications, canonical geometry, input/focus/capture/hit-test results and custom-render inputs are not rewritten. No old handle or retired owner is resurrected.
>
> **Refusal and scope.** Failed principal, endpoint, complete-snapshot, phase, observation or capacity proof supplies no exception. It neither legalizes the existing generic post-layout calls nor permits obsolete geometry to be claimed as current. Such a path fails owner S2 admission until a lawful source proof exists; this paragraph introduces no global output barrier, retry loop or alternate rendering mode. Timeline capacity/exhaustion and all generic handle semantics remain governed by HAL021. Nothing here admits HAL363/364 continuation, SDF production, Image-ID leasing, Plot GPU/control work, renderer preparation or general post-layout presentation mutation.

### 3.2 Insert in HAL021 §6 after the current paragraph ending “mutation from already-authorized inputs”

> **Ordinary HAL078 engine cutoff.** After final canonical Layout, and only after the existing nondeferred scroll-sync/availability gate, the closed owner may use ANIM-INV-2-LT to retire invalid old ordinary-layout intervals and conditionally bind admitted new ones at the existing HAL078 Stage2 point. This is the sole scoped exception to the preceding post-Update immutability statement: only the isolated, unread engine-private HAL078 handle/registry state may change. All state consumed from Widget Update remains immutable. The one captured time/advance, same-frame start, exact cancellation observation, earlier-read refusal and current-endpoint proofs in ANIM-INV-2-LT are mandatory. No generic animation lifecycle control is transferred to HAL147 or custom preparation. Pure projection, retained Paint, renderer preparation and submission follow without further mutation. A deferred or unauthenticated snapshot performs none of these operations.

## 4. Minimum dependent literal clauses — one adoption package

These are prospective insertions, not edits performed now. They are independent of the dormant paired paragraphs, whose status remains unchanged. HAL078A/B's pure resolver, denial rules and prohibition on observing animation progress are not amended.

| Controlling location | Exact insertion |
|---|---|
| HAL042 §3.2, after the current ordering list | “The existing post-layout HAL078 Stage2 cutoff may perform only the closed engine-owned operations admitted by HAL021 ANIM-INV-2-LT, after final Layout and successful existing nondeferred gating and before pure projection. It is not an additional phase, advance or generic mutation capability. All other ordering and immutable Widget Update publication remain unchanged.” |
| HAL042 §6.7, after its ordinary layout/scene contract and outside any Proposed scoped paragraph | “The ordinary HAL078 admission point is subject to HAL021 ANIM-INV-2-LT. Its complete-snapshot and unread isolated-handle proof precede any cancellation/binding. Custom-render preparation retains its existing later placement; no Timeline control is admitted there. Deferred preparation at the earlier scroll-sync/availability gate grants no HAL078 mutation.” |
| HAL078, new §5.1 after §5 | “Ordinary Stage2 start/replace/cancel and current-endpoint retirement use only the engine-private HAL021 ANIM-INV-2-LT cutoff. Final actual previous/current layout records, live identity, HAL078A/B admission and dirty-layout veto remain mandatory. A stale old interval is not retained merely because its new candidate was denied. A bit-identical current endpoint keeps its handle/progress. This adds no presentation continuation or change to canonical geometry, input or clipping.” |
| HAL145 §H, after the existing reflow-cancellation block and outside its Proposed scoped text | “INV-REFLOW-CANCELS-TRANSITION is enforced for ordinary HAL078 intervals by the current-endpoint retirement in HAL021 ANIM-INV-2-LT. That explicit engine-only exception, including its earlier-read and final-snapshot refusals, is the sole permission for the selected post-layout Timeline lifecycle operations. This reflow invariant alone grants no generic post-Update mutation, new time owner or continuation.” |
| HAL146 §E, after the existing exit rules and outside Proposed scoped text | “For ordinary HAL078, exit from an obsolete interval and conditional entry to a newly admitted one occur only through HAL021 ANIM-INV-2-LT. A matching current interval keeps its original time/progress. Ending layout bookkeeping preserves Timeline's frame-wide Cancelled observation. No terminated owner/interval survives by numeric identity, and no Widget Update consumer may observe mixed states.” |
| HAL147 §A, after the paragraph assigning lifecycle to HAL021 | “HAL021 ANIM-INV-2-LT alone permits the closed ordinary HAL078 engine admission before this SPEC's pure projection. HAL147 gains no start/cancel/advance authority. Its interpolation consumes only the resulting settled engine state; all generic handle lifecycle remains with HAL021 and its unchanged prohibition outside that lane.” |

No other binding text is replaced. In particular, the packet neither activates the Proposed HAL021 §2.3/§6 continuation text nor changes HAL078A/B, HAL266A Pending, material/Image/Plot authority, HAL354 retained ownership or HAL359 order. The new explicit parent exception and these crossreferences must be admitted together; adding stale cleanup alone leaves the existing Stage2 conflict unresolved.

## 5. Ordered contract and unresolved source gates

1. Existing HAL042 captures time and advances Timeline once; routing/Widget Update retain their existing generic lifecycle permissions and immutable owner publication.
2. Final Layout commits actual canonical records atomically. The existing deferred/availability return is resolved first. No complete authoritative snapshot means no exception; a missing record in a complete snapshot remains eligible evidence for A.
3. The same existing engine cutoff proves the private principal, current tree/mount/records and unread-frame isolation. HAL078A/B resolution remains a pure geometry/identity filter with no Timeline progress access.
4. Operation A retires invalid old intervals even during capture; matching intervals survive identically. Operation B may bind only surviving, clean, actual-record candidates when capture is absent. No other state or Timeline entries change.
5. Pure HAL147 interpolation reads settled private progress; current retained Paint consumes its visual projection. HAL266A, rendering and presentation keep their current ownership and placement. Existing active-animation frame demand continues; this exception creates no independent wake, scheduler or additional frame.

**Concrete unresolved S2 gates:**

- Current cleanup at app.rs:7002 calls is_active before Layout; geometry checkpoints at app.rs:2608 can do likewise. These are earlier observations under the selected strict condition, not grandfathered exceptions. Any earlier aggregate query exposing a qualifying handle must also be audited. S2 cannot pass P1/P4 by retaining such reads and simply disabling the phase assertion. This document does not select a new phase, exempt internal readers or authorize an input-policy change to hide them; the source plan must prove the required isolation or return a precise blocker.
- Current public LayoutTransitionState.handle/get and generic owner-less start do not establish the closed principal. The canonical App-owned handle lane needs private lifecycle/observation qualification; no public flag or cloned handle may emulate it. Existing logical identity, concrete mount and finite Timeline storage remain the owners, not a new global registry.
- Literal bit identity above is stricter than the [current collector's Rust RectF PartialEq](../../src/core/layout_transition.rs#L1828) for signed zero. This is disclosed prospective text, not a claim that current comparison is bitwise. JC's package decision includes that predicate. Fresh endpoints still come directly from actual records; unknown/invalid records refuse rather than exploiting NaN or rounded equality.
- The selected “nondeferred” point is the existing return at app.rs:3177–3190. Later HAL266A preparation currently follows interpolation, so it cannot be moved before the cutoff or treated as an already-completed prerequisite by this proposal.
- Read-refused or owner-unqualified execution must not be described as a successful repaired frame. No source, native, performance or visual acceptance follows from adopting text; the finite tests below must establish it.

## 6. Finite S2 proof — not executed by this document

The previous characterization's focused 1/1 and owner 54/54 are predecessor evidence only. They prove existing behavior, not this exception or a repaired native frame.

| Proof | Required outcome |
|---|---|
| P1 Stale source interval | Reuse the real mounted disabled Button 16→24 compact/wide handle, then next 1504/1024/800 resize. After qualified cutoff the old handle is Cancelled and absent from the visual map, fresh Button remains ParentTransitioning-denied, canonical inset is 8px and parent interior remains canonical. No waiting for t=1. |
| P2 Snapshot/refusal | Partial/deferred Layout, pending availability and wholly unavailable snapshot cause no mutation. A proved complete snapshot distinguishes an absent owner; no fake empty snapshot cancels valid intervals. |
| P3 Stable interval | Across ordinary ticks with bit-identical target, preserve exact handle ID, descriptor/start time and continuing progress; no blanket cancellation or restart. |
| P4 Phase isolation/start | A legitimate fresh Stage2 handle starts at the existing frame timestamp and reads exact progress 0. Generic Widget/app samples and Update publications are unchanged. Deliberately introduce an earlier value/status/participation read: closed-lane mutation must refuse, including current cleanup/checkpoint paths. |
| P5 Replacement/denial | Current-record replacement cancels only its obsolete old handle and admits a new one after resolver/dirty veto. Authorization/conflict/dirty denial never binds a new handle or retains an invalid projection; unbound/public calls lack permission. |
| P6 Owner regression | Disabled, pressed and independent focus semantics remain; separate Plot/image/scroll owners and current retained output remain unchanged. No SDF or lease operation enters the exception. |
| P7 Exact terminal | The private owner observes AnimationSample::Cancelled for the rest of the cancellation frame, followed only at the existing terminal boundary by Missing. Removing ActiveLayoutTransitions bookkeeping does not remove Timeline observation early. |
| P8 Capture | During capture, no new Stage2 binding; eligible stale old interval still retires before projection, while a matching interval is preserved. Earlier-observed handles refuse under the same rule; capture cannot revive a retired interval. |
| P9 Owner loss | Missing/retired node or mount and equal numeric identity in another lifetime cannot authenticate an old projection or new binding. No reuse/resurrection; any cancellation still needs the closed unread owner proof. |
| P10 Inactive | With HAL078 inactive, no new owner/handle/storage, scan beyond the existing empty cutoff, tick, scheduler or GPU work. |
| P11 Framework/native | Run the existing layout_transition owner baseline 54/54 plus focused new/updated cases, existing HAL021/145/146 owners and package check. Use the existing owned HAL AppKit/Metal fixture only where its actual lawful capability permits: demonstrate current geometry/handle/output, preserving existing controls. Source/headless success is not native success. |
| P12 Product follow-up | Only after the admitted and proven HAL source S2, independently authorized consumer work reruns the unchanged-product capture reproduction and compares the historical baseline. The framework result alone supplies no exact AppFrame/capture join, physical-input, or appearance acceptance. |

Current proof owners: [layout_transition.rs tests](../../src/core/layout_transition.rs#L2138), [Timeline contract tests](../../tests/animation_timeline_contract.rs), [retained/App tests](../../src/tests/retained_value_updates.rs) and [native App fixture](../../tests/app_frame_realization_native.rs). Required adapter/output refusal remains real failure; an unavailable native seam is explicitly unproved. No new diagnostic stamp, runtime mode or public instrumentation is admitted.

## 7. Exact JC decision and documentary closure

**Prospective decision text:** “I approve as one subordinate technical package the exact HAL021 ANIM-INV-2-LT addition and §6 companion in §3 of this proposal, together with the six dependent HAL042/HAL078/HAL145/HAL146/HAL147 insertions in §4. The exception is restricted to the closed unread engine-owned ordinary HAL078 cutoff and its stated endpoint predicate/refusals. No other Timeline mutation phase, presentation continuation, containment policy or consumer capability is admitted. Materialize these controlling clauses before any separately authorized Halcyon S2; this approval alone supplies no implementation or native/product acceptance.”

JC must explicitly approve or reject that package. No part is adopted by task receipt, document creation, Primary source review, prior debug behavior or the existing 54 passing tests. S2 requires its own exact source authorization after admission and must close the concrete isolation gates, rather than silently weaken them.

**This unit's boundary:** one new inactive proposal, source-qualified links/fingerprints and exact documentary readback. Zero altered runtime or test bytes; no tests, build, native window, Metal/SCK capture, Cargo, changelog, binding SPEC or external application modification. Source-level correction, actual native output and JC physical/visual acceptance remain separate subsequent results.
