# Halcyon Plot active resize Pending

- **Status** PROPOSED / INACTIVE / NON-BINDING
- **Candidate** HAL-PLOT-ACTIVE-SAME-SURFACE-RESIZE-PENDING-S1-CANDIDATE-01
- **Baseline** Halcyon 0.232.0-beta, clean master at e8a718ce7f3dd590c89d137754a5a12aac0dd8f5

JC retains final product and constitutional authority. Primary Daedalus
The supervising reviewer selected this technical contract for independent
S1 review. The existing Halcyon author prepared the candidate.

Only the literal amendments in §3 are offered for adoption. This document supplies
no current authority. Independent, attributed Primary review and adoption of the
exact text, followed by separate S2 authorization, precede engineering.

## 1. Pre-flight

1. **Objective.** Specify the Plot-only active resize output gate.
2. **Standing objective.** Keep SplitPane resizing interactive and each fresh GPU Plot frame coherent while workers are occupied.
3. **Roles.** JC owns final authority. Primary selects and reviews. Sole Actual documents the selected contract.
4. **Continuation.** Deliver this candidate and source evidence to Primary for independent S1 review.
5. **Startup.** Complete Grip AGENTS, PRE-FLIGHT and ENGINEERING snapshot at revision
   99f1a4d46defda3c08c3b894b923466ef6b8cab41c9ecb20ce4cd11a9470bbb4.
   PROJECT-ENTRY, full HAL-002 and HAL-002A, the governing sections and matching PMs
   were read against the hashes in §5.
6. **Governing status.** HAL-002/002A are supreme. HAL-266A, HAL-295A and HAL-354
   supply binding technical law. HAL-267 and HAL-296 are Draft. RED is implementation evidence.
7. **Authority change.** None in this unit. The candidate is inactive.
8. **Current baseline.** Grip and the local checkout confirmed 0.232.0-beta, clean master, e8a718ce before writing.
9. **Owned path.** docs/proposals/halcyon-plot-active-resize-pending-s1-2026-11-10.md.
10. **Invariants.** Preserve the original Plot sources, coherent front/view/Y range/reference,
    exact live mount and target, immutable Paint, current Image eligibility and one Queue.
11. **Forbidden.** Incompatible, stretched or foreign Image, partial fresh output during
    Pending, generic readiness flag, hidden global, synchronous Plot rendering or waiting
    on the UI, phase leak, false readiness and continued gating after terminal failure.
12. **Reuse.** Existing Plot participant, PlotRenderPool, target metrics, registered Image,
    scene-build/App target selection, renderer registrar and wake.
13. **Dependencies.** HAL-266A preparation, HAL-295A custody and HAL-354 retained output
    remain with their owners. SplitPane continues to own input and logical layout.
14. **Proof owners.** Plot and custom-render tests, WidgetTree/App, renderer Image admission
    and the native App harness. The private RED fixture supplies the causal input for S2.
15. **Verification.** Grip workspace and source readback, exact path, hashes and document
    review. Cargo, GPU execution and physical observation are inapplicable to this draft.
16. **Completeness.** One literal candidate, exact authority collision, explicit settlement
    and finite future proof. Engineering requires separate authorization after adoption.
17. **Release impact.** None.
18. **External and destructive effects.** None.
19. **Out of scope.** Runtime, tests, manifests, second renderer, Series redesign, global
    barriers, other Plot features, Babylon and unrelated product work.

### Halcyon pre-flight

- **Governing SPEC and read status.** HAL-002/002A, HAL-266A §§3–7, HAL-295A §3.3
  and INV-295A-008, HAL-354 frame and dependency rules, and relevant PMs verified.
  HAL-267 §§5–7 and HAL-296 §§15.2, 22.11 and 22.17–22.19 were read as Draft.
- **Widget policy.** The existing admitted Plot custom-render participant is the sole source.
- **Interaction.** None added. SplitPane pointer routing and layout authority stay in their existing paths.
- **Applicable FORBID rules.** HAL-002 phase and Paint purity, HAL-266A INV-006/007/007A/009/010/013
  and §7, HAL-295A INV-008, and the retained invalidation and compositor rules in PM-006/018.
- **Existing mechanism.** Indexed Plot preparation, async Pool, registered Image, existing
  registrar and App per-target scene/output selection inspected at §5's source coordinates.
- **Reinvention.** Only the sealed Plot evidence and narrow output disposition are proposed.
- **Demo.** None.

## 2. Current behavior and the precise authority collision

In the private RED at e8a718ce, GPU readback confirmed candles, volume, grid and
reference line in the initial registered Plot front. Four held workers on unrelated
Plots made the producer interval deterministic. Twenty SplitPane moves changed
the same surface 801 from a 382 × 240 Plot to 422 × 240. Each rebuilt retained scene,
and one stationary relayout, omitted the Plot Image while emitting axes, CLOSE and
the sibling. The audit counted 40 texture allocations, 20 queued unregistrations and
zero new registrations during the burst. A same-key content update held the prior
coherent front. After release, submission 22 registered generation 6 and restored
Y = 24.15–100.85 and reference 72. Surface 802's scene contained retired Image ID 1,
which the renderer refused to resolve. Inactive preparation emitted no Image.
The intended assertion failed with exit 101. This is headless causal evidence.
RED log retained with the local evidence.
Invocation retained with the local evidence.
Fixture retained with the local evidence.

Target replacement drops the Image latch, clears completion and enqueues async work.
Retained Paint can still emit labels. Submission/series checks and the reused
numeric texture ID alone do not establish registered generation identity.
The observed switch also shows why forcing a scene alone cannot repair a stale
local fragment. [Plot target change](../../src/plot/mod.rs#L2329)
[Paint](../../src/plot/mod.rs#L4565) [Retained materialization](../../src/core/app.rs#L5938)

HAL-266A INV-007/007A/010 disallow an incompatible front and allow ordinary
omission while a current front is absent. INV-006 and INV-010 reserve the existing
dependent-output deferral for the coupled explicit Button SDF size replacement.
A Plot-only exception must be explicit in §4 and both invariant references.
HAL-295A allows ordered submission and registration without waiting for GPU
completion. A registration queued for a new front is not a current registry entry.
[HAL-266A §4](../specs/SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md#L318)
[HAL-266A invariants](../specs/SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md#L587)
[HAL-295A INV-008](../specs/SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md#L378)

## 3. Exact proposed amendments to HAL-266A

Use the §5 HAL-266A beforeimage. Insert §3.1's body at the end of existing HAL-266A
§4, after the paragraph ending “input, layout or other-widget state.” and before §5.
Replace only the two paragraphs identified in §3.2. This amendment has no normative
delta in HAL-002/002A, HAL-295A or HAL-354.

### 3.1 Proposed literal §4 insertion

**Plot active size replacement Pending.**

This rule applies only to the existing Plot CustomRenderParticipant in the canonical
App retained WidgetTree target. The first eligible replacement SHALL be caused by a
changed nonzero physical render extent from final logical Plot sizing, as in a
SplitPane resize. The exact concrete Plot mount SHALL remain live on the same
renderer-owned SurfaceId, with active nonempty composition coverage. A genuine
authenticated registered Plot front for that mount and surface SHALL have been
included in an earlier successful target submission and still have been eligible
immediately before this replacement invalidated it. An accepted
exact current async Plot producer job or its exact front registration SHALL remain
outstanding at the cutoff. A historical successful front is evidence of prior
eligibility only. A cold or first front, an unchanged-extent relayout without an
eligible replacement, and an ordinary same-key data update do not start this gate.
The size predicate is derived from existing final target metrics and needs no
SplitPane input flag.

For a still-active replacement, the qualified continuity of the same mount and
surface SHALL survive subsequent eligible resizes until release or terminal
settlement. Keep one current replacement identity and the minimum prior-presentation
eligibility fact for that mount and surface. Supersession SHALL replace the current
request and withdraw the obsolete evidence. A changed render input during that
replacement also requires a fresh current request. The request identity SHALL distinguish
the actual replacement and submission from all unresolved predecessors, even when
the target sizes repeat A → B → A. Bind the exact current target resource key,
engine snapshot and coverage, producer and series generations, and immutable render
inputs including ViewState and the optional market-reference association. Extent
equality, an equal texture ID and a stale or repeated generation cannot prove
identity. Revalidate unchanged requests without reallocation, resubmission or
duplicate registration. An ordinary same-key update with a valid coherent registered
front remains presentable through the existing path.

After final layout and before immutable retained Paint, the Plot participant SHALL
return private typed active-resize-pending evidence in its existing
CustomRenderPreparationOutcome only for the qualified outstanding request. The
indexed WidgetTree preparation owner SHALL authenticate the concrete Plot node,
admission identity, live concrete mount and tree lifetime, SurfaceId and current
canonical attempt and metrics. It SHALL pass only this authenticated target
disposition to the existing scene-build/App owner. Invalid evidence cannot defer
output. The participant receives no output, renderer or other-widget authority. The
evidence is sealed to Plot and supplies no public constructor, general participant
readiness flag or additional binding.

At the existing pre-Paint cutoff, the App owner SHALL defer fresh dependent Paint
and scene commitment for the affected SurfaceId while any such Plot remains Pending.
Build, Compile, Execute, submit and present SHALL exclude that surface for the
attempt. An image-less scene with axes, tags or siblings, an empty replacement
output, and resubmission of a retained scene are all ineligible. Prior actual OS
scanout may remain visible. It supplies no Image, binding or current output claim.
Independent surfaces proceed through their normal paths. Ordinary input, Update,
final layout, async Pool work, registrar service and existing wake continue on their
existing cadence. Pending itself schedules no extra pass, polling, blocking wait,
sleep, scheduler, worker or GPU producer.

The existing Pool and CustomRenderPass own producer execution, the same baseline
Device and Queue, and submit then swap under HAL-295A INV-008. The Plot publication
owner SHALL consume the completion in ordinary Update and stage the immutable
view/reference result with the exact request. Preparation SHALL queue the actual
produced front view for the existing renderer registrar and obtain exact-view
admission evidence through the existing
Image admission owner. Service that request via the existing requested-registration
drain when the attempt has no output to compile, or the existing drain for an
independent eligible output. A queued request remains Pending. The real registrar
result uses the existing wake and is eligible at the next ordinary attempt's
pre-Paint cutoff. The registrar and admission owner SHALL verify the exact view
and registration generation. The owners SHALL check request currency at completion
handoff, registration enqueue and drain, and the pre-Paint cutoff. A superseded
queued registration SHALL NOT replace a current entry under a reused texture ID.
The participant SHALL NOT infer registration from submission, swap or texture ID
alone.

Release Pending only when the current request's writes have been successfully
submitted on the baseline Queue, its exact swapped front is authenticated and
registered and remains available for that attempt, and its target, series,
ViewState, Y range and optional exact MarketDetailLink/reference all match the
same immutable producer result. At the cutoff, the existing Plot presentation and
scene owners SHALL commit the paint-facing Image and associated rendered view and
market presentation together. Until then neither a staged result nor a superseded
result may publish the successor view/reference. The market presentation projection
is existing output metadata. Requested view, series and link inputs stay with their
ordinary owners and phases. No Update or Layout runs again for the commitment.

The next eligible scene SHALL contain the complete Plot and its labels from the
same qualified snapshot, including the matching view and price/reference projection.
Use the existing ordinary paint invalidation for any changed local Image identity,
visibility, geometry or price/reference projection and its affected retained
dependencies. For a stable scene-visible Image with changed registered content,
use INV-013's materialization and presentation signal. A valid unchanged fragment
can be reused. Force-scene alone cannot reuse a fragment naming a withdrawn Image
or carrying an obsolete projection. Paint only reads its committed projection and
emits ordinary Image and text. The existing renderer generation checks still apply.
Actual loss discovered after cutoff SHALL preserve the frozen snapshot and use
the existing strict failure/cancellation path without reporting a complete
successful target output. It SHALL settle at the next authorized owner boundary.

Plot removal, unmount, concrete replacement, inactive or zero coverage, SurfaceId
switch, and actual source, producer, device, capacity or publication failure SHALL
end this gate for the exact affected owner. Withdrawal and failure discard its
eligibility, prevent publication of stale completions and invalidate any retained
reference to the retired front before ordinary output resumes. Preserve the
existing typed refusal or unavailability cause and ordinary omission on terminal
failure. Producer acceptance and terminal outcomes SHALL be accounted for on the
existing owner handoff, including rejected enqueue, non-producing job and
registration rejection. Mere lack of a reply is neither readiness nor a fabricated
failure. A superseded result cannot cancel a newer request. A new mount or surface
must establish its own ordinary first front.

The gate owns no extra texture or sampling lease. Existing resource owners SHALL
cancel obsolete unpublished work where terminal no-submit is known and keep
submitted or uncertain work in its actual custody. Unregister before final drop
and preserve already-admitted uses and their Queue ordering. No withdrawn Image
is eligible for new use. Bound pending state and admission requests to the current
replacement, without per-resize histories, additional texture pools or a bypass of
existing capacity or retirement requirements. The coupled Button SDF rule remains
separate and retains its exact scope.

### 3.2 Proposed literal invariant replacements

In INV-266A-006, replace the paragraph starting “The ordinary absent-binding
omission” at the verified beforeimage's line 596 with this paragraph.

> The ordinary absent-binding omission does not authorize successful dependent output for section 4's coupled Button SDF active-size replacement Pending or its scoped Plot active size replacement Pending. Each gate defers only the affected target's dependent commitment/Paint/output. Genuine Unavailable and every contribution outside these exact gates retain their existing rules. No proposed SPEC-HAL-363/364 provision or new Image capability is activated.

In INV-266A-010, replace the paragraph starting “If no valid front exists” at the
verified beforeimage's line 668 with this paragraph.

> If no valid front exists, ordinary optional paint omits the Image or uses a separately authorized non-GPU placeholder. It must not sample a mismatched front. Only section 4's coupled Button SDF active-size replacement Pending and scoped Plot active size replacement Pending instead defer dependent target commitment/Paint/output under their respective predicates. Genuine Unavailable retains its actual failure/omission law. No new placeholder is authorized.

## 4. S1 compatibility

| Current authority | Status and consequence for this exact candidate |
| --- | --- |
| HAL-002 §§2, 3, 4.6–4.11, 5 and HAL-002A | Foundational. WidgetTree authenticates the live owner and App keeps output authority. Deferral takes place in the existing attempt before Paint. Layout stays logical, worker output is immutable data, and there is no extra phase or constitutional delta. |
| HAL-266A §§3–7 | Adopted / Binding. §3 keeps final extent, coverage and the indexed participant separate. §4 and INV-006/010 presently reserve Pending for Button. §3 is the only proposed normative delta. INV-007/007A/009/013, immutable metrics, normal Paint invalidation and all §7 restrictions still apply. |
| HAL-295A §3.3 and INV-008 | Adopted / Binding. Keep the actual producer submit → swap → synchronized CPU transfer → renderer registration → later sampling submit, one Queue, immutable front and unregister-before-drop. The Plot rule adds neither a completion wait nor historical resource custody. |
| HAL-354 §§2–5 and FRAME-1–5 | Binding. Preserve one ordinary Update/layout, canonical scene cutoff, exact dirty dependencies, and retained reuse for valid unchanged fragments. Deferred output publishes no new scene or diff. Ready uses the ordinary sequence once. |
| Plot and App implementation | The current Plot latch is set on queued registration, completion can publish its view first, and WidgetTree aggregation has only a change signal plus optional binding. The existing per-target App exclusion and requested registrar drain are reusable. The new private evidence and commit are proposed and require S2. |
| HAL-267 §§5–7 and HAL-296 §§15.2, 22.11, 22.17–22.19 | Draft. They describe SplitPane layout, coherent Plot views, pool behavior and resize bypass. Neither authorizes presenting a front of incompatible extent or deferring an App target. |
| PM-000, PM-006/007/018 and PM-022 | PM-000 is foundational. PM-006/007/018 govern order, clipping and invalidation. An absent Image and a stale retained ID require lifecycle and dependency proof, not a compositor-order adjustment. Proposed PM-022 is analogous pathology only. |

## 5. Source binding

The complete governing beforeimages were checked through Grip in the Halcyon
workspace. Each SHA-256 identifies the entire file, with the link anchoring the
relevant live owner at the baseline.

| Authority | SHA-256 |
| --- | --- |
| [PROJECT-ENTRY](../../PROJECT-ENTRY.md#L3) | 8f9e2e795c0e9fa9766805392a2c52ece421384994973a8cc7559cb13c815c45 |
| [HAL-002](../specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md#L517) | 8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db |
| [HAL-002A](../specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md#L97) | f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56 |
| [HAL-266A](../specs/SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md#L213) | 3ba8db4739fcc19ee19652fb5f68f4ef072a02626083b107c4afc2fb49e5f331 |
| [HAL-295A](../specs/SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md#L126) | 2bb1265960c20241982766dc56627801718caa6fa0c9daa2252d98091059667c |
| [HAL-354](../specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md#L535) | 6d3e0f2041d2af1aab92a0216c37afff481cb6b0012f0469b7ed25b36c288c82 |
| [HAL-267](../specs/SPEC-HAL-267-SplitPane-Container-and-Resize-Invariants.md#L124) | 457433ef7c24c02ab534be5ec11263d836d7c118d741df1e208144d5396805ac |
| [HAL-296](../specs/SPEC-HAL-296-Plot.md#L1873) | 629f331b45bddc32f258ef1ff049385a75df4bfa3b297232a418bb72454895c4 |
| [PM-000](../specs/SPEC-PM-000-Pathology-and-Mistake-Prevention-Series.md) | 5eb3df46fe0306ee84fc004b408e608ecdf7b7304716cce822b8e122cc56931a |
| [PM-006](../specs/SPEC-PM-006-Rendering-Pre-Flight-Checklist.md) | 858ddf0102119aecdf2ec5debf4f12165627b12a8425e01455aa841b3230fda6 |
| [PM-007](../specs/SPEC-PM-007-Clip-Hash-Ordering-Hazard.md) | 6cc2be1dc7b056ecd12e1c1a962405e88b0084d65da5b7dcea502ea182909349 |
| [PM-018](../specs/SPEC-PM-018-Semantic-Mutation-Without-Retained-Paint-Invalidation.md) | c896b867ba14f813510971ef427bcd3d19086ed2b4b9e39e4fc070c223eec55a |
| [PM-022](../specs/SPEC-PM-022-Procedural-Material-Generation-Eligibility-and-Lifetime-Conflation.md) | 8171206bbb95479d5ee2ea3a9738a5b0b21e1ac7b9a549461ec1e698c92de327 |

| Current source seam | SHA-256 |
| --- | --- |
| Plot [target key](../../src/plot/mod.rs#L407), [completion/publication](../../src/plot/mod.rs#L2159), [target install and prep](../../src/plot/mod.rs#L2322), [participant](../../src/plot/mod.rs#L4448), [Paint](../../src/plot/mod.rs#L4565) and [existing update activity](../../src/plot/mod.rs#L5564) | 626d7a9dccabf337dfbb00c21e1a19d7c4536975136ac9062040babce0e10407 |
| [Pool submission, completion and coherence](../../src/plot/render_pool.rs#L70) | 296fab2d84184ef2274df7da2dc9e61d4fb2125816eebd6f9ec4219345446e49 |
| PlotRenderer [resize/generations](../../src/plot/renderer.rs#L335), [worker preparation](../../src/plot/renderer.rs#L403) and [submit/registration](../../src/plot/renderer.rs#L1106) | 584c7589cfb4a4690aeee2b0951d3323de363bc464116e657cc9056b30a042ff |
| [MarketDetailLink presented range and reference](../../src/plot/market_detail.rs#L146) | f277929ab0d57aac5b1e43cb2b1bd0414bf5d5e0f2619a2017eed8f9c3b226ca |
| [Aligned consumer reads presented projection](../../src/widgets/aligned_order_book.rs#L819) | 1c9a6d3f021d3ea14e9e35c8a85f59e7175baf0fd7b843e0b4060236b3873766 |
| [SplitPane drag sizing](../../src/widgets/split_pane.rs#L481) | 7bf0a12ef57f9e852b10845c4e379693dabf03edb7824035d6a4e844a866e674 |
| [Metrics and preparation outcome](../../src/renderer/custom_render_prepare.rs#L18) | eea05bafc56842a1853f4a70c254d2bd0a601daf3618687269ee3897a0e74f1a |
| WidgetTree [concrete mount](../../src/core/widget_tree.rs#L683) and [indexed aggregation](../../src/core/widget_tree.rs#L1393) | 0f2f9acef368124565d1a84b019c8c59212dd5dedf1ab13cb53b892015529192 |
| App [pre-Paint continuation](../../src/core/app.rs#L2837), [participant prep](../../src/core/app.rs#L3281), [requested drain](../../src/core/app.rs#L5392), [output decision](../../src/core/app.rs#L18868), [compile filter](../../src/core/app.rs#L19159) and [per-target submit](../../src/core/app.rs#L19188) | eb296ffb644b0042ca433c7bac06c92fd73862f89360fa5204e9c8ce3aed58ea |
| [CustomRenderPass submit, swap and unpublish](../../src/renderer/custom_render_pass.rs#L697) | 6e4c9d539407b84afc7ff3cd8314e121c872d9b94ac4c5f0722d42757e5e78d2 |
| [Image admission, exact-view check and completion wake](../../src/renderer/wgpu_renderer.rs#L5536) | aa1d975b102bff150aa5de44b65375273b9280a600e6285758e534ceb602de02 |
| [Image identity, typed failure](../../src/renderer/image_binding.rs#L46) and [private exact-view request](../../src/renderer/image_binding.rs#L290) | e423f206bac8daf7e10998507815aa65418da35fb96700cf7153b86ab71ec069 |
| [Existing Plot target tests](../../src/tests/custom_render_preparation.rs#L590) | cd64115cee9035855413c59419fcd7ceeb8cf74428efcfffb464863b880499c0 |
| [Requested registration wake and no-scene drain test](../../src/tests/image_admission.rs#L10) | 70b9e5463b43c4c8441bafe7f8d88f74b8f63350157e41a13edb19626dbdf3c6 |

The private RED log SHA-256 is c90624692b40071948a1d151002b09ebd171fa6a6588f3622dae090bd1f964b9.
The receipt SHA-256 is 9d431b5b2e4d7ceaf634fc7a1ffc401223f3f93ef698166a8d24c8fcc5e58580.
The fixture SHA-256 is f13a8ea46f1be781478015fa4790ee1b68f4af26d73c739c8c4231969533f78b.

## 6. Future focused S2 proof

| Existing owner | Required evidence after separate authorization |
| --- | --- |
| Plot Pool, retained scene, App and headless GPU | Record an initial successful target submission with the authenticated Plot front and candle/volume/grid/reference readback. Replay the 20 real SplitPane movements with held unrelated workers, then a stationary relayout. Every Pending attempt records the exact mount, target, request and stage, with zero fresh affected-surface Paint, scene/diff, Compile, Execute or present. No clear-only or partial-axis frame. Input and ordinary Update/layout continue and workers can settle. |
| Plot publication and renderer registrar | Hold admission after producer submit/swap. A queued registration alone still defers. Release the registrar, then prove the first eligible frame contains the complete Plot and matching labels, Y range and market reference under the exact actual binding generation and target. Check same-Queue writer/CPU/sampling order and ready GPU readback. A further same-key relayout and a same-key content update with valid prior front preserve normal output. A cold/first front uses ordinary admission. |
| Plot generations and retained dependencies | Drive A → B → A and reorder completions and registrar replies. Old A, old series, old reference and withdrawn generations never release current A. Prove required fragment invalidation on Image/projection change and stable-fragment reuse on equal inputs. Include the observed same-geometry surface switch with a retired ID. |
| WidgetTree and App targets | Exercise inactivity, zero coverage, unmount, concrete replacement in a surviving slot, SurfaceId change, and multiple qualifying Plots. Check each exact gate's terminal settlement. Independent surfaces still submit their own scenes and controls remain interactive through the existing path. Keep Button Pending behavior separate. |
| Renderer custody and failures | Exercise actual source/producer/device/capacity/publication refusal, including a lost enqueue or registration and a failure after the cutoff. Confirm ordinary terminal omission, no fabricated Ready, no submitted mixed output, and no stale admission. Count allocations, queued and completed unregistrations, live requests and actual texture custody, including submitted never-sampled fronts. Check unchanged metrics, obsolete retirement, capacity and no use-after-free or overwrites. |
| Native App and physical review | With authorized current native provenance, record affected and independent surface attempts, actual submit/present and input/worker progress during drag and recovery. Keep timings and physical scanout observations distinct from headless stage and readback evidence. JC retains physical acceptance. |

These are acceptance obligations for the future S2 unit. The current result is a
source-qualified S1 candidate with a retained RED receipt.
