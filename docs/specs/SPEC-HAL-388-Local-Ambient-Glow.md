# SPEC-HAL-388: Local Ambient Glow

**Status:** ADOPTED / BINDING for the first S1 renderer/paint profile defined in §7, per JC's 2026-11-13 explicit implementation instruction; §7 controls where earlier candidate text is less precise. No other material, physical light transport, default Button skin, glass, grain or rim is activated.
**Date:** 2026-11-13.
**Owner:** Halcyon paint and renderer, under HAL-012 appearance and HAL-359 composition.
**Confirmed JC direction:** Ambient Glow is an independent effect, not an obligatory Glass or Rim Light component.
**Governing owners:** HAL-002/002A, HAL-012, HAL-024, HAL-085A, HAL-354, HAL-359 and existing HAL-358 for contour-only illumination.
**First user result:** A dark primary button has a restrained, spatially bounded soft luminous pool around and behind it; its actual face, caption and hit target remain unchanged.

## 1. Meaning and scope

Local Ambient Glow is self-authored emitted-looking illumination around one element. It is a localized two-dimensional halo, not verified physical illumination cast onto independently rendered neighboring materials, a global bloom pass, a shadow, a focus-owner state, or a second glowing border. A nearby surface may *appear* illuminated because it lies beneath composited glow pixels; its own material/shading input is not mutated.

Its value is independent of the base material (Solid, Gradient, Smoked/Frosted), reflection (HAL-389) and contour emission (HAL-358). Product styles select explicit glow where meaningful, such as a primary action or current selection, without granting the renderer power to decide which action is important.

## 2. Proposed authored optical description

**INV-388-001 FINITE LOCAL LOBES:** A checked immutable glow value has zero, one or two independently authored elliptical lobes, each with finite straight-linear RGB source hue and source alpha a_i in [0,1], local-UV center, positive physical/logical radii, intensity i_i in [0,1], and finite bounded orientation. For the first proposed profile, each lobe's effective maximum outset from the owning rect is <=48 logical pixels, with current DPR conversion owned by the renderer. Invalid, negative or oversized requests fail rather than silently expanding layout or being clipped to a fake smaller footprint.

**INV-388-002 EXACT COMPACT FALLOFF:** For lobe k, transform current local point into its rotated elliptical coordinates: q_k=sqrt((x_k/rx_k)^2+(y_k/ry_k)^2). Define u_k=clamp(1-q_k,0,1) and f_k=u_k*u_k*(3-2*u_k). Thus f=1 at center, f=0 and first derivative zero at and beyond q>=1, with no rectangular Gaussian truncation seam. Effective lobe alpha is w_k=source_alpha_k*intensity_k*f_k. All inputs and intermediate values are finite; outside finite ellipse no halo pixels are emitted. This initial polynomial is the normative candidate for later adoption; it is not a 'truncated Gaussian' in disguise.

**INV-388-003 MATERIAL INDEPENDENCE:** With halo intensity zero, the material face, text, focus, border and retained scene remain identical to the baseline. The glow does not need an inner border, halo emitter contour or “glass” source; no hidden illumination is appended when a control is merely dark or selected.

**INV-388-004 EXACT TWO-LOBE MERGE AND COLOR:** With k=1..2 and w_k in [0,1], combine lobes *commutatively* rather than by order-dependent repeated OVER. Let w_sum=w_1+w_2, A=1-(1-w_1)*(1-w_2). If w_sum=0, output exact RGBA zero. Otherwise C=(w_1*C_1+w_2*C_2)/w_sum with source-hue straight-linear RGB C_k in [0,1], and output (A*C,A) in linear premultiplied RGBA, with ordinary inherited clip/coverage applied only by its existing owner. This bounded source-over-like coverage union is not physically additive HDR light transport, and no hidden third light or saturated bloom is implied. Equal lobe order and zero intensity yield identical output.

## 3. Geometry, layering and ownership

**INV-388-005 NONINTERACTIVE OUTSET:** Glow draw coverage may extend beyond the allocated button/panel face but never changes layout, hit-test rect, scroll extents, reveal, focus/capture geometry or child order. It remains inside the actual admitted ancestor clips and compositor surface. Hiding or unmounting the source removes its glow via normal retained composition.

**INV-388-006 STRICT Z AND SOURCE TRUTH:** Authored owner places a halo below its own face, text and mandatory cues by strictly different Z under HAL-359 and within the existing closed owning clip/surface. Equal-Z emission order cannot establish back/front semantics. The single resolved glow appearance consumes actual owner-provided state; it cannot automatically create a new selected/focused semantic state or independent overlay. The finite halo may overlap adjacent visible pixels *within the same lawful clip* but does not mutate adjacent materials or become an interactive surface.

**INV-388-007 STATE SOURCE:** Hover, pressed, selected and disabled facts may modulate this decoration only when their existing owning widget/product policy explicitly supplies them. The effect does not infer user semantics, consume pointer input or create a second focus cue. Static glow has no Timeline handle or continuing frame demand; a separately admitted animation, if ever requested, uses only the existing lawful Timeline owner.

**INV-388-008 SINGLE EFFECT:** The normal implementation should use the existing renderer's finite analytic surface/shape machinery when capable. HAL-358 already handles thin luminous contours with a radius bound and optional local fronts; it is reused for contours, not generalized by secretly attaching extra strokes or glow passes around a button. A broad elliptical area may require a distinct *bounded* direct paint primitive after source owner proof, not a general bloom engine.

## 4. Prohibitions

**FORBID-388-001:** No automatic glow on all controls, full-screen bloom, light propagation graph, globally mutable light list, third-party shader or new per-widget GPU owner.
**FORBID-388-002:** No change to focus/capture meaning, enlarged interaction, clip escape, cross-surface light claim, text blur, shadow-as-light substitution or repeated fake radial borders.
**FORBID-388-003:** No unbounded bloom, hidden timer, permanent redraw demand, silent fallback to a plain border or unverified emission-energy claim.

## 5. Conformance and intended use

A later owner unit must prove finite/invalid parameter rejection, the stated smoothstep polynomial with exact zero at/outside both elliptical support boundaries, a strictly continuous boundary with zero slope, full [0,1] channel/alpha bounds, commutativity of two-lobe union, zero-lobe and zero-intensity exact absence, no double composition or equal-Z reliance, owned ancestor clipping, unchanged hits/text/focus, retained replacement on hide/unmount and no idle repaint. Native 1x/2x tests compare off, one-lobe and two-lobe primary actions through real rest/hover/pressed/disabled states, with JC selecting the visible balance. No runtime implementation, physical energy transport or benchmark is claimed.

No hardware performance measurement, source code change or native appearance claim follows from this inactive candidate.

## 7. Binding S1: Local Ambient Glow through Existing ShapePipeline (2026-11-13)

**Mandate and status:** JC selected independent optical effects, instructed Daedalus to write the SPECs itself, and explicitly ordered implementation to begin. This is the first individually useful complete renderer capability. S1 implementation is NOT YET VERIFIED. HAL-385/386/387/389 remain Candidate/Inactive, HAL-384 remains PROPOSED/INACTIVE and HAL-358 stays binding and unchanged.

### 7.1 Observable result

A real Halcyon native App example must display a dark button-like surface with its existing sharp text, plus a source-authored one- or two-lobe soft glow behind the face, including a zero-lobe comparison. Each halo extends outside its allocated face as permitted by existing clipping, without changing layout, hit testing, scroll extents, keyboard/capture/focus policy or target ownership. No default Button, product palette or hover/press state is silently changed.

### 7.2 Validated public value and emission

The checked value `LocalAmbientGlowAppearance` holds an inline fixed count of 0..=2 `LocalGlowLobe` values, with no allocation for lobe storage. Each `LocalGlowLobe::try_new(center_uv: Point, radii: Point, rotation_cos_sin: Point, color: Color, intensity: f32) -> Result<Self,LocalAmbientGlowError>` validates: both center_uv components finite and in [0,1]; both radii finite in [0.5,48] logical pixels; rotation finite with squared cos/sin length in [0.9999,1.0001]; straight-linear color RGBA each finite in [0,1]; intensity finite in [0,1]. The checked `LocalAmbientGlowAppearance::try_new(lobes: &[LocalGlowLobe])` copies 0..=2 into inline ownership and rejects over-capacity, nonfinite, out-of-range or non-unit input via distinguishable typed `LocalAmbientGlowError`. No implicit normalization or clamping. A zero lobe count or all lobes with zero effective alpha generates no primitive, GPU work or frame demand.

`PaintSink::push_local_ambient_glow(&mut self, rect: RectF, appearance: LocalAmbientGlowAppearance, z_index: ZIndex, key: Option<SceneNodeKey>) -> Result<(),LocalAmbientGlowError>` is the public paint operation; `SceneBuilder` supplies its exact checked implementation. Existing non-SceneBuilder PaintSink implementations preserve source compatibility through a typed `UnsupportedPaintSink` default refusal, never a panic, dropped requested effect, or success-without-render. The given destination rect remains the existing owner-provided geometry, with finite logical origin/endpoints and finite strictly positive dimensions for a visible effect, all absolute coordinate magnitudes <=1048576; empty extents emit nothing. Validation and typed errors precede scene-node emission. No widget owns Device/Queue, GPU buffer, renderer target or backdrop source.

### 7.3 Identity, exact shader packing and bounds

Use existing immutable SceneNode and Batcher with `SceneNodeKind::LocalAmbientGlow=22` and existing ShapePipeline with `ShapeType::LocalAmbientGlow=5`, verified unused after HAL-358's 21/4 respectively. These are the only admitted new numeric IDs. Preserve ShapeVertex 112-byte stride, nine attributes, shader entry points, bind groups and existing shape types 0..4 exactly.

For shape 5 only: existing `ShapeVertex.position` and `local_pos` are the current absolute logical quad coordinate; `color` contains lobe0 straight-linear RGBA; `params0=(absolute_center0.x,absolute_center0.y,radius0.x,radius0.y)`; `params1` contains the same fields for lobe1; `params2` contains lobe1 straight-linear RGBA; `params3=(cos0,sin0,cos1,sin1)`; `contour_gains=(intensity0,intensity1)`; `shape_type=5`, padding zero. Absent lobes pack zero in all their lanes; shader skips zero intensity/source alpha before dividing by a zero absent radius. Branch on shape type 5 **before** ordinary shape SDF, zoned and HAL-358 contour code. The original shader outputs for 0..4 must remain unchanged.

Actual centers derive as `rect.origin + rect.size * center_uv` and undergo current scroll translation exactly once. For each rotated ellipse the axis-aligned half-extents are `sqrt((rx*cos)^2+(ry*sin)^2)`, `sqrt((rx*sin)^2+(ry*cos)^2)`; the renderer unions up to two physical-candidate logical ellipse rectangles into one finite quad, with no padding for zero-support falloff. The max 48 logical radius keeps the material's finite visual outset <=48 from the owner rect; expanded halo coverage does NOT modify layout/hits, scroll extents or routing. Current clipping, scissor and SurfaceId scope remain renderer-owned. If an exact required nested clip is not admitted on that path, return typed unsupported rather than pretend a geometric radius is a parent clip.

### 7.4 Exact bounded fragment equation

For each active lobe k and fragment world-position p, compute delta=p-center_k; rotate by its checked cos/sin to x_k,y_k; compute `q_k=sqrt((x_k/rx_k)^2+(y_k/ry_k)^2)`, `u_k=clamp(1-q_k,0,1)`, `f_k=u_k*u_k*(3-2*u_k)`, `w_k=color_k.a*intensity_k*f_k`. With `w_sum=w0+w1` and `A=1-(1-w0)*(1-w1)`, when w_sum=0 output exact RGBA zero; otherwise `C=(w0*color0.rgb+w1*color1.rgb)/w_sum`, output `vec4(C*A,A)`. Each component is finite in [0,1], premultiplied-linear and independent of authored lobe order. At the ellipse support q>=1 both value and first derivative are exactly zero. This is a compact smoothstep-based falloff, not Gaussian, HDR, additive lighting or a post-processing bloom. An alpha-zero/disabled lobe must not divide by zero. The existing renderer applies only the real admitted ancestor-clip/target policy, with no extra alpha or sRGB conversion.

### 7.5 Order, retained dependencies and mandatory proof

The consumer/paint owner assigns strictly different Z for glow < face < text < mandatory focus, respecting HAL-359; equal-Z insertion order provides no authority. No global overlay, cross-surface light claim, hidden animation or continuous idle repaint. Retained identity uses actual rect/geometry, both immutable lobes, current clip/scroll/Z/surface, target/DPR and optional SceneNodeKey. Removal/replacement invalidates actual old and new halo coverage; no phantom hit target or stale cached glow.

Complete S1 proof requires typed invalid/zero/two-lobe validation, CPU reference for the compact equation at center, overlap, support edge and both lobe orders, full premultiplied color bounds, exact vertex data/quad union, scroll + clipping + strict Z + retained/unmount, actual wgpu draw/readback at 1x/2x where available, preservation of existing ShapeType 0..4 HAL-358 shaders/tests, no work for unused glow, and a real native App example visibly demonstrating off/one/two lobes. Report source, headless GPU, native and physical display boundaries separately. Do not claim JC's visual acceptance. Implementation may include only the necessary paint/scene/batcher/shader sources, existing test owner, one native example and proportional changelog/release accounting; preserve all existing working functions and foreign source.

## 8. Adopted S1A: Post-Composition Inherited-Clip Admission and Typed Build Refusal (2026-11-13)

**Status: ADOPTED / BINDING corrective extension to §7 under JC's standing implementation mandate.** HAL-388-S1 returned BLOCKED / NO PRODUCTION EDITS after source qualification established that local Paint precedes retained ancestor composition. This section defines the one missing executable failure boundary; it supersedes §7.2/7.3/7.5 only where those could wrongly imply that `PaintSink` knows the complete inherited clip or can return the downstream error. It changes neither optics, the two-lobe ABI, ShapeType=5, SceneNodeKind=22, nor existing shape/shader groups.

**Source-qualified evidence:** `src/core/app.rs:5726-5756` paints an isolated local `SceneBuilder`; `:5538-5559` reuses clean local fragments; `:5600-5629` applies actual parent clips, which can change independently. `src/renderer/batcher.rs:991-1043` has the real traversal stack, while `:1142-1156` projects only its topmost rounded entry into ordinary `ClipState`. `ShapePipeline` and `shape.wgsl` bind only Globals; `pipeline_dispatch.rs:185-204` applies rectangular scissor to Shape. The RenderGraph `compile_multi` output reports `wgpu::SurfaceError`, which is not an appearance/clip-admission error and MUST remain such.

### 8.1 Ownership split and supported result

Local `PaintSink::push_local_ambient_glow` validates the immutable optics and local rect and emits a candidate SceneNode. Its `Ok(())` means **local emission accepted**, not that all future ancestor composition is clip-capable. The owner of complete inherited clip truth is the CPU Build traversal: existing `DrawPlanBuilder<MultiSurfaceContract>` / `Batcher` flattening of each fully composed per-surface `SceneGraph`, strictly AFTER the retained local/parent assembly and BEFORE GPU Compile. This is not a widget callback, user input authority, late Paint, new global, GPU readback or Build-time semantic mutation.

The initial S1 ShapeType=5 path supports only rectangular ancestor clips via existing effective rectangle/scissor. It does NOT support any genuinely rounded ancestor clip because it has no shader mask binding. Treat `Some(RoundedCorners)` with all corner radii exactly zero as rectangular; any positive corner radius anywhere in the **entire active inherited clip stack** is unsupported for a nonzero LocalAmbientGlow emission. Inspect the full `Batcher.clip_stack` at the exact glow emission in final flatten traversal, including earlier rounded ancestors hidden by later rectangular clips. Never infer eligibility from `SceneBuilder.clip_stack`, current `ClipState.rounded`, the top stack entry alone, a cached local fragment, or a point-in-time style declaration. Root-local examples with no rounded ancestors remain fully executable.

### 8.2 Single typed Build error, before renderer acquisition

Introduce one publicly readable `DrawPlanBuildError::UnsupportedLocalAmbientGlowClip { surface_id: SurfaceId, node_key: Option<SceneNodeKey>, rounded_clip_depth: usize }`. `rounded_clip_depth` is the one-based depth of the first positive-radius rounded entry in the *actual full composed stack*, not current topmost depth. A glow with zero lobes or zero effective alpha emits no node and MUST NOT trigger refusal.

`Batcher` records the first such local glow requirement as an internal typed refusal during actual completed per-surface flattening. The current `DrawPlanBuilder::build_multi`, `build_multi_with_presentation_bindings` and common `build_multi_impl` return `Result<DrawPlan<MultiSurfaceContract>, DrawPlanBuildError>` instead of an unconditional `DrawPlan`. The owning builder wraps the internal requirement with the actual `SurfaceId`, preserves the node's optional key and fails *before* publishing a partial DrawPlan or acquiring target GPU resources. The current `WgpuRenderer::compile_multi`, `compile_multi_for_surfaces`, `compile_sdf_frame`, `render_multi` and `wgpu::SurfaceError` signatures and meanings remain unchanged. No unsupported appearance error is disguised as a surface-loss or allocation failure.

All existing Halcyon callers of the affected DrawPlanBuilder entry points MUST be migrated in the **same source unit** to receive the new Result with their actual ownership-correct failure handling. No `.unwrap()` or panic in a normal App/production path, no `Ok(None)` reported as successful skip, no silently dropped glow, stale accepted cached plan, best-effort partial graph, partial target presentation or automatic unapproved fallback. The native App surfaces the typed refusal through its existing observable error/log boundary and does not compile/present that invalid plan. Test/example callers may use explicit checked assertions when their known source must succeed. Ordinary scenes without type-5 glow have exact successful behavior and remain complete. Build failure does not alter stored retained fragments or make old/foreign widgets dirty; a later legal clip or removal makes the next normal Build eligible again without hidden sticky state.

### 8.3 Retained clip-only change and tests

Required actual proof includes an ordinary valid rectangular ancestor scene followed by its independently modified rounded ancestor while the leaf's local `Arc<[SceneNode]>` remains reused and its Paint is **not** rerun; that next Build returns the exact typed `UnsupportedLocalAmbientGlowClip` with real `SurfaceId`/key/depth and never reaches Compile. Also prove a rounded outer clip followed by inner rectangular clip is rejected; a zero-radius rounded clip is accepted; a removed/disabled glow emits neither primitive nor refusal; reverting to rectangular clips succeeds without stale refusal; correct ordinary Shape 0..4 and HAL-358 results remain unchanged; the supported root-local 1x/2x native glow comparison and its optical/GPU proof from §7 still complete. Reuse current retained-fragment and renderer test owners; do not invent another error bus, resource owner, API fork, renderer pipeline or a clipping workaround. Full production-test and externally used build callers must continue to compile after the deliberate typed-Result contract evolution.

**Completeness:** Repair the real S1 observable objective and rerun the original native example. This correction does not authorize changing the shader layout for shape 0..4, arbitrary rounded masks, a new render graph, a separate feature flag or unrelated UI behavior.

## 9. Primary independent review of S1/S1A (2026-11-13)

The supervising technical reviewer independently inspected the live checked paint values and scene emission, the complete-stack Batcher refusal, the Result-returning DrawPlanBuilder, normal App Build-error handling, the actual shape-5 WGSL equation, and the retained WidgetTree test. The previously blocked inherited-clip requirement is implemented at the correct CPU Build boundary. The retained test preserves the identical local Arc and Paint count of one while its parent changes clipping, refuses the invalid composition, recovers, remains idle, and removes the effect on unmount.

**Accepted boundary: implemented source/API, focused CPU tests and actual GPU execution for the specified S1/S1A profile.** The real renderer test compares every pixel against a linear-premultiplied CPU reference, including 1x/2x Metal, rectangular scissor and scroll, swapped-lobe equality, exact zero support, and strict face-over-glow ordering. The observed shader SHA256 is 67260a3736baf6aa4b5fdb21e034fac62279b18c19bd6072c6c85823be6cdae6.

Stored execution evidence in target/evidence/hal388-s1a-20261113 records all-targets compilation exit 0; local_ambient_glow 7 passed; luminous_contour 17 passed; draw_plan 19 passed; strict_z_ 3 passed; and surface_draw_command_ 5 passed. These overlapping filters are not a distinct-test total. Existing evidence was reused rather than replayed without a changed input.

The ordinary App native launch/capture/reap receipt and the original 2096x944 capture file were verified; its SHA256 is 42ca8f03659bb0e72f9e0eb081b752ce45165a7e563d80725c1c62b118b59960. This review did not independently judge the captured pixels or establish physical input/scanout or JC optical acceptance. The broad renderer_z_order invocation timed out at 180 seconds with signal 9 and is NOT a full-suite PASS; its cause is unqualified. The two recorded winit no-handler diagnostics are not classified as repaired or harmless. Those boundaries remain explicit and do not invalidate the separately qualified focused source/GPU evidence.

This record changes no production behavior and does not adopt another optical effect or product skin. The original independent-material programme remains incomplete until its other requested capabilities are implemented and separately qualified.
