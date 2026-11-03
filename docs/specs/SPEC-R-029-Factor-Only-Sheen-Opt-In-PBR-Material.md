# SPEC-R-029: Factor-Only Sheen Opt-In PBR Material

**Author:** JC
**Date:** 2026-11-03
**Status:** Draft / INACTIVE / NOT BINDING — S0 documentary candidate only
**Proposed profile:** PbrMetallicRoughnessSheenF32V1
**Architecture selection:** HAL-R029 factor-only sheen S0 draft for Vera,
issued by Daedalus chat the historical review.
**Current supervising review/report destination:** Daedalus chat
, supplied by JC during this unit.
**Executor:** Halcyon Actual.
**Implementation and conformance:** NOT AUTHORIZED / NOT RUN under this draft.
**S1/S2/S3/S4 for this profile:** NOT GRANTED. JC retains final veto.

## Pre-Flight

- Objective: Specify the complete selected factor-only sheen material, its exact
  reference equations, source/lighting association, resource custody, proof gates
  and unresolved numerical decisions in this one new inactive document.
- Standing objective: Preserve the original artist material and high-quality
  GPU-first real-time PBR without weakening source, actual host, shadow, HDR or
  publication correctness. This document does not establish Bed support.
- Current role and delegation: Daedalus selected the mathematical design;
  Actual records it and identifies exact gaps. JC retains reserved approval.
  The changed report destination above does not change the selected mathematics.
- Continuation disposition: Return this S0 artifact for independent review.
  No implementation, source intake, benchmark or successor work follows.
- Mandatory startup and authority entry chain completed: Current Work Doctrine
  AGENTS/PRE-FLIGHT/ENGINEERING and PROJECT-ENTRY requalified; unchanged prior
  full constitutional reads retained; affected R024/025/026/027/028, HAL355 and
  HAL370 clauses and public material/source owners inspected.
- Governing authority and status: HAL002/002A supreme; adopted parent contracts
  listed in §1 remain binding. This draft supplies no adopted parent delta.
- Authority change, if any: None. Only S0 document authoring is authorized.
- Target layer and existing state verified: Halcyon e71b1791,
  0.230.1-beta; current five-role descriptor and MaterialBlock64 contain no
  sheen profile or fields. Source/test files are outside this unit.
- Owned mechanisms and files: Create only this SPEC-R-029 document. Preserve
  existing foreign R024/R028/HAL370 edits and the historical proposal.
- Named invariants: PROFILE, SOURCE, LOBE, ENERGY, LIGHT, NUMERIC, RESOURCES,
  CURRENTNESS, ABSENCE and PROOF in §12.
- Forbidden behavior: No V1 mutation, simplified visibility, unscaled additive
  sheen, source repair, shader/API/ABI change, silent unsupported-role omission,
  implementation, private model access, acceptance or runtime claim.
- Existing mechanisms inspected and reuse decision: Existing typed material and
  role leases, immutable source admission, R025/R026 light owners, R027 final
  publisher and HAL355 target/capacity ownership remain the mechanisms.
- Relevant external or dependent boundaries: The application owns original
  factors/decoding/container data; Halcyon owns admitted evaluation and resources.
  Official Khronos schema and implementation notes are references, not authority.
- Test ownership and placement: Future proof belongs in existing material,
  Context3D, R025/R026, R027 and real N1/N4 owners after separate authorization.
  No executable tests are added or run here.
- Exact runnable verification commands and expected proof: Through Grip select
  halcyon, read this document/headings and inspect its new-file diff. Perform one
  bounded Markdown/link/status audit and whitespace check. Expect exactly this
  new draft, no accepted-status claim and no other owned file change.
- Output or artifact completeness boundary: One complete selected reference
  contract with explicit open decisions. Open implementation mathematics is
  reported as a blocker, never replaced with a guessed value or approximation.
- SemVer and changelog impact: N/A; inactive design adds no executable behavior,
  supported profile, public interface or data format. No metadata changes.
- Git, history-rewrite, destructive, and external effects: One local coherent
  documentary commit only; no publication, history rewrite or foreign mutation.
- Out of scope: All source/tests/shaders, R024 amendments, private Bed bytes,
  importer/HAC wire, native UI, assets, performance work and runtime admission.

## Halcyon Pre-Flight

- Governing SPEC and read status: HAL002/002A; HAL355 resource/generation law;
  R024 source/material and 2026-11-03 proof boundary; R025 real shadows/radiance;
  R026 indirect; R027 FP16/Image; R028 sampling; HAL370 stages.
- Widget policy or N/A: N/A, material documentation only.
- Interaction added and policy authority: None.
- Applicable FORBID rules: No authority bleed, source/normal repair, extra light,
  unbudgeted resource, stale front, universal GPU proof or self-adoption.
- Existing framework mechanism inspected: Typed descriptor/five roles,
  MaterialBlock64/material leases and existing source/target/final owners.
- Reinvention risk: A separately qualified material profile reuses those owners;
  no new renderer, source registry, scheduler or lighting system.
- Demo/example compliance: N/A; no example, runtime or private source changes.

## 1. Authority, status and proposed scope

The governing parents are [HAL002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md),
[HAL002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md),
[HAL355](SPEC-HAL-355-Native-3D-Rendering-Substrate.md),
[R024](SPEC-R-024-Typed-PBR-Metallic-Roughness-Materials-and-Textures.md),
[R025](SPEC-R-025-Direct-Lighting-and-Geometric-Shadows.md),
[R026](SPEC-R-026-Environment-and-Indirect-Lighting.md),
[R027](SPEC-R-027-HDR-Scene-Color-and-Tone-Mapping.md),
[R028](SPEC-R-028-Texture-Sampling-Quality-and-Rendering-Conformance.md) and
[HAL370](SPEC-HAL-370-Opt-In-3D-Visual-Profile-Admission.md).
Their current adopted scopes are unchanged.

SHALL/MUST in this draft describe proposed obligations, conditional on a later
attributable coordinated S1 decision. They do not alter current production law.
HAL370's existing closed profile/ABI family does not automatically include R029.
The numerical and interface decisions in §14 remain open; no S2 code grant,
public S3 envelope or native S4 approval is supplied.

R024 §8.1 expressly selects GGX/separable-Smith/Schlick plus Lambert and excludes
sheen. R029 therefore proposes a distinct tagged profile,
**PbrMetallicRoughnessSheenF32V1**, rather than adding fields to
PbrMetallicRoughnessRealtimeF32V1. It layers the selected sheen over the
unchanged R024 base response; it does not reinterpret an old material.

This is a versioned real-time material approximation with an explicit 0.045
sheen evaluator floor. It is not a claim of exact cloth microgeometry,
multiple scattering, exact optical glTF equivalence at every roughness, or
universal device arithmetic.

## 2. Intended subset and current source evidence

The dispatch reports two factor-only KHR_materials_sheen materials in the
original private Bed, with:

| Source fact supplied by the owner | Exact value / implication |
|---|---|
| sheenColorFactor | (0.19999998807907104, 0.19999998807907104, 0.19999998807907104), linear RGB |
| sheenRoughnessFactor | 0.5, independent of base roughness |
| Sheen textures | None authored; neither sheen texture role is needed for this subset |
| Base-color texture | Genuinely absent; existing base factors/default rules still apply |
| Existing MR/normal resources | Two shared original 4096-source PNGs; their distinct role/encoding interpretation remains |
| Authored TANGENT | Absent; no original tangent may be invented or silently substituted |

These are supplied intake facts, not findings from opening the model in this
unit. No private file, URI, blob, image, mesh or binary is copied or inspected.
They do not establish a valid normal certificate, a complete radiance bound,
a backend result or current Bed rendering.

For the supplied roughness, s_eff=0.5 and alpha_g=0.25 exactly in the ideal
reference. The floor therefore does not change this authored roughness.
The color value above is not replaced with the different rounded value 0.2.

The proposed initial subset adds only the two scalar-factor semantics to an
otherwise independently valid R024 material. All five old texture roles,
mip/sampler meanings, alpha classification and sidedness remain. Absence of an
authored tangent still requires an actually admitted R024 A/B/C or
genuine-normal-absence route; this profile grants no frame repair.

## 3. Owners and reuse boundary

| Concern | Owner and obligation |
|---|---|
| Original material meaning, extension presence, values, decoding and packaging | Application/source producer; no renderer import or inferred asset semantics |
| Profile and typed descriptor admission | Existing specialized Halcyon material owner, after a future explicit interface decision |
| Base response, normal frame, role sampling | Existing R024/R028 mechanisms with their original source checks |
| Sheen response and its bound | Controlled versioned material evaluator under this new profile, after §14 closure |
| Direct illumination and genuine geometry shadows | R025; no new light, changed cascade or substituted visibility |
| Indirect illumination | R026; composition with sheen is unqualified and blocked under §6.2 |
| Resources, immutable generations and leases | Existing Context3D; no global material/LUT registry |
| Per-target preparation, submission and final output | Existing HAL266A/HAL355/HAL295A owner and R027 FP16/Image path |

One packet retains one immutable material/profile association. A scene containing
old V1 and new-profile packets must not retag all packets or reinterpret an old
64-byte block. Its exact mixed-profile layout/pipeline admission is part of the
unresolved future interface decision, not a permission granted here.

## 4. Complete immutable material source

### 4.1 Factors, defaults and presence

The source contract is:

| Input | Proposed admissible source value | Default when genuinely omitted inside a present sheen extension |
|---|---|---|
| sheenColorFactor C | Exactly three finite linear-RGB components, each in [0,1] | (0,0,0) |
| sheenRoughnessFactor s | One finite scalar in [0,1] | 0 |
| sheenColorTexture | Unsupported in this factor-only profile | No role/binding |
| sheenRoughnessTexture | Unsupported in this factor-only profile | No role/binding |

The factor limits/defaults follow the official [Khronos schema][R2].
Neither factor is gamma-decoded. The source roughness is not base metallic-
roughness G, a shininess exponent, or a derived value from a texture/name.

A declared sheen texture is a typed Unsupported-source/profile result, even
when its factor is zero, its bytes are unavailable, or a producer marks that
extension optional. Missing data cannot make a declared role genuinely absent.
Do not fetch/decode an unsupported role merely to manufacture a default.
Required missing old roles still report their original typed source cause.

An absent sheen extension uses the exact old V1 path. A present, explicitly
selected new-profile material with C=(0,0,0) remains a distinct source/profile
identity even though its sheen contribution is zero. Zero contribution does
not excuse invalid or unsupported explicit dependencies.

KHR_materials_unlit and KHR_materials_pbrSpecularGlossiness are incompatible with
the referenced extension. Clearcoat, transmission and other unselected layer
compositions gain no admission through R029. Already supported unrelated
families remain unchanged; no new mixed extension is inferred.

### 4.2 Identity, successor and source admission

A future admitted capture SHALL bind the exact profile/version, source
identity/revision and extension presence; original C/s and their packed
representations; all original base/normal/MR/AO/emissive factors and roles;
sampling/encoding/frame/certificate dependencies; Opaque/Mask/cutoff/sidedness;
geometry/model/structural association; the selected evaluator/coefficient and
E-representation versions; Context family and every resource generation/lease.

A changed sheen factor, presence, profile, certificate or dependent resource
creates a complete material and affected structural successor. Equal IDs,
equal roughness or equal optical output do not authenticate different source
captures. No mutable factor patch or old-front relabel is lawful.

The first new immutable generation receives full original source validation,
including the normal/mip/sampler and complete radiance checks plus the new
profile checks. Exact independently checked still-live captures may be reused
on FOV-only changes under R024 §8.2.4/HAL370 §9. No repeated unchanged texel scan,
global trust cache or view-dependent GPU simulator is introduced.

## 5. Selected complete ideal material equations

This section defines real-arithmetic reference functions, not executable WGSL,
an approved f32 evaluation order or an admitted approximation table.

### 5.1 Directions and noncontributing branches

Use the SAME qualified final mapped/back-face-correct shading normal N and
surface-to-view/light unit directions V,L as R024. Source geometric face
normals remain the separate R025 shadow/bias inputs.

Set nv=N·V and nl=N·L. Reflection contributes zero if nv<=0 or nl<=0, before
forming a reciprocal, half-vector, power or logarithmic-fit evaluation.
R025's no-light, out-of-range and coincident-point zero branches remain earlier
noncontributing cases. Independent emission is not removed.

For nv>0 and nl>0, H=(V+L)/||V+L|| is mathematically defined because
N·(V+L)=nv+nl>0. Let nh=N·H. Qualified ideal dots lie in their unit domains.
Invalid/nonfinite source or actual host data is not converted into a zero-light
branch. New f32 endpoint/underflow guards remain §14 decisions.

For C=(0,0,0), the sheen response is zero and base attenuation is one without
evaluating E, D or lambda. Base roles and all declared source dependencies must
already be valid. This is a sheen-math branch, not a source-validation shortcut.

### 5.2 Independent sheen roughness and Charlie distribution

~~~text
s_eff = max(s, 0.045)
alpha_g = s_eff^2
D_chi(nh,s) = (2 + 1/alpha_g)
             * (1 - nh^2)^(1/(2*alpha_g)) / (2*pi)
~~~

Thus alpha_g is in [0.002025,1] in the ideal reference. It is NOT squared again
as the GGX a2 parameter, and the base r_eff remains independently unchanged.

D_chi is nonnegative and finite for nh in [0,1]. At nh=1 it is zero, with a
strictly positive exponent. Its maximum is
D_max(s)=(2+1/alpha_g)/(2*pi). The projected NDF normalization is exactly:

~~~text
integral_hemisphere D_chi(N·M,s) * (N·M) dω_M
 = (2+1/alpha_g) * integral_0^1 u^(1+1/alpha_g) du
 = 1
~~~

Here u=sin(theta_M). This is NDF normalization, not proof that the fitted
visibility, the whole layered BRDF or actual GPU output is energy bounded.

### 5.3 FULL Charlie lambda visibility

Use the full fitted lambda-dependent visibility in Khronos's implementation
notes [R1], with the coefficient fit of Conty Estevez/Kulla [R3]. The following
table and equations specify the selected reference completely.

Let t=(1-alpha_g)^2. Each coefficient p is
p=(1-t)*p_at_alpha1 + t*p_at_alpha0:

| p | p_at_alpha1 | p_at_alpha0 |
|---|---:|---:|
| a | 21.5473 | 25.3245 |
| b | 3.82987 | 3.32435 |
| c | 0.19823 | 0.16801 |
| d | -1.97760 | -1.27393 |
| e | -4.32054 | -4.85967 |

~~~text
ell(x,alpha_g) = a/(1 + b*x^c) + d*x + e

lambda_chi(x,alpha_g) =
    exp(ell(x,alpha_g))                         for 0 <= x < 0.5
    exp(2*ell(0.5,alpha_g) - ell(1-x,alpha_g))   for 0.5 <= x <= 1

V_chi(nv,nl,s) =
    1 / ((1 + lambda_chi(nv,alpha_g) + lambda_chi(nl,alpha_g))
         * (4*nv*nl))

f_chi(N,V,L,s) = D_chi(nh,s) * V_chi(nv,nl,s)
~~~

Only positive contributing nv/nl enter V_chi. The external absolute-value
branch is equivalent to the stated branch on this nonnegative lambda domain.
Both branches agree at x=0.5.

The ten endpoint constants are part of this proposed evaluator version. There is
no additional Fresnel, metallic multiplier, terminator-softening modification
or multiple-scattering term on f_chi. The source color multiplies it once.

The simplified Ashikhmin visibility, a view-only replacement, artistic grazing
highlight, altered exponent/roughness mapping and unscaled additive sheen are
not this profile. A paper's optional nonreciprocal terminator modification is
also not selected by the Khronos-note equations above.

### 5.4 E is the reflectance of THIS exact unit-color lobe

For 0<nu<=1 and fixed s, use N=(0,0,1) and
V_nu=(sqrt(1-nu^2),0,nu). For mu in [0,1] and phi in [0,2*pi), let
L_mu_phi=(sqrt(1-mu^2)*cos(phi), sqrt(1-mu^2)*sin(phi), mu).

~~~text
E(nu,s) =
    integral_phi=0..2*pi integral_mu=0..1
        f_chi(N,V_nu,L_mu_phi,s) * mu dmu dphi
~~~

The hemisphere boundary mu=0 uses the noncontributing rule. E includes no C,
base response, extra pi normalization, light, AO or emission. The same s_eff,
alpha_g, D and FULL lambda fit define both E and f_chi. It is not a GGX DFG,
a Lambert constant or an albedo from a different cloth model.

This integral is the mathematical reference. No runtime quadrature, LUT size,
coordinates/filter, error bound, endpoint extrapolation, coefficient precision
or interpolation scheme is selected. A finite table without a certified
relationship to this integral is not a source certificate.

### 5.5 Two-direction energy-aware base scaling

Let q=max(C.r,C.g,C.b), and let f_base be the EXACT existing R024 regularized
GGX/Lambert response, including its metallic partition and normal semantics.

~~~text
A(nv,nl,C,s) = min(1 - q*E(nv,s), 1 - q*E(nl,s))

f_layer(N,V,L) =
    A(nv,nl,C,s) * f_base(N,V,L) + C * f_chi(N,V,L,s)
~~~

Products involving C are componentwise. A scales BOTH base diffuse and base
specular with the same scalar; it does not scale independent emission.
Sheen roughness and color are not multiplied by base roughness, base RGB,
metallic, AO or alpha. Mask still controls which samples survive.

For a physically valid attenuating layer, E must be finite/nonnegative and
q*E<=1 for both contributing directions. These conditions give 0<=A<=1;
the nonnegative base and f_chi then give nonnegative f_layer. A unit-color
case q=1 particularly requires E<=1 in the admitted domain. The conditions
are proof obligations, not assumptions established by the words
"energy-aware", by NDF normalization, or by a sampled image.

No max(A,0), E saturation, arbitrary cosine floor, replacement visibility or
view-only albedo-scaling shortcut is selected. A failed obligation does not
license changing these equations.

### 5.6 Precise grazing-domain blocker

**OPEN FOR DAEDALUS DECISION — R029-GRAZING-DOMAIN.**

The literal selected fit does not by itself provide a uniformly bounded
unit-lobe reflectance on the ENTIRE positive hemisphere:

1. For each selected alpha_g, c>0 and ell(0)=a+e is finite. Consequently
   lambda_chi(x) tends to the finite positive exp(a+e) as x approaches zero.
2. At a fixed grazing V and a nonzero-area interior set of light directions,
   H remains defined, D_chi has a positive lower bound on a suitably restricted
   set, and all lambda terms remain bounded.
3. For positive nu the integrand after cosine weighting is
   D_chi/(4*nu*(1+lambda_chi(nu)+lambda_chi(mu))).
   On that interior set it has a positive constant lower bound divided by nu.
   Therefore E(nu,s) is unbounded as nu approaches zero, even though the
   integral is finite at each fixed positive nu.
4. For any nonzero q, q*E(nu,s)>1 eventually. The literal A can then become
   negative. Defining the exactly zero-cosine branch as noncontributing does
   not fix this positive-grazing limit.

This is a mathematical consequence of the stated finite fitted lambda,
not an observed failure of Bed, the existing renderer or any GPU.
No numerical experiment, cutoff or runtime profile has been selected here.

The admitted directional/numeric domain and its lawful treatment must be
resolved by Daedalus before claiming nonnegative layered response and a
complete finite radiance bound for this profile. The source roughness floor
alone does not resolve it. Do not silently replace the fit with an exact
masking function, add a cosine clamp, or weaken R027 to close this blocker.

## 6. Lighting, source bounds and HDR

### 6.1 Actual R025 direct lighting

Replace only the material kernel in a FUTURE admitted new-profile draw:

~~~text
direct_rgb =
    sum_j f_layer(N,V,L_j) * max(0,N·L_j)
          * E_incident_j * V_shadow_j

scene_rgb = direct_rgb + independent_emission
            + separately qualified indirect, if any
~~~

R025 still owns all directional/point/spot sources, units, finite support,
coincident-point branch, real current caster/receiver geometry, cascade fit,
depth/XY/PCF qualification, Mask casters and actual map content. Each of the
nine comparison results and the complete shadow factor remain unchanged.
No sheen factor creates light or changes source intensity, exposure or shadows.

The source certificate must bound the COMPLETE new material, not reuse an old
base-only radiance witness. Let B_base,j be a valid bound on
f_base,j*nl over the actual admitted source/evaluator domain. Where the §5.5
conditions have independently established 0<=A<=1:

~~~text
f_layer,j * nl <= B_base,j + C_j * B_chi
~~~

B_chi must be a proven bound on the exact f_chi*nl in that domain. For example,
IF a certified positive lower bound eta on nv exists, the equations imply
B_chi <= D_max/(4*eta), because lambda terms are positive. This conditional
inequality chooses no eta, source restriction, runtime sweep or production
algorithm. Without an actual valid bound, it supplies no admission.

Apply the original directional incident bound and point/spot
E_incident<=I/(radius_m^2), including their source support/spot factors and
0<=V_shadow<=1. Sum every light and independent emission, plus any separately
qualified indirect bound. A black texel, mean roughness, scalar factor cap,
shadow test, or finite incident term alone does not bound the sum.

R027 continues to require every possible covered ideal scene RGB component to
be finite, nonnegative and <=60000 BEFORE writes, under the exact complete
source/material/model/view/light/evaluator association. F32/backend margins are
a separate declared conformance obligation. No late 60000 clamp, exposure
reduction, per-pixel CPU rendering, GPU readback or favorable average repairs
a missing bound.

### 6.2 R026 composition is not silently inherited

The ideal angular reference for reflected indirect light uses the SAME
f_layer integrated against its actual incident angular radiance and positive
cosine. Both the per-light A(nv,nl) dependence and the Charlie lobe matter.
Emission remains separate.

Existing R026 E diffuse/specular assets and GGX split-sum LUT were qualified
for their declared old response. G6 supplies its declared irradiance model,
not a new Charlie angular transport certificate. They cannot be relabeled as
sheen preintegration or automatically implement the two-direction A integral.

**OPEN FOR DAEDALUS DECISION — R029-INDIRECT-COMPOSITION.** Complete E/G transport
inputs/approximation, normal/world association, sheen integration, base
attenuation, AO placement, source bounds, finite resources and actual backend
proof must be selected coherently before mixing R029 with R026. AO never
attenuates independent direct light or emission; existing V1 AO behavior stays
unchanged.

Until that complete composition is separately qualified, a new-profile request
with E and/or G present is typed Unsupported. Do not omit sheen, invent
environment light, reuse a GGX LUT, or choose the external note's simplified
view-only scaling as a fallback. C=0 does not authorize ignoring an otherwise
unsupported explicit source/profile combination.

With D/E/G all genuinely absent, reflected contribution is zero. Valid
independent emission retains its original meaning; sheen supplies no ambient.

### 6.3 R027 output remains the existing output

Preserve actual scene Rgba16Float and Depth32Float at N1/N4, tone each covered
HDR sample before averaging, fixed linear Rgba16Float final[1], existing
target-bound ordinary Image and one existing same-Queue publisher. Alpha,
coverage and native output encoding remain the original contracts.

A material change is not permission to change exposure, tone curve, resolve
order, attachment format, final registration or serial identity. The reported
Vera authored lights/exposure are not tuned by this specification.

## 7. Source, actual-host and backend proof boundaries

The adopted 2026-11-03 R024/R028/HAL370 separation remains mandatory:

| Boundary | Required evidence and limit |
|---|---|
| Immutable source | Full original factors/geometry/UV/role/mip/sampler/A-B-C or absence/normal-domain and complete radiance proof on actual changes; exact live capture reuse thereafter |
| Actual host input | Finite supported camera/object/view/normal/metric data, actual normalization/packing/other performed host arithmetic, source association, current Context/Device/target and finite reservations |
| Genuine R025 work | Current caster/receiver/cascade/depth/XY/PCF and Mask dependencies, all required faces/draws; no stale content |
| New numerical implementation | Exact relation of the implemented D/lambda/E/scaling to the selected reference, representable guarded operations and complete bound in the chosen admitted domain |
| Backend | Controlled derivative-valid shader, actual supported formats/features/sample/filter/limits and predeclared observable versioned N1/N4 conformance |
| Native product | Separately observed canonical App::run output, quality/performance and JC visual acceptance |

No new profile may restore mandatory production O(vertex/triangle) GPU clip,
helper, reciprocal-w or UV-footprint simulation per FOV. Source/actual-host
proof is not weakened, and a finite GPU test set is not a universal precision
theorem. No per-frame readback, simulator, S3 replay or hidden normal repair
may replace these boundaries.

The original five-role derivative/sampling order, including derivatives before
divergent Mask discard and controlled gradient sampling, remains R028's.
A sheen-only factor branch must not invalidate those derivatives or bypass
source validation.

## 8. Finite resources and lifetime

No block offset, size, padding use, enum representation, binding, WGSL or
public Rust signature is selected by this draft. In particular, current
MaterialBlock64, role_mode reserved words, five-role arrays and old pipeline
identity are not spare storage granted to R029.

Before future implementation, the material owner must supply the exact typed
profile/descriptor/program/ABI design and checked limits. Account for every
new material generation, factor/identity/certificate metadata, packed uniform,
alignment, binding/pipeline/program variant, E representation and any
associated CPU/GPU storage/upload/staging. Account for all old/pending/
committed/last-good/in-flight multiplicity through existing Context3D ledgers.
An E table cannot become an uncharged global object.

Reuse the existing target-local finite capacity and same Device/Queue owner;
no new renderer, source registry, scheduler, thread, recovery clock or extra
submit/poll is granted. Unchanged source/view/target causes no work.
Warm view changes retain compatible immutable material resources and refresh
the genuine current geometry/shadow dependencies.

Old and new material/program/E-resource generations retain their exact leases.
No source change overwrites a sampled, committed, compatible-last-good or
incomplete in-flight generation. Covering submission, observed completion,
registration/sampling ownership and legal retirement remain distinct.
No callback may create an ownership cycle or manufacture successful currentness.

An absent sheen extension retains the original V1 shader/layout/path and adds
no sheen scan, E lookup, uniform, binding, allocation, branch, pass or cadence
to old materials. Mixed-scene support must prove that separation rather than
route all draws through a slower unselected material family.

## 9. Admission, transaction and front truth

All original source/actual-host/capability/target/resource checks and the new
profile/domain/certificate checks complete before candidate writes.
The current owner admits one complete immutable tuple; no application shader,
live semantic callback or material patch is consulted during preparation.

A changed requested material remains distinct from committed content.
A compatible failed successor retains the original complete last-good
material/source/HDR/target tuple with its typed new-request failure.
An incompatible/retired target withdraws under the original owner.
No sheen failure becomes an old image relabeled as the requested material.

The shadow/scene/tone commands use the existing admitted encoder/Queue path.
Only actual successful submit/swap/registration permits the corresponding
complete commit. Pre-submit cancellation, submitted-but-unpublished failure,
current sampling and final Queue completion retain their existing custody
rules; this profile creates no new publisher or recovery submission.

Typed categories below state obligations, not newly declared Rust error
spellings. Existing earlier source/lifetime failures preserve their real cause.
New-profile interface and error precedence must be concrete before S2.

## 10. Compatibility and proposed admission matrix

All new-profile rows below are conditional future obligations, not current
support. No S1/S2/S3/S4 gate is satisfied by this table.

| Material / source combination | Required disposition |
|---|---|
| Sheen extension absent | Exact current PbrMetallicRoughnessRealtimeF32V1, source/profile identity and old cost/output path |
| Explicit R029, finite factor-only C/s and valid old dependencies, D present, E/G absent | Candidate only after §14 numeric/ABI/bound decisions and separate S1/S2/S3 gates; all original R025 light kinds/shadows preserved |
| Explicit R029 with C=0 | New identity retained; ideal sheen=0 and A=1; no validation or unsupported-composition bypass |
| R029, D/E/G absent | No reflected light; independent valid emission only, after profile admission |
| R029 with E and/or G | Unsupported until the complete §6.2 composition is separately qualified |
| Either sheen texture declared, including missing bytes or zero factor | Unsupported factor-only source; never omitted/neutralized |
| Original base/normal/MR/AO/emissive role missing or invalid | Original default only for genuine optional absence; original typed refusal for required/invalid present data |
| Opaque/Mask and deliberately double-sided source | Original R024/R028 visibility, coverage and mapped-normal rules; sheen adds no Blend/transmission |
| Missing authored TANGENT with present normal map | Existing explicit admitted source-frame route/certificate required; no automatic tangent repair |
| Scene mixes old V1 and new-profile packets | Distinct per-packet identity; concrete mixed layout/batching admission OPEN before implementation |
| Other unselected material layer/extension or linked-source family | No inferred admission or migration |
| Legacy/G1/2D/nonmaterial paths | Unchanged; no new fields, resource work or renderer branch |
| Wrong Context, stale generation, invalid Device/target or exhausted budget | Original typed refusal/withdrawal/last-good law, never cache success |

## 11. Future proof obligations and negative cases

None are executed by this S0 document.

### 11.1 Deterministic source and mathematical controls

- Original factor/default/presence and packed-value provenance, including the
  supplied exact color and roughness; regularized s=0/0.045/0.5/1 references
  without changing stored source s or base roughness.
- Complete D, both lambda branches and the x=0.5 join; positive-hemisphere
  conditions, noncontributing branches and independent emission.
- An independently reviewable E reference and finite/error/energy proof on the
  exact admitted domain, including the §5.6 grazing witness. NDF normalization
  alone is not that proof.
- Literal two-direction A and complete material/direct/indirect radiance
  certificate. Test relevant correlated color/roughness/normal/light cases;
  never accept only a mean, a few samples or an old base-only bound.
- Absent sheen routes to the identical old profile, not a duplicate approximate
  evaluator. Present-zero sheen is a separate identity with its specified
  ideal equivalence and a predeclared actual-output comparison.
- Old V1, legacy/G1/2D, source validation frequency, warmed capacity, actual R025
  source/geometry reuse and finite retirement remain intact.

### 11.2 Typed refusals and custody controls

| Case | Required proof |
|---|---|
| NaN/infinite/out-of-range factor, wrong arity or invalid source packing | Attributable source/profile refusal before writes; no clamp/default |
| Declared sheen color or roughness texture, even zero factor or absent bytes | Unsupported-role result, not genuine absence or artist-material success |
| Required old role absent; invalid mip/sampler/UV/frame/normal certificate | Original typed source cause; unchanged A/B/C/absence and R028 semantics |
| Unresolved domain, uncertified E or incomplete full radiance certificate | No production admission of this profile; explicit blocker/refusal |
| Unsupported R026/layer/profile combination | No silent omission of sheen or missing light |
| Wrong/stale Context/resource/source/material/E generation or ended Device | Existing lifetime failure, no inherited receipt |
| Budget exhaustion, inactive/zero/incompatible target | Existing finite/no-use/withdrawal law |
| Valid-to-invalid changed factor/source/view candidate | Requested differs from committed; compatible old front remains attributable |
| Pre-submit abort or submitted/unpublished failure | No false commit, early lease release or unrelated-submit completion claim |
| FP16 overflow/nonfinite or observed failing supported backend | Failed affected conformance/envelope; no tone/clamp success or weakened bound |

### 11.3 Actual compiler, GPU and native evidence

After explicit S1 and S2 grants, predeclare independent predictions,
available observables and authorized comparison criteria before execution.
No tolerance is chosen by this draft or borrowed for a different error class.

Use the actual selected program and existing material/Context/R025/R027 test
owners on Metal N1 AND N4. Cover factor/roughness/grazing endpoints, normal
modes A/B/C and absence, original normal/mip/sampler cells and gradients,
Mask/cutoff/sidedness, current directional/point/spot shadow content and
depth/PCF, complete scene FP16 and registered ordinary Image. Preserve
R028 §12 quality/temporal/performance requirements unchanged.

The unchanged original three-asset consumer remains an old-profile regression
oracle. The original Bed can become a new-profile oracle only under a separate
owner-authorized source path, complete certificate and declared comparison;
this unit neither opens it nor claims that outcome. Do not change the source,
use a replacement shader or collect arbitrary aesthetic pixel goldens.

Record source/profile/shader/compiler/Device/backend/domain/target/N/provenance,
expected versus actual observable results and unresolved residuals. GPU
intermediates are not inferred from attractive final pixels. Physical native
quality/performance and JC visual acceptance require separate S4 evidence.

## 12. Paired invariants and prohibitions

- **INV-R029-PROFILE:** Explicit new immutable profile, old V1 retained exactly.
  **FORBID-R029-PROFILE:** No V1 field/ABI reinterpretation, silent migration or
  sheen-as-neutral source success.
- **INV-R029-SOURCE:** Original finite linear factors, independent roughness,
  exact presence/revision and all old role/frame certificates.
  **FORBID-R029-SOURCE:** No gamma change, factor repair, missing-role default
  for invalid data or unqualified texture extension.
- **INV-R029-LOBE:** Exact selected Charlie D and FULL fitted lambda visibility.
  **FORBID-R029-LOBE:** No Ashikhmin, altered exponent, added Fresnel/terminator
  trick, fake ambient/emission or unscaled additive sheen.
- **INV-R029-ENERGY:** E belongs to that same lobe; literal two-direction A and
  proven valid attenuating domain accompany the complete response.
  **FORBID-R029-ENERGY:** No guessed LUT, E/A clamp, view-only shortcut or
  normalization-as-energy-proof claim.
- **INV-R029-LIGHT:** Actual independently admitted incident sources, complete
  new bound, unchanged R025 geometry/shadows and emission once.
  **FORBID-R029-LIGHT:** No invented light/IBL, changed PCF/cascades, old
  base-only certificate or omitted sheen in an indirect combination.
- **INV-R029-NUMERIC:** Source/actual-host checks and declared numerical
  implementation/backend evidence remain distinct.
  **FORBID-R029-NUMERIC:** No unchecked overflow fallback, guessed GPU epsilon,
  CPU per-FOV simulator, per-frame readback or universal precision claim.
- **INV-R029-RESOURCES:** Finite exact Context-bound metadata/uniform/program/
  E-resource/staging/old-in-flight charges and original custody.
  **FORBID-R029-RESOURCES:** No hidden global, uncharged table, early free,
  extra Queue owner, scheduler or publisher.
- **INV-R029-CURRENTNESS:** Full source/material/view/light/HDR/target/serial
  tuple and truthful old-front failure survive every successor.
  **FORBID-R029-CURRENTNESS:** No factor patch, stale lease/map, old-front
  relabel, partial commit or material-driven target authority.
- **INV-R029-ABSENCE:** Unselected old profiles and genuine no-light/no-view
  cases retain their original output and zero additional sheen work.
  **FORBID-R029-ABSENCE:** No dummy role/light/job, old-material E lookup or
  invalid-to-absent conversion.
- **INV-R029-PROOF:** Draft, adoption, engineering, backend and native evidence
  are separate attributable stages.
  **FORBID-R029-PROOF:** No self-adoption, compile/image-as-support claim,
  private-data access or declaration that Bed is rendered.

## 13. S0/S1/S2/S3/S4 admission

| Stage | Required owner decision / evidence | Current R029 state |
|---|---|---|
| S0 | Complete selected inactive documentary candidate and exact open issues | This artifact only |
| S1 | Independent adoption of the exact profile, resolved semantic/evaluator domain and coordinated HAL370/interface/parent deltas under current authority and JC veto | NOT GRANTED |
| S2 | Separate bounded implementation grant; resolved numeric E/f32/ABI/source-bound decisions; complete producer, finite resources, errors, old profiles and actual tests | NOT AUTHORIZED / NOT RUN |
| S3 | Independent versioned supported source/backend-envelope acceptance with predeclared actual N1/N4 source-to-FP16/Image and lifecycle/quality evidence | CLOSED |
| S4 | Actual canonical native quality/performance/source-to-display evidence and independent JC product/visual acceptance | CLOSED |

An open issue is not consent to choose an executor default. S1 alone runs no
code; S2 proof is not public/backend admission; none of those is native
acceptance. Existing accepted old-profile S1/S2 receipts retain their scopes.

## 14. Open decisions and exact implementation blockers

Every item below is **OPEN FOR DAEDALUS DECISION**. No numerical value, table,
layout, guard or alternate lobe is selected to fill it.

| ID | Exact missing decision/evidence | Gate |
|---|---|---|
| R029-GRAZING-DOMAIN | Resolve §5.6's positive-grazing divergence and define the admitted mathematical/numeric domain in which the unchanged literal layer has finite bounded E, q*E<=1 and a valid complete source bound | Affected S1 semantic closure, then S2 |
| R029-E-REPRESENTATION | Choose the E evaluation/representation, domain/endpoints, quadrature or LUT construction, finite dimensions, storage/filter/interpolation and certified approximation/error treatment consistent with the SAME lobe and scaling | Before S2 implementation |
| R029-F32-EVALUATOR | Specify packed coefficients/constants, actual f32 operation order, dot-domain endpoints, positive tiny products, pow/exp/reciprocal/half-vector safety and actual backend comparison criteria; no arbitrary epsilon or source repair | Before S2 implementation/evidence |
| R029-FULL-RADIANCE | Supply a rigorous complete material/direct/emission and, if admitted, indirect source certificate with the new lobe/domain/error bounds; old R025 base-only certification is insufficient | Before candidate writes |
| R029-TYPED-ABI | Select exact typed source/profile/descriptor and error precedence, material/program/binding ABI and mixed-packet routing/finite costs, preserving current MaterialBlock64 and V1 exactly | Coordinated S1/interface decision before S2 |
| R029-INDIRECT-COMPOSITION | Select/qualify complete R026 E/G integration and data meaning, preintegration, scaling/AO placement, bounds, resources and N1/N4 evidence; current R029+E/G remains unsupported | Before that combination can be admitted |
| R029-SOURCE-INTEGRATION | Separately authorize the producer/container path carrying original presence/factors/frame/certificates; no lost authored sheen or private-data transfer | External owner before source ingress work |
| R029-OBSERVABLE-CRITERIA | Predeclare sufficient independently predicted numerical/quality observations and accepted criteria for new lobe/E/domain, preserving R028 §12 | Before S2 evidence, then independent S3/S4 |

The selected D/lambda/layer equations are fully recorded; they are not
represented as an already certified finite f32 implementation. In particular,
the grazing issue is not merely a missing performance optimization.
Until the required decisions and evidence exist, implementation/admission is
BLOCKED and this document remains Draft / INACTIVE.

## 15. Non-goals and documentary completion

This unit does not modify any current RFC, profile enum, public type, material
block, texture role, shader, BRDF implementation, source validator, renderer,
GPU resource, test, version, manifest, asset, application or UI. It does not
pack/load a model, change the HAC wire, introduce sheen textures, choose another
cloth model, adjust lights/exposure or open private source data.

Documentary completion requires: one unique R029 filename; consistent inactive
status and gates; exact full formula/coefficient/default/source/refusal
readback; valid local links and balanced Markdown; an owned new-file diff and
whitespace check; preservation of all foreign bytes and staged state.
No Cargo, Metal, timing or native test is run as part of this documentary unit.

## 16. Reference and source boundaries

- [R1: Official Khronos KHR_materials_sheen][R1], ratified extension, specifically
  factor semantics and the non-normative Charlie/visibility/albedo-scaling
  implementation notes, read 2026-11-03. Those notes allow implementation choice;
  THIS task selected their full lambda and two-direction scaling. The scalar
  mathematics in §5 records that selection, not imported engine authority.
- [R2: Official factor/texture schema][R2], read 2026-11-03, for source arity,
  limits and defaults.
- [R3: Conty Estevez and Kulla, Production Friendly Microfacet Sheen BRDF
  (2017)][R3], distribution and fitted correlated shadowing reference.
  Its separate artistic terminator modification is not adopted here.
- Local source inspected at e71b1791: material_api.rs:935–997 shows current alpha,
  five named roles and descriptor; pbr.rs:470–545 shows MaterialBlock64 and
  five-role resource custody. Neither inspection supplies a sheen implementation.
- Only owner-supplied scalar/source facts in §2 enter this artifact. No private
  model evidence is reproduced. External references establish provenance,
  not Halcyon adoption, licensed asset redistribution, GPU or product support.

[R1]: https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_sheen/README.md
[R2]: https://github.com/KhronosGroup/glTF/blob/main/extensions/2.0/Khronos/KHR_materials_sheen/schema/material.KHR_materials_sheen.schema.json
[R3]: https://blog.selfshadow.com/publications/s2017-shading-course/imageworks/s2017_pbs_imageworks_sheen.pdf
