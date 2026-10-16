# SPEC-HAL-368: Zero-Area Target Output Eligibility

**Status:** Proposed — inactive; requires Daedalus/JC acceptance.
**Author:** JC (direct assignment); Codex prepares the proposal for Daedalus review.
**Date:** 2026-10-16
**Proposed reopening:** SPEC-HAL-081B closure and the relation of INV-P2-007
to output eligibility for a genuinely zero-area physical target only.

## Pre-Flight

- Objective: propose the narrow zero-area exception requested by Daedalus;
  do not activate it or mutate the dependent runtime path.
- Mandatory startup and authority entry chain completed: retained full reading;
  live startup/Git and unchanged AGENTS, PRE-FLIGHT, ENGINEERING, PROJECT-ENTRY,
  Constitution/002A hashes rebound; HAL-081B read completely. PM-000 and relevant
  rendering/coordinate-contract PM sources checked; no geometry migration is proposed.
- Governing authority and status: Constitution/002A supreme; HAL-081B CLOSED,
  including lines 11–16 and INV-P2-007; HAL-024 Layer E accepted within its scope.
  PROJECT-ENTRY declares no separate accepted-authority index.
- Authority change, if any: proposed explicit reopening below; none until accepted.
- Target layer and existing state verified: `master`,
  `5a2d832d04b8b51b520d80e8220cd12d1809894e`, `0.216.0-beta`; tracked tree/index
  clean before this draft, unrelated untracked `.codex/` preserved.
- Owned mechanisms and files: this new SPEC and HAL-024's implementation-status
  correction only; no code, HAL-081B text or other contract changes.
- Named invariants: INV-P2-007, INV-P2-001–006, compositor snapshot/order authority,
  renderer configuration ownership and acquisition RAII.
- Forbidden behavior: hide/remove base, invent positive extents, bypass the
  compositor, generalize this exception or treat passing tests as authority.
- Existing mechanisms inspected and reuse decision: App's physical-size intake,
  render-target observed/configured extents and ordered Compile/submission remain
  owners; no new compositor, renderer, scheduler or general eligibility API.
- Relevant external or dependent boundaries: HAL-018 startup reveal, HAL-024
  scale settlement and existing target/resource readiness retain their owners.
- Test ownership and placement: existing App scale inline tests and
  `src/tests/renderer_z_order.rs`; no new tests in this documentation unit.
- Exact runnable verification commands and expected proof:
  `git diff --check -- docs/specs/SPEC-HAL-368-Zero-Area-Target-Output-Eligibility.md docs/specs/SPEC-HAL-024-Coordinate-Model.md` must report no whitespace errors;
  review complete owned source and links before the signed local commit.
- Output or artifact completeness boundary: an inactive, source-backed proposal
  and exact acceptance decision; zero-area runtime mutation remains held.
- SemVer and changelog impact: none; documentation proposal changes no runtime API.
- Git, history-rewrite, destructive, and external effects: ordinary signed local
  documentation commit and authorized report to Daedalus; no push/history rewrite.
- Out of scope: positive-area readiness changes, target-loss recovery, dedicated
  loop transport, widget/input/IME behavior, Trainer, assets and unrelated SPECs.

## Halcyon Pre-Flight

- Governing SPEC and read status: Constitution/002A retained and rebound;
  complete closed HAL-081B and live dependent HAL-024 clauses reviewed.
- Widget policy or N/A: N/A; no widget behavior or sizing is proposed.
- Interaction added and policy authority: none.
- Applicable FORBID rules: HAL-081B closure, immutable scene keys and compositor
  ordering; no compositor geometry authorship or hit testing.
- Existing framework mechanism inspected: source owners listed in section 1.
- Reinvention risk: extend only the existing target output boundary after acceptance.
- Demo/example compliance: no demo, native UI launch or asset changes in this unit.

## 1. Exact authority gap and current evidence

[HAL-081B](SPEC-HAL-081B-Multi-Surface-Compositor.md) is **CLOSED**. Its lines
11–16 require a new SPEC explicitly reopening
the affected area; adopted HAL-030A reopens only queue-depth configuration.
HAL-081B section 4.3 orders iteration over visible surfaces, and INV-P2-007 at
line 309 requires the base (`scene_key = 1`) always present and Visible.
HAL-024 does not reopen this closure. Retaining the base's Visible flag alone
does not authorize a new rule excluding its target output.

At the baseline commit above, the following code already exists. It is
implementation evidence, **not accepted authority for this exception**:

| Owner at baseline | Evidence |
|---|---|
| `src/renderer/render_target.rs:180–182,371–391,418–419` | Observed physical extent is distinct from configured extent; zero makes a registered target output-inactive and acquisition rejects it. |
| `src/renderer/wgpu_renderer.rs:5909–5913,6029–6038` | Resize records zero and retires preparation; Compile filters inactive output while the compositor snapshot remains intact. |
| `src/core/app.rs:14660–14665,15428,15448` | App records zero-area inactivity and withholds that target's startup/custom preparation. |

HAL-081B SHA-256:
`08ccb71085bbbbcb9bb270fca9a91bf5bf2e6251205e57338d5757d3f445530b`.
Source hashes and bounded executed proof remain in the report for commit
`5a2d832d04b8b51b520d80e8220cd12d1809894e`; its green checks do not resolve
the closed-owner conflict. The existing combined inactive/deferred-primary test
also covers positive-area deferral; that part is outside this reopening.

## 2. Proposed narrow contract

**Only upon acceptance**, this SPEC explicitly reopens HAL-081B for the
following relation between INV-P2-007/section 4.3 and physical target output:

1. The base remains registered, present and Visible in the authoritative
   compositor snapshot, with the same identity, `scene_key = 1` and z order.
   No hide/remove/recreate operation substitutes for output inactivity.
2. An existing registered target is zero-area only when its current App-observed physical client
   width or height is zero. A minimized flag, stale GPU configuration, pending
   resources or failed acquisition does not establish zero-area state.
3. While that physical extent is zero, its target is ineligible to produce
   output. Skip its target-specific Compile descriptor/resource preparation,
   zero-sized GPU allocation/configuration, acquisition, encoding and submission.
   Record inactivity without reporting a successful output. Preserve retained
   identities and the last valid configuration without using its old extent as
   current geometry or inventing positive dimensions.
4. Independently valid child targets remain eligible through the existing
   compositor/DrawPlan/Compile/Execute route and in compositor-provided order.
   Base inactivity alone cannot suppress their attempts. Their existing resource,
   readiness and acquisition failures retain their ordinary disposition; this
   exception promises neither successful output nor atomic cross-window Present.
5. A current positive extent restores ordinary output eligibility after the
   existing renderer-owned configuration and compatible target preparation.
   Old zero-era or incompatible preparations cannot authorize successor output.
   The base identity, registration and scene key remain unchanged throughout.

This is an explicit zero-area exception to required visible-surface output
processing. It does not weaken the base presence/Visible requirement or amend
the text of INV-P2-007. Every unrelated HAL-081B invariant remains closed:
scene-key ownership/immutability, partitioned batching, ordered iteration,
configuration ownership, attachment sizing, acquisition RAII and phase/type
boundaries. HAL-081A and HAL-081C are not reopened.

Positive-area layout deferral, missing text/custom resources, Lost/Outdated/
Timeout and configuration mismatch are not zero-area exceptions. In particular,
the baseline `compile_multi_for_surfaces` ID subset and the nonzero mismatch
branch of `has_active_extent` cannot derive authority from this proposal.
HAL-018 startup reveal and HAL-024's scale/input/Capture contract are unchanged.

## 3. Compact functional acceptance after authority acceptance

Reuse the nearest existing target-owner proof, without pixel-test families:

- Observe a genuinely zero primary extent. Prove the base is still present and
  Visible with unchanged identity/scene key/z order, that no primary target
  descriptor/acquisition/output occurs, and that a valid secondary can compile
  and submit through the ordinary ordered path.
- Observe a positive primary extent. Prove normal configuration/preparation and
  output resume with the same base identity; an incompatible prior preparation
  cannot produce output. One zero/resume sequence is sufficient.

Current headless Compile evidence and the earlier positive-area native proof
are bounded evidence; they do not establish this complete zero/resume submission
proof or waive acceptance. No new executable implementation task is activated.

Independent scale verification in this documentation unit used Grip sequentially:
`verify package halcyon test core::app::ui_scale::tests::ui_scale_ timeout 180`
passed six tests; `verify package halcyon test utils::coords::tests::ui_scale_ timeout 60`
passed four tests, both with zero failures. These cover state, editor/gesture
settlement and conversion without running the held zero-area Compile test.
No runtime source changed.

## 4. Review decision and hold

**Recommended decision:** accept exactly section 2's genuine-zero-area output
exception. It preserves compositor truth and permits independent child output
without fake dimensions or a renderer-wide gate.

**Pending:** Daedalus/JC acceptance of this explicit reopening. Until then,
HAL-081B remains closed and zero-area compositor-dependent mutation is held.
This draft does not retroactively ratify the baseline implementation. Independent
UI Scale types, positive-extent settlement and their existing tests may continue
under their accepted owners. No broader reopening or runtime adoption is inferred.
