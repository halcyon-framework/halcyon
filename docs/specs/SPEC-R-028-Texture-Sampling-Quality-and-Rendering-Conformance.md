# SPEC-R-028: Texture Sampling Quality and Rendering Conformance

**Author:** JC  
**Supervising architect/verifier:** Daedalus, historical review  
**Executor:** Halcyon Actual, Codex thread  
**Date:** 2026-10-31  
**Status:** Adopted / Binding [S1 — PbrTextureMipSamplingF32V2 under HAL-370]  
**Adoption:** PERFORMED 2026-10-31 through Daedalus's coordinated S1 decision under JC's express decision delegation; JC retains final veto.  
**Current adoption / report:** HAL-370-R023-R028-S1-COORDINATED-BINDING-ADOPTION-01; Daedalus.
**Implementation status:** NOT IMPLEMENTED / S2 NOT AUTHORIZED / S3 source/numerical/compiler/Device/backend OPEN / S4 native/performance/JC OPEN. NOT IMPLEMENTATION-READY for engineering or user-facing admission.  
**Original design mandate:** HAL-R028-TEXTURE-SAMPLING-QUALITY-ARCHITECTURE-DRAFT-01; JC retains final ownership and veto.  
**Layer:** Optional typed 2D material mip content, controlled PBR sampling and stage-qualified rendering conformance

## Pre-Flight — historical original authoring record, 2026-10-31

This and the following Halcyon Pre-Flight retain the original inactive-draft task and one-file scope. The current header and §1 supersede only their present-status reading; original source/proof receipts are not rewritten.

- Objective: Create one complete inactive R-028 with the architect-fixed role filters, chain dimensions, sampler/gradient rules, finite leases, transaction, numeric oracles and quality/performance gates.
- Standing objective: Complete the finite R-023 through R-028 native-quality architecture without changing existing functionality.
- Review authority: JC owns product/constitutional decisions and veto; the delegated architectural reviewer owns the exact technical design and independent review. Documentary source qualification cannot select a substitute for the contract.
- Source qualification: HAL-355/263A/266A/295A/354/357/309 and R-023/024/025/026/027 boundaries and actual content/upload/sampler sources were requalified.
- Governing authority and status: Supreme HAL-002/002A, binding named HAL parents at declared scope and adopted HAL-309. R-023 through R-027 remain inactive proposals; R-026 documentary review does not activate it.
- Authority change, if any: None effective. This file proposes V2 only and amends no existing authority.
- Target layer and existing state verified: Halcyon0.227.18-beta, HEAD `46c9d00d`; current Texture3D has one2D level, current sampler has U/V and min/mag only, current upload allocates one mip and writes level0. R-028 was absent; all existing R-draft and independent ComboBox/TagInput dirt is outside this unit.
- Owned mechanisms and files: CREATE ONLY this document. No source, other SPEC, test, asset, manifest or example modification.
- Named invariants: Constitutional owner/ID/phase/immutable-source/sovereignty; HAL-355 complete typed leases/target/front/absence; HAL-263A premultiplied Image; unchanged R-024 evaluator/normal certificate, R-025 shadows, R-026 single-mip E/G and R-027 final output.
- Forbidden behavior: Silent V1 migration, sampler/role override, material Image premultiplication, hidden color decode, arbitrary shader/GPU escape, fifth group, second owner/clock/publisher, unbounded retention, implicit cube/depth/HDR mips or fabricated quality proof.
- Existing mechanisms inspected and reuse decision: Context3D typed generations/leases and bounded upload, immutable flat RenderSnapshot/ModelState, Viewport3D, proposed five-role material family and existing per-target/same-Queue offscreen/Image publication only.
- Relevant external or dependent boundaries: Independent producer owns decoding, original image/role/UV/sampler provenance and complete CPU chain generation. Khronos/WGSL are references, not Halcyon authority or pinned backend proof. No importer/download.
- Test ownership and placement: Documentary mathematics, reference and source review now; future existing three_d_context/geometry/appearance/raster/backend/snapshot/viewport and custom_render_preparation tests; canonical App::run native proof in tests/app_frame_realization_native.rs. No test file or pixel golden added.
- Exact runnable verification commands and expected proof: Grip block `ws halcyon`, `read docs/specs/SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md 1 1000 max-lines 1000`, `read docs/specs/SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md hash`, `state git`; full readback/hash, formulas/links/status and one new attributable file. No Cargo/GPU/native job.
- Output or artifact completeness boundary: All fixed A–N choices, complete source/role/dimension/sampler/ABI/cost tables, worked cases, matched invariant/prohibition pairs, parent matrix and OPEN proof gates.
- SemVer and changelog impact: N/A, no executable/public API change.
- Git, history-rewrite, destructive, and external effects: None; preserve existing bytes and HEAD/index; no staging, commit, push, deletion, deployment, runtime or cross-workspace effect.
- Out of scope: Source/asset/parent/R-023 through R-027 edits; importer, UV1/transforms/atlas policy, anisotropy, new roughness model, general transparency/refraction, runtime GI and device recovery.

## Halcyon Pre-Flight

- Governing SPEC/read status: HAL-002/002A supreme; named HAL owners retain their authority; all predecessor R proposals stay inactive.
- Widget policy or N/A: N/A, renderer/source design.
- Interaction added/policy: None; no input, Capture, camera-controller or widget behavior change.
- Applicable FORBID rules: Sole ownership and phases; no raw GPU/false front/unlimited budget/2D bleed; exact Image alpha, target metrics and same-Queue publisher.
- Existing framework mechanism inspected: content.rs Texture3D/Sampler3D, context.rs one-level upload and linked min/mipmap filter, R-024 material/normal ABI and actual flat raster/viewport/offscreen source.
- Reinvention risk: V2 is a future opt-in extension of the same owners, not a renderer, global cache, scheduler, GPU mip generator or public shader service.
- Demo/example compliance: N/A, none changed.

## 1. Purpose, status and version boundary

**PbrTextureMipSamplingF32V2** is a new opt-in SAMPLING profile paired with EXACT R-024 **PbrMetallicRoughnessRealtimeF32V1 material EVALUATOR**. V2 is not a new BRDF. It extends only qualified2D material content/sampling, under the exact S1 R-024/HAL-355 versioned admission coordinated by HAL-370.

R-024 §8.2.3 fixes V1 normal content to one mip with nearest/linear single-level sampling. That contract stays unchanged. V2 retains R-024 source tangents/UV0/normal cones, fragment-local Gram–Schmidt before dual L^-T/L transforms,52-byte stream, Material64, controlled family and r_eff=max(source_r,.045). No automatic V1 migration or roughness/normal interpretation change.

R-025/026 group3 and R-027 HDR/tone/coverage/linear-FP16 output stay separate and unchanged. V2 does not generate mips for their depth maps, E cubes/LUT or scene/final textures. Unselected V2 adds zero resource/work/idle demand.

Every SHALL/MUST below is binding at S1 in [HAL-370](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md)'s exact opt-in scope and HAL-355 §17.1's acknowledgment. HAL-370 §1 records the delegated Daedalus decision; S2 engineering is NOT AUTHORIZED and S3/S4 remain OPEN. This adopts architecture only, not an implemented feature, Device capability or native-quality claim.

## 2. Current baseline and sovereign owners

| Concern | Existing fact / owner | S1 V2 boundary |
|---|---|---|
| Texture data | content.rs:58–133: Rgba8Unorm or Rgba8UnormSrgb; one width/height/texels; exact one-level byte validation | New complete typed chain admission, not a claim Texture3D already stores levels. |
| Sampler | content.rs:136–218: U/V, Nearest/Linear min/mag | Source-resolved independent MAG/within-level MIN/between-level mode; no silent LINEAR_CLAMP default. |
| GPU upload | context.rs:2590–2654: bounded upload, mip_level_count1, write level0 | Future bounded reservation/upload of every supplied level on existing Queue. |
| Sampler materialization | context.rs:2696–2706: mipmap_filter tied to min_filter | Future exact6-mode mapping/LOD proof; today's descriptor cannot represent the selected independent semantics. |
| Shader/layout | raster.rs:387–456: legacy three-group layout; R-024 PBR is S1 adopted but not implemented | Distinct controlled V2 sampling implementation, same five role textures/samplers and material evaluator. |
| Source meaning | Application/independent producer | Own decoding, encoding/roles/UV/sampler/generator provenance, complete CPU generation and tile-seam claims. |
| GPU resources/front | Context3D/per-view/HAL-266A/295A, with HAL-263A final Image | Mechanical validation, complete leases, exact target and one same-Queue publication; no semantic writeback. |

Current source supports neither complete mip-chain content nor this V2 gradient/normal/filter contract. Existing enum values, mipmap_filter field or working mip0 uploads are not mip-quality implementation.

HAL-002/002A retain IDs, ownership, immutable values, phase separation and sovereignty. No raw resource, application WGSL, private GPU writer, global scene or second renderer is exposed.

## 3. Qualified roles, source and immutable identity

Only R-024's PRESENT2D material roles are in scope:

| Role | Exact source/storage semantics | Generation rule | Sample/evaluator use |
|---|---|---|---|
| Base color | Straight sRGB RGB, linear numeric A; Rgba8UnormSrgb | §5 linear-light RGB; Opaque straight average or Mask alpha-weighted straight average; A independently averaged | Decode once before spatial filtering; apply R-024 factor/vertex color and Opaque/Mask policy afterward. |
| Tangent normal | Numeric signed XYZ encoded in Rgba8Unorm RGB, OpenGL+Y; unused A | §6 component first moments, no normalization/scale during generation; blue>=128 at every level | Numeric sampling, source X/Y normal scale then guarded normalization/world TBN under R-024. |
| Metallic-roughness | Rgba8Unorm numeric; G roughness,B metallic | §5.3 independent raw channel averages | Preserve R-024 factors/channel roles and exact r_eff policy. |
| Occlusion | Rgba8Unorm numeric; R AO | Same raw channel rule | Preserve R-024 AO scope; no GI or direct-light inference. |
| Emissive | sRGB RGB in Rgba8UnormSrgb; A unused downstream | Linear-light RGB average; numeric A average | Decode once; R-024 emission factor/use, never an implicit light. |

Each present role SHALL bind actual finite, source-qualified UV0, original image/content identity, role/format/encoding, extent, U/V addressing, MAG/MIN policy, producer/generator revision and complete level content. Base-color chain qualification explicitly identifies Opaque versus Mask generation semantics: identical level0 bytes alone do not certify compatible derived chains. Baseline fallback UV(0,0), guessed image orientation or a shared texture name is insufficient.

UV1, texture transforms, atlas indirection, new source packing, compressed formats or extra attributes require separate authority. Material input never enters Image premultiplication/normalization; no consumer semantics follow from pixels.

Genuine optional-role absence retains exact R-024 defaults/presence flags and bounded structural costs. Present invalid, stale, unsupported or incomplete content never receives an absent-role default. Sharing requires exact compatible content/encoding/generation/UV/filter use and charged leases; role semantics remain independent.

## 4. Complete chain and exact area filter

### 4.1 Dimensions, termination and bytes

For an admitted level0 integer w0,h0>=1:

```text
w_(l+1) = max(1,floor(w_l/2))
h_(l+1) = max(1,floor(h_l/2))
stop when w_l=h_l=1
RGBA8_logical_bytes = 4*sum_l(w_l*h_l)
```

A mip-using MIN requires every level through the unique terminal1×1, in order, with exact format, dimensions and byte lengths. No missing/partial levels, duplicate terminal1×1, hidden rescale or power-of-two conversion. Authored no-mip modes may legitimately use a single level (§7), without claiming mip quality.

| Chain | Exact level dimensions / count | Texels / bytes |
|---|---|---|
|3×5 NPOT |3×5 ->1×2 ->1×1;3 levels |15+2+1=18;72 bytes |
|1024² POT |1024,512,256,128,64,32,16,8,4,2,1 on each axis;11 levels |sum_(j=0..10)4^j=(4^11-1)/3=1,398,101;5,592,404 bytes |
|1024² level0 only | One1024² level |1,048,576 texels;4,194,304 bytes |
|1×8 strip |1×8 ->1×4 ->1×2 ->1×1 |15 texels;60 bytes; a4/3 level0 estimate is insufficient |
| Five separate full1024² roles | Five independent complete chains | At least27,962,020 logical bytes, before all overhead/other resources |

All products, sums, offsets and conversions are checked finite arithmetic. Driver alignment, row padding and actual staging costs are separate charges, not hidden by logical byte counts.

### 4.2 Exact area weights, including odd dimensions

A parent's texel(i,j) is a piecewise-constant field over [i/w,(i+1)/w)×[j/h,(j+1)/h). Child(x,y) covers [x/w',(x+1)/w')×[y/h',(y+1)/h') in normalized UV. For each intersected parent texel define:

```text
dx_i = max(0,min((i+1)/w,(x+1)/w') - max(i/w,x/w'))
dy_j = max(0,min((j+1)/h,(y+1)/h') - max(j/h,y/h'))
weight_ij = dx_i*dy_j / (1/(w'*h'))
child_value = sum_ij(weight_ij*parent_value_ij)
```

Weights are nonnegative and sum exactly1 in ideal arithmetic because the parent's cells partition the child's rectangle. Apply recursively to the PREVIOUS STORED LEVEL with the role's decode/filter/encode rule, not an unquantized hidden history.

This is not a blind2×2 decimator: odd edge texels contribute. For3×5 ->1×2, every x column contributes1/3. The first child row's parent-y weights are(2/5,2/5,1/5,0,0); the second's are(0,0,1/5,2/5,2/5). Subsequent1×1 averages those two child rows. No edge is silently dropped.

U/V wrap modes govern sampling, not an invented mip edge correction. A producer claiming repeatable quality under Repeat/MirrorRepeat separately qualifies the source tile seams and generated chain; the engine does not repair a seam by guessed wrapping during generation.

## 5. Role-correct color, alpha and numeric generation

### 5.1 Linear-light sRGB color

For a parent byte b, normalized s=b/255:

```text
decode_srgb(s) = s/12.92                         if s<=.04045
                 ((s+.055)/1.055)^2.4          otherwise

encode_srgb(x) = 12.92*x                       if x<=.0031308
                 1.055*x^(1/2.4)-.055         otherwise

stored_child_byte = round_nearest_ties_even(255*encode_srgb(child_linear))
```

For all stored color/numeric channels, nearest-ties-even is explicit: for p in[0,255], n=floor(p), f=p-n; choose n for f<.5, n+1 for f>.5, and the even member of(n,n+1) for f=.5. No host-default rounding mode is assumed; actual finite arithmetic/error still needs qualification.

Base/emissive RGB decode BEFORE area averaging and encode ONCE afterward. Rgba8UnormSrgb sampling decodes once before bilinear/trilinear filtering. Never average encoded sRGB bytes, double decode or apply source gamma after filtering.

Base A is numeric/linear and independently area-averaged, stored as nearest-ties-even RGBA8. Emissive A is similarly averaged but remains unused downstream; it cannot become opacity or transport data.

Opaque base RGB uses straight linear area average even though material alpha is ignored for visibility. Factors and vertex alpha are not baked into these source levels; they remain R-024 sample/evaluation inputs.

### 5.2 Mask base and the explicit silhouette limit

For Mask base RGB, with area weights w_i, parent numeric alpha a_i and decoded linear color c_i:

```text
a_child = sum_i(w_i*a_i)
if sum_i(w_i*a_i)>0:
    c_child = sum_i(w_i*a_i*c_i)/sum_i(w_i*a_i)
otherwise:
    c_child = (0,0,0)
```

Encode c_child as STRAIGHT sRGB. Store a_child independently as linear numeric alpha. This is an explicit source filter, not stored premultiplied Image content or a new semantic alpha derived from RGB.

R-024 applies base factor/vertex alpha at sampling, preserves its original cutoff/discard and writes alpha1 for surviving samples. The filter DOES NOT guarantee exact alpha-test coverage/silhouette across LOD, particularly with varying factors/vertex alpha.

No covert alpha rescale, cutoff change, dither, alpha-to-coverage, geometry expansion or product-level coverage guarantee is admitted. A Mask silhouette claim needs source-qualified specific native evidence and JC observation. Opaque quality acceptance is independent of Mask failure/success.

### 5.3 Metallic-roughness, AO and raw numeric channels

For each normalized numeric parent channel b/255, area-average independently and store round_nearest_ties_even(255*average). Average all four raw channels; MR still consumes G/B and AO still consumes R, with the others unused by that role. No sRGB transform applies.

An exactly qualified packed numeric source/chain may share residency between MR and AO while retaining independent role/sampler associations. Incompatible generation, role encoding or filter interpretation cannot share by byte resemblance. No implicit channel repack, color-to-data substitution, source roughness change or factor baking is allowed.

## 6. Normal chain, positive-Z certificate and quality limits

R-024 source-level normal BLUE byte>=128 remains mandatory. At each new level, decode parent signed RGB q=2*b/255-1; area-average q.x,y,z linearly using §4 weights. Do not normalize inputs or their average, and do not apply normal_scale during generation.

Reencode each signed component to numeric RGBA8 with nearest-ties-even rounding of255*(q+1)/2. Average unused alpha numerically. Validate EVERY mip blue byte>=128; invalid content refuses before upload.

The exact ideal proof is:

```text
parent_blue>=128
 -> parent_qz>=2*128/255-1=1/255
 -> sum_i(w_i*parent_qz)>=1/255
 -> 255*(averaged_qz+1)/2>=128
 -> nearest_ties_even(encoded_blue)>=128
```

Nearest rounding is monotone; integer128 is exactly representable. Recursion preserves the bound at every level. Numeric within-level filtering and between-level linear interpolation are convex combinations of valid samples, so ideal sampled q.z>=1/255 and q!=0.

Shader sampling then applies original finite source normal_scale to X/Y only, preserving Z, and normalizes with R-024's guarded world TBN/local-frame-first evaluator. There is no GPU tangent generation, changed cone/sign/basis, silent fallback normal or source scale rewrite. Actual f32/Unorm/filter/normalization margins remain unexecuted proof obligations.

This FIRST-MOMENT filter does not preserve normal variance or certify specular antialiasing. No Toksvig, roughness adjustment, alternate lobe or new BRDF follows. r_eff=max(source_r,.045) remains EXACT V1 material policy even when source normals are mipped.

## 7. Explicit source-selected sampler contract

Each role owns U/V ClampToEdge, Repeat or MirrorRepeat and independent MAG Nearest or Linear. Source producer resolves omitted original sampler/defaults under the actual authoritative input format; Halcyon never invents one, substitutes LINEAR_CLAMP or silently upgrades Nearest.

Within-level MIN and between-level selection are distinct from MAG:

| Source MIN | Within-level minification | Between-level behavior |
|---|---|---|
| Nearest | Nearest | No mip sampling; authored base-level semantics |
| Linear | Linear | No mip sampling; authored base-level semantics |
| NearestMipNearest | Nearest | Nearest mip |
| LinearMipNearest | Linear | Nearest mip |
| NearestMipLinear | Nearest | Linear between adjacent mips |
| LinearMipLinear | Linear | Linear between adjacent mips |

No-mip source semantics are deliberate, not a fallback for a mip-requesting sampler. A single-level chain legitimately supports those two modes. A mip MIN requires the full chain and access through the last valid level L; max LOD is L, no out-of-chain sample or forced LOD0 replacing the authored mip behavior. The concrete pinned lowering must also preserve no-mip semantics if resident content has additional levels; a sampler label or linked min/mipmap fields is insufficient.

Anisotropy is fixed1. No anisotropic quality, hidden LOD bias, arbitrary sampler override or authored wrap substitution is admitted. Actual capability and precise min/mag/LOD behavior require pinned source/Device proof, not inference from a format enum.

## 8. Controlled derivatives and per-role explicit sampling

The DISTINCT controlled V2 fragment implementation SHALL compute dFdx(uv0),dFdy(uv0) in derivative-valid fragment control flow BEFORE nonuniform role-presence branches or Mask discard. Here dFdx/dFdy denote the corresponding WGSL dpdx/dpdy derivative operations. Those derivatives feed explicit textureSampleGrad-equivalent sampling for each present role with its own qualified sampler and actual role extent.

Source UV0, derivatives, formats and capabilities must be qualified for the selected numerical/backend domain. Unknown/wrong/nonfinite/unsupported UV/derivative/sample behavior refuses profile admission; it cannot be repaired by a guessed derivative, default color, forced mip, dropped role or hidden shader fallback.

Future proof must cover helper lanes, derivative control flow, degenerate/large UV footprints and invalid/nonfinite inputs using pinned Naga25 source/IR and wgpu25/backend execution. No CPU error is fabricated after an undefined fragment, no per-pixel runtime readback or post-front repair is admitted. A source/numeric domain whose lawful admission cannot be proved remains blocked.

sRGB decode precedes spatial filtering for base/emissive RGB; numeric normal/MR/AO NEVER color-decode. The controlled program preserves all R-024 factor/mask/material operations after sampling. No application-supplied shader, extra binding group, raw GPU entry or implicit texture transform is introduced.

This section specifies required semantics and proof, not a current Naga module or API. No support is claimed from newer WGSL documentation or the existence of textureSampleGrad alone.

## 9. Complete-chain leases, ABI, finite cost and source-to-target transaction

One typed Context3D identity/generation/lease binds one COMPLETE qualified level chain and its immutable source/format/content/generator provenance. It is not a collection of independently mutable mip fronts. Present role/sampler/chain changes create actual structural content successors; no partial replacement or relabel.

All level bytes, row padding, aligned uploads/staging, CPU retained data, actual views/samplers/bind groups, cached pipeline variants, source generations, current and still-leased older/pending/in-flight fronts are counted and reserved before publication or candidate writes. Logical RGBA8 cost is exactly4*sum(w_l*h_l), not level0 bytes or an assumed4/3 approximation for arbitrary NPOT content.

For1024², full-chain overhead is5,592,404-4,194,304=1,398,100 bytes per distinct role; five separate chains cost at least27,962,020 logical bytes. Sharing qualified immutable content may avoid duplicate residency, not erase actual leases or other role ownership. Device dimension/format/layer/offset/binding constraints and finite effective HAL-355 budgets remain controlling; no guessed aggregate cap.

Group2 remains exactly five textures/five samplers plus Material64, with View80/Object112 and the52-byte PBR stream unchanged. Profile identity distinguishes V2 while BRDF/evaluator stays V1. R-025/026 group3 and R-027 output identities are unmodified; no fifth group, new Device/Queue, offscreen publisher or 2D hot-path branch.

The independent producer finishes the complete CPU chain before immutable source admission. It supplies original image/content/role/UV/sampler/generator revision and derivation evidence. Future context admission validates the complete descriptor and reserves/uploads each level on the existing Device/Queue; preparation never generates mips or calls a source decoder.

The complete association spans chain/sampler/material/geometry/RenderSnapshot/ModelState/view/profile/source/context generations, actual HAL-266A target metrics/lifetime, dependencies and final front. View/model-only changes may reuse compatible resident chains; source/mip/sampler changes require a true new structural association. Reuse never suppresses actual source invalidation.

The existing ordered path remains:

```text
producer complete chain + source proof
 -> lawful immutable owner Update/publication
 -> Context3D/admitted target preparation, complete validation and reservation
 -> checked upload of every required level on existing Queue
 -> admitted material/direct/E/G scene rendering, if separately enabled
 -> unchanged admitted R-027 tone/coverage/FP16 final
 -> same-Queue enqueue/submit, HAL-295A swap/registration
 -> atomic complete front/committed association
```

No background mip rebuild, extra Update/preparation, hidden timer, semantic GPU writeback, independent material front or Image normalization of material inputs. Compatible last-good keeps ORIGINAL chain/source/sampler/material/view/target identity; incompatible/retired target withdraws. Leases and generations retire only through actual existing owners after all use; no eviction of still-leased old content or frame-index resurrection.

Unused V2/no-context/no-view/inactive targets add no specialized chain allocation/growth/upload/pass/job/idle demand; necessary retirement still occurs. An inactive request cannot silently downres, truncate mips, lose a role or change sampler/material to pass a budget.

## 10. Typed refusal and truthful supported scope

| Intended-path cause | Required outcome |
|---|---|
| Missing/partial/wrong-dimension/duplicate-terminal chain for a mip MIN | Incomplete/invalid chain refusal, not implicit generation or shorter success. |
| Role/format/encoding/UV/sampler provenance mismatch | Attributable source/representation refusal; no color/data/Image substitution. |
| Normal blue<128 at any level or changed generation semantics | Invalid normal/profile source; no normalize/filter/fallback repair. |
| Unsupported derivative/control-flow/Device/format/LOD lowering | Unsupported/unproven profile admission, never runtime NaN/readback failure masquerading as CPU authority. |
| Stale/cross-context/retired chain or sampler lease | Distinct identity/lifetime failure; no default role or current-front relabel. |
| Exhausted chain/upload/residency/in-flight/variant/work capacity | Budget refusal before writes; no truncated/downsampled/evicted-required fallback. |
| Target inactive/incompatible/retired or device lifetime ended | Existing target/front withdrawal and resource retirement; no stale sample or private recovery. |
| Mask coverage/native appearance not proved | Quality claim remains UNVERIFIED; logical source/mask semantics are not silently altered. |
| Missing GPU timer/native/perceptual evidence | Corresponding acceptance gate UNVERIFIED, not inferred from CPU timing/FPS. |

These are required cause distinctions, not invented Rust enum/API signatures. Negative checks are bounded to reachable/conflatable intended V2 ingress and preservation of actual source/front truth; they do not create an unsupported-family test program.

## 11. Worked numeric and conformance cases

These are documentary ideal oracles, not tests executed by this documentary adoption. Source/generator/representation and actual GPU stages remain distinct.

1. **Odd3×5 area integration.** Use the same numeric row value in each of3 columns. For source rows(0,0,0,0,1), the two1×2 child values are0 and2/5 before quantization; the final1×1 is1/5. Blind2×2 dropping the last row would produce0 and is wrong. A single nonzero center-row texel contributes1/15 to each intersecting child and1/15 to the final ideal average; no boundary data disappears. Complete dimensions total18 texels/72 bytes.

2. **Constant role chains.** Any constant stored numeric byte b stays b under area mean/nearest-ties-even at every level. Constant sRGB RGB decodes/averages/reencodes to its source value under the ideal transfer, with actual implementation roundoff separately checked. No dimension-dependent darkening or extra gamma.

3. **Black/white versus numeric midpoint.** Equal-area sRGB black/white decode to0/1, linear mean=.5, encode≈.735356983 and byte188. Sampling188 decodes≈.502886458, not exactly.5 because of storage quantization. Numeric0/255 mean127.5 rounds ties-even to128. Averaging encoded sRGB to128 and then decoding≈.21586 is not the selected color filter.

4. **Alpha-weighted Mask.** Equal-area opaque red(1,0,0,A1) and transparent bright green(0,1,0,A0) give linear A=.5, stored128, and straight red RGB, not yellow/green contamination. Zero weighted alpha gives RGB0. R-024 later applies factors/vertex alpha and its unmodified cutoff; this does not guarantee the original two-texel silhouette or half coverage at another LOD.

5. **Normal boundary.** Every parent BLUE128 gives ideal qz=1/255; any area mixture of BLUE>=128 and each recursively quantized level remains BLUE>=128. Trilinear mixtures preserve ideal positive Z. Source X/Y can cancel without creating q=0 because Z remains positive. No per-input/mip normalization, normal_scale or roughness adjustment is baked.

6. **Packed MR/AO isolation.** For numeric texels with independently different R/G/B, expected child R/G/B are their respective area means. MR reads G/B and AO reads R after sampling; changing R does not become metallic/roughness, and an sRGB view cannot stand in for the numeric lease.

7. **Six MIN modes and U/V addresses.** Use identifiable source levels and boundary-crossing UV footprints, independently selected MAG and each6-mode MIN with Clamp/Repeat/Mirror U/V. Mip-nearest must choose its source-selected level and mip-linear its adjacent interpolation; authored no-mip remains base-level behavior. This must be observed on actual pinned sampling, not deduced from a descriptor name. Full chains are mandatory for the four mip modes.

8. **Derivative-before-discard.** A source-qualified varying UV0 and Mask edge require derivatives before role branches/discard; compare surviving sample footprints with the predeclared derivative-valid reference. Helper-lane, zero/large/degenerate and nonfinite cases must have actual admitted outcomes/proof, not guessed gradients or post-fragment source errors.

9. **1024² checker level3.** For an alternating black/white sRGB checker, the recursive full chain gives level1 byte188 and every later constant level, including level3, remains188. Numeric checker levels instead settle at128. The selected gradient footprint8 source texels must exercise the corresponding minification sampling; §12 fixes stage and error gates.

10. **Coherent replacement/capacity/no-use.** A new full-chain source needs all levels/reservations, including still-leased prior generations. Over-budget, stale or cross-context content refuses without mixed levels or role loss. A compatible old front stays wholly old; retired/incompatible target withdraws. No-mip, absent-role, no-view and unused-V2 paths do no unrequested chain generation/work.

11. **Nonconstant multiscale source and explicit-level witness.** The §12.2 temporal fixture SHALL be this deterministic1024×1024 Opaque RGBA8 sRGB source. For integer texel coordinates0<=x,y<1024, all three RGB bytes equal c(x,y) and A=255:

```text
signed_bit_k(t) = 2*((floor(t/2^k) mod 2))-1
c(x,y) = 128
       + 24*signed_bit_0(x) + 20*signed_bit_2(x)
       + 16*signed_bit_4(x) + 12*signed_bit_6(x) + 8*signed_bit_8(x)
       + 16*signed_bit_1(y) + 12*signed_bit_3(y)
       + 8*signed_bit_5(y) + 4*signed_bit_7(y)
```

The nine independent signed-bit terms have total magnitude120, giving the exact attainable byte range[8,248]; no source clamp is needed. Generate the COMPLETE chain by §4's recursive area filter over the preceding stored level and §5's linear-light sRGB encoding/nearest-ties-even quantization. The fixture's authored V2 sampler is MAG Linear, MIN LinearMipLinear, U/V ClampToEdge, anisotropy1. These are nine distinct spatial scales, not a constant-color source or a replacement for the unchanged checker gate.

An independent source-byte oracle follows the original pixel(101,307) through level-L coordinates(floor(101/2^L),floor(307/2^L)):

| L | Level coordinates | Expected encoded R=G=B byte |
|---:|---|---:|
| 0 | (101,307) | 168 |
| 1 | (50,153) | 147 |
| 2 | (25,76) | 132 |
| 3 | (12,38) | 115 |
| 4 | (6,19) | 127 |
| 5 | (3,9) | 144 |
| 6 | (1,4) | 136 |
| 7 | (0,2) | 125 |
| 8 | (0,1) | 129 |

Thus levels0..8 have nonidentical neighboring responses in this witness; levels9/10 need not be distinct. The byte sequence is a documentary generator oracle, not an executed producer or GPU result. The alternating checker in case9 becomes constant after level1: it proves linear-light generation independently, but cannot alone discriminate later LOD selection.

## 12. Exact future quality, native and performance acceptance

### 12.1 Sampling-stage numeric gate

Before execution, the test owner SHALL record the actual source/checker bytes and encoding, complete chain/generator identity, selected V2 sampler/role, target/backend/format/sample count, exact UV/projection/derivative footprint and the interior sample ROI with explicit coordinates/excluded boundary policy. No result-dependent ROI choice.

For a1024² alternating black/white source checker, the generated level3 expected color is encoded188 / sampled linear approximately.5. Actual supported GPU explicit-level3 observation AND selected gradient sampling with footprint8 SOURCE texels must each yield per-channel linear absolute error<=.03 on that predeclared interior ROI.

Observe the texture-sampling stage before material factors/lighting/tone/output transfer, or explicitly reconstruct that same source-bound sampled value with an independently qualified stage oracle. A post-tonemap pixel or coefficient is not automatically the sampled material value. Explicit-level sampling is a test oracle, not a production replacement for §8 gradient sampling.

### 12.2 Temporal sampling gate

The required source is §11 case11's NONCONSTANT multiscale1024² Opaque fixture, its exact complete role-correct chain and the authored Linear/LinearMipLinear/ClampToEdge/anisotropy1 sampler. A constant source or the post-level1 constant checker cannot substitute for this temporal LOD proof.

Record before execution the exact opaque texture/source chain, geometry, UV/camera/projection sequence, ROI, frame identities/reprojection mapping, baseline and a predeclared supersampled reference with >=16 independent area samples per evaluated footprint. Reference positions/weights, source/color/filter domain, error computation and percentile estimator must be fixed in that owner-reviewed measurement record, not chosen after output is seen.

For each frame f=0..119, the prescribed NOMINAL isotropic source-texel footprint and LOD are:

```text
lambda_f = 8*f/119
p_f = 2^lambda_f
```

This sweeps footprint1..256, crossing all eight adjacent mip boundaries and the fractional mip ranges. Before execution, the future test owner SHALL predeclare geometry/UV/camera and the actual ROI with qualified derivatives producing and observing those nominal footprints, exact reference-space UV positions/weights and observation stage. Evidence SHALL identify each frame's actual derivative footprint in that ROI; a requested camera path or nominal lambda alone is not observation. Missing/unqualified frames or absent LOD transitions fail or leave the proof UNVERIFIED, never become zero-error samples. Do not relabel lambda from requested exposure or choose a different path/ROI after observing output.

For the120-frame controlled camera/UV footprint sweep, the95th-percentile per-pixel REPROJECTED LINEAR RGB error relative to that reference SHALL be<=.05. Identify exactly the evaluated pixels/frames and valid correspondence; missing/out-of-domain observations cannot silently be counted as perfect samples.

The same fixture additionally requires actual GPU explicit-level sampling checked against independent source mip bytes at least at ALL levels0,1,2,3,4,5,6,7,8, and real gradient samples at both integer and fractional nominal LOD. Compare in the source role's correct color domain BEFORE material factors/lighting/tone/output, or use independently qualified source-bound reconstruction of that stage. Explicit-level probes remain test oracles, not replacements for §8's production gradient rule. A fixed-LOD, constant-source or no-change sweep cannot pass even if its aggregate error is low. The predeclared >=16-area-sample reference,120-frame duration, p95<=.05 criterion and separate JC native judgment remain mandatory.

This numerical sampling criterion does not certify Mask silhouette, normal variance, optical exactness, complete PBR illumination or subjective beauty. A cosmetic pixel/style golden is not the acceptance method.

### 12.3 Native source-to-output gate

Canonical App::run proof uses actual textured floors/walls and glTF-origin furniture, source-qualified channels/tangents/UVs/samplers/chains, and separately admitted R-025/026/027 features where claimed. Missing consumer data is not supplied by mip support.

Observe actual native target/output at scene sample1 AND4, target resize/inactivity/retirement/restoration, no-use, compatible original last-good, actual source/light movement and complete rendered associations. Trace sampling through scene/HDR/tone/coverage/linear-FP16 Image composition and native presentation; do not confuse source acceptance, enqueue, GPU completion, presentation call or actual visible quality.

Baseline ordinary2D and legacy/V1 behavior remain unchanged. JC independently decides native visual quality. Headless output, compiled shaders, broad FPS, uniforms, screenshots alone or a generated concept do not close this gate.

### 12.4 Fixed performance gate

On each pinned adapter/backend at1920×1080, use >=30 warm-up frames followed by >=120 measured frames. Record actual source/profile/workload, target/sample counts, queries/instrumentation, timing scope, baseline and method before evaluation.

Track CPU update, actual GPU scene/target/tone, upload and native presentation as SEPARATE stages. GPU timing must be genuine; CPU wall time or submission duration cannot masquerade as GPU time.

For the isolated texture-sampling workload, warmed all-role LinearMipLinear p95 GPU cost SHALL be<=1.5× the IDENTICAL warmed source/workload single-level variant, separately at sample1 and4. Geometry/material evaluator and unrelated admitted work must be controlled/identified so shadow, scene setup or tone costs are not relabeled texture sampling. The sampling workload/query scope and qualified baseline must be independently reviewable; a full-frame ratio does not establish the isolated criterion.

Unchanged source content requires ZERO steady-state content uploads after warm-up. Any view/model dynamic-buffer writes are identified separately rather than hidden as zero texture uploads; they cannot mask a source-chain reupload. Account complete resident/in-flight bytes and resource churn; the gate is not a license to omit source roles, lower quality or hide work outside the measurement window.

Missing timer, actual backend, pinned comparable workload, native evidence or JC observation leaves the corresponding gate UNVERIFIED. This documentary adoption executes none of them and promises no measured speedup or GPU duration.

## 13. Invariant/prohibition pairs

**INV-R028-PROFILE.** V2 is explicit/versioned sampling paired with the exact V1 evaluator; V1 remains unchanged and selectable.  
**FORBID-R028-PROFILE.** No automatic migration, BRDF/roughness/cone/normal-policy rewrite or feature adoption from a Draft.

**INV-R028-SOURCE.** Original role/image/format/encoding/UV/sampler/generator identity and complete immutable levels qualify each present role.  
**FORBID-R028-SOURCE.** No guessed provenance/defaults/coordinates, present-invalid-to-absent substitution, importer or semantic image inference.

**INV-R028-CHAIN.** Mip MIN uses the exact finite recursive dimensions and complete area-filtered chain; odd edge contributions and all bytes are retained.  
**FORBID-R028-CHAIN.** No partial/duplicate terminal levels, blind odd-edge decimation, hidden POT resize, downres or late GPU generation.

**INV-R028-COLOR.** Color RGB decodes to linear before generation/filtering and encodes once; numeric roles never color-decode.  
**FORBID-R028-COLOR.** No encoded-space averaging, double gamma, wrong view or Image material normalization.

**INV-R028-ALPHA.** Opaque/Mask source filtering is role-explicit; Mask stores alpha-weighted STRAIGHT color and independent linear alpha with unchanged discard semantics.  
**FORBID-R028-ALPHA.** No stored material premultiplication, cutoff/coverage repair, dither/A2C, geometry expansion or unsupported silhouette claim.

**INV-R028-NUMERIC.** MR/AO raw channels average independently, preserving actual packing/role/factor meaning.  
**FORBID-R028-NUMERIC.** No channel/encoding substitution, incompatible shared lease or factor/source roughness baking.

**INV-R028-NORMAL.** Every level preserves BLUE>=128 under unnormalized component first moments, original source scale and guarded world TBN.  
**FORBID-R028-NORMAL.** No generator normalization, scale baking, GPU tangent/fallback normal, Toksvig/variance/roughness inference or unproved specular-AA claim.

**INV-R028-SAMPLER.** Independent MAG, within-level MIN, between-level mode and U/V addressing preserve all six source-selected semantics, full mip access and anisotropy1.  
**FORBID-R028-SAMPLER.** No linked min/mipmap shortcut, authored Nearest upgrade, wrap override, hidden LOD bias or forced LOD0 for a mip request.

**INV-R028-GRADIENT.** Controlled V2 computes UV derivatives before nonuniform presence/discard and uses per-role explicit-gradient-equivalent sampling within a qualified numerical/backend domain.  
**FORBID-R028-GRADIENT.** No undefined derivative masked as success, guessed gradient, application WGSL, post-fragment CPU failure or fallback role drop.

**INV-R028-ABI.** S1-adopted groups0–2/material bytes/five roles and independent group3/output contracts stay exact; profile identity distinguishes V2.  
**FORBID-R028-ABI.** No fifth group, raw GPU entry, ownerless sampler/binding or cube/depth/HDR/2D mip contamination.

**INV-R028-LEASES.** One complete-chain generation is retained and retired through Context3D/flat source/front owners with all old/pending/in-flight uses qualified.  
**FORBID-R028-LEASES.** No mixed generations/levels, in-place mutation, early leased eviction, stale-front relabel or private recovery.

**INV-R028-BUDGET.** Exact full-chain bytes, aligned upload/staging/residency, variants and bounded work reserve before publication/writes.  
**FORBID-R028-BUDGET.** No base-only charge, guessed aggregate cap, unlimited growth or quality reduction on exhaustion.

**INV-R028-TRANSACTION.** Existing lawful Update, actual HAL-266A target and HAL-295A same-Queue front commit preserve one complete source/material/view/target association.  
**FORBID-R028-TRANSACTION.** No background rebuild/clock, extra phase, second publisher, GPU semantic writeback or Image alpha repair.

**INV-R028-ABSENCE.** No unselected/no-role/no-view/inactive V2 work or idle cost, apart from necessary existing lifetime retirement.  
**FORBID-R028-ABSENCE.** No eager source rebuild/pipeline churn, dummy mip-quality claim or ordinary2D hot-path branch.

**INV-R028-PROOF.** Documentary math, source generation, f32/Naga/Device/GPU sampling, temporal/native/performance and JC acceptance remain separately recorded.  
**FORBID-R028-PROOF.** No enum/parser/compile, coefficient, CPU wall time, full FPS or aesthetic golden substituted for the fixed actual stage proof.

## 14. Exact parent/dependency and compatibility matrix

HAL-370 §8/HAL-355 §17.1 adopt only the exact opt-in V2 extensions below. HAL-354/357/266A/295A/263A/309 remain unchanged; the first extended source version is unlinked flat-only and refuses linked G1. S2 authorization and actual source/Device/native proof remain required.

| Owner / affected clause | Preserved boundary | S1 contract and remaining engineering/proof |
|---|---|---|
| HAL-002/002A | Sole owner/ID, phases, immutable values and sovereignty | No constitutional exception proposed; producer facts never become semantic renderer authority. |
| HAL-355 §§7–8.4,11–13 | Typed complete resources, flat structure/models, original-front/lease/budget truth | Exact typed full-chain and independent sampler admission, complete revisions/finite bytes and bounded upload/retirement; current single-level content is insufficient. |
| HAL-355 §§9.1–9.5 | Legacy ABI/wrapper and distinct controlled shader/pipeline identity | Coordinated versioned V2 sampler/derivative/controlled PBR implementation with same material bindings and actual limits/format/IR proof, not arbitrary shader access. |
| HAL-355 §§10–13,15–17 | Actual current target, same-Queue execution, no partial front/2D bleed/unbounded work; mip generation excluded from baseline | Admit only the typed optional source chain/mechanical sampling under the exact S1 parent decision; no blanket baseline feature change or engine mip generator. |
| HAL-354 §4.1, mounted transfer and §4.4 | One source Update before mechanical preparation, complete publication | Any extended material/source tuple is explicitly coordinated; no silent G1 widening or second Update. |
| HAL-357 §§2,4,6–8 | Optional complete flat lowering and qualified associations | Preserve source-role/chain/material identity when composition is used; no shader-time domain traversal or semantic source conversion. |
| HAL-266A §§3–6 | Current immutable target metrics/indexed GPU-local preparation | Admit bounded per-target resource work, no independent DPR/target inference, Timeline or semantic writes. |
| HAL-295A §§3.2–3.4 and INV-008 | Existing Device/Queue, enqueue-before-swap, front registration/lifetime | Full chain/sampler leases and work ordered before one truthful final commit; no material publisher or second offscreen system. |
| HAL-263A §3.2 and INV-002/004/005/006/008 | Sampled premultiplied-linear FINAL Image and exact ingress/modulation | Material straight color/alpha/numeric mip data never use Image normalization; R-027 final remains independently conforming, no new ingress selected. |
| HAL-309 §2 and status/evidence rules | Intent, binding authority, source implementation and executed proof remain distinct | Record delegated S1 adoption independently of absent implementation, ungranted S2 engineering and unexecuted S3/S4; no self-adoption from drafting. |
| R-023 §§6/11–13, S1 binding under HAL-370 | Role-correct sampling owner, finite resource/quality and stage truth | This file supplies the S1-adopted mip contract, not implementation of the rendering family. |
| R-024 §§5–8.4/10, S1 binding under HAL-370 | Exact scalar/channels, r_eff, cone/TBN/tangents, Material64/52-byte stream and V1 single-mip normal | Explicit V2 sampling admission while preserving V1 §8.2.3; no implicit normal mip relaxation or changed material evaluator. |
| R-025 §§5–10, S1 binding under HAL-370 | Fixed depth maps/shadows/direct source and group3 | No depth-map mip/filter/visibility/resource change; real source/light/shadow proof stays separate. |
| R-026 §§3–9, S1 binding under HAL-370 | World-qualified E/G, independent eight SINGLE-MIP cubes, LUT and group3 | No E cube/LUT mip chain or GI variation from V2. Eight roughness cubes are not a general mip implementation. |
| R-027 §§4–9/11–13, S1 binding under HAL-370 | Complete<=60000 radiance certificate, tone-before-average, coverage and linear-FP16 final | New sampled material values remain part of its complete bound/source tuple; no scene/final mip or output-transform change. |

The coordinated S1 decision adopts the exact predecessor/parent exceptions, not source support. Separate S2 authorization must precede source work; real S3 capability proof and S4 native/performance/JC acceptance remain OPEN. No automatic producer implementation or source authority follows.

## 15. Future proof ownership and OPEN gates

| Intended proof | Exact future observation | Existing owner |
|---|---|---|
| CPU chain/role/source | Odd3×5 weights/bytes, full1024² counts, constant/sRGB checker, Mask weighted color/linear alpha, numeric channel isolation, normalBLUE128 and real generator provenance | three_d_context.rs, three_d_geometry.rs, three_d_appearance.rs; independent producer |
| Immutable admission | Full chain/format/sampler/UV identity, exact missing/stale/cross-context/over-budget cause, structural successor versus view/model reuse and no mixed old front | three_d_context.rs, three_d_snapshot.rs, three_d_viewport.rs |
| Controlled shader/ABI | Same role bindings/Material64, distinct V2 profile, derivatives before branches/discard, no unbound/absent-role access and exact6-mode semantics | three_d_appearance.rs, three_d_raster.rs |
| Actual GPU sampling | Pinned Naga25.0.1/wgpu25.0.2/Device/backend sampled levels, within/between filtering, U/V, sRGB-before-filter, numeric normal margins and explicit level/gradient oracles | three_d_raster.rs, three_d_backend.rs |
| Target/lifetime/absence | Exact actual metrics, no-use/inactive/resize/retire, finite upload/residency/in-flight generations and original compatible last-good | three_d_context.rs, three_d_viewport.rs, custom_render_preparation.rs |
| Quality/native/performance | Exact §12 ROI/reference120-frame/error gates, genuine GPU timers/workload ratio and uploads, real App::run1×/4× source/output and JC observation | three_d_backend.rs; tests/app_frame_realization_native.rs; independent JC review |

| Gate | Current disposition / responsible boundary |
|---|---|
| BLOCK-R028-PARENT | Exact HAL-355/R-024 V2/resource/target contract S1 ADOPTED under HAL-370; OPEN — separate S2 authorization, concrete integration and actual S3 owner/transfer/Device compatibility proof. |
| BLOCK-R028-PRODUCER | OPEN — real versioned CPU role-specific area generator, image/UV/sampler provenance, actual complete immutable chains and finite work/error proof. |
| BLOCK-R028-NUMERIC | OPEN — actual source/f32/Unorm/sRGB/normal/derivative domains and margins; ideal positive-Z/area proofs are not backend execution. |
| BLOCK-R028-NAGA-DEVICE | OPEN — pinned controlled modules, independent six-mode mapping/LOD, helper-lane/discard/gradient behavior, all actual formats/views/stages/offsets/limits. |
| BLOCK-R028-RESOURCE-FRONT | OPEN — full-chain charging/upload, complete source/leases/structural identity, target/last-good/no-use and Queue-safe retirement. |
| BLOCK-R028-QUALITY | OPEN — stage numeric/temporal sampling criteria, separately qualified Mask claims and source/channel-specific limitations. |
| BLOCK-R028-NATIVE-PERFORMANCE | OPEN — actual1×/4× native target, real consumer/material/light/output data, genuine GPU timing/ratio/zero uploads and JC visual acceptance. |

No numerical tolerance, sampler approximation, generator fallback or test measurement substitution is delegated to Actual. A concrete failure of the selected intended domain returns to the architect with its exact source/math witness; the source implementation may not silently revise this profile.

## 16. Documentary evidence, references and disposition

| Source | Inspected fact / boundary |
|---|---|
| [content.rs](../../src/three_d/content.rs):58–218 | One2D RGBA8 source level; exact stored byte count; U/V address modes; coupled limited sampler fields. |
| [context.rs](../../src/three_d/context.rs):2590–2719 | Current limits/residency/upload, mip_level_count1/write level0 and min_filter-linked mipmap_filter. |
| [raster.rs](../../src/three_d/raster.rs):387–456 | Current legacy groups0–2, not an implemented V2 material sampling family. |
| R-024 §§6/8.2.3/8.4 | Exact S1 role/encoding/UV and one-mip normal restriction; preserved material ABI/evaluator. |
| R-026 §§4/8–9; R-027 §§4/8–9 | Independent single-mip E assets/group3 and complete radiance/FP16 target/front budgets; no mip authority borrowed. |

The [Khronos glTF2.0.1 sampler reference](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html) identifies the six source MIN choices and U/V semantics; it does not supply a Halcyon importer, generator or selected default. The [official WGSL textureSampleGrad reference](https://gpuweb.github.io/gpuweb/wgsl/#texturesamplegrad) describes explicit-gradient sampling; its current text does not prove pinned Naga25/backend capability. These are references, not adopted Halcyon authority or execution evidence.

Documentary verification checks whole-file readback/hash, actual links, paired INV/FORBID names, complete fixed task coverage, area/normal/sRGB/cost mathematics, six sampler modes, source/ABI/currentness matrix and all OPEN gates. No Rust build/test, CPU mip producer, shader compilation, GPU, native run, performance measurement or screenshot golden was executed by this unit.

Historical creation-unit receipt: only this file was authored by the original R-028 task; its predecessor/ComboBox/TagInput protection and no-history/index/external boundaries applied to that unit. Current disposition is **Adopted / Binding [S1] under HAL-370; NOT IMPLEMENTED / S2 NOT AUTHORIZED / S3–S4 OPEN / NOT IMPLEMENTATION-READY**. Return the coordinated adoption evidence to Daedalus; no successor or implementation follows. JC retains final veto.
