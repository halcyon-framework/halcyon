# SPEC-HAL-361: App Frame Realization Observation

**Author:** JC
**Status:** Adopted / Binding
**Date:** 2026-09-15
**Owner:** Core / canonical application frame orchestration
**Runtime scope:** `App::run`
**Extends:** SPEC-HAL-266A, SPEC-HAL-354, SPEC-HAL-360
**Depends on:** SPEC-HAL-002, SPEC-HAL-084, SPEC-HAL-163, SPEC-HAL-295A, SPEC-HAL-359
**Adoption authority:** Daedalus selection in Halcyon coordination session
`coord_5ee89830d7b3581e`, m000019, following the source audit in m000018.

## Pre-Flight

- Objective: associate an ordinary application's custom-render preparation with
  the exact surface text preparation and subsequent output of canonical `App::run`.
- Mandatory startup and authority entry chain completed: `AGENTS.md`,
  `PRE-FLIGHT.md`, `docs/ENGINEERING.md`, `PROJECT-ENTRY.md`, Constitution 002 and
  amendment guidelines 002A; governing 084, 163, 266A, 295A, 354, 355, 359, 360;
  relevant 018, 161, 162, 317 and 317A observation/lifecycle contracts inspected.
- Governing authority and status: this adopted core/application contract;
  inherited contracts retain their exact statuses. 018, 317 and 317A remain Draft.
- Authority change: one additive application observation contract; no renderer,
  widget-interaction, agent-channel or consumer-domain authority transfer.
- Target layer and existing state verified: `core/app.rs` canonical preparation,
  compile, render and submit/present sequence at `e946ae95`.
- Owned mechanisms and files: App configuration/context, a core receipt module,
  attempt identity in existing custom-preparation metrics, focused tests, this
  SPEC, manifest/lockfile and changelog.
- Named invariants: ATTEMPT, EXACT-SURFACE, PREPARATION, OUTPUT, PUBLICATION,
  LATEST, ABSENCE and AUTHORITY below.
- Forbidden behavior: false output/completion claims, cross-attempt association,
  private binding exposure, renderer-phase callbacks, semantic mutation and
  unbounded engine receipt history.
- Existing mechanisms inspected and reuse decision: retain HAL-360 text results,
  compositor ordering, HAL-266A participant dispatch, and existing renderer
  submission. Draft `FrameRendered` is insufficient and remains unchanged.
- Relevant external boundaries: applications retain their own candidate meaning;
  Halcyon supplies only mechanical immutable association.
- Test ownership and placement: core receipt tests, existing custom preparation
  and HAL-360 renderer tests, an external ordinary `App::run` native probe.
- Exact verification through Grip: the check action in
  `verify package halcyon test frame_realization check`, then
  `verify package halcyon test frame_realization`,
  `verify package halcyon test custom_render_preparation`,
  `verify package halcyon test complete_text_realization`, followed by
  `verify package halcyon test`. The native probe separately proves the
  canonical public consumer path. Results and limitations are recorded below.
- Completeness boundary: public immutable receipts and candidate association,
  canonical wiring, bounded retention, focused proof and an owned verified commit.
- SemVer/changelog: public capability and preparation-metrics field require
  `0.199.0-beta`, synchronized manifest/lockfile and newest changelog entry.
- Git/external effects: exact owned commit; no push, reset or clean.
- Out of scope: HAL-360's nine accepted aggregate failures, HAL-040 recovery,
  staging infrastructure, `OVERNIGHT-AUDIT.md`, draft runtime and agent contracts.

## Halcyon Pre-Flight

- Governing SPEC and read status: authority chain above completed before edits.
- Widget policy: N/A, generic core observation and existing preparation capability.
- Interaction added and policy authority: none.
- Applicable FORBID rules: HAL-002 phase/ownership law, HAL-295A renderer privacy,
  HAL-266A semantic-mutation and target-isolation prohibitions, HAL-354 cross-phase
  mutation/retention prohibitions, HAL-360 preparation/output distinction.
- Existing framework mechanism inspected: `ScreenFrameContext`, `AppContext`,
  `Screen::flush_pending_actions`, `CustomRenderTargetMetrics`, private preparation
  bindings, `MultiTargetDrawPlan`, `render_multi`, `submit_and_present`.
- Reinvention risk: reuse those owners; add neither a scheduler nor an event bus.
- Demo/example compliance: generic proof only; no Escape handling or new interaction.

## 1. Attempt Identity

**INV-361-ATTEMPT:** Canonical App orchestration mints one opaque
`AppFrameAttemptId` at the start of each render attempt before custom preparation.
Its sequence is strictly increasing and cannot wrap. It is scoped to one
application run, distinct from renderer `FrameEpoch`. Different application runs
cannot yield equal attempt identities. Identity exhaustion fails before reuse.

The ID accompanies the existing immutable per-target preparation metrics. A
consumer may retain `{attempt_id, SurfaceId}` beside its own candidate. This
neither changes the candidate nor certifies publication, Compile or output.
Noncanonical preparation has no App attempt ID; it cannot fabricate one.

A candidate associated with attempt N matches only a receipt for N and its exact
SurfaceId. N-1 and N+1 cannot certify it. Sequence gaps disclose skipped
observations; they do not identify why the consumer missed an attempt.

Renderer-wide Compile identity remains private. Direct renderer users retain
HAL-360's APIs and its same-epoch supersession checks unchanged.

## 2. Immutable Receipt

**INV-361-EXACT-SURFACE:** Each snapshot contains its exact attempt ID and one
record per surface in the attempt's compositor order. Each record contains:

- the exact `SurfaceId`;
- an optional copy of the compiled plan's HAL-360 `SurfaceTextRealization`;
- `output_produced`;
- `submitted`; and
- `presented_called`.

The snapshot explicitly distinguishes successful Compile from no targets,
Compile failure, unchanged scene and deferred layout. A skipped or unavailable
Compile has no text result and all output flags false. A surface with a valid
empty scene may have HAL-360 Complete with zero counts.

**INV-361-PREPARATION:** A present text result is copied from the exact compiled
plan before it is consumed. Its FrameEpoch and typed Complete/Unavailable result
are preserved. It grants no persistent glyph/resource validity and no GPU or
display completion guarantee.

**INV-361-OUTPUT:** `output_produced` is true only for an actual output returned
by `render_multi` for that surface. `submitted` means the existing Queue
submission was issued for that output. `presented_called` means that output's
`SurfaceTexture::present` call was issued. Neither flag claims GPU completion or
display completion. Missing/incomplete text cannot coexist with true output
flags. A Complete surface that fails acquisition or encoding retains its
preparation result with all output flags false. Surfaces remain independent.

Headless Compile evidence has no surface output, submit or present claim. This
contract does not admit headless surface acquisition or create a new renderer.

## 3. Publication and Observation

**INV-361-PUBLICATION:** Publish only after all returned outputs have passed
through the existing submit/present path and after the frame critical section
has ended. Deferred/unchanged attempts publish their explicit skip outcome.
Consumers observe through ordinary application callbacks/build boundaries or
their read-only observer handle. Publication never invokes widgets, re-enters
layout, changes application/domain state or triggers a new frame.

**INV-361-LATEST:** Observation is opt-in through `AppConfig` and provides a
cloneable latest-snapshot observer, also readable through `AppContext`. Startup
has no receipt. Each publication atomically replaces the prior immutable
snapshot. There is no event history, queue, acknowledgement or delivery guarantee
for intermediate attempts. The engine retains only its latest snapshot; a
consumer may explicitly retain immutable copies under its own bounded ownership.

**INV-361-ABSENCE:** Without an observer, the engine constructs no receipt vector
or shared observation storage. Attempt identity still accompanies canonical
custom preparation. No custom participant traversal or metrics construction is
added when the HAL-266A participant set is empty.

**INV-361-AUTHORITY:** The private target-bound presentation table, renderer
preparation identity, DrawPlan construction and surface selection remain private.
No new callback, semantic payload, persistent layout/glyph reference, domain
type, GPU handle, renderer ownership or private consumer access is introduced.
Draft agent `FrameRendered` retains its existing monitoring behavior and is not
an authority for this receipt.

**Proposed relationship to SPEC-HAL-363/364 (2026-10-05):** The paired
documents remain Proposed pending joint adoption. This annotation changes no
declared status, implemented scope or substantive law in this document.

SPEC-HAL-364 internal bounded group outcomes are separate from this opt-in,
latest-only public observer. Disabling observation does not disable internal
lifecycle reconciliation. Real AppFrameAttemptId, per-surface output/submission/
present-call meanings and post-execution publication remain unchanged. No new
receipt queue, callback, semantic re-entry, physical-display guarantee or
cross-surface atomicity is implied. Both inactive capabilities add no observer
or capture work.

## 4. Required Proof

1. Startup absence, opt-in access through AppConfig/AppContext and cloned handles.
2. Exact attempt delivered before preparation and matched only with that
   attempt/surface; later attempts and application runs cannot match old receipts.
3. Real HAL-360 Complete, typed Unavailable and empty-scene outcomes survive
   copying, with deterministic independent multi-surface records.
4. Actual canonical public `App::run` consumer observes native successful output
   only after submit/present, and incomplete text reports no output while another
   complete native surface still submits.
5. Complete preparation with no output remains Complete with all output flags
   false. Headless proof is explicitly Compile-only.
6. Compile skip/failure has no text-success claim; latest overwrite retains no
   internal history, held snapshots remain immutable, and sequence gaps are
   observable. No renderer callback into widgets or receipt-driven frame loop.
7. Existing custom-preparation and HAL-360 supersession proofs remain valid.

## 5. Implementation Evidence

Recorded on 2026-09-15 against `e946ae95`, with the `0.199.0-beta`
implementation applied, on macOS. The check action passed with zero errors and
55 warnings. Focused test results through Grip:

| Command | Result |
| --- | --- |
| `verify package halcyon test frame_realization` | 5 passed, 0 failed |
| `verify package halcyon test custom_render_preparation` | 15 passed, 0 failed |
| `verify package halcyon test complete_text_realization` | 6 passed, 0 failed |

These groups overlap. The new proofs cover startup absence, optional context
access, cloned observers, distinct application-run IDs, skipped attempt IDs,
immutable retained snapshots, release of overwritten engine history and explicit
Compile-unavailable outcomes. The retained-scene test observes two exact attempt
IDs at preparation while preserving one allocation and avoiding a second
layout/paint or visual invalidation.

The real renderer test copies Complete, typed Unavailable and empty-scene
Complete results in compositor order with their exact SurfaceId and FrameEpoch.
A subsequent Compile supersedes that plan; `render_multi` returns no outputs,
and the receipt retains its original preparation evidence with all output flags
false. This is headless Compile and pre-acquisition refusal evidence. It does
not simulate native acquisition failure, GPU completion or presentation.

### 5.1 Public native application proof

`tests/app_frame_realization_native.rs` is a separate integration executable
using public application, widget and custom-render APIs. It builds in ordinary
test runs but opens native windows only when invoked with `--run-native`.
Its ordinary `Screen::flush_pending_actions` callback reads both AppContext and
the configured observer handle, checks that they expose the same immutable
snapshot, and matches the candidate's exact preparation attempt and surface.

The final executable was built through Grip with
`verify package halcyon test app_frame_realization_native timeout 900 detach-after 1`.
That filtered invocation executes zero ordinary tests and explicitly skips the
native probe; it is build evidence only. The following command was then executed
from the repository root and exited successfully:

```sh
python3 -c 'import subprocess, sys; sys.exit(subprocess.run(["target/debug/deps/app_frame_realization_native-72c09ea454037279", "--run-native"], timeout=45).returncode)'
```

| Candidate | Attempt sequence | Primary result and output | Second surface |
| --- | ---: | --- | --- |
| 0 | 1 | Complete; output/submit/present-call true | Complete; all three true |
| 1 | 2 | MissingGlyph; output/submit/present-call false | Complete; all three true |
| 2 | 3 | Complete; output/submit/present-call true | Complete; all three true |

The probe retains the first snapshot and verifies that later attempts cannot
match it and do not change it. The canonical publication assertion requires
the frame critical section to have ended. The probe certifies submit/present
calls for these native attempts; it does not certify GPU/display completion,
other platforms or HAL-040 acquisition-backpressure recovery.

### 5.2 Broader verification and inherited limits

`verify package halcyon test timeout 900 detach-after 1` completed with **2024
passed and nine failed** in the library. The aggregate remains red and the
library failure prevented subsequent integration-test execution in that run.
The failed names and reasons match the inherited record in
SPEC-HAL-360 sections 6.1 and 6.2: four SPEC088 layout-epoch fixtures, two
ListView paint-phase fixtures, two market-detail animation expectations and
the staging high-water assertion. The staging comparison was 45600 versus
32832 in this run. No new failed test was reported.

The HAL-360 source-based debt classification and its missing clean executable
baseline remain unchanged. Neither this native consumer proof nor the focused
receipt tests establish HAL-040 stabilization/recovery. The failing fixtures,
their guard/state owners and staging lifecycle are unchanged. The unrelated
`docs/OVERNIGHT-AUDIT.md` is preserved outside this unit.
