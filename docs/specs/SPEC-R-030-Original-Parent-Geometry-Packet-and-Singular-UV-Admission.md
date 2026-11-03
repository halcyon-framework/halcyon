# SPEC-R-030: Original-Parent Geometry Packets and Singular-UV Admission

**Status: Draft / INACTIVE / NOT BINDING — complete technical S1 candidate.**

**Date:** 2026-11-03. **Architecture selection:** Daedalus under JC's explicit
`HAL-R030-BED-PARENT-GEOMETRY-PACKET-AND-UV-SINGULAR-ADMISSION-S1-CANDIDATE-01`
mandate. JC retains constitutional, product and physical appearance approval.
This file records the selected candidate; it does not independently adopt it.

No public API, source admission, frame mode, policy limit, shader or backend
capability changes through this document. S1 adoption, a separate S2 execution
grant, S3 source/backend qualification and S4 native/JC acceptance are distinct.
The original Bed is **not claimed supported, packed or rendered** here.

## Pre-Flight

- Objective: specify lossless whole-original-parent packet-set admission and an
  explicit source-bound mapped zero-UV frame route for the complete original Bed.
- Standing objective: native Vera PBR presentation of the unaltered artist scene;
  preserve original geometry, material association, normals, UVs and provenance.
- Role and continuation: Daedalus selects the technical contract; Halcyon Actual
  transcribes and checks it against live source, then returns it for independent
  review. No implementation or successor selection follows from this artifact.
- Mandatory startup: current Grip doctrine, materialized operational entry,
  PROJECT-ENTRY and the unchanged constitutional reading were requalified;
  precisely affected R024/R025/R027/R028/HAL355/HAL370 clauses and the current
  geometry/material owners were inspected. Existing unchanged full reads remain
  attributable to the continuous session under the Efficiency Law.
- Governing authority: HAL002/002A remain supreme. Accepted parent contracts
  retain their scopes; the proposed deltas in section 3 have no present effect.
- Target state: Halcyon 0.230.1-beta, source baseline `3fea4fc8`; current whole
  original admission and mapped nonzero-determinant guards are unchanged.
- Owned file: this new document only. Existing source, tests, specifications,
  historical proposal, consumer files and private source bytes are read-only.
- Invariants: the paired `INV-R030-*` and `FORBID-R030-*` requirements in section
  11, including full coverage, exact global provenance and original role truth.
- Reuse: existing Context3D typed generations/leases, certified PBR52 geometry,
  flat structural snapshots, R025 shadows and R027's sole FP16/Image publisher.
- External boundary: Vera owns the original scene and whole-primitive Mikk
  production; Halcyon independently validates submitted source and certificates.
- Verification: documentary source/heading/link/invariant/diff inspection only.
  No Cargo, GPU, numerical source experiment, private intake or native test runs.
- Completeness: complete proposed semantic inputs, checks, transactions, finite
  bills and future proof gates; no unselected numeric caps or fabricated proof.
- SemVer/changelog: none for this inactive documentary candidate.
- Repository effects: one owned local documentary unit; no remote publication,
  history rewrite, source mutation, cleanup or unrelated staging.
- Non-goals: R029 shading, container wire/packing, importing or opening Bed data,
  a scene renderer, widget behavior, implementation and S3/S4 acceptance.

## Halcyon Pre-Flight

- Governing SPEC/read status: HAL002/002A, HAL355, R024 source/frame laws, R025
  source/shadow/currentness, R027 output, R028 sampling and HAL370 staged admission.
- Widget policy: N/A. Interaction added: NONE.
- Applicable prohibitions: no ownership/phase bypass, fake original, incomplete
  front, hidden cache, invented tangent/UV derivative or invalid-role omission.
- Existing mechanism inspected: public certified geometry descriptor, original
  identity/corner maps, complete certificate verifier and Context budget owners.
- Reinvention risk: reuse those owners through a distinct opt-in packet-set
  ingress; no second renderer, Context, Device, Queue or publisher.
- Demo/example compliance: N/A; no demo or runtime changes.

## 1. Exact objective, evidence boundary and stage

The consumer-side source scan reported 2,168,998 original triangles in five
original primitives. It identified 27,448 exact zero-UV-determinant triangles
with positive geometric face area at original node 1 / mesh 1 / primitive 1
whose material has a genuine normal map. Another 43 zero-UV triangles belong to
genuinely normal-unmapped material 0. It reported finite original P/N/UV values.
These are supplied source-owner findings, **not a Halcyon private-file scan**.
No complete signed-Mikk/frame or actual Bed GPU acceptance is inferred.

The reported original size exceeds current admission limits in the existing
whole-geometry route. The per-parent byte/vertex/index counts, packet sizing,
complete Mikk output, actual certificate outcomes and simultaneous resource bill
must still come from attributable complete source evidence. Scene triangle count
alone is not a per-mesh byte or Device admission calculation.

The candidate removes neither triangles nor genuine normal mapping. It defines
one reusable checked original parent and a complete set of bounded derived GPU
packets. Singular UVs get a distinct explicit frame certificate, not a changed
original, deleted triangle or implicit alternate shading interpretation.

All SHALL/SHALL NOT statements below are **proposed requirements effective only
after lawful coordinated adoption**. Until then the active source contract and
its existing refusals remain unchanged.

## 2. Governing owners and unchanged contracts

- [HAL002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) and
  [HAL002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md): ownership, phases,
  immutable snapshots, identity and explicit authority.
- [HAL355](SPEC-HAL-355-Native-3D-Rendering-Substrate.md) sections 7/8/9.1.1/10/11/13:
  typed Context resource families, geometry, finite retained capacity and fronts.
- [R024](SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md) sections
  7/8/9/10: original source meaning, selected frames, packing, roles and material.
- [R025](SPEC-R-025-Direct-Lighting-and-Geometric-Shadows.md) sections 3/6/7/8/10/11:
  real original caster/receiver geometry, current shadows, radiance and custody.
- [R027](SPEC-R-027-HDR-Scene-Color-and-Tone-Mapping.md): same-Queue scene/tone/final
  and the one truthful linear-FP16 ordinary Image front.
- [R028](SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md): actual
  role/mip/sampler/normal-domain certificates and observable backend qualification.
- [HAL370](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md) sections 7/9/10/11:
  stages, complete changed-source checks, exact warm reuse and current targets.

R029 remains a separate inactive material proposal. Geometry admission under
R030 would not authorize sheen, missing material semantics or an unsupported
combination. Existing admitted D/E/G families retain their own exact contracts;
this candidate adds no light, environment, GI or material support class.

All source/frame data remains in original mesh LOCAL authoring space. Model,
metric and render-relative transforms remain in their existing owners, applied
exactly once. [PM004](SPEC-PM-004-Geometry-Authoring-Space-Contract-Drift.md)
remains applicable; splitting packets cannot bake or duplicate a placement.

## 3. Live-source conflicts and required coordinated adoption

The inspected baseline is `3fea4fc8`. Source references identify the current
mechanism, not an implemented extension or a promise that line numbers persist.

| Current owner | Verified behavior | Proposed R030 distinction |
|---|---|---|
| [material_api.rs](../../src/three_d/material_api.rs), 262–304 | `PbrOriginalIdentity3D` has source/revision/node/mesh/primitive; `PbrOriginalGeometry3D` carries full vertices, indices and signed corners with tangent provenance | Retain those original facts in one typed, Context-bound parent capture; never substitute packet identity for original identity |
| [material_api.rs](../../src/three_d/material_api.rs), 368–407 | `PbrFrameCertificate3D` has OldCone, AuthoredSmooth, SourceGeometric and NormalOnly; one `PbrGeometryDescriptor3D` carries original/render/mapping/certificates/mapped and byte/work bounds | Separate opt-in complete packet-set input and a separately named MikkUvSingular certificate; no reinterpretation of the old descriptor |
| [material_api.rs](../../src/three_d/material_api.rs), 415–504 | `admit_pbr_geometry` checks render mesh capacity, reserves conversion CPU storage and converts the whole submitted original/certificates | A shared original capture must not be copied or rescanned once per child packet; each child still needs bounded actual render conversion/admission |
| [geometry.rs](../../src/three_d/geometry.rs), 962–1037 | `certified_capture_bounds` requires original elements = render elements, whole triangle certificate count and complete signed corners; counts source/certificate bytes and verification items | The old equality stays for the old operation; the distinct set proves aggregate coverage and exact per-range mapping against one complete parent |
| [geometry.rs](../../src/three_d/geometry.rs), 1580–1628 | Local loop triangle is currently the original absolute triangle; original signed corners use `3*triangle+k` | New packet checks must explicitly translate local triangle to absolute `start+local`, including every signed-corner lookup |
| [geometry.rs](../../src/three_d/geometry.rs), 1313–1362, 1676, 1728, 1758–1759 | `derived_source_frame` requires an outward-certified nonzero UV determinant; mapped C/A/B call it | MikkUvSingular requires exact determinant zero, preserves original smooth/Mikk data, and never calls or fabricates that invertible-UV derivation |
| [geometry.rs](../../src/three_d/geometry.rs), 1763–1805 | NormalOnly refuses mapped input; mapped packed frames check all nine cross pairs against at least 1/16 | Preserve role distinction and the same actual packed cross-witness requirement on the new mapped route |
| [context.rs](../../src/three_d/context.rs), 29–110 | Finite policy includes per-mesh bytes/vertices/indices, resident geometry, CPU source/cache, uploads, packet counts and retained generations | Distinguish bounded whole-parent CPU capture from each bounded render mesh while charging aggregate and overlapping ownership |

R024 sections 7.1/7.1.1 presently require nonzero UV Jacobians for mapped input;
7.1.2 selects exactly A/B/C; 7.1.3's C derives dPdu/dPdv using a nonzero
determinant; 7.2 refers mapped surfaces to A/B/C. An adopted R030 therefore needs
an **explicit coordinated, opt-in qualification of those clauses** for the new
MikkUvSingular route. Their existing whole-original/A/B/C meanings must remain
unchanged. Recording this conflict does not amend R024 now.

HAL355 section 8.2 still requires each GPU packet to draw its entire own geometry
once with zero base vertex/first index/first instance and one instance. R030
preserves that rule: ranges select original CPU provenance during construction,
not runtime subrange draws from a giant shared GPU mesh. Sections 7/8/13 need
explicit recognition of the new typed parent/set source owner and finite bills;
they supply no implicit unbounded parent exception.

HAL370's exact source/profile association must include the parent, complete set,
absolute ranges, certificates and material/role generations. Its 2026-11-03 rule
against repeated unchanged source scans and per-FOV GPU-model proof sweeps stays
binding. R025/R027 geometry, shadow, radiance, ABI and publication laws are not
relaxed. No implementation may resolve these conflicts by weakening old guards.

## 4. Proposed public semantic inputs and ownership

The records below define complete input **semantics**, not compiled Rust names,
wire bytes, new shader attributes or an API already available to consumers.

### 4.1 One complete original parent

One immutable typed original parent belongs to one Context resource family and
one original `(source, revision, node, mesh, primitive)` identity. It contains:

| Semantic field | Required meaning |
|---|---|
| Original identity | Exact original source/content revision and node/mesh/primitive, not an editor object, image, resource slot or packet ordinal |
| Full original vertices | Exact original ordered positions, normals, UV0 presence/values and applicable color data, including vertices not referenced by a particular packet |
| Full original elements | Exact whole primitive TriangleList order, represented as original unindexed/U16/U32 topology with checked in-range element resolution |
| Signed original corners | For genuine mapped input, one finished canonical whole-primitive Mikk tangent vec4 for every original element/corner, not one per deduplicated vertex |
| Tangent provenance | Attributable default-Mikk producer, revision, supported version/configuration, original P/N/UV/index inputs, UV association and signed output ordering |
| Interpretation and proof revisions | Original raw bits, declared normalization/packing meaning and revisions, source/certificate dependency association and finite source-verification bounds |

The original identity contains no semantic Scene authority, Context resource ID,
GPU handle or camera/target state. The enclosing typed handle separately proves
Context/resource kind/live generation. Matching numeric IDs or a digest alone
does not prove equal original bytes, source custody or an already checked capture.

The parent owns one checked CPU capture. Immutable child packets, structural
snapshots and complete candidate/current fronts lease that capture through the
existing owners. Sharing does not copy the complete original per packet. There
is no global parent lookup, automatic cross-Context sharing or source cache.
Changed original bytes or captured tangent/provenance/interpretation require a
truthfully revisioned immutable successor, never mutation of a leased capture.
Original-content and derived certificate/packing revisions remain distinguishable.

### 4.2 One complete packet-set input

A set contains one typed parent and a nonempty ordered list of packet range
records. Every record contains its original triangle start and positive count,
bounded actual render vertices/indices, exact render-to-global-source mapping,
one certificate per covered original triangle and declared finite verification
and conversion bills. The set also binds the original primitive's real material,
normal-role presence and applicable source/profile/packing generations.

All children retain the same original parent identity and original primitive
material/placement association. Their GPU geometry and derived packet ordinals
are distinct resources, not new original mesh/primitive identities. A material
successor follows its own original provenance; packet boundaries do not authorize
different factors, omitted textures or per-chunk semantic materials.

A consumer receives a complete typed set generation, not independently publishable
successful prefixes. No isolated child range may be offered through the old
whole-original descriptor as a newly complete original. The proposed ingress
must make the parent/set distinction mechanically visible, not a caller Boolean.

### 4.3 Portable prepared records

Portable CPU records must retain the typed original identity, complete parent
association, absolute triangle ranges and corner maps, signed Mikk provenance,
raw source/packed meaning, certificate identity/revisions and material/role
association. They are immutable application data, not a Context lease, GPU handle,
previously trusted Halcyon proof or permission to omit independent verification.

## 5. Exact lossless coverage and local/global correspondence

Let the parent have E original elements and T=E/3 triangles. E must be nonzero,
divisible by three and fully resolvable. A range record `(start,count)` denotes
the half-open interval `[start,start+count)`, not a start/end pair.

For packet records in supplied order, require first start=0, every count>0,
each next start=previous start+previous count, and final start+count=T. Every
sum/product, index conversion and allocation size is checked before use. These
conditions prove natural-order complete coverage exactly once, without a bitmap,
hole, overlap, duplicated tail, silent truncation or source-dependent search.

For local triangle l in packet j, absolute triangle t=start_j+l and corner k is
the exact original element `3*t+k`. Resolve original vertex g through the full
parent's original element stream. Resolve packet render vertex r through packet
element `3*l+k`. Require the packet's render-to-source map at r to equal g.
The packet contains exactly `3*count_j` render elements and exactly `count_j`
certificates. Each certificate names the parent original identity and **absolute
t**, plus its own nonzero attributable identity/revision and selected frame.

The signed original tangent lookup is always `3*(start_j+l)+k`. Packet-local
GPU indices are never original indices or certificate triangle identities merely
because their numeric values happen to match. All packet render indices must
independently fit their local vertex arrays and admitted integer representation.
No unchecked narrowing converts a global source index into a GPU-local one.

Positions, UV0 presence/values and applicable colors remain exact under the
existing original/render bit correspondence. Source normals and signed tangents
retain original raw bits and the declared mode's certified normalization/packing
relation. Triangle winding, corner order, source material and placement remain
unchanged. Seam expansion may duplicate render vertices; it must preserve every
global source/corner association and every mode/sign seam. It cannot weld
different tangent corners, reorder connectivity or delete zero-UV triangles.

The producer generates Mikk **once over the complete original primitive**, before
packet construction. It never invokes Mikk separately on each range or generates
tangents inside Halcyon preparation. Children reference the already finished
consecutive global corner sequence with immutable provenance. Partitioning cannot
change the Mikk neighborhood, smoothing, handedness or original output sequence.

## 6. Role-exact frame admission

Frame eligibility is per original triangle; actual material/normal-role presence
remains bound to the original primitive. A mapped packet may contain both
exact-zero and nonzero UV triangles with their respective explicit certificates.
Do not reorder triangles by mode, require a single guessed packet-wide frame,
or treat an unmapped triangle certificate as erasing the primitive's normal map.

### 6.1 Genuine absence of a normal texture

When the bound material genuinely has no normalTexture, mapped=false and the
existing NormalOnly route applies. Keep original normals and their actual packed
interpretation. Its certified unit witness d must establish the existing outward
lower bounds `d dot N_i >= 1/16` for all three actual packed normals. No mapped
UV Jacobian, generated tangent, TBN or normal-texture certificate is required.

Zero UV determinant alone is not a refusal on this absent-normal route. Other
present roles keep their actual finite UV, sampler, mip and source requirements.
A declared, required, invalid, stale or unavailable normal texture is not absence;
neither a zero normal scale nor a missing certificate can erase its presence.
The 43 reported material-0 triangles need this truthful role distinction, not
manufactured mapped frames. Existing structural unused-field rules remain.

### 6.2 Nonzero UV determinant: unchanged A/B/C

For genuinely normal-mapped triangles only, use exact original source values to
classify the determinant
`(u1-u0)*(v2-v0)-(u2-u0)*(v1-v0)` before choosing a certificate route. If it is
nonzero, all existing applicable A/B/C source confidence, geometric derivation,
signed-corner, normalization, packing, singularity and cross-witness predicates
remain unchanged. An interval containing zero does not prove exact zero and does
not authorize the new route. No epsilon, failed cone or inconclusive sign test
turns a nonzero triangle into MikkUvSingular.

Mode C remains an explicitly declared old source shading interpretation with its
own prerequisites; it is not selected automatically. This candidate authorizes
neither an extra blanket frame escape nor changes to old A/B/C meanings.

### 6.3 Exact-zero mapped determinant: MikkUvSingular

The new **MikkUvSingular** route is distinct from A/B/C and from NormalOnly. It
is eligible only when the material truly has a normal map, the original ordered
triangle has strictly positive geometric face area, and the original UV
determinant is **exactly zero**. Exact classification concerns original finite
source values interpreted as exact reals; it is not rounded equality of an
uncertified floating computation. All three original UV0 values must be present.

Required evidence for each eligible triangle is:

1. Finished signed corners from the declared canonical whole-original Mikk run,
   bound to the full original P/N/UV/index stream and global corner positions.
   A claimed generator name/version without actual signed output is insufficient.
2. Finite nonzero attributable original normals and tangent directions, exact
   tangent signs in {-1,+1}, and their declared mathematical normalization.
   Unit interpretation is not a claim that rounded stored triples have exact
   unit norm; actual normalization/packing errors must be enclosed.
3. Exact source/render/corner correspondence, including the original Mikk sign
   at each global corner. Actual signs must be constant across each rendered
   triangle as in the existing sign-seam guard. Split vertices when that preserves
   an existing corner seam; splitting cannot change incompatible original signs.
4. The actual packed normal/tangent cross-witness certificate in section 6.4,
   independently established by the producer and checked by Halcyon. Source and
   render normals keep the original smooth interpretation; they are not replaced
   with geometric face normals or an arbitrary basis.
5. The original normal-map role, normal scale, mapping, encoding, mip/sampler
   generations and normal-domain source certificates under R024/R028, without
   omissions or new default/fallback meaning.

This route does not assert an invertible UV Jacobian, increasing-u/v basis,
dPdu/dPdv or UV-derived orientation sign. It does not call `derived_source_frame`
on a zero determinant. Handedness is the actual whole-original Mikk output;
no division by zero, fabricated derivative, sign repair or tangent substitution
is allowed. Existing local-GS and dual-transform evaluation stays unchanged.

The candidate does **not** claim that a canonical Mikk implementation produces
qualifying output for every degenerate UV triangle. Any missing, zero, nonfinite,
incompatible-sign or uncertifiable output refuses with its exact original
triangle/corner and cause. The reported 27,448 Bed triangles remain a measured
source acceptance gate until their actual finished frames and witnesses exist.

### 6.4 Same positive packed cross witness

Let N_i,T_j be the actual packed binary32 triples interpreted as exact reals.
Retain finite certified upper norms M_N and M_T, the declared original unit
interpretation and packing enclosures. A source-bound mathematically unit witness
b, with certified representation/normalization error, must establish **all nine**
outward lower bounds `b dot (N_i cross T_j) >= 1/16`, i,j in {0,1,2}.

Checking only i=j, a rounded midpoint or a few fragment samples is insufficient.
The producer supplies the witness, nine lower bounds and finite maxima with
certificate provenance. Halcyon independently checks actual packed vectors,
original association, witness representation and claimed bounds; it does not
trust a Boolean, digest or unchecked producer maximum.

For independent convex weights a_i and c_j of the existing centroid normal and
tangent varyings, the same ideal proof gives
`b dot (n cross t) = sum_i,j a_i*c_j*b dot (N_i cross T_j) >= 1/16`.
Thus n,t and their cross are nonzero and local GS has
`|g|=|n cross t|/|n| >= 1/(16*M_N)`. This frame lemma does not need an invertible
UV Jacobian. All actual finite packing/host checks and supported-backend
observable obligations remain; it is not a universal GPU precision theorem.

## 7. Finite capacity and accounting before effects

No unlimited original parent, packet count, certificate, verification work or
in-flight generation is admitted. A **finite owner-selected effective profile is
required before S2**. This candidate selects no numeric caps or packet size and
does not claim that current defaults admit Bed.

| Charged owner | Required complete bill |
|---|---|
| Original parent CPU capture | Actual full original vertex/index arrays, all retained signed corners, provenance/identity/metadata and checked capture records, once per actual retained capture |
| Parent verification | Full changed-source vertex/index/corner validation and exact count/arithmetic checks, with finite declared total work; no repeated whole-parent pass per packet or FOV |
| Packet CPU records | Every actual render array, local index array, global-source map, per-absolute-triangle certificate/checked frame, descriptor and collection capacity |
| Conversion and scratch | Actual fallible transient storage and peak coexistence with producer/captured arrays; not falsely counted as shared just because their values agree |
| Packet GPU geometry | Each actual PBR52 vertex/index allocation, required R025 supplemental geometry and associated allocation/alignment overhead, under unchanged per-mesh and Device limits |
| Whole set and snapshot | Sum of packet residency, source/cache bytes, draw/placement/object/slot counts, bindings/variants, upload/staging and every real aggregate overhead |
| Concurrent generations | Old, requested, checked-out, submitted, current/last-good, retiring and independently leased generations at their actual peak, including retained parent and packet CPU/GPU charges |
| Current target | Existing full shadow, scene/MSAA/depth/tone/final, sampler/view/binding and dynamic capacity, without double counting or omitting genuine shared ownership |

Each render packet still satisfies current `max_mesh_bytes`,
`max_vertices_per_mesh`, `max_indices_per_mesh`, canonical layouts and actual
Device buffer/index/usage limits. Current policy fields also include
`max_resident_geometry_bytes`, `max_cache_residency_bytes`,
`max_retained_dynamic_cpu_bytes`, `max_upload_bytes_per_frame`,
`max_draw_packets_per_snapshot`, `max_resource_slots` and
`max_retained_generations`; their owning meanings remain distinct.

The new whole-parent CPU obligation must have an explicit finite profile and
reservation under the Context owner. A per-packet maximum or producer-declared
`maximum_certificate_bytes` / `maximum_verification_items` alone cannot bound the
complete parent/set or authorize an aggregate policy bypass. Record exactly
which existing ledgers charge retained versus transient bytes and any required
explicit new policy dimension before implementation. Do not silently charge
large shared parent arrays as zero, duplicate them per child, or repurpose a
GPU mesh ceiling as an unlimited CPU-source allowance.

Under that explicit finite profile the complete CPU parent may be larger than
one permitted GPU mesh packet. This is the proposed distinct owner boundary;
it changes neither the old whole-original operation nor any per-packet ceiling.

All sizes, capacities, counts, offset products, conversions and alignment use
checked arithmetic and fallible reservation. Frame upload limits cover the whole
candidate, not one child at a time to evade the aggregate. This candidate grants
no background upload, extra frame, idle work or cross-frame streaming mechanism.
If the complete admitted work does not fit, refuse before candidate writes.

## 8. Transaction, source currentness and frame publication

### 8.1 Complete CPU source admission

Resolve the live Context and typed parent; validate the entire immutable parent
on actual new content/derivation dependencies, then all ordered ranges, exact
maps, roles, certificate identities/frames and complete finite bills. Process
packets and covered original triangles in supplied natural order so data errors
retain deterministic original attribution. Reserve all actual CPU/conversion/set
resources before installing a successful complete set generation.

CPU source admission creates no GPU work by itself under HAL355 section 7.1.
Success returns the complete immutable CPU set association, not a rendered image
or successful GPU allocation. If any range/certificate/allocation fails, install
no successful prefix, expose no child as a complete original, leave old usable
generations unchanged and release only certified unused candidate reservations.

### 8.2 Exact reuse and successors

The checked parent and per-packet certificates are reusable only through exact
immutable captures, Context family/live generation, source/proof dependency
association and held leases. No repeated full original copy, Mikk run or unchanged
source/certificate scan is required for another packet or FOV. Local mapping and
certificate checks are performed once on their actual changed packet inputs;
sharing a validated parent does not skip those checks.

A changed source, map, range partition, packed frame, certificate or material
association creates a truthful immutable successor with complete requalification
of changed dependencies. Repartitioning does not invent a new original source
or reset its absolute triangle identities. Failed successors do not overwrite
accepted parent/set proofs, requested source or last-good committed tuples.

### 8.3 Actual target admission and one current front

The existing active viewport preparation independently validates the complete
scene source, all set memberships/leases, current placements and actual host
matrices, target/Device/sample/format/capabilities and aggregate finite GPU and
upload reservations. Deferred GPU materialization remains in this existing
phase. Every required child must be admitted for the candidate before its writes;
a successful prefix cannot be rendered/published as complete Bed geometry.

Required changed-dependency R025 shadows, scene color and R027 per-sample tone
then run under the same captured Device/Queue and existing encoder/submission
owner. Only the complete actual submitted/swapped/registered final association
becomes Committed. The tuple binds parent/set/packet generations and absolute
ranges, certificates, material/model/source, current view/target/sample, HDR,
request revision/serial and actual publication stage. A CPU-admitted set or a
queued registration alone is not GPU completion or native appearance acceptance.

Pre-submit failure discards the unsubmitted candidate under the existing stage
contract. Submitted-but-unpublished work retains all used resources and charges
until observed writer completion and other actual use/lease protections close.
No new completion inference, Queue submit, poll, wait or publisher is introduced.
A compatible old front keeps its exact old tuple and failure status; an
incompatible/retired target or terminal Device follows existing withdrawal.

### 8.4 Parent and set retirement

Use existing typed retirement and generation checks. Retirement prevents new
admission through a retired handle; it does not free parent bytes or packet GPU
resources still held by snapshots, pending work, fronts or in-flight uses. Release
charges only as the corresponding physical/CPU ownership actually ends, with
existing Image unregistration and Queue-completion rules intact. Different
Context/Device families cannot borrow successful source proofs from each other.

The ownership graph is directed from complete set/snapshot/packet leases to the
parent capture. The parent has no child-set back-reference, UI object, Queue,
Device, callback or global registry ownership. No parent/set/Context strong cycle
or idle lifetime service is authorized.

## 9. Error evidence and concrete intended cases

Every refusal must identify the failure stage, Context/resource/set generation
where applicable, original source/revision/node/mesh/primitive, absolute original
triangle and corner/witness pair when available, packet ordinal/range and local
coordinates where useful, and the owning typed cause. Do not report packet-local
triangle zero as original triangle zero. A whole-parent/header or capacity error
has explicit parent/set attribution rather than a fabricated triangle witness.

Existing applicable source errors remain exact. The new ingress additionally
distinguishes malformed/incomplete coverage, foreign/stale parent, global/local
mapping mismatch, certificate identity/range mismatch, wrong role/frame route,
unproved exact-zero predicate, incomplete canonical Mikk provenance/output and
failed packed cross bounds. Capacity/arithmetic/allocation refusal is not an
invalid-original verdict or permission to publish a reduced source.

| Case | Required disposition |
|---|---|
| Illustrative parent T=8, ranges (0,3),(3,5), exact local/global maps and valid per-triangle certificates | One complete admitted set if all finite resources and later target checks pass; packet 1 local triangle 0 remains original triangle 3 |
| Same exact parent/set and a changed FOV | Reuse checked immutable source; perform actual changed host/target and required current R025 work, with no source/Mikk/GPU-model proof replay |
| Positive-area exact-zero-UV triangle, genuine no-normal-map material, valid NormalOnly certificate | Use the unchanged absent-normal semantics; retain every triangle and other role requirements |
| Positive-area exact-zero-UV mapped triangle, real complete Mikk corners and qualifying nine-pair certificate | Eligible only for the proposed MikkUvSingular ingress after adoption and actual source/backend checks; not evidence that Bed already qualifies |
| Ranges (0,3),(4,4) for T=8, overlapping ranges, omitted tail or swapped packet order | Refuse complete set; never return a valid-looking prefix or fabricated complete original |
| Packet certificate uses local triangle 0 instead of absolute start, or sources signed corner 3*l+k from a nonzero-start packet | Exact original-association refusal before publication |
| Normal texture present but NormalOnly submitted; nonzero/inconclusive UV determinant labeled MikkUvSingular | Refuse wrong route; preserve original role and existing A/B/C checks |
| Mikk missing/zero/nonfinite, inconsistent signs, or one of nine packed cross bounds fails | Exact source-qualified refusal; no regenerated packet tangent, face-normal replacement, epsilon or normal-map omission |
| Different original bytes behind an unchanged identity/proof generation, or wrong/retired Context | Refuse changed/stale/foreign capture; no inherited proof; apply existing old-front versus terminal-withdrawal rules |
| Parent/set/old-generation aggregate exceeds a finite limit though each packet fits | Typed full-candidate capacity refusal with compatible old front intact |

These cases protect the actual parent/packet/singular-UV ingress. They are not a
catalogue of unrelated formats or hypothetical unsupported renderer families.

## 10. Complete scene and dependent renderer boundaries

One parent/set covers one complete original primitive. The five original Bed
primitives require their own truthful parent/material associations. Vera retains
the complete original scene/node/placement membership and assembles all required
sets into one complete immutable structural request. Halcyon validates supplied
membership/resources; a primitive-complete certificate is not a claim that the
application has supplied every primitive of its semantic Bed scene.

Expand each complete set in original packet order with stable attributable draw
ordinals and unchanged original primitive placement/material. Preserve existing
draw classification; no new reorder, hidden instancing or partial-source draw
authority follows. Render packets are physical subdivision, not editor/source
semantic objects. The old whole-original public geometry operation and all old
five-role material families remain available with their exact meanings.

R025 must see the entire original ordered caster/receiver geometry after set
expansion, including off-camera casters and every required Mask source. Preserve
current directional cascades and all real active depth/XY/PCF coverage, spot/point
work when selected, full per-face draw replication and exact source/HDR
association. Packet boundaries cannot cull a caster, reset an original triangle
certificate, shrink a shadow budget or produce a new-light/old-map mixture.

R028 source normal/mip/cell/sampler/UV requirements and controlled derivative-valid
sampling remain unchanged except the expressly proposed mapped determinant
eligibility distinction in section 6. No arbitrary sampled-UV replacement, source
normal repair, texture omission or per-FOV proof-only GPU emulator is introduced.
R027's actual radiance certificate, tone, FP16/Image and final publisher remain
unchanged. R030 geometry success does not complete R029 material admission.

## 11. Paired invariants and prohibitions

| Invariant | Paired prohibition |
|---|---|
| **INV-R030-AUTHORITY:** this candidate remains inactive until attributable coordinated adoption; later engineering/backend/native gates remain separate | **FORBID-R030-AUTHORITY:** no document presence, local commit, source receipt or GPU observation self-activates a profile/API or S3/S4 |
| **INV-R030-PARENT:** one exact complete original identity/capture with truthful source and signed-Mikk provenance under one Context family | **FORBID-R030-PARENT:** no partial chunk relabeled a complete original, digest-only trust, semantic editor authority or hidden global parent cache |
| **INV-R030-COVERAGE:** ordered contiguous positive ranges cover every original triangle/corner exactly once | **FORBID-R030-COVERAGE:** no holes, overlaps, reordered source, dropped UV-singular triangles or successful prefix called complete |
| **INV-R030-ABSOLUTE:** every map/certificate/signed lookup binds the same absolute original triangle and corner | **FORBID-R030-ABSOLUTE:** no packet-local triangle/index or resource slot masquerades as an absolute original identity |
| **INV-R030-MIKK:** canonical Mikk signed corners come from one full original primitive and retain inputs/configuration/revisions | **FORBID-R030-MIKK:** no per-packet generation, fabricated tangent, sign repair, unproved generator output or changed source normals |
| **INV-R030-ROLE:** genuine absence uses NormalOnly; actual normal presence remains mapped with its true texture/certificate dependencies | **FORBID-R030-ROLE:** no invalid/present normal map relabeled absent, omitted or replaced by a dummy role |
| **INV-R030-SINGULAR:** MikkUvSingular requires exact original UV determinant zero, positive face area and fully qualifying source/packed frames | **FORBID-R030-SINGULAR:** no epsilon, inconclusive-zero classification, invented derivative, nonzero-UV escape or implicit C fallback |
| **INV-R030-FRAME:** original/render normalization, signs and all nine positive packed cross witnesses are independently checked | **FORBID-R030-FRAME:** no per-vertex-only check, rounded midpoint, copied validity flag or assumed Bed frame success |
| **INV-R030-FINITE:** parent, packets, transient conversion, aggregate GPU/CPU/uploads and all retained generations have checked finite bills | **FORBID-R030-FINITE:** no unlimited parent, per-packet-only aggregate claim, uncharged copy/staging, cap invention or hidden streaming work |
| **INV-R030-ATOMIC:** complete set admission and complete truthful target publication are distinct atomic owner operations | **FORBID-R030-ATOMIC:** no exposed source prefix, partial Image, publication before all required packets or false GPU completion |
| **INV-R030-CURRENTNESS:** exact Context/source/proof/target generations and leases govern reuse, successors and retirement | **FORBID-R030-CURRENTNESS:** no stale/foreign capture promotion, early free, in-place mutation, strong cycle or old front relabeled current |
| **INV-R030-PIPELINE:** original R025 geometry/shadows and R027 same-Queue FP16/Image stay under the existing producer | **FORBID-R030-PIPELINE:** no second renderer/Queue/publisher, skipped face/caster, altered shading/quality or authority transfer to a packet |
| **INV-R030-PROOF:** declared source, host, resource and actual observable backend evidence remain attributable and separate | **FORBID-R030-PROOF:** no private-data scan, numerical/backend/native pass, Bed support or performance claim from documentary status |

## 12. Future implementation and conformance contract

No test names below are claimed to exist or have run. A later bounded S2 task
must map these claims to exact filters in existing owner modules before execution.

| Existing owner | Required positive and reachable-negative proof |
|---|---|
| [three_d_geometry.rs](../../src/tests/three_d_geometry.rs) | Whole original versus complete multi-packet corner enumeration for unindexed/U16/U32, nonzero starts, seam duplicates, absolute certificate/sign indexing, exact ordered reconstructed P/N/UV/material association, and deterministic hole/overlap/map/refusal evidence |
| [three_d_context.rs](../../src/tests/three_d_context.rs) | One checked parent capture across packets/FOV, no full-copy/scan multiplication, per-packet plus aggregate/old-generation charges, failed final child rollback, live/wrong/retired Context, source/proof successors and release only after real leases close |
| Geometry/context public ingress | Unchanged old whole-original admission/refusals; genuine absent NormalOnly with zero UV; actual mapped zero-UV MikkUvSingular success only with complete independent packed certificates; nonzero A/B/C unchanged; exact first original triangle/corner/witness refusal |
| [three_d_viewport.rs](../../src/tests/three_d_viewport.rs) | Real N1/N4 cold and warm complete sets, source/view/serial/material/parent/set association, multi-SurfaceId, failed successor old-front truth, no partial publication and actual current shadows/FP16/ordinary Image |
| [three_d_raster.rs](../../src/tests/three_d_raster.rs) and [three_d_backend.rs](../../src/tests/three_d_backend.rs) | Existing controlled layout/normal/mip/Mask paths, declared independently predicted singular-frame and packet-boundary discriminators, actual main/shadow draw coverage and admitted Device limits, with no new shader or mandatory per-view GPU-model proof |
| Original consumer, separately authorized | Complete original five-primitive Bed source/Mikk/certificate/range/resource receipt, then actual N1/N4 full source-to-shadow/scene/tone/FP16/Image and eventual native JC appearance; no asset substitution or private source transfer |

For a deterministic admitted small source, compare the complete old whole-original
render and packet-set reconstruction with the same normal/frame/material and
placements. Compare all original corner/source identities and available R025
transforms/active faces/depth/coverage witnesses. Actual FP16/Image comparison
must use independently declared predictions and owner-authorized criteria;
source equality alone is not an assertion of measured GPU bit equality.

The actual Bed zero-UV subset needs measured finished canonical Mikk output,
sign-seam and nine-pair results with exact source attribution. Do not replace
failed real triangles by a simpler synthetic success, invent thresholds or
silently update negative tests to weaken A/B/C. Genuine normal absence and true
mapped zero-UV are separate positive claims. Preserve source/radiance, current
R025 work and R027 lifetime tests; unchanged-input and FOV checks must show no
new source scans or obsolete per-view GPU-model sweeps.

## 13. Explicit decisions required before activation and engineering

| Gate | Required owner decision/evidence | Present disposition |
|---|---|---|
| S1 coordinated scope | Adopt the exact typed parent/set and MikkUvSingular semantics, with explicit R024/HAL355/HAL370 qualifications identified in section 3 and preservation of old operations | NOT ADOPTED; this document is the candidate |
| Finite effective profile | Select concrete parent/set/packet/certificate/work/CPU/transient/GPU/upload/retained-generation limits, ledger mapping and actual Device ceilings from the complete source/resource bill | OPEN FOR DAEDALUS DECISION before S2; no numeric caps selected here |
| Source/frame acceptance | Actual whole-original canonical Mikk signed outputs/provenance, exact zero predicate, normal/mip source certificates and independently verified packed witnesses for the intended Bed triangles | OPEN measured source gate; no success assumed |
| S2 engineering | Separately authorize the exact typed public ingress and internal owner changes, generation/error mapping, full reservations/rollback and nearest-owner tests | NOT AUTHORIZED by this artifact |
| S3 backend domain | Independently accept the declared source input/backend capability envelope from predeclared real N1/N4 observations, including singular-frame and packet/source seams, under unchanged R028 criteria | CLOSED; no universal GPU arithmetic theorem or runtime readback admission |
| S4 native/product | Actual complete untouched Bed in the one native Vera PBR canvas, faithful separately admitted material response, current shadows/front/lifetime, measured performance and JC physical appearance decision | CLOSED; R029 and source/container/UI owners remain independent |

Semantic closure here does not claim a finite profile, source witness or runtime
implementation has been supplied. Those are explicit gated decisions/evidence,
not placeholders for guessed production values. No remaining gate authorizes
an easier substitute asset, partial original or weaker frame predicate.

## 14. Documentary verification and non-goals

Verify this exact new file's full source, headings, local link targets, paired
invariant/prohibition identifiers and inactive status. Review section 3 against
`geometry.rs` 962–1037 and 1535–1775, the additional actual packed guard at
1782–1805, and `material_api.rs` 280–460 and its conversion continuation. Check
changed lines for whitespace and verify that all other working bytes/staged
entries remain unchanged. No external document or private asset is required to
interpret this candidate; parent specifications supply reference boundaries.

Documentary verification establishes only that this complete candidate is
internally consistent and source-grounded. It runs no Cargo/GPU/native test,
performs no Bed intake, and changes no source/API/ABI/policy/material/shader.
There is no container/wire design, renderer, global registry, per-chunk Mikk
service, background work, geometry simplification, source-frame repair or
selection of R029's response mathematics in this unit.

Return the verified candidate and precise remaining gates to the current
supervising Daedalus for independent S1 review. A local documentary commit is
neither adoption nor permission to start implementation. S3/S4 remain CLOSED.
