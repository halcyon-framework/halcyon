# SPEC-HAL-380: Nonblocking PBR Geometry Certification and Admission

**Author / product owner:** JC
**Status:** Adopted / Active / Binding [narrow S1 technical contract, 2026-11-05]
**Original S1 technical decision / independent implementation reviewer:** PRIMARY Daedalus under JC's standing delegated technical authority
**Implementation:** The original four-stage HAL source handoff is implemented at local revision `443872015d43b7350b51410460e805da0d65b763`. The production cost supplement below has separately required implementation and source tests; neither status admits Fabiana integration or native latency.
**Executor:** sole Halcyon Actual
**Owner layer:** Existing Context3D qualified PBR source admission; CPU-only producer proof; current resource registry, not a new engine service
**Parent law:** Halcyon Constitution HAL002/HAL002A; HAL355, HAL357, HAL370, R024, R025, R028 and HAL373 only for the existing CPU custody/wake pattern. No parent amendment, R-series normal math or material/profile acceptance is changed.

**Narrow S1 supplement, 2026-11-05:** The adopted production CPU cost and receipt supplement adds only the public accounting contract in §2.1/§3. The original four-stage handoff retains its adopted scope.

## Pre-Flight

- Objective: remove the measured synchronous source-certification portion of Fabiana native Inspector's final UI selection cost, while preserving the complete original R024 geometry/certification/successor and Context registration law through the SAME HAL independent mathematical verifier.
- Standing objective: the native user can choose a real HAC/3D asset without a long UI callback, while original full PBR and complete current/compatible previous source remain truthful and live. Separate HAL372 Object Reveal is a finished source/render S2; Fabiana consumer integration is independently underway.
- Role and delegation: JC retains product and constitutional veto, PRIMARY selects this precise technical owner contract, HAL Actual alone implements current source with exact existing owner reuse, no executor architectural substitutions.
- Continuation: immediately authorize one narrowly complete S2 HAL source/CPU custody implementation task and independently verify before claiming user-visible performance. Fabiana's existing worker consumer is a later distinct task; do not edit Fabiana from HAL.
- Mandatory authority: current common Work Doctrine, full consumer AGENTS/PRE-FLIGHT/ENGINEERING/PROJECT-ENTRY, complete HAL002/002A, HAL309, HAL355/357/370, adopted R024 source/certificate clauses, HAL373's already proven producer/CPU/UI separation and actual source implementations.
- Governing decision: this S1 extends only HAL Context's geometry CPU verification/admission path, leaving the existing synchronous API byte/semantic compatible. Parent normal and material profile and source certificate requirements remain mandatory.
- Current source and measured reality: real Fabiana native original-source selection at Context3D::admit_pbr_geometry gave one-run N1/N4 source-certification and total UI latency samples. These attributable observations do not establish a universal bound. Exact timings and source-asset identities are withheld. Current material_api.rs:416-515 converts original and render CPU inputs; geometry.rs:1442-1518 try_new_certified allocates/validates all actual source and check_certified_input; pbr.rs:767-850 register_pbr_geometry invokes geometry.rs:1531-1544 validate_certified_registration, repeating the full expensive mathematical check before Context resource registration.
- Scope and existing owners: src/three_d/{material_api.rs,geometry.rs,pbr.rs,context.rs,mod.rs} and real nearest internal source/test owners only. No change to HDR shaders, R025/R028 GPU math, unrelated HAL372 effects, current R024/R028/HAL370/proposal foreign document edits, Fabiana source, original assets or artifact formats.
- Reuse decision: reuse exact existing g::PbrGeometrySource3D::try_new_certified/check_certified_input/validate_certified_successor, typed PbrGeometryDescriptor3D and Context3D register_controlled_source machinery. HAL373 normal_cpu and HAL372 object_reveal demonstrate CPU-only sealed and caller-worker patterns, but DO NOT give their specialized normal/reveal jobs ownership of geometry.
- Named invariants: INV-380-SINGLE-VERIFIER, INV-380-EXACT-SOURCE, INV-380-CPU-ONLY, INV-380-ONE-USE, INV-380-LIVE-CONTEXT, INV-380-FINITE-ESCROW, INV-380-SUCCESSOR, INV-380-OLD-API, INV-380-UI-BOUNDED, INV-380-LAST-GOOD.
- Forbidden: fake source certificate, producer Boolean or hash-as-verifier, math bypass or weakened normal cone/C frame/tangent/UV/Jacobian tests, material alpha repair, invented owner, Context/Device/Queue/GPU lease on CPU worker, moving registry mutation off UI, scanning original vertices or certificate elements on UI, an extra thread/scheduler/clock, sleep/polling, ENV feature gate, unbounded source retention, an arbitrary cache that replaces provenance.
- External boundaries: Fabiana supplies immutable actual CPU input and existing one CPU worker. HAL independently verifies source and admits its Context resource; no consumer authority becomes HAL semantic state. Existing HAL355 complete fronts stay source-qualified.
- Test ownership: existing src/tests/three_d_context.rs, three_d_geometry.rs, three_d_snapshot.rs and nearest R024 normal/source tests; native Fabiana original Inspector is a separate consumer proof. No standalone root test invented.
- Exact verification: Grip verify package halcyon test hal380_ timeout 240, verify package halcyon test hal373_ timeout 240, verify package halcyon test hal372_ timeout 240, verify package halcyon build timeout 240; fresh tests must prove real source math, Context owner and compiler. HAL Actual reports actual outcomes; no preset PASS.
- Completion: a buildable public CPU-only source preparation/checked successor handoff and short Context final registration with complete old source API retained; source-level tests and proven no UI long loops. Physical Inspector latency cannot be claimed resolved before Fabiana consumer integration and a native timing comparison.
- SemVer: additive public API classified under current Halcyon version/compatibility policy; no guessed version edit or new dependency.
- Destructive/external effects: NONE; preserve all unrelated current files/dirty source, no external services or installs.
- Out of scope: HAL372, 3D outline/HUD/text effects, geometry source redesign, importer, manufacturer semantics, general asynchronous Context registry, replacement of HAL373, dynamic asset remeshing.

## 1. Exact owner problem and decision

The current public Context3D::admit_pbr_geometry, in material_api.rs:416-515, calls conversion into PbrCertifiedInput3D and PbrVertex52, then g::PbrGeometrySource3D::try_new_certified. geometry.rs:1512 checks the ENTIRE real source and certificate and binds immutable certified frames. The next public registration internal pbr.rs:772 calls validate_certified_registration, which rechecks the SAME immutable input at geometry.rs:1533. It is illegal to remove the only mathematical check or to call registration with a fabricated pass Boolean.

**Selected architecture:** first run the EXISTING full HAL geometry converter/checker on the consumer's already-existing CPU worker, with immutable CPU input and source-qualified opaque result; then consume that HAL-sealed result through exact current Context predecessor admission in a short UI phase. ALL long original math, conversion and potential original/successor whole-data comparison occur on CPU, not the UI. HAL adds no worker or scheduler. The original synchronous operation continues to invoke all of its original validations.

## 2. Selected public and internal CPU contract [CLOSED S1]

1. Public PbrGeometryCpuPrepared3D::prepare(input:PbrGeometryDescriptor3D,maximum_cpu_bytes:usize,cancel:Arc<AtomicBool>)->Result<PbrGeometryCpuPrepared3D,PbrSourceError3D>. This runs on the caller's existing CPU worker. It MUST execute the exact original public conversion, original/render/indices/identity and normal+certificate math through shared existing HAL kernel. Cancellation checkpoints may only stop between bounded original work items without changing noncancelled results. The returned opaque non-forgeable sealed CPU value owns exact immutable normalized original/render source, checked frames/metadata/work and original source provenance. Its rust-visible private source is CPU-only and must be Send+Sync. The producer maximum is an upper cost bound, not an authority credential; HAL calculates full captured and peak transient allocation size independently with checked arithmetic before memory allocation and returns typed capacity errors. No Context, Device, Queue, original GPU source lease or Semantic Scene enters this preparation.
2. Public Context3D::begin_pbr_geometry_cpu_admission(&self, prepared:PbrGeometryCpuPrepared3D,previous:Option<&PbrGeometry3D>)->Result<(PbrGeometryCpuSuccessorJob3D,PbrGeometryCpuPending3D),PbrSourceError3D>. This runs on UI. It checks current Context/Device, exact prepared issuer authenticity, actual resource hard/device/policy limits, nonzero and finite lengths and escrow before capturing immutable previous CPU referents. Capture old PbrGeometrySource3D by O(1) cloning its immutable Arc arrays + packed certificate Arc, NEVER its PbrGeometryData3D GPU cache or ControlledResourceLease in the Send job. The UI !Send Pending alone keeps actual Context, verified predecessor handle/generation and required controlled retention/CPU escrow until worker proves exact successor. Begin performs O(1) scalar/Arc-key checks, no loop over vertices/indices/certificate data.
3. Public PbrGeometryCpuSuccessorJob3D::verify(self,cancel:Arc<AtomicBool>)->Result<PbrGeometryCpuResult3D,PbrSourceError3D>. This CPU-only Send job compares eligible original predecessor and new immutable HAL-sealed source using the SINGLE existing g::PbrGeometrySource3D::validate_certified_successor kernel, including same logical asset, original revision, changed original bytes/vertices/indices/tangents/certificate records and exact borrowed source origin. When previous None, no prior comparison is invented; a legitimate independent CPU result still seals that absence. Result is one-use non-Clone, bound to one private Context issuer and exact pending ticket/predecessor generation and the current immutable original source; no Context/GPU mutable storage crosses into CPU job.
4. Public Context3D::finish_pbr_geometry_cpu_admission(&self,pending:PbrGeometryCpuPending3D,result:PbrGeometryCpuResult3D,previous:Option<&PbrGeometry3D>)->PbrSourceResult3D<PbrGeometry3D>. This runs on UI only. It checks Context/Device live, exact ticket/source/source revision/previous kind slot/generation & still-live association and any policy limits that may change, then performs current controlled PbrGeometry registration. It MUST NOT invoke full try_new_certified, validate_certified_registration/check_certified_input, validate_certified_successor or iterate variable-sized CPU vertex/index/certificate contents. A typed private HAL-only fully verified geometry value enables the internal registrar after these full mathematical proofs; ordinary public unsealed input cannot enter that bypass. The original current Context registry, source generation, quota/slot behavior, retire/last-good and GPU lease remain authoritative.
5. The original Context3D::admit_pbr_geometry(PbrGeometryDescriptor3D,Option<&PbrGeometry3D>) and all current callers retain exact signatures/behavior and identical valid/refused source semantics. Internally share the same conversion/checker and controlled registrar owner, without a second divergent verification kernel. A shorthand pass flag, digest comparison, or producer saying "verified" is not HAL proof.
6. Exact source identity is original PbrOriginalIdentity3D including source/node/mesh/primitive/revision and current Context predecessor controlled key/generation; certification cannot be rebound to a different original or a stale predecessor merely because visual positions match. No rounded float-based key; compare actual existing scalar bits/identity where original source contract requires them.

### 2.1 Production scalar cost preflight and success receipt [ADOPTED S1 supplement]

Expose immutable `PbrGeometryCpuCost3D` through the existing public `three_d` module, with private fields and `usize` accessors `input_cpu_bytes()`, `additional_peak_cpu_bytes()` and `additional_retained_cpu_bytes()`. Add `PbrGeometryCpuPrepared3D::cost_for_input(&PbrGeometryDescriptor3D) -> PbrSourceResult3D<PbrGeometryCpuCost3D>` and `PbrGeometryCpuPrepared3D::cpu_cost(&self) -> PbrGeometryCpuCost3D`. The former is pure CPU accounting before moving the descriptor into preparation; the latter returns the successful sealed value's corresponding receipt. No external constructor or cost receipt grants geometry certification, Context authority, or permission to skip a check.

One HAL-owned checked formula, `geometry_cpu.rs::preparation_cost`, factors the original `preparation_peak` calculation and its exact allocation-identity deduplication to compute both receipts. `input_cpu_bytes` counts unique immutable public-input Arc allocations, including headers, once within this descriptor. `additional_peak_cpu_bytes` bounds concurrent HAL-created conversion Vec/Arc copies, source/certificate/checker buffers and fixed lifecycle overhead relative to that input. `additional_retained_cpu_bytes` bounds newly created private original-vertex, certificate, render-source and checked-frame allocations and their fixed overhead after successful preparation; moved/shared input Arcs are excluded from both additional terms. Conservative fixed lifecycle overhead remains explicit; it is not another charge for original source arrays. Check all size arithmetic and `additional_retained_cpu_bytes <= additional_peak_cpu_bytes` before allocation. Preflight and success receipts must be equal for the same immutable descriptor, including its actual within-input aliases.

`prepare(input, maximum_cpu_bytes, cancel)` keeps its signature and independently enforces the complete producer peak, `input_cpu_bytes + additional_peak_cpu_bytes`, before conversion. Actual new receipt storage belongs in the existing fixed-overhead calculation. The cost API performs no source proof, invokes no Context, and traverses no vertex/index/certificate elements; it inspects the existing fixed set of Arc identities, lengths and layouts. Existing synchronous source/refusal semantics and all four admission signatures remain unchanged.

## 3. Bounded CPU residency, cancellation and failure [CLOSED S1]

- Producer's original descriptor CPU allocations retain their source/caller quota; HAL independently accounts immutable resulting normalized source, captured original source/certificate metadata, transient conversion/checker scratch, per-packet bindings and actual additional Arc control memory. Before cloning issuer/predecessor CPU referents on UI, reserve a real current Context charge that outlives any worker references, using established Context-owned dynamic/CPU reservation and last-worker-release escrow. Never transfer a Context, Device, Queue, lease-bearing data object or registry reference to worker.
- The UI Pending is !Send, owns actual quota reservation and predecessor lease/revocation; the CPU Job and Result are Send+Sync with only immutable Arc data, private inert issuer identity and checked scalars. Worker cancellation/drop/terminal return must release actual last strong immutable allocation before escrow claims memory is free; UI cancellation is nonblocking without join/recv. A stale job Result remains a refusal and cannot reattach to new context/source/slot.
- The original source remains eligible and the old complete source/front remains available when the optional prepared admission fails. For a new selected source, no half geometry handle or partially valid model/Scene can be installed; all existing transactional admission and rollback remain. Device loss, mismatched Context, source revocation, changed same-id bytes, capacity and altered previous generations each produce real typed refusal at the current legal owner.
- Current source math remains exactly HAL's R024/R028 normal and frame certificate law; the CPU move is a scheduling/admission operation, not source qualification weakening. No extra normal proof or worker-global source registry; HAL373 normal chain is independent.
- For the selected later Fabiana consumer, let `B` be already charged request-owned source/descriptor/other live baseline bytes, `R` the checked sum of earlier successful HAL prepared additional-retained receipts, and `M` the existing request maximum. Before each preparation, checked `B + R + cost.additional_peak_cpu_bytes() <= M` must hold. Call HAL preparation with `M`, compare its `cpu_cost()` to preflight, then checked-add only `additional_retained_cpu_bytes()` to `R`. Failure/cancellation is not a successful retained debit. After all geometry, the unchanged normal protocol receives checked `M - B - R`. The caller's baseline deduplicates shared source allocations across primitives; HAL's additional terms never charge those allocations again. Counts alone, identical per-primitive remaining quotas, arbitrary quota splits, private-size reimplementation or Debug parsing are not aggregate proofs.
- These scalar receipts do not reserve Context capacity. Begin/finish retain their independent live Context charges and predecessor escrow. Caller-owned input references remain charged by the caller while physically retained. No receipt changes source order, normal work/digest law, total quota, thread ownership or last-good eligibility.

## 4. Conformance and acceptance [CLOSED S1]

- Differential old synchronous versus new CPU-prepared path on REAL original supported geometry, mapped + absent normal, source tangent provenance, sharp/smooth/C modes, original/render seam expansion, U16/U32/unindexed and changed matching source successor: exact certified frame/source bytes, successor acceptance/rejection and resource identities, no weaker certificate outcome, including known RED invalid originals.
- A challenging original chair-like high triangle count demonstrates O(1) UI begin/finish with zero source vertex/triangle/certificate iteration; actual full original verification on worker. Explicit worker-thread identity, no Send Context/Device/GPU/lease, pending !Send compile guard, one-use result, reliable cancellation before/during/after with escrow expiry only after final worker Arc relinquished.
- Current Context resource/device caps, last-good, old/new concurrent source and correct geometry/snapshot/normal+PBR rendering remain complete; original HAL372/373 paths still compile and test; N1/N4 original-source render and native Fabiana integration are separately qualified. This S1 contract does not declare a production improvement until a same-source measured canonical native comparison and actual physical click observation.
- Named assertions required: INV-380-SINGLE-VERIFIER, INV-380-EXACT-SOURCE, INV-380-CPU-ONLY, INV-380-ONE-USE, INV-380-LIVE-CONTEXT, INV-380-FINITE-ESCROW, INV-380-SUCCESSOR, INV-380-OLD-API, INV-380-UI-BOUNDED, INV-380-LAST-GOOD. Typed refusals required for deliberately invalid source, changed previous, Context mismatch, unavailable capacity, cancellation and Device failure.
- Cost-supplement proof requires actual two/multiple-primitive preparations with already charged source/descriptor input, differing and shared Arc allocations, exact preflight/success equality, peak admission at each step, additive retained receipts and a subsequent original normal proof against the same remainder. Verify checked overflow, pre-allocation budget refusal, cancellation, and existing Context escrow. Existing differential source/math/successor and zero-UI-source-visit tests remain required; this supplement supplies no native timing acceptance.

## 5. Disposition

ADOPTED / ACTIVE / BINDING S1 for this narrow measured HAL-only geometry certification/registration split. The prior immutable source and Context registry own all truth; this is NOT a new generic CPU/GPU subsystem. JC's direct ongoing mandate authorizes distinct complete Halcyon S2 implementation and independent verification. Actual owns no authority to change this ABI/worker/semantics, and must send any exact proven source contradiction to PRIMARY for an immediate owner choice while continuing unblocked existing-source work. No S3/native consumer/JC appearance PASS is inferred.

## 6. Dual-class complete CPU source ingress clarification

**Proposed / Inactive / Non-binding.** PRIMARY Daedalus
selected this proposal for review in
`HAL380-DUAL-GEOMETRIC-MIKK-ADDITIVE-CPU-INGRESS-S1-INACTIVE-CLARIFICATION-01`.
It coordinates [R024 §18](SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md#18-proposed-s1--two-source-qualified-geometric-rendering-classes)
and [HAL370 §14](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md#14-proposed-s1--coordinated-admission-of-two-derived-source-frames).
Sections 1–5 govern as written. This appendix grants neither admission nor
implementation authority. JC retains constitutional and product authority and
final veto.

### 6.1 Pre-Flight

- **Objective** — Specify how one complete mixed-class input could reach HAL380's existing CPU proof and Context admission.
- **Standing objective** — Preserve faithful original source and complete, responsive PBR admission for supported assets.
- **Current role and delegation** — PRIMARY selects the proposal. Sole Halcyon Actual drafts it for review.
- **Continuation disposition** — Return the exact inactive appendix for independent coordinated S1 review.
- **Mandatory startup and authority entry chain completed** — Complete Grip doctrine `70be2bffea42dcd475355e775fe8556b09cab323039403bf39e1164fe6e27ab5`, PROJECT-ENTRY, HAL002/002A, HAL309 and exact affected source and SPECs, with prior readings reused after exact current matches.
- **Governing authority and status** — HAL002/002A control. HAL355, the adopted HAL370 and R024 clauses, R025, R027, R028 and HAL380 §§1–5 govern. The dual-class appendices are inactive.
- **Authority change, if any** — None. The proposed addition to §§2 and 2.1 depends on independent adoption with the source-class clauses.
- **Target layer and existing state verified** — HAL CPU geometry input, proof, checked successor and UI registration at `9b2604734d255f2523d46c9fe853c4d6fc547445`.
- **Owned mechanisms and files** — This appendix in SPEC-HAL-380 only.
- **Named invariants** — INV-380-SINGLE-VERIFIER, INV-380-EXACT-SOURCE, INV-380-CPU-ONLY, INV-380-ONE-USE, INV-380-LIVE-CONTEXT, INV-380-FINITE-ESCROW, INV-380-SUCCESSOR, INV-380-OLD-API, INV-380-UI-BOUNDED and INV-380-LAST-GOOD.
- **Forbidden behavior** — Fabricated legacy proof, fallback class selection, proof bypass, unbounded proof work, a second verifier or registrar, and partial publication.
- **Existing mechanisms inspected and reuse decision** — Reuse the private certified input, checker, HAL380 sealed handoff and controlled Context registry.
- **Relevant external or dependent boundaries** — The source producer owns authentic Mikk capture. Fabiana prepared input and wire changes require separate FAB011/FAB021 authority.
- **Test ownership and placement** — N/A for this document unit. Existing HAL geometry, admission and rendering owners retain later proof responsibility.
- **Exact runnable verification commands and expected proof** — `git diff --check` for whitespace, `git diff --name-only` for one owned path and `git diff --unified=0 -- docs/specs/SPEC-HAL-380-Nonblocking-PBR-Geometry-Certification-and-Admission.md` for an append-only diff. Verify exact prefix bytes, status, link targets and source anchors against the live readback.
- **Output or artifact completeness boundary** — One self-contained inactive appendix. Callback authentication and bounded proof accounting still require exact owner decisions before adoption.
- **SemVer and changelog impact** — N/A. Documentary proposal only.
- **Git, history-rewrite, destructive, and external effects** — One verified local document commit. No history rewrite, push or destructive effects. Report to the designated PRIMARY.
- **Out of scope** — Binding adoption, Rust and API design, producer or prepared wire changes, shader changes, source math execution, tests, GPU and native execution.

### 6.2 Complete typed input and shared owner

Today the public `PbrGeometryDescriptor3D` requires one
`PbrTriangleCertificate3D` with an existing `PbrFrameCertificate3D` on every
triangle. The converter lowers those alternatives into the private
`PbrCertifiedInput3D`. The current `prepare` and `cost_for_input` accept
only the legacy descriptor. A mixed source cannot truthfully use that
descriptor for its Z or N triangles.
[Public types and conversion](../../src/three_d/material_api.rs#L370-L543)
· [Private evidence](../../src/three_d/geometry.rs#L626-L682)
· [Worker preparation](../../src/three_d/geometry_cpu.rs#L234-L270)

The proposed additive preparation ingress shall take one complete immutable
geometry input with original and render attributes, ordered indices, exact
corner mapping and checked cost facts. One closed evidence sum shall cover
every original triangle in source order. Each record shall bind the original
source/node/mesh/primitive/revision, exact triangle and corner association,
and its own certificate identity and generation. Legacy A/B/C and genuine
normal-role absence retain their full existing meaning. Z
(`PbrDefaultMikkZeroGeometricFrameV1`) and N
(`PbrDefaultMikkNonzeroOutOfDomainGeometricFrameV1`) are distinct
producer-declared alternatives with their own proofs. Fabricated OldCone,
SourceGeometric or prepared R14 stand-ins, override maps, partial inputs and
automatic fallback are forbidden.

Both inputs shall lower to the same private certified source and triangle
checker. The additive worker entry shall produce the existing HAL-sealed
`PbrGeometryCpuPrepared3D` for the same Context registrar. The existing
public descriptor and frame enum, synchronous `Context3D::admit_pbr_geometry`,
and existing `prepare` and `cost_for_input` signatures and behavior remain
unchanged. The proposal selects no new public API name, field layout or ABI.
[Shared verification entry](../../src/three_d/geometry.rs#L1558-L1573)
· [Context registrar](../../src/three_d/pbr.rs#L784-L790)

### 6.3 Callback evidence and class eligibility

For Z and N, the producer shall generate and authenticate the completed
pinned default-Mikk callback on the original source with genuine glTF
TANGENT absence and a present normal role. Bind the actual original identity,
revision and digest, whole ordered input and corner capture, pinned producer,
generator version/configuration/checksum and adapter revision, and every
completed signed vec4 callback result to its exact original indexed corner.
Keep all raw bits. Every output shall be finite with exact w of `-1` or `+1`.
HAL shall independently check the authenticated source and callback
associations, complete ordered input and output coverage, and distinct
interpretation and certificate versions before class verification.
The current producer/revision/version presence gate establishes none of
callback authenticity, completion or correspondence on its own. A flag or
digest alone cannot substitute for that evidence.
[Current provenance gate](../../src/three_d/geometry.rs#L1754-L1765)

- **Z.** Require at least one original callback with exactly zero xyz.
  Bind each such raw record, including signed zeros and the actual w, to
  its exact original triangle and corner and to its checked Z
  evidence before both the raw `frame_unit` gate and the per-triangle
  smooth-candidate normalization. Only those zeros are exempt from
  normalization. Keep the raw w and all original records, verify all
  nonzero callbacks under their required checks and never fabricate a unit
  tangent for a zero.
- **N.** Require all three raw xyz vectors nonzero. Bind the original
  smooth triples and the actual normalized and packed smooth triples to
  the same source and checked normalization/packing revision. Before
  accepting the derived frame,
  prove all three exclusions from R024 §18.4.
  1. An outward upper bound strictly below `3/4` on at least one required
     original Mode A unit normal or tangent cone dot product.
  2. For all nine exact packed smooth crosses `c_ij = N_i × T_j`, full
     nonnegative rational weights including zeros, with sum one and
     `q = sum(w_ij * c_ij)`. Check all nine KKT inequalities
     `q · (c_ij - q) >= 0` and equality on the positive support. Require
     exact `q · q < 1/256`, which bounds the best possible Mode B
     unit-separator lower bound strictly below `1/16`.
  3. In each of the original and actual packed smooth domains, a finite
     nonzero homogeneous separator for each sign `s` in `{+1,-1}`.
     Require strictly positive outward lower bounds for every
     `a_s · N_i` and `-a_s · (s*T_j)`. This excludes both parallel and
     antiparallel nonzero common rays. The sign test is independent of w.

Missing, stale, malformed, unresolved or ineligible evidence shall refuse
the entire geometry. A failed search or failed legacy certificate supplies
no eligibility.
[Raw normalization](../../src/three_d/geometry.rs#L1767-L1781)
· [Smooth candidate](../../src/three_d/geometry.rs#L1844-L1859)
· [Existing C singularity check](../../src/three_d/geometry.rs#L1896-L1905)

### 6.4 Shared derived frame and original source

Both classes shall independently prove positive exact original face area,
nonzero original UV determinant and nonzero in-plane projected tangent.
Use the ordered original local binary32 POSITION and UV0 under R024 §18.3
to derive F from the oriented face cross, U from the normalized in-plane
projection of dPdu and H from the sign of the exact UV determinant.
Verify bitangent orientation, the actual packed direction enclosures and
finite norm bounds, bit-identical Fp and Up across all three render corners,
exact packed tangent.w = H and every one of the nine outward cross
projections at least `1/16` against the checked unit separator. This proof
is independent of the existing Mode C eligibility witness.

Retain the complete raw normal and callback streams, every original
triangle, original winding, positions, indices, UVs and material lineage.
Require one certificate per original triangle, one corresponding ordered
render element per original element and exact original-to-render mapping.
Seam expansion may duplicate render vertices with proven source
correspondence. Refuse any epsilon substitute or removal of a present normal
role. Keep original source revision and raw bits distinct from derived
interpretation, certificate generation and checked render bits. The
existing successor verifier shall compare those associations and exact
bytes and refuse stale generations or changes behind an unchanged
generation. A changed interpretation advances the affected structural and
complete source associations and requires current Direct and radiance
qualification.
[Complete counts](../../src/three_d/geometry.rs#L1070-L1096)
· [Corner order](../../src/three_d/geometry.rs#L1809-L1837)
· [Frame derivation](../../src/three_d/geometry.rs#L1421)
· [Packed proof](../../src/three_d/geometry.rs#L2008-L2046)
· [Successor check](../../src/three_d/geometry.rs#L1681-L1740)

### 6.5 Bounded preparation, successor and publication

The current fixed Arc inventory, fixed certificate-size and fixed work-item
accounting do not cover new out-of-line source, rational, KKT and separation
proofs. Under §§2.1 and 3 the additive ingress shall deterministically
preflight actual immutable input counts, allocation identities, bytes and
work with checked arithmetic. Charge every original, derived, frame and
certificate proof allocation, headers, conversion copies and temporary
exact-arithmetic scratch. Deduplicate only actual shared allocations. Bound encoded operands,
intermediate sizes and operation counts per proof and for the full input.
Before allocation, check the peak of simultaneous live input, retained data,
copies and scratch against the caller's existing limit. Preserve checked
aggregate accounting across earlier retained preparations and the normal
proof remainder. Preflight and the sealed success receipt shall agree on
the same immutable input and aliases. No receipt grants Context capacity.
Overflow, insufficient budget or an unbounded proof item shall produce a
typed refusal before the affected work. The existing worker shall check
cancellation between bounded items, including successor comparison.

The same HAL380 handoff shall keep CPU-only prepared data, Send+Sync job and
one-use result, and UI-only !Send Pending. UI begin and finish shall remain
O(1) in source and proof size, using checked scalar and fixed allocation
metadata, without proof traversal. Context shall reserve actual retained
and successor-work charges and predecessor escrow before cloning worker
referents. Account for simultaneous predecessor, current, candidate,
in-flight and retiring data without releasing charges before the actual
last use. Verify the exact previous source and generation on the worker.
Finish shall recheck the one-use ticket, live Context, Device, predecessor
and cancellation before registration. No Context, Device, Queue or
controlled GPU lease crosses into worker proof.

Retain the full R025 original face and caster sequence, R028's entire
original normal-domain proof and `1/510` bound, and current R027 radiance,
FP16 Image, front and Queue requirements. The existing PBR52 and D-only
52+12 layouts, renderer, target and Device feature set remain unchanged.
No new shading flag is authorized. Failure or cancellation yields a typed
refusal and no partial registration or publication. A compatible last-good
source/front retains its original provenance. Withdraw incompatible
fronts and retire submitted work at the existing Queue-safe boundary.
[Preparation cost](../../src/three_d/geometry_cpu.rs#L126-L211)
· [Allocation inventory](../../src/three_d/geometry.rs#L770-L800)
· [Certificate limits](../../src/three_d/geometry.rs#L1098-L1144)
· [HAL380 handoff](../../src/three_d/geometry_cpu.rs#L313-L442)
· [Context escrow](../../src/three_d/context.rs#L1951-L1989)
· [R025 face stream](../../src/three_d/direct_shadow.rs#L1817-L1854)
· [R028](SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md#6-normal-chain-correlated-domain-certificate-and-quality-limits)
· [R027](SPEC-R-027-HDR-Scene-Color-and-Tone-Mapping.md)

### 6.6 Decisions before adoption and separate proof gates

1. **Callback authentication.** Fix the exact accepted producer
   qualification and authentication evidence and how HAL validates genuine
   TANGENT absence, pinned execution and complete signed output
   correspondence against the immutable original capture. The current tags
   and source digest do not settle this decision.
2. **Peak proof budget.** Fix finite count, operand, intermediate and work
   bounds, exact storage and scratch accounting, and the allocation
   metadata and receipt formula that permit checked producer preflight and
   O(1) Context escrow. No limits or proof representation are selected here.

Independent S1 review and express adoption must coordinate R024
§§7.1.1–7.1.2/§18, HAL370 §4.1/§14 and this HAL380 clarification of §§2 and
2.1. Fabiana must separately qualify its provenance and adopt
the closed prepared-source recipe and wire format for this source. The
current encoder and prepared formats have their existing scope. Only
after the respective S1 gates may separate HAL and Fabiana S2 units be
authorized. Actual original-source and CPU checks, N1/N4 GPU and native
execution, independent S3 review and JC physical appearance acceptance
remain distinct gates. Source and prepared Inspector receipts must
disclose derived shading and possible faceting.

**KOMPLEMENT 902.779.61 remains NOT ADMITTED.** The reported partition is
1,492 A/B, 3 Z and 5 N candidates across 1,500 original triangles and
4,500 indexed corner occurrences. This is supplied evidence, not
independently reproduced. This appendix records no source math, test,
GPU or native acceptance.
