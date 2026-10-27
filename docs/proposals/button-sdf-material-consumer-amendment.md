# Proposed appendix: Button SDF material consumer

**Status:** Proposed / Nonbinding — approval only; no execution admission.  
**Date:** 2026-10-25. **Design authority:** JC and Daedalus.  
**Scope:** additions to SPEC-HAL-012 §§7.1/9 and cross-references in 295A/266A.
Accepted specifications remain unchanged. Normative wording below is proposed.

## Pre-Flight

- Objective: draft the owner-selected optional Button material consumer contract.
- Mandatory startup and authority entry chain completed: unchanged live doctrine,
  PROJECT-ENTRY and constitutional readings rebound; applicable 012/295A/266A
  clauses, current consumer and isolated shader inspected; 309 read.
- Governing authority and status: 002/002A constitutional; adopted/binding
  012, 295A, 266A, 328, 354 and existing strict ordering under 359.
- Authority change, if any: none; this document proposes a scoped amendment.
- Target layer and existing state verified: 0.222.26-beta; current Button Image
  consumer uses its canonical rect; isolated GPU previews are not Button admission
  or JC visual acceptance.
- Owned mechanisms and files: this proposed appendix only.
- Named invariants: canonical geometry, resource ownership, current binding,
  strict Z, owner clipping, narrow retained replacement and product precedence.
- Forbidden behavior: implementation, implicit admission, fallback, global registry,
  per-Button GPU ownership, layout/input change or adoption of Proposed authority.
- Existing mechanisms inspected and reuse decision: existing ImageBinding,
  offscreen producer/publication and per-target preparation authorities.
- Relevant external or dependent boundaries: Button, renderer, shader and Showcase
  remain unchanged; current focus/capture authority is preserved.
- Test ownership and placement: no tests changed or executed; future consumer
  evidence is bounded below and requires separate authorization.
- Exact runnable verification commands and expected proof: document readback and
  scoped whitespace/link review only; no Cargo or native execution authorized.
- Output or artifact completeness boundary: one nonbinding appendix with three
  explicit adoption gates and exact proposed cross-reference text.
- SemVer and changelog impact: none; no release files changed.
- Git, history-rewrite, destructive, and external effects: none; no commit or push.
- Out of scope: default rollout, live material animation, new renderer API,
  InteractionPolicy, density, typography and other controls.

## Proposed addition to 012 §7.1: optional Button-owned projection

An optional typed SDF material projection SHALL belong to Button's paint output.
Its face SHALL map exactly to the canonical allocated Button rect. Shadow and
edge coverage SHALL be independently derived paint geometry; allocation, content,
input, hit, focus, navigation and accessibility rectangles SHALL NOT change.
The padded prototype texture SHALL NOT be stretched into the face rect or cropped
to discard its shadow. Explicit prepared product appearances retain precedence.

The projection SHALL consume immutable parameters and an already admitted current
ImageBinding. The existing renderer/resource authorities SHALL own producer
creation, preparation, publication and retirement. Button SHALL NOT own a device,
queue or custom GPU producer. This profile grants no arbitrary paint callback,
implicit material/shader registry, new renderer API or ordinary-widget custom-render
admission. Optional absence retains the existing configured appearance; failed
activation of a requested material is not optional absence.

## Proposed addition to 012 §9: coverage and lifetime

The typed material description SHALL distinguish the canonical face mapping from
four finite, nonnegative logical-pixel coverage outsets. It SHALL identify material
revision, same-SDF caster/radius, shadow offset, sigma, spread, alpha, effective
target scale and current binding generation/lifetime evidence. These are value
requirements, not a declaration of a new Rust API or historical-lease service.

**Gate 1 experimental disposition, JC/Daedalus 2026-10-25:** only the isolated
test shader uses Gaussian alpha multiplied by
`1 - smoothstep(2.5 * sigma, 3 * sigma, outside)`. It is unchanged through
2.5 sigma and exactly zero from 3 sigma. Sigma remains 1.3, offset (0, 1.1),
spread 0, opacity 0.10 light / 0.18 dark; radius and face lighting are unchanged.
This selected finite-support compromise is not an accepted production shadow
contract. Before the multiplier, alpha at 3 sigma is approximately 0.001111 light
/ 0.0019996 dark, both below 1/255; that comparison is not a visual acceptance.

The semantic shadow support is contained in the same translated SDF's
`outside < R`, with `R = 3 * sigma = 3.9` logical pixels. Face AA is separate.
In the prototype's axis-aligned mapping `p = pixel.xy / s - center`, s is physical
pixels per logical pixel (1 or 2). The rounded-rect SDF is 1-Lipschitz, so an
adjacent physical-pixel difference along either axis is at most `1/s` in logical
distance. Thus WGSL's screen-space `fwidth(d) = abs(dpdx(d)) + abs(dpdy(d))`
is conservatively at most `2/s`; `aa = max(fwidth(d), 0.5/s)` is also at most
`A = 2/s`. The face smoothstep is zero for `d >= aa`. This derives fragment-center
containment A=2 logical pixels at 1x and A=1 at 2x, not a bound inferred from images.

Combining those supports gives center-sampled outsets left/right `max(A, 3.9)`,
top `max(A, 2.8)`, bottom `max(A, 5.0)`: (3.9, 3.9, 2.8, 5.0) at both tested
scales. If coverage means whole raster pixel cells rather than fragment centers,
add half a physical pixel per axis: conservative outsets are
(4.4, 4.4, 3.3, 5.5) at 1x and (4.15, 4.15, 3.05, 5.25) at 2x. These are
shader-derived experimental containment profiles under uniform axis-aligned
sampling, not production damage/clip guarantees or a floating-point error
certificate. Actual target sampling/filtering, derivative precision and retained
coverage admission remain gate 3; preview padding proves none of them.

All coverage SHALL remain inside the current owner's admitted clip, scroll,
surface and main/overlay scope. No ancestor clip escape or extra layout/scroll
extent is permitted. Declared ordering SHALL be strictly
`shadow < face < content < focus`; a baked shadow/face image must preserve that
internal order. Existing focus/capture qualification and focus geometry remain
independent of the material.

Material replacement, parameter change, binding revocation and removal SHALL
invalidate only the owning paint output and necessary ancestor composition,
accounting for old and new derived coverage in existing culling/damage paths.
Equal published values require no work. Preparation SHALL publish a coherent
material revision, face mapping, target basis and current binding before Paint;
Paint SHALL NOT prepare resources or sample animation.

Requested activation SHALL reject missing, stale or incompatible binding evidence.
Later generation/lease expiry or revocation SHALL follow the resource owner's
explicit unavailable/failure path with narrow invalidation: no stale texture,
implicit fallback or fabricated success. Resource lifetime SHALL cover submitted
sampling; producer replacement/retirement SHALL preserve 295A's queue ordering and
unregister-before-final-drop rules. Gate 2 must name the actual applicable lifetime
evidence and failure transport; this draft creates neither.

## Exact proposed cross-reference text

Append to [295A §3.2/§3.3](../specs/SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md):

> The Button SDF material consumer, only upon explicit adoption of its scoped
> SPEC-HAL-012 §§7.1/9 profile, may consume output from a specifically admitted
> producer owned by the existing renderer/resource authority. Button's typed
> paint projection grants neither CustomRenderAdmission nor GPU ownership.
> Publication remains a registered sampled view with current ImageBinding;
> its admitted Button consumer owns face mapping, derived coverage, clip and Z.
> Producer identity, lifetime/generation evidence and failure transport must be
> explicitly admitted before this profile executes.

Append to [266A §3.4](../specs/SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md):

> The explicitly adopted Button SDF consumer profile does not create another
> preparation callback or admit an ordinary Button as a custom-render participant.
> Its admitted producer/resource owner prepares from immutable published material
> parameters/revision and existing renderer-owned target metrics after layout,
> before retained Paint. Derived coverage may affect offscreen preparation extent
> only within that admitted target profile; it never changes canonical layout,
> hit or focus geometry. No Timeline capability or resource preparation moves to
> Button Paint.

## Three binding adoption gates

1. **Finite coverage — experimental policy selected, production adoption pending:**
   the isolated shader now has the bounded tail and derived AA profiles above.
   This resolves the unbounded-tail experiment only; it does not adopt Button
   coverage or close gates 2/3.
2. **Producer and binding lifetime — OPEN; source disposition 2026-10-25:**
   **Existing lifecycle primitives ready: yes. Complete 4E Button producer
   admission/lifetime/failure guarantee ready: no.** The selected resource owner
   remains the existing renderer/custom-render infrastructure; Button owns no GPU
   producer, device, queue, registry or lease.

   - **Construction/publication:** `CustomRenderPass::new` / `new_with_filter`
     allocate the front/back textures from supplied baseline `GpuResources`;
     `new_unpublished` defers initial publication
     (`src/renderer/custom_render_pass.rs:273–345`). `begin_frame` targets the back;
     `submit_and_swap_deferred_registration` submits on the retained queue before
     swapping, and `submit_and_swap` queues front registration (426–462).
     `register_front_now` calls `WgpuRenderer::register_image_from_view[_nearest]`
     (413–424). These are explicit caller-operated primitives, not an already
     installed renderer-owned 4E producer.
   - **Retirement:** `destroy` unregisters before releasing textures (495–501).
     `destroy_deferred` retains textures in `PendingImageUnregistration`
     (392–410, 503–509); `WgpuRenderer::drain_pending_image_registrations`
     unregisters before dropping those retained textures
     (`src/renderer/wgpu_renderer.rs:4906–4978`). `Drop` only debug-asserts explicit
     destruction (`custom_render_pass.rs:655–661`); it is not automatic retirement.
     295A INV-295A-008/009 remain same-queue, unregister-before-drop and baseline
     device-lifetime contracts, with no recovery or historical lease inferred.
   - **Current evidence/revocation:** `WgpuRenderer::admit_image` issues the current
     registration's `ImageBindingIdentity { texture_id, generation }`
     (`wgpu_renderer.rs:4758–4795`). `GpuResources::request_image_binding` and
     `ImageBindingRequest::try_resolve` provide deferred CPU evidence; pending is
     not admitted (`wgpu_renderer.rs:793–798`, `image_binding.rs:231–264`).
     `ImageBinding::availability` reports Unregistered, Replaced,
     RendererDestroyed or DeviceLost; the binding explicitly owns no GPU handle
     and extends no resource lifetime (`image_binding.rs:48–106, 156–187`).
     Replacement/unregistration revoke the old generation
     (`wgpu_renderer.rs:4797–4802, 4987–4992`). Its observer queue wakes and
     `RetainedImageDependencies::invalidate` dirties only dependent owners before
     retained painting (`src/core/app.rs:4101–4138, 4636–4638`).
   - **Failure policy already implemented:** `Button::set_appearance` rejects
     unavailable evidence before replacing the requested style
     (`src/widgets/button.rs:370–417`). Final Image batch validation rejects absent,
     obsolete-generation or unavailable registrations: Debug panic, Release
     rejection with warning, never substitution of a newer registration
     (`wgpu_renderer.rs:6703–6741`; ordinary 263B INV-263B-004 and 012 §12).
     That release omission is not a complete-material success or an implicit
     Solid fallback; pure appearance resolution does not poll availability.
   - **Per-target boundary:** `WidgetTree::prepare_custom_render_participants`
     supplies final renderer-qualified metrics only to admitted participants
     (`src/core/widget_tree.rs:914–956`). `CustomRenderParticipant` returns
     `CustomRenderPreparationOutcome`; `CustomRenderPresentationBindings` validates
     identity and stores `(presentation_id, SurfaceId) -> texture_id`
     (`src/renderer/custom_render_prepare.rs:25–166`). It neither returns an
     `ImageBinding` generation nor a typed producer-failure result. Existing 266A
     permits absent-front omission; it does not establish complete Button material
     unavailability transport.

   **Narrow proposed dependency:** the admitted resource owner SHALL preserve
   submitted-front lifetime and obtain successful current binding evidence for the
   exact target/material revision before legal Button activation; queued registration
   or a bare texture ID SHALL NOT suffice. Reuse existing publication, admission
   and owner invalidation paths; add no hidden persistence or lease.

   **Remaining contractual gap:** explicitly admit the concrete 4E resource owner
   on that infrastructure and bind its target/material revision to current
   generation evidence, explicit retirement and producer-failure/unavailability
   delivery to the Button consumer. The generic pass, CPU binding and target table
   alone do not guarantee this complete relationship. No new API or failure policy
   is chosen here; gate 2 stays open, independently of gate 3's coverage admission.

   **Current-binding revocation observation boundary (2026-10-25):** the retained
   harness does use the real notification queue, not a simulated callback:
   `RetainedSceneTestHarness::frame_with_scene_inputs` enters `build_scene_reusing`
   (`src/core/app.rs:3229–3273`); retained Paint drains
   `RetainedImageDependencies::invalidate` (4130–4137, 4636–4638). Real
   `ImageBindingState::revoke` enqueues the identity for registered observers
   (`src/renderer/image_binding.rs:167–187`). `unregister_image` supplies the exact
   Unregistered cause (`wgpu_renderer.rs:4987–4991`); availability reports it
   without reviving the old generation. This is source evidence, not a newly
   executed SDF revocation result or proof of native wake delivery.

   The queue marks the dependent owner PaintOnly-dirty; it does not publish a
   typed failure into that widget's Update inputs. The present
   `RetainedSdfImageOwner` only publishes its requested visibility and would still
   emit the old binding after revocation (`src/tests/button_4e_sdf_prototype.rs:237–279`).
   An actual second GPU frame of that unchanged owner would hit the accepted
   INV-IMG-005 Debug compile panic; Release rejects/logs the Image batch
   (`wgpu_renderer.rs:6703–6741`; 263 §5.3, 263B INV-263B-004, 012 §12).
   A disappearance proof in the current Debug test therefore lacks an admitted
   consumer failure-publication/omission rule. Adding a Paint-time availability
   poll, manually requesting visibility off, or inventing a callback would not
   establish the requested existing failure bridge. No such substitute, Rust edit
   or test run is made here. Gate 2 remains open for that exact owner decision;
   CRAFT12's tested explicit material removal is not relabeled as revocation proof.
3. **Executable consumer scope:** admit and prove the exact Button face/expanded
   coverage mapping, target/clip profile, strict ordering and old-coverage removal
   at 1x/2x. Current isolated previews do not establish this consumer capability.

### Owner-selected candidate gate2 failure settlement

**Proposed / Nonbinding — owner-selected fail-closed publication refinement,
2026-10-25.** This refines the preceding candidate's Update-publication wording;
it is not implemented or adopted. Gates 2 and 3 remain OPEN.

**Typed semantic contract, not an existing Rust API:** for each current material
request, the renderer/resource-owned producer commits one immutable status,
qualified by material owner, SurfaceId, material revision and the same immutable
266A target-metrics basis used for preparation. It has exactly two outcomes:

- **Ready:** the current admitted ImageBinding identity and generation, with
  verified availability, matching target/revision and front lifetime covering
  sampling. A queued texture ID, previous generation or last good image is not
  Ready. The current binding is CPU evidence, not ownership or a content lease.
- **Unavailable:** explicit resource-owned cause and material revision for that
  same owner/target. A binding revocation identifies the exact withdrawn
  identity/generation and preserves the meanings of Unregistered, Replaced,
  RendererDestroyed and DeviceLost. A producer failure before binding issuance
  must remain an explicit producer-owned cause, not a fabricated binding failure.

Intentional optional absence is outside this requested-material status, not a
third outcome. Uncommitted or missing evidence must never be treated as Ready.
Initial activation lacking required evidence rejects atomically without replacing
the previously valid requested selection; that preservation does not authorize
rendering a stale projection of the preserved selection.

**Phase reconciliation and ONE missing source bridge:**
`prepared resource output -> current binding admission -> committed material
status -> owning Button paint-facing snapshot` is required, not implemented.
The framework must expose the committed status AFTER authorized per-target
preparation and BEFORE retained Paint. Request/material inputs remain Update-owned;
this is not permission to rerun Widget Update or prepare resources in Paint.
It grants an ordinary Button no CustomRenderParticipant status.

Current 266A §4 orders Update, final layout, per-target preparation, retained
Paint, then queued-registration draining before Compile. Its
`CustomRenderPreparationOutcome` carries a change flag and optional presentation
binding; the current per-target table maps presentation identity/SurfaceId to a
texture ID (`src/renderer/custom_render_prepare.rs:25–73,95–166`). It carries
neither this revision-qualified status nor current ImageBinding evidence. A
queued registration drained only after Paint cannot satisfy the proposed
pre-Paint Ready commitment. No existing hook is claimed: binding admission must
specify that bridge's registration/evidence ordering, atomic commit point and
late-failure handling without assuming a second Update or choosing a new API,
callback mechanism or thread model here.

**Fail-closed consumption and recovery:** with a current request and committed
Unavailable status, the Button publishes conceptual `MATERIAL_UNAVAILABLE`, omits
the stale material Image and removes old E through ordinary owner-local Paint
invalidation and necessary ancestor composition. Content text, independent
FocusCue, canonical layout/hit geometry and input semantics persist; the Button
does not disappear. There is no synthesized Solid/default/NinePatch, stale-image
fallback or silent visual-success claim. The cause remains observable to the
owner separately from optional absence. Current clips and
`shadow < face < content < focus` remain unchanged.

Recovery requires a NEW successful producer publication matching the current
owner/target/material revision, with newly admitted current binding generation,
then a committed Ready snapshot through the admitted bridge. Obsolete status or
failure for an older tuple cannot replace a newer valid commitment; revoked
generation evidence never reactivates. Producer ownership, failure reason,
submission and unregister-before-drop retirement remain with renderer/295A/266A;
no GPU resources enter Button, no global registry or historical lease is added.
INV-IMG-005 strict Debug validation remains intact as the last resort.

**Existing evidence and remaining approval boundary:**
`src/renderer/image_binding.rs:48–53,156–187` defines binding failures/revocation;
`src/core/app.rs:4101–4138,4636–4638` maps their notifications only to retained
owner dirtiness; `src/renderer/wgpu_renderer.rs:4987–4991,6703–6741` unregisters
and rejects stale Images. None implements the missing committed-status bridge.
JC must explicitly adopt that bridge, exact tuple-matching/lifetime checks and
phase cut-off/late-failure rules, with coordinated 012/295A/266A/354 wording.
328 focus/capture authority and 263/263B failure meanings remain unchanged.

**Exact JC approval sentence to request; not approval already received:**

> I, JC, adopt the 2026-10-25 “Owner-selected candidate gate2 failure settlement”
> with its fail-closed publication refinement in
> docs/proposals/button-sdf-material-consumer-amendment.md as the scoped binding
> Ready/Unavailable policy for optional Button-owned SDF material, require explicit
> admission of the post-preparation/pre-Paint committed-status bridge and its
> target/revision/generation, lifetime and failure-ordering checks through
> coordinated 012/295A/266A/354 wording before implementation, preserve 328,
> existing ImageBindingFailure meanings and INV-IMG-005 strictness, and grant no
> execution acceptance or closure of gates 2 or 3 by this decision.

**One minimal acceptance proof — separate gate3-dependent slice, not approval:**
after binding admission, one persistent real retained owner/surface first consumes
Ready, then a real revocation or producer failure commits Unavailable with the
owner-visible exact cause/revision. The next ordinary frame emits no obsolete
Image, clears old E, retains the unrelated peer, and preserves content/focus and
canonical geometry. No manually changed visibility or Paint-time availability
poll substitutes for the bridge. Actual Button consumer admission, default
rollout and native visual acceptance remain separate.

### Proposed phase-order decision: staged admission

**Proposed / Nonbinding, 2026-10-25 — one candidate for JC decision, not an
existing permitted Button hook.** Preserve the current post-Paint registration
drain and stage new generation admission across two application frames:

1. **Frame A, ordinary Update:** publish the prospective resource-owned material
   revision/input without activating a Button selection lacking binding evidence.
2. **Frame A, final layout then authorized 266A preparation:** the admitted resource
   owner prepares/submits the candidate front and queues registration plus its
   existing CPU admission request. Paint A cannot consume that queued identity as
   Ready; a prior requested selection is preserved only under its own valid status.
3. **Frame A, existing post-Paint drain:** register the front, issue its actual
   generation evidence and notify completion. Do not splice it into Paint A's
   already assembled scene. Existing reused-scene servicing still applies.
4. **Frame B, its single ordinary Update:** consume that completed evidence and
   validate current availability before atomically admitting the requested
   selection; missing/rejected evidence leaves the previous selection unchanged.
5. **Frame B, final layout then per-target preparation:** verify the same material
   revision, renderer-owned target basis and published front. Stable inputs reuse
   that front; a swap, re-registration or changed target/revision cannot reuse the
   older binding as Ready and requires fresh staged evidence.
6. **Frame B, proposed engine-owned commit, before retained Paint:** classify and
   commit Ready or Unavailable for the exact current tuple into the paint-facing
   snapshot. This only projects the already Update-admitted request; it is not
   post-layout selection activation, a second Widget Update or preparation in
   Paint. The concrete commit hook still requires binding admission.
7. **Frame B, retained Paint then existing drain/Compile/Execute:** consume only
   that committed immutable status, with normal owner-local invalidation/removal.

**Source basis:** 263 §5.3 explicitly makes admission completion enable the next
legal Update, not post-layout activation (171–196);
`src/renderer/wgpu_renderer.rs:4955–4976` resolves requests/notifies completion and
`src/core/app.rs:4156–4160` services requested admission on reused scenes. 266A
§4 preserves final-target preparation before Paint and registration draining after
Paint; INV-266A-009 requires reuse for stable inputs. Neither that ordering nor
the current preparation outcome/table implements step 6.

**Prerequisites and cut-offs:** the concrete producer remains explicitly admitted
under renderer/295A/266A, never through ordinary Button participant status. Every
commit matches material owner, SurfaceId, material revision, the current 266A
target-metrics basis and exact ImageBinding identity/generation on the same
baseline renderer/device. Its front must remain valid for sampling under existing
submission/retirement ownership; CPU evidence adds no lease. An obsolete result
or failure cannot replace a newer tuple. Known failure at the proposed commit
cut-off commits Unavailable, not stale Ready. Failure after that cut-off cannot
rewrite the frozen snapshot, trigger late Update or justify a Paint-time poll:
existing final Compile generation/availability validation remains mandatory, with
no substitution or visual-success claim, and owner-visible settlement belongs
to the next authorized publication cycle. This late-failure rule is proposed;
no new frame-failure transport or device-recovery guarantee is inferred.

**Necessary owner choice, then stop:** JC must explicitly approve or reject this
staged ordering, admit the concrete post-preparation/pre-Paint commit boundary
and its failure cut-off/settlement rule through coordinated 012/295A/266A/354
wording. Current source supplies no such Button commit hook. Focus/Capture under
328 is unchanged; gates 2/3 remain OPEN and no implementation is authorized here.

**Existing-path A/B probe — source-only harness boundary (2026-10-25):**
`RetainedSceneTestHarness::frame_with_scene_inputs` runs ordinary retained Update/
layout/Paint, returns scene roots, and recycles scene storage; it receives no
renderer and drives neither post-Paint registration draining nor admission-result
wake delivery (`src/core/app.rs:3229–3291`). The real queue APIs do exist:
`GpuResources::request_image_binding`, renderer registration/admission draining
(`src/renderer/wgpu_renderer.rs:793–798,4906–4978`), and the App reused-scene
servicing helper (`src/core/app.rs:4156–4160`). Their existence is not an automatic
A/B event path in this retained harness. The current isolated prototype uses
`register_front_now` followed by direct `admit_image`
(`src/tests/button_4e_sdf_prototype.rs:605–622`); its retained owner starts with an
already-admitted binding, not an admission-result receiver (215–245).
Manually registering a front would not prove queued delivery; manually driving
the drain could exercise that component but would not establish the missing
existing harness drain/wake integration. Under this probe's stated boundary no
test source is changed and no test/build is run. No absence of the underlying
production queue is claimed. A genuine existing frame-owner test boundary is
needed for the requested A/B integration evidence; post-preparation/pre-Paint
committed status and failure ordering still separately require JC binding
admission, and gates 2/3 remain OPEN.

## Recommended acceptance slice

After those gates close, authorize only an opt-in static resting light/dark
material on a real Button in ordinary Showcase. Require exact canonical face
mapping, unchanged owned content/input/focus/layout, product-style precedence,
admitted clipped shadow coverage and narrow retained replacement/removal at 1x/2x.
Keep JC visual comparison separate from functional evidence. Default rollout,
continuous hover/press material projection and new artistic parameters remain
outside this slice.
