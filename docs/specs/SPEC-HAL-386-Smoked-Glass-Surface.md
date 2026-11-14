# SPEC-HAL-386: Smoked Glass Surface Material

**Status:** ADOPTED / BINDING for the first Smoked Glass profile in section 8 and its coordinated owner amendments. Sections 1-7 retain optical intent where consistent with section 8. Implementation and JC visual acceptance are not implied.
**Date:** 2026-11-13.
**Owner:** HAL-012 appearance and current direct surface renderer.
**Confirmed JC decision:** Smoked Glass is a distinct material without backdrop blur, not a degraded Frosted Glass implementation.
**Governing owners:** HAL-002/002A, HAL-012, HAL-024, HAL-085A, HAL-354 and HAL-359.
**Related inactive proposal:** HAL-384 Analytic 2.5D UI Materials already includes an opaque SmokedGlass profile; this new candidate cannot silently adopt, duplicate or supersede it.
**First user result:** A restrained dark glass-like panel whose material identity is legible on a plain background, with no halo or grain.

## 1. Purpose and user-visible meaning

Smoked Glass is an authored dark optical surface with low-frequency tonal depth, potential ordinary transparency and coherent soft reflections. It does not redistribute background pixels. The renderer must never describe it as real frosted blur, refraction, environment reflection or physical thickness. Alpha below one shows backdrop content through standard composition; it is not a blur or scattering mechanism.

## 2. Independent material response

**INV-386-001 FACE:** The proposed single-owner material basis is the finite three-stop straight-linear gradient and rounded SDF of the existing *inactive* HAL-384 AnalyticSurface SmokedGlass candidate, with independently authored opacity a in [0,1]. HAL-384 currently defines only opaque stops, so alpha capability is a new candidate requirement and cannot be assumed implemented. Alpha zero is an absent-material diagnostic and alpha one the opaque diagnostic. A plain static Gradient alone cannot count as completed Smoked Glass visual acceptance.

**INV-386-002 DISTINCT FACE REFLECTION:** A visible nonzero SmokedGlass material must have an independently observable, direction-sensitive, broad low-frequency reflected/specular face response under at least one lawful finite nonzero light basis. The response must visibly and numerically differ from an otherwise identical plain three-stop Gradient, even when surface grain, rim and glow are all disabled. Zero illumination remains a lawful explicit *baseline control*, not final visual evidence that glass optics are present. There is no mutable global light, mouse/OS inferred source, owner-inaccessible GPU state or automatic edge glow.

**INV-386-003 INDEPENDENT OPTICS:** Surface Micrograin HAL-387, Local Ambient Glow HAL-388, reflective edge HAL-389 and contour emission HAL-358 are optional *separate* appearance selections. Smoked Glass must be independently recognizable by INV-386-002 without any of them; a golden border, shadow, decorative stripe or random grain never replaces broad face reflection.

**INV-386-004 NO BACKDROP:** No backdrop source ID, capture, blur, offscreen snapshot, previous-frame image or live background sample is part of the material algorithm. With fixed style and geometry the source surface's own computed RGBA remains the same irrespective of moving background, although ordinary alpha compositing changes final visible pixels.

## 3. Owner-correct execution

The component owns its actual rect/radius, existing interaction state and submitted paint description. HAL-012 supplies coherent immutable optical values. Renderer owns the actual physical projection, analytic SDF coverage and material evaluation. HAL-354 retains clean fragments; HAL-359 maintains surface, text and focus ordering. The proposed base is one bounded ordinary direct-surface draw, not a widget-owned GPU resource, new paint engine, Image identity or independent semantic control.

**INV-386-005 ALPHA:** Style color is straight linear and final shader output is linear-premultiplied. Own SDF and inherited clip coverage are distinct and applied at their lawful boundaries, without double transfer or alpha manipulation. Ordinary text and mandatory focus/capture cues remain externally legible.

**INV-386-006 RETAINED:** Equal material/geometry/lighting/target/style generations cause no additional preparation or idle animation. Real changes dirty only the relevant retained fragment and composition. Moving a surface does not turn a static material into a moving sampled screenshot.

## 4. HAL-384 collision and reconciliation

**INV-386-007 SINGLE MATERIAL OWNER AND COORDINATION:** The design resolution is one HAL-012 typed AnalyticSurface material family with HAL-384's already-proposed SmokedGlass profile, not an alternative public SmokedGlass enum or second renderer pipeline. HAL-386 contributes only independent optical semantics, required nonzero face-reflection proof and proposed opacity range. Before any adoption, coordinate exactly one HAL-384/HAL-012/HAL-085A owning alpha and lighting contract and preserve private Button/selected-card material authority. Inactive HAL-384 has an opaque shader ABI: it cannot be claimed as an alpha-capable implementation, and neither inactive candidate activates the other.

## 5. Prohibitions

**FORBID-386-001:** No backdrop sampling, shadow marketed as blur, fake frosted pixels, stale captured Image or implicit fallback from requested true Frosted Glass.
**FORBID-386-002:** No unconditional glow, emitted edge, random noise, synthetic per-frame flicker, product-specific gold default or automatic material substitution.
**FORBID-386-003:** No changes to layout, hits, focus/capture, text, scrolling, widget ownership, ordinary Solid/Gradient/Image/NinePatch behavior or cross-pipeline Z authority.
**FORBID-386-004:** No duplicate rendering path while HAL-384's SmokedGlass owner is unresolved.

## 6. Verification and status

Future admission must prove nonzero face reflection against an otherwise identical plain Gradient, opposite-direction illumination and a separate zero-light baseline; alpha=0/1 and genuinely translucent composition over controlled backgrounds; finite linear-premultiplied alpha, target/clip/scroll, 1x/2x AA, retained clean reuse and unchanged focus/text; no backdrop read, halo or unrelated Solid/Gradient/Image/NinePatch overhead. Native comparisons with a separately admitted Frosted Glass surface are required for the final JC visual approval. This candidate claims no current renderer feature, default or implementation permission.

## 7. Document boundary

This candidate makes Smoked Glass an independently meaningful design contract but leaves HAL-384 unchanged. It neither changes code nor creates execution permission until exact owning authority and the proposed alpha range are adopted.

## 8. Adopted S1: Smoked Glass with an independent reflective rim (2026-11-13)

**Authority:** JC authorized the independent optical-effects implementation. This section and the coordinated HAL-012/HAL-085A/HAL-084 amendments are binding for this first profile and supersede earlier future-admission clauses only within that scope. HAL-384 remains an inactive historical proposal. Its shared analytic-face approach informs this profile, while its opaque-only, uniform-radius and constant rim-mix design is replaced here. This adoption does not include the proposed matte-graphite or champagne-toned metallic profiles, HAL-385 Frosted Glass or HAL-387 Micrograin. Implementation and visual acceptance require separate evidence.

### Pre-Flight

- Objective: A native material comparison showing actual Smoked Glass face reflections, ordinary translucency, and an independently disabled/enabled directional reflected rim.
- Standing objective: Deliver the independently requested optical effects without replacing existing working Halcyon appearances or product UI.
- Current role and delegation: Daedalus decides and writes contracts; the existing sole Halcyon Actual implements the exact source/test/example unit; JC retains optical acceptance.
- Continuation disposition: Implement the complete material and rim together in one face shader, then independently review real CPU/GPU/native evidence.
- Mandatory startup and authority entry chain completed: Current common doctrine; Halcyon entry and unchanged HAL-002/002A; HAL-012/024/084/085A/354/359; HAL-384 proposed mechanics, HAL-386/389 candidates, PM-026 and actual paint/scene/renderer source.
- Governing authority and status: HAL-002/002A supreme; adopted appearance, shader, phase, retained and ordering owners remain binding. This is the scoped nonconstitutional adoption.
- Authority change: One checked direct analytic material and optional rim term, one explicit pipeline profile, and the exact final-composition admission below. No product default or arbitrary material graph.
- Target layer and existing state verified: SurfaceFill has only Solid/Gradient/Image/NinePatch; SurfaceAnalytic is absent; PipelineId ends at 12; SceneNodeKind ends at 22. Existing Gradient uses 512 parameter slots and ordinary dynamic uniforms; HAL-388 has implemented typed Build refusal.
- Owned mechanisms and files: Existing paint/scene/scene-diff/batcher/DrawPlanBuilder/renderer/RenderGraph dispatch and their tests, one new analytic pipeline/shader, and one native example. Foreign App and Solace work stays untouched except indispensable declared mechanical call-site integration.
- Named invariants: INV-386-001..007, INV-389-001..009, HAL-084 phase/failure laws, HAL-359 strict Z, HAL-354 retained identity, HAL-085A premultiplied output, HAL-012 complete appearance and clip ownership.
- Forbidden behavior: Backdrop reads, global lights, new phases, material graphs, feature gates, fake borders, changes to existing Shape 0..5, or silent clip/resource fallback.
- Existing mechanisms inspected and reuse decision: Reuse SurfaceGradient, Color, RoundedCorners, ordinary immutable scene/build/compile/execute and existing RoundedClipUniform arithmetic; no copied renderer or widget-owned GPU resource.
- Relevant external or dependent boundaries: No client-specific or Solace style adoption, model/runtime changes, texture registration, new focus owner, or physical-input authority.
- Test ownership and placement: Existing inline paint/pipeline, draw_plan_builder, renderer_z_order and retained_value_updates owners; one native App example.
- Exact runnable verification commands and expected proof: verify package halcyon check timeout 600; verify package halcyon test smoked_glass timeout 240; verify package halcyon test reflective_rim_light timeout 240; verify package halcyon test analytic_surface timeout 240; verify package halcyon test local_ambient_glow timeout 240; verify package halcyon test luminous_contour timeout 240. New filters must own real durable tests, not report success with zero selected tests.
- Output completeness: Checked public paint use, exact shader and final clip admission, retained integration, real GPU comparison, and ordinary native example. Binding text alone proves none of these.
- SemVer/changelog impact: Keep current 0.232.0-beta for this bounded source unit; add specific Unreleased capability notes, not a product-release claim.
- Destructive and external effects: None. Preserve unrelated files and source state; no external publication.
- Out of scope: Other material profiles, true frosting, grain, default control replacement, general nested-mask service and unrelated runtime diagnostics.

### 8.1 One public owner and checked input

The single geometry-independent checked value is core::paint::SurfaceAnalytic, initially constructible only through try_smoked_glass(base: SurfaceGradient, lights: [AnalyticSurfaceLight; 2], parameters: SmokedGlassParameters, rim: Option<SurfaceRimLight>) -> Result<Self, AnalyticSurfaceError>. Store validated immutable values with read-only getters. SmokedGlassParameters is an input record with exactly these f32 fields: opacity, bevel_width, bevel_slope, roughness, ambient_strength, diffuse_strength, specular_strength, max_interior_uplift. The checked value does not retain mutable caller references.

Base must be the existing linear SurfaceGradient with exactly three opaque straight-linear RGBA stops at offsets 0.0, 0.30_f32, 1.0; endpoints remain in [0,1] and their squared separation must be greater than 0.0001, matching the existing nondegenerate Gradient path. Each base RGB is in [0,1], alpha is exactly 1. Authored opacity is separate in [0,1]. Bevel_width is 0 or in [0.5,4] logical pixels; bevel_slope is in [0,0.9]; roughness is in [0.04,1]; ambient/diffuse/specular strengths are in [0,1]; maximum relative interior uplift is in [0,0.25]. Zero bevel width requires zero bevel slope. All inputs must be finite.

AnalyticSurfaceLight::try_new(direction: [f32;3], color: Color, strength: f32, center_uv: Point, radii_uv: Point, rotation_cos_sin: Point) validates positive direction.z, squared direction length within 0.0001 of 1, RGB in [0,1] with alpha exactly 1, strength in [0,1], center components in [0,1], radii in [0.02,2], and squared rotation length within 0.0001 of 1. Normalize only an already accepted near-unit direction/rotation once into stored values; out-of-range inputs are refused, never repaired. Zero strength and black source RGB are explicit zero-radiance controls, not missing inputs.

SurfaceRimLight::try_new(color: Color, strength: f32) validates finite straight-linear RGBA in [0,1] and strength in [0,0.20]. None or strength/alpha zero disables only the rim contribution. An effective nonzero rim requires positive bevel_width and bevel_slope. There is no inferred gold, pointer-driven source, hidden clock or automatic glow.

AnalyticSurfaceError has distinguishable NonFiniteInput, InvalidBaseGradient, InvalidLight, InvalidParameters, InvalidRim, InvalidGeometry and UnsupportedPaintSink variants. Invalid requests do not silently become Gradient or Solid.

### 8.2 Geometry and fallible emission

Admit PaintSink::push_analytic_surface(&mut self, rect: RectF, corners: core::paint::RoundedCorners, material: &SurfaceAnalytic, z_index: ZIndex, key: Option<SceneNodeKey>) -> Result<(),AnalyticSurfaceError>, with the concrete checked SceneBuilder implementation. Other PaintSink implementations retain a typed UnsupportedPaintSink default. Legacy push_surface_fill/push_admitted_surface_fill and the four existing SurfaceFill variants remain unchanged: their infallible API is not widened to hide failed analytic admission. This expressly replaces the inactive HAL-384 SurfaceFill::Analytic entry proposal; the one checked material family still has only one renderer path.

Validate finite origin, dimensions, endpoints and corner radii. Absolute origin/endpoints and positive extents are bounded by 1048576 logical units. Finite nonpositive width/height is an empty draw; zero opacity is an absent draw. Visible width and height must be at least 1.0; each own corner is in [0,min(width,height)/2]; bevel_width must not exceed min(width,height)/2. Copy immutable material/geometry into SceneNode::AnalyticSurface, SceneNodeKind::AnalyticSurface=23. No style chooses target, clip, widget geometry or global Z. All existing node IDs remain unchanged.

The new direct renderer family is PipelineId::AnalyticSurface=13, verified unused after current 1..12; do not reuse Shape IDs or change HAL-358/388 vertices/shaders. Use the normal scene-diff, Batcher, immutable cross-pipeline schedule and existing Main/Overlay passes. No new RenderGraph pass, sampled image, resource producer, full-screen operation or second appearance resolver.

### 8.3 Final inherited clip, target and finite-capacity admission

Local emission does not attest future ancestor clips. During final composed-scene Build, the Batcher captures the complete current inherited stack. This profile supports any number of ordinary rectangular clips and at most ONE positive-radius rounded ancestor, using its original scroll-projected rectangle and all four radii, not the already-intersected rectangle that would move its corners. Preserve that raw source rect in the existing private ClipStackEntry; do not change legacy ClipState projection or any old pipeline's behavior. The rectangular intersection remains the existing scissor. A later inner rectangular clip must not erase the selected rounded ancestor.

While scanning, validate every rounded entry for finite nonnegative radii, including entries containing only zero or invalid radii. For each positive-rounded entry validate finite positive raw bounds and radii no larger than half its shorter side. A second positive-radius rounded ancestor is not represented by a single mask and must refuse the whole Build. Add DrawPlanBuildError::UnsupportedAnalyticSurfaceClip { surface_id, node_key, rounded_clip_depth } and InvalidAnalyticSurfaceClip with the same fields; depth identifies the second positive-rounded entry or the invalid entry respectively. When no positive-rounded ancestor is present, clip_enabled=0; for one admitted rounded ancestor, clip_enabled=1 and the shader always evaluates that coverage, independent of the old diagnostic disable flag. A changed outer clip must be requalified even when the material's local Arc/Paint is retained.

Use current renderer-owned DPR; first execution domain is finite [0.25,8]. Derived scroll-projected geometry and AA-expanded endpoints must remain finite and within the declared coordinate bound. Outside that domain return DrawPlanBuildError::InvalidAnalyticSurfaceTarget { surface_id, node_key } before Compile, not a fabricated SurfaceError.

The initial total visible analytic occurrence limit is 512 per complete DrawPlan, across surfaces, reusing the existing Gradient's bounded scale without borrowing its storage. Refuse excess with DrawPlanBuildError::AnalyticSurfaceCapacityExceeded { surface_id: SurfaceId, limit: usize, requested: usize } with limit=512, before producing a partial DrawPlan. Batcher local ordinals are checked and bounded; disabled/empty materials consume no occurrence. Existing Build Result propagation remains the only failure path; ordinary no-analytic scenes and renderer Compile/SurfaceError signatures stay unchanged.

### 8.4 Shader binding and ordered parameter ownership

Vertex location 0 is absolute logical vec2<f32>; entry points vs_main/fs_main use unchanged canonical group 0 Globals. Group 1 binding 0 is one dynamic AnalyticSurfaceParams uniform of exactly 384 bytes, in slots of align_up(512, device.min_uniform_buffer_offset_alignment) bytes. For a device with 256-byte uniform-offset alignment the slot is 512 bytes; this is arithmetic, not a hardware-measurement claim. The exact ordered fields are:
- 0..15 rect_origin_size.
- 16..31 gradient_p0p1.
- 32..47, 48..63, 64..79 straight-linear opaque base_0/base_1/base_2.
- 80..95 straight-linear rim RGBA, zero when absent.
- 96..111 own corner radii in tl,tr,bl,br order.
- 112..127 shape = bevel_width, bevel_slope, roughness, reserved zero.
- 128..143 optics = diffuse_strength, specular_strength, rim_strength, ambient_strength.
- 144..159 limits = max_interior_uplift, opacity, 0, 0.
- 160..223 light0 as direction_intensity, color_RGB_zero, center_radius and rotation_cos_sin_zero_zero.
- 224..287 light1 in the same order.
- 288..303 clip_control = enabled u32, 0, 0, 0.
- 304..383 existing 80-byte RoundedClipUniform layout for the ONE admitted original ancestor. No second parser or own uniform layout for that clip.

Compile uses renderer-owned parameter storage, vertex/index buffers and existing staging lifetime. Allocate the new pipeline/buffers lazily only when a valid nonempty analytic request is compiled. No analytic allocation/upload/draw occurs on old-only scenes. The bounded 512 occurrences fit 2048 vertices and 3072 Uint16 indices without overflow. Check target resource limits before a complete executable plan is returned; genuine GPU allocation failure follows the existing renderer resource boundary, never silent truncation.

Each occurrence has a deterministic checked one-based surface-local parameter ordinal. For PipelineId13 only, the existing DrawBatchKey parameter-selector lane (texture_id, already used for non-image Gradient parameters) carries that ordinal; it is NOT an Image registration or global resource identity. Keep image_generation=None and shape_type_id=None. Compile maps (actual SurfaceId, ordinal) to its frame-local dynamic offset in compositor order; distinct occurrences never merge or alias through a hash collision. Retained semantic identity uses actual material/geometry/clip values, not that transient offset. Required front/back order remains strict Z and closed control-subtree order.

### 8.5 Exact own shape and independently lit face

Let p be current absolute logical fragment position; U=(p-rect.origin)/rect.size. Let B be the existing piecewise linear interpolation of the three opaque base RGB stops at t=clamp(dot(U-p0,p1-p0)/dot(p1-p0,p1-p0),0,1).

Set q=p-(rect.origin+rect.size/2), h=rect.size/2. In logical coordinates positive x is right and positive y is down. Select tl/tr/bl/br using q.x<0 or >=0 and q.y<0 or >=0. Let v=abs(q)-h+radius, vp=max(v,0); signed distance d=length(vp)+min(max(v.x,v.y),0)-radius. If length(vp)>0 the 2D gradient is sign(q)*vp/length(vp); otherwise it is (sign(q.x),0) when v.x>=v.y, and (0,sign(q.y)) otherwise. Define sign(0)=0. A zero gradient yields the front normal; no zero-length normalization is performed.

Let e=clamp(1-max(-d,0)/bevel_width,0,1) for positive bevel_width, otherwise e=0. For e=0 or zero gradient use N=(0,0,1); otherwise k=bevel_slope*e and N=(k*normalize(gradient),sqrt(max(1-k*k,0))). This is one synthetic normal for the actual face, not a mesh or second outline.

For each of the exactly two lights, set delta=U-center_uv and rotate to (cos*delta.x+sin*delta.y,-sin*delta.x+cos*delta.y); divide each component by the corresponding radii_uv; E=exp(-0.5*dot(ellipse,ellipse)). L is the checked stored direction; V=(0,0,1); H=normalize(L+V). Define D=clamp(dot(N,L),0,1), p_spec=4+60*(1-roughness)^2, P=pow(clamp(dot(N,H),0,1),p_spec), F=0.04+0.96*(1-clamp(dot(V,H),0,1))^5. Smoked Glass is the dielectric profile; no metalness selector is silently admitted.

R=B*(1+ambient_strength)+sum(E*light_strength*light_RGB*(B*diffuse_strength*D+vec3(F*specular_strength*P))). Define Y(X)=dot(X,(0.2126,0.7152,0.0722)), allowed=Y(B)*(1+max_interior_uplift)+0.008*e. If Y(R)=0, S=0; if 0<Y(R)<=allowed, S=R; otherwise S=R*(allowed/Y(R)), whose quotient is in [0,1]. Then S=S/max(1,max(S.r,S.g,S.b)). Do not calculate an unguarded quotient, clamp independent channels to hide overflow or invent background samples.

### 8.6 Independent directional rim and final composition

Use the same actual N, E, D and P, but a separately authored rim strength. Define g=clamp(sum(E*light_strength*Y(light_RGB)*D*P),0,1), w=e*rim_strength*rim_color.a*g. If rim is absent or w=0, C=S exactly; otherwise C=mix(S,rim_color.rgb,w). Thus zero rim does not extinguish ambient/diffuse/face-specular light, and zero source radiance does not leave a constant gold outline. The rim's additional color mix is explicitly bounded by w<=0.20, confined to the bevel; the face interior uplift bound is unchanged. This is physically inspired 2.5D reflection, not energy-conserving PBR or emitted light transport.

Compute own_aa=max(fwidth(d),0.5/current_DPR) and own_coverage=1-smoothstep(-own_aa,own_aa,d). Expand only the raster quad by 2/current_DPR logical pixels to include this finite derivative-AA support; allocated layout/hit geometry never changes. Final alpha is opacity*own_coverage*ancestor_coverage; final RGB=C*alpha. Ancestor coverage uses the existing RoundedClipUniform/Gradient geometric coverage law on the captured original rounded rect, plus normal rectangular scissor, with each coverage applied once. No post-composition filtering, grain, dither, extra color transfer or changes to gradient.wgsl. An opaque or translucent material sees backdrop only through ordinary OVER blending.

No-light/no-ambient/no-rim equals the mathematical three-stop face before the existing Gradient anti-banding correction. Do not demand byte equality with the independently dithered old shader or silently disable its dither. CPU/GPU comparisons must isolate that known distinction.

### 8.7 Completion and proof

A real ordinary native App example must compare plain Gradient, Smoked Glass with rim disabled, the same material with directional rim enabled, and translucent Smoked Glass over real changing background content, without turning all other controls into glass. Include source light reversal, zero opacity and independently disabled rim controls in the owning tests. Product palettes/layouts remain unchanged; examples supply declared fixture values only.

Proof must cover exact input rejection and 384-byte packing; finite black/near-black and extreme valid illumination, guarded quotient branches and reported GPU subnormal behavior; alpha 0/0.5/1; actual own asymmetric corners/AA and one inherited rounded mask; outer-rounded plus inner-rect preservation; two-rounded typed refusal and clip-only retained reuse/recovery; 512/513 occurrence boundary; parameter identity across at least two surfaces; strict Z with text and unchanged focus/input; no idle frame demand and correct unmount. Actual 1x/2x GPU pixels are compared with the independent CPU equations, with format-specific quantization tolerance stated in the test. Separate actual native capture from headless evidence and from JC optical acceptance.

Preserve working Local Ambient Glow, LuminousContour, Gradient/Solid/Image/NinePatch, Button material and current Compile API. Do not rerun a previously timed-out broad renderer suite without a concrete new diagnostic objective; focused affected ordering and new material proofs are sufficient for this unit. The later Frosted Glass side-by-side visual comparison remains part of programme acceptance, not a reason to fake frosting or block this independently useful material.

## 9. S1 supervisory source and execution review (2026-11-13)

Independent Primary review matched the checked constructor, exact384-byte parameter record, directed face/rim shader, raw-ancestor capture, typed final Build and retained tests to section8 and HAL389 section7. The retained execution evidence is target/evidence/hal386389-s1-20261113/EVIDENCE.json (SHA256 4704b8ff6bfd88dbacd2c400adc46638a5bb0e0613a922fcbf71b628e362d1f4). The final shader is c5f80098d3d671e32695bec31e9cd6f97343f54aa1ac4649e3823bb9f7a6dacd.

The Primary additionally completed typed Grip check plus the analytic_surface filter: zero errors,118 warnings and10 passed/0 failed. The executor's initial two RED fixture/oracle premises are retained as history; the corrected helper-lane derivative oracle keeps the two-encoded-code tolerance. Native capture provenance and A/B comparison records were inspected, not independently accepted as JC appearance or physical scanout. Two winit diagnostics and the earlier broader renderer_z_order timeout remain unqualified. Technical source/API and focused CPU/Metal acceptance does not close all optical-effects work.

## 10. Coordinated HAL387 S1 micrograin consumer (2026-11-13)

Binding under the standing implementation mandate. HAL387 section7 adds one independent checked SurfaceMicrograin value to the existing SurfaceAnalytic owner. The original constructor and fallible paint operation remain source-compatible; with_micrograin adds or removes the optional immutable value. The texture acts on fully evaluated S before the independent rim mix, never on alpha, geometry, text or backdrop. The lighting cap continues to apply to smooth S; the additional reference-luminance texture budget is explicitly owned by HAL387, not additional illumination.

The original 384-byte record is the unchanged prefix of the new416-byte record defined by HAL387 section7.5 and HAL085A. Slot stride,512-occurrence limit, surface-local ordinals, pipeline13, node23 and all clip/target error ownership stay unchanged. None/zero grain preserves existing output; old shaders and SurfaceFill variants remain untouched. This does not implement Frosted Glass or extend grain to another unadmitted material.
