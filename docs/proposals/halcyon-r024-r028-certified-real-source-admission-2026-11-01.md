# R-024/R-028 Certified Real-Source Admission — Coordinated S1 Correction Proposal

**Status: DRAFT / PROPOSED / INACTIVE / NOT BINDING.**

- Date: 2026-11-01.
- Authority axis: draft-intent. Implementation axis for this correction: absent.
- Owning mandate: JC; mathematical contract selected by supervising Daedalus under JC's technical delegation. JC retains constitutional and product veto.
- Architect/reviewer: Daedalus.
- Documentary executor: Halcyon Actual, Codex.
- Scope: Initial certified real-source admission correction proposal.
- Inspected Halcyon base: `f501d3d79398f0c5ba4e94d798a1c712f7dbf39e`, package `0.227.18-beta`.

This document proposes one coordinated subordinate source-domain correction. It does not amend the Constitution, adopt itself, authorize implementation, change an asset, activate a material profile, or admit public S3/native S4. The existing binding R-024/R-028 gates remain operative until attributable independent adoption. An ordinary local record of this draft is not adoption.

## Pre-Flight

- Objective: replace mandatory use of two sufficient input predicates with the architect-selected direct certificates below, retaining the old predicates as sufficient routes and preserving the evaluator, ABI, source ownership and output contracts.
- Standing objective: Run the unchanged original Vera assets through source-qualified Halcyon PBR, geometric shadows and HDR. This proposal supplies no importer or producer implementation. Consumer layout and asset identifiers are withheld.
- Role/delegation: Actual transcribes and checks the selected mathematics; Daedalus owns the proposed technical decision and independent review. No executor-selected alternative or implicit transition is permitted.
- Governing entry: unchanged Work Doctrine/PROJECT-ENTRY, supreme HAL-002/002A, adopted HAL-309, HAL-355/370, R-024/R-028 and independent R-025/026/027 boundaries. PM-000 was consulted; PM-022 remains a Proposed pathology record, not new design authority.
- Current status: the old private R-024–R-028 S2 units and recorded Metal numerical proofs apply to their qualified old inputs. They do not prove these new certificates, original-asset passage, a public source interface or native quality.
- Owned artifact: this single new proposal. All binding SPECs, Rust/tests, assets, manifests, Vera files and existing working results remain unchanged.
- Invariants: original source and immutable generations; all real roles and sampler semantics; nondegenerate geometry and mapped UV/signs; covered-centroid local frame; local GS before dual transforms; finite checked resources; complete target-key/front/Queue ownership.
- Forbidden: arbitrary threshold relaxation, JPEG/BLUE repair, present-invalid-to-absent conversion, fabricated directions/tangents, exact-unit assertions about rounded triples, changed shader/BRDF/ABI/output, public admission from this draft, or invented asset/GPU PASS.
- Reuse: current geometry, typed material/mip resources, controlled fragment, Context3D and retained target/Image owners. No renderer, producer service, registry or GPU subsystem is proposed.
- Verification: documentary source inspection and mathematical derivation only; read back the complete artifact, its hash and the exact attributable Git state. No Cargo/GPU test is run by this unit.
- Release/history: no version/changelog or release change; preserve unrelated work; no push, rewrite, external publication or downloaded assets.
- Closure: return this complete inactive candidate to Daedalus. Adoption, implementation authorization, new source/GPU qualification and S3/S4 are subsequent independent decisions; Actual starts none of them here.

## Halcyon Pre-Flight

- Governing/read: HAL-002/002A supreme; HAL-309 authority/evidence separation; HAL-355/370 and R-024/R-028 binding source and target contracts. The precise changed clauses and live owners are identified below.
- Widget policy: N/A. Interaction: none; no input, Focus, Capture, action, camera controller or Timeline change.
- FORBIDs: no source semantic authority in preparation, normal repair, false numeric/native proof, relaxed target identity or linked-G1 material admission.
- Existing mechanism: `PbrUnitDirection3D`, `PbrGeometrySource3D`, `MipChainSource3D`, real V1/V2 surface sampling and the existing material/HDR/Image writer.
- Reinvention: only source certificates and their checked association are proposed; shader formulas, vertex/uniform layouts and GPU execution owners are retained.
- Demo/example: N/A; no example, consumer or native application is changed.

## 1. Evidence, source boundaries and unchanged law

### 1.1 Binding inputs inspected

These hashes identify the exact affected normative sources at the base revision; they are not correctness or execution proofs.

| Binding input | SHA-256 | Operative evidence |
|---|---|---|
| R-024, `docs/specs/SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md` | `a0584071aff2eed69bddbc7048007f33fd8a2ab41c0bf3321e3bef5ced85b64a` | §7.1 lines190–196 mandates UNIT/.75 cones; §7.2 lines198–210 fixes covered centroid/local-first order; §8.2.2–8.2.4 lines266–304 fixes old lower bounds, BLUE and proof gates. |
| R-028, `docs/specs/SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md` | `62ac79ef649856e7d7a39f697449838e61285c32b09d9eaf20f28548e30afb4b` | §3 normal row line81; §6 lines182–202 mandates BLUE at all levels; §10 line272 rejects any lower BLUE; §11 case5 and §§13–15 repeat that source/proof premise. |
| HAL-370, `docs/specs/SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md` | `dad6469a2a96e1f9a38ab24c5c3c43ebcbc52bd267a029a74f6ef881230c7628` | §4 complete immutable source and independent revisions; §10 complete transaction/compatible last-good; §12 future proof. |

HAL-355 §3.8 includes color format in the complete compatibility key; §§11.4–11.5 preserve only a compatible original last-good and withdraw an incompatible front. Nothing in this proposal changes that distinction. HAL-370 §4.3 remains unlinked ordinary flat-only and refuses extended linked-G1 requests before mutation.

### 1.2 Live implementation inspected, without execution claims

All locations below refer to the pinned Halcyon base, not an assumed future implementation.

| Owner | Observed mechanism / precise limit |
|---|---|
| `src/three_d/geometry.rs:193–242` | `PbrUnitDirection3D::try_new` forms an outward-rounded f64 squared-length interval and requires it to contain1. This narrow arithmetic predicate does not establish that an arbitrary stored binary triple has exact squared length1. |
| `src/three_d/geometry.rs:379–490` | Role validation requires actual UVs; triangle validation enforces .75 normal and mapped tangent cones, UV determinant and seam signs; `pack` converts normal/tangent xyz to f32 in PbrVertex52. |
| `src/three_d/geometry.rs:493–533` | D-only expansion retains source triangle order and supplies the independent source-winding flat face normal. It must remain independent of shading-normal admission. |
| `src/three_d/pbr.rs:251–304,732–813` | Material factor/normal-scale/presence qualification; local centroid values; actual `frame` computes local GS, dual transforms, magnitude-safe normalization, normalized mapped q, double-sided reversal and unchanged BRDF. The existing `unit_nonzero` requires a proved nonzero argument; it supplies no replacement normal. |
| `src/three_d/mip_sampling.rs:144–217` | Immutable provenance/complete level checks and unconditional BLUE<128 rejection in supplied normal levels. |
| `src/three_d/mip_sampling.rs:743–750,864–955` | Fixed V2 shader composition and bounded source UV/helper/gradient qualification, respectively. Neither is a new normal certificate. |
| `src/three_d/raster.rs:2110–2124` | Material preparation uses packed source/view data and qualifies UVs before resource preparation. Certificate checking must join this existing transaction, not introduce a source callback. |

Nearest inspected regression owners include `src/tests/three_d_geometry.rs::r024_source52_pack_offsets_cones_uv_and_sign_are_distinct_from_legacy36`, `src/tests/three_d_raster.rs::r024_actual_controlled_brdf_f32_roughness_metals_grazing_and_guard_domain`, and `r028_actual_multiscale_explicit_levels_gradient_lod_six_min_independent_mag_and_addresses`. Their current old-domain assertions are source evidence here, not newly executed tests.

### 1.3 Attributable real-source findings and their limit

Daedalus reported the following observations from the separate Vera source owner. This documentary unit did not inspect the original image bytes, run the producer, change source assets or download replacements. Private source locations, asset identities, counts and exact measurements are withheld.

- The producer reported successful MikkTSpace 0.3.0 generation over the complete original primitive set and reported its actual material/role bindings and complete mip chains.
- The supplied original JPEG data included normal samples below the then-required BLUE128 threshold.
- The supplied source reported failures under the original normal and tangent cone conditions and nominal-unit checks across the six primitives. These failures do not establish a new certificate.

The separate feasibility work still owes complete numeric witnesses, failures and source bindings. A filename, one BLUE byte, MikkTSpace success or a rendered image does not establish the proposed frame/support inequalities.

The [Khronos glTF2.0 specification, §3.9.3](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#additional-textures) uses SHOULD NOT for normal blue values at or below0.5, alongside its normal encoding/normalization rules. That recommendation does not override Halcyon's currently mandatory BLUE gate. The [geometry recommendation](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#meshes) also names default MikkTSpace for missing tangents. Halcyon's selected producer boundary remains authoritative for its own admission.

## 2. Exact proposed source interpretation and certificate association

The SHALL clauses in §§2–6 are proposed replacement normative text, effective only upon explicit coordinated adoption. They grant no present admission.

### 2.1 Attributable source, directions and packing — G1/G3

Actual source POSITION, NORMAL, UV0, indices and proper node TRS SHALL remain attributable to their original accessor/primitive/corner identity. Missing TANGENT on a normal-mapped glTF primitive SHALL use the existing producer-owned default MikkTSpace route with actual per-corner vec4 output, exact signs and necessary seam splits. No tangent generation moves into Context3D, packing, preparation or the shader.

Each original direction SHALL be finite and nonzero. Direction semantics SHALL be declared as mathematical normalization `v*=v/|v|`, with the original raw source values/bits retained, including raw f32 when that is the original representation. The producer SHALL record the interpretation, MikkTSpace inputs/output correspondence, normalization/packing revision, outward error enclosure and actual final f32 packed triple. This is explicit interpretation of an authored direction, not a rewrite of its asset bytes or permission to invent missing normals. Zero/nonfinite directions refuse; no epsilon, component clamp or guessed unit tolerance makes them valid.

F64 normalization followed by f32 storage SHALL NOT be described as exact unit binary storage. Let `N_i,T_i` below denote the ACTUAL packed binary32 triples interpreted as exact real numbers. Qualification SHALL use those triples and their certified relation to the declared original directions. An old already-qualified source/generation retains its attributable interpretation; the correction SHALL NOT silently mutate its packed bytes or relabel it as newly certified. A changed interpretation/packing/certificate is captured as a complete immutable successor under the existing owners.

Every triangle SHALL retain a nondegenerate original face. Mapped triangles additionally require actual finite UV0, nonzero UV Jacobian, attributable geometric UV tangent, finished source tangents, and one exact `tangent.w` in `{−1,+1}` shared by its three corners after source seam splitting. Actual UVs remain required for any other present sampled role even when normal is absent. Proper finite positive placement, scale ratio<=64 and all original representability checks remain mandatory. No reflection, shear, triangle-in-pixel-center restriction or forced `Ni=N_face` is introduced.

### 2.2 Immutable certificate identity and checking

A certificate SHALL bind the exact original source/content revision, primitive and corner/index correspondence, declared direction interpretation, packed bytes, generator and certificate algorithm/revision, material/profile and relevant role generations. Its original source/packed error enclosures, witness directions, checked bounds, verification work/storage counts and deterministic certificate digest SHALL be immutable producer facts, mechanically checked by the existing admission owner.

A UNIT witness means an actual mathematical unit direction with a certified representation/normalization, not a rounded tuple asserted unit by equality or an unexplained tolerance. For example, an exactly defined normalization of a finite nonzero witness can be enclosed outward when checking inequalities. Every stored approximation/error in that representation participates in the lower-bound calculation. No public Rust type, serialized schema or shader parameter is selected by this mathematical notation.

The verifier SHALL check the bounds and complete association, not trust a Boolean validity flag, digest alone, maximum declared number or a few sampled pixels. The producer finds witnesses under its declared finite deterministic method; preparation verifies captured certificates and performs no semantic callback, runtime solver, mip generation or source repair. Arithmetic/work/storage overflow or exhausted existing policy is a capacity refusal before writes. Old/current/pending/in-flight source and certificate ownership remains charged and leased through the existing transaction.

## 3. Proposed geometric admission and complete ideal proof — G2/G3

### 3.1 Mapped triangle admission

The old UNIT normal/tangent cones, each with dot>=3/4 against the qualified orthogonal `N_face,T_uv`, remain a SUFFICIENT source proof. They are no longer a mandatory predicate for every admitted source. The direct route SHALL certify the following over each triangle's actual packed `N_0..N_2,T_0..T_2`:

```text
delta_F = 1/16
M_N >= max_i |N_i|, finite
M_T >= max_j |T_j|, finite
|b| = 1
lower_outward(b · (N_i × T_j)) >= delta_F  for EVERY i,j in {0,1,2}
```

All nine cross pairs are required, including `i!=j`. The chosen `b`, nine certified lower bounds, finite upper bounds and source/packed enclosures SHALL be part of the immutable producer certificate. A test only of the three per-vertex pairs, or a finite fragment grid, is insufficient. A conservative interval whose lower endpoint does not reach1/16 is not a certificate even if a rounded midpoint passes.

The old cone route may derive these packed lower bounds from its qualified unit/packing enclosures as in §3.4. It SHALL NOT reject a source solely for failing .75 if that source has the complete direct certificate and all other source/domain requirements. Failure to certify the direct route is an attributable unsupported/uncertified frame cause, not permission to reduce a present normal role to absence.

### 3.2 Independent covered-centroid proof and retained order

For each actually covered fragment, lawful clipping and the existing matched perspective-centroid qualifiers supply separately convex weights:

```text
a_i >= 0, sum_i a_i = 1
c_j >= 0, sum_j c_j = 1
n = sum_i a_i N_i
t = sum_j c_j T_j
```

No common centroid point or equality `a_i=c_i` is assumed. Bilinearity and the nine inequalities give:

```text
b · (n × t)
 = sum_i sum_j a_i c_j [b · (N_i × T_j)]
 >= delta_F * sum_i sum_j a_i c_j
 = delta_F
|n × t| >= delta_F
|n| <= M_N, |t| <= M_T
|n| >= delta_F/M_T > 0
|t| >= delta_F/M_N > 0
n·n >= (delta_F/M_T)^2 > 0
g = t - n*(n·t)/(n·n)
n·g = 0
|g| = |n × t|/|n| >= delta_F/M_N > 0
```

This is the direct ideal nondegeneracy theorem. `M_N,M_T` are necessarily positive because the cross lower bound is positive. It does not use exact-unit packed storage or an unproved same-weight interpolation.

LOCAL `g` SHALL still be formed before nonuniform transformation. For the original proper invertible model linear part L:

```text
n_world = L^-T n
g_world = L g
(L^-T n) · (L g) = n · g = 0
```

Invertibility preserves nonzero vectors. Qualified normalization therefore gives orthonormal world N/T and `B=sign*cross(N,T)`. The existing subsequent world correction is only the separately qualified floating-point correction, never a replacement for local GS. The original .75-cone angle proof and its3/32 ideal bound remain valid for that sufficient subdomain; `delta_F/M_N` is the certified general-route bound, not a claim that every new input has3/32.

The original world-first GS counterexample, exact local `g=(12/17,0,−3/17)`, dual-transform dot0 and rejected world-GS zero remain unchanged. Both original MSAA center-extrapolation witnesses also remain unchanged. Locations0/1/3/4 remain perspective-centroid, location2 UV0 perspective-center, with exact VS/FS match. Position/color convexity, alpha and receiver membership are unaffected. These proofs apply only to actually covered interpolation, not arbitrary helper or center-extrapolated frame values.

### 3.3 Genuinely absent normal role

Without a normal role there is no TBN, tangent, mapped UV-Jacobian or normal-texture proof obligation. Other present roles retain their real UV requirements. The old normal cone is sufficient, or a direct source-certified UNIT witness d SHALL satisfy:

```text
lower_outward(d · N_i) >= 1/16  for i=0,1,2
```

Then `d·n=sum_i a_i(d·N_i)>=1/16`, so `|n|>=1/16` and proper `L^-T` preserves nonzero. This is the exact absent-normal ideal proof. Dummy tangent/sign fields stay structurally unused; a present invalid map can never select this branch.

### 3.4 Formal preservation of the originally qualified domain

For the old ideal UNIT domain choose orthonormal `f=N_face`, `u=T_uv`, `b=f×u`, and `c=3/4`. In this preservation proof write `Nstar_i,Tstar_j` for the IDEAL UNIT source directions, distinct from the actual packed `N_i,T_j`. For any old source normal and tangent, including different corners, write `A=Nstar_i·f>=c`, `D=Tstar_j·u>=c`. Unit lengths imply:

```text
|Nstar_i·u| <= sqrt(1-A^2)
|Tstar_j·f| <= sqrt(1-D^2)
b · (Nstar_i × Tstar_j)
 = A*D - (Nstar_i·u)*(Tstar_j·f)
 >= A*D - sqrt(1-A^2)*sqrt(1-D^2)
 >= c^2 - (1-c^2)
 = 2*c^2 - 1
 = 1/8 > 1/16
```

Thus ALL nine ideal pairs of every originally qualified mapped triangle have positive slack; equal interpolation weights and per-corner orthogonality are unnecessary for this preservation argument. For absent normal, choosing `d=f` gives `d·Nstar_i>=3/4>1/16`.

Packing error must be included, not hidden by calling rounded data UNIT. For ideal unit vectors and componentwise round-to-nearest binary32 packing with gradual underflow, `u32=2^-24` gives a vector error bound `epsilon <= u32 + sqrt(3)*2^-150 < 2^-23`. Consequently:

```text
|b · (N_i × T_j) - b · (Nstar_i × Tstar_j)|
 <= epsilon_N + epsilon_T + epsilon_N*epsilon_T
1/8 - 2*epsilon - epsilon^2
 > 1/8 - 2^-22 - 2^-46
 > 1/16
```

The normal-only projection loses at most `epsilon_N`, retaining its margin as well. Any preceding source interpretation/f64 normalization or witness-representation error SHALL be included through its actual outward enclosure; the final nine inequalities are checked on the actual packed triples. The old interval-containing1 constructor is not a substitute for that enclosure or proof of exact unit storage. Old supported source meaning is retained without editing its asset; unqualified numerical assumptions are not grandfathered into new GPU claims. Backend flush/interpolation behavior belongs to §5, not this source-packing theorem.

As an ideal strict-extension example, take f=+Z, u=+X and constant `Nstar_i=(1,0,1)/sqrt(2)`, `Tstar_i=(1,0,−1)/sqrt(2)`, signs+1. Both old cone dots are `1/sqrt(2)<3/4`, but b=+Y gives every ideal cross-pair projection1. Actual packed triples still require their outward certificate. This is a mathematical example, not a Vera asset result or executed test.

## 4. Proposed normal-sample admission and complete ideal proof — N1/N2

### 4.1 Unchanged role, chain and scale semantics

Normal maps SHALL remain original numeric Rgba8Unorm RGB, signed OpenGL+Y. Alpha remains unused downstream. For stored bytes `(R,G,B)` and the original finite material normal scale `s in [−1024,1024]`, define the exact ideal scaled texel vector:

```text
q_k(s) = (s*(2R/255-1), s*(2G/255-1), 2B/255-1)
```

R-028's recursive area weights over the PREVIOUS STORED level, unnormalized signed component FIRST MOMENTS, numeric unused-alpha average and nearest-ties-even reencoding SHALL remain unchanged. No parent or child normalization, normal-scale baking, BLUE clamp, JPEG edit, role deletion, variance correction or roughness compensation is permitted. All provided levels still obey their complete source/format/dimension/derivation law. V1 remains one-level; V2 retains its explicit chain/sampler family and all six MIN policies with independent MAG/U/V and anisotropy1.

### 4.2 Exhaustive finite filtering supports

For the exact captured source chain and sampler, let `S(u,v,lambda,mode)` contain the distinct stored texels that can contribute to its ideal normal sample. A nearest support has one texel; bilinear has at most four; linear interpolation of adjacent mip samples has at most eight. Nearest-with-mip-linear may have two. Degenerate1-wide/1-high levels and address aliases can reduce these counts. Only the authored MIN/MAG and admitted LOD range participate: no-mip uses base level, while a mip MIN still requires the entire chain and last valid level access.

The complete family SHALL include ALL reachable supports for arbitrary qualified UVs and footprints, not only observed vertices/fragments, a particular camera ROI or one LOD. It includes negative/boundary UVs, ClampToEdge tails, Repeat/MirrorRepeat seams, nearest boundaries, bilinear neighbors, adjacent-level transitions/endpoints and the original scale. Trilinear supports use the SAME UV at the adjacent levels; no nonadjacent mip or assumed shared texel-grid alignment replaces that rule. Exact boundary cases and all allowed contributing neighbors must be covered.

This family is finite. One exhaustive construction partitions each addressed UV axis at the participating level(s)' nearest-cell or bilinear-neighbor boundaries and their exact endpoint cases, using the joint partition for adjacent levels. Clamp tails are constant; Repeat is periodic; MirrorRepeat is periodic with reflected cells. On each resulting region/boundary the distinct contributor set is fixed. Cartesian products of those finite axis regions, the reachable base/level/adjacent-level selections and their endpoints enumerate the family. The certificate SHALL record a deterministic complete coverage derivation and checked counts; sampling a finite UV grid is not such a derivation.

### 4.3 Support certificate and proof

The all-level BLUE>=128 predicate remains a SUFFICIENT fast proof. Otherwise each support S in the complete family SHALL have a source-qualified UNIT separator `h_S` such that:

```text
delta_Q = 1/510
lower_outward(h_S · q_k(s)) >= delta_Q  for EVERY k in S
```

Different supports may have different witnesses. They are CPU certificate facts, not per-pixel GPU data or a new binding. The captured chain/sampler/material normal-scale association, support coverage, witness representation/error, outward lower bounds, deterministic work/digest and any failed mip/cell/neighbor SHALL be attributable. Changing a sampler, reachable level content, normal scale or other relevant identity invalidates the corresponding certificate even if image bytes happen to match. Completeness and actual inequalities are independently checked before writes.

For the ideal sample, numeric decode, X/Y scale and filtering are affine. With the actual ideal support weights `w_k>=0`, `sum w_k=1`:

```text
q_sample(s) = sum_(k in S) w_k*q_k(s)
h_S · q_sample(s) >= sum_k w_k*delta_Q = delta_Q
|q_sample(s)| >= delta_Q > 0
```

This applies to within-level and adjacent-level interpolation. It does not require the generator's unquantized history: the checked `q_k` are decoded from the ACTUAL supplied stored levels, including their rounding. The shader still samples first, scales only X/Y, normalizes q and applies the original orthonormal world TBN. An orthonormal frame maps a nonzero vector to a nonzero vector; double-sided reversal afterward preserves nonzero. No GPU witness upload, per-sample shader invocation, fallback or alternate evaluator follows.

### 4.4 Preservation, strict extension and exact refusal witnesses

For the original eligible all-level BLUE>=128 domain, every decoded texel has `q_k.z>=1/255`, unaffected by normal scale. For EVERY possible support choose `h_S=+Z`. Then `h_S·q_k>=1/255>1/510`, regardless of MIN/MAG/address, NPOT boundaries or X/Y cancellation. The old first-moment/monotone-rounding proof continues to preserve BLUE>=128 recursively. Thus every originally qualified chain/sampler/scale remains within the proposed source domain with positive slack; its generation and sampling recipe do not change.

BLUE<128 is no longer an automatic global rejection when the complete direct certificate succeeds. For example, a constant stored normal `(255,128,127)` at scale1 has `q=(1,1/255,−1/255)`; `h=+X` gives projection1 in every support. No byte is changed. This ideal example establishes possible strict extension, not passage of either reported JPEG.

A single negative-blue texel is neither an automatic success nor a complete failure certificate. Conversely, at scale0 a support containing BLUE127 and BLUE128 has vectors `(0,0,−1/255)` and `(0,0,+1/255)`. No UNIT h can give both positive projection1/510; an equal mixture is zero. Such a support refuses unless a different valid captured source/sampler association removes that support lawfully. The engine may not silently change the source, scale, sampler or role to make it pass.

## 5. Numerical implementation and actual GPU gates — N3

The preceding results are IDEAL source theorems. No f32/Naga25.0.1/wgpu25.0.2/Metal result is established by them or by this draft. In particular, f64 arithmetic and outward source bounds do not prove backend interpolation, sampling precision, helper-lane execution or the actual `unit_nonzero` instruction sequence.

Before corresponding public S3 admission, a separately authorized complete implementation SHALL establish deterministic finite outward bounds through source normalization/packing, clipping/interpolation, scalar dot/divide/subtract operations, packed model matrices and dual transforms, max-component normalization/inverse square root, normal decode/filter/scale, world-frame numerical correction, mapped-normal arithmetic and the unchanged evaluator. FMA/separate operations, underflow/flush behavior and actual format/filter/derivative rules must be covered or that capability remains unqualified. Source certificates and existing UV/helper bounds cannot silently substitute for each other.

Useful required margin obligations, with errors DERIVED from the actual operation/backend enclosures rather than selected epsilons, are below. `norm(v)` denotes the Euclidean vector norm.

| Stage | Ideal lower bound and required numerical qualification |
|---|---|
| Interpolated mapped normal/tangent | `norm(n)>=delta_F/M_T`, `norm(t)>=delta_F/M_N`. Bound actual interpolation error and exclude zero/nonfinite results before every dependent operation. |
| Cross/frame conditioning | An interpolation perturbation satisfies `norm(Delta(n×t)) <= M_T*epsilon_n + M_N*epsilon_t + epsilon_n*epsilon_t`; cross arithmetic adds its own bound if used in checking. This alone does NOT prove the shader's computed GS. |
| Actual local GS | Propagate enclosures through the actual `dot(n,n)`, `dot(n,t)`, division, product and subtraction; its denominator must remain positive and finite. If total vector error is `epsilon_g`, require `epsilon_g < delta_F/M_N` and a finite nonzero actual g enclosure. |
| Absent-normal path | The direct d route gives `norm(n)>=1/16`; the old cone can give its stronger bound. Qualify the actual inverse-transpose and normalization on that route without touching tangent/default normal data. |
| Dual transforms | Ideal lower bounds follow from positive singular minima of the actual qualified proper transforms. Ratio<=64 alone does not bound absolute scale, coefficient packing or dot overflow; all original matrix representability checks and actual arithmetic/error bounds remain required. |
| Scaled sampled normal | `norm(q)>=delta_Q`; also `norm(q)<=sqrt(2*s^2+1)<=sqrt(2097153)`. Actual decode/filter/scale error must be bounded AFTER original normal scale and be strictly below the certified nonzero margin. |
| Normalizing sampled q | For a perturbation `norm(e)<=epsilon_Q<delta_Q`, exact normalization changes direction by at most `2*epsilon_Q/(delta_Q-epsilon_Q)`; the actual magnitude-safe normalization/inverse-sqrt error is an additional obligation. |
| Actual mapped frame/output | Qualify computed N/T/B and the existing numerical orthogonality correction; propagate their errors together with normalized-q and mapped multiply/add/normalization errors. Ideal orthonormal mapping of unit q has length1, but actual operations must still exclude zero/nonfinite results. |

The original old-route3/32 and BLUE128 regressions remain required. They do not establish the general-route bounds. Conversely R-028's color sampling tolerance .03, temporal p95<=.05, average error or a finite set of pixels cannot prove a pointwise normal margin1/510. A format/filter precision claim must have an applicable deterministic bound and real pinned execution; no tolerance is inherited by analogy.

Required actual executions include N1 AND4, observed partial/center-outside coverage, independently interpolated local N/T, lawful clipping and helper lanes, nonuniform positive scale through64, both sidedness branches, original source samplers/boundaries/adjacent levels, and genuine absent normal. The actual production controlled material path through R-025/R-026 when present, R-027 scene/tone/FP16 final and ordinary Image must be used. An isolated CPU certificate, substituted test shader or one sampled asset image cannot close these gates.

If a source certificate cannot be proved, admission refuses under its actual source cause. If an ideal certificate exists but actual f32/backend qualification cannot establish the required margins, the numeric/capability gate remains blocked BEFORE writes/publication. No new normal, epsilon, positive-Z clamp, role removal, output sanitize or fragment-to-CPU synchronous error is authorized.

## 6. Exact refusal, transaction and dependent-owner obligations

These are cause categories, not new public enum or API spellings.

| Condition | Proposed outcome |
|---|---|
| Zero/nonfinite original direction, degenerate face, required UV/sign/tangent/provenance missing | Original attributable source/geometry refusal; no fabricated normal or Mikk success. |
| Failed old cone but complete valid G2/G3 direct proof | Do not refuse solely for the old cone; retain every other qualification and numerical gate. |
| Missing/malformed/mismatched or stale certificate/source/packed association | Certificate/provenance refusal distinct from genuine optional absence. |
| Any of nine mapped lower bounds or any absent-normal projection not certified | Uncertified frame refusal with primitive/pair/witness/enclosure evidence. |
| BLUE below128 and no complete valid N2 support proof | Uncertified normal-sampling refusal with mip/cell/address/neighbor cause; never patched or disguised as absence. |
| Omitted reachable support, wrong MIN/MAG/wrap/LOD/scale association or mixed levels | Incomplete/mismatched sample certificate refusal. |
| Unproved actual arithmetic/Device margin or overflow/unknown precision behavior | Numeric/capability refusal; no source-only claim of GPU safety. |
| Checked work, metadata, source, upload/residency or retained-generation budget exhausted | Existing typed capacity refusal before partial work/commit; no shortened certificate or quality downgrade. |
| Candidate fails with fully compatible committed target | Preserve the ORIGINAL whole compatible source/front and its actual failed-request status. |
| Any complete target-key mismatch, inactivity, retirement or terminal lifetime | Original withdrawal/retirement; no cross-format last-good exception. |

Certificates SHALL be captured in the existing immutable source/resource association, not a second registry or semantic render owner. Source, packed data, material/normal scale, sampler and certificate generations must agree. Changed dependencies require their existing structural/material/complete-extension successors and finite leases; no numeric equality is invented between independently versioned D/E/G/HDR components. Warm unchanged input reuses verified captured facts without per-frame certificate search, source scan, upload or shader churn. Unselected/absent paths create no certificate work beyond necessary existing lifetime retirement.

| Dependent owner | Preserved algorithm / exact new proof implication |
|---|---|
| HAL-355/370 | Same Context/Device/Queue, immutable typed generations, full current target key and source/front truth. Account finite certificate verification/retention under existing policy. Unlinked-only admission and linked-G1 refusal stay exact. |
| R-024 | Same role factors/channels, Material64, PBR52, five original qualifiers, local-first frame, .045/GGX/Smith/Schlick, Opaque/Mask and double-sided behavior. Broader source normals require the new pointwise numerical frame/sample proof, not a BRDF change. |
| R-025 | Source-winding geometric face and D-only12-byte/flat5 stream, metric lights/shadow depth and9 Boolean PCF unchanged. Shading N is still independent of geometric receiver bias. Requalify affected source generations and actual direct response/bounds; no stale shadow association or new bias/kernel. |
| R-026 | World E assets/G lobes, bindings and evaluator unchanged. A changed interpreted shading-normal/material/geometry dependency must satisfy the producer's existing G currentness/transport contract; no coefficient relabel, automatic rebake or implicit E/G. Reuse only genuinely unchanged dependencies under that owner. |
| R-027 | Complete finite nonnegative<=60000 radiance certificate still covers the actual new complete source. Unit-domain BRDF algebra alone does not certify the whole scene. Per-sample tone, FP16 final, coverage, Image and deferred custody unchanged. |
| R-028 | Same exact stored-parent chain, color/alpha/normal first moments, all6 MIN, independent MAG/U/V, pre-branch/pre-discard gradients and immutable bytes. Existing color temporal/performance evidence is not a new pointwise normal/backend certificate. |
| HAL-263A/266A/295A | Same actual target metrics, single publication/registered final Image and Queue-safe generations. Neither a source certificate nor a retained texture grants current sampling eligibility. |

## 7. Complete operative integration matrix — proposed replacements only

Line references identify the current binding inputs in §1.1. Adoption must apply the coordinated changes together; leaving a repeated mandatory cone/BLUE statement behind would preserve a contradiction. Historical receipts and old-domain examples stay historical. Unlisted equations, ABI fields, roles, source duties and owner algorithms remain unchanged.

| Existing operative location | Exact proposed replacement / insertion |
|---|---|
| R-024 §7.1 lines192–196 | Replace the globally mandatory UNIT/.75 normal/tangent predicates with §§2.1,3.1,3.3 and3.4 of this proposal. Keep real face, mapped UV Jacobian/tangent/sign, proper positive scale<=64 and all existing representability/provenance duties. |
| R-024 §7.2 line202 and mapped/absent evaluation lines206–210 | Interpret Ni/Ti as the actual finitely packed certified vectors under §2.1; retain independent covered-centroid weights and EXACT local GS/dual-transform/mapping sequence. Replace only “normal cone remains mandatory” with the absent-normal alternatives in §3.3. No common-point or helper success claim is added. |
| R-024 §7.3 lines214–218 | Keep producer-owned default MikkTSpace and all version/input/output/seam/work evidence. Replace “including signs/cones” with “including exact signs and the accepted source/packed frame certificate”; no current asset or generator conformance is inferred. |
| R-024 §8.2.2 proof paragraphs lines268–274 | Install §§3.1–3.4 as the general direct theorem and explicit sufficient old subdomain. Keep the original world-first GS witness lines276–278 and both §8.2.2.1 center witnesses lines282–288 VERBATIM; their old ideal lower bounds retain their stated subdomain. |
| R-024 §8.2.3 source paragraph line292 | Replace universal BLUE rejection with §4, restricted to V1's single level and original nearest/linear/address semantics. V2 applies the same theorem to R-028's actual complete chain. Preserve original scale range, numeric encoding, sample-then-scale order and all total-arithmetic/no-repair rules. |
| R-024 §8.2.3 ideal guard premise line296 | Replace the cone/positive-Z-only premise with certified actual-packed G2/G3 and N2 (or their sufficient old routes), under the same actually COVERED-centroid premise and §5 numerical gate. No new guard/fallback or public implementation status is adopted. |
| R-024 §8.2.4 lines300–304 | Use the general-route bounds in §3 and numerical obligations in §5. .75 and128 remain fixed sufficient-route constants, not globally necessary predicates;1/16 and1/510 are the selected direct margins. Keep64,1024,.045, BRDF and stage boundaries exact. Replace no historical proof receipt with new execution claims. |
| R-024 §8.4.3 lines366,372, source-proof references only | Where “source cones” denotes mandatory admission, read “accepted source/packed frame certificate, including the sufficient cone route.” D face-normal derivation, streams/attributes/varyings, all byte offsets/groups and actual Device proof stay unchanged. |
| R-024 §9 refusal row line383 | Replace mandatory cone/normal-texture eligibility wording with §6's exact frame/support certificate causes; retain all identity, UV, scale, capacity, no-partial-front and compatible/incompatible target outcomes. |
| R-024 §11 INV-R-024-BASIS line425 | Replace with: “All PBR triangles have the accepted source/packed normal certificate; mapped triangles additionally have the complete nine-pair frame and UV/sign/producer certificate or its sufficient old cone derivation, independently convex covered-centroid local interpolation, local GS and proper dual transforms, with separately qualified numerical margins.” Existing paired prohibitions remain, including absence bypass and no guessed basis. |
| R-024 §11 INV/FORBID COMPLETE, CHANNELS, BOUNDS, FRONT and PROOF | Add §§2.2,5,6's immutable association, actual normal interpretation, finite certificate cost and stage-truth obligations without weakening any existing prohibition. No source certificate is a shader uniform or completed GPU proof. |
| R-024 §12 row464 and concluding source-certificate description line482 | Replace mandatory all-PBR cone/mapped blue wording with the coordinated G2/G3/N2 alternatives and old-route preservation proof. Preserve the entire parent/ABI/producer/source boundary matrix. |
| R-024 §13 D0 | Keep exact ABI/Naga/interstage/absence proof and add that certificate records are CPU source facts, never additional shader inputs. Old private S2 evidence does not prove the new admission. |
| R-024 §13 D3/D4 lines491–492 | Require §8's future source/packed/support/real-Device oracles below. Test both old3/32/BLUE route and new certified lower bounds. BLUE127 or cone<.75 alone is no longer a complete refusal oracle; absent/failed certificates and actual numerical failures still refuse. Keep the original world-GS and actual N4 centroid witnesses. |
| R-024 §13 D5–D9 and §14 | Preserve Mask/AO/emission, complete target/resource/baseline/native tests, but bind new certificate/interpretation generations where relevant. Record prospective adoption and a separately authorized new S2 source/GPU unit; public S3/native S4 stay closed. No importer or real asset is made supported by text. |
| R-028 §3 normal row line81 | Replace its globally mandatory all-level BLUE phrase with “component first moments and the accepted complete support certificate; all-level BLUE>=128 is a sufficient fast proof.” All other row semantics and identity fields remain. |
| R-028 §6 lines182–202 | Replace with §4's unchanged generator plus complete support family/certificate/proof and §5 gate. Retain the old positive-Z induction as the sufficient subdomain and preserve every variance/roughness/normal-scale limitation. |
| R-028 §10 refusal row line272 | Replace with: “Neither sufficient all-level BLUE proof nor complete valid direct support certificate, or changed/unqualified generation/scale/sampler association: attributable normal-sampling/profile refusal; no source, normalization, filter or fallback repair.” Other refusal categories remain exact. |
| R-028 §11 case5 line294 | Retain its positive-Z example as the sufficient fast route; add the constant BLUE127 and opposite-sign support examples in §4.4 and certificate-boundary/coverage cases in §8. No actual JPEG PASS or executable result is implied. All other worked cases, including exact multiscale bytes, remain unchanged. |
| R-028 §12.1–12.4 | Keep all numeric ROI/error,120-frame, native and genuine timing thresholds unchanged. Add §5's pointwise normal proof as a distinct prerequisite where the new route is claimed. Old color-quality/performance results cannot discharge it. |
| R-028 §13 INV-R028-NORMAL line406 | Replace with: “Every supplied level preserves the exact unnormalized stored-parent first-moment generation, and each reachable captured sampler support has the accepted post-scale nonzero certificate; all-level BLUE>=128 is sufficient. Original scale and qualified world TBN remain exact.” Keep its paired no-normalization/scale-baking/fallback/roughness prohibitions. |
| R-028 §13 FORBID-R028-PROFILE line389 | Replace with: “No automatic migration, BRDF/roughness rewrite, implementation-selected deviation from the adopted source-certificate policy, or feature adoption from a Draft.” The only changed source policy is the explicit attributable coordinated correction in this proposal; an implementation cannot invent another. |
| R-028 §13 SOURCE, GRADIENT, LEASES, BUDGET, TRANSACTION, ABSENCE, PROOF | Add exact certificate/source/sampler/scale/generation/work association and §5 pointwise gate; all existing source, gradient, front, no-use and proof prohibitions remain. |
| R-028 §14 row450 and §§14–15 dependencies/gates | Replace claims of mandatory preserved positive-Z/cone admission with this coordinated sufficient/direct distinction. Keep V1 single-level versus V2 chain semantics, same ABI/evaluator and all independent R-025/026/027/parent authority. Add the new source/numerical obligations and qualified scope in §8. |
| HAL-370 §4.1/§4.2 | Add §2.2's exact original/packed/frame/support/normal-scale certificate association to complete source intent, with existing independent structural/model/view/extension/D/E/G identities and no alias/relabel. No new public API or linked-G1 tuple is admitted. |
| HAL-370 §10 | Add bounded verification of the captured certificates and actual numerical qualification before writes; keep current target/full-key/Queue/whole-front/absence law. A failed certificate never edits source/role or revives an incompatible front. |
| HAL-370 §12 | Add §8's separately scoped source/packed/f32/Device/producer proof requirements. The current old private S2 record remains limited to its tested old supported domain. Adoption supplies no new S2 authorization or S3/S4 acceptance. |

## 8. Future proof ownership, exact oracles and adoption gate

No entry in this table is executed by this documentary task.

| Gate | Required falsifiable evidence | Future owner |
|---|---|---|
| Original source and declared normalization | Original accessor/raw f32 bits, node TRS/indices/UV, nonzero finite direction interpretation, exact raw→declared→packed enclosures; rounded nominal-unit fixtures must not require an invented equality/tolerance. Zero/nonfinite refuses without a fabricated normal. | The original Vera source owner under a separate task; Halcyon `src/tests/three_d_geometry.rs` for checked ingress/packing. |
| MikkTSpace/corner correspondence | Actual generator version, inputs/output,all reported original corners independently audited where claimed, exact signs/seams and original triangle identity; no inference from successful generation alone. | The original Vera producer and its own real-source feasibility report; Halcyon geometry owner checks finished qualified data only. |
| Frame preservation and extension | Reproduce the original cone proof and old packing slack, all9 lower bounds, independently different N/T weights, normal-only d case and a genuine below-.75 certified example. Reject omitted off-diagonal pair, mismatched packed bytes, stale witness or opposite frames; preserve the old world-GS zero oracle. | `src/tests/three_d_geometry.rs`; future certificate checker owner under a separate implementation grant. |
| Complete support enumeration | Exact reachable base/mip/adjacent-level supports for each6-way MIN and independent MAG/U/V, including NPOT1×N, negative coordinates, wrap/reflection/clamp boundaries and endpoints. Missing one reachable neighbor/support is a refusal, not a quality approximation. | Vera producer source tests and Halcyon `three_d_raster.rs`/nearest source owner under a separate grant. |
| Normal preservation and extension | Original all-level BLUE128 proof; unchanged stored-parent generation; constant BLUE127/+X certificate and opposite signed-Z scale0 refusal; actual packed scales at0/negative/±1024; changed scale/sampler/level invalidates old certificate. Exact1/16 and1/510 boundaries must use outward lower bounds, not rounded acceptance. | Original Vera producer source tests; Halcyon `three_d_geometry.rs`, `three_d_raster.rs`. |
| Actual pointwise f32/Device | Pinned Naga25.0.1/wgpu25.0.2 and actual selected adapter/backend; all stage margins in §5, helper/clip/centroid coverage, direct normalized source and actual production surface/frame. Execute both N1/N4 with below-cone/negative-BLUE certified fixtures and old-route regressions. Source-only arithmetic does not count as a GPU test. | Halcyon `src/tests/three_d_raster.rs`, `three_d_viewport.rs`, existing backend/appearance owners when mechanically required by the separately bounded implementation. |
| Real assets | For each original primitive/material: all triangle certificates, complete source-identified chain/sampler/scale support cover, min bounds, counts/work/digest and exact failed witnesses. An old failure number or one pixel cannot prove a new PASS. Retain the original assets unchanged. | Separate Vera original-source feasibility work. Its results require independent review. |
| Complete target/output and lifetime | Actual qualified source tuple→PBR/direct/E/G if present→R-027 scene/tone/FP16→ordinary Image at N1/N4; same-key original last-good versus full-key withdrawal, generations, budgets, warm/no-use and Queue-safe custody. Requalify dependent G/radiance facts without changing their algorithms. | Halcyon `src/tests/three_d_viewport.rs` and existing resource owners, under separate engineering authorization. |
| Public/native/quality/performance | Real producer acceptance, safely admitted complete public source API, selected-backend proof, unchanged R-028 §12 metrics, real native App::run on the original scene and JC observation. Headless source certificates or old sampling-only timing do not close these stages. | Separate Daedalus/JC decisions and owning consumer/native tasks. |

Adoption requires Daedalus's independent mathematical/source review and attributable coordinated S1 decision under JC delegation, with JC veto retained. Only then may a separate exact S2 unit implement the selected certificate admission and complete corresponding real source/f32/GPU proof. Existing accepted old-domain private S2 evidence remains historical evidence over those inputs; it is not broadened by this draft, a feasibility report, compilation or later source admission alone.

S3 public capability, real producer/source acceptance, native App::run/subjective quality and S4 performance remain separately gated. If any actual asset or backend cannot satisfy the selected direct law, return its exact source/witness/margin cause to Daedalus; no executor substitution or further threshold change is authorized.

## 9. Documentary verification and disposition

Only this proposal is authored. Existing binding documents and all runtime/test/asset bytes remain protected. The document contains proposed replacement bodies, a complete old-domain ideal preservation proof, explicit actual-packed/numerical limits, source evidence attribution, exhaustive support obligations and exact affected-section mapping. It claims no new executable test or asset outcome.

Required documentary commands, through the ordinary Grip proxy:

```text
ws halcyon
read docs/proposals/halcyon-r024-r028-certified-real-source-admission-2026-11-01.md
read docs/proposals/halcyon-r024-r028-certified-real-source-admission-2026-11-01.md hash
state git
```

Read back every continuation if the artifact output is bounded. Inspect the attributable one-file change and unchanged binding disposition. No Cargo, GPU, producer or asset test belongs to this documentary verification. Report the exact proposal hash/base/source references to current Daedalus and await independent review; no implementation or successor follows automatically.

**Final disposition: DRAFT / PROPOSED / INACTIVE / NOT BINDING; independent adoption PENDING.**
