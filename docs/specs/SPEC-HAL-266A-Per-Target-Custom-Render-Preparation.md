# SPEC-HAL-266A: Per-Target Custom Render Preparation Boundary

> **Paired amendment status — Proposed (2026-10-05):** The scoped
> SPEC-HAL-363/364 text in this document is part of the proposed paired adoption
> package, not an independent adoption or implementation claim. It becomes
> effective only with joint adoption of
> [SPEC-HAL-363](SPEC-HAL-363-Transient-Presentation-Coordination-and-Lifetime.md)
> and [SPEC-HAL-364](SPEC-HAL-364-Presentation-Occurrences-Coverage-and-Execution-Admission.md)
> and their required scoped amendments. The existing declared status and
> implementation evidence apply to the pre-existing contract. All unlisted
> clauses and ordinary-owner boundaries remain unchanged.

**Status:** Adopted / Binding
**Date:** 2026-08-21
**Amendment Type:** C — Structural Amendment
**Amends with literal replacement text:** SPEC-HAL-295 INV-295-RSZ1
**Parent scope read subject to this amendment:** SPEC-HAL-266 §§2, 4, 5, and 8; SPEC-HAL-295 §§4.2–4.3, 4.8, 5, 7, and 13
**Depends on:** SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-021, SPEC-HAL-024, SPEC-HAL-082, SPEC-HAL-158, SPEC-HAL-266, SPEC-HAL-295, SPEC-HAL-295A, SPEC-HAL-354
**Extended by:** SPEC-HAL-355 (Adopted / Binding; 3D-viewport specialization of the per-target preparation boundary without changing its authority)
**Observation extension:** SPEC-HAL-361 (Adopted / Binding; canonical App attempt identity in the existing metrics boundary, with immutable results observed after rendering)
**Runtime scope:** Canonical `App::run` path

**Scoped App-density amendment — Accepted / Binding (2026-10-16):** JC's mandate
records Daedalus acceptance of HAL-024 Layer E (`ec307c53`). In this contract,
`DPR`/`scale_factor` means the admitted target physical/logical ratio: `E = D × S`
for an App-owned target, or its explicitly supplied admitted ratio otherwise.
Raw OS density and App preference remain outside participant authority.
Implementation proof for App UI Scale is pending; proposed 363/364 text remains
inactive and all unrelated owner boundaries are unchanged.

This amendment is adopted and binding. It defines the target-metrics boundary
implemented by Halcyon's canonical `App::run` path, with Plot as its proving
custom-render participant.

---

**Button material contract and implementation admission.**
Contract adoption does not establish source conformance. The existing renderer
and resource owners must verify producer identity, typed request/publication and
commit transport, precise failure causes, generation protection and the actual
Button content/focus/retained integration before execution is claimed.
Unresolved implementation admission remains unresolved and requires Daedalus/JC
resolution, not executor invention. This correction selects no new source, ABI,
target, runtime, material default or consumer behavior and adopts no Proposed
SPEC-HAL-363/364 clauses.
Verification establishes conformance and evidence; it does not admit another
source, ABI, target, runtime, capability or consumer, or lift an unresolved
admission. Such extensions require a separate governing-owner decision.

## 1. Purpose

SPEC-HAL-266 correctly makes DPR a per-surface renderer authority and forbids
DPR-dependent layout. SPEC-HAL-295 nevertheless sizes custom offscreen textures
during layout from `GpuResources::scale_factor`, a single primary-window
snapshot. The live Widget contract has no mutable, target-aware boundary after
final layout and before immutable paint.

That gap makes a custom renderer unable to satisfy all three requirements at
once:

1. layout remains purely logical and target-independent;
2. offscreen resources match the current target's physical pixels;
3. paint remains immutable image emission with no allocation or GPU work.

This amendment introduces one opt-in participant-local callback at the live
post-layout, pre-paint boundary. The engine supplies an immutable per-target
metrics snapshot and retains all DPR and logical-to-physical conversion
authority. This is not a new all-Widget frame phase.

---

## 2. Ownership of This Amendment

SPEC-HAL-266A owns:

1. the timing of target-metrics delivery to custom-render participants;
2. the immutable metrics supplied at that boundary;
3. renderer-owned logical-to-physical extent and pixel-coverage conversion;
4. per-target isolation and invalidation;
5. the prohibition on layout-time or global-DPR custom resource sizing;
6. structural absence when no participant is registered.

SPEC-HAL-295A owns permission to hold and operate on GPU resources.
SPEC-HAL-263A owns the alpha contract of any front view published as an Image.
This amendment grants neither permission and redefines neither contract.

---

## 3. Normative Definitions

### 3.1 Final Logical Rect

The final logical rect is the target-local absolute paint rect held by the
`WidgetTree` after layout, absolute-position propagation, viewport propagation,
and every post-layout stabilization step have completed successfully for the
current application frame. Cached geometry remains final when `layout_tree()`
legally reuses a clean root.

If post-layout synchronization defers layout to another frame, no participant
callback runs from the incomplete frame.

### 3.2 Target Metrics Snapshot

For one custom participant and one target, the engine supplies an immutable
snapshot containing at least:

```text
SurfaceId
final logical rect
final logical viewport
target logical extent
current positive finite effective ratio E (existing DPR field)
target physical extent
physical render extent
physical composition coverage, or Inactive when no target pixel is covered
```

The snapshot is derived from the same per-surface renderer state used by that
target's `SceneBuilder`, compile, scissor conversion, and execution.

HAL-024 E.3 owns App revision/admission and effective readback. The target snapshot
must correspond to that admitted basis; participants receive the final ratio and
physical extents, not a separate App multiplier. Equal effective metrics retain
existing cache reuse; a changed App revision is not permission for resource churn
when its actual target dependencies are unchanged.

### 3.3 Physical Render Extent and Composition Coverage

The **physical render extent** is the target-density texture extent for the
participant's complete final logical width and height. It owns offscreen texture
allocation and participant-local viewport dimensions; it has no absolute target
position.

Each axis is the nearest integer to `logical extent × DPR`. This is a local-size
density projection: fractional target position, clipping, and occlusion cannot
resize the participant's complete offscreen resource.

The **physical composition coverage** is the half-open integer target-pixel
region covered by the participant's final logical rect after target bounds and
the final logical viewport are applied. It owns visibility and target-pixel
alignment. It does not silently crop or stretch the participant's full-UV Image.

These values are distinct. The current `CustomRenderPass::PhysicalRect` stores
`x` and `y`, but live offscreen texture creation consumes only `width` and
`height`; that storage shape is not proof that one rect can own both allocation
extent and target coverage.

For an unclipped rect, pixel-center phase can make composition coverage one
pixel narrower or wider than the nearest-integer render extent. That difference
is raster sampling phase, not destination scaling: the production Image quad
still spans the final logical rect with full `[0, 1]` UVs, and source texture
dimensions do not change its vertices or target coverage. Deriving allocation
from coverage would instead resize or resample the full logical content merely
because its fractional origin moved, or would crop it when visibility changed.

**363/364 scoped amendment:** Moving a presentation mask or occurrence SHALL NOT resize the
participant resource to its crop, rewrite full-UV interpretation or fabricate
another target-metrics snapshot. Full content extent and visible coverage remain
distinct under SPEC-HAL-364.

### 3.4 Custom Render Preparation

Custom render preparation is an opt-in participant-local capability callback
invoked by the engine after final layout and before retained paint. It permits
an admitted SPEC-HAL-295 participant to mutate only its GPU cache and lifecycle
state using the immutable target metrics.

It is not a general Widget update, layout, or paint callback.
It receives no Timeline or animation mutation/sampling capability. When animated
state is required, the owning widget samples SPEC-HAL-021 during the earlier
Widget update phase and publishes a complete immutable value/revision that
preparation consumes as an already-authorized input.

**Scoped optional Button SDF requirements — 2026-10-25:**

Section 4's scoped material commit belongs to the engine/resource publication
owner, not the participant's preparation capability. It grants no additional
Widget Update, semantic mutation, Timeline access or ordinary Button participant
status.

**Button material resource producer.**
SPEC-HAL-295A §3.3 assigns this existing non-Widget producer to the canonical
App-runtime/renderer-resource owner, qualified by atomic K and the Button's
TreeWidgetId mount lifetime. It does not use the WidgetTree participant marker or
§3.5's node index. Preparation consumes the same immutable renderer-owned target
basis and already-published inputs under §4's staged order and material-commit
requirements.

Ordinary Button gains no custom-render participant status, second Update,
Timeline access, Paint-time resource work or all-Widget discovery. Generation
protection, explicit unregister-before-drop and certified retirement remain
mandatory. No additional producer mechanism, GPU lease/fence API, runtime or
execution admission is supplied by this ownership contract.

### 3.5 Registered Participant Set

The `WidgetTree` maintains a typed `NodeId` index of admitted custom-render
participants, populated during node insertion and pruned during node removal.
Only those indexed nodes are visited. The engine reads each node's final
geometry directly and invokes its mutable participant capability directly; it
does not rediscover participants by traversing every Widget.

Index admission requires the opaque SPEC-HAL-295A `CustomRenderAdmission`
public opt-in marker. Implementing `CustomRenderParticipant` alone cannot
register a Widget. The marker records deliberate participation only; it does
not authenticate a Device or Queue or waive any SPEC-HAL-295A lifecycle
invariant.

---

## 4. Boundary Ordering

**Button material ingress and execution.**
The existing material request is published in the one ordinary Update; it cannot
activate selection post-layout. Private source/ABI admission is separate from
resource dispatch and current Ready evidence. Staged post-Paint registration,
next-Update consumption, the post-preparation/pre-Paint commitment, live-mount
checks, strict late-failure validation and independent content/focus geometry
remain unchanged. Neither source availability nor compilation proves execution.
For the retained WidgetTree target being built by canonical `App::run` (the base
surface in the live runtime):

```text
SPEC-HAL-042 captures one frame time, completes pre-routing scroll/input, and
advances Timeline once
    ↓
event routing may start/cancel animation handles
    ↓
Widget update samples Timeline read-only and publishes immutable owner state
    ↓
logical layout reaches its final result
    ↓
post-layout projections / anchors / reveal / scroll synchronization stabilize
    ↓
deferred-layout frames return without preparation
    ↓
layout-transition binding and visual-rect interpolation complete
    ↓
engine iterates the typed participant NodeId index only
    ↓
engine snapshots SurfaceId + final geometry + target metrics per participant
    ↓
participant-local preparation mutates GPU cache/lifecycle only
    ↓
front-view registrations needed by this frame are queued; the aggregate result
records whether front publication changed
    ↓
retained paint materializes the scene, reusing cached fragments where valid
    ↓
renderer drains registration state before compile
    ↓
compile / RenderGraph execute / present
```

The live insertion point is inside `build_scene_reusing()` after
`LayoutAuthority` has ended, after its deferred-layout exit, and before
`paint_tree_reusing()`. It runs even when clean layout geometry was reused.

Front publication does not require local Widget repaint when the participant's
stable `texture_id`, Image geometry, and Image semantics are unchanged. Instead,
the aggregate preparation outcome MUST:

1. force scene materialization for that frame;
2. contribute to `SceneBuildOutcome::visual_changed` (or an equivalent explicit
   presentation signal); and
3. therefore contribute to `App::run`'s `should_present` decision.

`front_publication_changed` is a presentation result, not a Widget invalidation
request or a second semantic authority. It MUST NOT dirty update or layout,
schedule a second update/layout pass, or grant the participant any update,
layout, paint, scene, or compositor mutation capability.

`paint_tree_reusing(force_scene = true)` may materialize the SceneGraph from the
clean retained root fragment; `build_fragment()` returns that cached fragment
without repainting or descending through the tree. This preserves retained
fragment reuse and avoids a second full traversal. If scene-visible image
identity, geometry, tint, or UVs change, ordinary paint invalidation is still
required.

The metrics snapshot remains immutable through callback, retained paint,
compile, and execute. A platform/App scale change admitted after the snapshot takes
effect in the next application frame and invalidates affected target-specific
custom resources there. Runtime child-window modal scenes are not additional
WidgetTree targets and are not swept by this callback.

---

**Button material publication and commitment.**

Existing registration draining remains after retained Paint. Frame A's ordinary
Update supplies prospective material inputs; authorized final-target preparation
queues a front and admission request. Paint A SHALL NOT consume queued evidence
as Ready. The existing post-Paint drain registers, admits the actual generation
and notifies completion, without splicing it into that assembled scene. Frame B's
single ordinary Update consumes and validates completed evidence before requested
selection admission. Final layout and per-target preparation then verify the
same K/front; changed target/revision or re-registration requires fresh evidence.

A NEW scoped engine-owned commit boundary SHALL follow that preparation and
precede retained Paint, atomically freezing K plus Ready/Unavailable into the
owning Button's paint-facing snapshot. It projects the already Update-admitted
request; it SHALL NOT activate selection post-layout, rerun Widget Update,
mutate semantic/control state, sample Timeline, prepare in Paint or assume an
ordinary Button is a CustomRenderParticipant. This bridge is not supplied by
the current preparation outcome or texture-ID table and requires explicit
implementation admission. Stable inputs reuse their valid front, not re-register
it each frame.

Failure known by the commit cutoff SHALL commit Unavailable, never stale Ready.
Failure discovered after cutoff SHALL NOT rewrite the frozen snapshot, trigger
late Update or introduce Paint-time resource polling. Existing final Compile
generation/availability validation remains strict: Debug INV-IMG-005 and Release
rejection/logging are unchanged, with no substitution or visual-success claim;
owner-visible settlement occurs in the next authorized publication cycle.

**Generation custody across the frame lifecycle.**
The Button material obeys SPEC-HAL-295A §3.3's dual CPU/GPU generation custody.
Retained scene/draw-plan assembly begins CPU custody; only terminal no-submit
cancellation or actual sampling submission hands it off. The post-submit callback
certificate governs eventual retirement. Compile, encoding, presentation and
frame advancement are not substitutes for that certificate. The post-Paint
registration drain SHALL NOT revoke a generation under either custody.

The existing phase order and staged publication remain unchanged. No second
Update, Paint-time resource poll or additional execution admission follows.
Uncertified old-front swap, failure transport, integration or bounded shutdown
retirement cannot be reported complete.

**Prepared endpoint execution.**
The existing endpoint-pair mechanism uses atomic K with the stable material-basis
revision independently of the current checked press request revision. Both
complete endpoints are rendered in the same authorized preparation into one
bounded two-cell target. Neither cell is Ready before the whole frozen front has
genuine completed admission. Post-Paint draining and cold frame commitment remain
unchanged.

An unchanged current K/binding needs no producer, registration or GPU-completion
cycle for a press transition. Pre-Paint consumes the current ordinary Update
snapshot and freezes its exact endpoint UV plus checked request revision into
owner-local paint input. Changed UV/request projection invalidates only that
owner and necessary ancestor composition. An interaction revision alone does
not change the resource basis. Changed profile/theme, mount, surface or actual
target/geometry basis requires fresh admission with no stale continuation.
Late-failure/strict Compile rules, one Update, participant absence, Paint purity
and whole-generation custody remain.

## 5. Renderer-Owned Pixel-Coverage Conversion

Live renderer behavior is narrower than the original draft assumed:

- Image quad edges remain logical until `Globals::view_proj` maps them to the
  physical target;
- ordinary 2D passes use the full target viewport; there is no per-Widget GPU
  `set_viewport` conversion;
- `FrameConstants::clip_rect_to_scissor()` currently clamps in logical space and
  rounds origin and extent independently; and
- its test helper manually mirrors that algorithm instead of sharing one owner.

Duplicating the current `round(origin × DPR)` / `round(extent × DPR)` code in
this amendment would canonize a second conversion without proving that it covers
the same pixels as the production Image quad and clip. This amendment therefore
defines an equivalence law, not an independent arithmetic clone.

Given one immutable target snapshot and final participant geometry:

1. every logical input must be finite; DPR must be positive and finite; target
   physical dimensions must be nonzero;
2. the engine derives the full logical render size from the final logical rect
   and the visible logical coverage from intersection with the target bounds and
   final logical viewport;
3. one renderer-owned conversion implementation derives the origin-independent
   nearest-integer physical render extent, the absolute-edge physical
   composition coverage, and GPU scissor/viewport values that represent those
   logical regions;
4. the physical composition coverage MUST equal the target-pixel coverage of
   the production Image quad under the same `Globals::view_proj`, target bounds,
   and clip state; origin and extent may not be rounded independently unless
   production-raster evidence proves that policy has this equivalence;
5. the same production helper, not a copied test oracle, MUST serve
   `FrameConstants::clip_rect_to_scissor()` and custom preparation;
6. empty logical render size or empty physical composition coverage yields
   `Inactive`; the engine does not allocate a synthetic 1×1 custom target; and
7. participants receive the final extent and coverage values and cannot repeat,
   reinterpret, or override the conversion.

The shared helper is the sole renderer coordinate-conversion owner and operates
only on immutable value inputs. `FrameConstants::clip_rect_to_scissor()` and
custom preparation are sibling consumers of its value outputs; custom
preparation must not receive or depend on `FrameConstants`, `PassContext`, a
RenderGraph node or attachment, or any other renderer-private graph state.

Until the shared renderer helper and fractional-edge production proof exist,
the current scissor function is live behavior but not sufficient adoption
evidence for this amendment.

---

## 6. Binding Invariants

### INV-266A-001 — Post-Layout, Pre-Paint Timing

The participant-local callback runs only after final logical layout, all
post-layout stabilization, and the deferred-layout exit, and before retained
paint for the same target and application frame. It must not run from inside
layout or paint.

### INV-266A-002 — Renderer-Owned Target Authority

`SurfaceId`, DPR, logical target extent, and physical target extent come from
the renderer's per-target authority. A Window, OS query, cached primary-window
value, or participant-chosen value is not a legal source.

### INV-266A-003 — One Immutable Snapshot

Preparation, SceneBuilder/PaintSink, compile, and execute for a target use one
coherent target-metrics snapshot. DPR, physical render extent, and composition
coverage cannot change midway through those operations.

### INV-266A-004 — Layout Remains Logical

Layout receives and produces logical coordinates only. It cannot allocate,
resize, or choose physical custom-render resources from DPR. Final layout may
record logical geometry; it does not consume target metrics.

### INV-266A-005 — GPU Cache and Lifecycle Mutation Only

During preparation, a participant may:

- create, resize, retire, or reuse participant-owned GPU resources;
- update render-local GPU buffers, uniforms, and rebuildable caches from
  already-authorized inputs;
- encode or submit participant-owned offscreen work only as permitted by
  SPEC-HAL-295A;
- queue front-view registration or unregistration through the declared image
  lifecycle.

Already-authorized inputs may include an immutable widget-owned value/revision
published during same-frame Update under SPEC-HAL-021 and SPEC-HAL-354. The
participant cannot receive a Timeline handle/capability, sample or advance
Timeline, or derive and write a new semantic value back to widget/application
state.

It must not mutate layout results, WidgetTree structure, application/domain
state, interaction semantics, navigation, compositor intent, or another
participant's state.

**363/364 scoped amendment:** Preparation MAY cooperate with a SPEC-HAL-364 resource lease only
through existing GPU-cache/lifecycle authority and already-published immutable
inputs. It SHALL NOT decide choreography, mutate Timeline, defer semantic
teardown or introduce a second preparation callback/pass.

### INV-266A-006 — Paint Is Image Emission Only

Paint emits an `ImageNode` containing either a target-independent registered
texture identity or an opaque admitted target-bound presentation identity.
Paint never reads or chooses `SurfaceId` or an actual target front. During
per-surface `DrawPlan` materialization, the engine resolves a target-bound
identity through the immutable preparation bindings for the same target
snapshot; an absent binding omits that Image. Resolution performs no GPU or
lifecycle mutation and lowers to the unchanged ordinary Image primitive.

Paint performs no device query, DPR conversion, GPU allocation, resize, buffer
write, encoding, submission, registration, or lifecycle mutation.

**363/364 scoped amendment:** Ordinary absent-target omission remains unchanged. For a required
SPEC-HAL-363/364 contribution, missing current or historical binding instead
follows SPEC-HAL-364 B-9.8/B-9.9 complete settlement/unavailability; it cannot
silently omit a required Image.

### INV-266A-007 — Per-Target Resource Isolation

Target-dependent custom resources are keyed by participant identity and
`SurfaceId`. Concurrent targets with different DPR or physical extent cannot
share one mutable size authority or publish a front rendered for the wrong
target metrics.

Device-compatible immutable assets may be shared only when they contain no
target-dependent extent, transform, clip, or presentation state.

### INV-266A-007A — Target-Bound Presentation Isolation

A preparation outcome may publish at most one binding from its node's
`CustomRenderAdmission` identity to the already-published front for the
callback's renderer-owned `SurfaceId`. The engine verifies that admission
identity and owns and reuses the exact `(identity, SurfaceId)` binding table. A
binding for one `SurfaceId` can never satisfy another.

**363/364 scoped amendment:** The current per-target presentation table continues to contain
at most one current binding per admitted participant and SurfaceId.
SPEC-HAL-364 historical leases SHALL NOT append old fronts to that table, change
lookup semantics or let one target's binding satisfy another. Historical
occurrence binding uses a separate renderer-owned generation reference with
its own admitted target validity.

### INV-266A-008 — Canonical Conversion Is Engine-Owned

The physical render extent and composition coverage supplied by the engine are
final. A participant uses them for their declared purposes and target-specific
uniforms without recomputing them from logical values or DPR.

### INV-266A-009 — Idempotent Stable Metrics

Repeated preparation with unchanged participant inputs and identical target
metrics must reuse compatible GPU resources. It must not recreate textures,
buffers, bind groups, pipelines, or registrations merely because another
application frame began. A changed immutable owner revision is an explicit input
change; a new frame with an equal revision/value is not.

### INV-266A-010 — Explicit Invalidation

A change in `SurfaceId`, DPR, final logical rect, final logical viewport,
physical render extent, physical composition coverage, target physical extent,
texture format, or baseline device validity explicitly invalidates every
affected target-dependent resource or visibility decision. Rebuild and
publication must complete before paint exposes a front for incompatible render
metrics.

If no valid front exists, paint must omit the Image or use a separately
authorized non-GPU placeholder; it must not sample a mismatched front.

**363/364 scoped amendment:** The ordinary omission/authorized-placeholder alternative above
does not admit partial occurrence success. Required SPEC-HAL-363/364 content
uses its explicit complete scene settlement or surface-unavailability outcome;
no mismatched front or implicit placeholder is permitted.

### INV-266A-011 — No All-Widget Traversal

The engine invokes preparation only for the registered participant set. When
that set is empty, it performs no custom participant traversal, metrics record
construction, GPU cache work, registration work, or submission.

### INV-266A-012 — Global Scale Metadata Is Non-Authoritative

`GpuResources::scale_factor` or any equivalent single scalar cannot size,
resize, transform, or validate target-dependent custom resources. If retained
for compatibility during migration, it is explicitly non-authoritative and
must not participate in conforming custom-render behavior.

### INV-266A-013 — Retained Reuse and Presentation Are Explicit

A changed front under a stable target-bound presentation identity does not dirty
local retained paint. The callback outcome instead forces cached-scene
materialization and presentation for that application frame. The engine must
neither skip the frame because the root fragment is clean nor repaint/descend
through the whole WidgetTree merely to observe the new registered view.

**363/364 scoped amendment:** Historical-generation validity changes invalidate only dependent
occurrences and necessary ancestor composition. Current-front publication still
uses the existing materialization/presentation signal without repainting
unchanged widgets. INV-266A-003/007/014 coherent target isolation and same-frame
Update inputs, and INV-266A-011 no-global-scan behavior, are unchanged.

### INV-266A-014 — Same-Frame Update-Owned Input

When Widget update publishes a changed immutable owner value/revision from a
SPEC-HAL-021 sample, preparation for that application frame consumes exactly that
revision after layout and before paint. It must not consume the previous frame's
revision, wait for paint, or query Timeline directly.

---

## 7. Forbidden Behaviors

The following are non-conformant:

1. reading DPR in `Widget::layout`;
2. creating or resizing offscreen textures from layout;
3. using `GpuResources::scale_factor` as current target authority;
4. reading the OS, Window, or a global renderer singleton from a participant;
5. recomputing physical extent or composition coverage inside a participant;
6. mutating semantic, interaction, navigation, or layout state during
   preparation;
7. allocating, resizing, encoding, submitting, registering, or unregistering
   during paint;
8. traversing all widgets to find custom participants each frame;
9. sharing one target-sized mutable front across surfaces with different target
   metrics;
10. painting a front whose recorded target metrics do not match the current
    snapshot;
11. treating preparation as permission to access renderer-private targets;
12. claiming this boundary for a non-`App::run` runtime without separate
    topology authority;
13. discovering participants through a post-layout all-Widget walk;
14. treating child-window modal scenes as retained WidgetTree targets;
15. copying the current scissor rounding formula into a second owner without
    production pixel-coverage equivalence; or
16. publishing a new front while allowing retained-scene and present gates to
    classify the frame as visually unchanged; or
17. supplying Timeline, an animation sampler, or a private clock to preparation,
    or deriving/writing animation-owned widget/application state there.

---

## 8. Literal Replacement and Parent Integration

### 8.1 SPEC-HAL-266

SPEC-HAL-266 FORBID-DPR-003 remains binding: layout has no DPR. Upon adoption,
the proposal backlink anchored at FORBID-DPR-003 becomes this normative parent
clause:

> SPEC-HAL-266 §§2, 4, 5, and 8 are read subject to SPEC-HAL-266A for an
> admitted custom-render participant. SPEC-HAL-266A owns the sole mutable
> post-layout consumer of full target metrics before paint. FORBID-DPR-003
> remains binding, and the existing PaintSink DPR projection remains read-only
> paint-time snapping authority, not custom GPU resource-sizing authority.

No existing SPEC-HAL-266 prose is mechanically replaced by this subsection.

### 8.2 SPEC-HAL-295

Upon adoption:

- INV-295-RSZ1 becomes:

  > Custom target-dependent resources are created or resized only during the
  > SPEC-HAL-266A post-layout preparation boundary from the engine-supplied
   > physical render extent. Layout records logical geometry only; paint emits an
   > Image only.

The proposal backlink in SPEC-HAL-295 then becomes this normative parent clause:

> SPEC-HAL-295 §§4.2–4.3, 4.8, 5, 7, and 13 are read subject to
> SPEC-HAL-266A for target-dependent custom-render preparation. Target sizing
> and resize follow SPEC-HAL-266A §4; `GpuResources::scale_factor` is not target
> authority; texture allocation consumes the engine-supplied physical render
> extent; target alignment and visibility consume the engine-supplied physical
> composition coverage; and resize acceptance requires the distinct-surface and
> scale-change proof in SPEC-HAL-266A §9.

No existing SPEC-HAL-295 prose other than INV-295-RSZ1 is mechanically replaced
by this amendment.

No custom GPU permission is added here; SPEC-HAL-295A remains its sole owner.

---

## 9. Contract and Proof Obligations

Adoption and implementation require source-grounded evidence for all of the
following:

1. a registered participant receives its capability callback after final
   layout/post-layout stabilization and before retained paint, including when
   clean root geometry is reused;
2. layout has no DPR input and performs no custom GPU allocation or resize;
3. paint emits an Image without GPU or lifecycle mutation;
4. DPR values `1.0`, `1.5`, and `2.0`, fractional origins/extents, negative
   origins, and right/bottom target edges produce physical coverage exactly
   equal to production Image raster + scissor behavior;
5. the production scissor path and preparation path call one renderer-owned
   conversion helper; a copied test helper is rejected;
6. two independent surface scenes containing the same retained target-bound
   Image identity, with distinct registered `SurfaceId`/DPR snapshots, resolve
   only their own distinct render extents and target-specific fronts when
   prepared in both A → B and B → A order, without claiming that current
   child-window modal scenes own WidgetTrees;
7. a scale-factor change invalidates and rebuilds only resources for the
   affected surface before publication;
8. unchanged metrics reuse existing resources and registrations without churn;
9. an empty or fully clipped logical rect produces `Inactive` and no synthetic
   custom texture;
10. non-finite or non-positive target metrics fail explicitly before participant
   invocation;
11. a participant cannot query Window/OS DPR or override engine-supplied extent
    or coverage through the preparation API;
12. participant membership requires the opaque SPEC-HAL-295A public admission
    marker, is maintained on tree insertion/removal, and callback dispatch
    touches only that typed `NodeId` index; implementing the callback trait
    without explicit opt-in does not enter the index;
13. with no registered participants, no custom traversal, metrics records, GPU
    resources, jobs, registrations, or submissions occur;
14. front publication forces scene materialization and presentation for the
    exact target while the retained target-bound Image node remains reusable;
    inactive preparation or participant removal omits only that target's Image,
    without local repaint or a full tree descent;
15. all published fronts satisfy the authoritative Image alpha contract (and
    SPEC-HAL-263A if adopted), while all GPU work satisfies SPEC-HAL-295A.
16. an event-started animation samples exact `from` during same-frame Widget
    update, publishes one immutable participant input revision, and preparation
    consumes that exact revision before paint with no Timeline capability and no
    one-frame lag.

The proof consumer must be generic. Plot migration may validate the contract,
but Plot is an implementation consequence, not the owner of this phase or its
acceptance law.

---

## 10. Consistency and Reduction Audit

| Amendment | Sole owner | Must not be used as |
|---|---|---|
| SPEC-HAL-295A | Permission, offscreen resource scope, renderer privacy, Image publication boundary | A source of target metrics or alpha semantics |
| SPEC-HAL-263A | Image tint/texture association, upload normalization, shader equation, alpha proof | Permission to own GPU resources or a target-sizing phase |
| SPEC-HAL-266A | Participant-local post-layout timing, per-target metrics, physical extent/coverage conversion, target invalidation | Permission to encode/submit or a definition of Image alpha |

A conforming implementation must satisfy all applicable amendments
independently. Compliance with one cannot be cited as evidence for another.

| Law | Result |
|---|---|
| SPEC-HAL-002 phase separation | Strengthened. Logical layout, GPU preparation, immutable paint, and renderer execution have distinct mutation rights. |
| SPEC-HAL-021 generic animation | Preserved. Timeline advances once and is sampled read-only during Update; preparation receives only immutable owner state. |
| SPEC-HAL-024 coordinate model | Preserved. Logical coordinates remain authoritative until one engine-owned target conversion. |
| SPEC-HAL-082 per-window state | Preserved through explicit `SurfaceId` and target-keyed resources. |
| SPEC-HAL-158 layout authority | Preserved. Preparation cannot change layout outputs. |
| SPEC-HAL-266 DPR authority | Strengthened. No global or layout-time DPR path remains. |
| SPEC-HAL-295 custom GPU permission | Imported from SPEC-HAL-295A; not widened. |
| SPEC-HAL-263 image semantics | Not redefined; the currently authoritative SPEC-HAL-263 contract, as amended by SPEC-HAL-263A if adopted, is imported. |
| SPEC-HAL-354 retained update | Preserved. Update owns animation-derived widget/application mutation and preparation remains a later GPU-only consumer. |

The boundary is an opt-in participant capability rather than an all-Widget
phase, uses the existing post-layout/pre-paint insertion point and final geometry
rather than adding a second layout authority, and uses existing per-target
renderer state rather than introducing a global DPR service.

---

## 11. Adoption and Backlinks

Adopted on 2026-08-21 after the live topology confirmed the boundary defined by
this document. Adoption performed exactly these authority changes:

1. SPEC-HAL-266's SPEC-HAL-266A proposal metadata became “Amended by,” and the
   FORBID-DPR-003 anchored proposal note became the normative parent clause
   quoted in §8.1, without mechanically rewriting §§2, 4, 5, or 8;
2. the sole literal parent replacement in §8.2 was applied to SPEC-HAL-295
   INV-295-RSZ1;
3. both the SPEC-HAL-266A portion of SPEC-HAL-295's proposal metadata and its
   §4.8 anchored proposal note became the normative parent clause quoted in
   §8.2, without mechanically rewriting the other named sections;
4. this document remains the audit trail;
5. the generic boundary and its production pixel-coverage equivalence were
   implemented and verified before claiming a dependent custom renderer is
   DPR-correct;
6. Plot's layout-time global-DPR sizing moved to the generic boundary as a
   separate implementation consequence without transferring SPEC ownership to
   Plot.

Implementation evidence is maintained by the opaque SPEC-HAL-295A admission
marker, the typed participant registry in `WidgetTree`, the canonical
post-layout callback in `App`, the renderer-owned target metrics and physical
coverage modules, the Plot participant, and focused coverage in
`src/tests/custom_render_preparation.rs`.

The 2026-08-23 same-frame animation-input amendment is binding but is not claimed
implemented by that evidence. The existing callback remains Timeline-free;
UpdateContext sampling and the exact same-frame immutable owner-revision proof
remain implementation work under SPEC-HAL-021 and §9.16.

---

## 12. Non-Goals

- granting custom GPU resource ownership;
- defining Image alpha semantics;
- defining a 3D subsystem;
- defining animation playback or exposing Timeline to custom renderers;
- changing logical layout or adding DPR to `LayoutContext`;
- traversing every Widget after layout;
- defining device-loss recovery;
- supporting draft split UI/render-thread topology;
- generalizing submission batching;
- making Plot the architectural owner of target metrics.
