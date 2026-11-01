# SPEC-R-024: Typed PBR Metallic-Roughness Materials and Textures

## Pre-Flight

This pre-flight and the following Halcyon Pre-Flight preserve the historical original authoring unit. Historical adversarial findings/receipts remain in §16 and the D1–D10/dual-space receipt in §17. Their task-time inactive/no-adoption statements do not override the current S1 header and §1; source receipts and mathematical decisions retain their original scope.

- Objective: Specify one complete proposed typed metallic-roughness material/content contract over the existing HAL-355 substrate, including exact channel/default semantics, immutable qualification, finite evaluation obligations and the parent admissions required before implementation. This is not a material demo or engine implementation.
- Mandatory startup and authority entry chain completed: Full current AGENTS.md, PRE-FLIGHT.md, docs/ENGINEERING.md, PROJECT-ENTRY.md, HAL-002, HAL-002A and adopted HAL-309 read; full HAL-355 and full inactive R-023 read; exact affected HAL-357/263A/266A/295A sections read. Actual geometry, texture, sampler, appearance, context/generation/lease, snapshot, controlled Naga, raster, viewport and target/publication paths requalified. No bug fix, widget/input change, example edit or guide migration is undertaken; those conditional reading branches are not triggered.
- Governing authority and status: HAL-002 Foundational and HAL-002A Permanent are supreme; HAL-355/357/263A/266A/295A remain Adopted / Binding and HAL-309 Adopted. HAL-354 is Binding. R-023 is architect-reviewed only as a complete NONBINDING design baseline for downstream drafting. The explicit HAL-R-024-TYPED-PBR-MATERIALS-SPEC-DRAFT-01 mandate authorizes this draft only.
- Authority change, if any: NONE. This entire document is Draft / Proposed / INACTIVE / NOT BINDING. All normative language below describes a proposed future contract; it neither changes existing law nor authorizes an implementation.
- Target layer and existing state verified: Halcyon 0.227.18-beta, master HEAD `312e25c7a6a6d923ff4db26a311cff32fdb717a4`, clean tracked/index/untracked state before creation. R-024 was absent. Exact current source bindings are in §15. Existing one-texture appearance ABI, no tangent stream, single mip level and clamped LDR output are preserved facts.
- Owned mechanisms and files: CREATE ONLY `docs/specs/SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md`. All existing authority, R-023, source, tests, examples, manifest, history and user state are protected byte-exact.
- Named invariants: HAL-002 retained identity, immutable snapshots and phase/owner separation; HAL-355 typed resources, complete requested/committed tuple, reverse-Z, opaque/mask, finite budgets and 2D absence; HAL-263A final premultiplied-linear Image; HAL-266A current target preparation; HAL-295A same-Queue enqueue/publication. Proposed INV-R-024 / FORBID-R-024 pairs appear in §11.
- Forbidden behavior: Self-adoption/parent override; unordered or ownerless material bindings; raw GPU/shader-layout escape; hidden global material registry; guessed color transfer/tangents/UVs; silently dropped required channels; another renderer/device/queue/clock; 2D pollution; implicit lighting/HDR/mips/importer; stale or mixed fronts; invented GPU/backend/native-quality proof.
- Existing mechanisms inspected and reuse decision: Reuse explicit Context3D typed resource generations and leases, validated geometry/texture/samplers, immutable flat snapshot plus complete model state, controlled Naga admission, ordinary Viewport3D preparation and the existing offscreen/front/Image path. Only the explicitly proposed material profile and separately admitted parent ABI may extend those owners.
- Relevant external or dependent boundaries: Application/producer owns file/format decoding, authored parameters, content provenance, placements and semantic/physical meaning. Halcyon owns mechanical material validation/evaluation and GPU resources. R-025 lighting, R-026 environment, R-027 HDR and R-028 sampling quality remain separate, uncreated and unauthorized by this unit. Vera is context only, not framework authority.
- Test ownership and placement: Documentary verification only. Future content/resource proofs belong at existing `src/tests/three_d_context.rs`, `three_d_geometry.rs`, `three_d_snapshot.rs`; shader/raster/backend proofs at `three_d_appearance.rs`, `three_d_raster.rs`, `three_d_backend.rs`; target/front proof at `three_d_viewport.rs` and `custom_render_preparation.rs`; external canonical native proof at `tests/app_frame_realization_native.rs`. §13 specifies future oracles, not current test coverage of PBR.
- Exact runnable verification commands and expected proof: §14 supplies Grip discovery, complete readback/hash and status commands. Expected proof: exactly one new complete inactive Markdown artifact, references/source assertions checked, R-023 and protected files unchanged. No Cargo build, test or native execution is warranted or run.
- Output or artifact completeness boundary: One self-contained contract with definitions, typed role/channel/default tables, storage/sampling interpretation, material response and safety, geometry qualification, immutable identity/lifetime/budgets, exact parent/ABI matrix, closed refusal meanings, proof obligations and adoption gates. No invented callable API or unassigned implementation choice is presented as current capability.
- SemVer and changelog impact: N/A — inactive document only; no release, API, version, manifest or changelog change.
- Git, history-rewrite, destructive, and external effects: NONE. No staging, commit, push, rewrite, deletion, deployment, asset download or cross-project mutation. Reading the primary glTF specification qualifies terminology. Independent review remains required.
- Out of scope: Runtime/shader implementation, parent/R-023 edits, adoption, R-025 onward files, importers/assets, light/shadow/environment/HDR/mip systems, camera/Capture decisions, physical truth, general translucency, UI and Vera changes.

## Halcyon Pre-Flight

- Governing SPEC and read status: Supreme HAL-002/002A, adopted HAL-309, binding HAL-355/357/263A/266A/295A and affected HAL-354 read at the scopes identified in §§2/12/15; full R-023 read and rebound.
- Widget policy or N/A: N/A — inactive material/rendering proposal; no widget behavior change.
- Interaction added and policy authority: NONE. Existing event, Focus/Capture, navigation and semantic command ownership is untouched.
- Applicable FORBID rules: Complete Constitution; HAL-355 2D-CONTAMINATION, HIDDEN-CONTEXT, RAW-GPU-ESCAPE, ARBITRARY-SHADER, UNBOUNDED-GEOMETRY, FRACTIONAL-TRANSPARENCY, DYNAMIC-CHURN, FALSE-PUBLICATION, TARGET-MISMATCH, SEMANTIC-GPU-AUTHORITY, PRIVATE-SCHEDULER and UNLIMITED-BUDGET; HAL-263A association and HAL-266A/295A phase/lifecycle prohibitions.
- Existing framework mechanism inspected: Actual public resource descriptors/registration, context-owned generational leases, semantic-presence validation, fixed vertex/fragment ABI, target preparation, submit/swap and target-bound Image emission.
- Reinvention risk: No general material bus, scene graph/ECS, global registry, raw binding interface, new renderer or second application/GPU infrastructure. Future typed material work stays at the specialized 3D boundary.
- Demo/example compliance: NONE changed or executed. The existing consumer diffuse shader is narrower evidence, not scene lighting or a PBR proof.

**Author:** JC  
**Date:** 2026-10-31  
**Status:** Adopted / Binding [S1 — PbrMetallicRoughnessRealtimeF32V1 under HAL-370]  
**Layer:** Optional specialized 3D material content / mechanical shading contract  
**Owner:** Halcyon 3D Substrate Architecture  
**Technical decision source:** HAL-R-024-TYPED-PBR-MATERIALS-SPEC-DRAFT-01, Daedalus  
**Original supervisory/report provenance:** Daedalus  
**Vera context provenance:** Separate Vera source feasibility evidence.  
**Final owner and veto:** JC  
**Adoption:** PERFORMED 2026-10-31 through Daedalus's coordinated S1 decision under JC's express decision delegation; JC retains final veto.  
**Engineering authorization:** S2 separately authorized and resumed for the exact private HAL-S2-R024-TYPED-PBR-MATERIAL-GEOMETRY-GPU-PROOF-01 unit by Daedalus under JC delegation through ENGINEERING RESUMPTION 02, 2026-10-31; actual GPU/producer evidence OPEN; S3/S4 CLOSED.  
**Implementation / proof:** NOT IMPLEMENTED; S3 source/numerical/compiler/Device/backend and S4 native/performance/JC proof OPEN.  
**Implementation readiness:** NOT IMPLEMENTATION-READY for engineering or user-facing capability admission; S1 architecture adopted, producer execution/conformance and f32/Naga/GPU/target proof OPEN.  
**Current adoption / required report:** HAL-370-R023-R028-S1-COORDINATED-BINDING-ADOPTION-01; Daedalus. Earlier design/correction task identifiers and supervisory routes are historical provenance.

**Binding interpolation amendment — 2026-10-31:** Daedalus, under JC's express technical-decision delegation and continuing veto, selects HAL-R024-MSAA-CENTROID-CONVEXITY-CONTRACT-CORRECTION-01 / SUPERVISOR RESOLUTION 02: PBR position, LOCAL normal, linear vertex RGBA and LOCAL tangent/sign use perspective-centroid; UV0 retains perspective-center. This corrects the covered-domain premises in §§5/7/8/11/13 without changing source constraints, byte layouts or the legacy shader. R-027's independently accepted private S2 output owner is protected; this documentary amendment executes no PBR compiler/GPU/native proof and does not resume R-024 S2 or admit S3/S4.

## 1. Purpose and authority gate

HAL-355 provides typed geometry, textures and a controlled programmable appearance inside one retained offscreen viewport. Its baseline does not provide a typed multi-role physical-material system. R-024 defines the opt-in material contract while preserving every existing baseline appearance, target, depth, publication and Image behavior.

The source factors, channels and defaults retain their core glTF 2.0 meaning. The one named opt-in rendering profile is **PbrMetallicRoughnessRealtimeF32V1**. Its declared real-time approximation, conservative source/transform domain and exact local-frame-first evaluator are specified below; they are not full glTF optical accuracy or universal valid-asset admission. Source roughness zero is accepted unchanged and evaluated through the expressly selected effective roughness, not an ideal delta mirror. This is not a glTF/GLB reader, scene importer or implemented profile. Applications decode and qualify their resources; Halcyon receives explicit immutable values. No mesh, material or rendered image certifies dimensions, collision, furniture identity or physical validity.

Every MUST/SHALL/FORBID below is binding at S1 in [HAL-370](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md)'s exact coordinated scope and HAL-355 §17.1's acknowledgment. HAL-370 §1 records Daedalus's affirmative decision under JC's express technical-acceptance delegation; JC retains final veto, without a claim of personal technical review. R-023's earlier nonbinding review at SHA-256 `00ca077084293f59c793f86560709dd57a8d9d558535fbe2193cf36b2792a6f5` remains historical. The current S1 adoption binds the selected contract, not source implementation, S2 engineering or S3/S4 proof.

The closed scope is opaque and alpha-mask metallic-roughness surface content: base color, normal, metallic-roughness, occlusion and emissive, with exact defaults and attributable resources. R-024 defines how these data participate in the specified material response when lawful incident lighting is supplied. It does not supply direct lights, shadows, environment illumination, GI, HDR/tone mapping or mip chains, nor promise visible PBR quality without those independently admitted systems.

## 2. Governing and reference boundaries

| Authority / reference | Exact affected scope and status | Controlling boundary |
|---|---|---|
| [HAL-002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md), §§3–5, 8–10; [HAL-002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md), §2.2 | Foundational / Permanent | Sole retained ownership, ID relationships, immutable frame inputs, phase separation and sovereignty. No constitutional amendment. |
| [HAL-355](SPEC-HAL-355-Native-3D-Rendering-Substrate.md), §§3, 5–17 | Adopted / Binding | Existing resource, geometry, appearance, flat request, target, publication, budget and baseline output law. §12 lists exact extension prerequisites. |
| [HAL-357](SPEC-HAL-357-Shared-3D-Spatial-Domain-Composition.md), §§1–2, 4.2, 6–8, 12 | Adopted / Binding | Optional one-level producer lowering ends at the flat pair; no renderer material/domain hierarchy and no synthetic domain for flat consumers. |
| [HAL-263A](SPEC-HAL-263A-Image-Alpha-Contract-Correction.md), §§2–5 | Adopted / Binding | Final sampled Image and its alpha association/modulation only; not material texture decoding. |
| [HAL-266A](SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md), §§3–4, INV-001/003/005/006/007/009/010/014 | Adopted / Binding | Final current target metrics; post-layout/pre-paint render-local work from already admitted immutable input. |
| [HAL-295A](SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md), §§3–4 | Adopted / Binding | Participant-owned offscreen resources, renderer privacy, same-Queue enqueue-before-publication, safe retirement and baseline device lifetime. |
| [HAL-354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md), §4.1 | Binding | Update-owned complete publication and existing mounted flat G1 cutoff; not automatic carriage of new material fields. |
| [HAL-309](SPEC-HAL-309-Documentation-System.md), §§2, 7–8, 12–14 | Adopted | Draft, binding authority, implemented source, executed backend proof and JC native acceptance are separate claims. |
| [R-023](SPEC-R-023-3D-Visual-Rendering-Extension-Architecture.md), §§4–13 | Adopted / Binding [S1] under HAL-370 | Common ownership, finite resources, baseline compatibility, color/output seam and staged conformance; only HAL-370 §8 supplies the exact opt-in parent exceptions. |
| [Khronos glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html), §§3.7.2, 3.8, 3.9, 5.19–5.22, Appendix B | External format/material reference, not Halcyon adoption authority | Named channel/default conventions and mathematical model; Halcyon's explicitly narrower admitted profile still governs accepted input. |

The primary reference read identifies itself as glTF 2.0.1 (2021-10-11), generated from the KhronosGroup/glTF `main` source at commit `8e798b02d254cea97659a333cfcb20875b62bdd4` when inspected on 2026-10-31. Its material conventions do not authorize a Halcyon importer, optional glTF extension or shader ABI. Mathematical expressions below state the selected material model independently; they are not executable WGSL or evidence of an implemented pipeline.

HAL-018/190 and Proposed HAL-363/364 acquire no status here. R-013 concerns analytical 2D UI shadows; it supplies no material illumination or object-shadow authority. At R-024's original authoring cut, R-025–028 below named prospective owners only; no such file was created or adopted by R-024. Current S1 status — 2026-10-31: [R-025](SPEC-R-025-Direct-Lighting-and-Geometric-Shadows.md), [R-026](SPEC-R-026-Environment-and-Indirect-Lighting.md), [R-027](SPEC-R-027-HDR-Scene-Color-and-Tone-Mapping.md) and [R-028](SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md) are independently scoped Adopted / Binding contracts coordinated through HAL-370, not implementations. S2 authorization and executed producer/backend/native proof remain OPEN; this V1 evaluator/one-mip normal contract is unchanged.

## 3. Current verified production baseline

| Actual owner and source lines | Current fact | Precise missing material connection |
|---|---|---|
| `src/three_d/content.rs:8–12, 370–447`; HAL-355 §8.1 | Fixed 36-byte position/normal/UV0/linear-quantized-color stream with semantic-presence evidence. No tangent member/stream. | A normal map cannot acquire a qualified tangent basis from baseline fallback normals/UVs. New tangent representation/interpolation needs parent admission. |
| `content.rs:59–134, 137–218` | Decoded tightly packed RGBA8 Unorm or sRGB; explicit UV address and nearest/linear min/mag sampler descriptors. | No typed material-role association, file decoding, multi-role interpretation or mip chain. |
| `content.rs:495–557`; `context.rs:1098–1151, 2205–2236` | One optional appearance texture/sampler pair, captured as leases. | No five-role material descriptor, independently typed factor block or multiple material bindings. |
| `context.rs:896–958, 2085–2202, 3534–3772` | Context/kind/slot/generation-qualified resources, checked replacement, explicit retirement and retained leases. | Reusable ownership mechanism; no current material resource kind or public material admission operation is inferred. |
| `context.rs:2338–2435`; `appearance.rs:355–438` | Semantic requirements and controlled Naga parsing/IR composition/validation. | New material evaluation must have an admitted owned ABI and corresponding structural validation; application globals cannot supply it. |
| HAL-355 §§9.1–9.4; `raster.rs:24–50, 842–887`; `appearance.rs:1685–1732` | Three baseline groups, 80/112/16-byte blocks, one sampled texture/sampler, fixed vertex input; wrapper forces finite clamped RGB and alpha one. | Material factors, role textures and tangent inputs do not fit by implication. Current `DEFAULT_COLOR_FACTOR` is WHITE, not a hidden PBR parameter block. |
| `context.rs:2565–2720` | Active preparation uploads descriptor texels directly to one D2 layer and one mip level (`2629`); sampler mip filter does not create mips. | R-024 cannot claim mip, compressed-image, HDR-texture, UV-transform or extra-layer support. |
| `snapshot.rs:79–200, 411–510`; `viewport.rs:815–970` | Flat geometry/appearance packets, structural leases, matching complete model state and checked request equality/revisions. | Future material generations/profile must be completely associated at this owner boundary, not independently fetched during preparation. |
| `raster.rs:667–722, 1556–1619`; `viewport.rs:1250–1372` | CCW/back culling, reverse-Z depth, sample 1/4, replace writes, one ordinary offscreen pass; submit/swap precedes local commit. | No incident-light binding or lighting/shadow/HDR stage is established. |
| `app.rs:3267–3275`; `widget_tree.rs:1393–1435`; `custom_render_prepare.rs:212–253` | Indexed current-target preparation after final layout; activity derives from render extent and visible coverage. | Extension work must remain inside this existing boundary, with no renderer semantic callbacks or target inference. |
| `viewport.rs:1442–1479, 1502–1528`; `custom_render_pass.rs:518–542` | Target activity/retirement and ordinary full-UV WHITE Image; same captured Queue enqueue before swap/publication. | Material failure cannot relabel old fronts or create another publisher/Image ingress. |
| `examples/showcase/tab_viewport_3d.rs:104–121` | Consumer appearance evaluates a constant-direction diffuse-like term from supplied normals. | This narrower shader is neither engine scene lighting nor evidence of implemented metallic-roughness materials or native PBR quality. |

These are source facts at §15 hashes, not newly executed conformance. Current shader compilation or existing texture support does not prove the S1-adopted extension works. No current method named or typed as a new material API is asserted in this document.

## 4. Owner and complete-material model

### 4.1 Ownership

| Concern | Sole owner | Material obligation |
|---|---|---|
| File/container/image decoding; authored parameters and source mapping | Application/producer | Supply complete decoded immutable content and explicit role/encoding/UV semantics. No Halcyon file importer or guessed asset correction. |
| Material meaning, selection of authored lights, physical/product semantics | Application | Retain upstream authority. Mechanical admission or an attractive image certifies none of these meanings. |
| Material role validation, shader evaluation and interpolation | Specialized Halcyon 3D owner | Evaluate only the admitted version/profile and geometry/resource evidence. No runtime semantic fetch. |
| Texture/sampler/material generations, leases and residency | Explicit Context3D resource owner | Context-bound typed identities, checked replacement/retirement and finite effective budgets; no hidden global registry. |
| Flat structure/model/view publication | Existing producer and canonical frame owner | Publish one complete immutable association before preparation; no peer widget borrow, partial material patches or new clock. |
| Incident direct/environment light and integration | Separately admitted R-025/R-026 owners | Supply qualified illumination before a material can claim an illuminated output. No implicit ambient/light source. |
| Target/front/output | HAL-266A, HAL-355 and HAL-295A | Render only for current compatible active target; atomically publish complete source-qualified front. |
| Final color transform and Image | Future R-027 when needed, then unchanged HAL-263A | Never silently change the existing LDR wrapper or ask generic Image composition to decode/tone-map materials. |

### 4.2 Complete immutable identity

A logical material SHALL contain the explicit `PbrMetallicRoughnessRealtimeF32V1` version/profile when selected, named role membership and required-role declarations, all resolved source factors, opaque/mask classification and cutoff, the exact texture and sampler lease for every present role, and each role's admitted UV/encoding/basis interpretation. Public roles are named typed associations; the private fixed GPU binding order is §8.4, never caller-assigned semantic array indices. This document supplies the S1-adopted ABI and structural association, not current callable Rust implementation.

Material, texture and sampler identities SHALL be independent typed context/kind/slot/nonwrapping-generation values with leases. Equal immutable material identity means equal factors, role membership, bindings, profile and classification. Changing any of those facts creates an admitted successor material generation and the affected structural snapshot successor under HAL-355 §8.3. Replacing a texture or sampler does not mutate an old material's captured lease or silently redirect it to the newest slot generation.

Each drawing packet SHALL have exactly one tagged structural shading association: **LegacyAppearance(existing AppearanceHandle)** OR **PbrMaterial(distinct typed MaterialHandle)**. The latter is an immutable context/kind/nonwrapping-generation-qualified material with retained leases, not a global registry or second scene hierarchy. Profile/factor/binding/classification changes create material and structural snapshot successors with complete requested/committed provenance; one packet cannot be interpreted by both families. Complete ModelState/view changes remain separate, retain structural material resources/bind groups/pipelines after warm-up, and cannot patch animated factors independently. Optional HAL-357 lowering preserves the exact flat tagged association; current flat G1 does not silently gain new fields.

Each provided role remains represented and validated even when a factor makes its immediate numerical contribution zero. A zero emissive factor is not permission to ignore a stale explicit emissive resource. An absent role has the exact §5 default; a present invalid role does not become absent. Required-role declarations override optional absence: a required missing role rejects the candidate.

## 5. Roles, channels and defaults

### 5.1 Role table

All values below are resolved once into a complete immutable logical material. “Absent” means genuinely omitted, not failed, unsupported, stale, denied or over budget. Source factors/defaults retain the stated semantics. The selected PBR ABI additionally requires deterministic context-owned role-correct 1×1 bindings for absent optional roles (§8.4); this is explicit structural profile cost, not a fallback for present invalid data. It creates no allocation/work on unselected baseline/2D paths.

| Named role | Stored channels / sample interpretation | Factor and default | Exact absent-optional-role meaning |
|---|---|---|---|
| Base color | Straight RGBA; RGB stored sRGB and decoded once; A linear. RGB is diffuse color for dielectric and normal-incidence reflectance color for metal. | Base factor RGBA, each in [0,1], default (1,1,1,1). Multiply the sampled value and admitted linear vertex color. | Texture contribution (1,1,1,1); factors/vertex color still apply. No texture does not mean black or missing material. |
| Tangent-space normal | Linear numeric RGB → signed XYZ; OpenGL +Y; alpha unused. | Normal scale finite, default 1; scales decoded X/Y, not Z, before normalization. It is not restricted to [0,1] by an invented color rule. | Use qualified geometric/shading normal; no perturbation and no tangent requirement from this absent role. Never fabricate a normal map. |
| Metallic-roughness | Linear numeric G = perceptual roughness, B = metallic; R/A unused by this role. | Roughness and metallic factors each [0,1], defaults 1 and 1; multiply their named samples independently. | G = 1, B = 1 before factors. No implicit dielectric default: default metallic remains 1 unless producer supplies another factor. |
| Occlusion | Linear numeric R only; G/B/A unused by AO. | Strength s in [0,1], default 1; effective AO = 1 + s × (R − 1). | AO = 1, no occlusion attenuation. Applies only to a separately qualified indirect term. |
| Emissive | RGB stored sRGB, decoded once; A unused. | Linear RGB emissive factor in [0,1], default (0,0,0); multiply decoded RGB. | Texture contribution (1,1,1); factor still applies. Default material emission is zero. |

“Unused” above is an explicit channel semantic, not permission to discard another named role. AO R and metallic-roughness G/B may reference the same qualified linear texture generation with independently explicit role bindings, samplers and coordinates. That does not introduce an unordered packed-role ABI. A base-color/emissive sRGB lease cannot be reused as a linear numeric normal/MR/AO view merely because the bytes look compatible; another admitted storage/view interpretation and its charged ownership are required.

### 5.2 Resolved material values

Let `B` be the sampled base RGBA after RGB decoding, `C` the resolved linear base factor, and `V` the PBR perspective-centroid-interpolated straight-linear vertex RGBA (WHITE when genuinely absent under HAL-355). Each admitted source vertex RGBA component is in [0,1]; §7.2's covered-primitive convexity preserves that range independently for RGB and alpha. Let `Tmr` be the linear metallic-roughness sample, `Tao` the linear occlusion sample and `Te` the decoded emissive RGB. The resolved values are:

```text
base_rgb = B.rgb × C.rgb × V.rgb
mask_alpha = B.a × C.a × V.a
metallic = Tmr.b × metallic_factor
roughness = Tmr.g × roughness_factor
emission = Te.rgb × emissive_factor
ao = 1 + occlusion_strength × (Tao.r − 1)
```

All color products above occur after the applicable texture RGB decode. Numeric factors and existing vertex color receive no sRGB transform. Emission is not multiplied by base color, base alpha or AO. No other channel is implicitly used. In the ideal COVERED-centroid domain, qualified role sampling, centroid vertex RGBA and the unchanged factor ranges give `base_rgb` and `mask_alpha` in [0,1], as well as resolved metallic/roughness/AO in [0,1]; invalid factors reject rather than silently clamp into an apparently valid material. UV0 alone remains perspective-center: its explicit sampler/address rules qualify texture values even when that UV evaluation lies outside the primitive. This is not a vertex-color clamp, a common-point assumption or an executed f32/sampler proof.

### 5.3 Opaque, mask and sidedness

Opaque is the default classification. It ignores material alpha for visibility and every surviving written sample has alpha 1. Mask defaults its finite nonnegative cutoff to 0.5; it discards when `mask_alpha < cutoff` and writes alpha 1 otherwise. A cutoff above 1 deliberately rejects all ordinary [0,1] mask samples; it is not silently clamped. Neither mode enables fractional blending, alpha-to-coverage or general transparency. A declared Blend/transmission/glass requirement is unsupported, not an Opaque success.

Single-sided is the default and retains CCW/back culling. A deliberately double-sided material must agree with the admitted packet raster class and use no culling. The new PBR evaluator flips the fully evaluated mapped shading normal for back-facing lighting after the qualified basis/map evaluation; it does not flip source winding, model transforms or culling behind the caller's back. Contradictory material/packet classification rejects. Legacy arbitrary appearances acquire no new mandatory shading behavior. Final edge/resolve coverage remains HAL-355/HAL-263A, distinct from material alpha.

## 6. Storage, sampling and coordinate contract

### 6.1 Role-qualified color transfer

Color texture RGB SHALL use explicitly declared straight sRGB storage and a matching admitted sRGB-sampling interpretation; alpha stays linear. At a texel boundary, for a normalized stored channel `c`, the transfer is:

```text
decode_srgb(c) = c / 12.92                         for c <= 0.04045
                 ((c + 0.055) / 1.055)^2.4        otherwise
```

Normal, metallic-roughness and AO SHALL use linear numeric sampling with no color decode. For current normalized RGBA8 numeric storage, each byte contributes its normalized numeric value. An sRGB view cannot stand in for a numeric-data view. Role declaration, texture format/view encoding and sampler must agree before GPU materialization; no histogram/content heuristic supplies missing encoding.

The existing `Rgba8UnormSrgb` and `Rgba8Unorm` resource formats are reusable storage mechanisms, not existing multi-role admission. The extension SHALL not both predecode bytes and sample them as sRGB, nor sample encoded color as Unorm and pretend it is linear. sRGB sampling must decode RGB before the relevant linear filtering/evaluation; factors multiply afterward. This is a production sampling-path obligation, not permission to apply a nonlinear decode after filtering encoded values.

Material textures do not enter Image normalization. Base-color alpha is straight material mask data, so base RGB must not be premultiplied by that alpha on material upload. HAL-263A's high-level Image conversion is not a material loader. Conversely the final registered viewport front must already satisfy premultiplied-linear Image sampling, with no repair or second alpha multiplication at composition.

### 6.2 Coordinates, role bindings and sampler truth

UV0 is the minimum profile. Every present sampled role explicitly names its source coordinate set; that set must actually be present and finite in the geometry, not merely baseline fallback `(0,0)`. Coordinate origin/orientation must match the admitted producer mapping; for the glTF-compatible mapping, (0,0) addresses the image's top-left. The OpenGL +Y normal convention describes tangent-vector signs; it does not authorize a hidden image or V-coordinate flip.

UV1, nonidentity per-role texture transforms, atlas indirection and extra vertex attributes require exact separately admitted parent scope. Until then the request is explicitly unsupported. An implementation must preserve per-role coordinate/transform meaning when supported; it cannot silently use UV0, ignore a transform, combine different role coordinates or infer a shared sampler. Producer conversions are explicit new source content, not evidence that Halcyon implemented the original unsupported representation.

Each present role binds an independent explicit texture and sampler lease. Sharing an immutable lease is allowed only when all of its usage, encoding, coordinate and lifetime requirements hold. No semantic relationship follows from two roles sharing a texture, slot or sampler. A producer resolving a file format's omitted sampler must supply the resulting explicit policy; the current context's LINEAR_CLAMP fallback must not silently replace authored wrapping.

This V1 profile admits no mip-chain construction or quality promise. Single-level nearest/linear/address mechanisms require an explicitly matching source sampling contract. R-028's distinct V2 sampling contract is S1 adopted under HAL-370 without changing V1; its implementation and proof remain gated. A required mip/LOD/anisotropic/compressed/other sampling feature cannot be reported as satisfied by `mipmap_filter` over one level; unadopted or unqualified capability refuses. Requested semantics and actual sampler/storage capability remain observable.

## 7. Source domain, local frame and producer tangents

### 7.1 PbrMetallicRoughnessRealtimeF32V1 geometry domain

Every PBR triangle requires real nondegenerate source geometry, an attributable normalized geometric face normal `N_face`, and actual qualified UNIT local vertex normals `Ni` satisfying `dot(Ni,N_face) >= 0.75` for all three vertices. HAL-355's +Z packing fallback does not establish normal presence or this certificate. This extra conservative domain is selected for this profile, not mandated by glTF and not a claim that all otherwise valid glTF primitives pass. A producer may supply validated precomputed normals as explicit source content; preparation cannot invent them.

A present normal-map role additionally requires source UV0 with nonzero triangle Jacobian and a qualified orthonormal in-plane geometric UV tangent `T_uv`, with `N_face·T_uv=0`. Each UNIT local tangent `Ti` must satisfy `dot(Ti,T_uv) >= 0.75`. Its fourth component is exactly +1 or −1 and equal at all three triangle vertices after required seam splitting. Vertex/index, normal-texture UV, seams and signs remain source-qualified. Wrong lengths, nonfinite/zero vectors, degenerate geometry/UV, failed cone or unequal sign have attributable geometry/profile refusal before encoding; valid glTF content outside these selected conditions is unsupported for this profile, not silently repaired.

All selected-profile placements additionally require finite positive scales with `max(scale)/min(scale) <= 64`, plus every HAL-355 transform/representability requirement. Reflection/shear remain unsupported. This ratio is an explicit conservative numerical-domain bound; it is NOT the proof that independently transformed interpolants remain independent. The actual sufficiency argument is LOCAL orthogonalization followed by dual transforms (§8.2).

### 7.2 Exact local-frame-first evaluation order

The DISTINCT PBR family uses `@interpolate(perspective, centroid)` for location0 render-relative position, location1 LOCAL normal, location3 straight-linear vertex RGBA and location4 LOCAL tangent/sign. Location2 UV0 alone uses `@interpolate(perspective, center)`. Each qualifier MUST match exactly between the corresponding VS output and FS input (§8.4.3); both sampling modes are perspective-correct. The existing legacy all-center interface remains unchanged.

For each actually COVERED fragment, centroid evaluation lies within the covered primitive. After lawful clipping with positive effective clip W, perspective-correct interpolation supplies nonnegative normalized weights. Each centroid varying may independently have its own weights `w_i^(position)`, `w_i^N`, `w_i^(color)` and `w_i^T`; no equality or common evaluation point among them is assumed. Clipped vertex values and their interpolation must remain convex combinations of the qualified source triangle values. First form `n = sum(w_i^N Ni)` and, only for a present normal role, `t = sum(w_i^T Ti)`. Do not apply nonuniform model transforms or world-space Gram–Schmidt before this interpolation/local cut.

The centroid receiver position remains on the clipped source triangle in the checked perspective world/view and render-relative convention; it is not a pixel-center extrapolation used as a receiver/view/light/shadow point. Centroid vertex RGBA remains in its source [0,1] range. UV0 intentionally retains center evaluation for V1 role sampling and R-028's independent derivative-before-discard policy; it may represent a different point from the frame, position and color. Only the centroid attributes receive this source-barycentric convexity guarantee. [WGSL §13.3.1.4](https://gpuweb.github.io/gpuweb/wgsl/#interpolation) defines the sampling locations and matching interstage properties; it does not establish pinned Naga25.0.1/wgpu25.0.2/Device conformance. No sample interpolation, per-sample invocation, additional varying, fragment-barycentric builtin, triangle-in-pixel-center source restriction or fallback is selected. Unbounded/nonfinite center-UV or sampler behavior is an explicit numerical/capability BLOCK, not a guessed clamp or secret source restriction.

For mapped surfaces first compute in LOCAL fragment space `g = t - n*(dot(n,t)/dot(n,n))`. Only then transform `n_world = L^-T n` and `g_world = L g`, using existing ObjectBlock normal_to_world and the upper-left 3×3 of model_relative. Normalize the world vectors with qualified magnitude-safe arithmetic. Any subsequent world Gram–Schmidt is solely for proved f32 roundoff; it is a no-op in ideal arithmetic and must not replace the local step. Reconstruct `B_world = sign * cross(N_world,T_world)` from normalized world N/T.

Decode sampled numeric normal RGB as `q = 2*RGB-1`, apply source normal scale only to q.x/q.y, then normalize with stable guarded arithmetic. The mapped direction is `normalize(T_world*q.x + B_world*q.y + N_world*q.z)` using the qualified orthonormal frame; the OpenGL +Y convention is unchanged. A flat signed tangent normal (0,0,1) reproduces the qualified shading normal. Double-sided reversal is applied to the evaluated mapped normal as §5.3 states.

If the normal role is genuinely absent, use the qualified `normalize(L^-T n)` path and NEVER sample the normal default or consume the dummy tangent/sign. No tangent stream evidence, tangent cone, TBN or normal-texture certificate is required by that absent role. The normal cone remains mandatory for every PBR surface. No fabricated arbitrary tangent or fallback normal is admitted. Mirrored UV sign does not admit reflected model placement.

### 7.3 Required producer-side missing-TANGENT route

For eligible glTF-origin normal-mapped assets without TANGENT, the producer SHALL supply a declared supported **default MikkTSpace** path based on positions, normals and the normal texture's UV association. This architectural route is SELECTED, consistent with the [Khronos geometry recommendation](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#meshes); it is not a framework importer or GPU-preparation generator.

The source producer owns the versioned attributable implementation, exact input geometry/UV/normal/primitive identity, generator revision/configuration, necessary seam/split correspondence, finished tangent vec4 output and validation. The finished data must satisfy this profile, including signs/cones and finite declared input/output/work/storage bounds. Failure, degeneracy or unsupported content has an exact source-qualified cause; no normal-map removal or fabricated tangent may disguise it. Halcyon only consumes/validates finished data under the S1-adopted 52-byte ABI.

**BLOCK-R024-TANGENT-PRODUCER — proof OPEN, route architecture SELECTED.** No particular implementation/revision, executed real-asset output, MikkTSpace conformance or finite-failure proof has yet been established. Those are producer execution/proof and admission obligations, not an unresolved architectural preference delegated to an executor. Supervisor-supplied real sofa/armchair missing-TANGENT findings remain the motivating required ingress; no Vera checkout/hash audit, generator execution or asset edit occurs here. The real generated furniture must be checked against the conservative profile rather than assumed to pass it.

## 8. Metallic-roughness evaluation and numerical safety

### 8.1 Material response, not a light system

The following regular-domain reference model is preserved: GGX/Trowbridge-Reitz, separable Smith, Schlick, dielectric F0=.04 and Lambertian dielectric diffuse with the stated metallic partition. Here `r` denotes the reference roughness argument. For **every evaluation in PbrMetallicRoughnessRealtimeF32V1**, substitute §8.2.1's `r_eff` for that argument; the source `roughness` resolved in §5.2 remains unchanged. Let `c = base_rgb`, `m = metallic`, and unit N,V,L be the qualified final shading normal and surface-to-view/light directions in one space. Positive contributing hemispheres use `nv=N·V>0`, `nl=N·L>0`; H is normalized only for a finite nonzero V+L. On the regular nonsingular domain:

```text
alpha = r^2
a2 = alpha^2
f0 = (1 − m) × (0.04,0.04,0.04) + m × c
F = f0 + (1 − f0) × (1 − clamp(V·H,0,1))^5
c_diff = (1 − m) × c
D = a2 / (pi × ((1 − (N·H)^2) + a2 × (N·H)^2)^2)
G1(x) = 2x / (x + sqrt(a2 + (1 − a2) × x^2))
G = G1(nl) × G1(nv)
f_specular = F × D × G / (4 × nl × nv)
f_diffuse = (1 − F) × c_diff / pi
f_material = f_diffuse + f_specular
```

The Smith expression is the selected separable form, not height-correlated or undocumented Schlick-GGX substitution. Input dot products are constrained to their geometrically valid [-1,1] or [0,1] domains before square roots/powers; this handles qualified direction arithmetic, not invalid source factors. §8.2.1 gives the exact cancelled visibility evaluation for positive nl/nv, without a later division by 4*nl*nv. A valid response is nonnegative, has no diffuse at m=1, and retains dielectric F0=.04 at m=0.

The nonnegative-response premise includes §5.2/§7.2's COVERED-centroid color domain: `c` and `m` in [0,1] imply componentwise `f0` and Schlick `F` in [0,1]. With the regularized positive `a2`, qualified unit-domain dots and positive contributing hemispheres, D and the cancelled visibility denominator are positive, and both diffuse and specular are nonnegative. Undefined-direction/noncontributing branches remain §8.2.3's specified zero reflected contribution. This ideal proof does not authorize center-extrapolated negative vertex colors, a shader color clamp or an f32/backend success claim.

This is an energy-aware real-time metallic/dielectric partition, not a proof of exact energy conservation or multiple scattering. No multiple-scattering compensation, alternative lobe, clearcoat, specular-color/IOR extension, anisotropy, sheen or transmission is selected. A later change to this declared response requires an explicit material version/contract decision; shader optimization cannot quietly change it.

### 8.2 Selected real-time domain, exact ideal proof and guarded evaluation

#### 8.2.1 Source roughness versus evaluator roughness — D1/D2

**PbrMetallicRoughnessRealtimeF32V1** is one explicit opt-in versioned approximation. Preserve the complete authored/core scalar factors and resolved source `r` in [0,1], including r=0. All eventual direct AND indirect material evaluations in this profile use:

```text
r_eff = max(r, 0.045)
alpha = r_eff * r_eff
a2 = alpha * alpha
f_spec = F * D / ((nl + sqrt(a2 + (1-a2)*nl*nl))
                 * (nv + sqrt(a2 + (1-a2)*nv*nv)))
```

The last equation is for positive nl,nv and a2>0 and is EXACT algebra for §8.1's separable Smith response: substituting G1 cancels 4*nl*nv. It is not another visibility model. D, Schlick F, F0=.04 and the metallic/diffuse partition are otherwise unchanged. `alpha>=0.002025`, `a2>=0.000004100625` in ideal arithmetic; with unit-domain dots D and both visibility denominator factors are positive. The source r=0 and r=.045 therefore share the same evaluator roughness without changing their stored source identity.

0.045 is the architect-selected FP32 regularization/antialiasing approximation, not an inferred glTF constant, hidden fallback, universal optical truth or ideal delta mirror. The [Filament numerical discussion](https://google.github.io/filament/main/filament.html) reports the FP32 analytical-light precedent; it does not confer Halcyon authority or prove this profile on a backend. No additional floor/epsilon/finite peak/IOR/lobe choice is delegated. A different ideal-mirror profile needs separate authority.

**BLOCK-R024-ZERO-ROUGHNESS — architecture DECIDED for this limited profile; implementation/backend proof OPEN.** Legal core zero is accepted as source input and is not fed to alpha=0. Full glTF optical accuracy is not claimed. Required r=0/r=.045/near-grazing actual-shader and bounded-light proofs remain unexecuted.

#### 8.2.2 Local cone and dual-transform certificate — corrected D3/D5

Let c=3/4, theta=acos(c), `n=sum(w_i^N Ni)` and, for mapped surfaces, `t=sum(w_i^T Ti)`. The COVERED-centroid premise in §7.2 supplies separately convex weights `w_i^N>=0`, `sum(w_i^N)=1` and `w_i^T>=0`, `sum(w_i^T)=1`, without requiring the same centroid point. UNIT source vectors give n·N_face>=c and |n|<=1, hence |n|>=c and direction(n) within theta of N_face. Independently, |t|>=c and direction(t) within theta of orthogonal T_uv. Their angle phi lies in [pi/2-2theta,pi/2+2theta]. Since theta<pi/4, `sin(phi)>=cos(2theta)=2c²-1=1/8`.

LOCAL Gram–Schmidt gives `g=t-n*(n·t)/(n·n)`, `n·g=0`, `|g|=|t|sin(phi)>=c/8=3/32>0`, and `n·n>=9/16`. These are ideal-arithmetic inequalities over the admitted COVERED-centroid interpolation domain, not arbitrary pixel-center extrapolations or independent CPU pixel/filter samples. No enumeration of every future fragment establishes or is needed for this mathematical result; actual clipping/interpolation and f32 qualification remain required.

The independent color weights likewise preserve every straight-linear source vertex RGBA component in [0,1], including alpha; §5.2's qualified texture sampling and factor products therefore preserve nonnegative bounded base color/mask alpha. The position weights preserve membership in the clipped source triangle in the correct perspective interpolation domain, including composition back to qualified source positions. Neither conclusion assumes that position, N, T, color and center UV0 share one evaluation point. Source role sampling still obeys its explicit address/filter and numerical domain; UV0 is not covered by the centroid proof.

Now and ONLY now apply the dual transforms. For invertible proper L, `(L^-T n)·(L g) = n^T L^-1 L g = n·g = 0`. Both transformed vectors are nonzero because the linear maps are invertible. World normalization therefore produces an orthonormal N/T pair; B=sign*cross(N,T) is unit. The <=64 scale ratio remains a numerical profile restriction, not the cause of this exact orthogonality. Without a normal map, the normal cone and invertibility alone prove n and L^-T n nonzero and the tangent branch is absent.

**Mandatory counterexample/repaired-order oracle.** Use N_face=(0,0,1), T_uv=(1,0,0), b=2sqrt(2)/5; source frames NA=(1/5,b,4/5), TA=(4/5,-b,1/5), NB=(1/5,-b,4/5), TB=(4/5,b,1/5), vertex pattern A/B/A, equal signs and weights(1/4,1/2,1/4). Each pair is unit/orthogonal and cone dots are4/5. L=diag(1,1,4) satisfies the selected ratio. Local n=(1/5,0,4/5), t=(4/5,0,1/5), n·n=17/25, n·t=8/25, so g=t-(8/17)n=(12/17,0,-3/17). Thus n_world=(1/5,0,1/5), g_world=(12/17,0,-12/17) are nonzero and their dot is12/85-12/85=0.

The rejected order instead interpolates already transformed n/t to (1/5,0,1/5) and (4/5,0,4/5)=4*n_world, then yields ZERO under world-only Gram–Schmidt. Per-vertex normalization cannot rescue that old symmetric example. This is an exact mathematical oracle, not executed GPU/native evidence. The old claim that local cones survive separate transforms and world-only orthogonalization is expressly withdrawn; no legacy renderer behavior is changed.

##### 8.2.2.1 Independent MSAA center-extrapolation counterexamples

Use equal positive clip W (an orthographic view permits it), local pixel axes right/up, and triangle `A=(0,35/256)`, `B=(-1,28/256)`, `C=(1,28/256)`. Its positive CCW signed double area is `7/128`. Pixel center `P=(0,0)` has exact perspective weights `(-4,5/2,5/2)` and lies OUTSIDE. A possible covered off-center sample `S=(3/8,1/8)` has weights `(4/7,3/112,45/112)`, all strictly positive. Center evaluation can therefore extrapolate even when a fragment has covered samples; center weights are not necessarily convex.

**Frame witness.** Choose `N_A=(0,0,1)`, `N_B=(3/5,0,4/5)`, `N_C=(-3/5,0,4/5)` and `T_A=(1,0,0)`, `T_B=(4/5,0,-3/5)`, `T_C=(4/5,0,3/5)`. Every source N/T pair is unit and orthogonal, with normal/tangent cone dots at least `4/5>3/4`. Source UV0 `(.5,1),(0,0),(1,0)` has nonzero Jacobian and `T_uv=+X`; all tangent signs are +1. Proper placement L=identity and a qualified normal map with blue>=128 satisfy the selected domain. At P, `n=t=(0,0,0)` EXACTLY. At the possible covered S, `n=(-9/40,0,32/35)` and `t=(32/35,0,9/40)` are nonzero. Thus source cones alone do not justify center-based N/T guards; the covered-centroid premise is necessary for the stated proof.

**Independent color witness.** Instead choose all `N_i=(0,0,1)`, L=identity and genuinely absent normal-map role, so semantic T/TBN is bypassed and the normal is exactly +Z everywhere. Legal linear vertex RGBA8 values are A=(255,255,255,255), B=C=(0,0,0,255). Center RGBA at P is exactly `(-4,-4,-4,1)`; at S it is `(4/7,4/7,4/7,1)`. With base and MR roles absent and factors all1, center evaluation gives `c=(-4,-4,-4)`, `m=r=1`. At qualified shading/view/light/half directions `N=V=L=H=+Z`, `r_eff=alpha=a2=1`, `F0=F=-4` per channel, `D=1/pi`, the cancelled specular denominator is4, diffuse is0 and `f_material=-1/pi` per channel. This violates §8.1's nonnegative response independently of the frame witness; valid source colors do not stay bounded under center extrapolation. Centroid vertex RGBA supplies the missing convexity without changing source values, BRDF or Mask semantics.

Both witnesses are exact IDEAL rational/algebraic oracles, not executed shader failures or an adopted negative-center variant. S is a theoretical possible covered position, NOT an assertion about Metal4x or another backend's fixed sample pattern. Future GPU proof must observe backend positions or experimentally establish genuine non-center coverage with center outside. The amended frame/color/position centroid policy claims convexity only for actually covered fragments; no noncovered/helper invocation, sample shading, runtime fallback or triangle-in-pixel-center restriction is inferred.

#### 8.2.3 Normal-map filtering and total guarded operations — D4/D5

For this profile a present normal map uses one current mip level of RGBA8 Unorm NUMERIC data, UV0 and nearest/linear filtering only. Every source blue byte k must be >=128, checked before upload. Ideal decode yields z=2k/255-1>=1/255. A nearest sample or convex single-level linear combination preserves that bound. Source normal scale is finite in [-1024,+1024] and multiplies only decoded X/Y; source scale is not altered. Thus q.z stays positive, q!=0; with the proved orthonormal TBN its mapped direction is also nonzero. The profile rejects unsupported normal-map content/scale with an attributable cause, not a silent blue/Y/scale repair. Address policy remains explicit; no mips, histogram heuristic or sampled-pixel enumeration establishes the certificate.

The controlled evaluator must guard operands BEFORE normalization, reciprocal, square root or GGX evaluation; use max-component scaling where needed for magnitude-safe normalization rather than square huge unnormalized vectors. Clamp qualified dot products to their geometrically valid unit domains before sqrt/pow. Zero-magnitude or undefined view/light/H directions and noncontributing hemispheres have exactly ZERO reflected BRDF contribution for that light; emission is independent. No NaN-then-LDR-sanitization is a successful material response.

For admitted source geometry, qualified normal sampling and bounded transforms, the N/local-g/world-frame/Q guards are unreachable in the IDEAL proof only over the corrected actually COVERED-centroid domain. This premise excludes arbitrary center-extrapolated frame/color/position data and makes no guard-success claim for noncovered/helper-lane invocations. Actual helper execution, center-UV sampling, clipping, interpolation and f32 roundoff margins must be qualified BEFORE S3 PUBLIC CAPABILITY implementation admission. No fallback, post-hoc color clamp or NaN repair follows; S2 is separately authorized and resumed for the exact private HAL-S2-R024-TYPED-PBR-MATERIAL-GEOMETRY-GPU-PROOF-01 unit by Daedalus under JC delegation through ENGINEERING RESUMPTION 02, 2026-10-31; actual GPU/producer evidence OPEN; S3/S4 CLOSED. Failure is an explicit admission BLOCK, never an invented fragment-to-CPU synchronous error or post-publication failure rewrite. Deterministic handling of actually reachable numerical branches must follow the admitted material intent/stage; the specified zero-direction light branch is not a replacement normal or general black-material fallback.

#### 8.2.4 Exact-math solution versus remaining f32 proof

**BLOCK-R024-FINITE-EVALUATOR — ideal architecture SOLVED by covered-centroid premises and local-frame-first/dual transforms; implementation and backend qualification OPEN.** The later concrete proof must cover actual f32 host/source normalization and cone tests, lawful clipping/centroid interpolation with independently bounded N/T/color/position, geometric/UV Jacobians, local |g|>=3/32 margin and dot divisions, representable model matrices/absolute scales and <=64 ratio, dual transforms/world normalization, center-UV role sampling/helper lanes, filtering/normal scale/TBN mapping, zero/grazing/half-vector guards and the regularized GGX arithmetic. No guessed numerical epsilon, unproved exact unit storage or precision-to-native inference is admitted.

If the real f32 implementation cannot meet the chosen domain/certificate, return the concrete failure to the architect; do not revise .75,64,128,1024 or .045, silently substitute a basis, or claim a mathematical proof is a Naga/GPU conformance run. R-025 must separately bound incident radiance/integration and R-027 must supply the needed HDR/output chain; this material proof grants no unbounded radiance guarantee.

Under the binding [HAL-370 §7 coordination stages](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md#7-architecture-engineering-and-capability-proof-stages), S2 is a separately bounded authorization, after explicit parent/feature binding admission, to implement a COMPLETE correct source/CPU/host/GPU proof-producing unit with actual tests and private/unexposed capability until qualified. S3 requires executed same-scope source/CPU/f32 and pinned Naga/Device/ABI/backend PASS before admitting the corresponding COMPLETE user-facing opt-in capability as implemented. S2 is not a mock/placeholder, temporary fallback, public partial feature or permission to change the selected domain; a bounded unit must itself be complete and verified even while the full feature stays gated. Native/quality/performance S4 is separate. This S1 sequencing law grants no S2 engineering permission and weakens none of the required f32/source proofs; S3/S4 remain OPEN.

### 8.3 Incident light, AO, emission and output

For a lawfully admitted incident radiance contribution, reflected output is the material response weighted by its positive cosine and that radiance under the separately owned integration. R-025 supplies direct-light facts/evaluation and shadows; R-026 supplies environment/indirect integration. R-024 supplies neither a global light nor a default ambient term, and there is no scene illumination available through the current appearance ABI merely because these equations are written.

AO attenuates only the explicitly qualified indirect term. It must not automatically darken independent direct illumination or emission, stand in for object shadows, or claim GI. If no indirect term is admitted, there is no indirect contribution for AO to attenuate; the role's declared data and validation remain intact. Emission contributes surface radiance independently of direct light, but does not illuminate another surface or create an application/engine light. Turning emissive geometry into a GI source requires separate transport authority.

Material BRDF or accumulated radiance is not necessarily bounded by 1. Existing HAL-355 §9.3 still owns finite RGB sanitization/clamping and alpha-one baseline output; this material contract does not remove the baseline rule, store HDR or introduce exposure/tone mapping. Before physically based indoor quality acceptance that requires valid scene radiance beyond [0,1], the complete R-027 color/HDR/tone-map chain and coordinated HAL-370/355 contract within existing263A/266A/295A must be implemented and proved, even if a limited LDR experiment does not store HDR. Baseline clamping before that chain cannot establish the required response or recover its lost radiance. Explicitly limited LDR experiments may demonstrate only their declared narrower result; they do not satisfy the indoor quality gate. R-023 §§9/11/12 carry the same dependency. No generic Image stage may supply an implicit tone map, double decode or double alpha association. Claims about physical response, stored LDR output and observed native quality must name their different stages.

### 8.4 Selected dedicated typed PBR ABI — D6/D7/D8

This is a DISTINCT Halcyon-owned shader/pipeline family for PbrMetallicRoughnessRealtimeF32V1, not dynamically injected application WGSL. The existing Device/Queue, resource caches, render participant and offscreen/Image publication are reused. Baseline 36-byte geometry, old View/Object/Appearance layouts, world-normal varying, wrapper, pipeline keys and existing public appearance behavior remain EXACT and selectable. HAL-370 §8/HAL-355 §17.1 supply the adopted opt-in exceptions; separate S2 authorization is still required before source implementation.

#### 8.4.1 Groups and MaterialBlock

| Group/binding | S1 PBR meaning / stage | Preserved baseline boundary |
|---|---|---|
| group0/b0 | Existing exact ViewBlock80 bytes, existing view purpose/visibility | No baseline byte/schema change. |
| group1/b0 | Existing exact ObjectBlock112 bytes; PBR-specific visibility VERTEX\|FRAGMENT | Its current baseline layout is VERTEX ONLY (`raster.rs:402–415`) and remains so. Only the distinct PBR layout grants fragment access to L/model_relative and L^-T/normal_to_world. |
| group2/b0 | MaterialBlock uniform EXACTLY64 bytes, FRAGMENT | The old family retains its16-byte AppearanceBlock and old group2 b0/b1/b2. |
| group2/b1..b5 | Five typed sampleable nonmultisampled D2 textures, FRAGMENT: base color, normal, metallic-roughness, AO, emissive in that order | No unordered public role array or binding-array feature. |
| group2/b6..b10 | Five explicit filtering samplers, FRAGMENT, corresponding respectively to b1..b5 | Present role sampler policy is captured immutably; no hidden replacement. |
| group3 | UNBOUND and unallocated in R-024 | R-025/R-026 separately own the S1-adopted light/environment/shadow schemas, coordinated within the native four-group profile limit. No invented light source or color result. |

| MaterialBlock byte offset | Exact16-byte field | Components / interpretation |
|---|---|---|
| 0 | base_color_factor: vec4<f32> | Source RGBA factor. |
| 16 | emissive_rgb_and_normal_scale: vec4<f32> | XYZ source emissive factor; W source normal scale. |
| 32 | mr_ao_cutoff: vec4<f32> | X metallicFactor; Y source roughnessFactor; Z occlusionStrength; W alphaCutoff. |
| 48 | role_and_mode: vec4<u32> | X role presence bits: base bit0, normal bit1, MR bit2, AO bit3, emissive bit4; all higher bits zero. Y Opaque=0 / Mask=1. Z,W MUST be zero. |

The four vec4 members each have WGSL alignment16 and size16, yielding offsets0/16/32/48, struct alignment16 and size roundUp(16,48+16)=64 under the uniform layout rules. This is host/shader byte layout proof, not evidence that a Rust representation/Naga module compiles. Binding/dynamic offsets must additionally obey the actual Device alignment; a64-byte block does not imply a64-byte dynamic stride. ObjectBlock retains model_relative at0 and the padded normal matrix at64 (112bytes total); only the new PBR stage visibility changes.

#### 8.4.2 Genuine absence, required defaults and immutable leases

Genuinely absent optional roles bind deterministic context-owned role-correct 1×1 default textures/samplers, while their presence bit is FALSE. Their semantic values remain §5: base RGBA ones; MR G/B ones; AO R one; emissive RGB ones before the source factor. Color defaults obey sRGB sampling and data defaults numeric sampling. The absent normal binding is deterministic but is NEVER sampled or sent through TBN; its value cannot claim tangent evidence. The existing deterministic context fallback sampler policy suffices for a constant1×1 absent role; no present role's authored sampler/texture is replaced by it.

These explicit absent-role bindings are mandatory structural resources for the selected PBR family and count against finite metadata/residency/sampler/bind/upload budgets. They are NOT a hidden rendering fallback. A required-missing role rejects. A present stale/invalid/unsupported role always retains its actual failure and NEVER receives an absent default. Shared actual generations are allowed only when encoding/UV/lease requirements match and real resource costs remain charged. No default material resources are allocated for unselected PBR, legacy-only or ordinary2D paths.

#### 8.4.3 Vertex stream, local varyings and structural pipeline identity

| Vertex byte offset | PBR source attribute / format | Vertex input location |
|---|---|---|
| 0 | position Float32x3 | 0 |
| 12 | local normal Float32x3 | 1 |
| 24 | UV0 Float32x2 | 2 |
| 32 | linear vertex color Unorm8x4 | 3 |
| 36 | local tangent xyz plus sign w, Float32x4 | 4 |

The PBR stride is EXACTLY52 bytes (36+16), separate from legacy stride36. Vertex fetch offsets/stride are multiples of4; vertex attribute layout is not a WGSL uniform-struct layout and does not inherit vec4 uniform alignment16 at byte36. Actual vertex-format/device and pipeline validation remains required. Missing tangent may occupy a deterministic dummy only when the normal role is genuinely absent; semantic presence remains false and the evaluator cannot consume it.

| PBR location on VS output AND matching FS input | Exact value | Required interpolation qualifier |
|---|---|---|
| 0 | render-origin-relative position vec3<f32> | `@interpolate(perspective, centroid)` |
| 1 | LOCAL normal vec3<f32>, interpolated before nonuniform transform | `@interpolate(perspective, centroid)` |
| 2 | UV0 vec2<f32> | `@interpolate(perspective, center)` |
| 3 | straight-linear vertex color vec4<f32> | `@interpolate(perspective, centroid)` |
| 4 | LOCAL tangent xyz/sign vec4<f32>; equal per-triangle +/-1 sign | `@interpolate(perspective, centroid)` |

This PBR location1 is explicitly NOT the legacy world-normal varying. The local values feed §7/§8.2's fragment-local Gram–Schmidt and dual transforms using PBR-visible group1. The D=0 interface's five user locations contain16 scalar components (3+3+2+4+4); builtin position/front_facing remain their actual separate raster interfaces. Qualifiers MUST match exactly on both stage interfaces, including UV0 center; no sample invocation is added. The sole additional D-present location is the narrowly admitted geometric normal below. Centroid varyings may use distinct covered evaluation points, and center UV0 need not share any of them. Equal source signs and convex centroid interpolation preserve the ideal +/-1 sign; a sign discontinuity is rejected, not averaged. The legacy all-center bindings, vertex36 and uniform bytes remain unchanged. Reflection remains unsupported and double-sided evaluation follows §5.3.

**Binding R-025 D-only exception, 2026-10-31:** Independent architectural review under JC's express technical delegation and retained veto adopts the exact HAL-370 §3.1/R-025 receiver-face interface. Primary PbrVertex52 and offsets0/12/24/32/36 remain unchanged. ONLY D-present adds stream slot1, stride12 Float32x3 local source-winding face normal, vertex input location5; matching VS output and FS input location5 are vec3<f32> `@interpolate(flat)`, without a sampling modifier. The controlled D expansion draws a nonindexed triangle list in original source index/triangle order: three canonical52 corner copies plus three identical qualified face-normal copies per original triangle. Thus D uses two buffers, six attributes/user varying locations and19 scalar components; D=0 retains its original pack/cache and five/16 interface with zero supplemental work. The source face is derived in checked f64 from original f32 positions, converted to finite nonzero usable f32 and transformed by Object112's true normal matrix; double-sided back-facing receivers reverse it. All corners agree, so clipping and provoking-vertex choice cannot substitute another face. This value serves R-025 geometric bias/coverage, NEVER the independent shading N, normal map, local GS or BRDF. No derivative face derivation, Ni substitution, reserved slot, new group/binding or mandatory feature is admitted. Both expanded buffers, metadata/uploads and retained generations count against existing finite policy; actual Device limits must admit2 vertex buffers/6 attributes/19 interstage components before writes.

Per-packet shading identity is the LegacyAppearance OR PbrMaterial tag in §4.2, never both. Material handles/generations and exact role leases remain structural. Uniform-factor changes create material/structure successors; model/view-only changes reuse material resources/bind groups. The PBR pipeline key includes family/ABI/profile, fixed internal shader identity, cull/raster, target color/depth and sample state. Material identity itself is NOT a pipeline-variant key. The internal evaluator undergoes complete controlled Naga/IR/interface validation; no new public arbitrary-WGSL entry, caller globals or raw GPU layout authority is admitted.

The pinned implementation currently uses wgpu25.0.2/Naga25.0.1. This profile requests no new mandatory device feature, but must check the actual admitted Device limits for3used groups, group2's11bindings,5sampled textures plus5samplers per fragment, uniform binding sizes/counts/alignment,5vertex attributes/52stride and interstage inputs, including every aggregate resource used by the real pipeline. Library default maxima or this arithmetic are not device/backend proof; the S1-adopted R-025/R-026 group3 schemas must be checked separately without exceeding the four-group profile. Concrete Naga/device/native tests remain OPEN.

For §13 D0/D3, the preceding five-attribute/16-component checks describe D=0. D-present additionally requires actual Naga25/wgpu25/Device matching flat location5, two-buffer/six-attribute/19-component validation, original-index deindex correspondence on adjacent shared-index triangles with different faces, clipped/partially covered N4 execution, proper positive nonuniform transforms and double-sided receiving orientation. The R-025 geometric-versus-shading bias counterexample must observe required comparison0 versus the incorrect Ni-derived1 through the real PCF path. No flat face value changes the original five qualifiers, source cones or local shading evaluator; D=0/legacy regressions remain mandatory.

## 9. Admission, refusal and front truth

The specialized owner SHALL validate the complete material/profile and all dependent geometry/resource leases before corresponding wgpu operations. GPU materialization remains demand-driven at the existing active HAL-266A boundary; CPU content registration alone grants no GPU work. Every fallible reservation, validation and candidate-state construction completes before exposing a changed request/front. No preparation semantic callback or live material lookup outside captured immutable generations is admitted.

| Input / lifecycle condition | Required outcome | State that must remain truthful |
|---|---|---|
| Optional role genuinely absent, not declared required | Use exactly §5's semantic default and §8.4's deterministic context-owned1×1 texture/sampler bindings with FALSE presence bit | These are explicit finitely charged structural PBR resources. No failed present resource is disguised as absence, and absent normal never consumes tangent/TBN. |
| Declared-required role missing | Typed missing-required-role refusal | Old requested/committed values are not partially edited. |
| Present invalid factor, role format/channel, UV, normal/tangent/basis or alpha/raster mismatch | Typed invalid-material/geometry-association refusal with actual role/cause | Never substitute another factor, normal map, UV, mask or appearance. |
| Valid data fails the explicitly selected profile cone/UV/scale/normal-texture/coordinate/sampling domain or needs unadopted feature | Typed unsupported-profile refusal with exact cause, distinct from malformed/stale data | No silent repair, forced source factor, dropped channel or claim that all valid glTF primitives pass. Numerical f32/backend certificate proof remains an implementation-admission gate; no fragment CPU error is fabricated. |
| Wrong context/kind, stale/freed/exhausted generation or ended device lifetime | Exact resource/lifetime refusal under existing owners | No successor/recycled slot inherits the old material/source. |
| Finite slot/byte/binding/shader/pipeline/upload/staging/in-flight budget or hard device limit exceeded | Typed capacity/limit refusal before partial commit | Device maxima are not an aggregate budget; explicit fallback is a new caller decision. |
| Equal complete immutable dependency set, stable compatible target/front | No-op reuse; no material admission/upload/write/encode/submission attributable to repetition | A frame tick or equal request is not a new material generation. |
| Valid changed candidate rendered, all writes enqueued and publication queued | Atomic target-local commit of its complete profile/material/geometry/model/view association | Request accepted, prepared, enqueued, published and actually displayed remain separate. |
| New candidate fails with compatible last-good front | Existing FailedWithLastGood with original complete material/source tuple and new failed request cause | Old output is old; it is not relabeled as using the failed material. |
| Inactive/zero/incompatible/retired target or terminal device | Existing no-render/withdrawal/retirement law | No synthetic 1×1 target, incompatible sampling, stale resurrection or private recovery. |

These are category meanings, not new public Rust error spellings. Known validation/compiler/resource errors must remain known; no catch-all success or unknown result may hide them. One view's failure cannot corrupt another view's material/front or unrelated 2D work. A caller may explicitly choose a separately valid baseline successor, but the engine must not present that successor as satisfaction of the rejected PBR request.

## 10. Resource, lifetime and no-use discipline

Texture and sampler leases remain independently owned immutable context resources, and material generations retain every role dependency they use. A material/structure replacement does not revoke an already leased requested, committed, compatible last-good or in-flight generation. Releasing the newest handle alone does not authorize overwriting old texels or rebinding old material identity. Lookup retirement and safe final release follow existing context ownership; no unbounded revision history or retired-material tombstone list is allowed.

Finite effective context policy SHALL account for live material slots/generations, factor/role metadata, CPU decoded content, resident textures and their actually admitted levels, samplers, per-material bindings, shader/IR/pipeline variants, upload bytes, staging and queue-safe in-flight ownership. Shared immutable storage is charged according to actual ownership; multi-role references may not hide duplicate materializations or count an unlimited graph as one small descriptor. All counts/products/offsets use checked arithmetic and live device limits. Total device VRAM and sibling context count remain outside a false context-global guarantee.

Admission/reservation and GPU preparation SHALL be transactional under HAL-355 §§7/10–13. A factor or binding generation change may perform the bounded necessary structural work; stable model/view-only changes must retain material leases, textures, samplers, binding state, shaders and pipelines after warm-up. No hidden dynamic material churn, shader-string regeneration or private clock supplies animated material meaning. The existing immutable Update/publication owner remains the only lawful producer of changed intent.

No selected material extension means no extension-specific registration, allocation, scan, upload, pipeline creation, pass, submission or cadence, including absent-role PBR default resources. No Context3D/view means HAL-355 structural zero. The ordinary SceneGraph, SceneNode, Batcher, DrawPlan, SceneCache, 2D spatial model and RenderGraph hot path receive no material fields/types/branches/dependencies. Baseline solid, vertex-color, textured-unlit, textured-mask and consumer WGSL appearances retain their current ABI, pipeline keys, factors, output and behavior without migration.

An active material view uses the exact HAL-266A SurfaceId/metrics and full physical render extent; material texture dimensions, clipping or OS density cannot become target authority. Inactivity performs no material-driven growth/write/render, while required lifecycle cleanup remains lawful. Removal unregisters publication and releases leases only after existing safe in-flight/publication ownership ends. The captured baseline device lifetime grants no device epoch/replay/recovery promise.

## 11. Invariant/prohibition pairs

**INV-R-024-AUTHORITY.** Feature adoption, affected-parent admission, concrete engineering authorization, implementation and executed/native conformance are separate gates.  
**FORBID-R-024-AUTHORITY.** No self-adoption, draft inheritance, implicit HAL-355 override, R-025–028 activation or runtime permission from this document.

**INV-R-024-BASELINE.** The named opt-in PbrMetallicRoughnessRealtimeF32V1 family preserves every existing legacy appearance/ABI/output/key without migration or new mandatory features. Only its distinct PBR vertex/material/layout interfaces may use §8.4.
**FORBID-R-024-BASELINE.** No default shader/profile replacement, raw layout/WGSL escape or hidden downgrade of a rejected material.

**INV-R-024-COMPLETE.** One immutable qualified material binds named roles, resolved factors, classification/profile and every resource/geometry dependency; equal identity means equal content.  
**FORBID-R-024-COMPLETE.** No unordered meaning-by-index texture array, partial patch, mutable model sharing, render-time semantic callback or mixed-generation front.

**INV-R-024-ROLES.** Only genuine optional absence uses exact defaults; required missing and present invalid/unsupported roles have explicit distinct refusal.  
**FORBID-R-024-ROLES.** No present invalid/stale resource replaced by an absent-role default, ignored provided resource, dropped required channel or success-by-omission. Only genuine optional absence uses the explicitly charged deterministic bindings in §8.4.

**INV-R-024-COLOR.** Color texture RGB is sRGB-decoded once before linear evaluation; factors/vertex colors/data roles and alpha retain their declared numeric meaning. PBR vertex RGBA uses covered perspective-centroid interpolation to preserve each source component in [0,1].  
**FORBID-R-024-COLOR.** No data-role sRGB decode, double color decode, guessed format, encoded-space filtering repair, material Image-premultiplication or center-extrapolated vertex color repaired by a shader clamp.

**INV-R-024-CHANNELS.** Roughness G, metallic B, AO R, signed normal RGB/+Y and emissive/base roles use the exact §5–7 interpretation.  
**FORBID-R-024-CHANNELS.** No silent packing swizzle, normal-Y inversion, wrong factor domain or AO applied to unrelated direct light/emission.

**INV-R-024-BASIS.** All PBR triangles satisfy the source normal cone. Present normal maps additionally require the tangent/UV/sign certificate, selected producer MikkTSpace path where missing, independently convex covered perspective-centroid LOCAL N/T interpolation and LOCAL Gram–Schmidt before L^-T/L dual transforms, with exact ideal proof and separately qualified f32 margins.
**FORBID-R-024-BASIS.** No fallback-as-presence, world-interpolate-then-GS substitute, wrong tangent/normal transform, sign averaging, unadopted reflection, guessed basis, hidden importer or GPU-preparation tangent generation. A genuinely absent normal role must not consume dummy tangent/normal-map data.

**INV-R-024-COORDINATES.** PBR receiver position uses covered perspective-centroid interpolation; UV0 stays perspective-center with each role's explicit supported coordinate/sampler association. Unsupported transforms, sets or sampling profiles refuse.  
**FORBID-R-024-COORDINATES.** No center-extrapolated receiver position, assumed common point across varyings, ignored UV1/transform, hidden atlas, silent wrapping substitution or mip promise from one-level storage.

**INV-R-024-RESPONSE.** Source channels/factors remain unchanged; this named real-time profile explicitly evaluates r_eff=max(r,.045) with the regular GGX/Schlick/metallic partition and exact cancelled separable-Smith visibility. Zero/undefined direction or noncontributing light branches return zero reflected contribution, independently of emission; f32/backend proof remains OPEN.
**FORBID-R-024-RESPONSE.** No hidden or additional floor/epsilon, NaN-as-success, model substitution, silent rejection of legal source r=0, full optical/glTF accuracy claim, invented fragment CPU rejection or final LDR clamp used as numerical proof. The declared .045 approximation is not a hidden repair.

**INV-R-024-LIGHT.** Incident direct/environment transport requires its separate owner; emission is surface radiance and AO only qualifies indirect response.  
**FORBID-R-024-LIGHT.** No implicit/global light, emissive-to-GI authority, decorative-shadow substitution or renderer semantic scene owner.

**INV-R-024-ALPHA.** Material scope is Opaque/Mask, surviving alpha one; final Image is already premultiplied linear under existing coverage/resolve law.  
**FORBID-R-024-ALPHA.** No fractional object transparency, hidden alpha-to-coverage, Image repair or double alpha application.

**INV-R-024-LEASES.** Independent material/texture/sampler generations are context/kind-qualified and retained through all real requested/committed/last-good/in-flight use.  
**FORBID-R-024-LEASES.** No raw GPU handle, stale slot rebinding, generation wrap, global registry or overwrite of leased content.

**INV-R-024-BOUNDS.** Actual metadata/resources/bindings/pipelines/upload/staging/in-flight work are finitely admitted and transactionally charged.  
**FORBID-R-024-BOUNDS.** No unlimited history/cache, device-limits-as-budget or model/view-only material churn.

**INV-R-024-FRAME.** The existing Update publishes complete values; HAL-266A preparation consumes them mechanically; Paint emits only ordinary Image.  
**FORBID-R-024-FRAME.** No second phase/clock/scheduler, Timeline sampling in preparation, late semantic writer or peer widget/tree reference.

**INV-R-024-FRONT.** Requested and committed complete material provenance remains target-local; enqueue precedes publication and compatible last-good remains old truth.  
**FORBID-R-024-FRONT.** No partial material commit, front-as-back, failed request relabel, target mismatch or submission-as-display assertion.

**INV-R-024-ABSENCE.** Unselected extension and ordinary 2D/baseline paths retain zero extension work and unchanged owners/topology.  
**FORBID-R-024-ABSENCE.** No 3D material branch/resource/dependency in ordinary 2D rendering or mandatory runtime service.

**INV-R-024-PROOF.** Every claim identifies source/profile/material/target/backend and its executed stage; JC owns native visual acceptance.  
**FORBID-R-024-PROOF.** No document, coefficient, compiled shader, synthetic headless output or screenshot golden substituted for native material/quality proof.

## 12. Exact parent/ABI compatibility and future admission matrix

Every required item below is a binding coordinated S1 obligation under HAL-370 §8/HAL-355 §17.1, not a current-source capability. The named profile, numerical policy, local-frame-first order, tagged material identity and exact §8.4 interfaces are adopted. S2 authorization, concrete source/API integration, finite effective capacities and executed f32/Naga/GPU proof remain separate; these settled architectural choices are not delegated back to an executor.

| Existing controlling clause | Exact current constraint | Required coordinated future material admission / preserved boundary |
|---|---|---|
| HAL-355 §8.1; §§6.1/8.2 | Legacy36-byte stream; per-vertex normalization; positive TRS; no tangent | The S1 contract selects the opt-in52-byte PBR stream/tangent offset36, all-PBR normal cone, mapped-only UV/tangent/sign/blue certificate, local interpolation/GS and <=64 scale domain. Legacy stream unchanged; producer MikkTSpace output and f32 proof remain qualified obligations. |
| HAL-355 §8.3; §§3.5–3.7/8.4 | Flat geometry/AppearanceHandle/raster/ordinal packets with structural leases, complete model and tuple | The S1 contract selects one tagged LegacyAppearance OR typed PbrMaterial(MaterialHandle) association, immutable role/factor generations and structural successors. Preserve front provenance; no silent G1/domain widening. |
| HAL-355 §9.1 | Legacy groups0/1/2,80/112/16-byte blocks, one texture/sampler; ObjectBlock vertex visibility | S1 DISTINCT PBR layout: View80; same Object112 bytes but VERTEX\|FRAGMENT visibility in that family ONLY; group2 Material64 atb0, five role texturesb1–5/five samplersb6–10; group3unbound. Legacy layouts/stages remain exact. |
| HAL-355 §9.1.1 | Persistent structural bindings and target-isolated queue-safe dynamic storage | PBR factors/role/default resources are structural immutable generations; reuse through model/view changes; charge finite actual metadata/bindings/residency/in-flight work and obey Device offset alignment. |
| HAL-355 §9.2 | Legacy sole vertex entry and four perspective outputs including world-normal location1 | S1 separate PBR vertex family: location1 LOCAL normal, added location4 LOCAL tangent/sign, fragment-local GS then ObjectBlock dual transforms. No reinterpretation of legacy world-normal output, application vertex stage or fabricated normal presence. |
| HAL-355 §9.3 | Legacy one-texture appearance function, finite/clamp[0,1], alpha1/Mask | Admit fixed controlled PBR surface evaluator and declared .045 effective-roughness profile/guards, not a new arbitrary WGSL entry. Material BRDF is not incident-light/final-color output. R-027 remains necessary before indoor quality needing radiance>1; baseline wrapper unchanged. |
| HAL-355 §9.4 | Caller library has no globals/entry/overrides; controlled Naga/IR wrapper/limits | PBR evaluator/interface is Halcyon-owned fixed IR with full validation and finite compiler resources, no public application WGSL globals/layout escape. Concrete Naga/source proof OPEN. |
| HAL-355 §9.5 | Complete legacy pipeline key | Distinct family/ABI/profile/fixed-shader/cull/color/depth/sample key; material identity is not a variant key. All old keys/pipelines remain valid without migration. |
| HAL-355 §§10–11 | Surface-compatible LDR front/back/depth/sample 1/4, current target activity, enqueue/swap/commit, last-good/withdrawal | Preserve those laws for material evaluation; qualify complete material dependencies and failures. Multi-pass lights/shadows/HDR are not admitted here. No changed target source, front owner or publication stage. |
| HAL-355 §13; §§7/14 | Finite typed context resources/work and baseline Device features/limits | Explicitly charge material roles/defaults and generations; actual Device limits for64UBO/5textures/5samplers/11group2bindings/52stride/interstage/stage visibility. Selected ideal-domain proof is not executed f32/backend proof or a numeric capacity. |
| HAL-355 §15 | No 2D contamination/raw GPU/arbitrary shader/partial state/dynamic churn/false publication/private scheduler | All prohibitions continue literally; the new material profile grants no generic escape or semantic GPU authority. |
| HAL-355 §17 | PBR, lighting, multi-texture systems, mip generation and HDR excluded from baseline | Expressly admit R-024's narrow typed material feature with its affected clauses; do not promote excluded sibling systems or call current baseline PBR. |
| HAL-263A §§2–5, INV-002/004–008 | Final sampled Image premultiplied linear, closed ingress, exact tint/coverage equation | No material decode amendment is implied: this owner controls only final Image. Prove unchanged final seam. Any actual new Image ingress/association needs its own amendment; HDR belongs first to R-027/HAL-355. |
| HAL-295A §§3.2–3.4, INV-003–010 | Existing explicit offscreen admission/privacy, same Queue, per-front order, safe retirement and no-participant absence | Material resources remain private to admitted 3D owner; use existing publication. No new renderer/queue/graph authority, public raw GPU resource or device recovery. |
| HAL-266A §§3–4, INV-001/003/005/006/007/009/010/014 | Final current immutable metrics; indexed post-layout/pre-paint cache/lifecycle work only; equal-input reuse | Consume complete qualified material values before preparation; no source/material derivation callback, Timeline access, wrong-target or inactive render. Native root/local activity remains existing law, not a new navigation-eligibility promise. |
| HAL-357 §§1–2/4.2/6–8; HAL-354 §4.1 | Optional lowering to exact flat pair; one timed Update and owner G1 cutoff | Any actual input/metadata extension must be expressly coordinated at its true producer owner. No synthetic domain, semantic relation, peer borrow or renderer hierarchy; unchanged flat consumers remain legal. |
| HAL-002/002A and HAL-309 | Permanent owner/phase/identity laws; honest status/evidence | No constitutional amendment is proposed or proven necessary. Drafting does not confer source conformance, engineering permission or backend support. |

The architecture in §§7/8.2/8.4 is S1 adopted: producer-side default MikkTSpace route, conservative local-frame-first certificate, declared regularized r=0 policy, typed material/packet association and exact PBR ABI. Missing-choice labels are superseded for this profile. S2 engineering authorization, concrete public/runtime integration/capacities, executed producer output/conformance, f32/Naga/GPU and target/native proof remain OPEN. R-023 §13.1 distinguishes these states; no feature is IMPLEMENTATION-READY for engineering or user-facing admission.

## 13. Future proof oracles — none executed by this documentary adoption

| Gate / intended supported path | Falsifiable oracle | Nearest existing proof owner and limit |
|---|---|---|
| D0 — authority / typed ABI / profile | Exact accepted profile/parent/engineering scope; host/Naga offset0/16/32/48/size64, group2b0–10 roles/flags/reserved-zero, vertex52/offset36, LOCAL varyings and PBR-only Object112 VERTEX\|FRAGMENT layout. Pinned Naga25.0.1/wgpu25.0.2 and real Device compile AND execute N1/N4 PBR with VS/FS qualifiers matching exactly: locations0/1/3/4 perspective-centroid,2 perspective-center. Legacy36/ObjectVERTEX/all-center/wrapper/key unchanged. Missing normal bypasses dummy TBN; actual Device limits and finite structural default costs verified | Governing owners/JC and `three_d_context.rs`, `three_d_appearance.rs`, `three_d_raster.rs`, `three_d_backend.rs`. This document's byte arithmetic/qualifiers are not executable shader/API proof. |
| D1 — role defaults and completeness | Each absent optional role yields §5's exact value; required missing fails; present invalid/unsupported remains distinct even when factor is zero. Defaults include metallic/roughness 1 and emissive zero, not guessed dielectric/black texture | `src/tests/three_d_context.rs`, `three_d_snapshot.rs`; CPU descriptor/admission proof only. |
| D2 — color/data sampling | Known sRGB texel 0.5 gives about 0.214041 linear RGB, while numeric 0.5 remains 0.5; alpha unchanged. Separate channel probes isolate MR G/B, AO R, normal RGB and ignored channels; factors/vertex color are linear and applied once. The independent white/black vertex witness must yield bounded centroid RGBA/alpha on actually covered N4 fragments; the rejected ideal center variant yields RGB-4 and metallic BRDF-1/pi. No runtime color clamp substitutes for convexity | `three_d_appearance.rs`, `three_d_raster.rs`, `three_d_backend.rs`; compare actual upload/view/GPU samples with deterministic role oracles and declared quantization tolerance. Observe coverage/qualifiers; no Image normalization or assumed abstract S sample. |
| D3 — source certificate / producer / dual transforms | CPU per-triangle normal cone for ALL PBR; mapped UV Jacobian/tangent cone/equal-sign certificate; selected <=64 scale bound and blue/scale source checks; actual versioned MikkTSpace generation on real missing-TANGENT furniture with seam/split/input/output evidence. Preserve the old world-GS oracle: local g=(12/17,0,-3/17), world dot0/nonzero; rejected world-GS yields0. Additionally execute a genuine N4 center-OUTSIDE/at-least-one-sample-covered triangle: qualify finite nonzero centroid N/T/g, cone and .75/3/32 ideal lower-bound margins, and receiver position within the clipped source triangle | `three_d_geometry.rs`, `three_d_context.rs`, `three_d_appearance.rs`, `three_d_raster.rs`, `three_d_viewport.rs`, `three_d_backend.rs`; pin adapter/backend/Device/count and observe sample positions OR experimentally establish actual coverage. §8.2.2.1's S is not a promised Metal sample; its center-zero witness is an ideal negative oracle, not an adopted runtime variant. Actual f32/real-asset proof remains OPEN. |
| D4 — numerical/source versus actual evaluator | Keep source r=0 distinct while r_eff matches r=.045; compare actual selected evaluator with regular GGX/Schlick/separable-Smith cancellation, nonnegative bounded-source response, metal diffuse0/F0=.04, near-grazing and zero/H guards, scale boundaries, local3/32 margin and normal blue128/127/scale boundaries. Qualify actual clipped/centroid N/T/color/position and center-UV sampling/helper-lane numerics; preserve R-028 derivative-before-discard. Prove dot clamp/roundoff rules, independent emission and double-sided mapped-normal orientation without an unproved fallback | `three_d_appearance.rs`, `three_d_raster.rs`, `three_d_backend.rs`; deterministic oracles/margins fixed from actual f32 host/shader and backend. Covered-domain algebra does not prove helper-lane success, compilation, GPU or optical quality. |
| D5 — AO/emission/mask | AO changes only the independently supplied indirect term; no direct/emissive attenuation or shadow claim. Emission is visible surface contribution without invented scene light. On actual N1/N4 geometry, including observed center-outside N4 coverage, centroid vertex alpha and center-UV sampled alpha preserve the unchanged Mask threshold/discard and surviving alpha1; Opaque ignores mask alpha and double-sided orientation is exact. Observe real typed material/geometry through the controlled PBR shader, accepted private R-027 scene/tone/FP16 final and ordinary Image composition | `three_d_raster.rs`, `three_d_viewport.rs`, `three_d_backend.rs`, with separately admitted illumination where required. R-027's accepted private S2 owner is reused; no substitute test-only material shader, changed tone/coverage path or public S3/S4 claim. |
| D6 — identity, refusal, budget and retirement | Texture/sampler/material successors preserve leased old associations; wrong/stale/required-missing/unsupported/budget failures never partially change request/front. Saturation is finite and typed; retirement/in-flight retention stabilizes without history | `three_d_context.rs`, `three_d_snapshot.rs`, `three_d_viewport.rs`; distinguish CPU request acceptance from GPU publication. |
| D7 — target and front | Material successor changes committed source only after real writes/enqueue/swap; compatible last-good stays old on failure; zero/inactive/local collapse/resize/sample/format/unmount/device lifetime withdraw or retire correctly, then truthful restoration | `three_d_viewport.rs`, `custom_render_preparation.rs`, external canonical native fixture. No old front relabel or render-target metrics from prior frame. |
| D8 — baseline/no-use | Existing unlit/procedural/textured/mask consumers retain baseline ABI/output. No selected extension gives zero material work; no 3D context/view gives structural zero; warmed view/model changes keep material resources/bindings/pipelines stable | Existing 3D/retained source surfaces; no added instrumentation in ordinary 2D hot paths. Actual release/native comparisons belong to a later admitted unit. |
| D9 — native material provenance and output | Real canonical App::run room with actual glTF-origin furniture plus separately source-qualified consumer-owned UV/textured floor/walls; exact asset/generator/role/lease and material/profile/model/view/target evidence through actual GPU/native stages. Indoor quality needing radiance beyond [0,1] additionally requires the admitted implemented R-027 chain | `tests/app_frame_realization_native.rs` under separate authorization; actual adapter/backend/format/samples/frame and JC visual review. No supplied importer/UV data is inferred from engine support; AABB bounds and LDR experiments do not prove contact/shadows/target quality. |

Tests must identify the exact executed stage: descriptor validation, source admission, shader composition, GPU resource creation, sampling/evaluation, request acceptance, target preparation, enqueue, publication, Image composition, native presentation and observed result. Compilation or a headless image does not establish display/quality. Metal/Vulkan/DX12 rows and any later browser claim remain separately qualified under HAL-355 §14; unrun rows remain unverified.

R-025 lighting/shadows, R-026 environment/GI, R-027 HDR and R-028 mip quality supply only their separately accepted proof obligations when actually needed. R-024 cannot claim those gates from material data or use lack of a device as evidence of conformance. No pixel/style snapshot goldens or photo-realism acceptance threshold is introduced here.

## 14. Documentary verification, adoption gate and deferred scope

Use the actual sole Grip proxy surface in the admitted workspace:

```text
ws halcyon
find SPEC-R-024* under docs/specs
read docs/specs/SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md max-lines 1000
read docs/specs/SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md hash
read docs/specs/SPEC-R-023-3D-Visual-Rendering-Extension-Architecture.md hash
git status
```

Complete every emitted continuation. Check baseline claims against their cited §15 source and S1 status/dependency changes against HAL-370 §1/§8 and HAL-355 §17.1. The original creation and paired-correction receipts remain historical. Verify exactly the eight adoption-owned diffs, unchanged math/ABI/proof obligations and protected source/index state. No executable source changes means no build/test/native job is part of documentary proof.

Before code, a separate bounded S2 source/CPU/host/GPU proof-producing unit requires explicit authorization under HAL-370 §7. S1 profile/parent adoption is performed, not proof of interface/capacity integration, real producer MikkTSpace output, f32/Naga/GPU/target support or S3 public capability readiness. The .045/source-zero treatment and ideal dual-space solution remain fixed. Indoor quality beyond[0,1] still requires the admitted R-025/R-026 illumination and R-027 output chain to be implemented and proved. No current setter/texture field/Naga parse bridges these gates.

Outside this material-only contract and not engineering tasks authorized here: glTF/GLB or image loaders; UV1/transforms/atlases/extra streams beyond a separately admitted tangent basis; compressed/HDR/mipped textures; light/shadow/environment/GI systems; HDR/tone mapping; general translucent/refraction/transmission/glass; extended PBR lobes; reflected models, skeletal/morph/deformation systems; device recovery; renderer hierarchy, GPU semantic/physical authority or new UI/GPU infrastructure. R-025–028's exact lighting/E/G/HDR/V2-sampling contracts are separately S1 adopted under HAL-370; V1's material response and one-mip normal semantics remain unchanged. S2 is separately authorized and resumed for the exact private HAL-S2-R024-TYPED-PBR-MATERIAL-GEOMETRY-GPU-PROOF-01 unit by Daedalus under JC delegation through ENGINEERING RESUMPTION 02, 2026-10-31; actual GPU/producer evidence OPEN; S3/S4 CLOSED. No sibling engineering grant follows here. Unlisted features remain excluded, not executor backlog tasks.

Current disposition: **Adopted / Binding [S1] under HAL-370; NOT IMPLEMENTED / S2 separately authorized and resumed for the exact private HAL-S2-R024-TYPED-PBR-MATERIAL-GEOMETRY-GPU-PROOF-01 unit by Daedalus under JC delegation through ENGINEERING RESUMPTION 02, 2026-10-31; actual GPU/producer evidence OPEN; S3/S4 CLOSED / NOT IMPLEMENTATION-READY**. Producer-route, corrected covered-centroid/local-frame-first solution and exact ABI are binding selections; concrete integration/capacity, producer/f32/Naga/GPU/backend/target/consumer/native proof remain OPEN. This status records only the specific private engineering grant, not runtime completion or a successor. PM016 HOLD, G1/native evidence, parked TextArea and release-validation classifications are unchanged.

## 15. Historical authoring source bindings and read coverage

Full-file SHA-256 values were rebound on 2026-10-31 against clean HEAD `312e25c7a6a6d923ff4db26a311cff32fdb717a4` before this sole new document. All cited code lines refer to these bytes. R-023's historical receipt baseline remains its original record and is not rewritten to the current HEAD.

| Entry / authority path | SHA-256 |
|---|---|
| `AGENTS.md` | `66d3a0842f60bf12b34382b20b877a19dfa778e0a2dac972d3c126e3ad6f13a5` |
| `PRE-FLIGHT.md` | `12f1bfecccbac7170a88aaa2d55a5c176686d251b40d25bdeb97258b86087636` |
| `docs/ENGINEERING.md` | `24e9edcccf85d2b0db2f4dac905c943fc234fd217df691e981814c391906b624` |
| `PROJECT-ENTRY.md` | `d844a6774e918b103087facb3a03749f27380dcc1f89489bc99d839d4a3910a1` |
| `docs/specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md` | `8b1c3f3217ecfffb7b06502dce17e70984887f403afba59d023bacfed56f46db` |
| `docs/specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md` | `f6ab1927a311c5945bc224860d642834d4edde5c3371ead6a0576d8ffb05cc56` |
| `docs/specs/SPEC-HAL-309-Documentation-System.md` | `883eabdce15a3b6d145a2de788bcb223a0a86e6c784f7ff8497c93d4ac599fc6` |
| `docs/specs/SPEC-HAL-355-Native-3D-Rendering-Substrate.md` | `edc1bcb236f9ce104d79841ba2649767e0067aa0d1bc6a979b2c3cabbe6ed585` |
| `docs/specs/SPEC-HAL-357-Shared-3D-Spatial-Domain-Composition.md` | `2288f2c325c6f4a145a694420ea6d583afdce91ad8184a45787ee9a3bccd451c` |
| `docs/specs/SPEC-HAL-263A-Image-Alpha-Contract-Correction.md` | `e30603ba9f3e83d48fc5b288dd8a82a37acf721df79ff15dbde18db647ca1456` |
| `docs/specs/SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md` | `d9cf0098ad19a2338acb562187ecb079cc0051f3aa2c83c5894ccc7f6ede6232` |
| `docs/specs/SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md` | `fe115aa0e61225ac8e5e2f3162604f4c36b3072fc7640103c049f4646a357ec4` |
| `docs/specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md` | `6d3e0f2041d2af1aab92a0216c37afff481cb6b0012f0469b7ed25b36c288c82` |
| `docs/specs/SPEC-R-023-3D-Visual-Rendering-Extension-Architecture.md` | `00ca077084293f59c793f86560709dd57a8d9d558535fbe2193cf36b2792a6f5` |

| Actual implementation/reference path | SHA-256 |
|---|---|
| `src/three_d/content.rs` | `eb1f4ef4252a1b1cbb6a97262508f7b4f2e816125e965cab27fb08f3053bda59` |
| `src/three_d/context.rs` | `9cc31da306c5a1beb2ffb599f8df57fd6aa4999cadaf47bc9bacc950647593ef` |
| `src/three_d/appearance.rs` | `243c418472dffa019b3004ec33a3a2ae4c63743a6a42f35c482cd427a07bfc2f` |
| `src/three_d/raster.rs` | `192b891d7d1d399379f6dd1b28cd5a8c58bedac7b121c741499478407bccb25b` |
| `src/three_d/snapshot.rs` | `1da0202cab6dd2881eb04c36d43fcdfa2df2a900fb9e0eae0cb3e764a4dc0189` |
| `src/three_d/viewport.rs` | `39621fff482c963d9555654b2ecee9da1fec6b240de8a56ae036ebb83fd5aa6a` |
| `src/core/app.rs` | `3d6a9947001f148e9c3f2a532e50380302e94b84be7b693b69c4462edd385039` |
| `src/core/widget_tree.rs` | `5f4d80dea5cf9842fa7e1967e232f628a9b8710a8f1d43bbbcd6a6048499a710` |
| `src/renderer/custom_render_prepare.rs` | `b8d9128e06758ceb66e64ac9eac66472eae833865b14412c4d83ee85f2b04888` |
| `src/renderer/custom_render_pass.rs` | `93520bad97dd74565a84828bf0087fc578e5323d1d92fb0ac6b20ac47fcb9503` |
| `examples/showcase/tab_viewport_3d.rs` | `1587b6fe7153e2709f3005123cb066efcfd79dab20911d8763b92ef9f21b499e` |
| `tests/app_frame_realization_native.rs` | `5737eaf55cd499bed8def0aa544c44977edfe6dc7f0fea97d90e8bc3d8149a4f` |
| `Cargo.toml` | `59290cea9b2d1a7750458a586509a4c98786d935faa1170ea1e756c9b62bef0f` |

Fresh full read coverage: AGENTS 1–1504, PRE-FLIGHT 1–207, ENGINEERING 1–284, PROJECT-ENTRY 1–758, HAL-002 1–637, HAL-002A 1–225, HAL-309 1–472, HAL-355 1–2043 and R-023 1–397. Affected parents read: HAL-357 1–174/507–548/684–825/1029–1076; HAL-263A 1–262/381–408; HAL-266A 1–172/195–275/525–744; HAL-295A 1–142/276–470/593–624; HAL-354 1–43/333–448. Actual source ranges and public symbol/member inspection qualified the production facts in §3; no new API was inferred from a title or text search. Existing 3D/internal/retained/native test paths were found, not executed or claimed to cover new material behavior.

## 16. Historical adversarial correction receipt and then-unresolved admission — 2026-10-31

This section preserves the earlier correction receipt and its then-OPEN decision table. It is historical, not a second current contract: the current profile selections/ideal proof and remaining proof-only versus parent/consumer gates are §§7/8.2/8.4/17 and corrected R-023 §13.1.

HAL-R-023-R-024-ADVERSARIAL-CORRECTION-01 corrects only the two inactive drafts under the delegated architectural reviewer's exact A–F decisions. JC retains final ownership/veto. No new architecture, coefficient, Rust interface or authority is selected by the executor.

Beforeimages were requalified at Halcyon 0.227.18-beta, master HEAD `312e25c7a6a6d923ff4db26a311cff32fdb717a4`: R-023 SHA `00ca077084293f59c793f86560709dd57a8d9d558535fbe2193cf36b2792a6f5`, 397 lines/58922 bytes; R-024 SHA `23a7f11e4c3dfd750d67406c6df2283a7f1eed79a93797c2602466b2966bb4f2`, 424 lines/68540 bytes. Initially tracked/index state was clean and R-024 was already untracked. Original §15 hashes remain the original receipt; the R-023 value is its original reviewed beforeimage, not a claim that its corrected bytes are unchanged.

The current correction pre-flight and protected-source/read coverage are recorded completely in R-023 §17. For this artifact the exact deltas are §7's mandatory source-producer MikkTSpace path and OPEN conformance gate; §8.2's two OPEN mathematical implementation blocks; §8.3's pre-quality HDR/output dependency; corresponding BASIS/RESPONSE pairs, parent matrix, D3/D4/D9 and adoption gate. Channel roles/defaults, color decoding, regular GGX/Smith/Schlick equations, ownership, leases, alpha and baseline compatibility remain intact.

| Outstanding admission | Exact owner and evidence needed | Current state |
|---|---|---|
| Parent version / typed factors, bindings, tangent ABI / finite budgets | Halcyon governing 3D/core owners and JC; exact coordinated HAL-355 §§8.1/8.3/9.1–9.5/13/17 and concrete compiler/resource interface | BLOCK-R024-PARENT-ABI, OPEN; no current field is an inferred extension. |
| Required producer route | Actual source producer with Halcyon architect/JC admission; exact source-qualified default MikkTSpace conformance, seam/sign/correspondence, bounded generation/validation failure and finished-data ABI | BLOCK-R024-TANGENT-PRODUCER, OPEN (§7). |
| Global validity / guarded finite evaluator | Halcyon 3D architect/JC; sufficient supported interpolation/filter/basis domain, mathematical rules and implementable rejection cut with proof | BLOCK-R024-FINITE-EVALUATOR, OPEN (§8.2); vertex-only checks do not close it. |
| Legal r=0 and near-singular domain | Halcyon 3D architect/JC with illumination/integration owner; exact end-to-end supported-domain policy and proof before code/R-025 coherent response | BLOCK-R024-ZERO-ROUGHNESS, OPEN (§8.2); not executor-selected regularization or exclusion. |
| Complete material/light/model/view source transfer | Actual HAL-355/354/266A and affected HAL-357 owners, prospective R-025/026; exact immutable input/identity/admission/settlement | BLOCK-R023-MATERIAL-LIGHT-TRANSFER, OPEN; current flat G1 is not silently widened. |
| Required indoor color/output chain | R-027 plus HAL-355/263A/266A/295A owners; correct admitted implemented radiance-to-final-Image chain before quality needing >1 | BLOCK-R023-QUALITY-OUTPUT, OPEN; limited LDR evidence is a proper subset. |
| Consumer surfaces and actual feature/native acceptance | Source/asset owner supplies real furniture and UV/textured floor/walls; authorized implementation owners prove D0–D9/C0–C7; JC observes native quality | BLOCK-R023-CONSUMER-SURFACES / BLOCK-R023-NATIVE-ACCEPTANCE, OPEN. No AABB/contact/shadow/visual equivalence. |

The glTF geometry recommendation and legal roughness domain were rechecked in the primary Khronos 2.0.1 reference identified in §2. Supervisor-supplied Vera asset/surface facts are labeled as such; no consumer asset download, source mutation or new Vera audit occurred. No build/test/native evidence is produced by this documentary correction. Both drafts remain Draft / Proposed / INACTIVE / NOT BINDING, neither implementation-ready; stop at delivery for independent review, with no R-025 or runtime successor.

## 17. Historical architect decision lock and dual-space correction receipt — 2026-10-31

HAL-R024-ARCH-DECISIONS-LOCK-01 D1–D10 are incorporated with D3/D5/D7 replaced ONLY by HAL-R024-D3-D5-DUAL-SPACE-CERTIFICATE-CORRECTION-02's local-frame-first premise and PBR-only fragment interface. JC retains final veto. These are architect decisions, not executor-selected policies. Both drafts remain Draft / Proposed / INACTIVE / NOT BINDING; no parent change or engineering permission results.

Exact beforeimages at Halcyon0.227.18-beta/master312e25c7a6a6d923ff4db26a311cff32fdb717a4: R-023 `32fca8ebf6aaed25f220244fba54c0c6854374a1b6249d20e123f597efde08e5` (448lines/71270bytes), R-024 `d94296f49eb4fcb220d54bddcba2edbd1c242d0fa73f10083c068b5c35902904` (460lines/79186bytes). The prior pre-edit STOP changed neither. Only these two document paths are owned now; all preceding author/source hashes remain historical receipts.

| Decision | Selected proposed contract / still-open proof |
|---|---|
| D1/D2 | Named opt-in realtimeF32V1; unchanged source r including0, explicit .045 r_eff and exact separable-Smith cancellation (§8.2.1). Actual shader/backend accuracy OPEN. |
| D3/D5 corrected | All-PBR normal cone; mapped tangent/UV/sign domain; LOCAL GS >=3/32 before dual transforms; exact counterexample solution and deterministic contributing-direction guards (§§7/8.2). Actual f32 margins/IR/backend proof OPEN, not another missing ideal-math preference. |
| D4 | Single-level numeric normal map, every blue byte>=128, scale[-1024,1024]; convex-z proof (§8.2.3). Actual upload/sampling/error margins OPEN. |
| D6/D7 corrected |64-byte group2 material block and5+5named bindings;52-byte opt-in vertex stream, LOCAL normal/tangent varyings; same Object112 bytes but new PBR-only VERTEX\|FRAGMENT layout (§8.4). Parent/source/Naga/Device proof OPEN; legacy layout untouched. |
| D8 | Structural LegacyAppearance OR typed immutable PbrMaterial handle, factor/material successors and stable leases/pipelines; fixed internal evaluator, no public arbitrary WGSL; group3unbound (§§4.2/8.4). Concrete integration/finite capacities and front proof OPEN. |
| D9 | Material BRDF only; complete material/light source transfer, R-025/R-026 and necessary R-027/native acceptance remain separate OPEN gates. No invented light/final color. |
| D10 | Producer-side default MikkTSpace path SELECTED; actual generator revision/conformance and real sofa/armchair output proof OPEN, not architecture delegated to executor. |

Current required16-field pre-flight and seven Halcyon fields are recorded in corrected R-023 §18 for this single paired unit. Fresh source seams include `raster.rs:24–50,184–218,387–456` (Object VERTEX-only and legacy pipeline), `appearance.rs:1811–1902,2030–2043,2094–2099` (exact blocks/world-normal baseline) and the unchanged source/authority hashes listed in §15, freshly rebound for protection. No Rust source/test/example/asset/Vera/parent edit, build, Cargo test or native launch occurred.

External references are primary-source terminology/math/layout evidence ONLY: [Khronos glTF2.0.1 geometry/material/Appendix B source at8e798b0](https://raw.githubusercontent.com/KhronosGroup/glTF/8e798b02d254cea97659a333cfcb20875b62bdd4/specification/2.0/Specification.adoc); [Filament roughness numerical precedent](https://google.github.io/filament/main/filament.html); [WGSL alignment/uniform rules](https://www.w3.org/TR/WGSL/#alignment-and-size); [pinned wgpu25.0.2 limits](https://raw.githubusercontent.com/gfx-rs/wgpu/v25.0.2/wgpu-types/src/lib.rs). Registry rereads timed out; the same exact-commit Khronos source supplies the verified reference. No external reference adopts a Halcyon feature.

Current disposition: selected proposed architecture and exact ideal proof complete for independent review; producer/code/parent/backend/native conformance NOT established. No self-acceptance or R-025 successor.
