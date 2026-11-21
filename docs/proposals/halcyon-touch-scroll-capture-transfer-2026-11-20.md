# Touch Scroll: Transfer of an Unfinished Button Press

Status: Historical reviewed design source; adopted and superseded by [SPEC-HAL-396](../specs/SPEC-HAL-396-Touch-Content-Scrolling.md).

The preserved body below records the Candidate-stage rework and audit. Its former Candidate status, non-adoption statements and remaining-recognition gate are historical. SPEC-HAL-396 is the sole active implementation authority following JC's implementation mandate; this file is not a second normative owner.
Date: 2026-11-20.
Scope: The engine-owned transfer of one existing touch press from Button to ScrollArea.

## Pre-Flight

- Objective: Rework the proposed transfer rule so the armed/disarmed source state, successful transition, refusal outcome and protected existing winner are explicit and reviewable.
- Standing objective: Finger scrolling of the existing Halcyon ScrollArea in the external application Early Access WASM consumer, preserving taps and existing input. This document resolves one prerequisite contract; it is not delivery of working touch scrolling.
- Current role and delegation: Daedalus authors and verifies the contract. JC requested a control audit and then rework. That request authorizes this candidate document, not adoption.
- Continuation disposition: Complete this candidate and its counterexample review. Runtime use of the new transfer requires explicit adoption and a separately accepted recognition contract; preserve the existing Halcyon Actual ownership.
- Mandatory startup and authority entry chain completed: Common Work Doctrine and PRE-FLIGHT; PROJECT-ENTRY; HAL-002/002A; the affected HAL-112, HAL-128 and HAL-131A clauses; applicable PM-000/002/003/018 and advisory DESIGN-INTELLIGENCE were read during this work. Reuse unchanged qualified evidence.
- Governing authority and status: HAL-002 Foundational; HAL-002A Permanent; HAL-112 Design - Approved; HAL-128 Implemented; HAL-131A Binding / Locked. JC's rework request governs authorship of this candidate only.
- Authority change, if any: None while Candidate. Section 1 defines the exact proposed exception and its preservation boundaries.
- Target layer and existing state verified: Halcyon 0.263.0-beta; Button retains its pointer after first-exit disarming; the router resolves a gesture before acquiring capture; complete pointer cancellation clears the session.
- Owned mechanisms and files: This document only. Existing future runtime owners are InputFusion, EventRouter, GestureRegistry, PointerCaptureManager and the existing Button/ScrollArea widgets.
- Named invariants: Same qualified physical press; one gesture winner and capture owner; first-exit disarming remains permanent; no false scroll start; local former-owner cancellation; independent input preservation.
- Forbidden behavior: Gesture capture stealing, a second router or allocator, fake mouse/wheel input, whole-session teardown during successful transfer, implicit focus changes, cross-widget references and callbacks into destroyed mounts.
- Existing mechanisms inspected and reuse decision: Reuse the canonical qualified input route, registry arbitration, per-pointer capture, capture-owner cancellation hook and narrow paint invalidation. This candidate introduces no alternative input framework.
- Relevant external or dependent boundaries: Native and WASM share the semantic rule. Browser ingress and physical device evidence remain separate. external application publication, backend and origin are outside this document.
- Test ownership and placement: The existing public input/router fixture owner is tests/gesture_cancellation_stage4.rs. Section 6 specifies future acceptance cases without adding a new harness.
- Exact runnable verification commands and expected proof: `read docs/proposals/halcyon-touch-scroll-capture-transfer-2026-11-20.md 1 320` must return this complete candidate. Review sections 2-5 against the section 6 traces. Runtime test execution is N/A for this documentation-only change.
- Output or artifact completeness boundary: One complete candidate with explicit success, refusal and terminal behavior. Documentation review does not establish runtime or device success.
- SemVer and changelog impact: N/A; this candidate does not change supported runtime behavior.
- Source preservation, destructive and external effects: Create this exact previously absent document. Preserve all existing files. No destructive or external effect.
- Out of scope: Pan recognition thresholds, axis selection, initial displacement, nested-target selection, multi-contact gesture policy, inertia, other widget admission and runtime implementation.

## Halcyon Pre-Flight

- Governing SPEC and read status: The affected accepted clauses and current owners listed above were inspected; this candidate is subordinate to HAL-002/002A.
- Widget policy: HAL-112 Button activation and first-exit disarming remain intact. No display-only widget gains input.
- Interaction added and policy authority: Proposed engine permission to end a Button's unfinished press capture and begin the selected touch-scroll gesture for the same press. No permission exists from this candidate alone.
- Applicable FORBID rules: No capture stealing from a winning gesture; no cross-domain or overlay escape; no synthetic input; no direct cross-widget mutation; no hidden state or second gesture authority.
- Existing framework mechanism inspected: ButtonPointerActivation, Button::on_pointer_capture_cancel, EventRouter arbitration and cancellation, GestureRegistry, PointerCaptureManager and ScrollArea input.
- Reinvention risk: Extend the existing owners after adoption. Do not treat Draft HAL-079 as adopted or build a parallel arena.
- Demo/example compliance: N/A; no demo or native interaction is changed.

## 1. Authority and exact scope

The following is proposed normative text. It becomes binding only through explicit
adoption in a new SPEC, as required by locked HAL-131A. This file does not modify
the statuses or text of existing SPECs.

The exception applies only to an existing HAL-112 Button press for
`PointerType::Touch`, before any gesture has won for that physical press. It
allows the engine to cancel that Button's press ownership and give the same
contact to an eligible ScrollArea candidate selected by the canonical arbiter.

For HAL-112's scoped contact activation and capture stability, successful
transfer is an additional engine-owned cancellation of the Button's press.
For HAL-128, it is a narrowly defined transition from press capture to the first
winning gesture, not permission to replace an already winning gesture.
HAL-131A G.5's exclusive scroll authority and explicit termination remain intact.

No other control, pointer type, capture purpose or authority domain is admitted
by this exception. HAL-002/002A, ordinary taps, keyboard input, mouse input,
scrollbar dragging, existing gesture priorities and existing cancellation
contracts retain their authority.

## 2. Exact terms and admission conditions

An **unfinished Button press** is the Button's still-owned interaction for the
qualified physical press. It lasts until the matching routed release, terminal
cancellation, or this successful transfer. It includes both activation-eligible
and first-exit-disarmed states. A visual pressed flag is not ownership evidence;
a disarmed press MUST NOT regain activation eligibility.

An **already winning gesture** is the session's recorded
`GestureRegistry::committed_candidate`, for which `is_committed` is true.
The arbiter's tentative choice of a candidate during admission does not set
this state. Pointer Down, possession of press capture and candidate recognition
are not a recorded winning gesture.

A **selected ScrollArea** is a live mounted owner of an eligible, registered
touch-scroll candidate selected by the existing arbiter for this same qualified
press. Recognition and target selection require their own accepted contract;
this document supplies neither.

Immediately before transfer, the existing engine owner MUST establish all of
the following from current qualified routing state:

1. The routed input belongs to the same window, interaction domain, PointerId,
   immutable physical press and gesture session as the Button's unfinished press.
2. The current capture belongs to that live Button mount for that press, whether
   armed or disarmed. Hard capture alone does not prove this role.
3. There is no already winning gesture for the session.
4. The selected live ScrollArea candidate belongs to the same session and
   admitted interaction domain/overlay. It has satisfied the applicable accepted
   recognition, priority and exclusive scroll-authority conditions.
5. No semantic terminal has retired this press. Both mounted owners still pass
   their governing input-availability and lifecycle checks. These checks do not
   test whether the Button's press is activation-eligible: its armed/disarmed
   state is explicitly not a condition for transfer admission.

A future raw release already observed during input batching is not semantic
terminal delivery and MUST NOT invalidate earlier qualified movement.
A failed condition is refusal, not permission to select a fallback or bypass
the current owner.

## 3. Successful transfer

The canonical engine owner performs one synchronous transition within the
existing legal input phases. Validation and all fallible admission precede
changes to Button activation, capture, the registry winner or other candidates.
No application callback, routed input or deferred tree mutation may interleave
inside this transition.

The successful transition establishes the following before the ScrollArea's
start callback or any scroll update is permitted:

1. The original PointerId, immutable physical press and gesture session remain
   the same. No contact, session or synthetic Down is created.
2. The chosen ScrollArea is the session's sole winning gesture and the pointer's
   sole capture owner. A winner without its corresponding capture is forbidden.
3. The former Button receives exactly one capture-owner cancellation notification
   for that press, after its capture has been revoked. Its press ownership is
   cleared and cannot activate on the later physical release. This applies even
   when first exit had already disarmed activation.
4. Remaining gesture candidates are settled through the existing arbiter's loser
   lifecycle. The Button's capture-owner cancellation does not depend on the
   Button having been a registered gesture candidate.
5. Changed Button presentation receives its narrow paint invalidation before
   retained reuse. Independent keyboard activation and focus remain unchanged.

Engine capture and registry state MUST be consistent before lifecycle
notifications observe the transition. Lifecycle callbacks may settle only their
own state under the existing contract; they cannot recapture, change another
widget, or emit an application activation. Cleanup qualified to the former
Button MUST NOT release capture now owned by ScrollArea.

The start callback is delivered once, after the former press is cancelled and
while the selected ScrollArea is still the live winning capture owner. A stale
or duplicate request cannot repeat the transfer or the callback.

This operation is not TouchCancel, PointerUp, a keyboard blur, or complete
pointer-session cancellation. In particular, the existing full-session teardown
must not be used to cancel only the Button's press.

## 4. Refusal and terminal precedence

For refusal before the transition, with the original press still valid:

- The original Button retains capture and its exact armed/disarmed press state.
- No new winning gesture is installed; existing candidates are retained.
- Neither owner receives a transfer lifecycle notification. No scroll start,
  offset change or Button activation is emitted by the refused transfer.
- The existing resolver may consume only the batch of intents it already took
  for this attempt. Refusal adds no automatic retry, replay or fallback selection.
  Any later intent must be newly admitted by the governing recognition contract.

A refusal MUST NOT cancel the Button first and then try to restore its press.
It MUST NOT leave the selected ScrollArea recorded as a winner without capture.

Actual routed cancellation, disable, removal, overlay takeover or other admitted
terminal lifecycle keeps its existing authority. A retired press is not preserved
or resurrected merely to satisfy the refusal rule.

After a successful transfer, a later admitted terminal acts on the current owner
through the existing lifecycle. It is not retroactive transfer refusal and MUST
NOT re-arm or restore the old Button press. If current ownership/liveness is lost
before the start callback, no callback is delivered to a stale owner; normal
qualified teardown applies, without a replacement winner.

## 5. Isolation and termination

Ordinary matching Up ends the current ScrollArea interaction through its existing
release contract. Native Cancel and other admitted cancellations use their
existing terminal semantics, including the applicable scroll-state rollback.
No synthetic release is sent to the former Button. Repeated terminals cannot
activate that Button, repeat its transfer cancellation, or affect a newer press.

The transfer affects only the originating qualified press. It MUST NOT clear
another contact, the Mouse-only capture mirror, independent keyboard activation,
focus, or an independent scroll authority. Reaching a scroll boundary does not
transfer ownership to an ancestor. Initial selection of a nested ScrollArea and
admission of simultaneous scroll contacts are outside this exception.

## 6. Acceptance cases and evidence boundary

Use the real qualified RawInputEvent::Touch -> InputFusion -> EventRouter path
with a mounted Button and ScrollArea in the existing public fixture owner.
Do not seed a winner or bypass admission to claim normal-path success.

| Case | Required result |
| --- | --- |
| Recognition while Button remains armed | One transfer; unchanged press/session identity; Button cannot click; ScrollArea owns capture and the winning gesture before its one start callback. |
| First exit disarms Button before recognition | The same transfer remains admissible; no re-arming is needed or permitted. |
| Refused transfer with a still-valid owner | Original capture and exact press state survive; no new winner, loser cancellation, scroll start or offset update. Observe the actual refusal boundary. |
| Gesture already has a winner | That winner and capture remain unchanged; no Button exception can replace them. |
| Cleanup of the former owner | Cleanup cannot release ScrollArea's capture or affect another contact; changed Button paint is invalidated. |
| Up, Cancel and repeated terminal after success | The current interaction settles once under the existing terminal contract; no old Button click, repeated transfer or stale capture. |
| Independent contact and keyboard input | Their established ownership and activation behavior remain intact. |
| Qualified movement followed by an already-ingested future Up | Routing order remains authoritative; future raw observation does not discard the earlier valid movement. |

These are requirements for later implementation qualification, not executed test
results. This candidate rework changes no runtime source and establishes no WASM,
browser or physical-device success.

## 7. Review closure and remaining recognition contract

The rework resolves the three control-audit findings: unfinished press includes
the disarmed owner; winner/capture success and pre-transition refusal are explicit;
and an already winning gesture is defined by the recorded GestureRegistry state.

The control review also separated tentative arbiter selection from that recorded
state, and widget input availability from the Button press's activation eligibility.
No remaining ownership contradiction was identified within this narrow rule.
Candidate status is unchanged; this is a document review, not runtime qualification.

The scope remains the capture transition. Touch threshold, axis selection,
initial displacement, nested-target selection, multi-contact recognition and
inertia are not selected or implicitly authorized here. Those choices need
accepted authority before a complete touch-scroll implementation task can run.

## Sources

- [HAL-002](../specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md), ownership and phase boundaries.
- [HAL-002A](../specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md), preservation of permanent invariants.
- [HAL-112](../specs/SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md), scoped contact activation and pointer capture stability.
- [HAL-128](../specs/SPEC-HAL-128-Pointer-Capture-and-Gesture-Arbitration.md), qualified press identity, arbitration, capture and cancellation.
- [HAL-131A](../specs/SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md), locked status and exclusive scroll authority.
- [PM-018](../specs/SPEC-PM-018-Semantic-Mutation-Without-Retained-Paint-Invalidation.md), local retained-paint invalidation.
- [Button](../../src/widgets/button.rs), ButtonPointerActivation and on_pointer_capture_cancel.
- [EventRouter](../../src/core/event_router.rs), gesture resolution, capture-owner cancellation and complete session teardown.
- [Capture and registry](../../src/core/event/mod.rs), current capture representation and exclusive request behavior.
