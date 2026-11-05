# SPEC-HAL-372: Source-Qualified 3D Object Reveal

**Status:** DRAFT / INACTIVE / NOT BINDING\
**Authority classification:** draft-intent; no adopted extension\
**Implementation classification:** absent for the capability defined here\
**Date:** 2026-11-05\
**Decision source:** JC's visual-groundwork mandate and PRIMARY Daedalus's selected documentary task `HAL-372-SOURCE-QUALIFIED-3D-OBJECT-REVEAL-DRAFT-01`\
**Supervising technical owner:** Daedalus, \
**Executor:** Halcyon Actual, \
**Layer:** Proposed source-qualified 3D presentation, using existing time, source and target owners\
**Inspected runtime revision:** `aa282a8a32f7ef27e8eb790bd65a618ea56f67e9`, Halcyon `0.230.3-beta`

This is a review candidate, not implementation permission. MUST/SHALL below describe the proposed contract upon separate adoption. No public signature, GPU technique, ABI, numerical profile or executable capability is selected by this document. The open decisions in [section 10](#10-open-technical-decision-register) block adoption and engineering; they do not delegate choices to an executor.

## Pre-Flight

- **Objective:** specify only render-only appearance of one qualified object/visual group in an already admitted current PBR scene; preserve semantic source and ordinary working output.
- **Standing objective:** support faithful consumer-authored placement presentation without inferring physical assembly or interfering with Fabiana's separately owned original-source work.
- **Role and continuation:** Daedalus selected the logical requirements; Actual records their source concordance and unresolved technical choices. JC retains product/constitutional control. Return this inactive document for independent review; no execution or consumer task follows from its existence.
- **Mandatory reading:** current materialized AGENTS/PRE-FLIGHT/ENGINEERING and PROJECT-ENTRY; HAL002/002A/309, binding HAL021/HAL355/HAL370 and R024/R027/R028; affected scene, snapshot, viewport, raster and Timeline source. Reuse of unchanged complete reads follows the global Efficiency Law. HAL358/359 scope and the inactive/rejected statuses listed in section 9 were checked; they grant no additional effect authority.
- **Owned artifact:** this file only. ID372/file absence was checked through Grip. Existing SPECs, indexes, guides, runtime, tests, manifests, assets, Fabiana and task graph are outside the write scope. Preexisting foreign R024/R028/HAL370/proposal bytes remain protected.
- **Named invariants and forbidden cases:** section 7. Reuse existing Context, Device, Queue, preparation, target/front, Timeline and retained publication; no second renderer, clock, scheduler, source registry or semantic owner.
- **External boundary:** consumer supplies accepted semantic source/model/placement and any genuine physical-part provenance. HAL supplies only qualified render mechanics. No asset or private consumer-source inspection is needed.
- **Verification:** documentary source concordance, full changed-file readback, links/headings/status, exact owned diff and protected beforeimages. Section 8 is future proof, not tests executed here. No Cargo/build/GPU/GUI or runtime workload.
- **Release/history:** documentation-only inactive candidate; SemVer/changelog N/A, no manifest change or publication. One scoped local documentation commit under Work Doctrine; no push or history rewrite.

### Halcyon Pre-Flight

- Governing law remains HAL002/002A and the exact accepted source/time/render owners; no operative amendment.
- Widget policy/new interaction: none. Existing focus, Capture, navigation, picking and input policy are unchanged.
- No implicit semantic identity, source repair, fractional-alpha substitution, stale-front promotion, hidden runtime/ENV diagnostic switch or capability claim from source presence.
- Existing owners are identified in section 2; a distinct presentation contract is missing, not permission for an application workaround.
- No demo, alternative renderer, import, asset repack or cross-project effect is authorized.

## 1. Purpose and exact scope

The proposed primitive is an explicit optional **visual appearance of already admitted PBR geometry** for one source-qualified object or render group. It changes only that group's qualified rendering visibility/coverage during a bounded visual progression. It does not progressively accept geometry or create a different semantic scene.

Source geometry, original normals/UVs/signed tangent provenance, material factors/roles, placement and source/model identity remain unchanged by the effect. A render group or surface region carries no assertion of physical component boundaries. Ordinary placement is not assembly simulation, a selection effect, material editing, source generation or a generic 2D subtree transition.

Consumer-owned product events choose whether to request the presentation. Product text, prices, manufacturers, manuals, instructions, physical components and connection facts remain consumer evidence. A later explicitly sourced part-by-part instructional Structure Reveal needs its own consumer contract; it is outside this proposal. Outline/Halo, HUD, text reveal and material crossfade are separate capabilities and are not bundled here.

## 2. Current source inventory and missing surfaces

Runtime coordinates below refer to the inspected revision, not a future implementation. Governing documents were read in their current working-tree state; this candidate neither stages their preexisting changes nor declares them committed in the runtime revision.

| Current owner/source | Implemented evidence | Boundary for this proposal |
| --- | --- | --- |
| [material_api.rs:1075](../../src/three_d/material_api.rs), `PbrDrawPacket3D` | Geometry/material handles, raster mode and `stable_ordinal`; no consumer semantic group identity or reveal state. | Packet ordinals are technical attribution, not a permanent model/part bridge. A trusted group association and its validation ingress are missing public surfaces. |
| [snapshot.rs:99](../../src/three_d/snapshot.rs), `CommittedMaterialPacket3D`; `MaterialSnapshot3D` | Immutable context-qualified geometry/material leases and structural revision. | Existing snapshot/model identity remains source authority; progress must not rewrite or recreate that source each tick. |
| [viewport.rs:1226](../../src/three_d/viewport.rs), `request_pbr_scene` | Accepts an actual `PbrScene3D`, view revision and view; no reveal argument. [Target preparation:2908](../../src/three_d/viewport.rs) consumes actual target metrics; [Paint:3015](../../src/three_d/viewport.rs) emits the current target-bound WHITE Image. | No public presentation occurrence/group-visibility operation is implemented. Requested, committed and target-local last-good associations must remain truthful. |
| [raster.rs:2855](../../src/three_d/raster.rs), `encode_material_scene` | Private qualified PBR scene/depth draw path. [Pipeline:4806](../../src/three_d/raster.rs) uses `blend=None`, reverse-Z depth writes and no alpha-to-coverage. | A per-group visibility execution contract is missing. These fixed states are not an existing reveal selector. |
| [hdr.rs:633](../../src/three_d/hdr.rs) | Existing scene/depth work feeds the controlled R027 tone pass and the same final-front publisher. | Private scene radiance, depth, toned coverage and registered Image remain distinct. No new publisher or global fade is implied. |
| [animation.rs:842](../../src/core/animation.rs), `AnimationContext` | Public start/start_descriptor/cancel/sample; frame-stable typed observations. [App:17330](../../src/core/app.rs) advances from captured engine time before routing. | Time/value primitives exist. They do not choose source associations, render coverage, presentation endpoints or effect retargeting. |
| [layout_transition.rs:1983](../../src/core/layout_transition.rs) | Existing rect transition replacement cancels a handle and binds `candidate.from` from layout history. | This is not proof of retargeting from an object's currently admitted visual presentation. It must not be relabeled as this capability. |

The missing logical source-association owner is the current typed PBR snapshot/model admission boundary, with actual immutable leases. The missing execution owner is the existing 3D preparation/raster/HDR/target path. Exact public ingress, internal representation and any required technical extension remain decisions in section 10. A producer Boolean or an application's guessed packet number cannot replace HAL's validation.

## 3. Source-qualified association and ownership

The consumer must supply an attributable association between the intended visual group and the exact admitted source/model resources. HAL must check it against the captured source, model/placement, resource generations and complete membership it actually renders. Membership cannot be inferred from labels, spatial resemblance, mesh triangulation, `stable_ordinal` alone or an unrelated retained selection.

An unknown, stale, ambiguous or mismatched group is refused **for effect scope**. This refusal is not permission to alter source or to label an invalid source valid. An already admitted scene retains its ordinary source/front rights under HAL355; failure to admit the extra effect cannot by itself invalidate that source or erase a compatible front.

HAL owns only the qualified rendering association and its finite lifetime. The consumer remains sole owner of source/model semantics, accepted placement, semantic revision, selection and any physical-part meaning. Layout, hit geometry, picking, focus/Capture and actions remain their existing owners. Visual invisibility must never be reported as semantic absence or as removal of an accepted object's picking/action availability.

Any actual source, material, resource or placement change still passes the existing changed-input owner. A presentation request cannot bypass it or mint a new semantic revision merely to drive an animation. Conversely, retaining the same semantic source does not authorize stale GPU or target generations.

## 4. Distinct presentation identity and lifecycle

A presentation has a distinct bounded identity/progress while remaining associated with the exact qualified source/model, current request/view, target and resource generation. These are logical association obligations, not selected struct fields or ABI. View/request serial changes and semantic revision changes are not synonyms.

Repeated equivalent requests, repaint and camera/view changes alone must not restart entry or mint semantic state. A real target/view successor must update its qualified association through existing owners without pretending that an incompatible prior front belongs to the successor. The rules for carrying presentation state across a newly qualified association remain an explicit review block; no identity bridge is invented here.

The following are required **typed outcome distinctions**, not proposed Rust variant names. Exact error precedence/storage and the pending-association policy are unselected in section 10.

| Event/outcome distinction | Selected required disposition |
| --- | --- |
| Qualified request admitted; active progression | Bind only the current complete association. Preserve accepted application state/actions and ordinary input availability. No recreated PBR source per tick. |
| Equivalent request or view-only/repaint update | Do not rearm entry, reset progress or create semantic revision. Revalidate only genuinely changed owner inputs. |
| Eligible new presentation target | Retarget from the current actually admitted presentation under section 5; never restart from hidden merely because a target changed. |
| Completed progression | Expose the exact fully readable endpoint at the legal HAL021 completion observation and retain ordinary complete current presentation afterward. No last pre-terminal sample may strand visibility. |
| Explicit no-effect, disabled presentation or reduced-motion request | Select the current fully readable presentation without an animation wait or delayed action. This does not waive source, target, Device or resource admission. |
| Unknown/mismatched group or rejected effect candidate | Report the actual effect refusal. Do not silently infer membership, mutate source, install a partial candidate or call an unqualified request current. Preserve the preexisting valid source/front according to its real association. |
| Source/group replacement or retirement | Terminally retire the invalid old association and its owned progress; repeated cancellation/retirement is idempotent. A successor needs its own genuine eligibility/association, never inherited stale identity. |
| Resize, inactive/unavailable or incompatible target | Apply HAL355 target-local compatibility/withdrawal rules. An obsolete front cannot be kept as current. Continuing, settling or retiring progress for a new valid target requires the explicit target policy in section 10. |
| Failed preparation, finite capacity/OOM or Device failure | Report the true source/effect/target/Device stage and cause. No partial front, silent resource fallback or source repair. Preserve only a compatible actual last-good tuple; terminal Device/target retirement still withdraws it. |

"Actually admitted presentation" means the effective qualified presentation state installed by its lawful owner, not an unadmitted requested endpoint or assumed screen pixels. Admission, encode/submit, Image publication, GPU completion and physical display remain separate evidence stages. HAL355 requested/committed/last-good identities and committed-view queries remain authoritative.

Interaction availability does not relabel a pending requested scene as the committed one. Consumer actions may address their accepted semantic state; mechanical committed-view picking continues to name its actual committed source/view, including a truthful compatible last-good result. The animation may add no readiness delay and may not filter canonical picking to visually revealed portions.

## 5. Engine time, product timing and interruption

Use only HAL021's existing engine-owned time and scoped value operations. One captured frame timestamp controls old-state sampling, cancellation/replacement and the new request's initial observation. No own clock, accumulated animation `dt`, timer/thread, renderer-time advance, polling loop or new scheduler is permitted. Immutable presentation inputs are published through the existing lawful phases; preparation and Paint cannot advance Timeline or acquire semantic mutation authority.

An eligible retarget must begin from the current actually admitted visual presentation sampled at that timestamp and continue toward the new target without returning to an initial hidden state, replaying entry or introducing a value discontinuity/flicker. Timeline identity/state distinctions remain explicit. This does not promise velocity continuity or select a curve, spatial interpolation, GPU sequence or a public retarget method. Their required representation and proof remain open.

For Fabiana's current ordinary indoor-placement use case, this mandate selects the product default **160ms**, within **120–200ms**. This is product policy, not a claim that the consumer already implements it. HAL accepts an explicit finite admitted timing parameter; it does not globally prescribe that default/range, an artistic genre or a new motion-approval gate. No flashy entry, mandatory outro, artificial waiting period or physical assembly claim is part of this primitive.

The new semantic state and all its actions remain available as soon as accepted by their owner, independently of visual progress. Disabled/reduced-motion presentation selects the fully readable current endpoint at the next lawful current-request publication, with no animation-duration wait. This is phase-correct immediacy, not a claim of physical display before a frame is submitted. The preference's input source is not selected here; no ENV/diagnostic gate, alternate runtime or quality fallback follows.

## 6. Coverage, depth, materials, shadows and output

At ordinary covered output the original qualified R024 evaluator, source frame, original factors and all genuine texture roles remain intact. R028's authored sampler/filter/normal association, derivative validity and complete source certificates remain intact. R027's complete ideal radiance envelope, per-sample tone/coverage, current exact physical target, N1/N4 and finite resource/capability rules remain mandatory.

Presentation progress must not be stored in `PbrMaterialDescriptor3D.base_rgba`, `alpha_mode`, another material/source factor or an old reserved ABI word. No source preprocessing, asset repack, geometry bake, normal substitution, role suppression, source deletion/reordering or uncontrolled duplicate translucent mesh is authorized. A 2D Image opacity or room-wide scene fade is not a depth-correct per-object reveal.

R027 alpha remains covered-sample coverage, not arbitrary material translucency. Partial visual appearance must not fabricate covered black as hidden geometry, leave false depth/occlusion, or assert that source geometry has physically disappeared. Existing reverse-Z and depth/Mask semantics cannot be silently weakened. R025 shadow output and any visibility-dependent claims need an explicit source-correct rule; hidden render coverage must not silently delete original casters or claim a shadow/hit correspondence that was not established.

Semantic picking and actions remain available on accepted source throughout; their contract must not be reinterpreted as "only visibly revealed pixels can be picked." Any exposed visible-fragment/occlusion result must accurately name its different stage and association. The precise reconciliation of render visibility, source-complete shadows and visibility-qualified queries is an architectural blocker, not a choice delegated to an executor.

The GPU technique is **NOT SELECTED**. Coverage/discard and private resolved composition are unresolved examples, not admitted alternatives or fallback branches. The architect must select and justify a complete technique, source/evaluator interpretation and bounded resources before engineering. No new sample count, alpha-to-coverage rule, depth export, intermediate format, program variant, output registration or shadow technique is implicitly chosen.

Only the owning current complete target/front may be published through the existing Context/Device/Queue and Image owner. Charge all unique actual geometry, material/program, target, temporary, upload and in-flight/last-good/retiring leases required by any selected mechanism. Existing limits are not raised or bypassed. Exact new charges and capacities remain open; no cost estimate is asserted.

## 7. Proposed mechanically testable invariants

| Invariant | Forbidden counterpart |
| --- | --- |
| **INV-372-SOURCE:** progress leaves original source/model/material identity and bytes unchanged. | **FORBID-372-SOURCE:** source reconstruction or factor/geometry rewriting to animate visibility. |
| **INV-372-GROUP:** every affected region has the exact checked live source/group association. | **FORBID-372-INFERENCE:** ordinals, geometry proximity or visual resemblance as semantic/physical identity. |
| **INV-372-INPUT:** accepted actions, canonical hit/picking and focus/Capture do not await progression. | **FORBID-372-WAIT:** input lockout, delayed acceptance or animation-controlled selection. |
| **INV-372-TIME:** only HAL021's captured time and legal phase sampling control progress. | **FORBID-372-CLOCK:** private clock, timer, polling, renderer advance or recreated per-tick source. |
| **INV-372-RETARGET:** an eligible successor's initial value equals the current admitted visual value at the shared timestamp. | **FORBID-372-RESTART:** hidden reset/replayed entry from repaint, view-only change or retarget. |
| **INV-372-NO-EFFECT:** explicit no-effect/disabled/reduced-motion yields ordinary fully readable current presentation without a duration wait. | **FORBID-372-BLANK:** delayed blankness or waiving a genuine source/target refusal. |
| **INV-372-COVERAGE:** current source/shading/tone/coverage/depth/shadow claims remain truthful at their actual stages. | **FORBID-372-ALPHA:** invented material translucency, false hidden depth or Image-opacity substitution. |
| **INV-372-FRONT:** every visible current/last-good result names its true target/source/view/resource association. | **FORBID-372-STALE:** incompatible or retired front relabeled current. |
| **INV-372-BOUNDS:** all selected storage, uploads, overlap and GPU work have finite owner-accounted admission. | **FORBID-372-LAUNDER:** hidden resource owners, unlimited history or per-frame policy bypass. |
| **INV-372-RETIRE:** removal, replacement and cancellation retire only their owned association, idempotently and queue-safely. | **FORBID-372-REVIVE:** a late callback/sample reviving retired source or canceling an unrelated successor. |

## 8. Future causal proof obligations — not executed

The implementation task, fixtures, observables and acceptance criteria require independent selection after section 10 closes. Existing Timeline or legacy GPU tests do not establish the new primitive. Nearest source test owners are `tests/animation_timeline_contract.rs`, `src/tests/three_d_context.rs`, `three_d_snapshot.rs`, `three_d_raster.rs`, `three_d_viewport.rs`, `custom_render_preparation.rs` and the existing retained/input proof owners.

| Required future distinction | Source-grounded proof required |
| --- | --- |
| Complete source preserved; scoped group only | Same original source/model/material identities through progression; unaffected room/groups unchanged; no semantic revision per tick. Unknown/stale group effect refusal is attributable. |
| Fabiana timing and frame-stable completion | Explicit 160ms fixture at 60/120 cadence, shared-timestamp values, exact terminal observation and ordinary full presentation afterward. No global HAL timing policy inferred. |
| Interruption/retarget | Retarget at a non-boundary time from current admitted presentation; no hidden reset, replay or discontinuity. Same request/repaint/camera-only update does not restart. |
| Semantic/input independence and no-effect | Operations and canonical picking remain available from source acceptance. Exact normal complete presentation for explicit no-effect/disabled/reduced-motion; no artificial wait. |
| Source/lifetime changes | One genuine removed/replaced source, late observations and repeated cancellation/retirement; no stale revival or unrelated successor cancellation. |
| Current target and visible output | N1 and N4, active resize/incompatible withdrawal, depth/occlusion, R025 shadows, original R024 roles/frame/material, R028 sampling, R027 alpha/tone and current Image association at the claimed stage. |
| Finite refusal and last-good | Finite capacity/OOM/Device/target errors before unauthorized effects; correct compatible last-good status and incompatible-front withdrawal; no partial candidate or resource leak. |

Predeclare predictions and observations separately for source/host admission, actual supported backend output, registered Image and physical/native observation. Finite GPU observations are not universal pointwise arithmetic proofs; R024 section 8.2.4 remains unchanged. This draft reports no current shader/API/GPU/native PASS, performance number or memory estimate.

## 9. Normative consistency matrix

| Authority and current status | Preserved boundary |
| --- | --- |
| [HAL002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md), supreme; [002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md), permanent | Retained ownership, phase separation, ID associations and source/semantic sovereignty; no constitutional amendment or second owner. |
| [HAL021](SPEC-HAL-021-Animations.md), Binding | Sole generic engine time/value owner. Effect requests must be idempotent at their own owner; Timeline is not a semantic request registry. No second playback/scheduler. |
| [HAL355](SPEC-HAL-355-Native-3D-Rendering-Substrate.md), binding substrate | Exact source/model/target generations, finite leases, true requested/committed/last-good state and incompatible-front withdrawal. |
| [HAL370](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md), adopted profile authority | Any required effect/profile extension needs its actual separate adoption and qualification. This candidate does not silently widen an existing profile. |
| [R024](SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md), Adopted / Binding | Original source/frame/material identity and complete ideal source law; actual host/source validation versus separately qualified backend output under section 8.2.4. |
| [R027](SPEC-R-027-HDR-Scene-Color-and-Tone-Mapping.md), Adopted / Binding | Coverage alpha, controlled per-sample tone, full ideal RGB ceiling60000, private scene/depth/final separation and current output publication. |
| [R028](SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md), Adopted / Binding | Original roles, sampler/filter/normal proofs and derivative-valid controlled sampling; no guessed visual substitute. |
| [HAL328](SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md), Binding | Existing actual focus/Capture and application keyboard policy; visual progress gains no input authority. |
| [HAL358](SPEC-HAL-358-Luminous-Contour-Rendering.md), Adopted / Binding | Screen-space contour material only; no 3D reveal, physical topology, clock or semantic association inferred. |
| [HAL359](SPEC-HAL-359-Cross-Pipeline-Z-Order-Execution.md), Adopted / Binding | Existing 2D per-surface draw order. It does not provide PBR depth or authorize a 2D global fade as this effect. |
| [HAL316](SPEC-HAL-316-Annotation-Layer.md), Draft | Plot/widget annotation proposal is not adopted or bundled. HUD/label effects remain separate. |
| [HAL332](SPEC-HAL-332-Professional-Visual-Charter.md), REJECTED / RETIRED / INACTIVE / NOT BINDING | No universal genre, duration/easing prohibition or replacement aesthetic-approval gate is revived. |
| [HAL363](SPEC-HAL-363-Transient-Presentation-Coordination-and-Lifetime.md) / [HAL364](SPEC-HAL-364-Presentation-Occurrences-Coverage-and-Execution-Admission.md), Proposed/unadmitted | Neither pair nor its proposed amendments are adopted here. No occurrence/composition machinery is borrowed as operative law. |
| [HAL309](SPEC-HAL-309-Documentation-System.md), adopted documentation authority | Draft intent, owner selection, adoption, source implementation, executed tests and native observation remain distinct. |

## 10. Open technical decision register

**Every item below is OPEN and blocks adoption/engineering of this capability.** PRIMARY Daedalus must select/review the technical contract within delegated authority; JC retains reserved product/constitutional decisions. Actual may supply source evidence, not settle these items by code, defaults, a test tolerance or a chosen shader. This is the required unresolved decision inventory, not a list of executor alternatives.

| Review block | Exact missing decision and independent closure evidence |
| --- | --- |
| **BLOCK-372-GROUP-ASSOCIATION** | Exact public group-source ingress and membership/identity proof against existing PBR snapshot/model/placement/resource leases; ownership and revision rules for whole-object versus render-region grouping. Prove unknown/mismatched association refusal without inferred physical meaning or source truncation. No API spelling or producer bridge is selected. |
| **BLOCK-372-PRESENTATION-STATE** | Exact distinct bounded presentation/request identity, equivalent-request detection, legal Update publication and preparation cutoff; precise meaning of current admitted visual value. Define which genuine source/target successors remain eligible for continuity without transferring stale semantic/resource identity. |
| **BLOCK-372-RETARGET-EVALUATOR** | Exact admitted parameter space/endpoints, timing/easing interpretation and current-value retarget procedure through HAL021; completion/interruption and reduced-motion/no-effect application. Do not assume arbitrary cubic-bezier x-inversion: current `animation.rs:219` ignores x controls. No easing repair or choice is selected here. |
| **BLOCK-372-COVERAGE-DEPTH-SHADOW** | Select one source-correct GPU technique and its complete R024/R025/R027/R028 interpretation, including depth/Mask/derivatives/N1/N4, original casters, visibility-qualified claims and unchanged semantic picking. Supply mathematical source/reference obligations and predeclared observable distinctions, without transplanting alpha or disabling qualified roles. |
| **BLOCK-372-TYPED-ABI** | Exact public/internal types, error precedence and program/layout/cache identity; source-to-packet-to-current-target validation. Select complete finite bytes/offsets/bindings and actual Device/capability checks without repurposing old material fields or adding a guessed bind group. Old no-effect source classes must retain their existing behavior. |
| **BLOCK-372-FINITE-RESOURCES** | Exact finite per-effect/per-group/target and aggregate CPU/GPU/program/upload work; overlap of active, pending, last-good, in-flight and retiring resources; reservations/queue-safe lease retirement through existing owners. Demonstrate capacity/OOM refusal and unchanged old admissible behavior. No cap or new allocation pattern is selected. |
| **BLOCK-372-TARGET-FAILURE-POLICY** | Exact typed installation/refusal/settle/retire dispositions for resize/inactive target, source replacement, failed preparation, unavailable resources and Device loss, including progress while no compatible target exists. Preserve HAL355's true requested/committed/last-good result and mandatory withdrawal; no automatic hidden reset or successful fallback. |
| **BLOCK-372-CONFORMANCE** | Exact source/host cases, available backend/Image observables, comparisons and support envelope before tests; causal cases in section 8, with current source/executable provenance. No borrowed tolerance, universal f32 claim, native appearance or physical component claim from a plausible image. |

## 11. Truthful document status

The documentary unit is complete only as this self-contained review candidate, its source concordance and unchanged-scope verification. The capability remains **ABSENT; DRAFT / INACTIVE / NOT BINDING**. Technical choices/adoption, implementation authorization, executable API/source proof, supported-backend qualification and JC native/visual acceptance are all **NOT GRANTED / NOT EXECUTED by this document**. A later attributable owner decision must close the relevant review blocks before a separately authorized engineering task; committing this draft does not close or activate them.
