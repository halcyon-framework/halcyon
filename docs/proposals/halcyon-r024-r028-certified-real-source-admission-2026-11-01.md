# R-024/R-028 Certified Real-Source Admission — Coordinated S1 Revision 02

**Status: DRAFT / PROPOSED / INACTIVE / NOT BINDING.**

- Date: 2026-11-01.
- Authority axis: draft-intent. Implementation axis for this correction: absent.
- Owning mandate: JC; mathematical contract selected by supervising Daedalus under JC's technical delegation. JC retains constitutional and product veto.
- Architect/reviewer: Daedalus.
- Documentary executor: Halcyon Actual, Codex.
- Scope: Certified real-source admission, Revision 02.
- Inspected Halcyon base: `95dc97b5b50b340cecf74688682c041fe9195b6f`, package `0.227.18-beta`.
- Superseded inactive candidate: SHA-256 `8b37dc1f8024ba147b07021d143ec8876d2efdac8b312ae7639db5fca67e0487`. Its mandatory arbitrary-texel hull and smooth-frame-only eligibility are replaced throughout this document, not retained as additional universal gates.

This document proposes one coordinated subordinate source-domain correction. It does not amend the Constitution, adopt itself, authorize implementation, change an asset, activate a material profile, or admit public S3/native S4. The existing binding R-024/R-028 gates remain operative until attributable independent adoption. An ordinary local record of this draft is not adoption.

## Pre-Flight

- Objective: specify the three architect-selected mapped source-frame modes and exact correlated common-UV normal certificate, retaining the old sufficient domain and preserving the evaluator, ABI, original assets, source ownership and output contracts.
- Standing objective: Run the unchanged original Vera assets through source-qualified Halcyon PBR, geometric shadows and HDR. This proposal supplies no importer or producer implementation. Consumer layout and asset identifiers are withheld.
- Role/delegation: Actual transcribes and checks the selected mathematics; Daedalus owns the proposed technical decision and independent review. No executor-selected alternative or implicit transition is permitted.
- Governing entry: current Work Doctrine/PROJECT-ENTRY, supreme HAL-002/002A, adopted HAL-309, PM-000 and applicable PM-004/006, HAL-355/370, R-024/R-028 and independent R-025/026/027 boundaries. A pathology record supplies evidence, not authority to activate this draft.
- Current status: the old private R-024–R-028 S2 units and recorded Metal numerical proofs apply to their qualified old inputs. They do not prove these new certificates, original-asset passage, a public source interface or native quality.
- Owned artifact: revision of this single existing proposal. All binding SPECs, Rust/tests, assets, manifests, Vera files and existing working results remain unchanged.
- Invariants: original source and immutable generations; all real roles and sampler semantics; nondegenerate geometry and mapped UV/signs; covered-centroid local frame; local GS before dual transforms; finite checked resources; complete target-key/front/Queue ownership.
- Forbidden: arbitrary threshold relaxation, JPEG/BLUE repair, present-invalid-to-absent conversion, renderer-invented directions/tangents, concealment of derived shading as original Mikk shading, exact-unit assertions about rounded triples, changed shader/BRDF/ABI/output, public admission from this draft, or invented asset/GPU PASS.
- Reuse: current geometry, typed material/mip resources, controlled fragment, Context3D and retained target/Image owners. No renderer, producer service, registry or GPU subsystem is proposed.
- Verification: documentary source inspection, mathematical derivation, complete altered-clause readback, proposal hash, one-file diff and required health summary. No executable test, producer run or GPU measurement is performed by this unit.
- Release/history: no version/changelog or release change; preserve unrelated work; no push, rewrite, external publication or downloaded assets.
- Closure: return this complete inactive candidate to Daedalus. Adoption, implementation authorization, new source/GPU qualification and S3/S4 are subsequent independent decisions; Actual starts none of them here.

## Halcyon Pre-Flight

- Governing/read: HAL-002/002A supreme; HAL-309 authority/evidence separation; HAL-355/370 and R-024/R-028 binding source and target contracts. The precise changed clauses and live owners are identified below.
- Widget policy: N/A. Interaction: none; no input, Focus, Capture, action, camera controller or Timeline change.
- FORBIDs: no source semantic authority in preparation, normal repair, false numeric/native proof, relaxed target identity or linked-G1 material admission.
- Existing mechanism: `PbrUnitDirection3D`, `PbrGeometrySource3D`, `MipChainSource3D`, real V1/V2 surface sampling and the existing material/HDR/Image writer.
- Reinvention: explicit producer-owned frame interpretation and source certificates only; shader formulas, vertex/uniform layouts and GPU execution owners are retained.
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

Daedalus supplied the following original-source findings for Revision 02. This documentary unit did not open or change the Vera checkout, download assets, rerun the producer or inspect original image bytes. The Vera producer, original assets and native V1 scene were reported unchanged. Private source locations, fixture identities and exact source measurements are withheld.

| Supplied source finding | Exact scope and consequence |
|---|---|
| Complete original source | The report covered signed default MikkTSpace 0.3.0 corners, all four actual normal roles and the correct complete stored-parent first-moment chains. Successful generation alone cannot prove nondegeneracy. |
| Direct nine-pair frame certificate | The supplied report found six exceptions in the complete original triangle set. The revised contract retains checked smooth eligibility for qualifying triangles and introduces a separately declared geometric mode for the proven singular-frame case. |
| Six original smooth-frame singularities | For EACH of the six triangles, the source-bound interval analysis establishes EXISTENCE of independently convex normal/tangent weights giving nonzero parallel or antiparallel n,t. It does not assert that all weights are singular. Both original binary32 and normalized-then-packed variants were examined. A universal strictly positive original-frame GS bound over that permitted independent-weight domain is therefore unavailable. |
| Illustrative witness | The supplied analysis reported small cross residuals at specific weights. Its source-bound reasoning is the evidence. A tiny rounded residual alone does not prove exact zero. The actual weights and residuals are withheld. |
| Spatial and Device limitation | The illustrated weights represent distinct evaluation locations. No simultaneous real Metal fragment occurrence is claimed. Distinct centroid varyings cannot be assumed to share one evaluation point. The contract must remain valid on its independently convex domain. |
| Five previous arbitrary-eight-texel hull failures | For the actual common UV at adjacent levels and the original sampler and scale, the supplied correlated-domain analysis certified nonzero responses with no unresolved boxes. Every reported outward norm lower bound exceeded 1/510. The private input configuration and measured lower bounds are withheld. |
| Other normal supports and original bytes | The other real supports retain their existing +Z or sufficient raw-hull success. All four actual roles were reported numerically qualified in the source analysis, including original normal bytes below BLUE128. No JPEG, level byte, scale, sampler or role was repaired. |

The earlier cone and nominal-unit failures remain historical evidence. They do not establish new eligibility or authorize a shader fallback. The new source findings distinguish a genuine original smooth-frame singularity from an overconservative normal-filter hull.

This is attributable independent SOURCE feasibility evidence, not an executor-run result, a completed geometric-frame output buffer, accepted certificate ingestion, or new f32/Metal proof. Future admission must retain the actual per-triangle mode/packed certificate and per-cell witness/coverage records defined below. A reported norm bound alone does not substitute for checking the chosen cell's separator inequalities and complete association.

The [Khronos glTF2.0 specification, §3.9.3](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#additional-textures) recommends avoiding normal blue at or below0.5 and defines numeric decoding, X/Y scale and normalization. This does not override Halcyon's current binding BLUE rule. [WGSL §13.3.1.4](https://gpuweb.github.io/gpuweb/wgsl/#interpolation) defines centroid sampling and matching interstage properties; it is not executable proof for pinned Naga25/wgpu25/Metal or a promise of one common point across distinct varyings.

## 2. Exact proposed source interpretation and certificate association

The SHALL clauses in §§2–6 are proposed replacement normative text, effective only upon explicit coordinated adoption. They grant no present admission.

### 2.1 Original data, declared rendering frame and local authoring space

Actual source POSITION, NORMAL, UV0, indices and proper node TRS SHALL remain attributable to their original accessor/primitive/corner identity. Missing TANGENT on a normal-mapped glTF primitive SHALL use the existing producer-owned default MikkTSpace route with actual per-corner vec4 output, exact signs and necessary seam splits. No tangent generation moves into Context3D, packing, preparation or the shader.

Each original direction SHALL remain finite, nonzero and byte-for-byte attributable. For the smooth interpretation, direction semantics SHALL be declared as mathematical normalization `v*=v/|v|`, with original raw values/bits retained, including raw f32 when original. The producer SHALL record original Mikk inputs and ALL signed corner outputs, normalization/packing revision, outward error enclosures and actual final f32 packed triples. Zero/nonfinite source directions refuse; no epsilon, component clamp or guessed unit tolerance makes them valid. This source interpretation does not edit original assets.

F64 normalization followed by f32 storage SHALL NOT be described as exact unit binary storage. Let `N_i,T_i` below denote the ACTUAL packed binary32 triples interpreted as exact reals; ideal unit directions are separately named. Qualification SHALL use the packed triples and their certified relation to the declared rendering interpretation. An old already-qualified source/generation retains its interpretation and bytes. A changed interpretation, per-triangle mode, packing or certificate is captured as a complete immutable successor, not relabeled as the old source.

Every triangle SHALL retain its original nondegenerate positions/winding and original UVs/index/corner correspondence. Mapped triangles require finite actual UV0, nonzero UV Jacobian, attributable finished original tangent data and exact rendering `tangent.w` in `{−1,+1}` shared by all three render corners after seam splitting. Modes A/B preserve the original signed smooth/Mikk interpretation; mode C explicitly supplies the geometric interpretation in §3.5 with its OWN UV-derived sign. Original Mikk results remain retained even in mode C; present is not relabeled missing. Other sampled roles retain their real UV requirements when normal is absent.

All source frame derivation SHALL occur in the ORIGINAL mesh LOCAL authoring space. Proper node TRS and existing Object transforms apply afterward exactly once, with positive finite scale and ratio<=64 and original representability checks. A world/metric frame pre-baked into a local stream and transformed again is invalid, as required by PM-004/006. No reflection, shear or triangle-in-pixel-center restriction is introduced. Only explicitly selected mode C sets the rendering normals to the geometric face; this is never inferred by Halcyon from an admission failure.

### 2.2 Immutable certificate identity and checking

A certificate SHALL bind exact original source/content revision; accessor/node/primitive/triangle and corner/index correspondence; original NORMAL and ALL original signed Mikk outputs; declared per-triangle mode and source shading interpretation/revision; render-corner expansion/packed bytes; generator/certificate algorithm and revisions; material/profile, normal-scale, sampler and relevant role generations. Original semantic mesh identity and derived render-frame identity SHALL remain distinct even if some output bytes coincide. Original/packed enclosures, mode-specific witnesses, checked bounds, complete cell coverage, verification work/storage counts and deterministic digest SHALL be immutable producer facts, mechanically checked by the existing owner.

Mode C SHALL be attributable as an intentionally derived shading frame, including which original corners differ and why the mode was selected. Vera's source/inspector provenance must expose original versus derived meaning; it SHALL NOT call that triangle's output bitwise-original smooth/Mikk shading. This is a future producer/consumer obligation, not a UI edit or producer implementation in this unit.

A UNIT witness means an actual mathematical unit direction with a certified representation/normalization, not a rounded tuple asserted unit by equality or an unexplained tolerance. For example, an exactly defined normalization of a finite nonzero witness can be enclosed outward when checking inequalities. Every stored approximation/error in that representation participates in the lower-bound calculation. No public Rust type, serialized schema or shader parameter is selected by this mathematical notation.

The verifier SHALL check the bounds and complete association, not trust a Boolean validity flag, digest alone, maximum declared number or a few sampled pixels. The producer finds witnesses under its declared finite deterministic method; preparation verifies captured certificates and performs no semantic callback, runtime solver, mip generation or source repair. Arithmetic/work/storage overflow or exhausted existing policy is a capacity refusal before writes. Old/current/pending/in-flight source and certificate ownership remains charged and leased through the existing transaction.

## 3. Proposed frame admission and complete ideal proof

### 3.1 Closed mapped-triangle source modes

Each mapped source triangle SHALL have one explicitly producer-selected mode below. These are source qualification modes, not shader branches, public API spellings, a runtime search order or permission to retry a failed candidate with fabricated data.

| Mode | Required source meaning and nondegeneracy certificate |
|---|---|
| A — Original sufficient UNIT/.75 cones | Retain the old qualified source interpretation, normal/tangent cones against orthogonal original `N_face,T_uv`, packing and old ideal `3/32` GS proof. §3.4 proves old-domain preservation. |
| B — `AuthoredSmoothFrame` | Preserve declared original normalized smooth normals and actual signed Mikk corner tangents; certify ALL nine cross pairs on the actual packed vectors as below. No forced face normal or common N/T weights. |
| C — `SourceGeometricFrame` | For the original smooth-frame singular situation failing A/B, explicitly derive the source triangle's rendering F/U/H from original POSITION+UV under §3.5. Retain original normals/Mikk and disclose the changed shading interpretation. No renderer fallback or asset-name/index allowlist. |

For mode B the direct certificate SHALL establish:

```text
delta_F = 1/16
M_N >= max_i |N_i|, finite
M_T >= max_j |T_j|, finite
|b| = 1
lower_outward(b · (N_i × T_j)) >= delta_F  for EVERY i,j in {0,1,2}
```

All nine cross pairs are required, including `i!=j`. The chosen `b`, nine certified lower bounds, finite upper bounds and source/packed enclosures SHALL be part of the immutable producer certificate. A test only of the three per-vertex pairs, or a finite fragment grid, is insufficient. A conservative interval whose lower endpoint does not reach1/16 is not a certificate even if a rounded midpoint passes.

Mode A remains sufficient independently; its packing slack can establish the nine inequalities as shown in §3.4. Mode C has its explicit constant-frame proof and packed qualification in §3.5. Failure to find a mode-B witness does not itself prove an original singularity or authorize mode C: the producer must capture its explicit mode-C source choice, original failure/singularity evidence and complete geometric certificate. No source is refused SOLELY for failing .75 when another selected mode is fully certified. If the selected mode fails qualification, the outcome is typed refusal; there is no fourth guessed frame or removal of a present normal role.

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

This is mode B's ideal nondegeneracy theorem OVER ACTUAL PACKED triples. `M_N,M_T` are necessarily positive because the cross lower bound is positive. It does not use exact-unit packed storage or an unproved same-weight interpolation. Modes A/C use their respective certified bounds while retaining the same local evaluation order.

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

Thus ALL nine ideal pairs of every originally qualified mapped triangle have positive slack; equal interpolation weights and per-corner orthogonality are unnecessary. No old triangle is required to switch shading interpretation to mode C. The original cone/angle proof and its ideal `|g|>=3/32` remain the stronger mode-A subdomain claim. For absent normal, choosing `d=f` gives `d·Nstar_i>=3/4>1/16`.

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

### 3.5 Explicit `SourceGeometricFrame`: derivation, sign and packed proof

Mode C is an independently named, versioned SOURCE SHADING INTERPRETATION for the original smooth-frame singular situation in §3.1. It is not a claim that authored smooth normals or Mikk tangents were packed unchanged. Eligibility is not hard-coded to the six sofa indices: a future source triangle with the same source situation and bounded proof may declare this mode. A renderer may neither infer it from a failed cone/certificate nor generate it during preparation.

Using original ordered local source f32 positions and UVs interpreted as exact real values, the producer SHALL define and outward-certify:

```text
e1 = p1-p0; e2 = p2-p0
Aface = |e1 × e2| > 0
F = (e1 × e2)/Aface
du1 = u1-u0; dv1 = v1-v0; du2 = u2-u0; dv2 = v2-v0
det = du1*dv2-du2*dv1 != 0
dPdu = (e1*dv2-e2*dv1)/det
dPdv = (-e1*du2+e2*du1)/det
G = dPdu-F*dot(F,dPdu); |G| > 0
U = G/|G|
H = sign(det), exactly -1 or +1
Nstar_0 = Nstar_1 = Nstar_2 = F
Tstar_0 = Tstar_1 = Tstar_2 = U
tangent.w at all three render corners = H
```

All values and enclosing bounds SHALL be finite and representable under the existing policy. An interval containing zero for required area, determinant or projected tangent norm cannot certify the mode. No arbitrary area/UV/length epsilon, zero replacement or threshold change is selected. The producer SHALL certify original winding, UV determinant sign, projected tangent magnitude, unit/orthogonality interpretation, source/corner mapping and actual packed output, including arithmetic and witness representation errors.

The exact real equations give `F·dPdu=F·dPdv=0`, hence G=dPdu, `|F|=|U|=1` and `F·U=0`. The projection is nevertheless explicitly checked when constructing finite data. The geometric handedness follows from the ORIGINAL UV orientation:

```text
F · (dPdu × dPdv) = Aface/det
dot(H*cross(F,U), dPdv) = Aface/(abs(det)*|G|) > 0
```

Thus H orients the shader bitangent toward increasing v. It SHALL NOT be copied blindly from original Mikk.w when original normal orientation differs from F. Retained original Mikk sign and derived H are separately attributable. UV orientation is not repaired or flipped to obtain a preferred sign.

Because all three IDEAL render corners are identical, any independent convex normal and tangent weights give `n=F`, `t=U`, `n×t=F×U`, `g=U` and `|g|=1`. The argument does not need the varyings to use the same centroid point. Clipping preserves the constant source-frame identity in ideal interpolation. Local GS and the original proper dual transforms in §3.2 remain unchanged.

Actual PBR52 storage SHALL use the SAME certified binary32 Fp at all three normal corners, the SAME Up at all three tangent corners, and exact H. It SHALL NOT assert `|Fp|=|Up|=1` or `Fp·Up=0` by fiat. With checked packing/derivation error upper bounds `epsilon_F,epsilon_U` relative to ideal F/U, the exact projection and a sufficient outward numerical certificate are:

```text
bC = F × U, a certified ideal unit witness
bC · (Fp × Up) >= 1-epsilon_F-epsilon_U-epsilon_F*epsilon_U
certified_lower = lower_outward(1-epsilon_F-epsilon_U-epsilon_F*epsilon_U)
```

The certified lower bound, including any witness-enclosure/evaluation error, SHALL be at least `1/16`; a rounded midpoint does not qualify. Equivalently the actual packed constant frame can be checked directly with the same nine inequalities (all nine coincide) and finite `M_F>=|Fp|`, `M_U>=|Up|`; then `|g_packed_ideal|>=1/(16*M_F)`. A sharper checked constant-frame lower bound may be recorded, but the ideal `|g|=1` is not an assertion about actual f32 shader arithmetic. §5 still governs interpolation rounding, GS and transforms. This retains one nondegenerate source contract without adding a GPU branch or changing the shader.

The source output uses the ORIGINAL PbrVertex52 primary layout. Only the explicitly declared shading-frame fields differ for a mode-C triangle. Original position/UV/color and geometric triangles remain unchanged; seam expansion may duplicate render corners with a complete original-index/corner map but SHALL NOT change original logical connectivity, triangle order/winding or caster topology. R-025's independently derived geometric face and D-only supplemental stream remain original-source facts. No new attribute, uniform, binding, draw pass or shader fallback is introduced.

For the six reported sofa faces, mode C is a proposed lawful route to a deliberately different shading frame, not a claim that this unit has emitted or GPU-tested that buffer. Faceting, triangle-boundary discontinuities and changed normal-map appearance are possible because the original map may have been authored against smooth/Mikk shading. The producer and inspector SHALL disclose that meaning; native visual suitability requires separate Vera/JC observation. Physical geometry, semantic room walls/doors and shadow occluders are not modified by this shading interpretation.

## 4. Proposed normal-sample admission and complete ideal proof — N1/N2

### 4.1 Unchanged role, chain and scale semantics

Normal maps SHALL remain original numeric Rgba8Unorm RGB, signed OpenGL+Y. Alpha remains unused downstream. For stored bytes `(R,G,B)` and the original finite material normal scale `s in [−1024,1024]`, define the exact ideal scaled texel vector:

```text
q_k(s) = (s*(2R/255-1), s*(2G/255-1), 2B/255-1)
```

R-028's recursive area weights over the PREVIOUS STORED level, unnormalized signed component FIRST MOMENTS, numeric unused-alpha average and nearest-ties-even reencoding SHALL remain unchanged. No parent or child normalization, normal-scale baking, BLUE clamp, JPEG edit, role deletion, variance correction or roughness compensation is permitted. All provided levels still obey their complete source/format/dimension/derivation law. V1 remains one-level; V2 retains its explicit chain/sampler family and all six MIN policies with independent MAG/U/V and anisotropy1.

### 4.2 Finite EXACT common-UV domain, not an arbitrary texel hull

For the exact captured chain, sampler and original scale, the producer SHALL partition EVERY reachable ideal normal-sampling domain into finite exact common-UV cells. This covers the selected MIN mode, independent MAG, U/V address modes, admitted footprints/LOD and all boundary cases. It is not limited to a camera, observed fragments, a vertex UV list, sampled LODs or a finite test grid.

For a selected within-level linear region, the addressed neighbor indices are fixed and the interpolation coordinate on each axis is affine in the original u or v. At adjacent mip levels, use the UNION of both levels' axis breakpoints, including half-texel neighbor changes, so the same original `(u,v)` belongs to one joint cell at BOTH levels. NPOT grids need not align. Repeat and MirrorRepeat use their actual finite periodic fundamental domains and one-sided seam/reflection cells; ClampToEdge includes constant tails. Negative UVs, endpoint aliases, nearest discontinuities/ties, MAG/MIN selection, mip-nearest transitions and the last-level LOD endpoint SHALL all be covered. If an exact tie permits multiple outcomes under the qualified sampler contract, each permitted outcome must be certified. Width/height1 and clamped/aliased neighbors retain their actual lower-dimensional meaning.

This construction is finite for each captured finite chain/sampler: a finite joint axis partition and finite base/level/adjacent-level branches, with periodic/tail reductions justified by the exact address law. Additional deterministic finite subdivision may refine cells, provided the complete original domain and boundaries remain covered. The producer SHALL declare and charge work/storage limits, algorithm/revision, cell/branch counts, exact subdivision/coverage data and certificate digest. Exhausted budget, overflow, unresolved boxes or an omitted reachable region is refusal. No unbounded optimizer, preparation-time search or runtime producer is selected.

The rejected earlier predicate allowed eight contributing RAW texels to vary with arbitrary independent convex weights. Actual trilinear sampling does not have those freedoms: both levels use the SAME u,v, and only the true adjacent-level interpolation is independently variable. That raw hull can contain zero even when the reachable correlated response never does. A raw-texel separator may remain a SUFFICIENT shortcut, since it bounds every actual convex response; it SHALL NOT remain a necessary global gate.

### 4.3 Multi-affine response, real domain corners and certificate

For a joint cell `C=[u0,u1]×[v0,v1]` and an actually adjacent level pair `(l,l+1)`, let `P_l(u,v;s)` and `P_(l+1)(u,v;s)` be the ACTUAL IDEAL bilinear responses decoded from their supplied STORED numeric bytes and post-multiplied by the original X/Y scale s. Fixed addressed neighbors and the joint partition make both bilinear in the SAME u,v. For fractional LOD `rho in [0,1]`, define:

```text
q(u,v,rho;s) = (1-rho)*P_l(u,v;s) + rho*P_(l+1)(u,v;s)
alpha = (u-u0)/(u1-u0), beta = (v-v0)/(v1-v0)
B_0(x) = 1-x; B_1(x) = x
Q_abc = q(u_a,v_b,rho_c;s),  a,b,c in {0,1}
q(u,v,rho;s)
  = sum_(a,b,c) B_a(alpha)*B_b(beta)*B_c(rho)*Q_abc
```

Here `rho_0=0,rho_1=1` for a complete adjacent-level interval; on a refined LOD subinterval the Bernstein coordinate is affinely rescaled and Q uses its ACTUAL endpoint LODs. Degenerate dimensions are reduced rather than divided by zero. The eight Q are REAL DOMAIN-CORNER RESPONSE VECTORS, not the eight arbitrary original texels. A corner at rho0 is the bilinear value at that original UV in level l, and at rho1 the value at the SAME UV in level l+1; these may already be mixtures of different stored texels. Never independently rechoose the UV of the two levels.

The polynomial is affine separately in alpha, beta and fractional LOD, so the displayed Bernstein weights are nonnegative and sum1. This is not a claim that computed GPU log-footprint/LOD is affine in derivatives, nor that actual filtering error is zero. The ideal domain includes every admitted LOD branch; actual derivative/LOD/filter behavior remains subject to §5.

For EVERY final certified cell the producer SHALL supply a mathematical UNIT witness h_C, with its outward representation enclosure, such that:

```text
delta_Q = 1/510
lower_outward(h_C · Q_abc) >= delta_Q  for EVERY real domain corner
```

Different cells may use different witnesses. Taking the projection of the exact response identity proves:

```text
h_C · q(u,v,rho;s)
  >= delta_Q * sum_(a,b,c) B_a(alpha)*B_b(beta)*B_c(rho)
  = delta_Q
|q(u,v,rho;s)| >= delta_Q > 0
```

The captured finite coverage and inequalities, not a Boolean or digest alone, SHALL be independently checked before target writes. Record the exact source/level bytes, cell bounds, addressing/LOD branch, sampler, original scale, witness/error, outward lower bounds and work/digest. Failed certification identifies the actual level pair/cell/boundary/neighbor response and enclosure; a failed attempted separator is not automatically a proof of an actual zero. A source may be certified by a complete bounded refined partition, but an unresolved region cannot be omitted or converted to absence.

The corresponding actual corner structures for the selected modes are:

| Source-selected filter branch | Domain certificate structure |
|---|---|
| MAG Nearest; MIN Nearest (no mip) | One constant response per actual nearest-address region at level0. |
| MAG Linear; MIN Linear (no mip); V1 within-level Linear | Four actual bilinear domain-corner responses at level0; no mip manufactured. |
| NearestMipNearest | One constant response per selected level/address region; certify both sides and actual ties of level selection. |
| LinearMipNearest | Four bilinear response corners per selected-level cell, with level-selection boundaries covered. |
| NearestMipLinear | Two actual adjacent-level endpoint responses per joint nearest-region cell, with the SAME UV and every nearest jump/tie covered. |
| LinearMipLinear | Eight actual common-UV/LOD domain-corner responses as above, including refined/degenerate cells and last-level endpoints. |

Clamp aliases and1-wide/1-high levels may reduce effective corner count; they do not remove coverage obligations. V1's declared single-level nearest/linear/address law uses the corresponding one/four-corner form. V2 still requires its authored complete chain for mip MIN and its genuine no-mip semantics otherwise.

All quantities are CPU source certificate facts; none is a per-pixel GPU parameter, extra binding or sampled certificate texture. The shader still calls the original source sampler at original UV, scales sampled X/Y, normalizes q and uses the existing qualified world TBN. Ideal orthonormal mapping and double-sided reversal preserve nonzero. No shader normal repair, additional pass, fallback or sample-frequency invocation follows from this proof.

### 4.4 Old-domain preservation, correlation and exact failures

For the original all-level BLUE>=128 domain, each supplied decoded texel has `q_k.z>=1/255`, unaffected by scale. Every within-level or adjacent-level REAL DOMAIN-CORNER response is a convex combination of these texels, so choosing `h_C=+Z` gives `h_C·Q>=1/255>1/510` for every cell, address branch and boundary. The old first-moment/monotone-rounding induction preserves BLUE>=128 recursively. Thus every previously qualified chain/sampler/scale remains eligible without changing bytes, mip recipe, source generation or filtering semantics.

Any previous valid arbitrary-raw-texel separator is also a sufficient proof of this corner law: each real Q is a convex combination of those raw post-scale q_k. The converse is not required. As a LOCAL algebraic illustration, opposite raw vectors may have a hull through zero, while an actual restricted cell uses only mixing weights in `[0,1/4]` and stays in a strict half-space. The real correlated response and its entire domain, not arbitrary weights or this illustration alone, decide eligibility. The five supplied sofa cases in §1.3 are attributable source evidence of the practical distinction; the certificate still must bind their actual cells and witnesses.

BLUE<128 alone is neither success nor refusal under the proposed law. A constant stored `(255,128,127)` at scale1 gives `q=(1,1/255,−1/255)` and h=+X certifies every cell without a byte change. Conversely, scale0 and an ACTUALLY REACHABLE bilinear/trilinear equal mixture of BLUE127 and BLUE128 yields `q=(0,0,0)`, which no positive certificate can admit. Merely listing those two texels in an unconstrained hull does not prove the equal mixture is reachable under shared UV. Record the exact UV/LOD/branch when asserting a true zero; otherwise report only the failed proof. The engine SHALL NOT change source, scale, sampler, normal role or mip content to obtain a certificate.

## 5. Numerical implementation and actual GPU gates — N3

The preceding results are IDEAL source theorems. No f32/Naga25.0.1/wgpu25.0.2/Metal result is established by them or by this draft. In particular, f64 arithmetic and outward source bounds do not prove backend interpolation, sampling precision, helper-lane execution or the actual `unit_nonzero` instruction sequence.

Before corresponding public S3 admission, a separately authorized complete implementation SHALL establish deterministic finite outward bounds through original-direction normalization or declared geometric-frame derivation/packing, clipping/interpolation, scalar dot/divide/subtract operations, packed model matrices and dual transforms, max-component normalization/inverse square root, normal decode/filter/scale, world-frame numerical correction, mapped-normal arithmetic and the unchanged evaluator. FMA/separate operations, underflow/flush behavior and actual format/filter/derivative rules must be covered or that capability remains unqualified. Source certificates and existing UV/helper bounds cannot silently substitute for each other. A mode-C source must be qualified as the actual derived packed stream, not by substituting ideal constant F/U for observed shader values.

Useful required margin obligations, with errors DERIVED from the actual operation/backend enclosures rather than selected epsilons, are below. `norm(v)` denotes the Euclidean vector norm.

| Stage | Ideal lower bound and required numerical qualification |
|---|---|
| Source interpretation/packing | Smooth modes retain raw original directions and actual Mikk signed corners; mode C encloses face/determinant/projection/handedness and SAME Fp/Up at all three corners. Bound actual conversion error without calling rounded triples exactly unit or assuming same interpolation location. |
| Interpolated mapped normal/tangent | Mode B gives `norm(n)>=delta_F/M_T`, `norm(t)>=delta_F/M_N`; A retains its stronger cone bounds. C gives ideal unit F/U, but the packed proof uses its certified constant Fp/Up and actual interpolation error. Exclude zero/nonfinite results before every dependent operation. |
| Cross/frame conditioning | An interpolation perturbation satisfies `norm(Delta(n×t)) <= M_T*epsilon_n + M_N*epsilon_t + epsilon_n*epsilon_t`; cross arithmetic adds its own bound if used in checking. This alone does NOT prove the shader's computed GS. |
| Actual local GS | Propagate enclosures through actual `dot(n,n)`, `dot(n,t)`, division, product and subtraction. Its denominator must remain positive/finite; total `epsilon_g` must be strictly less than the applicable certified packed-frame g lower bound. Mode A's ideal3/32 and C's ideal1 do not by themselves bound the actual packed shader sequence. |
| Absent-normal path | The direct d route gives `norm(n)>=1/16`; the old cone can give its stronger bound. Qualify the actual inverse-transpose and normalization on that route without touching tangent/default normal data. |
| Dual transforms | Ideal lower bounds follow from positive singular minima of the actual qualified proper transforms. Ratio<=64 alone does not bound absolute scale, coefficient packing or dot overflow; all original matrix representability checks and actual arithmetic/error bounds remain required. |
| Scaled sampled normal | Each certified correlated cell gives `norm(q)>=delta_Q`; also `norm(q)<=sqrt(2*s^2+1)<=sqrt(2097153)`. Bound actual decode/filter/address/LOD error AFTER original normal scale against the true response. Boundary rounding into neighboring cells must be enclosed; every reachable region is covered. Error must be strictly below the applicable certified margin, not merely below a color-quality tolerance. |
| Normalizing sampled q | For a perturbation `norm(e)<=epsilon_Q<delta_Q`, exact normalization changes direction by at most `2*epsilon_Q/(delta_Q-epsilon_Q)`; the actual magnitude-safe normalization/inverse-sqrt error is an additional obligation. |
| Actual mapped frame/output | Qualify computed N/T/B and the existing numerical orthogonality correction; propagate their errors together with normalized-q and mapped multiply/add/normalization errors. Ideal orthonormal mapping of unit q has length1, but actual operations must still exclude zero/nonfinite results. |

The original old-route3/32 and BLUE128 regressions remain required. They do not establish the general-route bounds. Conversely R-028's color sampling tolerance .03, temporal p95<=.05, average error or a finite set of pixels cannot prove a pointwise normal margin1/510. A format/filter precision claim must have an applicable deterministic bound and real pinned execution; no tolerance is inherited by analogy.

Required actual executions include N1 AND4, observed partial/center-outside coverage, independently interpolated local N/T, constant mode-C source face identity through clipping, helper lanes, nonuniform positive scale through64, both sidedness branches, original source samplers/boundaries/adjacent levels and genuine absent normal. Exercise the six actual exceptional source faces and five correlated normal cases with exact packed/certificate provenance, original scale/signs and measured margins. The actual production controlled material path through R-025/R-026 when present, R-027 scene/tone/FP16 final and ordinary Image must be used. No new shader is selected. An isolated CPU certificate, a manufactured common-centroid assumption, substituted test shader or one sampled asset image cannot close these gates.

If a source certificate cannot be proved, admission refuses under its actual source cause. If an ideal certificate exists but actual f32/backend qualification cannot establish the required margins, the numeric/capability gate remains blocked BEFORE writes/publication. No rendering-time replacement normal, epsilon, positive-Z clamp, role removal, output sanitize or fragment-to-CPU synchronous error is authorized. Explicit source-authored C is qualified before rendering and is never a rescue after an arithmetic failure.

## 6. Exact refusal, transaction and dependent-owner obligations

These are cause categories, not new public enum or API spellings.

| Condition | Proposed outcome |
|---|---|
| Zero/nonfinite original direction, degenerate face, required UV/sign/tangent/provenance missing | Original attributable source/geometry refusal. Mode C is not permission to delete original normals/Mikk results or claim fabricated original data. |
| Failed old cone with a complete explicitly selected B or C certificate | Do not refuse solely for the old cone; preserve that mode's exact source meaning, every other qualification and numerical gate. |
| Missing/malformed/mismatched or stale certificate/source/packed association | Certificate/provenance refusal distinct from genuine optional absence. |
| B's nine-pair bounds, C's face/UV/sign/packed constant-frame proof, or absent-normal projection not certified | Uncertified selected-frame refusal with original primitive/corner, mode, pair/derivation/witness and enclosure evidence. No automatic mode switch. |
| Original parallel/antiparallel smooth witness | Record the true independent-weight source limitation. A separately authored and fully certified C source may be submitted as a new interpretation; do not claim the old smooth frame passed. |
| BLUE below128 without a complete valid correlated-domain certificate | Uncertified normal-sampling refusal with exact level/cell/address/LOD/scale cause; never patched or disguised as absence. |
| Arbitrary raw-texel hull fails but all actual common-UV cells certify | The hull failure is not an admission failure; accept the checked source-domain proof subject to every other gate. |
| Omitted/unresolved reachable cell, wrong MIN/MAG/wrap/LOD/scale, independent per-level UVs or mixed identities | Incomplete/mismatched sample-certificate refusal. A few good pixels or corners of the wrong domain are insufficient. |
| Unproved actual arithmetic/Device margin or overflow/unknown precision behavior | Numeric/capability refusal; no source-only claim of GPU safety. |
| Checked work, metadata, source, upload/residency or retained-generation budget exhausted | Existing typed capacity refusal before partial work/commit; no shortened certificate or quality downgrade. |
| Candidate fails with fully compatible committed target | Preserve the ORIGINAL whole compatible source/front and its actual failed-request status. |
| Any complete target-key mismatch, inactivity, retirement or terminal lifetime | Original withdrawal/retirement; no cross-format last-good exception. |

Certificates SHALL be captured in the existing immutable source/resource association, not a second registry or semantic render owner. Original data, per-triangle source mode/meaning, packed output, material/normal scale, sampler and certificate generations must agree. Changed interpretation or dependencies require existing structural/material/complete-extension successors and finite leases; no numeric equality is invented between independently versioned D/E/G/HDR components. A changed mode with otherwise equal bytes is still an attributable source-semantic change. Warm unchanged input reuses verified captured facts without per-frame search, source scan, upload or shader churn. Unselected/absent paths create no certificate work beyond necessary existing lifetime retirement.

| Dependent owner | Preserved algorithm / exact new proof implication |
|---|---|
| HAL-355/370 | Same Context/Device/Queue, immutable typed generations, full current target key and source/front truth. Account finite certificate verification/retention under existing policy. Unlinked-only admission and linked-G1 refusal stay exact. |
| R-024 | Same role factors/channels, Material64, PBR52, five original qualifiers, local-first frame, .045/GGX/Smith/Schlick, Opaque/Mask and double-sided behavior. Modes A/B preserve their original smooth meaning; C deliberately changes source shading interpretation only. New pointwise numerical frame/sample proof is mandatory, with no new shader branch or BRDF. |
| R-025 | Original source positions/winding, geometric face and D-only12-byte/flat5 stream, metric lights/depth and9 Boolean PCF unchanged. Source shading frame never changes shadow occluder topology or geometric bias. Requalify source generations and actual mapped direct response/radiance bounds; do not assume identical output after C or reuse stale maps/source labels. |
| R-026 | World E assets/G lobes, bindings and evaluator unchanged. Changed source shading/material/frame dependencies must requalify G transport/currentness, including any producer dependency on the interpreted basis; no coefficient relabel or automatic rebake. E may be reused only under its actual unchanged world/source dependencies, not because all revisions happen to match. |
| R-027 | Complete finite nonnegative<=60000 radiance certificate still covers the actual new complete source. Unit-domain BRDF algebra alone does not certify the whole scene. Per-sample tone, FP16 final, coverage, Image and deferred custody unchanged. |
| R-028 | Same exact stored-parent chain, color/alpha/normal first moments, original scale, all6 MIN, independent MAG/U/V, pre-branch/pre-discard gradients and immutable bytes. Common-UV certification changes eligibility only; no filter rewrite. Existing color temporal/performance evidence is not a new pointwise normal/backend certificate. |
| HAL-263A/266A/295A | Same actual target metrics, single publication/registered final Image and Queue-safe generations. Neither a source certificate nor a retained texture grants current sampling eligibility. |

## 7. Complete operative integration matrix — proposed replacements only

Line references identify the current binding inputs in §1.1, not this proposal's future line numbers. Sections2–6 contain the complete proposed normative bodies; this matrix specifies EVERY operative insertion/replacement and the text each location must incorporate. Adoption must reconcile the repeated mandatory cone/BLUE phrases together, including HAL-370's summary/metric/parent rows. Historical receipts and old-domain examples remain historical. Unlisted equations, ABI fields, roles, source duties and owner algorithms remain unchanged. This matrix performs no adoption or binding-file edit.

| Existing operative location | Exact proposed replacement / insertion |
|---|---|
| R-024 §5 role/material source | Insert §2's original-versus-render-frame declaration and certificate generation association. Preserve every role/channel/factor/color/alpha/Mask rule; a present normal remains present in C and uses unchanged original UV/map/scale. |
| R-024 §7.1 lines192–196 | Replace universal UNIT/.75 eligibility with the CLOSED A/B/C mapped modes in §§2–3, plus §3.3's genuine-absence normal proof. Include C's complete derivation/sign/packed proof and original-corner disclosure. Retain face, mapped UV Jacobian, finite source directions, finished tangent provenance, proper positive scale<=64 and representability. |
| R-024 §7.2 line202 and mapped/absent evaluation lines206–210 | Ni/Ti denote actual certified packed vectors for the DECLARED mode. Retain separate covered-centroid weights, exact local GS then dual transforms, mapped q sequence and sidedness. C's identical corners prove constant ideal frame without common-point assumptions. Replace “normal cone remains mandatory” with A/B/C or genuine-absence certificate as applicable. No helper success claim. |
| R-024 §7.3 lines214–218 | Preserve actual default Mikk generation, original inputs/ALL signed outputs/version/seam/work provenance. A/B retain smooth/Mikk interpretation; C retains those originals but packs explicitly derived F/U/H. Replace universal “signs/cones” with the selected mode's source/packed/UV/handedness certificate. No renderer tangent generation or relabeling present as missing. |
| R-024 §8.2.2 heading and proof lines266–274 | Generalize heading to source-frame/dual-transform certificate and incorporate ALL §3 bodies: A old proof; B nine-pair independent-weight theorem; C source-geometric constant/packed theorem; genuine absence; old-domain preservation. Keep world-first GS witness lines276–278 and BOTH §8.2.2.1 center witnesses lines282–288 VERBATIM and correctly subdomain-qualified. |
| R-024 §8.2.3 source paragraph line292 | Use §4's single-level one/four REAL DOMAIN-CORNER certificate for V1; retain BLUE>=128 as sufficient. V2 uses R-028's correlated adjacent-level theorem. Preserve numeric encoding, scale[-1024,1024], sample-then-scale, normalization and total-operation/no-repair law. |
| R-024 §8.2.3 guard premise line296 | Cite selected certified A/B/C packed frame (or genuine absence) and actual normal domain-corner certificate under COVERED-centroid and §5 numeric gates. Do not add guard/fallback, same-centroid premise or GPU claim. |
| R-024 §8.2.4 lines300–304 | Install mode-specific ideal/packed bounds and §5 actual-arithmetic duties. .75/3/32 and BLUE128 remain old sufficient subdomain constants; B's1/16 cross and general1/510 normal margins and C's ideal1/actual-packed distinction are explicit. Keep64,1024,.045 and all BRDF/stage laws. |
| R-024 §8.4.3 lines366,372, source references only | Replace universal cone wording with declared mode/source/packed certificate. PBR52 is unchanged; mode C changes only explicitly sourced shading-frame fields and accountable seam expansion. D12/flat5 geometric face, original five qualifiers, byte offsets, Material64/View80/Object112, group layouts/counts and Device proof remain exact. |
| R-024 §9 row383 | Use §6 selected-frame/normal-domain certificate refusal categories; retain original identity/UV/scale/capacity and compatible/incompatible complete-target outcomes. Neither hull failure nor BLUE<128 alone is universal refusal; no automatic reinterpretation on failure. |
| R-024 §11 INV-R-024-BASIS line425 | Replace with: “Each mapped triangle has one explicit certified A, AuthoredSmoothFrame B or SourceGeometricFrame C source interpretation with original data/corner provenance and qualified packed N/T/sign; genuine normal absence has its normal-only proof. Independently convex covered-centroid local interpolation, local GS, proper dual transforms and separately proved actual numerical margins are mandatory. No fourth inferred frame or silent source repair.” |
| R-024 §11 paired FORBID-R-024-BASIS | Preserve no guessed/fallback/derivative/world-first basis. Explicit producer-selected C under its adopted proof is allowed as a DECLARED source interpretation; it is never called unchanged original smooth/Mikk shading or a renderer repair. Preserve genuine-absence bypass only. |
| R-024 §11 COMPLETE, CHANNELS, BOUNDS, FRONT, PROOF | Incorporate §§2,5,6 source-mode/original-versus-packed identity, correlated certificate, finite cost/leases and stage truth. No certificate is a GPU uniform, hidden role default or completed new GPU proof. |
| R-024 §12 row464 and concluding line482 | Replace all-PBR mandatory-cone/mapped-blue claims with A/B/C, genuine absence and complete correlated normal certificate, retaining old sufficient routes. Preserve all parent/ABI/producer boundaries and geometric topology. |
| R-024 §13 D0 | Same fixed ABI/Naga/interstage/absence proof; prove C introduces no attribute/group/branch and source certificates remain CPU metadata. Old S2 acceptance is not proof of new inputs. |
| R-024 §13 D3/D4 lines491–492 | Require §8's original/Mikk/mode/packed/common-UV and real Device oracles: six exceptional frames, five correlated cases, independent N/T weights, C sign/clipping/packing, old3/32/BLUE regressions and actual f32 margins. BLUE127 or cone<.75 alone no longer completes a refusal oracle; uncertified mode/domain still refuses. Preserve world-GS and actual N4 centroid witnesses. |
| R-024 §13 D5–D9 and §14 | Preserve Mask/AO/emission, output/resource/baseline/native tests; bind changed source-mode/certificate generations and requalified dependent radiance/G currentness. Record any FUTURE coordinated adoption separately from implementation authorization/new S2/producer/S3/S4. No importer/real GPU/native acceptance follows from text. |
| R-024 §§15–17 historical records | Leave historical source hashes, exact cone/BLUE receipts and old source proofs unchanged, explicitly scoped to their original accepted domain. They are not current universal admission law after any future coordinated amendment. |
| R-028 §3 normal row line81 | Replace mandatory BLUE with: “Unnormalized stored-parent first moments and complete captured common-UV post-scale domain certificate; all-level BLUE>=128 is sufficient.” Preserve format/role/identity and original scale semantics. |
| R-028 §6 heading and lines182–202 | Integrate ALL §4: unchanged generation; exact joint UV/LOD/address cells; real response-corner Bernstein theorem and finite witnesses/coverage; old-route preservation and precise failures. Remove arbitrary raw-eight-texel hull as a NECESSARY predicate. Retain it only as a proved sufficient shortcut and retain positive-Z induction/quality limitations. |
| R-028 §10 row272 | Replace with: “Neither sufficient all-level BLUE proof nor complete valid correlated-domain certificate, or wrong/stale source/chain/sampler/scale association: attributable normal-profile refusal, no role/byte/filter/fallback repair.” Mere negative BLUE or failed raw hull is not a complete failure oracle. |
| R-028 §11 case5 line294 | Keep BLUE128 generation/sample example as sufficient; add §4.4 constant BLUE127 success and ACTUALLY REACHABLE zero-mixture refusal, plus common-UV versus arbitrary-hull and all branch/boundary/endpoint examples. Keep remaining cases, exact mip/color/Mask/numeric/multiscale formulas and bytes unchanged. |
| R-028 §12.1–12.4 | Keep every ROI/error,120-frame, native/quality and genuine timestamp/performance threshold exactly. Add §5's pointwise normal/f32 requirement for newly claimed sources; old color/temporal/timing evidence cannot discharge it. |
| R-028 §13 INV-R028-NORMAL line406 | Replace with: “Every supplied normal level preserves original unnormalized stored-parent first moments; the complete captured sampler/scale domain has certified REAL common-UV response corners with positive post-scale bound. All-level BLUE>=128 is sufficient. Original scale and qualified world TBN remain exact.” |
| R-028 §13 paired FORBID-R028-NORMAL | Preserve no parent/child normalization, scale baking, roughness compensation, source modification or shader fallback. Do not reinstate positive-Z as globally necessary or arbitrary raw-texel convex independence as the actual filter law. |
| R-028 §13 FORBID-R028-PROFILE line389 | Replace with: “No automatic V1 migration, BRDF/roughness rewrite, implementation-selected source/frame/filter policy deviation, or activation from a Draft.” Only attributable coordinated adoption can change the input qualification law; shader/sampler math remains unchanged. |
| R-028 §13 SOURCE, GRADIENT, LEASES, BUDGET, TRANSACTION, ABSENCE, PROOF | Capture original bytes and exact finite cell/source/sampler/scale/generation/work association and §5 numeric gate. Keep derivatives before branch/discard and existing all6 MIN/MAG/wrap, resource/front/no-use/proof duties. No production certificate solver or per-fragment metadata. |
| R-028 §14 row450 and §15 source/backend gates, including line461 | Replace globally mandatory positive-Z/cone preservation with coordinated source-mode/domain certificates and sufficient old-route preservation. Retain identical V1/V2 distinction/ABI/evaluator and independent R-025/026/027/parent law; use §8's new source/Metal proof without rewriting historical results. |
| HAL-370 §3 row85 | Replace source-cone summary with the coordinated R-024 A/B/C or genuine-absence certificate and R-028 normal-domain law, preserving original Mikk provenance, primary52/Material64 and dedicated evaluator. No additional profile, public interface or fifth group. |
| HAL-370 §4.1/§4.2 | Bind §2's original-versus-render-frame mode/meaning, exact packed/cell/certificate/work/scale association into complete immutable source intent and independent structural/model/view/extension/D/E/G successors. No alias, old-front relabel or public/linked-G1 admission. |
| HAL-370 §5.1 line183 | Replace universal “cone requirements” with “accepted source-frame and normal-domain certificate requirements”; preserve checked metric packing, positive invertibility, scale bounds and actual f32 representability. Derive C in original LOCAL coordinates, then apply existing calibration/transforms once. |
| HAL-370 §5.2 line195 | Scope .75/3/32/BLUE128 to unchanged sufficient old mode A/normal route; add mode-B and C certified bounds and correlated-domain alternative by reference to §§3–5. Preserve k-scaling/dual-transform invariance, scale<=64, normal_scale, .045, numerical stage separation and E/G world query meaning for EACH selected source frame. No claim C has the same directions as original smooth shading. |
| HAL-370 §8 row268 | Replace positive-scale/cone shorthand with positive-scale/selected-frame/common-UV certificate/local-first obligations; all exact parent exceptions, primary/D-only ABI and owner bounds unchanged. No HAL-355 amendment. |
| HAL-370 §10 | Add captured finite mode/domain certificate verification and actual numeric qualification before writes. Preserve complete target-key, source-currentness, old/current/in-flight accounting, single Queue/publication/whole-front/absence law. Failure never edits source/role or revives incompatible fronts. |
| HAL-370 §12, including source and frame oracles lines384 onward | Use §8's new source-mode/packed/common-UV/f32/Metal/producer proofs, six singular faces/five correlated cases and original-route regressions. Old private S2 remains scoped to original tested inputs. Adoption alone supplies neither engineering authorization nor S3/S4 acceptance. |

## 8. Future proof ownership, exact oracles and adoption gate

No entry in this table is executed by this documentary task.

| Gate | Required falsifiable evidence | Future owner |
|---|---|---|
| Original versus derived source | Original accessors/raw f32, URI/node TRS/indices/UV and ALL original normals/Mikk results remain attributable; distinct source/render-frame mode/revision and raw→declared→packed error enclosures. No invented exact-unit equality/tolerance; no claim C is original smooth shading. Inspector provenance names derived faces. | Original Vera source tests and producer/inspector under a separate task; Halcyon `src/tests/three_d_geometry.rs` for checked ingress/packing. |
| Mikk/corner mapping | Independently audit every reported original triangle and signed Mikk 0.3.0 corner where claimed, exact original signs/seams and triangle/corner correspondence. C retains raw Mikk while separately emitting UV-derived H. Duplication preserves original positions/UV/logical connectivity and caster topology. | Vera source owner. Halcyon geometry validates finished qualified data without generating it. |
| A/B preservation and true singularity | Reproduce old cones/3/32/packing slack, all nine bounds and independently different N/T weights, normal-only d and certified below-.75 example. Reproduce each of the six reported original cases as an existential original-frame singularity with exact source-bound evidence. There is no all-weights or simultaneous-Metal claim. The source indices are withheld. | Vera source tests and Halcyon `three_d_geometry.rs`. |
| C exact derivation/handedness | For each chosen C triangle verify original local e1/e2/F/det/dPdu/dPdv/projection/U, H from det and positive bitangent·dPdv. Compare original Mikk.w separately, including differing original-normal orientation. Certify packed identical Fp/Up/H at all three corners. Invalid projection/sign/source association refuses without automatic fallback. Include future qualifying source triangles beyond the six reported cases. | Original Vera producer source tests and Halcyon `src/tests/three_d_geometry.rs`. |
| C shader/frame behavior | Same PBR52 and original shader; no new branch/binding/pass. Actual N1/N4, clipping/partial coverage, positive nonuniform transforms and double-sided backface; independently inspect local n/t/g, world frame and normal map using original UV. Never substitute ideal1 for measured/certified packed GS margin. | Halcyon `three_d_raster.rs`, `three_d_viewport.rs`; normal shader/ABI owners under exact later engineering scope. |
| Exact common-UV coverage | For every6-way MIN, independent MAG and all U/V modes, verify joint level-grid partition, NPOT/1×N, negative/seam/reflection/clamp tails, nearest ties, LOD transitions/endpoints and finite refinements. Check response at shared UV, real corner vectors/Bernstein identity and complete bounded coverage. Reject independently chosen per-level UVs, missing cells or unresolved boxes. | Vera source tests; Halcyon `three_d_raster.rs`/nearest certificate source owner under a separate grant. |
| Five correlated cases | Reproduce the five supplied source-bound norm results and zero unresolved boxes on the unchanged original inputs and configuration. Retain exact cell/level/branch identifiers, witnesses, outward corner lower bounds and digest in the controlled evidence. Compare the failed arbitrary raw-hull proof with the passed true-domain source proof. No selected GPU pixel substitutes for that comparison. Exact source inputs and measured bounds are withheld here. | Vera source tests and independent Daedalus review, then Halcyon checked certificate ingestion. |
| Normal preservation/extension/refusal | Old all-level BLUE128 and stored-parent first-moment proof. Preserve the unchanged original sub-BLUE128 cases and all original mip levels where applicable. Constant BLUE127/+X certificate. An actually reachable zero mixture refuses. Scale0/negative/±1024, all six MIN and wrap changes requalify the source certificate. Boundaries 1/16 and 1/510 use outward checks, without rounded acceptance or normal-scale baking. | Original source tests and Halcyon `three_d_geometry.rs` and `three_d_raster.rs`. |
| Actual pointwise f32/Device | Pinned Naga25.0.1/wgpu25.0.2, actual adapter/backend and all §5 margins, actual helper/clip/centroid/filter/LOD behavior through original production surface/frame. Both N1/N4 with A/B/C, five correlated cases, genuine absent normal and old regressions. Source-only intervals are not GPU executions. | Halcyon `src/tests/three_d_raster.rs`, `three_d_viewport.rs`, existing backend/appearance owners only under later exact scope. |
| Complete real-source admission | All actual source triangles/modes and4 normal-role domain certificates, original identity, exact packed outputs, min margins/counts/work/digest; new finite source generations. The supplied source feasibility is not yet implementation or GPU acceptance. No hardcoded asset/index special case. | Vera producer/source owner and Halcyon checked source owner in separately authorized units. |
| Dependent response/currentness | Requalify actual changed mapped shading for R-025 direct bounds, R-026 producer G dependencies/transport and complete R-027<=60000 certificate. Preserve geometric shadow faces/PCF and E world ownership; no stale source/front labels or automatic G bake. | Owning Vera producers and existing Halcyon source/currentness tests. |
| Complete target/output/lifetime | Exact source tuple→unchanged PBR/direct/E/G if present→R-027 scene/tone/FP16→ordinary Image at N1/N4; same-key original last-good versus full-key withdrawal, source modes/generations, certificate/expanded-corner budgets, warm/no-use and Queue custody. Legacy/G1/ordinary2D and old sampling/numeric tests remain unchanged. | Halcyon `src/tests/three_d_viewport.rs` and existing resource owners under later engineering authorization. |
| Public/native/quality/performance | Independent original producer and safely checked source API/backend acceptance; unchanged R-028 §12 gates; real Vera App::run with the unchanged original assets and JC observation of derived-frame appearance and Mask. No headless certificate, source norm, historical timing or one test certifies native output/performance. | Separate Daedalus/JC decisions and owning consumer/native tasks. |

Adoption requires Daedalus's independent mathematical/source review and attributable coordinated S1 decision under JC delegation, with JC veto retained. This Revision02 is NOT that decision. Only after adoption and a SEPARATE engineering authorization may the selected producer/frame/certificate admission and corresponding real source/f32/GPU proof be implemented. Needed PBR52 data must come from the exact controlled source geometry owner, not renderer inference. Existing accepted old-domain private S2 evidence remains valid over its inputs; it is not broadened by this draft, a feasibility report, local commit, compilation or source admission alone.

S3 public capability, real producer/source acceptance, native App::run/subjective quality and S4 performance remain separately gated. Source C's geometric shading choice especially requires truthful visual attribution and independent native judgment; it is not promised to preserve smooth-source appearance. If any actual source or backend cannot satisfy its selected mode/domain law, return its exact source/witness/margin cause to Daedalus; no executor substitution, hidden shader rescue or threshold change is authorized.

## 9. Documentary verification and disposition

Only this existing proposal is revised. Existing binding documents and all runtime/test/asset bytes remain protected. This is one integrated candidate: closed A/B/C source meanings, genuine-absence route, original-versus-derived provenance, complete smooth/geometric/handedness/packing proofs, common-UV response-corner theorem, formal old-domain preservation, numerical gates, supplied real-source evidence, exhaustive affected-section matrix and future owner tests. The superseded arbitrary raw-eight-texel predicate is not retained as universal law. No executable test, asset mutation, new producer run or GPU outcome is claimed.

Required documentary commands, through the ordinary Grip proxy:

```text
ws halcyon
read docs/proposals/halcyon-r024-r028-certified-real-source-admission-2026-11-01.md
read docs/proposals/halcyon-r024-r028-certified-real-source-admission-2026-11-01.md hash
state git
state health summary
```

Read back §§2–9 completely in bounded continuations, plus revised status/evidence, then inspect the exact one-file diff, proposal hash and binding-source consistency. The required health summary is repository diagnostic evidence only; if its implementation refreshes compiler diagnostics, report that fact separately. No Cargo test, GPU/producer execution or asset test belongs to this unit. Under current Work Doctrine record the verified coherent one-file documentary revision in one ordinary LOCAL commit; no broad staging, push or history rewrite. Recording is not adoption. Return exact proposal hash, full local record hash, scoped source evidence and still-inactive status to CURRENT Daedalus for independent review. No implementation or successor follows automatically.

**Final disposition: DRAFT / PROPOSED / INACTIVE / NOT BINDING; independent adoption PENDING.**
