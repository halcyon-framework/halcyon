# SPEC-HAL-012: Theme Configuration and Resolved Component Appearance

> **Paired amendment status — Proposed (2026-10-05):** The scoped
> SPEC-HAL-363/364 text in this document is part of the proposed paired adoption
> package, not an independent adoption or implementation claim. It becomes
> effective only with joint adoption of
> [SPEC-HAL-363](SPEC-HAL-363-Transient-Presentation-Coordination-and-Lifetime.md)
> and [SPEC-HAL-364](SPEC-HAL-364-Presentation-Occurrences-Coverage-and-Execution-Admission.md)
> and their required scoped amendments. The existing declared status and
> implementation evidence apply to the pre-existing contract. All unlisted
> clauses and ordinary-owner boundaries remain unchanged.

**Author:** JC
**Status:** Adopted / Binding
**Adopted:** 2026-10-03
**Implementation status:** The complete contract below is not yet implemented. Existing primitives, theme fields and helpers do not establish whole-contract conformance.
**Layer:** Appearance configuration and immutable value provision to existing component, layout, text and paint owners
**Scope:** Component/part appearance requests, independent owner-qualified facts, coherent resolution, finite decorative composition, runtime skin replacement and bounded inspection
**Authority:** Subordinate to SPEC-HAL-002 and its amendment discipline in SPEC-HAL-002A; accepted semantic, layout, text, animation, resource and rendering owners retain their authority.

**Button material contract and implementation admission.**
Contract adoption does not establish source conformance. The existing renderer
and resource owners must verify producer identity, typed request/publication and
commit transport, precise failure causes, generation protection and the actual
Button content/focus/retained integration before execution is claimed.
Unresolved implementation admission remains unresolved and requires the governing contract owner's
resolution, not executor invention. This correction selects no new source, ABI,
target, runtime, material default or consumer behavior and adopts no Proposed
SPEC-HAL-363/364 clauses.
Verification establishes conformance and evidence; it does not admit another
source, ABI, target, runtime, capability or consumer, or lift an unresolved
admission. Such extensions require a separate governing-owner decision.

## 1. Purpose and authority

**Adopted application-policy qualification (2026-10-14):** SPEC-HAL-328's
UiInteractionPolicy supplies framework-owned navigation-cue eligibility
independently of honest focus/capture facts. Appearance consumes that fact;
PointerDriven omits navigation cues from the first admitted frame while actual
Capture cues, value selection, errors, hover and press remain truthful. Skin
configuration cannot select the interaction policy or change keyboard routing.

Halcyon MUST support product-selected appearance for standard widgets and custom-painted components through one semantic contract:

configuration → declared request/address → complete immutable resolved values → existing layout/text and paint consumers.

A product skin MAY substantially change colors, rectangular surface materials, borders, content appearance and admitted decoration while preserving the component's semantic role and behavior. Appearance does not own widget identity, domain meaning, input, focus, capture, navigation, layout algorithms, resource lifetime or rendering execution.

This revision is adopted together with SPEC-HAL-328's visual-policy amendment. The two documents jointly govern appearance configuration and focus/capture projection within their declared ownership boundaries. A reference to a Draft, Proposed, Design or Deferred document does not adopt that document.

The contract specifies observable behavior and ownership, not a required Rust API, registry, parser, cache implementation or object graph. Existing owner-correct mechanisms MUST be reused where they satisfy it.

## 2. Definitions

A theme configuration is an explicitly selected, coherent set of appearance definitions and configured values. It may be product-supplied or the framework default. A configuration generation identifies a coherent selection for dependency validity; it is not a new clock or semantic widget identity.

A component appearance contract declares a component family's appearance inputs and consumed outputs. A component address identifies that contract. A visual part is a declared paint role within it, such as frame, surface, keycap, indicator or legend.

A variant is an explicit appearance choice admitted by the component contract. A qualifier is another declared, typed discriminator whose meaning and supplying owner are identified by that contract. Neither is an input-routing or semantic-policy instruction.

A state fact is a read-only fact supplied by its existing owner. Framework focus and domain-qualified capture, component enabled/selected/expanded state, and product-specific expected/matched/error state remain facts of their respective owners.

Resolved style inputs are immutable values consumed by the existing measurement/layout/text owner before their use. Resolved appearance is the immutable paint-facing value result, including a finite ordered decorative composition where required.

Component content means the text, symbols, values or other meaningful content supplied and drawn by the component's existing owner. A visual part is not that content and is not a content slot.

Decorative coverage is the area touched by admitted paint primitives derived from owner-supplied geometry. It is distinct from canonical layout, hit-test, navigation, scroll/reveal and accessibility geometry.

An admitted capability is behavior both authorized by its owning accepted contract and implemented for the intended consumer/pipeline/target. A field, enum variant, helper, shader or permissive design document alone does not establish admission.

## 3. Requests, visual parts and identity

Each appearance request MUST identify the selected configuration, component contract, declared part, declared variant/qualifiers and the owner-qualified facts consumed by that contract. Defaults for omitted optional request fields MUST be declared by that contract. Resolution MUST NOT guess an unknown component, part, variant or qualifier.

A visual part MUST NOT create a WidgetId, logical member ID, child widget, pseudo-widget, content slot, input target, focus/capture target, layout node, accessibility node, independently retained region, scheduler or lifecycle.

Many instances may use the same part role. One component may draw many keycaps or rows, issuing the same part request with different owner-supplied facts. This does not require a separate appearance definition for every instance.

Logical member identity remains with the component/model owner. It is not automatically a style selector. If one member needs special appearance, its owner MUST explicitly project that choice into an admitted variant or qualifier. An optional scene/debug correlation identity does not change the appearance contract or give the part semantic authority.

The component continues to own part placement and any mapping from its events/model to logical members. Appearance resolution MUST NOT derive a logical identity from paint coordinates, select a member, or infer event meaning.

Existing independently justified child widgets keep their existing ownership. This contract neither requires nor removes them. The need to style a painted part is not justification to introduce a child widget.

**363/364 scoped amendment:** An appearance component/part address does not designate a capturable
source or create a presentation lifetime. SPEC-HAL-363/364 source address,
occurrence and capture generation are supplied only by the existing component/
member paint owner. Styling a repeated part SHALL NOT allocate a WidgetId,
member identity, retained region, input target or scheduler.

## 4. Independent facts and deterministic composition

Facts that can coexist on an intended supported path MUST remain independently representable. Examples include hovered plus focused, selected plus focused, pressed plus focused, validation error plus capture, and disabled plus selected where the component actually admits that combination.

A universal mutually exclusive state enum MUST NOT silently discard another relevant fact. A local adapter may select one value only when the receiving contract loses no required information, or when the complete resolution carries the other facts independently.

The contract MUST identify each fact's owner and domain. A product qualifier named “focused” or “captured” MUST NOT impersonate framework authority. Keyboard capture, pointer capture and scroll capture MUST NOT be collapsed into one undifferentiated fact. Hover/press appearance does not prove any capture.

For simultaneous facts affecting the same property, the selected component definition MUST declare deterministic composition or precedence. Such precedence resolves visual values only; it never changes which facts are true. Required focus/capture visibility cannot disappear through an error, hover, pressed or selected branch.

Resolution MUST be pure. Identical configuration, address, qualifiers, relevant fact snapshot and admitted frame-stable presentation inputs MUST yield identical effective values and local composition order. Diagnostics and incidental allocation/storage order MUST NOT affect that result.

No requirement exists to enumerate impossible states, invent unsupported input families or validate an unbounded Cartesian product. Coverage is bounded by the declared used contract and its supported fact cases.

## 5. Ownership, phase coherence and retained use

Configuration changes enter through the existing authorized application/update path. The selected configuration, fact snapshot and resolved dependencies MUST be coherent for their consuming phase.

Measurement-affecting style values MUST resolve before measurement/layout consumes them. Existing owners compute canonical geometry. Paint consumes that geometry together with coherent resolved appearance; it MUST NOT silently replace the metric inputs used to produce the geometry.

Resolved values may be computed directly or reused while their dependencies remain valid. This SPEC does not require every clean widget to resolve, lay out or paint on every frame. Retained reuse and invalidation follow SPEC-HAL-354.

Resolution, layout and paint MUST NOT load assets, mutate semantic state, start or cancel animations, execute product callbacks, or modify the WidgetTree. Frame/phase exceptions come only from the owning accepted contract; this SPEC adds none.

Resolved values MUST NOT retain references into transient AppState, text-layout results, borrowed widget state or Timeline storage beyond their permitted lifetime. Pure values, opaque IDs and owner-correct immutable sharing may be used. A new hidden global theme service is forbidden.

The appearance system MUST NOT impose a new batching identity. Renderer batching and cross-pipeline order remain renderer-owned. Equivalent style values do not authorize reordering overlapping draws.

**Scoped §5 qualification — 2026-10-08:** Under the delegated
HAL-GEOMETRY-GESTURE-RETIREMENT-2026-10-08-P2 acceptance, HAL-128's opted-in
geometry-terminal owner may synchronously settle only its cached gesture/capture
presentation from final owner-qualified `FrameworkAppearanceFacts` after normal
Update and complete capture revocation, before Layout. The existing scene owner
then publishes final facts once. This is not another Update or appearance policy;
it performs no timer/animation, layout, product action or other-widget mutation.
Unchanged owners keep coherent normal Update caches. Layout/paint resolution
restrictions, all other §5 rules and §10 focus/capture authority remain unchanged.
Implemented in 0.208.0-beta; independently source-accepted on 2026-10-08.
HAL-128's R4/RV1 subsection records the completed owner-target proof; native and
product integration remain separate.

## 6. Finite composition around component-owned content

Every visual part MAY resolve to a finite ordered composition, rather than exactly one fill and one border. The composition may include admitted underlays, surfaces, borders, decorative overlays, state projections and focus/capture projections around component-owned content.

The component contract MUST declare the available roles, their ordering relative to its content and any permitted optional absence. The actual resolved composition MUST be finite, bounded and deterministic. It contains typed values for known consumers, not arbitrary executable painters, recursive effect graphs, a free-form SceneGraph or a second retained hierarchy.

Content remains supplied and drawn by its existing component owner. Appearance may provide admitted content colors and typography inputs and order decoration relative to those draws; it MUST NOT replace content meaning, add content callbacks or gain text/editing ownership.

The paint/composition owner maps declared local ordering to actual explicit Z and existing traversal scopes. Required front/back order MUST use ordering supported by SPEC-HAL-359. Equal Z or incidental emission order across pipelines MUST NOT stand in for required ordering. Appearance owns neither global Z allocation nor a surface/compositor hierarchy.

Not every component needs every role. An admitted minimal component contract may expose fewer roles when that is its correct bounded design. A complete general skinning implementation, however, MUST NOT advertise the full contract while silently ignoring declared material, content or decorative outputs.

**363/364 scoped amendment:** A paint producer MAY explicitly declare a finite historical-safe
output purpose under its own component contract. It SHALL derive owned values
from honest owner-qualified inputs and identify which current-authority cues
are excluded and why the retained result remains non-authoritative. This purpose
is not a fabricated framework fact snapshot, new visual-state owner or permission
to omit a cue from current/incoming appearance. If safe capture cannot be
certified before flattening, capture refuses or settles canonically.

The appearance result remains a finite component-owned composition.
SPEC-HAL-364 receives certified paint values from the paint owner; this
appearance contract SHALL NOT grow a recursive occurrence graph, general
transform/mask language or renderer registry to carry it.

## 7. Typed surfaces, borders, content and typography

Rectangular surfaces are typed selections consumed within a destination rect already supplied by the component/layout owner.

- Solid supplies the color value required by the existing solid surface path.
- Image supplies an admitted resource reference/current binding, source selection such as UV coordinates, and tint supported by the existing Image path.
- Gradient may be admitted only for the actual supported gradient representation and its clipping/color/target limits. Current linear/radial and bounded-stop implementation is not a promise of arbitrary gradient families or universal rounded-ancestor clipping.
- Stretch NinePatch is an adopted material family under [SPEC-R-019](SPEC-R-019-Nine-Patch-and-Border-Image-Rendering.md) (Adopted / Binding, 2026-10-06; Implemented). Its validated core material, Image lowering and initial square Button surface/underlay profile are implemented, with retained-resource and production Image shader visibility proof.

There is no universal Brush, shader program, material graph, filter graph or generic renderer capability implied by this vocabulary.

Border/stroke/radius/shadow and other decorative values MUST correspond to admitted consumers. A two-opaque-rectangle border technique MUST NOT be treated as a transparent border over Image content where it would overwrite that content. Composition must preserve the chosen material's actual semantics.

Content colors, icon/text tint and typography values may be supplied only to the consumers that support them. Measurement/shaping attributes are style inputs under §8; paint-only attributes remain paint-facing values. A skin MUST NOT change a label's text, an icon's semantic role, a training result, a selected value or an editing model.

SPEC-HAL-208 remains binding for labeled controls: indicator and label are one semantic control; no synthetic label widget or separate event sink is introduced; indicator-before-label order and existing text-engine/font restrictions remain. A visual label role does not authorize typography effects that the owning control contract prohibits.

Coordinates and device conversion remain governed by SPEC-HAL-024. Pipeline-specific color/alpha contracts, including SPEC-HAL-085A and the Image amendment SPEC-HAL-263A, remain authoritative. This SPEC neither selects one universal straight/premultiplied convention nor performs an extra sRGB, alpha or DPR conversion.

### 7.1 SurfaceFill value and initial execution profile

**Procedural Button material ownership and publication.**

A procedural Button material is a typed paint projection supplied through the
existing appearance and renderer/resource owners. Existing prepared product
appearance and selection precedence remain controlling. Button owns no GPU
resource or second application consumer API.

The Button publishes immutable material input in its single ordinary Update.
Equivalent input retains its checked request revision; changed input increments
it, and overflow rejects without wrapping. The engine qualifies the request with
the current owner/mount lifetime, SurfaceId and the immutable SPEC-HAL-266A target
basis. Previously admitted private static sources and their material ABI remain
under their existing renderer ownership and capability limits. This contract
does not admit arbitrary shaders, additional targets or a new SurfaceFill family.

Material projection may consume real Button-owned press state, never focus as
a substitute for press. Immediate endpoint changes use the existing pointer and
keyboard press/release/cancellation lifecycle. No new input owner, activation,
capture semantics, Timeline handle or continuous animation follows. Hover and
required focus remain independently truthful. Equivalent input must not churn
resources or request revisions merely because another frame occurs.

**Rounded gold Button material — Adopted / Binding, 2026-11-18.**
The public selector `ButtonSdfRestingProfile::ChampagneV4` requests this profile
through the existing explicit Button request, subordinate to prepared appearance.
The renderer owns one private fixed gold source with linear-light interpolation
of the sRGB stops `#F1D1A0` at 0.00, `#EBC597` at 0.22, `#D3A776` at 0.66
and `#C69662` at 1.00.
The face has a localized upper-left sheen and a warm inset edge. The Button
draws its caption in `#0A1117` over the admitted face. The existing focus cue
remains independent of material readiness and above content. Its outline uses
the same 8-logical-unit radius as the face.

**Scoped enabled continuity amendment, 2026-11-18.** Update selects one
immutable Enabled content basis or a separate Disabled basis from actual
availability. The Enabled generation contains four complete cells for Rest,
Hover, Rest with Pressed, and Hover with Pressed. Hover brightens the existing
sheen and rim. Both pressed cells retain the darker lower valley and shallower
rim. The entire Enabled generation is admitted atomically.

Ordinary Update publishes actual hover and press in the separately checked
interaction revision. Pre-Paint selects their current UV cell under the same
certified K. Hover, press, release, and cancellation change only that projection.
The same Ready face binding and dark caption continue through each transition.
Disabled uses one softer static face and preserves HAL-112 inertness.
Availability changes use ordinary staged admission. When the rounded gold material
is pending or unavailable, ordinary legible content and the rounded focus cue remain.
Animation samples stay outside the material key and producer inputs.

This scope supersedes the earlier two-cell description of the rounded gold
profile in HAL-295A §3.3. The same private producer and registrar certify the
whole texture and retain its exact writer, CPU and GPU sampling custody.
Other admitted endpoint representations follow their existing contracts.

**Prepared material endpoints.**

These endpoint-pair requirements apply only where the existing mechanism is
already admitted. They neither require nor admit endpoint pairs on other
material paths.

For the existing preadmitted endpoint mechanism, the stable resource-material
basis revision is distinct from the checked interaction request revision.
Ordinary Update publishes each actual press/release/cancel change. Each revision
retains its existing independent validation and purpose; the interaction revision
alone changes neither resource basis nor K. The resource owner separately records immutable content basis C and original generation
admission as defined by SPEC-HAL-266A's scoped procedural-content qualification.
C cannot replace K or establish target eligibility.

The resource owner prepares complete Rest and Pressed endpoints in two fixed,
non-overlapping cells of one finite offscreen texture. Each cell preserves the
canonical face F, derived finite effect domain, AA/shadow support and exact
target-scale mapping. The existing authenticated admission and generation
custody protect the whole texture's one current ImageBinding identity/generation.
For the rounded gold profile's Enabled basis, the same whole-texture requirements
cover all four fixed cells described above.

At the ordinary pre-Paint cutoff, the current Update-published pressed value
selects exactly the corresponding endpoint UV. This selection creates neither a
new resource generation nor a new GPU admission. A warm current pair projects
that endpoint in the first affected retained Paint without an intermediate old
endpoint or a preparation/completion wait on the press transition.

Withdrawal, revocation or a changed profile/theme, geometry, target or mount
basis ceases stale Image projection and requires fresh evidence for the complete
current K. Fresh resource production and admission remain required unless the expressly scoped unchanged-content qualification in SPEC-HAL-266A certifies current eligibility for an already admitted, still-valid immutable generation. That qualification does not alter original admission or authorize cross-basis last-good fallback or reassigned credentials. Exact writer, CPU and GPU sampling custody and certified retirement apply to the whole pair, including old compiled and cancelled plans.
Initial optional activation and all out-of-scope replacements retain their staged frame order. Only SPEC-HAL-266A section 4's already-admitted explicit-request F-size replacement exception may prepare and genuinely admit a fresh complete pair in the same attempt before Paint; changed content still receives new C/G and complete current-K evidence. Content, focus, canonical layout/hits, typography, on-release activation and strict late-failure checks remain with their existing owners.

These are requirements on the existing admitted mechanism, not a material
selection, default-style decision, generalized shader/cache API or new consumer
admission. Appearance configuration, execution capability and actual resource
availability remain distinct under §§1, 11 and 12.


`SurfaceFill<Source>` is the shared, geometry-independent rectangular fill value:
Solid, the existing bounded Gradient, Image, or validated Stretch NinePatch. The
Image source parameter preserves the source owner's typed address/binding
boundary; it does not provide
lookup, loading, callbacks or a new resource registry. Appearance uses this same
value with `AppearanceImageSource`, retaining the distinction between an authored
resource reference and a current registration-number shape. Neither shape alone
proves renderer/resource admission.

SPEC-R-019's NinePatch extension to this same `SurfaceFill` is implemented as the
immutable validated `SurfaceNinePatch<Source>`, carrying relative normalized
source splits, logical destination border insets and existing Image tint/binding
semantics. Both PaintSink source paths lower it to at
most nine ordinary Image primitives. The initial square Button profile admits
current ImageBinding evidence with zero own radius; no new material graph or
resource owner is implied.

`SurfaceGradient` SHALL freeze the existing linear/radial `GradientDef` only
after checking 2–8 ordered stops, finite normalized offsets/endpoints, and finite
unit-range straight linear color channels. Its immutable storage may be shared;
cloning a Solid value MUST NOT allocate or acquire Gradient/Image dependencies.
Existing `Color` and Image tint semantics remain unchanged.

The rectangular PaintSink helper SHALL dispatch the selected fill directly to
the existing Rect, GradientRect or registered Image primitive. It SHALL NOT
resolve policy, register/upload a resource, add a pass, synthesize a fallback,
or change the caller's canonical clips or geometry. Image use requires a current
binding already admitted by its existing resource owner. Own rounding, borders
and finite decoration order remain the component/composition owner's inputs;
this helper does not imply rounded Image execution or a universal clip profile.

The initial Button consumer admits Solid and the linear/radial Gradient profile
of SPEC-HAL-085A §6.8, including its existing own radius and current effective
parent clipping. Ordinary Image and Stretch NinePatch use the square admitted
ImageBinding profiles in §12 and SPEC-R-019. Semantic resolution alone still
makes no execution-conformance claim.

Solid-only consumers MUST retain their existing primitive path without new
material allocation, traversal, resource preparation, GPU passes or dependency
tracking. Optional material storage and lowering are paid only by selected
material use. This amendment creates no Theme, ControlChromeSpec,
DecorationStack, interaction or animation authority. NinePatch authority is
supplied separately by adopted SPEC-R-019; its core lowering and initial square
Button profile are implemented without generalized consumer admission.

**Button material status.**

The procedural Button material is a typed Button-owned paint projection,
separate from its canonical allocation and explicit prepared product appearance,
whose precedence remains unchanged. Let K be the complete current eligibility
key consisting of material-owner/mount identity, SurfaceId, material revision
and the immutable current SPEC-HAL-266A target-metrics basis. Every existing
field retains its meaning and equality requirements. A changed target extent
changes K; no field may be omitted or normalized to equate it with an earlier K.
The engine commits K atomically with exactly one outcome: Ready or Unavailable.
Immutable content basis C and original generation admission remain distinct
from K. These are contract meanings, not declarations of a Rust API.

Ready carries the actual current ImageBinding identity/generation, verified
availability and a resource-owner guarantee that its published front remains
valid and unmodified for sampling. A queued texture ID or superseded generation
is not Ready. Unavailable carries an explicit resource-owned cause for K and,
for revocation, the identical withdrawn image identity/generation. Existing
Unregistered, Replaced, RendererDestroyed and DeviceLost meanings are preserved;
a failure before binding issuance is not mislabeled as a binding revocation.
Intentional optional absence lies outside this requested-material status and
is not a third outcome.

Ready for a changed K requires fresh current eligibility evidence. Only
SPEC-HAL-266A's scoped unchanged-content qualification may make a still-admitted
immutable generation current for that K without another resource generation.
The original producer admission remains unchanged and is never itself evidence
for the new K. A superseded, replaced or revoked generation cannot be revived this way.

Initial activation without required current evidence SHALL reject atomically
without replacing the previous valid requested selection. A current request
committed as Unavailable SHALL omit its stale material Image and expose
MATERIAL_UNAVAILABLE and its genuine resource-owned cause separately from
intentional absence, while retaining Button content, independent FocusCue,
input semantics and canonical layout/hit geometry. It SHALL NOT synthesize
Solid/default/NinePatch, reuse a last-good Image, hide the Button or report
material success. Preserving an old requested selection does not authorize its
stale projection. Missing or incompatible current eligibility is rejection of
evidence; it SHALL NOT fabricate producer failure or binding revocation.
Only the scoped active-size replacement Pending case in SPEC-HAL-266A section 4 defers dependent target commitment/Paint/output before a new material outcome is frozen. Pending output is not a third material status, producer failure or binding revocation. Genuine Unavailable continues to expose MATERIAL_UNAVAILABLE and its actual cause and retains the optional omission behavior above. Initial activation and intentional withdrawal are unchanged.
Recovery from actual resource unavailability requires a new successful producer
publication and newly admitted current generation matching K under existing
failure rules. This does not grant recovery for any failure class whose owner
does not admit it; baseline device/queue loss remains subject to
SPEC-HAL-295A INV-295A-009. A change covered by SPEC-HAL-266A's scoped
unchanged-content qualification with a still-valid generation instead establishes
fresh current eligibility; it is not resource recovery.
Obsolete results, certificates and failures SHALL NOT replace newer commitment.

## 8. Layout-affecting configured values

**Editable value typography — Adopted / Binding scoped default decision, JC,
2026-10-25:** the existing theme typography owner provides a separate
`input_font_size`, default 14 logical units, for TextField values, placeholders
and password masks, TextArea/TextEdit document text, and the editable numeric
value regions of SpinBox and Slider. Embedded editors and their host's value
projection/cache SHALL consume the same token. ComboBox editable input and ghost
completion use it; popup options and non-editable selection text retain the
ordinary font. The general UI `font_size` remains 13: surrounding labels, section
headings, Button captions, tooltips and other UI text are not enlarged.

This is a small value-text default refinement, not a global scale or adoption of
Draft 092B's role taxonomy. Existing density recipes, line height 20, baseline
correction, padding and control-height policy remain unchanged; Intermediate30
single-line inputs remain 30 logical units at 1x/2x. Layout/cache, shaping,
selection, caret, password slots and Paint SHALL use coherent input metrics under
their existing owners. A font change requires normal text/layout invalidation,
never a paint-only font substitution or a per-widget optical correction. Existing
explicit product configuration remains controlling.

012 owns provision and coherence of configured values consumed by layout, not their interpretation or canonical geometry. Fonts and shaping attributes, padding, gaps, control dimensions and other metrics retain the meaning, constraints and ownership assigned by the component's accepted layout/text contract.

A changed configured value MUST be classified by its actual effects under SPEC-HAL-354. Color or Image binding changes at a stable allocated extent can be PaintOnly; changed measurement/shaping inputs require the corresponding text/layout invalidation. Unchanged effective dependencies require no new work.

A field called style, border width, radius, shadow, density or image is not automatically paint-only or layout-affecting. The classification follows how the intended consumer uses it. PaintOnly is valid only while constraints, measurement, child geometry, scroll extents, structure and other relevant dependencies remain valid.

Focus/capture projection MUST NOT change measurement, padding, fonts used for measurement, canonical bounds, topology or layout participation. With unrelated layout inputs unchanged, focus/capture appearance changes remain paint/composition changes. Other state-dependent metric changes are permitted only where the existing owner contract explicitly admits their input and invalidation path; appearance does not create that authority.

An image's source dimensions MUST NOT silently resize a widget. An intended destination-size change is an explicit input to the existing layout owner. Bitmap pixels, configured logical extents and target device scale are separate quantities.

Instance properties retain their existing owner and precedence contract. Theme configuration MUST NOT silently replace an explicitly owned widget property. No second numeric geometry schema, universal token grid, late paint metric override or new layout solver is introduced.

## 9. Decorative overflow, clipping, scrolling and ordering

Admitted decoration MAY cover pixels outside the component's allocated rect. This includes supported stroke expansion, halo, shadow spread or offset. Such coverage is derived paint geometry, not another canonical widget rect.

Decorative coverage MUST NOT enlarge or move layout bounds, child placement, hit regions, spatial-navigation candidates, scroll extents, reveal targets or accessibility geometry. Decorations add no tooltip triggers, routing scopes, event interception, focusability or input overlays.

All decoration remains within the existing paint/composition owner's admitted clip, scroll, surface and main/overlay scope. A skin MUST NOT change OverflowMode, pop an ancestor clip, escape a viewport, borrow another surface or choose an unlimited global Z to expose an effect. A decorative overlay is not permission to use an interactive popup/overlay path.

Local part ordering does not determine parent/child traversal authority. An effect may use an already admitted owner decoration placement only when that placement actually supports its clipping and ordering requirements. A hidden, clipped or nonpaintable component does not acquire rendering eligibility through decoration.

Emission, retained replacement, and any culling or damage calculation already performed by an owner MUST account for the actual admitted effect coverage, including removal of old decoration. This requirement does not mandate a new bounds service, OS partial-damage implementation or region runtime.

Generic subtree transforms, rotation/pivot, group opacity, masks and blur are not inferred from decorative overflow. Any such operation needs its exact accepted owner and implemented consumer. Geometry transitions remain under SPEC-HAL-078/145/147; the compositor under SPEC-HAL-150 receives authorized values and does not invent positions.

**363/364 scoped amendment:** SPEC-HAL-363/364 projection needs its own complete source, coverage
and execution admission. Successful appearance resolution does not admit
historical capture, group opacity, affine transformation, mask execution or
resource lifetime. Canonical clips, layout metrics and required current cues
remain governed by their existing owners.

**Button material coverage.**

The material face SHALL coincide exactly with allocated F without changing
metrics, content baselines, child placement, hits, navigation or focus geometry.
Its finite Image domain E=(x-L,y-T,w+L+R,h+T+B) is derived from F and the material's
validated supported outsets. The renderer/resource owner supplies the admitted
target mapping and validates execution limits; fixture sizes and experimental
calibration values are not layout or appearance policy.

Source UV spans SHALL preserve the exact face mapping. Stretching the padded
texture into F or cropping away required effect coverage is forbidden. The
ordinary Image quad has zero own radius; material pixels do not imply a new
rounded-Image execution capability.

All E coverage remains under existing ancestor clip, scroll, surface and viewport
scopes, with strict shadow < face < content < focus order, including internal
shadow/face order in a baked material Image. Replacement/removal SHALL account
for old and new E in existing retained/culling/damage paths. No global dirtiness,
clip escape, new layout extent or OS partial-damage guarantee is inferred.

The rounded gold profile uses an 8-logical-unit rounded distance field on F for face coverage
and its inset edge. Its finite E carries one physical pixel of antialias support
around F. The profile admits every finite effective target scale in the inclusive
range 0.5 through 4.0 and a face large enough for radius 8. The exact target ratio
governs the SDF, physical storage and UV crop. Whole-pixel storage padding and
cell alignment leave F and E at their original logical positions.
Unsupported scale or geometry is an explicit material refusal before GPU
allocation. V1 and V2 retain 1x/2x admission; V3 uses the scoped 2026-11-23
scale extension below without changing the 1x/2x source or output.
No decorative shadow, layout change or new clip capability is required.

## 10. Focus/capture appearance under the paired 328 amendment

Under the paired SPEC-HAL-328 amendment, a selected skin MAY modulate existing primitives and add a finite admitted composition of halo, glow, ring, image treatment or decorative overlay for focus/capture. Primitive count, type, resting visibility and relative Z need not match resting appearance.

SPEC-HAL-328 remains the sole policy boundary for truthful focus/capture projection. The framework supplies authoritative domain-qualified ownership/mode facts and lifecycle transitions; the component supplies only its already-authorized internal target and geometry. The selected skin supplies visual values and composition, not ownership.

`Button::with_focus_cue_modality(FocusCueModality::KeyboardOnly)` applies the
per-Button navigation cue rule from HAL-328 §12.4. Resolution uses the current
framework keyboard qualification with the same admitted stroke and geometry.
The default Button continues to show the cue whenever navigation focus is eligible.

The complete effect is one coordinated projection through the component's declared paint path, optionally using shared helpers. The framework MUST NOT append an independent default indicator over that complete projection. Multiple primitives are not multiple semantic owners.

The current focused owner MUST remain visibly identifiable where 328 requires indication, and current capture MUST remain distinguishable from focus-only indication. Simultaneous error, hover, press or selection cannot suppress those guarantees. Required labeled-control enclosure covers indicator, label and gap subject to 208 INV-D3 and 328, including JC's 2026-10-24 default-selector exception.

Presentation may use the existing Timeline under §14 and 328. It MUST NOT delay the only current-owner cue, display an old owner as still current, mutate semantic state or drive layout. Outgoing decorative tails are allowed only under 328's explicit truthfulness and lifetime rule.

Theme::control_border remains a useful default bordered-control adapter. It is not the engine's universal visual ceiling or focus owner. A default recipe that masks required focus/capture under its error branch needs a complementary truthful cue; retaining the helper's signature does not excuse invisible ownership.

## 11. Completeness, capability admission and fallback

For each declared used request and supported supplied fact case, resolution MUST produce either:

1. complete values and composition whose required capabilities are admitted; or
2. an explicit deterministic unresolved result identifying the unmet contract.

Declared defaults and fallbacks may produce the complete result. Their selection order, applicability and outcome MUST be deterministic and inspectable. An intentionally absent optional decoration is complete only where the contract permits absence. Absence cannot silently erase required component content or focus/capture indication.

Unknown addresses, missing required values, unsupported required primitives, invalid ordering/clip requirements and unavailable required bindings MUST NOT be accepted by guessing another part, ignoring the field, silently substituting a different material or returning partial appearance as success.

A product may explicitly approve a bounded fallback, such as an admitted Solid treatment instead of a requested Image or an intrinsic cue instead of a halo. The fallback must still meet semantic visibility and composition requirements and must be reported as the selected fallback. A product may reject fallbacks it has not approved. An implicit “best effort” skin is not a complete result.

Implementation support MUST be stated for the actual pipeline, target and composition scope. In particular, this contract MUST NOT claim group opacity from a Layer field that is not executed, masks from a clip-shaped value, backdrop blur from a shadow, generic transforms from coordinates, or universal rounded clipping from a primitive's own corner radius.

A complete declaration does not by itself establish resource availability. Style-resolution failure and renderer resource/binding failure MUST remain distinguishable under their respective owners. Missing style cannot be disguised as an image placeholder.

A configuration activation boundary MUST validate the declared used contract and reject unresolved required appearance, or apply an explicitly approved complete fallback configuration. It MUST NOT install a knowingly incomplete skin as successful. This does not invent a global error UI or asset recovery system. A later resource failure follows the owning resource contract and the skin's declared applicable fallback, if any; it does not authorize fabricated resource success.

Strict validation MUST distinguish explicit coverage, permitted declared fallback, valid optional absence and unresolved required appearance for the declared used component/part/variant/qualifier and supported state cases. The supported set is bounded by the intended integration. This is not a requirement for a stylesheet parser, exhaustive unsupported-state matrix or independent validation service.

**363/364 scoped amendment:** Appearance resolution, historical-source certification and renderer/
resource execution are distinct admissions. A successful result here does not
replace the SPEC-HAL-363/364 complete-source and operation outcome.

## 12. Images: authored identity and current binding

An authored skin may name an opaque resource reference supplied by its application/asset owner. A current renderer registration number MUST NOT be required to act as a portable or persistent authored asset identity.

Pure appearance/layout/paint consumers receive the current admitted binding from the existing resource owner. They MUST NOT open files, fetch, decode, upload, register, reconstruct GPU resources or run resource discovery during traversal.

Already-bound programmatic Image values are valid on an explicitly declared path. They do not establish a generalized durable asset namespace, automatic density selection, hot reload or device recovery.

The ordinary Button Image profile admits `SurfaceFill::Image` with a current
SPEC-HAL-263 §5.3 `ImageBinding`, explicit normalized UVs, straight-linear tint,
and zero own surface radius. The existing Image pipeline and ancestor clipping
execute it; no new rounded Image surface capability is implied. A raw
registration-number-shaped value or opaque authored reference remains pending
resource admission. A nonzero own Image surface radius remains pending execution
capability. Activation SHALL reject unavailable required evidence atomically;
pure resolution SHALL NOT poll its mutable availability. Subsequent revocation
uses the resource owner's INV-IMG-005 law and narrow SPEC-HAL-354 dependency
invalidation, never another generation or an implicit Solid fallback. This
profile does not admit historical Image content under SPEC-HAL-364. Adopted
SPEC-R-019's initial square Button NinePatch surface/underlay profile is implemented
and admitted with current ImageBinding evidence and zero own radius on the same
Image path. NinePatch border insets are paint-only, never Button padding or
measurement inputs.

The producing application/asset contract owns the mapping from authored reference to current image representation. SPEC-HAL-263/263A/263B and the existing renderer own admitted binding, sampling, alpha/color association and registration lifetime; SPEC-HAL-040 retains device/resource execution authority. SPEC-HAL-266A remains the owner for its existing target-bound custom presentation path. No such identity becomes skin-owned GPU state.

Source density and representation metadata belong to the asset owner. Source pixels, logical destination size and target DPR MUST remain distinct. Selecting a higher-density source MUST NOT silently alter layout or apply device scale twice.

SPEC-HAL-063 remains a Design/Not Implemented candidate for future generalized image-loading/asset authority. This revision does not adopt, revise or implement it. SPEC-HAL-263B's same-device registration persistence is not a substitute for that missing asset contract.

**363/364 scoped amendment:** Authored Image identity, current appearance binding and retained
historical content-generation binding are distinct. The resource owner supplies
the latter under SPEC-HAL-364/040/263A/263B/295A; appearance SHALL NOT preserve a
stale current registration number as a lease.

**Button material binding.**

The procedural Button material consumer follows §7.1's committed status and §9's
derived coverage. It does not weaken ordinary Image/NinePatch admission profiles,
current-generation checks or the pure-resolution ban on mutable availability
polling.

## 13. Runtime skin replacement

Live complete Theme publication and owner-qualified layout preservation use the scoped admission in SPEC-HAL-425E.

A supported runtime replacement MUST preserve stable widget identity, component semantics, focus/capture ownership, selection, navigation and content ownership. It changes configuration through the existing authorized update path.

The owner MUST publish a coherent new configuration and invalidate all actually affected dependencies. Paint-only changes invalidate appearance/local fragments and necessary composition reuse. Metric changes invalidate the relevant measurement/text/layout dependencies and paint. No-op effective changes require no new work.

Paint MUST NOT combine old layout-sensitive values with a newly selected incompatible appearance generation. Relevant retained fragments cannot remain valid merely because a WidgetId did not change.

Skin replacement MUST NOT require reconstructing the WidgetTree as a styling mechanism, and MUST NOT promise that every replacement is paint-only. Image selection, control spacing or typography are classified by actual effects, not by being inside a theme object.

Replacement during a live presentation effect MUST cancel or retarget owner-bound handles under 021, preserve truthful current ownership under 328, invalidate obsolete decorative coverage and release resources only through their existing lifetime owner. It cannot leave stale fragments or anonymous frame demand.

This section does not introduce a ThemeManager singleton, inter-theme animation runtime, authoring hot reload or persistence format.

**363/364 scoped amendment:** Historical values may coexist during replacement only as separately
certified SPEC-HAL-364 paint generations. They SHALL NOT provide old metrics or
facts to current layout/paint. Current configuration still changes coherently
through Update; §8 ownership and explicit instance precedence are unchanged.

## 14. Presentation timing and lifecycle

012 may supply admitted presentation endpoints and transition parameters. SPEC-HAL-021 owns generic interpolation, payload admission, handles, exact same-frame/terminal sampling and Once/Loop/Alternate playback. SPEC-HAL-042 owns the frame order and captured engine time; the existing scheduler owns frame admission. SPEC-HAL-147 remains the separate post-layout geometry-transition authority.

A skin MUST NOT provide its own clock, elapsed-time accumulator, timer restart loop, Timeline instance, renderer sampler or autonomous animation embedded in SceneGraph nodes. A new property graph, spring system, keyframe engine, pause/resume system or general animation DSL is not implied.

Event/update processing may start, replace and cancel admitted owner-bound handles through existing capabilities. Update publishes immutable presentation values where later phases need them. A paint-owned finite read may use 021's read-only sampling allowance; paint cannot write cached values, clear handles, cancel playback or advance time. Lifecycle bookkeeping stays in an authorized mutation phase.

The implementation MUST distinguish active, completed, cancelled, missing and type-mismatch outcomes according to 021, including exact terminal observation. It cannot retain an accidental preterminal value or silently treat an invalid handle as successful completion.

Once is the default. Loop or Alternate requires an explicit admitted descriptor and finite count or explicit infinite lifetime. Infinite playback needs an identifiable owner and cancellation when the effect ceases, the owner unmounts or configuration replaces it. Actual Timeline support is not permission for indefinite focus tails or another scheduler.

Owner initialization is explicit; there is no implicit mount animation or assumption that every neutral value is zero. Retargeting uses the current authorized value and 021 cancellation/replacement semantics. No handle survives anonymously after its owner or target lifetime ends.

Invalidation follows actual effects under 354. Settled values create no animation demand. A live admitted effect may report demand to the existing scheduler; it does not wake the platform itself. Focus/capture timing additionally obeys 328's immediate truthful-cue and outgoing-tail rules.

**363/364 scoped amendment:** Coordinated occurrence timing remains SPEC-HAL-021-owned and
SPEC-HAL-363-controlled. This does not grant post-layout Timeline mutation,
move framework facts into layout or expand Button typography ownership.

## 15. Standard controls and custom-painted components

Application-authored ordinary discrete bodies and decorative parts use the scoped admission in SPEC-HAL-425D.

Standard widgets and custom-painted components use the same request/value boundary while preserving their own existing behavior and geometry contracts.

ControlChromeSpec may remain a specific resolved representation for control chrome. It is not the universal appearance container for all components, and ControlChromeState is not the universal model of independent facts. A complete consumer must preserve relevant facts and consume the applicable surface, border, content and decorative outputs.

DecorationStack may remain a rendering helper where its supported sequence and values match the resolved composition. It owns no lookup, state precedence, focus authority, resource lifecycle or general composition semantics. Its current color-oriented/background-hover-focus shape does not define the full 012 contract.

A custom component may expose repeated frame/keycap/legend or analogous roles without adding semantic nodes. The component supplies geometry, meaningful content and owner-derived facts. Product domain meaning remains outside Halcyon appearance.

Non-normative examples:

- A Button can use a default solid surface or a registered-image product surface in the same allocated rect, keeping activation and focus eligibility unchanged. Its complete focus recipe may add an admitted halo under the adopted SPEC-HAL-328 amendment.
- A hypothetical KeyboardView can draw many keycaps and legends inside one widget. FTL supplies expected/held/matched facts and key meaning; the component supplies placement. A keycap part request does not create a framework focus target, training state or a runtime region. This example is not a claim that KeyboardView exists in the current source.

## 16. Default visual policy and optional authoring frontends

Framework defaults MUST be expressed as default configuration or a specifically scoped default policy. A professional default may choose restrained colors, solid fills, small radii and intrinsic borders. Such choices MUST NOT be misrepresented as a universal limit on lawful product skins.

SPEC-HAL-332 remains Proposed. This revision does not adopt its charter, radius caps or no-glow policy as engine law. A later adopted default/product charter must identify its own scope. Accepted widget geometry and semantic constraints still bind every skin.

SPEC-HAL-072, 073 and 074 remain optional, unadopted authoring/composition/optimization directions. Revised 012 MUST be usable independently of them. A future frontend may author the values, variants, qualifiers, facts and composition admitted here, but cannot override this contract or its owning authorities. No inheritance/cascade rule or syntax choice is made here.

SPEC-HAL-096A remains Draft. Reusing its implemented helpers does not adopt its policy, fixed stack as a universal model, independent state assumptions or conflicting focus/render rules. Helper changes must consume the adopted 012/328 result under the actual rendering owners.

Product semantic colors and meanings remain product-owned. A skin may present a training outcome or financial value; it cannot compute, infer or change that meaning.

## 17. On-demand inspection

An implementation claiming this contract MUST support an on-demand coherent description of the actual inspected appearance result. It MUST expose:

- selected configuration identity/generation and component/part address;
- variant/qualifiers and the relevant owner-qualified fact snapshot;
- effective layout-sensitive and paint-facing values as applicable;
- actual ordered composition and admitted capability/scope outcome;
- explicit coverage, declared fallback, optional absence or unresolved result; and
- relevant resource-reference/current-binding outcome without claiming asset lifecycle ownership.

The description MUST correspond to one coherent snapshot, not merge facts from different frames or configuration generations. It must describe the result used or the failed request, not merely list authored defaults.

Existing diagnostic/agent mechanisms may carry this description. This requirement does not create a new inspector runtime, transport, UI, accessibility tree or mandatory per-frame trace.

Source locations, explanatory strings and optional resolution provenance MUST NOT enter semantic address identity, hot-path cache keys or batching identity. Enabling diagnostics MUST NOT change rendering or require per-frame provenance allocation. Actual configuration/fact/value dependencies remain necessary for correct retained validity.

## 18. Adoption and implementation conformance

Authority adoption and implementation completion are separate decisions. This revision and the corresponding SPEC-HAL-328 visual amendment are adopted as one authority unit, including the consequential 328 paragraph and index corrections. Adoption does not establish implementation conformance; existing source, a demo or a green test cannot substitute for the proof below.

A first implementation claim MUST declare its intended component/part/material/target coverage. It may claim only the behavior actually completed. It MUST provide proportional evidence for:

1. a framework default and materially different product skin using the same component contract with preserved identity and semantic behavior;
2. deterministic complete results and simultaneous owner-qualified facts on intended reachable cases, including required focus/capture plus another state;
3. the custom one-widget/many-repeated-parts contract without additional widget/input/focus/layout identities;
4. both intrinsic and additional-primitive focus/capture recipes under the adopted 328 amendment, with visible/distinct truthful ownership, required enclosure subject to 208/328's scoped default-selector exception, admitted clipping/order and no semantic or layout mutation;
5. paint-only replacement and metric-affecting replacement producing correct invalidation and retained reuse;
6. the intended Image binding/color/alpha/order path and honest reporting of any unsupported material/clip requirement;
7. intended animation retarget, exact completion, cancellation, theme replacement and unmount without stale ownership decoration or orphaned frame demand; and
8. bounded strict validation and coherent on-demand inspection of coverage, fallbacks and capability/resource outcomes.

Use existing test, diagnostic and rendering proof mechanisms. Pixel/visibility proof is required where that is the claimed behavior; a structural test alone cannot establish perceptibility. Tests remain bounded by the implemented intended paths and confusable ingress that protects them. This contract does not authorize an unsupported-space audit stream or exhaustive hypothetical-state matrix.

No new backend, generalized image loader, NinePatch implementation or full widget migration is implied by adoption. An implementation cannot claim omitted parts of the contract as supported.

## 19. Explicit exclusions

This revision does not authorize a new SPEC number, generic semantic runtime, second scene/region hierarchy, universal material/effect graph, clip/Z scheduler, renderer registration owner, asset manager, 063/R-019 implementation, parser/DSL/cascade, authoring hot reload or new animation/frame system.

It does not redesign RadioGroup, choose internal navigation targets, add mobile/touch/gamepad support, implement accessibility, alter product data models, turn display-only widgets into controls, or adopt lower-status specification families.

The contract provides coherent appearance values to existing owners. Any capability beyond their accepted and implemented boundaries requires its exact owning authority and proof before it can be advertised.

## Scoped contract adoption - 2026-10-28

**Authority status:** Adopted / Binding scoped amendment.
**Owner decision:** JC approved exact coordinated proposal SHA-256
`1e06d45b3ae2f21c576acf2fea8557287ae58e1d2ef6ff5727cba452d72ed169`
(38,130 bytes). The literal amendments incorporated in SPEC-HAL-012,
SPEC-HAL-266A and SPEC-HAL-295A are adopted together for the same-owner,
same-SurfaceId, window-extent-only immutable-content C/current-full-K
eligibility extension.

**Implementation status:** Contract adoption only. This records no source
conformance, implementation admission or runtime acceptance. Implementation
requires separate explicit governing-owner authorization and the scoped proof
obligations before implementation acceptance or execution claims.

**Preserved history and status:** Existing adoption dates, historical records
and all unrelated rules retain their status. Proposed SPEC-HAL-363/364 clauses
remain inactive. Later proposal revisions and the proposal's narrative or
experimental evidence are not adopted by this record.

## Final scoped contract adoption - 2026-10-28

**Authority status:** Adopted / Binding final scoped amendment.
**Final owner decision:** JC approved exact current coordinated proposal SHA-256
`76c044622fe37d7c9e6222e177342907268ddf5947bb77a35201357b31921248`
(38,084 bytes). Its literal SPEC-HAL-012, SPEC-HAL-266A and SPEC-HAL-295A
amendments define the current adopted same-owner, same-SurfaceId,
window-extent-only immutable-content C/current-full-K eligibility extension.

**Supersession and history:** This final adoption supersedes all earlier
proposal-hash instructions and the earlier
`1e06d45b3ae2f21c576acf2fea8557287ae58e1d2ef6ff5727cba452d72ed169`
scoped selection and wording. The earlier record and historical proof remain
preserved as history; they are not alternate current authority for this scoped
extension. No other proposal revision or experimental narrative is adopted.

**Implementation status:** Normative contract adoption only. This does not grant
implementation admission or establish source conformance, runtime acceptance
or a resize-fix claim. Implementation remains subject to separate explicit
governing-owner authorization and all applicable proof obligations.

**Unaffected authority:** Original dates and unrelated binding requirements,
existing proof conditions and historical records retain their status. Proposed
SPEC-HAL-363/364 provisions remain inactive.


## Current-placement eligibility contract adoption - 2026-10-28

**Authority status:** Adopted / Binding scoped coordinated owner amendment.
**Owner decision:** JC's owner direction on 2026-10-28, authorizes adoption
after independent consistency validation of the exact proposal
`Button SDF current-placement eligibility amendment`,
SHA-256 `5d92d6d33288f0e4e01414076dc6803d21f7aef5fe50cdbaffc6ccdea3749878`
(15,585 bytes). That validation passed against the current Constitution and
SPEC-HAL-012, SPEC-HAL-024, SPEC-HAL-266A and SPEC-HAL-295A.
Only the packet's eight literal coordinated replacement blocks are adopted
into SPEC-HAL-012, SPEC-HAL-266A and SPEC-HAL-295A. Its narrative, pre-flight,
measurements and draft status do not become independent framework authority.

**Scope:** The existing same-owner, same-SurfaceId, active-target procedural
Button generation may receive fresh complete-current-K eligibility across
window-extent changes, fixed-size F translation and consuming-viewport changes
only under the unchanged-content and current-placement qualification above.
Current destination, viewport, physical coverage, clipping and attempt
freshness remain distinct from immutable C, original admission and exact G.
Original generation custody, failure, cancellation and retirement remain strict.

**Historical qualification:** The earlier `76c044622fe37d7c9e6222e177342907268ddf5947bb77a35201357b31921248`
and `1e06d45b3ae2f21c576acf2fea8557287ae58e1d2ef6ff5727cba452d72ed169`
adoption records remain verbatim as history. This later coordinated adoption
extends their window-extent-only limitation only through the eight literal
replacements named above. All unrelated binding clauses, existing proof
conditions, original dates and historical evidence retain their status.

**Implementation status:** Normative contract adoption only. This record
grants no Rust implementation admission and establishes no source conformance,
native executable provenance, rendered-continuity acceptance or resize-fix
claim. Production implementation requires separate explicit governing-owner
authorization and the scoped post-adoption implementation proofs. Existing
baseline fixture evidence is not proof of implementation of this extension.

**Unaffected authority:** SPEC-HAL-002 and SPEC-HAL-024 are unchanged. No new
source, shader, scale, state, runtime, consumer, public API, default material,
fallback, shared-resource cache or inactive-target retention policy is adopted.
Proposed SPEC-HAL-363/364 provisions remain inactive.

## Active Button SDF size-replacement contract adoption - 2026-10-28

**Status: Adopted / Binding, scoped owner amendment.** JC's explicit owner decision, adopts the coordinated literal changes in `Active explicit Button SDF size-replacement amendment`, exact proposal SHA-256 `f6bc9795425cdb8a92e1a1c7eebc88a3d78cbb08fa7a881b242db30b82781e5c`.

This scope is only the existing canonical already-admitted Rest/Pressed pair's active F-size replacement after its initial resource and first-target-output lifecycle: fresh current-C/G/full-K admission before Paint, temporary target-local replacement Pending, and independently authenticated producer-write/CPU/sampling custody. Initial optional A/B activation, HAL-018 section 16 startup, existing source/profile/state/scale and public API/caller limits, genuine failure and every unrelated rule remain unchanged. Universal default replacement remains on hold; no inactive universal-default or HAL-363/364 provision is adopted.

Contract adoption does not establish source conformance or native visual/performance acceptance. The new post-adoption obligations gate implementation acceptance and execution claims; prior proof/history retains its original status. Source-bound before/after hashes, exact literal preview and independent review belong to this adoption's receipt. Implementation requires separate governing-owner authorization.

## Adopted scoped appearance capability: HAL-388 S1 Local Ambient Glow (2026-11-13)

JC ordered execution of independently defined optical materials. HAL-388 §7 admits precisely one opt-in finite decorative underlay for an owner-supplied real rect, 0..=2 validated lobes and strict Z under existing PaintSink/SceneBuilder. This is not a new SurfaceFill family, default Button style, semantic focus/capture source, product-selected global light or widget-owned GPU resource. Existing §6 finite composition, §9 clip/overflow, §10 truthful cue and §11 unresolved-capability rules are binding. Unsupported PaintSink or clip/target requirements fail distinctly, not via silent shadow, border, image or omitted glow. Existing Solid/Gradient/Image/NinePatch paths and standard control defaults do not change. HAL-385/386/387/389 remain Candidate/Inactive; HAL-384 remains PROPOSED/INACTIVE.

## Adopted HAL-388 S1A delayed clip admission (2026-11-13)

**Binding addition to scoped HAL-388 opt-in decoration.** The local `PaintSink` Result validates only the locally authorable glow request. A parent may attach or change a rounded clip after the local paint was emitted or reused. Its real inherited clipping eligibility is therefore checked by the existing composed-scene CPU `DrawPlanBuilder` at Build, as defined in HAL-388 §8 and HAL-084's scoped addition. An unsupported positive-radius rounded ancestor yields a typed `DrawPlanBuildError::UnsupportedLocalAmbientGlowClip` before Compile. This is an explicit unresolved required appearance, not a retroactive failure from PaintSink, a surface loss, automatic omission, fallback, or success. An all-zero-radius or rectangular ancestor remains supported, and successful no-glow paths are unchanged. Existing §9 overflow/clip scope and §11 complete-failure semantics are preserved.

## Adopted Smoked Glass and independent reflective rim S1 (2026-11-13)

Under JC's implementation mandate, HAL-386 section 8 and HAL-389 section 7 supply the single binding first analytic face profile. The geometry-independent checked SurfaceAnalytic value has a Smoked Glass constructor and optional checked SurfaceRimLight. Use the fallible PaintSink::push_analytic_surface rect/corners/material operation and one ordinary SceneNode/renderer path. The existing infallible SurfaceFill vocabulary and its four variants do NOT change; an unsupported sink returns AnalyticSurfaceError::UnsupportedPaintSink. This explicitly reconciles, rather than activates wholesale, the inactive HAL-384 proposal.

Authored opacity controls ordinary transparency; no backdrop sampling is admitted. Rim strength zero preserves the fully lit base face, its alpha, text and input geometry. No default theme/control or product is restyled. Appearance declaration does not certify a clip attached later: the existing final composed-scene Build owner admits rectangular clips plus at most one actual rounded ancestor using the original source geometry, or returns the exact HAL-386 section 8.3 typed failure before Compile. Sections 6, 9, 10 and 11 remain binding. Existing LuminousContour, Local Ambient Glow and private Button materials retain their own mechanics and authority.

## Adopted HAL387 S1 independent surface micrograin (2026-11-13)

HAL387 section7 and HAL386 section10 admit SurfaceMicrograin as an ordinary immutable optional appearance value on the already admitted SurfaceAnalytic face. It is independent of the material selection, rim and glow; absence or zero amplitude preserves prior output and retained identity. Only the existing fallible analytic paint path consumes it. No SurfaceFill variant, global style, default Button change, theme resolver, monitor-profile discovery or product skin is introduced. Its explicit reference-luminance budget converts into ordinary bounded linear material RGB, with existing target composition unchanged. Grain does not alter semantic state, hit/layout/scroll geometry, text, own AA, ancestor clip or mandatory cues.

## Adopted true Frosted Glass appearance (HAL-385 section 8, 2026-11-13)

HAL-385 section 8 admits a checked FrostedGlassAppearance and fallible PaintSink/SceneBuilder::push_frosted_glass for actual same-surface background filtering. This is distinct from SurfaceAnalytic Smoked Glass. Existing SurfaceFill variants and standard-control defaults remain unchanged. The authored owner supplies only rect, corners, optical values, Z and key; no framebuffer, SurfaceId or GPU resource. Local acceptance is not final inherited-clip or target admission. Final Build and Compile return the exact typed refusals selected in HAL-385, never an omitted blur or substituted material.

HAL-387 grain remains independent and may modify only the explicitly selected tint face, not the sampled backdrop. Reflective rim, emitted contour, ambient halo and foreground content retain their separate owners. Existing clip/overflow, interaction and complete-appearance guarantees remain binding. This adopts no cross-window/cross-surface source, product palette, generic filter graph or physical display claim.

## Adopted configurable optical surfaces after JC visual review (2026-11-14)

JC rejected the S1 visual demonstrations as synthetic and explicitly required configurable transparency, frosting, tint, surface light and edge appearance. HAL386 section11 / HAL385 section11 / HAL388 section10 / HAL389 section8 / HAL387 section9 select the complete S2 optical correction. This records technical authority, not a global skin or visual acceptance. Existing bounded technical proof is preserved.

Use immutable checked GlassSurfaceOptics and independent SurfaceEmission on the existing analytic/frosted materials. Body opacity, tint/transmission, reflection, directed rim, grain and connected glow remain independent authored controls; optional edge-lens displacement belongs ONLY to actual Frosted Glass. No default control automatically becomes glass or luminous. The existing four SurfaceFill variants, old paint entry points and standard interaction policies remain unchanged.

Appearance may select finite material parameters; it cannot select source SurfaceId, GPU resources, hidden state, new frame phases, clip escape, layout/hit/scroll geometry or an arbitrary shader/effect graph. Configuration changes follow normal app value binding and owned Update publication; retained clean values stay clean. All required declared properties must execute or return a typed failure, not be silently replaced by a preset. The lab uses actual existing controls and displays validation limits; it is not a new settings subsystem or an exception to the Constitution.
## 2026-11-18 coordinated scoped appearance adoption: HAL-393/394/395 [S1 Binding]

Under JC's explicit technical-decision delegation recorded in PROJECT-ENTRY, adopt only the checked per-instance, immutable first optical profile selections from HAL-393 sections 7-8, HAL-394 sections 8-9 and HAL-395 sections 8-10. Existing GlassSurfaceOptics remains the single selected coating value; it may carry separately checked optional ThinFilmParams and SurfaceBloom, each absent/zero exactly preserving existing results. The existing SurfaceAnalytic and FrostedGlassAppearance producers carry the same coating without new widget, state source, input owner, appearance service, renderer clock, or dynamic registration. A material selection is ordinary authored appearance, NOT a feature-gated second runtime path. HAL-021/354 govern motion and retained invalidation; no default control or skin changes. Shader/graph/physical output authority remains with its accepted owners, and implementation/capability is not inferred from this S1 design admission.


## Explicit theme-selected Button material (2026-11-22)

**Status: Adopted / Binding, scoped authoring extension.** JC requires Button
material selection to be independent of a particular Showcase control and of
`DensityMode`. This section extends only the existing optional material input
in sections 7.1 and 16; it does not activate the held universal-default proposal.

**INV-012-BUTTON-MATERIAL-SELECTION:** `ButtonMaterialPolicy` is a pure appearance
configuration value with `Standard` and `SdfV3` choices. `Theme` carries
`button_material_policy`; all framework Theme constructors default to `Standard`.
An explicitly selected `SdfV3` policy applies to ordinary Button instances through
their existing Update: light Theme resolves `LightV3`, dark Theme resolves
`DarkV3`. A caption, callback, example, NodeId, construction order or density
preset MUST NOT select or exclude this family.

Selection precedence is fixed: existing prepared appearance, then an explicit
Button material override, then the selected Theme policy. An unset override
means Theme selection. `request_sdf_material(Some(profile))` retains its explicit
profile meaning; `request_sdf_material(None)` explicitly withdraws and excludes
Theme material until `use_theme_material()` restores Theme selection. Prepared
appearance and `use_default_appearance()` retain their existing independent
semantics. Existing disabled-material suppression is unchanged. This is a bounded
Button configuration rule, not a widget-tree cascade or global appearance service.

The existing ordinary Button Update copies the Theme choice before publishing
the effective request through its current checked request state. Missing Theme
input MUST NOT invent or withdraw an inherited selection. Failed checked input
preserves the previous valid selection and reports the real cause. Equivalent
effective input does not advance the material revision. Selection changes must
reach ordinary Update even when the current effective profile is equal; changed
publication uses the existing owner-local retained invalidation. No work moves
into Layout or Paint and no extra Update, scanner or material registry is added.

`Theme::set_density` preserves material policy. `Theme::toggle` preserves it
while replacing light/dark values. Product theme replacement explicitly carries
the desired policy through the existing theme-change owner. Density continues
to determine ordinary metrics; final allocation and the complete current target
key determine material geometry. The four density recipes, instance metrics,
caption placement, input, Focus/Capture and mount identity remain unchanged.

Theme-derived requests use exactly the existing HAL-266A/HAL-295A request,
qualification, preparation, admission, publication and custody path. Existing
canonical App/base-target scope, V3 effective-scale admission as amended
on 2026-11-23, valid geometry, initial staged admission, active-size Pending,
and Ready/Unavailable truth remain binding.
Selection alone is neither resource readiness nor proof of unsupported execution.
No SurfaceFill variant, shader, producer, resource owner or fallback is added.

Showcase selects `SdfV3` once in its application Theme for its Button widgets
at every density. It preserves that choice on theme replacement and removes
the entire Stage-only request/helper/retained-ID/retheme path. Visible command
labels and callbacks remain content. Dialog/Menu/child-window action primitives
are not reclassified as Button consumers. Other applications keep the framework
`Standard` default; the universal-default hold and its wider capability gates
remain unchanged.

Verification must establish selection independence on multiple mounted Buttons
at all four densities, light/dark replacement on the same mounts, explicit
override/withdrawal and prepared-style precedence, and actual current admitted
material with correct geometry at the supported target scales. A submitted
request or an ordinary cold-frame projection is not SDF output evidence.

### V3 fractional target-scale admission (2026-11-23)

**Status: Adopted / Binding, scoped Windows/HiDPI correction.** The existing
SdfV3 Button material accepts finite effective target scale in the inclusive
range 0.5 through 4.0, including fractional DPI. Earlier V3 1x/2x statements
remain exact reference profiles, not an exclusion of intermediate scales.

**INV-012-V3-SCALE:** V3 coverage outsets (left, right, top, bottom) are
`[3.9, 3.9, 2.8, 5.0] + 0.5 / effective_scale` logical units. At 1x and 2x
these are exactly the previously admitted outsets, respectively
`[4.4, 4.4, 3.3, 5.5]` and `[4.15, 4.15, 3.05, 5.25]`.
The source must use the exact current target ratio for physical storage, UV,
shader evaluation, and generation qualification; no quantization to the nearest
integer scale is authorized. Invalid or out-of-range scales are reported as
typed material unavailability; the existing Button pending/ordinary appearance
policy remains unchanged. V1/V2 keep their original exactly 1x/2x admission.

This extension preserves the existing Button theme policy, the V3 shader and
material ABI, two resting/pressed cells, retained image and Focus/Capture
ownership, target-qualified resource admission, and every current lifetime and
publication requirement. Headless GPU tests exercise V3 at 1x, 1.25x, 1.5x,
1.75x, and 2x; mapping tests cover the larger finite range. They do not
establish physical Windows display acceptance.

## Text-selection palette and LightV3 shadow correction (2026-11-22)

**Status: Adopted / Binding, scoped appearance correction.** JC's direct request is to use the existing TextField/TextArea selection appearance throughout existing selectable text and refine the LightV3 exterior shadow while preserving Button press feedback.

**INV-012-TEXT-SELECTION-PALETTE:** Existing editable and read-only character selection consumes one pure Theme-resolved RGBA value. Preserve the existing editor precedence: a colors.accents.muted value unequal to the current light/dark default is the explicit selection tint; otherwise use focus_ring.capture_color. The final alpha is typography.selection_alpha. This color resolution does not depend on current Focus or Capture. Existing owners still determine whether selection is available and visible, its range, copying, editing and focus-loss behavior.

This rule includes TextField, TextArea, selectable TextBlock and Label, existing selectable readout text, MarkdownView user selection and Console output in both overflow modes. EventLog detail consumes it through its existing mounted TextBlock. It does not change row/item selection, search-match decoration, Markdown code/strikethrough decoration, caret color, selection eligibility or an input policy. Existing theme replacement and retained invalidation owners remain controlling.

**INV-012-LIGHTV3-SHADOW-REFINEMENT:** The existing private LightV3 reference profile uses shadow opacity 0.16 in place of 0.34. DarkV3 remains at 0.30. The existing one-pass shadow shape, logical offset (0.0, 1.1), sigma 1.3, directional weighting, finite tail, and the 1x/2x output and F/E mappings remain unchanged. The material face, perimeter, grain and independent hover/focus cues remain unchanged. The existing Pressed endpoint retains its 0.45 shadow multiplier and concave face response; its shadow therefore scales from the revised light base. Input ownership, endpoint selection, current admission and resource lifetime remain unchanged. The V3 fractional-scale admission is governed by the 2026-11-23 extension above.

This correction neither changes the framework's Standard material default nor adds a public material/shadow API or a density/caption-specific recipe. Visual acceptance requires actual output at the relevant size, theme, scale and interaction state; implementation and passing tests alone do not establish that acceptance.


## Adopted Frosted Glass Edge Feathering (2026-11-25)

HAL-385 section 12 admits the checked per-instance immutable edge_feather_logical width through FrostedGlassAppearance::try_with_edge_feather and its read-only getter. Zero preserves all existing appearances. A positive width attenuates the complete backdrop-dependent glass body inward from its own SDF boundary without changing layout, hit testing, ordinary interaction or independently authored emission/Bloom. This is an authored material value in the existing PaintSink and retained execution path, not a new widget, global policy, opacity overlay or feature gate.

## Adopted per-instance rounded Switch appearance (2026-11-26)

**Status: Adopted / Binding, scoped addition.** The owner's request authorizes an ordinary Switch instance to select a rounded track and moving rounded thumb with independent OFF and ON colors. This supplies the appearance authority deliberately excluded from HAL-209 section 2. It does not adopt HAL-093 or change HAL-209/HAL-113 activation, cancellation, keyboard, binding, or value semantics.

**INV-012-SWITCH-INSTANCE:** The existing `core::appearance` owner supplies the public immutable checked value `SwitchAppearance` and typed `SwitchAppearanceError::InvalidColor`. Its constructor is `SwitchAppearance::try_new(off_track: Color, on_track: Color, off_thumb: Color, on_thumb: Color) -> Result<SwitchAppearance, SwitchAppearanceError>`. Store the four private Color values with read-only getters named `off_track`, `on_track`, `off_thumb`, `on_thumb`. Reuse the existing finite linear RGBA 0..=1 validation. There is no external color-space conversion beyond the existing Color constructors. The ordinary `Switch::with_switch_appearance(self, appearance: SwitchAppearance) -> Self` builder selects this value before mount. Both constructors and Default select no instance appearance. No new theme field, general style service, synthetic widget, runtime flag or alternate input path. The instance value owns only the admitted paint recipe, never dimensions, label semantics or widget state.

**INV-012-SWITCH-GEOMETRY:** Preserve current Switch layout and full-area hit geometry, both LabelSide modes, track placement, label gap, baseline and content ordering. Resolve the rounded track within the same pixel-snapped track rectangle already computed by Switch::paint. Its uniform radius is half the smaller snapped extent. Use the existing Theme.geometry.switch.thumb_diameter and thumb_inset for the rounded thumb, not a second metric schema. In the positive snapped track extent W,H, resolve a nonnegative finite inset i from thumb_inset bounded by min(W,H)/2; resolve a positive diameter d from thumb_diameter bounded by min(W-2*i,H-2*i). Snap inset and diameter to the existing target physical grid before bounding. The center is vertically centered in the track; the thumb's left edge is track.left+i+(W-2*i-d)*t, where t is the existing toggle_t sample clamped to [0,1]. Snap the horizontal position and clamp it to the two legal endpoints; retain vertical centering. Draw the square thumb with uniform radius d/2. Never emit degenerate or nonfinite geometry. No independent hit region, clipping mask, geometry transition, size override or new animation. The normal admitted PaintSink::push_rounded_rect draws the track then thumb in their existing indicator layers; label remains last. The selected rounded recipe has flat solid fills, without the stock rectangular bevel strips, new border, shadow, or material. Existing clip, scroll and surface ownership remains controlling.

**INV-012-SWITCH-COLORS:** For the rounded recipe the actual binary on fact selects the corresponding configured track/thumb pair immediately, including during thumb travel. The visual interpolation sample changes position only; it never selects semantic state. Enabled hover modulates both selected base colors with the existing Color::lighten(0.08 * clamp(hover_t,0,1)), preserving authored alpha and using the existing hover Timeline. Disabled takes precedence over hover: select the actual OFF/ON base pair, mix track RGB 50 percent toward theme.colors.surfaces.content and thumb RGB 50 percent toward theme.colors.typography.muted using existing linear Color::lerp, and retain each base alpha. No hover modulation while disabled. Thus disabled presentation still indicates the actual value through position and the selected palette. Pressed/pending/cancelled interaction introduces no extra color or preview endpoint; the separately governed activation correction remains independent. No new durations, clocks, animation handles or allocation in steady-state indicator painting.

**INV-012-SWITCH-STOCK:** With no instance appearance retain the exact existing rectangular track, recessed border strips, moving half-track thumb, theme-derived OFF/ON/hover/disabled colors, and the default-selector focus exception. No global accent replacement or default theme change. The rounded recipe is a product-selected non-default recipe, so HAL-208 INV-D3 and HAL-328 section 12.4 continue to require truthful eligible focus enclosure around the complete owned control, not merely the thumb or track. Reuse the existing framework focus-indicator pass through Switch::paints_own_focus_indicator returning true for stock and false for the rounded recipe, with the ordinary full-control FocusIndicatorGeometry. Do not invent focus facts, append a second cue, or change focus/capture eligibility. The label color and typography remain on the existing Switch path.

**Verification boundary:** Extend the existing public Switch example with a synthetic graphite OFF track (0x42484d), muted-green ON track (0x597c65), OFF thumb (0xc4c8ca) and ON thumb (0xe1e7df), retaining the stock demonstration. These are example colors, not framework defaults. Prove checked construction, both semantic endpoints and intermediate travel, hover and disabled precedence, stock geometry/paint preservation, fractional and ordinary native/browser scales, both label sides and identical logical hit/layout behavior; use the existing retained and real rendering proof routes. The scope is a checked construction-time instance appearance, not a generalized skin migration, product-specific implementation, new input behavior or claim that all of HAL-012 is implemented. Preserve the current keyboard entry point pending the separately owned HAL-209/HAL-113 Enter-key disposition.

## DropdownMenu SDF trigger — scoped adoption, 2026-11-29

JC rejects the sharp rectangular trigger and requests genuine SDF button treatment distinguishable from ordinary action Buttons. Admit the real DropdownMenu as the sole additional concrete consumer of the existing V3 material path; retain HAL-218 command semantics and HAL-328 §22 Capture. Add one explicit instance builder with_sdf_trigger() selecting theme-following LightV3/DarkV3 for that trigger; the unselected legacy trigger and existing ButtonMaterialPolicy meaning/defaults remain unchanged. Both TODO command selectors opt in. This is not a universal material policy, a new appearance registry, a Button child, or a new shader/profile.

Use the existing V3 neutral relief, rounded 3-logical-unit face and finite shadow, exact target scale and material admission. Distinguish the command trigger by one integrated trailing 22-logical-unit chevron region, a single subtle 1-physical-pixel vertical separator inset 6 logical units from top/bottom, registered CHEVRON_DOWN at 12 logical px centered within that region, and label centered in the remaining clipped content region. For narrow allocation clip within the actual bounds, never increase hit area or fabricate geometry. This is one contiguous SDF face and one trigger; the trailing region is not another Button or input owner. Use existing theme typography, muted border/separator and text color; hover uses the existing theme hover-border cue and open uses the existing accent border/chevron cue independently of true framework focus. All overlapping content, seam and cues have explicit strict local Z. Ordinary and SdfV3 trigger height follow HAL-218's "Trigger height alignment with ordinary Button (2026-12-05)"; retain the current app layout. No gold primary-action palette. These are Primary-selected initial visual review values, not a global styling requirement.

Extract only the shared private checked SDF request/publication state from the current ButtonSdfRequestState implementation as needed. Each actual widget owns its own request and publishes it in its single ordinary Update. Reuse existing V3 request snapshot, source, revisions, theme selection, resource preparation and admitted Image projection. Never resolve a DropdownMenu through BUTTON_BODY / ButtonAppearanceContract or fabricate Button facts, pretend that open/keyboard Capture is pressed, or mount an invisible Button. V3 rest is sufficient for the command trigger; preserve truthful genuine physical press only if the existing trigger interaction already owns it, without new gesture/capture semantics. Open/hover/focus cues are independent ordinary paint projections, not material content generation. Disabled suppresses V3 material exactly as existing V3 does; legible ordinary presentation remains. No new source, shader, texture cache, phase, target, lifecycle, producer, public generic material participant API or request scanner.

Use the closed WidgetTree capture_button_sdf_request adapter to admit this actual concrete type alongside Button, with its real current owner and mount lifetime; existing per-owner map, K/C/G eligibility, request revision, frame custody, clipping and resource retirement remain the sole mechanisms. The existing PaintContext admitted material lookup and push_admitted_image are visual-only; current owner/revision/rect must match, and pending/unavailable uses the existing V3 ordinary-presentation policy truthfully, not a fake Ready. Preserve independent label/caret/focus/capture, current geometry and actual owner input. Ordinary Button behavior and existing qualification are unchanged. HAL-266A/HAL-295A/HAL-354 scoped companion clauses admit only this extension.

Prove actual current admitted V3 image and the distinctive trigger in both themes, native and Safari WebGPU; correct current mount/revision/placement, theme and availability transitions, bounded lifetime and no idle churn. Verify actual menu pointer and keyboard opening, navigation, Escape, selection, disabled/refused actions and modal precedence under HAL-328 §22. No repeated whole Button material matrices; focused unchanged Button witnesses and actual changed owner tests suffice. Do not report ordinary fallback as SDF.

## Default input perimeter consistency — 2026-11-30

**Status: Binding scoped appearance correction under the maintainer's direction.**
The ordinary closed TextField and ComboBox default input surfaces are the
reference for the neutral recessed-input perimeter. JC's marked TODO inspector
shows heavier DateTimePicker, TextArea and TagInput borders and inconsistent
TagInput and SpinBox exterior corners. At the uploaded 2x capture's straight
left edges, Name has one full outer-edge pixel (150/152/155) followed by the
inner-edge pixel (231/232/233); TagInput and TextArea have two full outer-edge
pixels before that inner edge. The standalone closed date trigger has two
outer-edge pixels and no equivalent inner band.

For the ordinary default closed DateTimePicker, TextArea and TagInput surfaces,
reuse the existing input-chrome resolution and the same snapped physical
perimeter construction as TextField/ComboBox. Snap the exterior bounds once
to the target physical grid. In non-emphasized states, the outer frame is
one physical pixel, followed by the existing one-physical-pixel inner-edge
band, then the resolved surface. Preserve the ordinary radius resolved by
the existing recessed-input radius helper (2 logical units for stock
theme geometry); bound it by the actual snapped extent. TagInput's closed
outer shell must use the same existing radius resolution as its joined
popup. Do not change its chip radii, content geometry or popup policies.
Paint the exterior once; do not add a duplicate ordinary foreground stroke.

Use the existing effective Focus/Capture and validation emphasis widths,
colors, inner validation cues and public theme overrides, snapped using the
same physical-width convention already used by the existing input-surface
painter. Preserve the distinct Disabled appearance. No new global width
or radius defaults, state precedence changes, hidden style overrides, new
appearance API or activation of the retired HAL332 charter are admitted.
Previously accepted logical theme-width resolution remains intact; this
corrects the physical lowering and the default exterior shape, not the
theme values. Keep the accepted open/joined popup topology, input seams,
focus ownership, scrollbars, clipping and content layers.

For ordinary standalone SpinBox, make the exterior of the decrement/value/
increment assembly read as one restrained rectangular input with the same
resolved outer corner radius and neutral perimeter color as the stock
numeric value input. Round only the four outer corners of the two end
affordances, using their existing bounded allocations and theme fills.
The numeric value field retains its actual shared TextField surface and
focus/Capture cue. Each internal seam is emitted once by its existing owner.
Preserve button hover/press/disabled feedback, +/- symbols, hit regions,
child editing geometry and numeric behavior. Do not add a second closed
frame around the numeric field or expand its focus cue across the buttons.

Apply the correction at the actual existing widget paint owners. Reuse the
existing canonical snapped input-surface calculation where appropriate;
do not create a new style subsystem. Keep custom selected appearances,
integrated cell ownership, accepted ListView row/header/shared-edge behavior,
ordinary popup geometry, text metrics, baseline placement, edit availability,
drafts and layout unchanged. Qualify actual composed neutral borders and
corners at 1x, 2x and a representative fractional scale, in both themes,
with focused preservation of real Focus/Capture, validation, disabled and
open popup states. Use the current TextField/ComboBox as the pixel reference
rather than comparing nominal theme width values. Reuse existing focused
tests; do not replay unrelated qualification campaigns.

## Reference-calibrated LightV3 Button material (2026-12-01)

**Status: Adopted / Binding, scoped visual correction under HAL-404.** The
maintainer selects the supplied neutral gray Button detail as the color and
material reference, not as a layout, raster asset, or size requirement. Replace
the previous LightV3 resting palette and optical calibration only. This
supersedes the LightV3-specific fixed face/perimeter/lighting values and the
fixed 0.16 LightV3 shadow opacity in INV-012-LIGHTV3-SHADOW-REFINEMENT insofar
as required by the following calibration. It preserves the existing source
family, ABI, SDF coverage and radius, finite admitted outsets and target
mapping, deterministic grain, two-cell Rest/Pressed publication and all
semantic, resource, focus, clipping and lifetime contracts.

**INV-012-LIGHTV3-REFERENCE-COLOR:** Calibrate the actual displayed resting
material in sRGB, not merely its shader uniform values. For normalized vertical
position t measured downward through the existing canonical face F, the
interior color field uses the following measured reference anchors away from
text, corners and edge relief. Use continuous piecewise-linear interpolation
between the encoded RGB anchors and the existing correct linear-light
conversion before premultiplied composition. The small existing deterministic
grain remains bounded; it does not change the intended row-median palette.

| t | sRGB target |
|---|---|
| 0.000 | #C6C6C6 |
| 0.100 | #C6C6C6 |
| 0.150 | #C5C6C6 |
| 0.250 | #C3C4C3 |
| 0.375 | #BFC0BF |
| 0.500 | #BBBDBC |
| 0.625 | #B9BABA |
| 0.750 | #B7B8B8 |
| 0.875 | #B7B7B7 |
| 0.900 | #B6B6B6 |
| 1.000 | #B5B5B5 |

The material has a fine, continuous, directional perimeter, not a separate
widget border or FocusCue: upper exterior trough #9D9D9D, straight side
contact #8C8C8C, lower exterior trough #808080, narrow inward upper highlight
#E1E1E1, and restrained side highlight approximately #C0C0C0. These are
measured composed raster targets, not blindly interchangeable raw material
inputs. Use the existing SDF distance/normal and physical antialias coverage;
preserve the current 3-logical-unit radius and canonical face size. Calibrate
the light-only relief and finite shadow response against actual output.
The shadow must read as contact depth, strongest below the face, falling
smoothly to the existing backdrop without a hard second outline. At a neutral
#D4D4D4 reference backing, the sampled lower falloff sequence after the dark
contact edge is #A5A5A5, #B8B8B8, #C0C0C0, #C7C7C7, #CBCBCB, #CECECE,
#D1D1D1, then the unchanged backdrop. These are reference observations of
combined edge and shadow, not proof of a uniquely recoverable alpha kernel.
Normalize the reference profile from the 78-sample-pixel face height to the
ordinary 30-logical-unit reference face for optical comparison. Do not copy
that raster extent into layout or bake the reference into a texture. Keep
the existing bounded E envelope and no coverage beyond it; only the LightV3
material's local optical values may be recalibrated.

Preserve the actual dark and historical V1/V2/ChampagneV4 outputs and existing
Standard and explicitly prepared appearances. LightV3 remains the same
theme-selected/explicit SDF profile; no new public profile, theme selection,
material producer or resource path. Its existing DropdownMenu consumer
continues to consume that same calibrated material, with its independent
single-trigger geometry and cues unchanged. Preserve genuine press depth
and the existing relative darker pressed center (six to eight encoded levels
below rest at the sampled central region), inverted relief and reduced shadow;
the reference does not select a new hover, press, disabled, Focus or Capture
semantic state. Actual state cues retain their existing owners.

Acceptance uses real ordinary admitted V3 Rest/Pressed rendered output at
the canonical 120x30 reference face and existing 1x/2x scales, with a
representative fractional scale. Compare the row-median RGB values at actual
sampled normalized positions against the interpolated reference field,
within one encoded level per channel in the unaffected opaque interior.
Measure edge troughs, highlight crest and bounded shadow falloff on a matching
neutral backing, report their actual color residuals and sampled positions.
Do not claim literal whole-raster identity across different scales,
backgrounds or unknown source image resampling. Preserve the existing
input/activation, retained pair identity, focus/capture, clip, grain stability
and no-idle-work assertions; update only the superseded LightV3 optical
expectations, keeping Dark expectations intact. Use actual native output and
the real existing Showcase Button and TODO Button for maintainer visual
review. A successful numeric comparison is technical evidence, not the
maintainer's subjective acceptance. No other control family redesign or
unrelated implementation follows from this correction.

## Unified ordinary input materials and refined control feedback (2026-12-01)

**Status: Adopted / Binding, scoped HAL-404 correction.** Following review of
the implemented Light control family, the maintainer accepts the current
TextField and ComboBox resting material and the blue scalar Slider Track.
The LightV3 Button is too dark, the blue input Capture outline is too
prominent, the ordinary ColorPickerField swatch is too short, and the
SpinBox reads as three separately framed controls. The following defaults
supersede only the identified earlier visual decisions. Existing user-authored
appearances, configured product colors, semantic policies and owning runtime
contracts remain authoritative.

### Ordinary enclosed input family

The actual ordinary standalone Light TextField and neutral closed ComboBox
are the visual material reference. Preserve their accepted resting face,
directional inner band, one-physical-pixel outer frame, existing rounded
geometry and finite analytic shadow. Use that same admitted material at the
actual closed DateTimePicker, DatePickerField, standalone TimePicker,
TagInput, TextArea, and the numeric value regions of standalone Slider and
SpinBox. This is the shared resting input material, not a rule that every
widget has identical geometry or semantics. Reuse the existing
Theme::input_surface_recipe and canonical snapped shell construction.
Adapt only the necessary owner-local paint lowering and ordering; do not
introduce a new appearance hierarchy, generic painter, material producer or
layout authority.

The stock light face is the current near-white to #E8E9EA vertical field;
the existing directional inner edge, neutral #96989B exterior and bounded
drop shadow (offset 0,0.75 logical, blur 1.5 logical, spread 0, black .13)
remain the actual reference. Derive geometry from the existing allocation.
The physical perimeter consistency rule of 2026-11-30 remains binding:
ordinary nonemphasized shells have one physical frame pixel and one physical
inner-band pixel. Preserve each control's content, height, metrics, real
affordance, validation, disabled/unavailable foreground and interaction.
TextArea retains its multiline extent and scroll ownership. Tag chips,
numeric child editors, calendar/time content, and disclosure affordances
remain their existing owners. Preserve real joined popup geometry, semantic
fills and seams; do not paint another closed shadowed shell across a joined
popup edge. No changes to cell-integrated grid ownership, explicit
InputSurfaceAppearance, FrostedGlass, custom prepared surfaces, or the Dark
resting material. Existing explicitly configured theme values remain
controlling. All new paint order must be explicit, including embedded text,
selection, caret, icons, scrollbar and focused content.

### Neutral Light input authority cues

For the ordinary default Light input family above, replace only the stock
blue active input perimeter with a restrained neutral projection. Navigation
Focus uses #77797B; keyboard Capture uses #55585B. Keep the existing
authoritative fact qualification and resolved emphasis widths, with the
existing snapped physical-width convention. Where the accepted current
projection is an internal segment, underline or value region, retain that
target and use the same corresponding neutral cue. A required Capture cue
must remain distinguishable from focus-only and rest under HAL-328 section
12.4. Validation error retains its actual semantic error cue and a distinct
current-owner indication. Preserve explicitly configured cue colors and
widths, actual theme precedence, cell-integrated cues, selection tint, caret
semantics, focus policy, and Dark. Do not recolor the global Capture token,
selection palette, primary accent or other widgets merely to change these
ordinary input borders. Do not remove actual Focus/Capture authority or
hide its mandatory indication.

### SpinBox unified body

The new standalone Light SpinBox material supersedes the separate central
input frame and exterior button-zone construction in the 2026-11-30
perimeter correction, as qualified by HAL-212's companion seam amendment.
One complete numeric assembly, excluding its optional label, has one
outer frame, one inner band, one continuous input face and one shadow.
The decrement and increment regions retain their precise existing
allocations and symbols. Use the existing subtle input affordance material
for their visual compartments, clipped to the shared inner face with only
the two exterior corners on each end rounded. Emit at most one restrained
one-physical-pixel divider per internal seam, using the current inner-edge
tone rather than another dark closed outline. The numeric value region is
not separately framed at rest. The actual value editor's required
Focus/Capture projection remains inside the value region as an inset
neutral underline, one snapped current emphasis width high, with distinct
Focus/Capture colors as above; it must not claim either step affordance.
Keep all pressed/hover/disabled feedback local to its actual operation,
the existing child text geometry, value/step/commit/cancel/label semantics,
and integrated and Dark paths unchanged. Do not add a Button child or an
invisible TextField shell.

### ColorPickerField swatch height

Every stock density recipe supplies the same ordinary single-line
control_height to ColorPickerGeometry::swatch_height as it supplies to the
TextField/Button family, replacing the mismatched fixed density literals.
The existing public geometry field remains the explicit authoring input;
honor explicit custom dimensions and actual constraints. The normal
standalone allocation, painted swatch and hit/popup anchor agree. Existing
cell constraints and grid ownership remain authoritative, with no row-height
expansion or second hidden size authority. Preserve the actual selected
color without a decorative gradient or tint across the value itself,
width, popup, commit/revert and availability behavior.

### Slider Track material

An enabled ordinary scalar Slider in Track display style uses the same
resting track/fill/thumb material through hover, pointer press, drag,
release and keyboard adjustment. In the approved stock Light recipe
the fill remains #3299DE with the current ridge/lowlight recipe, and the
thumb remains #F1F2F2 with the current fine rim and analytic shadow.
Preserve existing resting Dark and explicit product palettes. Pointer
drag changes only the value-dependent fill extent and thumb position,
not fill color, thumb size, lighting, edge, shadow or relief. No drag-driven
visual transition or new hover animation is required. Actual keyboard
Focus/Capture still receives its separate required visible cue under
HAL-328; distinguish the two authority facts without changing the track
material or value geometry. Preserve existing focus geometry reservation,
numeric editor, label, endpoint mapping and disabled presentation.
HAL-210 governs cursor custody and drag termination. RangeSlider and
Slider Bar/Pill/Radial presentation and behavior are not changed.

### Lighter existing LightV3 Button

The maintainer's latest visual review supersedes the previous absolute
LightV3 color target. For the next actual review candidate, lift every
encoded RGB channel of the preceding eleven interior anchors by 24 levels
(clamped to 255); retain their positions, interpolation and existing
bounded grain. This selects center #D3D5D4, upper #DEDEDE and lower
#CDCDCD. Lift the preceding composed neutral edge/highlight targets by
the same 24 levels, preserving directional order; retain the established
finite SDF contact shape and reduce the existing Light shadow opacity
from 0.62 to 0.40, preserving its bounded directional falloff. The
previous absolute reference shadow sample sequence is superseded, not
a mandatory exact raster target for the lighter material. Preserve the
seven-level relative Pressed interior depression, concave relief,
reduced pressed shadow, genuine interaction cues, radius, mapping,
admission and source/lifetime contracts. Existing LightV3 consumers
including DropdownMenu receive the same material. Preserve DarkV3,
historical V1/V2, ChampagneV4, Standard and explicit prepared appearances.
No public profile, shader pipeline or resource mechanism is added.

### Qualification

The observable goal is the complete actual ordinary Light Showcase and
TODO input family, not a mockup or a collection of separate test images.
Use the nearest existing actual Metal and routed input proof paths and
one ordinary native build of each real application, plus the existing
locked WASM checks for changed shared code. Compare the new resting
material against current TextField/ComboBox at intended scales including
a representative fractional ratio. Verify one genuine SpinBox shell,
exact existing hit/value/child regions, numeric editing and step actions;
date/time and TagInput popup/validation, TextArea editing/scroll,
actual focus/capture distinction, ColorPickerField equal default height
at every density and preserved selection/commit, and ordinary Slider
drag visual invariance and cursor restoration. Verify real content
visibility across all changed paint layers. Update the existing LightV3
optical expectations to the translated anchors; retain all applicable
non-optical and Dark checks. Preserve unaffected output and explicit
custom/integrated paths. Reuse source-valid evidence rather than replaying
unrelated matrices. Actual screenshots and numerical checks support
technical acceptance; the maintainer owns subjective visual acceptance.

## Light binary selectors and SegmentedControl typography (2026-12-01)

**Status: Adopted / Binding, extension of the current HAL-404 control-family
correction.** The maintainer requests a coherent material treatment for
the ordinary Checkbox, RadioButton/RadioGroup indicator and Switch, and
two small typography corrections to the SegmentedControl. The preceding
ordinary input/Slider/LightV3 correction remains in force. This section
adds only these appearance requirements.

### Binary selector material

For the ordinary standalone Light selector, use the accepted Light input
family's restrained directional relief and neutral fine perimeter, with
the accepted Slider's blue as the active-value accent. The initial
stock palette uses #FAFAFA to #E8E9EA neutral face, #96989B exterior,
#FFFFFF to #E7E8E9 inner band, and the already admitted small Light
analytic shadow where appropriate. A checked Checkbox uses a restrained
blue face from #4CA9E7 to #2787CD with #347FB1 edge and its existing
clear light checkmark. The ordinary RadioButton keeps a circular body
with the same neutral perimeter and recessed face, and the existing
selected dot uses the blue material. Do not depict an unselected
RadioButton as a selected option. Use the actual existing checked,
pressed, hover and disabled facts and presentation samples, with
finite existing interaction feedback. Disabled states remain readable
and distinguish their actual value without bright active-color emphasis.

The Checkbox uses a modest rounded visual perimeter, radius 2 logical
units bounded by the actual indicator extent, with its existing size,
checkmark geometry and label placement. RadioButton retains its actual
circular indicator extent and dot geometry. Share the existing
RadioButton/RadioGroup paint owner, not a second selection mechanism.
The ordinary Light Switch uses a capsule track with an inset moving
neutral circular thumb (#F1F2F2, fine gray rim, restrained highlight
and contact shadow). OFF is a neutral recessed track (#C8CACC to
#DADCDD); ON uses the same blue family as the checked Checkbox.
Use the admitted existing SwitchGeometry.thumb_diameter/thumb_inset,
snapped and bounded endpoints and the existing toggle_t position.
Keep the actual ON/OFF fact authoritative throughout travel. Preserve
the current layout, hit region, indicator and label order, both label
sides, existing animation lifetime, press/release/cancellation,
keyboard and binding semantics. This supersedes INV-012-SWITCH-STOCK's
rectangular stock rendering only for ordinary Light; explicit
SwitchAppearance continues its exact authored flat rounded recipe,
including its own geometry/color and focus qualification.

Preserve explicitly authored relevant theme colors, the existing
CellIntegrated/full-cell Checkbox projection and grid ownership, the
default-selector focus exception under HAL-208/HAL-328, and the
existing Dark presentation. No new Button/Checkbox children, generic
skin service, SDF material producer, global accent replacement,
input ownership, new animation or layout metric. Use existing
Theme-owned values and admitted local paint primitives with explicit
Z, bounded coverage and existing clip/surface scope. Preserve the
ordinary text weight and enabled/disabled label colors of these
labeled controls.

### SegmentedControl label projection

For enabled segments of the ordinary Light control, use the normal
primary text color for unselected captions. The actually selected
caption keeps its existing selected foreground, but all captions
use the same Regular shaping and unchanged font size regardless of
selection. Disabled captions remain muted, including a disabled
selected caption. Preserve the existing maximum Regular/Medium
measurement reservation, baseline, centered captions, connected
shell, equal/intrinsic/fill sizing and actual overflow contract.
Changing selection shall not resize or shift boundaries or change
the apparent caption size. Retain the approved blue selected face,
explicit product color precedence and existing Dark appearance.
No new selection, input, focus or layout policy is introduced;
HAL-274's remaining Draft clauses are not adopted.

### Slider clarification

The maintainer explicitly reiterates that the preceding Track
amendment preserves the exact resting thumb size, color, rim,
highlight, shadow and relief through drag; only its position and
the corresponding value-dependent filled extent change. Neither
pointer drag nor the accompanying keyboard Capture may enlarge
the thumb, change the blue fill or replace its neutral thumb.
Use the existing separate authority cue and capture-qualified
hidden mouse cursor rule; do not reinterpret this as a hover/
pressed material redesign.

Verify the actual ordinary selectors in the current native Showcase,
including true checked/unchecked and ON/OFF states, disabled,
activation and cancellation, shared RadioGroup projection and
clean retained settlement. Preserve explicit rounded Switch and
integrated Checkbox results. Prove selection-independent Regular
caption shaping and enabled primary captions, unchanged selection-driven
geometry, disabled treatment and independent focus.
widget/Metal/input tests and the current combined native/wire
qualification; do not create a separate broad test campaign or
repeat unaffected qualification.

## Tag values and navigation strip refinement (2026-12-01)

**Status: Adopted / Binding, additional scoped HAL-404 appearance correction.**
The maintainer requests that the refined input material also reach Slider
numeric value fields and both TagInput value presentations, and rejects
the existing flat TabBar and Breadcrumbs appearance. The previously
adopted ordinary input, scalar Slider and binary selector corrections
remain in force. This section adds no new navigation or editing capability.

### Numeric fields and TagInput values

Every existing standalone Slider numeric value field, on either side and
in every existing display style, uses the accepted ordinary Light input
shell, with the same resolved frame, inner band, face, shadow and neutral
authority cue. Preserve its layout, actual text/child editor geometry and
value semantics. The Track-specific drag appearance and cursor rule is
unchanged; other track/dial/body materials are outside this correction.

For the ordinary enabled standalone stock Light TagInput in Chips mode,
committed or currently working chips use a raised neutral face
(#FBFCFC to #DDE3E7), a one-physical-pixel #B5B9BC perimeter
and a one-physical-pixel inner band (#FFFFFF to #C9D1D6).
Retain the existing chip material admission and actual chip radius,
label, close rectangle, and overflow geometry. No detached shadow.

The existing close region of an interactive non-flashing chip uses
the built-in vector CLOSE icon. At rest its ink is #59646C with
no independent backing, well or rim. Actual close-region hover
adds the resolved controls.background_hover circular backing and
uses typography.primary ink. Center the decoration in the actual
close rectangle; its diameter is the smaller close extent minus
two logical units, rounded down to physical pixels. Snap its
position and preserve the existing bounded icon extent. Where
the actual extent cannot admit the mark, the vector icon is
unavailable, or relevant close colors are explicitly customized,
retain the existing close-glyph path. Preserve validation flash,
unavailable/disabled, integrated, no-match creation, Dark and
custom appearance paths and all actual input/commit semantics.
No new Button, hit target, state or removal mechanism. The chip
remains a value representation, not an ordinary action.

In the actual TagInput popup, the existing owner-painted per-item check
indicator uses the same refined Light Checkbox palette and bounded
rounded indicator treatment, at its existing row-local size and
position. Reuse the Theme recipe and existing paint primitives; do not
mount a Checkbox or transfer selection authority. The actual working
selection determines checked state; current row highlight remains
independent. Enabled checked rows may carry the restrained #EEF6FC
background, with the existing highlighted-row color taking precedence.
Unchecked rows retain the ordinary popup background. Preserve muted
disabled/limit-denied labels, group headers, actual check glyph contrast,
the joined popup perimeter, scrolling, filtering, close/commit policy,
all existing hit geometry and the tree-owned inline text editor.
Keep the other existing TagDisplayMode behaviors and Dark/custom
appearance paths intact.

### Complete Light TabBar

Implement the existing HAL-404 section 12 and HAL-219 through the
actual TabBar, not a Showcase-only decoration or replacement container.
The current stock Light material is defined by the later "TabBar
material refinement" clause in this SPEC. It preserves the connected
rail, externally supplied active identity, independent roving keyboard
target and required focus cue, current click/keyboard intent and
active-tab no-op behavior. Do not treat the original blue indicator,
selected Medium caption or individually raised inactive material
as an alternative current recipe.

Reserve the maximum measured Regular and Medium label width with
the existing padding through Layout, independent of selected identity.
Preserve existing height, logical ordering, actual horizontal scroll,
viewport clip, scroll restoration, keyboard reveal and content ownership.
Do not add close, pin, drag, scroll-arrow, routing, tab-content or
container functionality. All decorations remain within the actual
strip and use explicit local order, without escaping the existing
viewport or changing input geometry.

### Light Breadcrumbs

The ordinary Light Breadcrumbs remain a compact resolved navigation
path, not another TabBar, action toolbar or hierarchy widget. Earlier
enabled navigable crumbs use ordinary primary text, at the existing
font size. The current crumb is distinguished by real Medium weight
and a modest inset neutral capsule-like rounded face (#F6F7F7 to
#E6E8E9), radius at most 4 logical units, a fine #C5C8CA boundary
and restrained inward highlight. It is not a raised action Button;
do not add a blue selection accent, fabricated disclosure or click
affordance to an ordinary non-navigational current crumb. Retain the
existing light muted separator glyphs and their actual separator
gaps. Disabled remains muted. Preserve the existing optional explicit
current-crumb dropdown and its real MenuSurfaceOverlay ownership,
anchor and navigation intents. Actual eligible roving focus must
remain distinguishable without creating new focus authority. Measure
both weights through the existing Layout owner so that a change
of current identity does not shift neighboring crumb allocations.
Preserve existing density, baseline, clip, path order, empty-path
contract and every current activation rule.

The Light recipes belong to the existing Theme value owner and the
individual existing widget paint/layout owners. Preserve explicitly
configured product color authority and existing Dark presentation.
Use no new public API, widget family, renderer pipeline, generic
decoration system, global palette mutation, hidden state or animation.
The observable result is the actual complete existing Showcase header
and working TagInput/Slider controls, not mockups. Verify both numeric
field sides and editing, actual chip removal/overflow and popup
selection, separate selected/highlighted/disabled states, real tab
scroll and activation/focus, breadcrumb navigation and optional
dropdown, stable selection-independent geometry and retained settlement.
Use nearest existing focused tests and the current combined native
Showcase/TODO and WASM qualification. Preserve all prior authorized
work and unrelated behavior.

## Mechanical authority cues, range continuity and navigation relief (2026-12-01)

**Status: Adopted / Binding, scoped visual correction under HAL-404.**
The maintainer rejects the bright blue circular Slider focus outline,
requires visible focus again on the ordinary binary selectors, requests
a matching enabled RangeSlider material, a crafted tooltip surface and
more material structure in the tabs. Preserve the accepted resting
TextField, ComboBox, scalar Track, Radio selection, Checkbox, Switch,
SpinBox, SDF Button and other previous control-family results.

### INV-012-NEUTRAL-KEY: Mechanical focus mark

For ordinary stock Light scalar Slider Track, RangeSlider Track and
its existing round-thumb Radial fallback, Checkbox, RadioButton/
RadioGroup and Switch, use a fine neutral full indicator perimeter
rather than the former heavy lower-rim mark. Navigation Focus is
#77797B at one physical pixel. Where keyboard Capture is already
admitted, use #55585B at two physical pixels when the actual extent
and existing glyph clearance admit it, otherwise one physical pixel.
Do not add an exterior halo or full-label enclosure. This is not
a change to resting indicator/thumb dimensions, material or hit
geometry.

Snap the actual indicator rectangle to the existing physical grid.
Use its actual rounded silhouette, with the inward border width
bounded by half the smaller actual extent and, for glyph-bearing
selectors, the existing glyph clearance. If that limit cannot admit
one physical pixel, omit the degenerate decoration. Clip to the
actual indicator bounds. Paint above its material and below the
checkmark or selected dot. Reuse the current shared pure-paint
helper; no new renderer pipeline, state mirror, animation or
geometry reserve. Preserve the existing explicit configured focus/
capture appearance path.

The cue follows actual eligible Navigation focus or owner-qualified
keyboard Capture, never mouse drag, hover or selected value alone.
Preserve PointerDriven suppression and the actual framework cue
authority. RangeSlider marks the actual keyboard-focused endpoint
after both thumb materials, preserving pointer active-handle order
and overlap rules. Stock Light Radio uses the actual group-member
focus and current framework eligibility, independently of selected
dot and ordinary hover/press feedback. Checkbox and Switch mark
only their existing indicator/track. They gain no Capture eligibility
or second framework enclosure. Disabled/unavailable controls have
no live cue; remove it on the first admitted paint after authority
loss. HAL-208 retains the scoped selector focus exception.
Preserve explicit SwitchAppearance full-control cue, CellIntegrated
focus ownership, Dark and nonstock control appearances, scalar
Track drag cursor, exact value mapping and existing dimensions.

For the ordinary mechanical Checkbox mark, retain its existing
three points, core thickness, actual color and check_t alpha.
Use the admitted HAL-358 analytic contour core with zero halo,
zero front emphasis and no luminance lift, so the two legs form
one smoothly joined checkmark rather than two visibly intersecting
strokes. Preserve the existing bounded line fallback on refusal.
This applies only to the current mechanical Light non-full-surface
branch, including its admitted intrinsic cell variant; the special
full-cell Bool path and its HAL-391 contrast law remain unchanged.

### INV-012-RANGE-MATERIAL: Round range continuity

The ordinary stock Light round-thumb RangeSlider uses the same
existing scalar Track recipe: enabled fill #3299DE with the same
ridge/lowlight, and both thumbs #F1F2F2 with the same fine rim and
analytic contact shadow. Use the existing shared track/thumb lowering
and Theme-owned recipe, not another renderer or hardcoded parallel
palette. Snap the rendered perimeter through the admitted existing
projection without changing logical value endpoints, hit geometry,
anchor ticks, label allocation or center/endpoint mapping. Preserve
the actual current RangeSlider Track allocation and distinct low/high
identity, ordering, active endpoint stacking, center sliding, touch
and keyboard semantics, value emissions, disabled state and all
existing Bar/Pill and Dark/custom paths. Enabled stock Light round
thumbs keep their resting dimensions, fill, rim, lighting and relief
during pointer drag, hover, keyboard adjustment and keyboard Capture,
just as scalar Track. Only the value-dependent fill extent and thumb
positions move; the separate keyboard authority mark is not a
material change. HAL-275's companion amendment qualifies the old
active-size rule for this scope only. Do not introduce a new cursor
behavior or change drag ownership for RangeSlider in this material
correction.

### Tooltip surface

The ordinary stock Light Tooltip is a small, opaque, subtly warm
neutral plate, not an interactive button or flat white text box.
Preserve the existing font size, actual content measurement and
padding (8 logical horizontal, 4 vertical), anchor size, viewport
placement, gap, dwell and dismissal ownership. Use radius 4 logical
bounded by actual extent, one physical #AEB1B3 exterior pixel,
one physical inner highlight from #FFFFFF to #E0E2E3, and face from
#FAFAF9 to #F0F1F1. Add a bounded rounded drop shadow with logical
offset (0,1.5), blur 3.5, spread 0, black .16 for stock values;
preserve explicitly configured shadow and color authority. Use the
existing Theme and actual TooltipSurface owner. Render shadow,
perimeter, inner band, face and text in explicit increasing local
overlay order. The existing full rectangular TextBackgroundSpan
must not overpaint the rounded frame or the face. Both managed
paint_standalone and explicit TooltipSurface::paint_overlay use
the same actual lowering, not duplicated recipes. Keep existing
Dark/custom presentation, passive overlay, no hit/focus/capture,
no new timers or runtime allocation policy. This is not Popover,
Coachmark, placement or tutorial-sequence redesign.

### TabBar material refinement

The next stock Light TabBar candidate draws inspiration from the
thin double lip of the maintainer's fifth reference image, sample
D, and the inset rim of the fourth image, sample C. The images
are optical inspiration, not measured raster targets, prescribed
widget dimensions or a request for independent SDF Buttons.

Retain the actual connected rail and current geometry/scroll and
selection contract. Every inactive tab has its own restrained
low-relief face within its allocation. The maintainer's direct
correction of 2026-12-01 at 18:12 UTC removes the previous
one-physical-pixel inter-cell clearance. Neighboring faces meet
at the common snapped allocation boundary; the terminal face
likewise ends at its snapped allocation edge. Keep
the established top inset, radius 3 logical bounded by the face,
and unchanged allocations. Round only the upper-left and upper-right
corners; both lower corners remain square in every material layer
and state. Reduce upper radii for the inner insets, preserving zero
lower radii. Use existing asymmetric rounded geometry and bounded
gradient clipping. The exterior, inner band and face all terminate
at the top of the existing continuous snapped one-physical-pixel
lower rail boundary. Only the top and side edges receive individual
perimeters and inner bands: no individual bottom lip, baseline gap
or raised tab displacement. Do not change the rail's allocation,
logical tab allocations or hit/scroll geometry. Adjacent edges meet
without an additional independent separator or artificial clearance.
The inactive tabs constitute a quiet, relatively recessed plane.
The rail face runs vertically from #E6E8E9 to #E8EAEB, with its
shared #B5B9BC lower boundary. Each inactive tab has a single
one-physical-pixel #C6CACD exterior edge, no inner bevel, and a
shallow face from #E3E5E6 to #E8EAEB. Enabled inactive hover uses
#BBC1C5 exterior and #E8EBED to #EFF0F1 face, still without a bevel.

The actual selected tab appears as a solid piece projecting toward
the viewer, not a face displaced upward. Its one-physical-pixel
exterior is #A2AAAF, and its face is #FAFBFC to #EBEEF0. Reserve
a directional inner bevel of 1.5 logical units snapped to physical
pixels, at least one physical pixel, where the actual extent
permits a positive interior. The bevel runs from white at its
left edge to #A6AFB5 at its right edge. Overlay white upper light
through the first bevel width, fading to transparent by the second;
the inset face covers its interior. All three material layers
terminate at the same shared lower rail. In a narrow extent that
cannot admit the complete bevel, retain a bounded exterior and
face without inventing geometry. No independent lower lip.

Reinforce the depth relation with short contact shades inside the
immediately neighboring inactive faces. Use #424C53 at alpha .10
on the selected tab's left and .18 on its right, fading away from
the selected edge to transparency across two logical units snapped
to physical pixels, at least one physical pixel and bounded by
the actual neighboring face. Respect the actual upper-rounded,
lower-square clip, label layering and shared rail. No detached
shadow, overflow, expanded hit region or additional input owner.

Only the actual selected TabId supplies this bevel and neighboring
shade relationship, independently of hover, press or framework
focus. Inactive surfaces remain quieter, including on hover.
At ordinary native display size the selected tab should be readily
distinguishable by this relative relief after the pointer leaves
and focus moves into the content. The stock Light blue indicator
remains removed. Preserve caption style and the separate keyboard
focus mark below. Actual optical acceptance remains with the
maintainer.

All stock Light tab captions use the same Regular shaping,
existing font size, primary enabled foreground and existing
centered placement. Preserve the established selection-independent
maximum Regular/Medium measurement reservation. Preserve disabled
muted foreground and no active hover on unavailable items.
The maintainer's latest direct correction supersedes the earlier
focus-as-perimeter decision. The independent current eligible
roving keyboard focus is indicated by a small graphite dot
(#505457) in the existing leading caption reserve, not by altering
the selected or inactive material. The dot diameter is the
existing positive finite focused width snapped to physical pixels,
with a minimum of two physical pixels; its center is vertically
aligned to the tab, with a preferred three physical pixels
of clearance before the centered caption. Snap its position.
Where that preferred gap does not fit, reduce the gap to one
physical pixel and bound the diameter by the actual available
leading reserve. Keep at least one physical pixel of separation
from the edge and caption. Use the same rule for trailing
reserve only when the leading reserve cannot fit a mark.
If neither side can fit, use a short graphite horizontal mark
within the available interior reserve above or below the caption
(one physical pixel thick, at most six physical pixels long).
Do not overlap caption ink or extend allocated geometry. This
fallback is needed in compact density and narrow configured
geometry; the ordinary eligible cue must not disappear merely
because the preferred clearances fail. Only a genuinely
degenerate/clipped extent that cannot contain a physical-pixel
mark may omit it. No focus-dependent material perimeter.
A zero configured focus width retains its existing explicit suppression meaning.
Preserve existing actual keyboard eligibility, internal focus
identity, reveal, clip and retirement; preserve nonstock palette
and Dark presentation. These scoped appearance decisions
supersede the prior full perimeter/inset and focus-as-perimeter
clauses, not HAL-219/HAL-404's semantic contracts. Do not add
navigation capability, new layout state, or modify SDF Button
material.

Qualification: actual ordinary native Showcase and TODO, nearest
existing focused selector, Slider/RangeSlider, navigation and
Tooltip tests, actual Metal at ordinary and fractional scale.
Demonstrate the mark on checked and unchecked, selected and
unselected, ON and OFF, only current owner/internal endpoint;
different Focus/Capture for both Track families; no residual mark
after loss, no change to base material/value/geometry at fixed
value through pointer drag. Verify the approved Light Range fill,
both thumbs, center drag and coincident endpoints, and preserved
nonstock/Dark/other display paths. Verify actual managed tooltip
face and text with intact dismissal/pass-through, and actual tab
active/inactive/hover rendering and scrolling. Keep proof focused
on changed paths and retain source-valid earlier evidence. The
maintainer owns subjective appearance acceptance.

## Light DateTimePicker overlay and dense data surfaces (2026-12-01)

**Status: Adopted / Binding, scoped HAL-404 appearance refinement.**
The maintainer requests the same coherent mechanical visual quality
for the actual DateTimePicker popup, PropertyEditor, ListView and
TreeView. The accepted standalone controls, navigation, semantic
states and underlying data/interaction contracts remain in force.
This is a stock Light appearance correction, not a redesign of the
date/time model, tabular geometry, editor residency or public API.

### DateTimePicker popup

Treat the existing popup as a single instrument-like selection
surface, not a collection of unrelated controls. The current closed
field remains unchanged. Preserve actual popup placement, window
clip, join outline, column/row/header/footer geometry, density,
scrollbars and hit regions. The window overlay remains the same
owner, including a popup opened from an integrated cell. Use the
existing clipped popup interior and qualified single joined outline;
never cast a second shadow across a joined attachment or restore
the trigger's suppressed cell frame. For an independently enclosed
integrated popup, retain its existing outer boundary and radius.
The ordinary stock Light popup body remains opaque #FAFAFA.
Use a restrained vertical #F4F5F5 to #E8EAEB material inside each
existing column header, and #F4F5F5 to #E7E9EA across the existing
footer. Keep the existing separator and perimeter positions. No
additional enclosing shells or margins, no geometry change.

Use ordinary primary text for enabled column captions at the same
font size and weight. The actual keyboard-active column retains
its existing authoritative qualification and underline geometry;
use the ordinary neutral Capture cue (#55585B), not the bright
blue stock border. Calendar cursor and selected date remain
independent. The existing actual keyboard cursor outline within
the current day cell uses the same graphite cue, snapped and
bounded by that cell. Do not remove the only keyboard indication
or paint a cursor based on selected value alone. Keep the existing
caption and day grid measurement, baselines, date order and
weekday presentation. Unavailable text and actual day strike
marks remain distinguishable.

Reuse the accepted selected SegmentedControl palette for enabled
selected year/month/hour/minute/period rows, day endpoints and
current Start/End selector: #A2D1F1 to #79B5E4, edge #4598D0, with
ordinary primary dark text. Paint within the actual existing
selection rect, radius at most 3 logical units, one physical
perimeter pixel. A bounded decorative inset of 1 logical unit
is allowed for date grid endpoints and list rows, without
changing the hit rect. A date-range interior is a quiet #E3F1FB
fill within the actual range-cell projection; contiguous interior
cells read as a continuous range, not a row of individual action
buttons. Preserve the existing endpoint and range-membership
semantics, including unavailable or invalid working values.
A selected but unavailable value keeps a muted neutral selected
surface and muted text, not the available blue face. Hover uses
a restrained neutral or pale blue tint, never implies selection,
and cannot make a forbidden target look available. Preserve
existing target_editable/target_available distinctions and
working-value/status/error visibility.

The existing footer Cancel and Apply operation regions use
small crafted neutral raised faces, with one physical exterior
rim, one physical inner band and the current bounded radius
(up to 3 logical units). Cancel: face #FAFAFA to #E8E9EA, edge
#AEB1B3. Apply when admitted: face #E7E8E8 to #CDCDCD, edge
#96989B. Inner highlight #FFFFFF to #D5D7D8. Hover modestly
lightens the face, pressed reverses the relief and darkens
the face by the existing operation feedback; the unavailable
Apply uses the quiet disabled material and muted foreground.
Retain existing real armed/hover/available facts, precise
hit targets and ordinary caption measurement. These are existing
DateTimePicker-local operation regions, not Button children,
a new SDF producer, a second event route or a new default
action policy. Paint the footer surface behind those faces.
Keep the actual status caption, error, Apply and Cancel
semantics and current geometry unchanged. Existing scrollbar
thumbs retain their size, track geometry, hit/drag and visibility;
a bounded neutral gradient derived from the actual stock
resolved thumb color may give them the same restrained relief.
Preserve configured scrollbar values. No global scrollbar
restyle.

Resolve stock role admission and all new optical values in the
existing Theme owner; reuse the current local paint primitives,
explicit Z and asymmetric/joined clipping. Do not add a generic
popup material service. Explicit input, semantic, accent,
typography, shadow and other configured appearance values
continue to govern their actual roles. Preserve Dark and
nonstock appearance paths. The actual Date, Time, DateTime,
DateRange and DateTimeRange modes, H12/24, exact values, bounds,
off-grid time, unavailable components, range validation, input
capture, popup lifetime, no-fit/scroll placement, Cancel,
Apply and callback behavior are unchanged. The separate
legacy DatePicker contract is not adopted or altered.

### Shared data-view material

The ordinary Light ListView, TreeView and PropertyEditor must
read as one professional dense data-view family. The common
material is Theme-owned; the existing actual view paint owners
consume it on their current header, body and footer allocations.
The geometry/topology substrates stay sealed and remain
presentation-independent.

For the stock Light column header, use one continuous square
band, face #F5F6F6 to #E1E3E5, with a restrained one-physical-pixel
upper highlight #FFFFFF within its bounds where the extent
permits. The footer uses #F1F2F3 to #E5E7E8 within its existing
band. Keep the actual shared bottom/header-body, footer/body,
column and exterior boundary strokes; do not add a second
stroke, blank seam, gutter, independent cell button, rounded
table corners or shadow across a neighboring panel. All three
views use the same rest header recipe so aligned headers
continue to meet without a material discontinuity. Respect
the existing optional header and footer, pinned/scrollable
domains, viewport and owner-specific clipping. The existing
ListView column hover/press/sort feedback and drag ghost use
the same material with existing current feedback samples,
rather than replacing an active header with a stale flat
background. Preserve actual sort indicator, settings area,
resize affordance and all interactions. Do not add sort or
click affordances to PropertyEditor or TreeView headers that
do not possess those operations.

Use ordinary primary foreground and the admitted genuine upright
Inter 475 caption face for stock Light ListView, TreeView and
PropertyEditor column titles, under HAL-048's scoped caption extension.
This is a local data-caption treatment, not a change to ordinary
Medium resolution. Retain the existing styled and ordinary shaping
fallbacks if the dedicated binding is unavailable or refused.
Keep the existing font sizes, text insets, canonical baselines,
fixed column widths, heights, density and clips. Where the current
view has title-dependent autosize, measure the same actual styled
title in the existing measurement path, including indicator and
clip reservation. Existing layout-published font metrics may carry
the resolved measurement style; no second geometry/font owner or
scan outside the existing visible-row autosize contract.
Explicit typography overrides and Dark retain their existing
presentation.

Keep the data body calm and flat, without repeated rounded
cards or gradients across rows. The ordinary ListView's
existing alternating-row path uses stock #FFFFFF / #F6F7F8,
including its current row ghost projection. Preserve the
ordinary TreeView and PropertyEditor continuous row background;
do not introduce zebra striping where it does not exist.
Retain existing selected/hovered/contextual/inactive/focused
row and cell precedence, severity and subdued projections,
read-only/disabled affordances, text colors and prepared cell
edges. These are real semantic surfaces, not decorative
selection. For the existing stock pinned tint, use the same
#8090A8 tint with alpha .12 instead of .26 throughout the
actual tabular header/body/footer/ghost path. Explicitly
configured list palette values retain their own values.
Resolve these optical refinements through the existing Theme
role owner, only for the affected data-view presentation;
do not change global list or accent tokens used by unrelated
menus, dropdowns, standalone controls or other consumers.

PropertyEditor Section and SubSection remain continuous
nonselectable full-width bands under HAL-260A. Stock Light
Section face #ECEEEF to #DDE0E2; SubSection face #F3F4F4
to #E7E9EA. The actual band caption uses the same admitted
Inter 475 face as the PropertyEditor column titles, at the
existing size and indentation/baseline. Preserve current
band hover and focus overlay modulation and complete
band-width label clip. Retain the single existing archetype
fork, uniform per-cell kind dispatch, band separator
segmentation, data focus cue, edit lifecycle and validation.
Do not invent per-column special cases or nested GroupBoxes.

For TreeView and PropertyEditor the existing actual
DisclosureToggle receives a compact neutral mechanical
plate: #FAFAFA to #E8E9EA, one-physical-pixel #96989B
perimeter and bounded inner highlight where its natural
extent permits; radius 1.5 logical bounded by the actual
box. Preserve the existing +/- glyph, actual expanded
state, geometry and legibility, hover/press sampling and
callback. The current plus/minus sign uses the existing
foreground, no resize or replacement with another toggle.
Retain guide-line geometry, content-anchored dot phase,
mesh batching, indentation, actual icons, expand/collapse
and ownership; stock Light TreeView guide ink #C6CACD
instead of the existing darker blend. Explicit custom row
or guide-affecting colors preserve their prior projection.
No new child creation or topology mechanism.

### Cell-integrated material continuation

The companion HAL-391 amendment qualifies material changes
only within already admitted cell editors. Keep the single
prepared cell-edge authority and all actual geometry,
identity, focus/capture, row/column semantics and edit
lifetime. No independently framed whole-surface input
inside a cell.

The ordinary stock Light natural-size integrated Checkbox
uses the existing refined Checkbox material (including
rounded indicator, fine rim, blue checked face and natural
mark) inside its actual intrinsic square. Its cell supplies
the focus indication. Omit an exterior shadow or independent
focus rim for this embedding. Preserve the separately
qualified full-surface ListView Bool presentation under
HAL-391 sections 15/18/18.1 exactly, including TODO's
completion column and actual authored theme colors. Preserve
custom/nonstock and Dark paths.

In the actual qualified integrated ComboBox and SpinBox,
retain the square semantic field fill. Only the existing
neutral internal disclosure/step compartment at ordinary
enabled rest may use the accepted input affordance gradient.
Keep its current rect, one lawful seam, label/icon/text
geometry and clip; no standalone shadow, outer border,
inner field frame, new hit target or padded gap. Actual
row-hover, selected/hovered semantic appearance, browsing,
custom/no-match/loading, pressed, disabled, open/joined,
error and explicit product overrides remain controlling.
Do not apply a neutral idle gradient over a required
semantic state. Other integrated inputs retain their
existing semantic fill and text/edit/edge authority; actual
ColorPicker swatches retain their exact selected color and
natural geometry. No factory/role change or new mounting
capability is admitted.

### Qualification

The acceptance subject is the ordinary actual Light Showcase
DateTimePicker popup (including its range presentation),
PropertyEditor, TreeView and ListView, plus the real
assembled TODO inspector/date cell and shared header/seam
continuity. Verify actual rendered output and local state
transitions, not new demo-only widgets or a mock table.
Use nearest existing focused owner and actual Metal tests
at normal/fractional scales. Prove real current cell
allocation, natural Bool vs separately qualified full-cell
Bool, selection/focus/hover/read-only, header/body/footer
continuity, clipped/pinned/scroll/resize and existing sort
and disclosure behavior, retained identity and settlement.
The DateTimePicker proof covers valid and unavailable
selection, working range, real Capture/Apply/Cancel,
scroll/clip placement and current overlay ownership.
Preserve source-valid earlier proofs; do not replay unrelated
button/font/selector qualification or broad test campaigns.
Build ordinary native Showcase and TODO and check ordinary
locked WASM for both changed consumers. No new rendering,
layout, data, input or release mechanism. The maintainer
owns subjective visual acceptance.

## Light canvas and recessed GroupBox (2026-12-01)

**Status: Adopted / Binding appearance refinement.** The maintainer
approved the proposed warmer background and recessed functional grouping
treatment. This is a Theme/GroupBox appearance correction under HAL-404,
not a new container, layout, clipping or interaction contract.

The stock Light main canvas role (SurfaceColors::base0) is #ECEBE8,
replacing #F7F7F7. It remains a flat opaque color, without an
application-wide gradient, texture or shadow. Use the existing Theme
surface role and existing root/Panel background path; do not hardcode a
Showcase-only backdrop. Other surface roles, actual data backgrounds,
control recipes, semantic accents, Dark and explicitly authored
backgrounds retain their existing values. Check the actual consumers of
base0 so the new default does not disable a stock recipe accidentally.

The ordinary stock Light GroupBox is a shallow recessed functional
region rather than a raised card. Its single opaque interior is
#E7E6E3. The frame uses a bounded radius of 4 logical units and a
one-physical-pixel exterior band (#C8C6C3 at the top to #D0CECB at
the bottom). A one-physical-pixel inner band runs from #D8D6D3 to
#F6F5F2. Reduce the radius with each inset; bound all extents to the
actual allocated frame and omit a band when no positive interior
remains. This is a restrained directional inset relief, with no external
drop shadow and no separate decorative title badge.

Retain the existing Layout-owned fieldset legend position, top-edge
opening, content padding, child allocation, intrinsic height and
content_size propagation, including both the wrapped-child and
standalone multiple-child constructions. The caption uses genuine
Medium shaping at the actual configured label_size, with matching
measurement and painting through the existing text owner. Preserve
explicit font size, actual baseline policy and clipped long-title
behavior; only metrics legitimately required by the resolved style
may affect the existing legend layout. Use the existing label position
and bounded gap in the top edge of BOTH perimeter bands. The title
has no separate chip fill, rectangular/rounded outline or elevation.
Leave a genuine opening in the edge, not an opaque rectangle that
erases a previously painted border or assumes the color behind the
GroupBox. The body remains one calm flat surface. A blank title leaves
an uninterrupted top edge. Caption and decoration stay within the
actual GroupBox bounds, with correct existing local Z below child
controls and their overlays. No change to descendant clipping, hit
testing, focus, layout ownership or overlay geometry.

Resolve optical values in the existing Theme owner. Admit the new
GroupBox material only for the ordinary stock Light palette without
an explicit instance background, border or label-color override.
Preserve existing explicit backgrounds, borders, label colors and
nonstock/Dark presentation, including their existing legend path.
Explicit padding and label_size remain effective in the new ordinary
material. Do not introduce a second font resolver or change global
weight semantics. Reuse existing scene gradients, rounded clipping,
physical snapping and retained paint owners; no new renderer pipeline,
feature gate, scheduler, public appearance API or child widget.

Verify the actual ordinary Showcase Inputs and Controls, Workbench
wrapping and TODO Inspector. Nearest focused GroupBox legend,
title-change/retention, FlowGrid, actual Metal GroupBox/TagInput and
existing custom appearance cases suffice. Confirm genuine bounded
edge interruption, no caption chip, text visible at configured size,
long and empty captions, narrow/zero-padding geometry, 1x and
fractional/2x output, unchanged child allocations and settled reuse.
Preserve valid earlier custom/Dark evidence; qualify only changed
optical expectations. No broad replay. The maintainer retains
subjective visual acceptance.

## One stock mechanical material family — Dark continuation (2026-12-01)

**Status: Adopted / Binding appearance refinement; implementation open.**
The maintainer accepted the completed Light appearance and requires its
visual language to become the ordinary stock presentation in both themes.
Light remains the accepted reference at a28ab16b. Dark uses the same
geometry, directional relief, hierarchy, real state and lifetime contracts,
with a matte graphite palette rather than an RGB inversion. This supersedes
the preceding Light-only admission and preserve-old-Dark appearance clauses
only for the concrete families enumerated below. Preserve every existing
working behavior, semantic state and explicit appearance contract.

### 1. Material ownership and scope

Extend the existing Theme-owned recipes and their existing local lowering.
Select palette values from the actual current theme and relevant resolved
stock roles; do not create a second Dark widget implementation, public skin
registry, renderer, feature gate or per-example styling requirement.
Generalize the existing private Light-specific names/admission helpers where
they now serve both palettes. Preserve the accepted Light values and all its
state and custom-admission paths. Dark uses equivalent role-local admission
against the corresponding stock Dark defaults, not a blanket test of the
whole Theme. Explicit instance appearances and explicitly configured
relevant colors/metrics retain their existing precedence and qualified
fallback. Do not recolor a custom value or claim an unqualified recipe.

The default applies to ordinary stock Theme::dark and Theme::light at each
existing density, not just Showcase or TODO. The existing Theme replacement,
density and material policy owners remain authoritative. Do not change
ButtonMaterialPolicy::Standard/SdfV3 selection, the explicit Button override
and prepared appearance contract, or the held universal SDF-default proposal.
The existing Standard Button and DarkV3 material already have mechanical
relief; preserve their current values and paths in this continuation.
DropdownMenu's explicitly admitted SDF trigger remains that same consumer.
Do not adopt a new SDF capability, recolor historical profiles, or modify
LightV3. The new ordinary palette is not a request for global SDF admission.

Use the same existing bounded gradients, seams, snapped physical border
widths, rounded clips, local Z ordering, analytic contact shadows and font
owners. No outer glow, bloom, decorative texture or false depth from geometry
displacement. No changes to application semantic colors, chart palettes,
domain state, transactions, event routing or retained scene ownership.
A palette change must not change hit geometry, density or value mapping.
Real font measurement changes follow the existing layout authority; theme
switching must not rebuild or discard working control state.

### 2. Dark palette: canvas, inputs and selectors

All values below are encoded sRGB hex unless an alpha or interpolation is
stated. Gradient pairs run top to bottom unless another direction is named.

- Main canvas: stock Dark SurfaceColors::base0 is #252625. Retain the other
  existing global surface, text, semantic, accent, list and plot roles.
  All additional values below are local recipe values, not global mutations
  of those roles.
- GroupBox: fill #202121, exterior band #171818 to #343635, inner band
  #2A2C2B to #434543. Use the already adopted radius 4, two genuinely gapped
  one-physical-pixel bands, shared bounded geometry and unframed genuine
  Medium legend. Preserve real padding, child layout and custom fallback.
- Ordinary input shell: preserve the existing resolved stock Dark input
  fill #272829 and affordance #343537 as the recipe inputs. Face gradient
  #272829 to #1D1F20, inner band #4B4F51 to #2B2D2F, resting exterior
  #141516. Preserve the existing neutral input affordance interpolation
  toward the resolved affordance color, current radius, edge width,
  disabled/error and captured/focused geometry. Stock ordinary Focus color
  #8D9396; Capture #BCC2C4. Explicit focus and capture inputs, error and
  semantic browsing/custom/no-match/loading paths retain their real
  precedence. Preserve the existing InputChrome custom fallback; do not
  replace a semantic/custom fill with a fixed stock face. The same recipe
  serves TextField, TextArea, ComboBox, SpinBox, TimePicker, DateTimePicker
  and TagInput wherever their existing stock shell contract admits it.
- Shared contact shadow: retain the existing logical offset (0,.75), blur
  1.5, spread 0 and bounded ordinary casting geometry. Use black alpha .25
  in Dark; preserve .13 in Light. No independent integrated-cell shadow.
- Mechanical Checkbox and Radio neutral material: exterior #151718,
  face #292B2D to #232526, inner band #525759 to #292D2E. Checked Checkbox
  and selected Radio dot use the subdued blue family #407EAA to #2C638D;
  checked edge #385C76 and inner band #79B1D5 to #2C5D80. Preserve the
  actual check/selected interpolation, hover and press feedback, bounded
  geometry and existing analytic checkmark core, without halo or fronts.
  For Dark enabled checked marks retain white ink and actual check_t
  alpha. Dark disabled neutral face is #292B2D to #232526 unchecked,
  #454A4D to #35393B checked, edge #303436 and inner band #4B4F51 to
  #303436 for both; use a subdued #92979A checked glyph. Disabled Radio
  dot retains the existing muted-role modulation. Actual disabled value
  remains identifiable without an enabled blue affordance.
- Stock Dark Switch: OFF edge #111314, face #191B1C to #272A2B; enabled
  ON uses the same checked blue edge and face as Checkbox; disabled ON
  edge #303436, face #454A4D to #35393B. Preserve existing hover lift,
  thumb interpolation, disabled thumb modulation and the ordinary round
  thumb recipe below. Use the already adopted capsule and thumb geometry
  and current clipping, not the legacy rectangular slider.
- Scalar Track and enabled round-thumb RangeSlider: fill #518CB8 with the
  existing track-fill ridge/lowlight modulation; neutral thumb base
  #45494C, edge base #73787B, through the same existing directional thumb
  lowering and shadow as Light. Use the existing recessed Track background
  derived from current Dark surface/border roles. Retain the accepted stable
  resting thumb material and size during hover, drag and keyboard Capture,
  with only positions and actual filled extent changing. Preserve Bar/Pill,
  other Radial behavior, disabled and explicitly configured paths.
- Ordinary Dark mechanical focus perimeter follows INV-012-NEUTRAL-KEY:
  Focus #8D9396 at one physical pixel, Capture #BCC2C4 at two physical
  pixels where the existing extent/clearance admits it, otherwise one.
  Same actual owner and independent focus facts, no lower-rim mark or
  full-label enclosure. This does not grant any selector Capture
  eligibility. Preserve explicit SwitchAppearance and cell focus law.
- SegmentedControl: neutral face #393C3E to #2C2E30, ordinary edge
  #141516. Selected face #3F759B to #315D7D, edge #517E9D. Retain the
  existing disabled interpolation toward neutral, selected surface
  geometry and actual independent focus. All captions retain Regular
  shaping and the existing selection-independent measurement reservation.

The HAL-208 and HAL-275 companion amendments extend the scoped current
selector/track appearance law to Dark. The change to stock focus
projection qualifies the earlier HAL-328 section 12.4 default-selector
exception, not its actual keyboard authority, policy, or enclosure
requirements for other controls.

### 3. Dark navigation and local chrome

TabBar uses the complete accepted directional-bevel contract, with
unchanged allocations, no individual bottom lip, no blue indicator,
and common Regular text across active, inactive and focused targets:

- Rail #292B2C to #2C2E2F, common lower edge #4B4E50.
- Quiet inactive face #292B2C to #2D3031, exterior #3A3D3F;
  inactive hover #323536 to #36393B, exterior #484D4F. No inner bevel.
- Selected face #45494C to #35383A, exterior #4F5456.
  Selected inner bevel runs left-to-right #73787B to #202224. Upper
  light #787D80 remains through the first bevel width then fades to
  transparent through the second. Preserve the exact existing
  1.5-logical snapped bevel and narrow-extent fallback.
- Adjacent contact shade is black alpha .18 on the left and .26 on
  the right, fading away from the selected edge within the same two
  snapped logical units and neighboring face clip. Preserve the
  current shared rail, upper-rounded/lower-square silhouette and
  actual active TabId, independently of hover and focus.
- Separate current keyboard mark #A8AEB1 uses the existing bounded
  dot/line fallback, with no added layout or focus authority.

Breadcrumb current capsule: edge #232628, face #414547 to #303335,
inner band #62676A to #282C2E. Retain the existing genuine Medium
current crumb and actual navigation/overflow behavior.

Tooltip: edge #141617, face #383A3B to #2D2F30, inner band
#555A5C to #27292A. Preserve radius 4, actual text size/padding,
bounded clip and current managed/explicit overlay path. The default
Dark tooltip shadow retains logical offset 1.5, blur 3.5, spread 0,
black alpha .30; custom shadow values retain their precedence.
Keep actual tooltip foreground and dwell/dismissal ownership.

### 4. Dark TagInput and DateTimePicker

Tag chips: edge #1B1D1E, inner band #606668 to #292D2F, face
#414547 to #303537. Preserve the latest vector CLOSE and hover-only
circular backing. Resting close ink #A5AEB3, hovered ink ordinary
typography.primary and backing resolved controls.background_hover.
Retain existing close bounds, validation flash, disabled and all
custom fallbacks, actual commit/removal ownership. Popup checked
row fill #283B49 with actual current highlight taking precedence;
its existing owner-painted check indicator uses the admitted Dark
mechanical Checkbox palette at the existing row-local geometry.
No new checkbox mount or selection authority.

DateTimePicker: actual ordinary Dark popup body #242627; column
headers #383B3D to #2C2F30; footer #343738 to #292C2D; selected
available targets and Start/End selector use the same Dark
SegmentedControl selected palette. Range interior #273D4C,
selected unavailable neutral #36393B with muted ink; preserve all
current availability, range membership, actual current keyboard
column/cursor and target policies. The current separate Capture
cue uses the admitted ordinary input Capture color. Use the
existing current row-hover role, not a new selected state.

Use the existing real footer operation regions and bounded action
material. Cancel: edge #232628, face #414547 to #303335; Apply:
edge #303436, face #4B4E50 to #383C3E; both ordinary inner band
#62676A to #282C2E. Disabled: edge #303436, face #343638 to
#292B2D, band #45494C to #252728. Apply the existing local hover
lift and pressed reverse/darken treatment to those resolved
values. Retain real eligibility, armed cancellation, draft,
commit and error policy. No actual Button/SDF mount in the
popup. Existing Dark scrollbar thumb colors receive the same
bounded directional thumb gradient where stock-admitted.
Keep the entire existing popup geometry, seam, placement,
clipping and scrolling; an integrated trigger remains integrated.

### 5. Dark dense data and integrated controls

Use the shared square data-header material: header #383B3D to
#292C2E, footer #333638 to #292C2E, one-physical-pixel top
highlight #55595C within the existing header. PropertyEditor
Section #34373B to #292C30; SubSection #2B2E32 to #24272A.
Keep the existing true semantic hover/focus/selection overlays,
real single seams, no new row cards or zebra policy. Retain
current stock Dark body backgrounds and pinned tint, and all
explicit list palette values. TreeView guide ink #565D61 within
the actual existing guide geometry. DisclosureToggle uses edge
#191B1C, face #383B3D to #292C2E, band #55595C to #252829;
preserve its existing bounded sizing and +/- interaction.

Both themes use the actual shared data-caption binding at 475
for admitted stock column titles and PE Section/SubSection,
with the current styled and ordinary fallbacks and unchanged
ordinary Medium meaning. Preserve custom typography and existing
canonical baseline, measurement/autosize and clipped geometry.
GroupBox legend and current breadcrumb remain real Medium.

HAL-391 section 23's intrinsic Checkbox and internal-affordance
continuation extends to stock Dark. Only the admitted natural
intrinsic non-full-surface indicator receives the mechanical
material. Integrated neutral ComboBox/SpinBox internal compartments
use the same admitted Dark input-affordance gradient; preserve
square semantic fill, actual cell-owned exterior and every
current non-neutral/disabled/error/browsing/open/custom path.
No integrated exterior rounded frame, independent shadow or
focus owner. The special full-cell ListView Bool/Task Planner
contrast, color and transaction contracts remain unchanged,
including the >=4.5:1 actual composed checked glyph requirement.

### 6. Completion

The ordinary accepted Light output is the unchanged comparison
baseline. Extend the existing shared owner tests rather than
creating a separate Dark test renderer or copying large fixtures.
Prove actual stock Dark input perimeters, selectors/round thumbs,
group bands, tab depth and shared rail, TagInput close/removal,
date popup/range, and dense data/integrated surfaces through
existing real Metal/retained/input paths. Exercise 1x, 1.25x and
2x for changed physical boundary families, and both themes in
existing shared witnesses. Preserve actual disabled, explicit
custom, focus/capture, selection, editing and cancellation behavior.
Reuse the qualified Light tests and captures wherever the source
and claim remain unchanged; requalify changed shared lowerings.
Full-cell contrast uses the latest actually published retained
scene, not an empty quiet-frame return.

Verify the ordinary Showcase and TODO native builds and ordinary
locked WASM checks. Actual normal-scale native Light/Dark toggle
of Inputs and Controls, DateTimePicker popup, PropertyEditor,
TreeView/ListView and TODO inspector shall demonstrate the same
visual grammar, with actual control interaction and stable mounted
state. Use existing native proof routes, no new shadow app or
feature-gated production path. Source acceptance and rendered
evidence do not substitute for the maintainer's subjective optical
review. No release, remote publication, Website mutation or
Action System/Toolbar implementation is implied.

## TODO review: readable editors and tabular caption alignment (2026-12-02)

**Status:** Adopted. This scoped refinement supersedes the earlier stock editor face and tabular caption inset values only where stated below. Existing material ownership, interaction contracts, explicit appearance precedence and all unaffected recipes remain binding.

### Ordinary text editor states

For the stock standalone, enabled, writable TextField and TextArea, use a Light idle face gradient from #FFFFFF to #F2F4F5 and a solid #FFFFFF face during eligible Focus or Capture. Keep the existing Dark idle face (#272829 to #1D1F20), using #323536 to #292B2D during eligible Focus or Capture. The existing Theme-owned input recipe and paint path own these faces; retain the admitted directional perimeter, shadow and independent neutral authority cues. Focus eligibility and actual keyboard Capture remain governed by their existing owners; hover cannot fabricate Focus or Capture. Use the existing state resolution and local retained paint invalidation when the face changes. No geometry change or extra painter.

For these ordinary enabled writable editors, the stock placeholder uses the theme secondary text color at 0.90 opacity instead of the muted role at 0.45. Preserve explicit configured placeholder opacity/color inputs and nonstock appearance resolution. Preserve the existing disabled, read-only, embedded, cell-integrated, explicit-surface and other control paths, including their distinct availability cues, caret, selection, editing and input behavior. Do not globally recolor every control or force a stock recipe over a custom appearance.

### Tabular caption lanes

For ordinary ListView data columns, use the existing resolved text-editor horizontal inset (Theme geometry.text_field.padding_x) as the common leading data-caption lane for header titles and ordinary data captions. Supply that same lane through the existing custom cell-painter text_padding parameter. Preserve custom painter ownership, explicit custom content drawing, normal list geometry outside the tabular data path, column widths, sorting affordance reservations, clipping, virtualization and resident editor geometry. Apply the same title/content lane to the existing drag representation and width measurement paths wherever they project that caption. Do not infer the header lane by inspecting visible rows or transient editor residency.

TreeView data columns retain their existing aligned editor/data inset. The hierarchy-column title aligns with the depth-zero label lane (after the existing reserved disclosure and icon lane), independent of the currently visible nodes, depth and expansion state. Reuse the body-owned hierarchy geometry inputs; do not offset individual rows, change indentation or add a new column role. Keep measurement and visible title placement consistent. Header and body continue to consume their authoritative column slots without reading each other's transient geometry.

Qualify the actual native Light and Dark rendering and affected retained-state, clipping, editing, resize, sort and hierarchy paths. No new rendering pipeline, layout owner or public appearance API.

## Round slider authority indicator refinement (2026-12-02)

**Status:** Adopted / Binding. The maintainer rejects the conspicuous
stock round-thumb Focus/Capture perimeter. This narrowly supersedes
HAL-012 INV-012-NEUTRAL-KEY's perimeter color/width/shape and earlier
Focus-versus-Capture visual distinction for ordinary stock scalar
Slider Track and stock RangeSlider Track and its existing round-thumb
Radial fallback, in both Light and Dark. All actual HAL-328 authority
facts and other controls remain unchanged.

Keep the exact admitted resting thumb, fine rim, relief, shadow, size,
track and value geometry. Replace the additional authority perimeter
with one small, centered, filled neutral circular indicator inside the
actual painted thumb. Diameter is min(4.0 logical pixels, one quarter
of the smaller actual painted thumb extent). Center it exactly on the
existing snapped thumb rect. Use #A6A9AB in Light and #858A8D in Dark,
as local Theme-owned stock track recipe values. Focus and Capture use
this same mark; no outer stroke, enlargement, color change, glow or
extra layout reservation. Lower it using the existing shared
slider/thumb paint-only code, above the entire active thumb material
with strict local Z and within its allocation. No new renderer, state
mirror or public appearance API.

The mark requires actual eligible framework navigation focus or
keyboard Capture; preserve PointerDriven, residual-Escape suppression,
disabledness and scalar value-editor exclusion. Mouse hover alone
cannot create it. During a qualified RangeSlider endpoint drag mark
the actual dragged endpoint; otherwise use the actual remembered
keyboard endpoint. Do not mark the other endpoint or both endpoints
just because the whole range owns Capture. Center drag does not invent
a new endpoint identity. Preserve explicit configured focus appearances,
nonstock/disabled paths, scalar Radial and all Bar/Pill materials.

Extend the existing owner tests and real Metal witnesses to verify the
small center mark in both themes and at 1x, 1.25x and 2x, including
actual routed endpoint drag, release, keyboard focus/capture and
Escape, identical resting material outside the mark, correct endpoint
identity and retained quiet settlement. Do not substitute count-only
scene assertions for endpoint identity or actual pixels.

## ColorPicker instrument material refinement (2026-12-02)

**Status:** Adopted / Binding. Apply the established ordinary popup
material language to ColorPicker and ColorPickerField in Light and
Dark. The current flat borderless-looking popup, rectangular marker
and flat footer are rejected. This is a visual refinement, not adoption
of unimplemented HAL-272 features.

Use one independently enclosed popup shell. Stock body Light #FAFAFA,
Dark #242627; one snapped physical exterior rim Light #96989B, Dark
#141516; one physical inner band Light #FFFFFF to #E7E8E9, Dark
#4B4F51 to #2B2D2F. Rounded outer radius 4 logical units, bounded by
actual extent. Use the existing Theme-owned contact shadow recipe and
ordinary analytic paint path, clipped at the actual viewport. Body
and border must be truly visible over the underlying UI, not a shaped
space with a text background span. Preserve overlay ownership and
the existing popup allocation, anchor, padding and auto-flip behavior.
No extra hit region for decorative shadow.

Keep the existing actual HSV square, horizontal hue spectrum, gap,
and selection mapping. Use the existing GPU gradient paths without
changing color math, gradient stops or swatch value. Add one restrained
physical edge to the square and hue strip in both embedded and inline
presentation, using the corresponding resolved neutral input edge;
retain existing radii. Replace the white-filled SV square marker with
a transparent-center circular ring of the existing 10 logical unit
diameter, centered on the exact selected S/V coordinate, with a white
2 physical pixel inner stroke and black 1 physical pixel outer stroke
as already specified by HAL-272. The hue indicator remains a vertical
marker of the existing 3 logical unit width, centered on the actual
hue, spanning the strip height, softly rounded (radius bounded by
half width), with white face and thin dark contrast edge. Bound
decorative coverage to the available picker/popup allocation;
never clamp or move the underlying selected color to accommodate a
marker. Preserve inline and embedded color selection and drag paths.

In the existing footer use the already adopted DateTimePicker stock
Light and Dark footer material and Cancel/Apply raised operation
recipes (OK uses Apply face); ordinary primary text, same captions,
existing hit rectangles, no redundant new enclosing button shells.
Use actual local hover feedback on the footer operations through the
existing owner. Keep current immediate pointer-down OK/Cancel
operation semantics; do not invent a press/release or keyboard
commit policy merely for visual feedback. Preserve current popup
dismissal, rollback, callbacks and capture behavior. No child Button,
SDF producer, alternate popup authority or new animation owner.

For ordinary standalone trigger keep actual selected color unmodified,
current allocation and anchor, add the same fine neutral resting rim
and contact shadow as the ordinary input family where stock-admitted.
Use the ordinary neutral Focus/Capture colors, rather than a vivid
blue edge. Preserve explicit configured focus appearances and the
existing integrated swatch/cell authority; no integrated shadow.
Theme owns local optical values, existing custom appearance inputs
remain effective. Preserve existing layout ownership, use existing
overlay placement projection for final coordinates; no paint-driven
semantic state or new independent geometry authority.

Qualify the real Showcase ColorPickerField open/close in both themes,
including actual SV/hue drag, OK and Cancel/dismissal, unchanged
committed/draft values and geometry, actual visible shell, border,
footer and marker at DPR 1/1.25/2, plus ordinary inline/integrated
paths at the nearest existing tests. Native/Web use the same material
and ordinary rendering route. No new unrelated color-picker features.

## Explicit quiet toolbar Button appearance - 2026-12-25

**Status: Binding, scoped authoring extension.** HAL-405 section 15 defines the
explicit neutral/destructive quiet profile of the existing ordinary Button,
its owner-qualified product selection, finite Theme recipe and ordinary
appearance-over-material precedence. It reuses this SPEC's existing metric,
surface, border, content and independent focus roles and adds no rendering slot,
material producer or global appearance cascade. Ordinary primary Buttons retain
the existing configured material selection, including SDF; the Toolbar does not
select or suppress their material. InlineChrome remains the separate compact
inline profile under HAL-420 section 6. All unamended ownership, phase, instance
precedence, resource and focus contracts remain controlling; no Proposed
363/364 behavior is activated.

## Stock graphite Dark defaults (2026-12-28)

**Status: Adopted / Binding default-appearance amendment.** The maintainer
selects Dark as the framework default and a matte, nearly neutral graphite
material for ordinary stock Dark UI. Light remains a supported explicit theme;
its later visual redesign is outside this amendment. This section supersedes
earlier stock Dark palette, face-gradient, relief, shadow and cue-color values
where they conflict with the rules below, including the 2026-12-01 Dark
continuation. It does not adopt any otherwise Proposed or Draft contract.

### 1. Default selection and ownership

**INV-012-GRAPHITE-DEFAULT.** `Theme::default()` returns the stock Dark theme at
Regular density with `ButtonMaterialPolicy::Standard`. An ordinary App using
its default configuration therefore starts with this appearance. Explicit
Light/Dark values, product appearances, material selections and the existing
system-theme-following policy retain their ownership and precedence. Do not
replace a consumer's explicit choice or add a new theme-following policy.

**INV-012-GRAPHITE-OWNER.** Resolve this family through the existing Theme,
appearance, geometry, text, primitive and retained-publication owners. Define
the stock palette once as pure data and derive the existing surface, control,
border, text, selection and local recipe values from it. Missing private recipe
inputs may be added at that owner; this is not a second theme, global service,
public style registry, stylesheet cascade or alternate widget implementation.
Explicit relevant colors, metrics, prepared appearances and existing qualified
custom fallbacks remain controlling. A custom value must not be silently
replaced just because another field still equals its stock default.

The framework's Standard/SdfV3 selection and explicit Button request contracts
remain supported. Historical SDF profiles, producers, admission and resource
custody are unchanged. This amendment changes the stock Standard appearance,
not those explicitly requested profiles. The ordinary Showcase entry should
demonstrate the framework default rather than force its earlier application-wide
SdfV3 selection; dedicated material demonstrations retain their explicit choices.

### 2. Canonical stock palette

**INV-012-GRAPHITE-PALETTE.** The following values are encoded sRGB. Convert
through the existing color owner exactly once. Numeric deltas below refer to
encoded channels, not additions to stored linear-light floats.

| Role | Value |
| --- | --- |
| Deep backing and darkest seam | `#1a1b1d` |
| Inner seam | `#1e1f21` |
| Editable/value well | `#202123` |
| Recessed section body | `#27282a` |
| Resting control and section-header surface | `#2f3032` |
| Hovered interactive surface | `#424346` |
| Pressed surface | `#2b2c2e` |
| Disabled surface | `#262729` |
| Resting upper bevel | `#3c3d3f` |
| Outer panel upper edge | `#424345` |
| Hovered upper bevel | `#5c5d61` |
| Lower/outer well lip | `#2c2d2f` |
| Steel-blue accent | `#39668d` |
| Strong accent / eligible focus | `#4e7db4` |
| Primary text | `#d2d3d5` |
| Secondary text and neutral icons | `#a6a7a9` |
| Muted/disabled text | `#797a7c` |
| Text on an accent-filled value indicator | `#f4f4f4` |
| Selected data-row background | `#243442` |
| Inactive selected data-row background | `#25313b` |

These concrete values govern. The intended near-neutral graphite is not an
additional contradictory `B <= R + 2` constraint: the specified neutral surfaces
have channel differences up to five. Accent, selection and semantic colors are
distinct roles, not an excuse to tint the whole chassis blue. Preserve existing
domain/semantic meanings and explicit chart or content palettes.

Map backing to the stock canvas, wells to editable/data content, section body
to recessed containers, and the surface to headers and actionable faces. The
existing configured role names remain authoritative; equal values for related
roles do not merge their meaning. Keep ordinary data-row structure and any
existing zebra policy. Alternate and hover data-row values may use the same
neutral steps without turning rows into cards. Stock folder/file tint should
use the neutral icon role; explicit icon choices remain untouched.

### 3. Material construction and geometry

**INV-012-GRAPHITE-RELIEF.** Broad stock faces are flat. Depth comes from the
order and direction of narrow edges: deep backing, recessed body, well and
raised header/control. No decorative surface grain, gloss, broad face gradient,
outer glow or soft exterior drop shadow belongs to this stock Dark family.
Existing explicitly selected optical materials and effects remain available.

Adjacent headers use a dark seam followed by one fine upper interior highlight.
A recessed well uses a dark inner contour and a restrained lower/outer lip.
Do not paint a bright upper bevel on a value well as though it were a raised
push button. Raised buttons, square disclosure affordances and header surfaces
share the surface/upper-bevel relation; their silhouettes retain their owning
geometry. Ordered bounded edge gradients are permitted to express a directional
rim, but not a glossy gradient across the face.

**INV-012-GRAPHITE-PIXELS.** Seam and bevel bands target one physical pixel each
at the actual target scale, with a two-band construction occupying at most two
physical pixels where the existing extent admits it. Use existing target-scale,
snapping and primitive owners; Theme does not supply an assumed DPR. Keep bands
inside the allocated paint contour and retain the established bounded small-size
fallback. Do not snap or offset text independently, move the authoritative rect,
enlarge hits, change padding or alter scroll extents to simulate relief.

Retain current density recipes, bounded radii, text sizes and font bindings,
measurement, indicator/label ownership and control geometry. This is not a global
spacing/typography redesign or adoption of the Draft 092/093 taxonomies.

### 4. Owner-qualified state projection

**INV-012-GRAPHITE-FACTS.** Enabled, hovered, pressed, selected/checked/on,
expanded, validation, focus and capture remain independent facts from their
current owners. Resting actionable faces use surface and upper bevel. Hovered
actionable faces lift to the hovered surface and bevel. Pressed faces sink to
the pressed tone and may use a fine accent perimeter. Disabled faces and content
use their distinct muted roles while retaining the actual value. Static panels
do not become hover targets. Round range thumbs retain their existing stable
state geometry and internal-target law; the new material changes no range policy.

TextField and related editors use the flat well; their hover/focus state must not
raise the whole value surface. ComboBox and numeric stepper affordance compartments
remain part of their existing control geometry and use the same surface/seam
family. SegmentedControl has one joined neutral frame; its real selected segment
uses the recessed/pressed step and restrained accent edge. Selection is not
synthetic focus. Preserve the existing semantic browsing/custom/no-match/loading
values and actual invalid-state ownership.

**INV-012-GRAPHITE-FOCUS.** Where current policy requires a navigation indication,
use a clean one-physical-pixel strong-accent perimeter without glow. A two-pixel
capture perimeter, where the existing extent permits it, distinguishes current
keyboard Capture from focus-only. Current actual target, domain and application
cue eligibility remain those of HAL-328. The stock Dark indicator-local selector
projection adopted in HAL-208 remains indicator-local, now using this palette.
Do not add full-label enclosures or an independent second focus owner. Product
appearances and their current enclosure qualification remain unchanged.

An expanded/selected or pressed accent edge must not impersonate keyboard focus
or obscure the required current-owner cue. Retain the existing independent
projection or a bounded distinct inset/outer treatment within the same allocation.
Validation, hover and selection cannot erase required current focus/capture.

### 5. Ordinary consumer coverage

**REQ-012-GRAPHITE-COVERAGE.** Apply the shared stock roles and recipes to ordinary
Dark panel/GroupBox and section bands; existing disclosure affordances;
TextField/TextArea and value wells; ComboBox/ComboBoxInput; SpinBox and numeric
editing; Slider/round range controls; Button, binary selectors and
SegmentedControl; current tab/navigation/header, menu/tooltip and scrollbar
chrome; and the shared ListView/TreeView/PropertyEditor surface owners. Existing
date/time, tag and similar input shells receive the same admitted shared values.
Preserve the accepted control-specific silhouettes and all working content.

This changes their existing stock appearances, not their roles, structure or
interaction. Do not add a per-example Graphite skin, style switch, test-only
production painter, copied row engine or a new widget just to demonstrate it.
Do not replace explicit application styling or unrelated rich content with stock
colors. Integrated cell editors retain the cell-owned exterior, square semantic
fill and transaction/selection contracts; no independent exterior shadow or new
focus target is introduced.

### 6. Qualification and completion

**REQ-012-GRAPHITE-PROOF.** Establish the new constructor/App default and explicit
Light/custom/system choices; exact palette conversion and relevant custom-color
admission; actual flat well/control faces, directional seams and absence of stock
soft shadows; independent reachable state cues; current retained replacement and
stable identity on theme changes; and the existing integrated checked-glyph
contrast requirement on the actual composed output.

Extend existing owner and renderer witnesses. Use actual pipeline output at 1x,
fractional scale and 2x for changed edge families, plus native presented frames
of the ordinary controls and dense views. A compact native review must show a
section/disclosure, TextField, ComboBox, SegmentedControl, SpinBox and Slider in
one material family. Inspect rest, hover, press, disabled and eligible keyboard
focus/capture on representative real controls. Reuse unchanged Light evidence;
requalify genuinely changed shared lowering. Preserve explicit appearances and
working editing, cancellation, selection and navigation.

A generated concept or parametric illustration is reference material, not proof
that the framework renders it. Distinguish source conformance, backend output,
native presentation and maintainer optical acceptance. Light remains functional;
its structural visual redesign is not part of this unit. No remote publication,
new rendering admission, new dependency or application-policy change follows.

## Stock graphite microcontrast refinement (2026-12-28)

**Status: Adopted / Binding refinement of the stock graphite Dark defaults.**
This section implements the maintainer's review of the actual native controls.
It supersedes the earlier graphite values for the roles listed below, retaining
the matte material, existing owners and unaffected palette. It is not a new
theme, a typography system, or adoption of another Proposed contract.

### Refined material inputs

The following values are encoded sRGB and pass through the existing color
conversion exactly once:

| Role | Value |
| --- | --- |
| Editable/value well | `#1d1e20` |
| Well upper/inner edge | `#151618` |
| Well lower lip | `#333436` |
| Unselected binary-indicator contour | `#424347` |
| Raised upper inner bevel | `#444548` |
| Hovered raised upper bevel | `#5a5b5f` |
| Raised lower/outer edge | `#18191b` |
| Matte round-thumb face | `#9a9b9f` |
| Hovered matte round-thumb face | `#b4b5b9` |
| Matte round-thumb contour and authority center mark | `#1a1b1d` |
| Inactive range track | `#1c1d1f` |
| Primary text, section titles and values | `#e0e1e4` |
| Secondary text and field captions | `#96989c` |

The section body stays `#27282a`; resting actionable faces stay `#2f3032`.
Preserve the accepted hovered/pressed tones, thin selected-segment accent,
steel-blue filled extent and focus colors, disabled distinction, selected-row
roles, explicit semantic/data palettes and literal product overrides.

**INV-012-GRAPHITE-MICROCONTRAST.** Relief must remain visible in actual composed
pixels. A uniform low-contrast perimeter is insufficient. Raised Button, stepper and ComboBox affordances, enabled unselected segments
and active tab faces have a fine lighter upper inner band and darker lower
edge. Keep the joined frame and the selected segment's recessed accent outline. Value wells have the opposite direction:
dark upper/inner contour, deeper flat face and a restrained lower lip.
Unselected standalone Checkbox and Radio indicators remain clearly discoverable
with the specified well and contour. Preserve the checked/selected value and
current-owner cues. Integrated editors retain their cell-owned exterior.

Keep the existing physical-pixel extent, small-size and silhouette contracts.
Use the admitted primitive, clip and strict Z owners under PM-006/007; ensure
antialiasing and the face do not erase the intended edge. Do not add gloss,
soft shadows, texture, larger hit regions or a renderer/shader workaround.
Shared surfaces must consume the same resolved material as the actual paint.

**INV-012-GRAPHITE-THUMB.** The stock round thumb is a light matte disk with a
dark fine contour. Hover changes its face through the existing admitted hover
facts and interpolation. It does not change diameter, center, hit geometry,
endpoint identity, drag/Capture policy or stacking. The dark current-owner
center mark stays readable on the silver face. Existing shared stock thumb
consumers use this same material owner; do not copy the thumb renderer. Keep
explicit custom colors/materials and the accepted focus/Capture distinction.

### Caption and value hierarchy

**INV-012-FIELD-CAPTION-INK.** A field caption describes a value; it is not the
value. Ordinary stock Dark control-owned field captions use the existing
secondary text role. Values, section headings and action text retain primary
ink. Disabled content retains its existing muted role, and explicit relevant
colors remain authoritative. Do not infer this distinction from strings,
screen coordinates, parent type or the fact that a widget is a Label.

Standalone composition marks its intended caption role explicitly through
HAL-011's additive Label color-role API. Plain Label remains Primary. Resolve
the role from the current Theme at paint, including selected-text foreground;
do not bake a build-time RGB value into a caption. Existing Light control-owned
caption defaults remain unchanged; an explicitly selected Label color role
has its declared theme-relative meaning in either palette.

This refinement changes no font, text size, baseline, layout, navigation or
business model. It does not replace GroupBox's layout/legend contract, add a
new section widget or alter tab-overflow policy.

**REQ-012-MICROCONTRAST-PROOF.** Extend the existing real renderer witnesses to
show the silver thumb and its contour, deeper wells and their directed edges,
discoverable unselected indicators, and caption/value hierarchy at the current
target scales. Preserve custom/Light assertions, stable geometry and actual
checked-glyph contrast. Test a role-marked Label across a same-mount Theme
replacement without artificial layout; a literal color still wins. Obtain
fresh native ordinary-control views and inspect the four requested refinements
on the actual default. Reuse unchanged sufficient proof, never old palette
pixels as evidence of these new values.

## Halcyon Dark — stock desktop presentation (2026-12-29)

**Status: Adopted / Binding for ordinary stock Dark.** JC's desktop design
governs the complete stock Dark interface. The following values supersede
conflicting graphite, mechanical, density, focus appearance and relief recipes
for that scope. Existing default selection, explicit Light/System policy,
authored styles, materials, dimensions, colors and content retain their
owners. Use the current Theme, appearance resolution, layout and paint paths.
Keep the effective-change, invalidation and publication law of §13 and
HAL-425D/E. No new theme switch, selection registry or global state.

### Measurement and structure

**INV-012-DESKTOP-METRICS.** Lengths are logical pixels at scale 1.0.
Use the normal scale once. Snap edges through the established geometry owners.
Keep one shared seam at contacts. Paired contours and offset focus stay inside
their legal clip and may be inset at contacts. No extension into a neighbor's
allocation, growth on interaction or competing hit map. Content, explicit
metrics and accessible minimums still have to fit. Densities below give
control height, data row height, text size, row gap and pane padding.

| DensityMode | Control | Row | Text | Gap | Padding |
| --- | ---: | ---: | ---: | ---: | ---: |
| Compact | 22 | 20 | 12 | 4 | 8 |
| Regular (default) | 26 | 24 | 13 | 6 | 12 |
| Comfortable | 30 | 28 | 14 | 8 | 16 |

Intermediate30 retains its separate established metric recipe. Apply these
Dark density choices in stock construction, toggle and density changes.
Keep the public neutral factories and Light recipes. During a density change
update a stock typography metric when equal to the old stock metric, keeping
divergent authored values. Respect text fit. The following sizes describe
Regular unless a role has its own fixed extent.

| Owner | Geometry |
| --- | --- |
| Workspace | Top bar 40, footer 24, pane header 30 with horizontal padding 12 and gap 8 |
| Panes | Dock edge to edge, radius 0, seam 1, body padding 12 and gap 6, section insets 10 vertical and 12 horizontal |
| Navigation | Tab strip 28 with tab padding 14, toolbar 36 with padding 8 and gap 6, group gap 8, divider 1 with margin 4 |
| Actions | Action bar 40 with padding 12, gap 8 and one top seam |
| Groups | Full band 24 with padding 8 and gap 7, or label and rule 18 with top margin 6 and line 1 |
| Frame | Single unfilled 1 outline, padding 12 top and 10 otherwise, legend at left 8 and top −8 |
| Forms | Padding 16, row minimum 26, pitch 32, label column 130 shared per pane, label gap 10 |
| Narrow forms | Stacked label 12/16 with gap 4. Two-column form grid gap 10 vertically and 12 horizontally |
| Readouts | Key/value row 22 with bottom line and unit slot 44. Validation message 12/16 below its field |
| Data | Table header 26, row 24, both padded 8 horizontally. List, tree and menu items 24, padding 10, gap 8 |
| Hierarchy | Tree inset 18 per level. Retain the existing TreeView tracing guidelines, ancestry, disclosure and selection behavior |

Use at most a band then a rule for ordinary grouping. Use a tab or pane for
deeper groups in stock compositions. Keep forms flush left. No generic nested
cards, gutters, floating cards or pane shadows. Only menus and dialogs cast
shadows. This places no depth restriction on an application's data or tree.

### Roles and feedback

**INV-012-DESKTOP-INK.** Hex values denote encoded sRGB. Use the existing
conversion once. Broad surfaces are flat.

| Role | Values in role order |
| --- | --- |
| Workspace, outer bars, pane header | #111213, #1c1d1f, #1f2022 |
| Panel, band, data well, field, dropdown, button, toolbar/action bar | #26282a, #303234, #17181a, #1b1c1e, #34363a, #3b3d40, #222325 |
| Table row, even row, editable, group | #212224, #242527, #1b1c1e, #2b2d2f |
| Seam, strong line, field border, button border | #3a3c3f, #4b4e51, #505357, #56595d |
| Row line, header right, readout line, section top and bottom | #2c2e30, #3d3f42, #303234, #3d3f42, #1d1e20 |
| Text primary, secondary, units and hints, disabled, section | #e3e5e7, #a6aaae, #7b7f83, #5c5f62, #c3c6c9 |
| Selection, leading inset 3, text highlight and foreground | #3c4247, #d5d8da, #3f6a80, #ffffff |
| Menu, edge, separator | #2e3033, #62666a, #45484b |
| Critical, text, tint, error edge and field | #c8372f, #f08078, #4a2422, #e0524a, #2a1c1c |
| Warning, text, tint, warning edge and field, on amber | #e0a526, #eab648, #45381c, #c9962a, #27221a, #1a1405 |
| Healthy, text, tint, tag and edge | #62b077, #7cc48f, #25382b, #222f26, #3f7a4f |
| Advisory, tag text, tag and edge | #7fb0c8, #9ccbe0, #22303a, #4d7387 |

**INV-012-DESKTOP-STATE.** Keep state facts independent. Reserve #86c1dc
for eligible focus and pending changes. Focus outline 2 with offset 1,
or field edge and one additional ring with field face #161718. Bound it
within the resident extent when required. Keep Capture distinguishable by
the existing owner mark or a separate fine inset, without a second focus
owner. Respect HAL-328 cue eligibility and pointer suppression, selector
projection and integrated cell ownership. Pending uses a leading 3 bar
and field inset 5. Caret 1 by 15 in primary ink at Regular. Selection,
checked, open and pressed remain legible without impersonating focus.
Never rely on color alone for meaning. Preserve availability, value,
hover, edit, keyboard, capture, routing, damage and accessibility behavior.

### Controls

**INV-012-DESKTOP-CONTROLS.** Radius 2 for controls, 1 for checks,
chips and tags. Joined neighbors share one edge (overlap 1) with only
outer corners rounded. Keep explicit alternative appearances.

* Button padding 12 and gap 6. Top inset white at 6%. Hover #474a4d
  with #6c7074 edge. Press #2a2c2e with a black inset at 50%, offset 1
  and depth 2. Disabled #2d2f31 with seam edge and disabled ink, no relief.
  Icon button square at the control height. Flat rests transparent with
  secondary ink. Toggled #4a5056 with #8a9096 edge.
* Primary #b9bec2 with #cfd3d6 edge and #121314 ink, hover #d3d7da,
  pressed #9a9fa3. Destructive #4a2624 with #b8483f edge and #f4a59f
  ink, hover #5e2c29 with #d65a50 edge. Confirm danger uses critical
  fill, error edge and white ink. Application intent is explicit.
* Field padding 7 and gap 6, hover edge #7a7e82, press #141516,
  disabled #242527 with #36383a edge. Read-only text value has only
  a dashed #45484b underline where a readout is appropriate. Text area
  padding 5 vertical and 7 horizontal, line 18. Numeric content aligns
  right, unit size 12 in a stable slot about 28. Spinner stepper 16
  with strong left rule, band fill and 7 by 4 arrows.
* Checkbox and radio indicator 14 with #7a7e82 edge, hover #c0c4c8,
  checked #bcc1c5 with #151617 mark and radio dot 8. Switch 30 by 16,
  square knob 10, inset 2 inside edge. On #bcc1c5 with #1b1c1e knob.
* Segments use padding 10, dividers #45484b, active #5b6268 with white
  semibold ink and a 2 bottom bar #d5d8da. Active tab uses panel fill
  with a 2 top bar #d5d8da.
* Slider track 4 in #151617 with 1 ring #45484b, extent #9a9fa3,
  rectangular thumb 8 by 16 in #d5d8da. Preserve established thumb
  center, mapping, hit target, interpolation and active endpoint order.
  Rotate axes for vertical movement. Progress 6. Range readout 10
  with normal zone #4a4e52 and marker 3 in #f0f2f3.
* Menu vertical inset 3, separator 1 with vertical margin 3, shadow
  black at 60% with vertical offset 6 and blur 16. Tooltips use a
  quiet outlined well. Preserve placement, dismissal and focus return.
* Edit cell #141516 with inset ring 2. Pending bar 3. Numeric columns
  align right. Limit violation pairs a critical or amber face with
  semibold ink and a triangle. Retain grid continuity and clipping.
* Tags and chips 18 high with padding 6. Alarm tags alone can use solid
  alarm fills. Offline edge dashed. Chip uses button fill. Status square
  8. Priority badge 16 with a number and square, octagon or advisory
  ring of width 1.5. Banner minimum 30 with padding 4 by 10 and gap 10,
  solid alarm or tinted with leading bar 3.

**INV-012-DESKTOP-TYPE.** The Dark target uses IBM Plex Sans with tabular
digits, body 13/18 weight 400, values and buttons 500, titles and primary
actions 600, alarm numerals 700. Units 12/16–17. Caps 11/14 weight 600,
tracking .06em, tag .04em. Readout 30/32 weight 500 at −.01em or 20/24.
Mono uses IBM Plex Mono 12. Top title 15 weight 600, column heading 12
weight 500 in secondary ink. Line icons use stroke 1.8, square caps and
miter joins. Respect authored fonts, platform fallback, script coverage,
HAL-092A and the actual available faces. Do not label fallback as Plex.

**REQ-012-DESKTOP-PROOF.** Qualify each changed family through real stock
construction, layout and paint, including applicable state transitions,
custom and Light controls, scale and clipping, and actual renderer and
native presentation. Retain working examples. A token test or hand-painted
facsimile alone cannot establish consumer coverage.

## Stock Dark control height and font fit (2026-12-29)

**Status: Adopted / Binding.** For the three measured Dark presets the
regular unoverridden vertical control padding is a reserve within the
declared height. Let content be the existing canonical control line height
including actual metric and baseline fit, or the larger actual content
requirement. Use the greater of the declared control height and content
as the natural height. The symmetric vertical content inset is half the
remaining nonnegative space. Respect parent constraints. Apply the same
calculation to intrinsic sizing, final layout, editor viewport, icon and
text alignment and control groups. Reuse this stock rule across the
affected controls. Preserve text fit and the canonical baseline exactly
once. Keep the existing additive padding path for explicit padding and
typography, Light, custom geometry and Intermediate30. No paint-time size
correction. Prove actual mounted heights of 22, 26 and 30 with fitting
stock content and separate real growth for oversize authored content.

## Action appearance and desktop chrome (2026-12-29)

**Status: Adopted / Binding.** The explicit action appearance below is
available on the ordinary Button. The stock Dark layout details apply
to the measured desktop densities in INV-012-DESKTOP-METRICS.

### Explicit ordinary Button tone

**INV-012-ACTION-OWNER.** Expose the public copyable, equatable, debuggable
enum `core::appearance::ButtonTone` with variants `Primary`, `Destructive`
and `Danger`, also via the existing ordinary Button and widget exports.
These mean prominent action, destructive action and emphatic destructive
confirmation respectively. They carry no authorization or command policy.
Ordinary Button exposes these methods.

~~~rust
pub fn with_tone(self, tone: ButtonTone) -> Self;
pub fn set_tone(&mut self, tone: ButtonTone) -> bool;
~~~

The builder and setter replace the one requested appearance on this
Button. The setter returns true exactly for a changed request. As with
toolbar chrome, the next ordinary Update publishes the result. The request
by itself never selects a frame or changes focus. All existing explicit
appearance requests replace one another, including this request. Preserve
the stored material preference. Use the existing explicit finite appearance
precedence while a tone is installed. Restore the ordinary current default
and material on `use_default_appearance`. No additional selector owner,
semantic state, input handler, alternate activation or modal-only button.

**INV-012-ACTION-STATE.** Use the current Theme, its existing Button contract
and publication. Stock Dark uses the Primary, Destructive and confirm danger
recipes in INV-012-DESKTOP-CONTROLS. A destructive press uses the darker
error field tone. On a solid danger face preserve white ink and use the
destructive hover edge and a lighter face for hover, a darker face with the
ordinary inset on press. Retain the common disabled treatment. Resolve
explicit tone on Light through Light's corresponding primary and error
roles with contrasting foreground. Leave unrequested appearances alone.
Primary uses the stock emphasized weight. Preserve explicit typography,
padding and content. Use effective metrics, including changed text metrics,
for invalidation. Retain disabled precedence, current focus eligibility,
capture, animations, re-entry and ordinary cancellation. Appearance changes
generate no command. Position, label, default flag and destructive metadata
never implicitly install a Button tone.

### Navigation, menus and groups

**INV-012-DESKTOP-CHROME.** Use HAL-012 desktop roles through stock owners.
A horizontal tab strip reserves control height plus 2, tab inset 14, panel
on active with a 2 leading top rule. Respect larger actual content and
retained close/action extents in either orientation. Orient the rule at
the exposed edge in a vertical strip. Keep the adjoining seam continuous.
Preserve scroll clearance, hit separation, dirty, hover, lifted and reorder
feedback. Section bands, title with rule and unfilled outlines use the
appropriate existing grouping role. Retain explicit panel fills, framing,
material, group captions and disclosure settings. Keep a single divider
at shared pane boundaries. Do not impose global application layout.

The menu's top and bottom padding are each 3. Include these in complete
placement, clamping, child alignment, clipping, hit and row projection.
A child aligns the first row with the invoking row where space permits.
Padding and separator space identify no command. Use the established
projection, focus, submenu tracking and dismissal owners. Preserve native
system menus. Use a single quiet outlined well for a tooltip.

**REQ-012-ACTION-PROOF.** Check public construction, retained replacement,
equal requests, explicit typography, fallback, material restoration,
disabled and focused appearance, primary and destructive states, actual
activation and cancellation. Check both stock palettes, real nested menus,
tabs, controls and adjacent surfaces at 1× and 2× and a constrained
viewport. Screens and application behavior must remain operable.

## Stock Dark data views (2026-12-29)

**Status: Adopted / Binding.** Apply the desktop roles to the existing
ordinary List, ListView, TreeView and PropertyEditor composites and the
corresponding stock tabular presentation. No new table implementation
or application extension point. This scope leaves unrelated drafts inactive.

**INV-012-DATA-PITCH.** Use the actual Theme list row metric for inherited
collapsed geometry. Compact, Regular and Comfortable select 20, 24 and 28.
Keep pre-layout defaults until a Theme has actually been resolved. Transfer
the effective value to the current geometry owner at the regular layout
boundary before deriving any dependent body, column, scroll, reveal, row,
editor, hit or paint position. Refresh on real change only. Preserve the
established Light and Intermediate30 behavior on entry and return.

Keep the raw row-height APIs, external substrate, explicit uniform and
variable height requests, provider values and expansion ownership. An
explicit uniform height stays explicit even if equal to the old default.
Never infer ownership from a numeric collision. Keep provenance with the
existing owner. A theme transition must not repeatedly replace the height
oracle, rebuild the data or topology, erase overrides, discard expansion
or make independent lookups in Paint. Retain windowed virtualization,
identity, column configuration, active edit, focus and capture. Realized
row projections, content and viewport use one resulting geometry.

**INV-012-DATA-PRESENTATION.** Use the actual list/tree role for an
unheaded navigation list, table role for columnar data, data well for
the tree and stock header role for visible titles. Resolve text padding
and metrics once for the participating header, row and editing paths.
Stock typed integer and floating captions align to the trailing inset in
both prepared and fallback presentation. Reuse the actual run and its
width. Keep authored alignment, custom painters and formatter semantics.
Do not parse strings to classify numbers. Empty, loading, error, explicit
status and read-only content remain distinct. Retain state indicators,
including affordances on selected rows, sorted columns and navigable cells.
Use the actual selection inset 3 without hiding an adjacent marker.

**INV-012-TREE-TRACING.** Keep the existing default-on TreeView tracing
guidelines, explicit visibility, continuation flags, ancestor topology,
dash pattern and disclosure relationship. Use the same 18 logical pixels
per level across all stock Dark indentation calculations, including actual
label origin, icon placement, auto widths, pinned and scrollable columns,
hit zones, disclosure slots, guide centers and clip. Preserve the existing
Light and custom policies. Guides remain perceivable over ordinary,
hovered and selected rows. Respect scroll phase, partial first/last rows,
collapse, expansion, column visibility and high DPI. Do not enable tree
guides on a consumer that previously disabled them. No decorative labels,
second tree or application-line substitute.

**REQ-012-DATA-PROOF.** Check three densities, Light round-trip, explicit
and external metrics, hidden headers, a hierarchy of at least three levels
with real continuation and last children, pinned and scrolling columns,
selection, a live editor, new data, expansion and retained no-change
operation. Verify the guide pixels and their clearance around disclosure
on actual Metal at 1× and 2× and a fractional scale. Include a real
TreeView capture and data grid from the ordinary working application.

## Halcyon Light — the shared desktop design (2026-12-29)

**Status: Adopted / Binding.** For the existing Light theme use the same
desktop design as Dark with the Light palette below. This includes Light
selected via System. Keep all existing selection, persistence, platform and
default behavior. No additional theme, public version identifier, density,
appearance flag or global selector.

**INV-012-DESKTOP-PARITY.** Extend the adopted stock desktop measurements,
type, controls, actions, groups, chrome, data, specialist, text and state
rules to ordinary Light. For stock Light this supersedes incompatible earlier
Light preservation clauses, palette defaults and relief recipes, including
the default light gradient, rounded track thumbs, historical application
of the default UI face and additive padding. Apply the same effective
stock inputs for the corresponding geometry and typography in both
palettes. Retain the distinct Intermediate30 geometry. All explicitly
configured styles, colors, weights, font requests, padding, materials,
behaviors and custom engines keep their established precedence. Keep
the existing stock desktop activation, popup and command semantics.
Preserve existing analytic and material rendering where explicitly chosen.
Do not promote other drafts or historical experiments.

The three shared presets have control / row / text / gap / padding of
22 / 20 / 12 / 4 / 8, 26 / 24 / 13 / 6 / 12 and 30 / 28 / 14 / 8 / 16.
HAL-012 INV-012-DESKTOP-METRICS is the measurement authority for both
palettes. The declared height reserves its regular padding when stock
content fits, with the same oversize and explicit-input exceptions.
Preserve layout, line fit, widths, tabular advances, tracking, hit testing,
scrolling geometry, ink containment, indicator dimensions and seams. Use
the same actual IBM Plex Sans and Mono bindings, size, weight, tracking
and fallback for the same stock role. Keep the original generic engine
and explicit application-family paths.

**INV-012-LIGHT-PALETTE.** The following values are encoded sRGB. Resolve
these roles through the existing Theme and appearance owners.

| Role | Values in role order |
| --- | --- |
| Top bar and footer, pane header, working panel | #c9c9c9, #d0d0d0, #e1e1e1 |
| Section and table headers, data wells and plots | #d2d2d2, #f4f4f4 |
| Fields and editable table cells, dropdown | #fcfcfc, #efefef |
| Button, hover, action bar | #ededed, #f7f7f7, #d8d8d8 |
| Table row, alternating row, menu | #f1f1f1, #eaeaea, #f5f5f5 |
| Seam, strong line, field border, button border | #b2b2b2, #a2a2a2, #999999, #929292 |
| Text primary, secondary, tertiary, disabled | #1d1d1d, #424242, #555555, #969696 |
| Primary button, checked control, active segment | #383b3d, #3d4245, #484e52 |
| Focus and pending, selection, 3-pixel leading selection bar | #126b8f, #c5cdd1, #303538 |
| Critical, critical ink and tint | #bf3029, #a9231d, #f4d9d5 |
| Warning, warning ink and tint | #e8b43e, #7a5100, #f5e7bf |
| Healthy, healthy tint, advisory | #28733d, #dcecde, #276b88 |

Use white on the primary button, active segment, checked mark and solid
critical. Use dark ink on warning fill. Reserve the focus accent for
eligible focus and pending edits. Use a pale blue selection tint behind
selected text with dark foreground. Retain a visible separate
Capture cue. Use the dark neutral selection marker at the active tab
and segment edge. Keep line and fill contrast on the light slider
thumb. Give editable surfaces the lightest neutral role. At rest use the
working panel for the toolbar and the outer-bar neutral behind panes.
Derive unlisted variants locally from the appropriate Light roles. Pressed
neutral controls darken, disabled ones recede, and hover retains a clear
outline. A destructive action uses critical ink on its tint with an
explicit edge. Reserve solid critical for the explicit confirmation
action or alarm. Do not copy Dark ink or introduce ambient card shadows.
Use independent marks and words for state, including in the tree and grid.

**INV-012-LIGHT-PUBLICATION.** Use the same effective-change owner on
Light ↔ Dark and on density, author style and System changes. A swap
with equal complete metric inputs preserves the retained layout and text
geometry. Update all affected ink on the ordinary frame. Preserve the
mounted identity, drafts, validation, caret, selection, focus and Capture,
scroll and reveal, active endpoint, column widths and expansion. Keep
the row inset, 18 indentation, hierarchy guides and all real cell editor
geometry in both palettes. A real metric change, including an explicit
face or density change, still invalidates the appropriate measurements.
A palette change must not write, commit, cancel or remount an editor.

**REQ-012-LIGHT-PROOF.** Verify every named role and all three stock
densities via construction, mutation, and round-trip palette changes.
Check Intermediate30, explicit Light and Dark inputs, stock and custom
face resolution, and application-authored treatments. Observe mounted
controls and forms, headers, tabs, menus, dialogs, TreeView guides and
a numeric editor, ListView and PropertyEditor cells, charts and state
readouts. Verify ink, effective metrics, clipping, editor continuity,
round trips and hit behavior with actual retained applications and real
renderer output. Qualify native and browser presentation.

**INV-012-EDITOR-ALIGNMENT.** Resolve the single-line editor mark axis
from the actual control baseline and its font metrics under HAL-092 §8A.
Center the selection band and the caret on that same axis. Shortening a
mark must move its top by half the removed height. At Regular retain the
1 by 15 caret. Keep a continuous highlight across runs and enough height
for the selected glyphs. Apply the same physical alignment in both
palettes. Selection must never move the text or alter range endpoints.

The stock single-line glyph baseline includes its platform optical
correction. This correction belongs to glyph origins only. Remove that
stock correction from the mark axis before snapping, preserving any
additional authored baseline displacement. At stock settings the mark
axis therefore coincides with the single-line control center.

## Specialist surfaces, notification and information roles (2026-12-29)

**Status: Adopted / Binding for both stock palettes.**

**INV-012-ONE-DESIGN.** Light and Dark select ink alone. The stock
appearance, including controls, indicators, symbols and instruments,
uses one shared construction, layout, typography, geometry and paint
structure. Preserve the same states, hit zones, stroke geometry, clipping
and measured text. No branch by palette identity may select another
stock shape, control configuration, material layout or interaction.
A user-authored change of effective inputs keeps its own authority.

**INV-012-INSTRUMENTS.** Resolve specialist surfaces through the same
desktop Theme. Use the data well for plots, timelines and logs, the
table and seam roles for their rows and guides, the panel and header
roles for the surrounding work area and the text hierarchy for ticks,
secondary labels and units. Resolve unconfigured gauge tracks, quiet
grid lines, markers and fills through the appropriate neutral track,
separator, marker and progress roles. Keep value positions and data
scales unchanged. A supplied plot scheme, series and point override,
threshold, zone, author formatting or explicit track style still wins.
Data encoding may identify distinct series with their established
colors. Do not recolor a document, image, model, series, node port,
ANSI span or external render target as if it were window chrome.
Preserve existing rulers, readback, precision, selection and hit
geometry, high-frequency updates, virtualization and scroll ownership.

**INV-012-SIGNALS.** Use the desktop text and status roles on unconfigured
events, diagnostics and notifications. Preserve the actual level supplied
by their owner. Keep its non-color cues, including shape, indicator size,
label, level or explicit glyph. Pair important state with an understandable
cue. No inferred validation, priority, threshold, telemetry, action or
acknowledgment behavior. Use a restrained flat panel and seam for transient
notices with a leading 3 status mark where applicable. Keep actual
notification placement, timing, clipping, dismissal and input policy.
Do not add an independent clock, semantic command, effect or shadow.
Keep separate muted units and secondary text distinct from disabled ink.

**REQ-012-INSTRUMENTS.** Qualify the current stock widget inventory,
including passive output, readouts, data tools and application chrome.
For each family record its actual existing owner, whether it paints
anything, stock defaults, applied or inherited change, explicit exceptions
and relevant evidence. A public widget with a stale hardcoded stock
appearance needs correction. Preserve unrelated public configurations.
Exercise real retained values and explicit styles, both palettes, scaling,
clipping and native application use. The audit is an evidence record,
not a new registry or a replacement for visible corrections.

## Compact range indicator — binding scoped adoption, 2026-12-30

The existing linear gauge family admits a reusable noninteractive RangeIndicator and one shared presentation for cells. Keep all existing gauges and their contracts. Provide typed, independently configurable finite increasing domain, optional interval, optional actual value and marker ink. Refuse invalid domains and reversed or nonfinite intervals before replacement. The highlighted zone is the intersection of the interval and the domain. No visible intersection means no zone. Missing readings have no marker. Keep an actual reading unchanged when clamping its marker to the track. Use the active theme and support a separate explicit marker tone. Do not deduce authority, alarm state, units or commands from a position. The application supplies corresponding readable information.

Use the actual allocation and a single transform for track, interval and marker. Stock track height is ten logical pixels and marker width three. Adapt to smaller allocations, handle nonzero origins and respect the enclosing clip. A real retained widget and the shared cell presenter must coincide for equal inputs. No hit, focus, animation demand or product-specific assumptions. Cover missing, out-of-range and boundary readings, disjoint and partial intervals, validation, narrow space and both palettes.

## Prepared cell captions and marks — binding additive scope, 2026-12-30

An application may use a stock immutable cell caption with optional leading content in an existing ListView CellPainter. Offer the display through the ordinary public cell presentation family beside ValuePresentation. A supplied caption is literal, with primary or secondary ink. The optional leading content is either one typed status marker, one typed priority badge, or a narrow pending indicator using the existing focus material. Use the same priority shape, numeral and status presentation as HAL-350 §13. No duplicate geometry catalog, hand-drawn substitute, application-created icon ID or transient widget for a cell. Absence reserves no gutter. The indicator supplements readable information. Clip to the actual allocated cell, respect its padding, protect nonoverlapping text and marks and preserve baseline and row-state contrast in both palettes. No new hit region.

The application prepares display facts separately from the authoritative typed values. The cell painter may use prepared facts only for the same currently admitted Ready value, full row and column identity and current observation. Do not display stale content across refusal, redaction, policy, content, order or identity changes. All other states use ordinary non-ready handling with no prepared text, direction, status, pending, line or range exposure. The presenter has no provider callback, model reference, widget, geometry cache keyed by ordinal, selection authority, routing or side effects. Keep ordinary columns and callbacks compatible. This scope adds no new variant to an existing public closed enum. Use the actual ValuePresentation for a numeric direction or semantic face. Only the table owns seams, base row geometry and subject cues.

Test with unrelated public table data, clipped and sparse/absent marks, both palettes, explicit status, three priorities, pending, actual caption ink and non-ready transitions. Demonstrate use from multiple independently mounted tables and preserve existing ordinary text behavior.

## Stock control previews

**Status** Adopted, additive public presentation contract, 2026-12-31.

**INV-012-PREVIEW.** A control preview is read-only content for a style editor, component catalogue or explanatory view. Its author declares the ordinary visual component, content, value and illustration state. A preview is an ordinary retained, noninteractive widget. It has no underlying live input target. It displays the same resolved visual elements as the corresponding ordinary control. A live control never accepts a synthetic interaction state. This contract does not admit presentation overrides on an interactive widget.

**INV-012-PREVIEW-OWNERS.** Express the independent components through typed public declarations and a common display-only presentation. Keep each visual component with its established owner. Use one layout calculation, one state-to-material resolution and one content and decoration painter per component, consumed by live and read-only callers. Factor the existing owners in place. The live caller supplies real owner facts and measured values. The preview supplies illustrative data to the same pure visual operations. Share glyph and icon layout, role typography, clipping, selector compartments, units, check and switch marks, thumb geometry, focus perimeters, current and active tab and segment edges. A focused editor example may specify an explicit display selection range, resolved by the actual text layout and highlight operations. It never creates an editor transaction or blink demand. Do not copy an image of a control or implement a second painter. A new component or change to a component updates both callers.

**INV-012-PREVIEW-CONTENT.** Support authored rest, hover, keyboard focus, pressed and disabled illustrations. Active part identity and committed value are separate data. Supply a valid local part where relevant. Unknown parts and invalid values are rejected before replacing valid data. Content, action tone, enabled/disabled treatment, registered icon, label, unit, value, options, current, position, disclosure and selection are typed attributes of the applicable component. No interaction handle, executable callback, borrowed live widget state, mounted controller or resolver is required. No catalogue-row identifier, sample text, fixed group of icons or specific pair of switches belongs to a framework API. Groups are ordinary application composition. The state selection describes the aspect under study. It does not impose a new visual effect where the real component has none.

**INV-012-PREVIEW-THEME.** Inherit the active stock theme and scale. Allow a local density for a comparative preview, with the same palette and measurement basis for layout and paint. Density and value changes use ordinary retained invalidation. Do not reconstruct a theme in Paint. Bind the usual resources once, measure at the actual offer and retain no old geometry on reflow. Preserve custom appearances, animations, data, semantics, capture and pointer mapping of live controls. Use the same layout for Light and Dark. Do not run idle work for unchanged content.

**REQ-012-PREVIEW.** Prove the public composition outside a catalogue. Compare actual live and preview output under equivalent input facts for every migrated visual family, across both palettes and all supported illustration states. Compare actual resolved sizes and emitted faces, glyphs and geometry, allowing only correct owner identity and transient time differences. Include nondefault values, nonzero origins, constrained widths and multiple densities. Verify that every illustrative part is absent from hit, keyboard, capture, overlay, command and editing paths. A public label claiming a component must accompany the actual component or its shared visual presentation.

**INV-012-EDITOR-BASE.** An application displaying a color key may query Theme::text_field_base_color for the resolved ordinary idle editor base. Return the existing neutral input recipe's base fill through its established owner. This is a read-only report of the stock material, not a sampled pixel, gradient, appearance override or active state query. Preserve custom theme inputs and the existing absence of a fill where applicable.

## Detached menu edges and trigger visibility (2026-12-31)

**Binding correction.** Stock desktop ChoiceList and MenuList panels and the corresponding stock desktop ComboBox and DropdownMenu root panels use the same menu edge role and one logical pixel outline at the settled panel bounds. This outline does not alter measurement, row allocations, separators, clipping, hit geometry or the inner disclosure divider. Preserve explicit appearances and unrelated hosts.

In the admitted viewport, the detached desktop root shadow on either side ends at the facing edge of its own trigger. It must not tint the trigger, its caption, disclosure, focus or Capture edges. Intersect the shadow's paint clip with the root's side of that boundary in the actual coordinate space. Keep the existing no-fit overlap policy. Do not mask actual menu content, translate the overlay or change popup hits, nested levels, point anchors or literal caller shadows. Persistent inline panels do not cast a popup shadow. Verify visible ink and panel edges under the real overlay, including a non-unit scale and both desktop palettes.

## Semantic bands and feedback text — binding desktop addition, 2026-12-31

Use the existing Flex row as the body of an in-flow message band. Admit a typed stock treatment for an informational notice, a warning, a critical warning and an explicit solid critical alarm. This declaration is separate from application meaning, priority, authorization, command, focus and lifetime. It is not a toast, overlay, notification log, timer or selection. The body contains ordinary caller-mounted controls and text in their normal tree order. There is no default action and no band hit, focus, command, proxy or bubbling policy. A real Button inside the row retains its own behavior. Use existing Flex layout, actual content metrics and tree clipping. A role-only change invalidates local paint, an identical assignment is inert. Default construction and unrelated Flex geometry, selection, background and behavior are unchanged. A supplied literal background remains controlling.

Use the same geometry in Light and Dark. Apply the desktop band metrics with room for an actual control. Resolve the stock tint and the three logical pixel leading edge for a notice or tinted alarm, and a solid fill with contrasting text for the explicit solid alarm. Use the existing desktop palette tables for warning and critical ink, tint and solid tone. Use neutral material and a subtle edge for a notice. Respect explicit semantic color customization and existing material and contrast resolution. Keep content within real clips and preserve the foreground and border of nested controls. Do not cover child text or cues. Use the established PriorityBadge where priority is supplied, independently of the background. Include readable information in addition to the color.

Expose typed theme-relative foreground resolution to the ordinary application Label for feedback and these bands. Resolve against the live Theme. Reuse existing error, warning, success, focus and secondary material owners. Pending input uses the focus material, without inventing a focus fact. An explicit literal Label color still wins. Preserve the existing LabelColorRole variants and old defaults. Keep geometry, selected foreground, selection and copy semantics stable.

Verify all materials with real child controls, both themes, semantic customization, narrow allocations, stable identity, keyboard and pointer activation, unchanged echoes, a palette change and no default behavior change.

## Intrinsic form caption columns (2026-12-31)

**Status.** Binding refinement to the stock forms geometry in the aligned composition profile. In both palettes the aligned form uses one stable measured caption width per related group, with 10 logical pixels from that maximum to the common body start in Regular. The nominal 130 is a reference for authored fixed-width forms. It is not a minimum or a percentage for measured groups. Allocate extra width to the content. The caption starts at the column start, keeping its natural geometry. Paired groups may use the same explicit captions to obtain equal measures, independent of which sections are currently expanded. Keep the existing spacing, accessible minima, input order, palette parity and other explicit authoring. Unrelated standalone rows and the stacked recipe do not join a group implicitly.

## Retained inline hints and ordinary tooltip geometry (2026-12-31)

**Status.** Binding additive use of the existing desktop tooltip material. A passive InlineHint is an ordinary in-flow display. A TooltipSurface remains overlay-only with the existing visibility and lifetime policy. Passive information acquires no action. No change to TooltipPayload, TooltipTrigger, TooltipHost, manager, dwell, dismissal, registration, hit policy or explicit anchor semantics. The status of HAL-226 and HAL-226A remains unchanged.

**INV-012-HINT-DISPLAY.** Admit an ordinary reusable InlineHint in the existing tooltip-surface module. Support one supplied plain-text caption or the bare stock hint surface for use as a background under ordinary descriptive content. The explicit empty surface is not an implicit caption or a hidden popup. Compose additional information from real mounted labels, rules and readings under HAL-408 §33. Their meaning remains with the caller. A standalone hint owns neither an interactive child nor a private widget tree. It does not publish a trigger, subscribe, poll, set capture, intercept input or paint an overlay. A semantic tooltip remains the ordinary manager's responsibility.

**INV-012-HINT-PAINT.** Factor and use the same presentation operations for the actual desktop tooltip and its in-flow display. Preserve the stock outlined well and existing custom theme, shadow and caption rules. Admit the ordinary layer range for in-flow content and the original overlay range for a tooltip. Use strict order in each. The ordinary text's actual natural size is its shaped width and line height with existing tooltip padding, eight on each side and four above and below. Retain the registered stock font and the HAL-092A §13 signed baseline computation. Use the same shaped font, advance and logical line height for anchor size and final drawing. Keep existing anchoring, placement policy and current-trigger revalidation. Retain the snapped actual surface rectangle and the fallback absolute text-background origin. For an empty surface there is no fabricated text primitive. Give it the actual allocated area, using a zero natural request. In-flow content respects finite, unbounded and tiny constraints and existing inherited clips. The caption and its face are equal to ordinary popup output at matching natural allocation, placement and scale, apart from layer and owner. No stock-only shortcut, inferred placement change or independent palette.

**REQ-012-HINT.** Compare actual managed, explicit and in-flow presentations in both stock themes and custom material, with a registered font where default and bound advances differ, nonzero origins, fractional scale, theme offsets and clipped allocation. Prove matching placement under real edge constraints. Exercise a separately authored informational layout and an ordinary live trigger. Preserve clean-frame behavior, dismissal, content changes at constant target and all previous tooltip and focus proofs.

## Explicit decorative relief (2026-12-31)

**Binding addition.** Stock desktop panes and default Panels stay flat. An authored free-standing material sample may explicitly demonstrate a raised surface, including a rejected nesting pattern. `Panel::with_drop_shadow(bool)` returns Self and enables or disables its existing drop-shadow decoration at construction. The last setting wins. Default off for both constructors. Use the existing Panel shadow recipe and matching resolved corners in either palette. Respect shared contact cuts and clipping. The choice cannot change layout, hits, focus, child allocation, default materials or other Panels. This narrow exception to the stock shadow rule introduces no automatic elevation by title, nesting, selection or palette.

## Flat stock Breadcrumbs in both palettes (2026-12-31)

**Binding, scoped to HAL-220.** This replaces the earlier stock current-crumb capsule, Medium weight, ancestor ink and separator padding in both themes. Use plain secondary ancestors, a true Semibold primary current label and a muted › separator. Use the same geometry for Light and Dark. Keep disabled ink distinct. No stock current gradient, border, raised fill or radius. Existing explicit custom styling and typeface choices keep precedence. Use actual shaped text, the density's control height, 4/6/8 logical horizontal inset at Compact/Regular/Comfortable and two units around each separator. Keep the text baseline and neighbor positions stable across transient states. Hover distinguishes an eligible target without changing its size. Use actual eligible focus ink at full strength with a two-unit ring and one-unit clearance inside the allocation. A passive current label never acquires an action or cue. Hidden-level overflow shares this treatment and the existing menu surface. Theme changes neither navigate nor change identity.
