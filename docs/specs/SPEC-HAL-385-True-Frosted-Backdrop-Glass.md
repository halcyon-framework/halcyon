# SPEC-HAL-385: True Frosted Backdrop Glass

**Status:** ADOPTED / BINDING for the first current same-surface Frosted Glass profile in section 8 and its coordinated owner amendments. Sections 1-7 retain intent where consistent with section 8. Implementation and JC optical acceptance are not implied.
**Date:** 2026-11-13.
**Owner:** Halcyon compositor, renderer and HAL-012 appearance resolution.
**Confirmed JC decision:** Real Frosted Glass with backdrop blur is distinct from Smoked Glass without backdrop blur.
**Governing owners:** HAL-002/002A, HAL-012, HAL-024, HAL-085A, HAL-354, HAL-359, HAL-084 and HAL-295A. Retired R-007/R-008 provide no current authority.
**Related candidates:** HAL-386 Smoked Glass; HAL-387 Surface Micrograin. Neither is an implicit fallback.
**First admitted observable scenario:** A native floating-looking panel composed within one qualified Halcyon base SurfaceId blurs moving lower-Z content on that same surface while preserving its sharp foreground text and controls. Reading an independent overlay/modal SurfaceId, another OS window or a swapchain is not admitted by this initial contract.

## 1. Problem, purpose, scope

A translucent rectangle, dark gradient or frozen screenshot cannot reproduce real frosted glass. This contract describes a backdrop-dependent material whose scattering acts on the *actual current background* at the lawful surface position. It changes presentation, never hit geometry, focus, input, accessibility geometry, layout or product data.

## 2. Optical contract

**INV-385-001 CURRENT BACKDROP:** With positive scattering the glass reads a qualified current composition of lower-order background content. It never samples its own output or its foreground descendants. A moving background changes the result in the next legitimately presented frame, not via an independent animation clock.

**INV-385-002 SCATTERING:** The authored Gaussian sigma is finite in 0..=24 logical pixels; sigma zero is an unblurred reference. The renderer derives physical support R=ceil(3*sigma*actual_target_DPR) pixels using the current positive finite DPR. Separable nonnegative Gaussian weights are normalized across the actually available kernel at each source boundary. At sigma=24, support is R=72 at 1x and R=144 at 2x. No cropped kernel, unqualified approximation or silent sigma/radius clamp is an admitted replacement.

**INV-385-003 EXACT TRANSMISSION AND COMPOSITION:** Let B be the actual lower-order prefix pixel on a renderer-owned *nonswapchain* intermediate in linear-premultiplied RGBA. F=Gaussian(B) with F=B for sigma=0. The tint C is finite straight-linear RGBA and P=(C.rgb*C.a,C.a) its premultiplied value; independently authored transmission t is finite in [0,1]. Define the replacement glass result G=t*F+(1-t)*P for all four channels. Let m in [0,1] be actual rounded own-SDF coverage times the lawful inherited clip coverage, each applied once. The updated prefix is O=(1-m)*B+m*G, also premultiplied. **O is a replacement, not G OVER an already drawn B**: the original prefix must appear exactly once, including translucent edges. Foreground text/icons/controls are rendered after O and remain sharp. An opaque tint may conceal valid blur and cannot alone prove backdrop filtering. Transmission is never inferred from alpha or product semantics.

**INV-385-004 INDEPENDENCE:** Micrograin HAL-387, reflective rim HAL-389, local ambient halo HAL-388 and emitted contour HAL-358 remain independent. No implicit grain, noise, rim, bloom or glow follows from selecting Frosted Glass.

## 3. Source authority and ordering

**INV-385-005 LEGAL RENDERGRAPH SOURCE:** The first execution contract is a closed, strictly ordered prefix of one SurfaceId. Existing HAL-359 strict different-Z order and immutable compositor surface order govern. HAL-084 Build declares nodes for (1) rendering actual lower-Z content into a renderer-owned sampled-capable nonswapchain prefix target; (2) finishing its write before reading a snapshot B; (3) the bounded horizontal/vertical Gaussian work using separately writable intermediate attachment(s); (4) computing the replacement O of INV-385-003 into a separate output target with B and F only as read-only inputs; (5) continuing the higher-Z scene and finally presenting to the swapchain *sink*. HAL-084 Compile validates acyclic dependencies, target formats, budgets and ownership; Execute runs only declared nodes. Every renderer-owned pass is represented in the graph under adopted HAL-084 INV-RG-009/010/011 and HAL-295A. Same live view read/write, ad hoc GPU encoder, independent widget resource and previous-frame screenshot are forbidden. Multiple frost operations require successive acyclic current-prefix epochs, not recursion.

**INV-385-006 CROSS-SURFACE REFUSAL:** Another compositor SurfaceId, independent overlay/modal surface, other OS window or previously presented swapchain is not a supported backdrop source. Visual overlap cannot authorize a cross-surface read. A separately adopted compositor source/lifetime extension would be required; retired R-007/R-008 and inactive HAL-363/364 do not provide it. If the prefix cannot be built faithfully, the request is typed-unavailable, never visually substituted.

## 4. Coordinates, color, resource bounds

**INV-385-007 BOUNDED FILTER:** R=ceil(3*sigma*DPR) is the authoritative physical kernel support; the initial admissible physical limit is R<=192 with a separately validated finite per-target region/attachment memory budget. Thus sigma=24 at 2x has R=144 and MUST pass the radius gate. A larger physical support, out-of-budget region or invalid scale fails explicitly; never clip the kernel, reduce sigma, enlarge hit/layout bounds or sample beyond the owned source. Fetch from the legal current-prefix region and renormalize weights at legal source boundaries; inherited visual clipping is applied to final m, not mistakenly to the source's frequency content.

**INV-385-008 PREMULTIPLIED LINEAR LAW:** B, F, P, G and O are bounded finite linear-premultiplied RGBA, componentwise 0<=RGB<=A<=1. Gaussian filtering and convex combinations preserve these bounds. The renderer applies the precise four-channel replacement O of INV-385-003; it must not additionally OVER the already-composed B, create zero-alpha colored fringes, apply a second sRGB transfer or multiply alpha twice. Own rounded AA and inherited clipping each appear once in m at actual physical DPR.

**INV-385-009 RETAINED DEPENDENCIES:** Actual source content/revision, source clip/scroll, destination geometry, sigma, tint, DPR/target and appearance generation are dependencies. Equal stable inputs may reuse valid retained output. Source change invalidates dependent glass even if its own style stays identical. Retired snapshots must never be reused after target/source loss.

**INV-385-010 RESOURCE CUSTODY:** Renderer-owned temporary attachments require exact resource, lifetime and target budgets. Insufficient allocation or missing legal source must be reported distinctly. This document authorizes no new offscreen producer, perpetual cache, per-widget Device/Queue or generic effects graph.

## 5. Forbidden behavior

**FORBID-385-001:** Do not silently replace positive backdrop blur by Smoked Glass, transparency-only paint, shadow, stale bitmap, gradient, or absent blur.
**FORBID-385-002:** Do not blur foreground children or semantic hit masks, sample outside owned clips/surfaces or bypass HAL-359 ordering.
**FORBID-385-003:** Do not grant a widget framebuffer authority, expand layout or hit bounds, create an independent frame scheduler, global mutable state, unbounded kernel or hidden runtime activation.
**FORBID-385-004:** Do not call offscreen GPU success, shader compilation or a static mockup native visual acceptance.

## 6. Required verification before adoption and implementation

A later admitted unit MUST prove a known-frequency Gaussian result against a CPU reference; sigma=0, sigma>0 and sigma=24 at actual 2x with R=144; moving same-SurfaceId lower-Z content; exact replacement arithmetic over opaque, translucent and transparent B at m=0, 1 and fractional-AA values; no double background blending; crisp text above; strict Z, scroll/clip, finite source padding and multiple sequential glass surfaces. Separately prove typed refusals for cross-surface, swapchain-source attempt, illegal graph scheduling, target loss, DPR/R and attachment budget limits. Native real-panel appearance and JC visual review remain independent gates. Only explicit subsequent HAL-084/HAL-012/HAL-085A owner admission can authorize an executable path.

## 7. Document boundary

This candidate records the selected independently useful optical effect. It changes no source, tests, existing appearance defaults, product behavior or active authority. Proposed numerical domains and final visual calibration are not adopted.

## 8. Adopted S1: current same-surface backdrop through the existing RenderGraph (2026-11-13)

**Status: ADOPTED / BINDING under JC's standing implementation mandate.** Primary Daedalus authors this exact renderer contract. It resolves the missing mechanical admission in sections 1-7; source implementation and native appearance are not implied. The independently working HAL-386/387/388/389 mechanisms remain intact. This is real filtered background, not a Smoked Glass substitution.

### Pre-Flight

- Objective: An ordinary native Halcyon App displays a rounded frosted panel over changing same-surface background, while foreground text remains sharp; sigma-zero, real positive blur and Smoked Glass are distinguishable.
- Standing objective: Complete the independent optical-effects programme without changing product skins, widget behavior or existing rendering results.
- Current role and delegation: Primary decides and authors authority through CE; existing sole Halcyon Actual implements source/tests/example; JC owns optical acceptance.
- Continuation disposition: Deliver this complete user-observable material, not a capture-only helper or an isolated blur shader. Preserve other queued Halcyon owner tasks and their return routes.
- Mandatory startup and authority: Current complete Work Doctrine, PROJECT-ENTRY, HAL-002/002A; adopted HAL-012/024/040/081B/084/085A/354/359 and this scoped reopening. Retired R-007/R-008 and inactive HAL-384/363/364 are not implementation authority.
- Authority change: One source-dependent paint request, exact immutable-order barrier, finite graph-owned prefix/filter/replacement passes, typed renderer refusal and output custody. No constitutional phase or compositor-routing change.
- Target layer verified: Existing DrawPlanBuilder/Batcher owns final clips; Compile creates per-surface ordered SurfaceDrawCommand; Main/Overlay currently write the terminal target directly. RenderGraphBuilder derives dependencies from its final writer map. No qualified current-backdrop primitive exists.
- Owned mechanisms/files: Existing paint/scene/identity/diff/batcher/draw-plan/compiled-plan/renderer/RenderGraph/submission owners, new renderer/frosted_glass directory and its shader modules, nearest existing tests and examples/frosted_glass.rs. App changes are limited to necessary error propagation; preserve concurrent text/fault work.
- Named invariants: INV-385-001..010, HAL-084 source/sink and phase rules, HAL-359 order/scope, HAL-040 transient completion, HAL-354 retained purity, HAL-085A linear-premultiplied output, HAL-012 honest appearance.
- Forbidden: Swapchain reads, stale framebuffer use, cross-SurfaceId sources, widget GPU ownership, extra frame clock, per-frame allocation churn, source-alpha double blend, silent budget/clip fallback, changed product defaults or generic effect graph.
- Reuse: Existing command encoder, scope dispatch, target registry, RoundedClipUniform law, submission receipt/completion callback and current-preparation identity; HAL-387's checked grain only for an independently selected tint texture.
- Dependent boundaries: Small explicit Compile result and output-custody extension below, with all affected callers migrated together. No other-project source edits or cross-window capture.
- Test placement: Existing paint/scene/batcher/draw-plan, RenderGraph guards, renderer_z_order, retained_value_updates and the new owned renderer module's inline tests.
- Verification: verify package halcyon test frosted_glass check timeout 600 output summary; verify package halcyon test analytic_surface timeout 600 output summary; verify package halcyon test strict_z_ timeout 240 output summary; real 1x/2x GPU readback and the ordinary native example. Each command is separate when the block time budget requires it. No automatic broad-suite replay.
- Completeness: Checked public paint, source-correct graph execution, finite resources with completion-qualified reuse, exact refusal/recovery, real changing native backdrop and sharp foreground.
- Version/changelog: Retain 0.232.0-beta for this source unit; add one proportional Unreleased capability/API note. This is not a release or measured low-end performance claim.
- Destructive/external effects: None. Preserve all foreign source and authority edits; no global input injection or Computer Use.
- Out of scope: Other OS windows, cross-surface or historical capture, arbitrary nested-mask service, HDR, generic postprocessing, automatic control/theme adoption, unrelated text diagnosis.

### 8.1 Checked authored value and ordinary paint

Add core::paint::FrostedGlassAppearance with private immutable sigma_logical: f32, tint: Color, transmission: f32 and optional SurfaceMicrograin. try_new(sigma_logical, tint, transmission) returns Result<Self,FrostedGlassError>. Admit finite sigma in [0,24], straight-linear tint RGBA in [0,1], transmission in [0,1]. Error variants are NonFiniteInput, InvalidSigma, InvalidTint, InvalidTransmission, InvalidGeometry and UnsupportedPaintSink. with_micrograin(self,Option<SurfaceMicrograin>) preserves HAL-387 zero-to-None canonicalization and introduces no required grain.

Add PaintSink::push_frosted_glass(&mut self, rect: RectF, corners: core::paint::RoundedCorners, appearance: &FrostedGlassAppearance, z_index: ZIndex, key: Option<SceneNodeKey>) -> Result<(),FrostedGlassError>, implemented by SceneBuilder. Other sinks return UnsupportedPaintSink; no success-without-emission. Local Ok validates local authored data only, never future ancestor admission.

Use HAL-386's finite geometry domain: origin, dimensions and endpoints finite and bounded to absolute 1048576; a nonempty visible rect has width/height at least 1; each corner is finite in [0,min(width,height)/2]. Finite nonpositive extents emit nothing. sigma=0 and transmission=1 is exact identity and emits no node, regardless of tint/grain. Zero tint alpha alone does not make positive blur absent. SurfaceFill's four existing variants and all existing paint signatures stay unchanged.

SceneNodeKind::FrostedGlass=24 and PipelineId::FrostedGlass=14 are the single new IDs, after current 23/13. PipelineId14 is a composition marker, NOT an ordinary direct draw shader or Image registration. Scene data are CPU-only. The marker retains actual geometry, appearance, authored order and optional key. One-based surface-local marker ordinals use the same existing parameter-selector lane as analytic occurrences; all old IDs and semantics remain unchanged.

### 8.2 Final Build: clips, source and barrier ownership

The source is the complete already-executed command prefix on the SAME current SurfaceId, not a caller-selected texture or another compositor surface. The caller cannot provide source SurfaceId, resource handle or epoch. The destination ancestor clip constrains output coverage; it is not falsely applied as a new alpha mask to background samples. Sampling may include surrounding lower-prefix pixels inside the current target to satisfy the blur support. This is the precise source scope, replacing any earlier wording that confused destination clipping with source ownership.

During final Batcher traversal, capture the real full inherited stack, current scroll projection and original rounded-ancestor rect. Support ordinary rectangular ancestors and at most one positive-radius rounded ancestor, under the same checked raw-rect/radius law as HAL-386 section 8.3. A rectangular inner clip cannot erase the outer rounded mask. Invalid radii/raw geometry or a second positive-rounded ancestor refuse the whole Build; do not alter the legacy ClipState projection or old pipeline outputs.

Every frost occurrence is an explicit boundary in the immutable HAL-359 effective order. Its source contains all commands before it in execution scope order, excludes itself and all following commands, and includes previous valid frost replacements. No merging across this marker may move text, paths, images, shadows or a control subtree across the boundary. The marker must have an exclusive EffectivePaintOrder relative to other executable items in its scope; ambiguous equal effective order is a typed refusal, not an inferred family-order promise. Main commands remain before Overlay commands. Distinct SurfaceIds never enter one prefix.

Extend DrawPlanBuildError with FrostedGlass { surface_id: SurfaceId, node_key: Option<SceneNodeKey>, reason: FrostedGlassBuildRefusal }. Exact reasons: InvalidClip { depth: usize }, UnsupportedClip { depth: usize }, InvalidGeometry, AmbiguousOrder and OccurrenceLimit { limit: usize, requested: usize }. Depth is one-based in the complete actual stack. Admit at most 16 nonidentity, nonempty occurrences per complete DrawPlan; no silent truncation. Build uses no GPU resources or OS queries.

Lower marker batches into SurfaceDrawCommand::FrostedGlass carrying the actual effective order, Z and surface-local ordinal. Existing types retain their indices. Segmented encoding consumes precisely the compiled index ranges, including text/path contiguous-range coalescing bounded by the selected range. Existing encode_draw_commands_for_scope remains the full-range ordinary entry and shares this range-aware implementation. Marker commands are never silently consumed by ordinary encode_batch.

### 8.3 Target-specific compile refusal, not fake surface loss

The physical source extent is the RenderTargetRegistry's configured_size_px and its actual DPR, NEVER logical bounds multiplied and rounded as a replacement for that registry. Validate the current target before frost resource allocation: nonzero registered extent, DPR in [0.25,8], derived finite geometry, kernel radius <=192, admitted target format and device format/usage/size limits. Empty minimized targets retain their existing nonrenderable treatment; they must not expose stale glass.

Introduce renderer::RendererCompileError with exactly Surface(wgpu::SurfaceError) and FrostedGlass { surface_id: SurfaceId, node_key: Option<SceneNodeKey>, reason: FrostedGlassCompileRefusal }. Implement Display, Error and From<wgpu::SurfaceError>. The frost reasons are TargetUnavailable, InvalidTarget, UnsupportedFormat, NonPremultipliedClear, KernelLimit { required: u32, limit: u32 }, ResourceBudget { required_bytes: u64, limit_bytes: u64 }, IncompletePrefix, UnsupportedCompanionGraph and Graph(GraphError). Actual allocation failure remains Surface(OutOfMemory), not a policy label.

Use this error in compile_multi, compile_multi_for_surfaces, compile_sdf_frame, compile_sdf_frame_with_presentation_bindings, compile_sdf_frame_with_companions and the shared compile_multi_admitted implementation; migrate actual callers and their pattern matches in the SAME source unit. Preserve every old Surface variant's previous handling inside Surface(...). Expected frost refusal is logged/returned distinctly and never becomes Ok(None), a panic, omitted requested material or partial executable frame. The existing SDF/HUD/text admission and readiness facts retain their owners; no text failure is reclassified as frosting. This section explicitly reopens only the closed HAL-081B Compile error envelope and the output custody extension in 8.8, not compositor routing or target acquisition.

**Binding narrow owner decision — 2026-11-17:** the successful Compile envelope is now `RendererCompileOutcome<T>` with `Ready(T)`, `NoTargets` and `Pending(preparation identity)`, inside the existing `Result<_, RendererCompileError>`. The error enum above is unchanged. Former `None` means only `NoTargets`. Only asynchronous browser frosted-allocation error-scope qualification may return `Pending`; it is not a successful frame, an error, or permission to encode/present a partial plan. All affected public/internal entry points and callers migrate together, and App frame records distinguish Pending, NoTargets and Failed.

The renderer owns the suspended immutable preparation and its eventual error-scope result. On WASM, `pop_error_scope` resolves asynchronously through the ordinary JS event loop; blocking `pollster`, a timer, busy polling or a new service is forbidden. Completion resumes once through the existing App event path. Keep the valid rendered frame while pending and expose no suspended graph/handles to Encode. A successful completion resumes the same preparation, or current inputs are revalidated after a change; no repeated allocation scope or perpetual Pending cycle is allowed. Supersession, cancellation and target/device loss discard stale completion for submission. An actual scope OutOfMemory remains `RendererCompileError::Surface(OutOfMemory)`. Native/no-frost behavior, current preparation authentication, budgets and section9's sealed original-command custody remain unchanged.

A target with both an effective frost occurrence and a recorded spatial-HUD companion graph is refused as UnsupportedCompanionGraph in this S1. At the existing compile_sdf_frame_with_companions entry, intersect bindings.recorded(current_frame) surface identities with the plan's frost-bearing selected targets before any frost allocation. Companions on other targets do not block those targets' ordinary work. This does not change the existing companion graph or treat its separately encoded pixels as if they were in the ordinary prefix. Registered Image output from an admitted offscreen participant remains ordinary lower-prefix image content, with its existing custody unchanged.

The initial ordinary colour formats are Bgra8UnormSrgb, Rgba8UnormSrgb, Bgra8Unorm and Rgba8Unorm with the required device-supported usages. The accumulation target has exactly the terminal format so old pipelines need no alternate shader versions. Lower-prefix clear channels must already satisfy finite 0<=RGB<=A<=1; reject invalid participating clear values rather than alter an old clear implicitly. Opaque clear and transparent black are supported. Other normal no-frost scenes retain existing clear behavior.

### 8.4 Exact pixels, finite kernel and region sizes

Let W,H be actual physical target dimensions, D its DPR. Own SDF and mask use the same four-corner distance and derivative-AA law as HAL-386; only raster bounds expand by two physical pixels. Let V be the outward-integer-rounded own rect plus that AA margin, intersected with the existing physical rectangular scissor and target [0,W)x[0,H). V is a half-open integer pixel rectangle. If empty, no frost GPU work is needed. Rounded ancestor coverage is evaluated in the replacement, not approximated by V. Require finite nonnegative renderer clip-AA input and use max(renderer_clip_aa,0.5/D) for that captured mask, so its smoothstep interval is nonzero; do not change the old pipelines' AA setting.

For sigma>0, compute sigma_p=f64(sigma_logical)*f64(D), R=ceil(3*sigma_p), R<=192. Weights are w[0]=1 and w[k]=f32(exp(-0.5*(k/sigma_p)^2)) for k=1..R, computed with f64 intermediates; remaining slots are zero. Sigma zero has R=0 and identity filtering. Every actual discrete convolution divides by the sum of weights for available source taps; no edge-clamp repetition, downsampling or radius shortening. At sigma24/DPR2, R=144. Underflow of a negligible positive weight to zero is ordinary f32 representation, not a different kernel.

S=expand(V,R) intersect target. Capture precisely S from the real current prefix into snapshot B. Horizontal output Hx covers S, vertical output F covers V. At a horizontal output pixel, sum source pixels at integer x offsets within S/target with their symmetric weights and normalize available taps. Only Hx columns inside V are consumed vertically; those columns have their entire admitted horizontal support. Vertical output at a pixel of V sums Hx at integer y offsets and normalizes available taps. Because S includes R padding, an artificial ROI boundary never removes a tap needed by V. Both filters act on all four linear-premultiplied channels. Use integer textureLoad and no filtering sampler; sRGB texture decoding/encoding belongs to the format once, never a manual extra transfer. Hx and F use Rgba16Float with proved sampled/render-attachment usage, without an optional filtering feature.

### 8.5 Real graph sequence, no last-writer cycle

Only a surface with effective frost work gets a renderer-owned full-target accumulation texture A. All ordinary commands for that target are still encoded with their existing pipelines/Globals and exact physical coordinates. Other surfaces retain the old graph and no frost allocation.

Assemble CPU-only per-target graph topology from the completed immutable draw schedule at the renderer's EXISTING topology-build seam, after normal command admission and before frost physical allocation. This is topology assembly, not another UI/frame phase. The order is:
1. Clear A with the admitted current clear and encode the first normal command segment.
2. At each frost marker, finish that render pass; copy S from A to a distinct snapshot texture B through a declared graph copy node.
3. Run horizontal blur B->Hx and vertical blur Hx->F through declared graph nodes.
4. Replace the pixels in V of A using read-only B/F and the equation in 8.6, with blending DISABLED; retain A outside V through Load.
5. Resume the exact next normal segment using Load. Repeat for later markers, respecting the Main/Overlay boundary.
6. Render one terminal full-target transfer of A to the actual output view, with blending DISABLED and integer pixel correspondence. The swapchain is only this sink and is never copied or sampled as source.

The physical A is reused sequentially, but each producing segment/replacement receives a DISTINCT logical AttachmentHandle version. Each logical version has exactly one writer; readers depend on that version, and each overwrite depends on completion of preceding readers. Bind those version handles to the same physical A only after the pure graph validator proves no overlapping sampled/copy read and overwrite. An ordered attachment Load may consume the prior version at the start of its producing render pass; it is not an overlapping texture sample. The current RenderGraphBuilder final-writer map must NOT be fed one multiply-written source handle, which would create wrong dependencies or cycles. Attachment Load preserves prior destination contents; it is not shader feedback. No pass samples the texture it is currently writing. B/Hx/F each have distinct handles. Explicit dependencies preserve the complete sequence and the last-reader-before-overwrite condition. Do not weaken cycle detection.

Pass names remain unique finite static names (bounded arrays for occurrences 0..15 and segments 0..17 (the extra split is the Main/Overlay boundary)), not leaked dynamic strings or duplicate names. Pass executors receive only their declared handles, immutable ranges/parameters and existing constrained PassContext resources; no Device/Queue/Surface/pool, no allocation and no hidden encoder submission. The graph's frozen resource bindings may expose the captured source/destination texture objects for the copy executor, but not arbitrary renderer resources or widget-selected handles.

The current output command schedule is the source of truth. Missing or withdrawn required lower-prefix content cannot be called a complete source: existing required-text refusal prevents output, and a lower-prefix image removed by normal image admission makes the participating frost surface IncompletePrefix instead of silently blurring an incomplete background. Preserve old no-frost admission outcomes. No invented historical frame restores an incomplete current prefix.

### 8.6 Replacement and optional tint-only grain

For physical pixel p in V, Bp is the original current-prefix pixel from the snapshot; Fp is its filtered RGBA (Bp for sigma zero). Tint C remains straight linear. An explicitly selected SurfaceMicrograin applies the exact HAL-387 footprint/colour function to C.rgb in material-local coordinates before premultiplication, only when C.a>0 and transmission<1. Reuse one shared pure WGSL implementation with explicit arguments; preserve the existing analytic shader's identical arithmetic and no-grain result. Fp is NEVER textured or modified by grain.

P=(C.rgb*C.a,C.a); G=t*Fp+(1-t)*P. Let m=own_coverage*qualified_ancestor_coverage, with normal rectangular scissor. Emit O=(1-m)*Bp+m*G once into A using replacement blending. There is no second G OVER Bp. At m=0, O=Bp; sigma0/t1 is exact identity; opaque tint hiding blur is not blur proof. The parent rounded mask is mandatory irrespective of the old rounded-clip diagnostic flag. Every channel remains linear-premultiplied subject to explicit format quantization. Text above the marker is not filtered; text below it is real backdrop and IS filtered.

### 8.7 Fixed shader binding record

Use canonical group0 Globals unchanged. Group1 binding0 is a read-only FrostedGlassParams uniform of 1040 bytes. Group1 bindings1/2 are unfilterable-float texture_2d<f32> reads, supplied with the appropriate real snapshot/intermediate; no sampler. Separate frosted_glass_horizontal.wgsl, frosted_glass_vertical.wgsl, frosted_glass_replace.wgsl and frosted_glass_terminal.wgsl modules have the ordinary vs_main/fs_main entry names. Common pure helper source may be assembled by the existing Rust shader owner; no consumer shader injection.

Exact ordered uniform slots (all 16-byte aligned):
- bytes0..15: own logical rect xywh.
- 16..31: own tl,tr,bl,br radii.
- 32..47: straight-linear tint RGBA.
- 48..63: transmission, sigma_p, DPR, zero.
- 64..79: target physical W,H,0,0 as u32x4.
- 80..95: V x,y,width,height as u32x4.
- 96..111: S x,y,width,height as u32x4.
- 112..127: R, ancestor_clip_enabled,0,0 as u32x4.
- 128..143: optional micrograin scale/amplitude/0/0.
- 144..159: micrograin seed/0/0/0 as u32x4.
- 160..239: the existing exact 80-byte RoundedClipUniform for the single original ancestor; zero when absent.
- 240..255: reserved zeros.
- 256..1039: 49 vec4<f32> weight slots, storing w[k] at slot k/4, lane k%4 for k0..192; unused lanes zero.

One immutable uniform per occurrence is bound without dynamic offsets. The terminal step uses the target dimensions and A; it does not require a fake occurrence or external Image identity. Fullscreen/ROI triangles may derive vertices from vertex_index; blur target coordinates map explicitly through S or V, replacement through V, terminal through target. Normal content keeps its original viewport/Globals; no translated replay of background geometry.

### 8.8 Renderer-owned completion-qualified storage

Physical textures/bindings remain with the existing WgpuRenderer; neither DrawPlan, SceneNode, widget nor RenderGraph topology owns them. A compiled frame refers to an immutable renderer preparation identity and per-surface logical resource records; the renderer's prepared frost state is tied to the same current_preparation identity. A superseded/foreign preparation cannot encode. No source pixel validity is carried across frames: every admitted frame writes its current prefix and snapshots anew. Retained reuse is CPU scene reuse, not stale blur reuse.

Reuse a finite renderer-owned frost backing pool under HAL-040 Tier2. Key free textures by exact format, extent, usages and device identity. Prefix A uses RENDER_ATTACHMENT|TEXTURE_BINDING|COPY_SRC; B uses COPY_DST|TEXTURE_BINDING; Hx/F use RENDER_ATTACHMENT|TEXTURE_BINDING. Per-plan texture charge is sum(4*W*H + sum_occurrence(12*area(S)+8*area(V))) for participating surfaces; uniforms/pooled GPU buffers are charged by actual allocated bytes in addition. Maximum per-plan charge is 256 MiB and total resident frost backing, including free, prepared, encoded, submitted and unconfirmed entries, is at most 768 MiB. All arithmetic is checked u64; target dimensions and every ROI must satisfy device.max_texture_dimension_2d. Reuse free matching backing first; evict only free unused backing before requesting more. Exhaustion is typed ResourceBudget; no blocking wait, sleep, spin or silent smaller region. Repeated identical completed workloads must stabilize backing allocations after warm-up.

The exact original command and its transient backing use MUST remain inseparable from encoding through submit or cancellation, under the adopted corrective contract in section 9. A private lease beside a caller-replaceable raw command is not proof of that relationship. The actual submission owner and its queue completion callback remain the only normal completion path; neither an unrelated submitted command nor disposal of a replacement can settle the original use. Raw export remains an explicit consuming operation which marks the affected backing Unconfirmed before returning a raw command. The finite pool, source validity and resource budgets above remain unchanged.

MultiTargetRenderOutput's command ownership is deliberately sealed under HAL-081B's coordinated S1A correction. Direct public mutable command_buffer access is superseded, not claimed source-compatible; public surface_id/surface_output meanings and raw-command capability through consuming into_raw_parts remain available. All affected Halcyon callers migrate together. The internal SDF output and headless readback carry the same command-owning value, never an independently recoverable frost lease. No public no-frost constructor can reattach exported custody. Only renderer-owned completion notices cross a queue callback; WidgetTree remains untouched.

### 8.9 Proof and native completion

Required focused proof covers checked inputs; sigma0 and positive Gaussian response; sigma24/DPR2 radius144; transparent/opaque/partially covered replacement with no double background; exact real lower-Z text/image/path/shape content; foreground glyph sharpness; two successive overlapping glass requests; Main/Overlay and separate-surface isolation; inherited original rounded mask under inner rect, clip-only retained reuse/refusal/recovery; target resize/DPR/source change; identity/empty requests; finite resource and kernel limits; graph node order and unique version handles; complete no-frost equivalence; safe stale/abandoned/submitted lease lifecycle, actual GPU completion and stable warmed allocation count.

At actual Metal DPR1/2 compare discrete filtered/current-prefix pixels to an independent CPU oracle. Establish the unfiltered real GPU source once, model the two half-float intermediate stores and final target quantization explicitly, and keep a stated two-encoded-code tolerance for ordinary representable controls. Do not hide wrong source order, missing taps or doubled alpha by expanding tolerance. Use changed background with unchanged glass local Arc/Paint to prove source invalidation rather than another glass repaint. Include real sharp foreground text from the renderer's current admitted font catalogue.

Run the ordinary zero-argument examples/frosted_glass.rs through App::run. Show Smoked Glass, sigma-zero transparent reference and positive Frosted Glass over an actual evolving high-frequency coloured background, with sharp text above. Use existing Timeline/Update ownership for a finite background motion which settles; no injected input or independent renderer timer. Capture at least two qualified current owned-window states proving backdrop change, then settled idle. Optional tint-grain is independently off/on, never evidence for blur. Do not change the existing material examples or product UIs. Separate CPU, GPU, native-window, physical-scanout and JC optical acceptance claims. Preserve current unrelated winit diagnostics and foreign work. Complete this original material result, not just its resource plumbing.

## 9. Adopted S1A: inseparable original-command custody (2026-11-13)

**Status: ADOPTED / BINDING corrective contract under JC's standing implementation mandate.** Primary Daedalus selects this exact nonconstitutional repair. It supersedes the former section 8.8 requirement to retain mutable public raw-command access alongside reusable frost custody. It changes no optical equation, shader ABI, same-surface source, graph sequence, target limit or budget. This adoption is not a repaired implementation or a passing regression.

### 9.1 Observed failure and pre-flight

The archived S1 candidate allowed replacement of MultiTargetRenderOutput.command_buffer while retaining its independent frost_use. Actual Metal completed an empty replacement through the shared submission owner while the original frost command remained owned and unsubmitted. The next Compile reused the backing: before=(1,27288), after=(1,27288). The regression frosted_glass_raw_command_replacement_retains_unconfirmed_backing failed with actual child exit 101. No corruption or physical-output event is inferred beyond this proven premature reuse.

Evidence root: the retained local evidence RESULT.md, command-replacement-RED.txt, candidate-source-manifest.json and restoration.json bind the counterexample. HAL385-CANDIDATE.patch has SHA256 955f6fea911bc634a94258b7112c2e8749131343b0b0cef28dd6632408d34e47. The unsafe candidate is archived and its 31 owned paths were restored; none of its earlier positive visual tests proves safe custody. PM-028 records this failure class.

The objective remains the COMPLETE working native Frosted Glass comparison from section 8.9, now with enforceable lifetime safety. The existing sole Halcyon Actual implements; Primary authors authority; JC owns optical acceptance. Read current Work Doctrine, PROJECT-ENTRY, HAL-002/002A, this section, HAL-040/081B coordinated corrections, PM-000/028 and existing section 8 owners before implementation. The affected mechanisms are the current encoder, MultiTargetRenderOutput, SDF/HUD forwarding, actual submission owner, frost backing, their existing tests and the original example. No widget policy, interaction, frame phase, global owner, dependency upgrade, product adoption or independent executor is introduced. Preserve concurrent text/fault/Markdown work and serialize the sole executor.

### 9.2 One command-owning value and explicit public migration

Introduce a renderer-private, non-Clone EncodedTargetCommands value. It exclusively owns the original wgpu::CommandBuffer, its exact optional frost use, and the origin queue for renderer-created commands. Its fields are private to its owning module. There is no raw-command reference/mutable accessor, Deref, Clone, lease getter, public parts constructor with custody, or independently callable completion/cancellation credential. A module-private Option may support consuming state transitions but cannot become a replaceable public command slot.

At the actual target encoder's finish boundary, move that exact finished command and the exact use acquired for that encoding into this value before any caller can observe the command. Bind once; do not recover custody later using SurfaceId, current preparation, an output index, a generation number, or a caller-supplied raw command. Failed encoding must drop its actual still-owned encoder/command before declaring no-submit cancellation. Absent frost uses the same wrapper with no frost lease, not another rendering path.

MultiTargetRenderOutput keeps its type and public surface_id and surface_output meanings, but its command ownership becomes a PRIVATE EncodedTargetCommands field. This deliberately removes the old mutable public command_buffer field. Ordinary producer code consumes the output through existing WgpuRenderer::submit_and_present. Provide these exact consuming compatibility operations:

- MultiTargetRenderOutput::new(surface_id: SurfaceId, command_buffer: wgpu::CommandBuffer, surface_output: wgpu::SurfaceTexture) -> Self constructs only a no-frost-custody output. It cannot discover or attach a frost use from a surface, raw handle or registry.
- MultiTargetRenderOutput::cancel_unsubmitted(self) consumes the output and disposes of its still-owned original command before releasing its own unsubmitted frost use. It does not present.
- MultiTargetRenderOutput::into_raw_parts(self) -> (SurfaceId, wgpu::CommandBuffer, wgpu::SurfaceTexture) consumes the output and, BEFORE returning the raw command, permanently transitions its frost use to Unconfirmed. This preserves deliberate custom raw submission, replacement and manual presentation capability without claiming completion-qualified pooling.

No public borrowed raw-command access or implicit raw conversion exists. Wrapping exported commands or replacements through new never reauthenticates or releases an earlier use. Normal output Drop is safe because the private command-owning value still owns the original command: it must drop that command before cancelling its unsubmitted use. The outer output need not implement Drop; it must not prevent the intended public surface-field use. Direct-field source callers require explicit migration, not an assertion of unchanged source compatibility. Unaffected no-frost behavior, all public raw capabilities through the consuming export, and every other output responsibility remain intact.

### 9.3 Actual submission and failure ordering

Use the existing submit_and_present_after / submit_frame_command_with_receipt owner. It consumes EncodedTargetCommands, never a raw command plus independently selected frost_use. All normal, startup, SDF/HUD, and readback paths carrying frost must preserve the same indivisible value. Mechanical no-frost callers may wrap their raw command with no frost use; they cannot attach a use afterward. The old test helper taking (SurfaceId, arbitrary CommandBuffer) and resolving encoded_use(surface) is specifically forbidden.

A renderer-created wrapper retains the actual Arc<wgpu::Queue> from its origin owner. Before consuming its raw command for submission, compare that queue ownership with the receiving renderer's queue and run existing SDF validation. Arc::ptr_eq here authenticates the retained queue owner; it is not an address-based CommandBuffer identity guess. A different queue produces the existing typed SdfImageCustodyError::QueueMismatch before submission/presentation. The public unit-returning submit_and_present reports a typed validation refusal through its existing error logging boundary and does not panic or present an invalid output. Internal fallible consumers preserve their error propagation. A public no-custody raw constructor makes no claim of renderer origin and retains the existing raw caller's queue-validity responsibility.

Until all pre-submit validation succeeds, the sealed value still owns the exact unsubmitted command and can cancel by disposing of it. Immediately before handing the command to queue.submit, move its use into SubmissionUncertain, or the existing equivalent non-reclaimable state. Once queue.submit returns, associate Submitted and the following terminal observation with THAT same use, on the authenticated queue, before later fallible receipts or discretionary callbacks. Only the authenticated terminal observation may publish Complete. If submission unwinds, fails without proven nonacceptance, or loses its completion registration, leave the backing Unconfirmed/uncertain and charged, never Cancelled or Free.

The public wgpu 30.0.2 same-queue WebGPU transport is admitted under
[HAL-295A §3.3](SPEC-HAL-295A-Custom-Render-Pass-Authority-Reconciliation.md#33-publication-boundary).
Register the original queue Promise synchronously after the covered submit and
defer its await. Other backends retain the upstream queue callback. Rejection
retains captured custody, invokes no completion callback and propagates the
original error. A fulfilled Promise settles only the exact covered submitted
use. The existing device owner applies observed loss at its established cutoff.

Normal returned submission need not block. Unrelated empty commands, another target, another renderer, later queue work, elapsed frames and callback registration alone cannot complete the original use. Any automatic drop after the raw command has been handed to the queue is not no-submit proof. Preserve the existing independent SDF, presence and HUD obligations; do not relabel them as frost completion or weaken their failure predicates.

### 9.4 Export, pool custody and recovery

Export changes the original use to Unconfirmed while the sealed owner still possesses both command and lease. It then removes all reusable completion authority before returning raw parts. The pool permanently retains that entry's charge and excludes it from free/prepared reuse, even after a replacement output is submitted or cancelled, or the exported raw command is later dropped or submitted elsewhere. Only existing safe device teardown may retire unconfirmed backing. Guessed command identity, caller certification tokens, Debug parsing, pointer hashes and queue-wide waits supply no authority. The dependency change admits only the public original-queue transport in §9.3 and supplies no reclamation authority for exported or submission-uncertain backing.

Dropping/cancelling a genuinely still-sealed unsubmitted command cancels only its own use, after command disposal. Real normal completion reclaims only its own backing on ordinary nonblocking maintenance. Warm completed normal-route workloads must stabilize allocations. Forgetting or leaking an owned command never grants reclamation. The existing 256 MiB per-plan and 768 MiB resident limits include all uncertain/exported entries; exhaustion remains the exact typed ResourceBudget refusal.

`COMPLETE -> FREE` is normal-route pool bookkeeping within the original renderer
and device. It grants eligibility for the existing format, extent, usage and
device suitability checks. It certifies neither device health nor successful
output and carries no pixels into a later frame. Exported, submission-uncertain,
rejected, unregistered and unobserved uses stay unconfirmed, excluded from reuse
and charged under the same budgets. [HAL-040 coordinated frost lifetime](SPEC-HAL-040-GPU-Resource-Lifetime-Management.md#scoped-frosted-glass-transient-backing-hal-385-section8-2026-11-13)

### 9.5 Recovery scope and required proof

Recover the archived candidate only after qualifying its source manifest and the current versions of every affected path. Preserve all newer foreign edits; reapply owned hunks when a baseline has moved. Do not blindly restore the archived checkout, relax the failing test, or rebuild a second implementation. Keep section 8 optics and its fixed error tolerance. The correction owns command sealing, encode-to-output forwarding, submission/cancel/export and pool transitions, nearest tests and the existing native example; restore the feature's original bounded implementation around that repair.

Retain the recorded RED and prove the same causal threat against the new public boundary. Required proof:

1. An external-consumer compile-fail/API test establishes that replacing or borrowing the managed raw command independently of its use is impossible. The failure must be the intended privacy/type boundary, not an unrelated missing import.
2. On actual Metal, hold original sealed frost command A unsubmitted, complete unrelated empty command B through the normal owner, then Compile again. A's backing is still unavailable and charged. Cancelling B likewise cannot release A.
3. Export A into raw parts, then submit/cancel a reconstructed no-custody replacement while retaining the original raw A. The original entry remains Unconfirmed and cannot be reused. Later unrelated callbacks, dropping A, or passing A through the no-custody constructor cannot reattach/release its old lease.
4. Actual original-command submission followed by its real completion, explicit original cancellation, and ordinary sealed-output abandonment settle only their exact uses. Pre-submit wrong-queue refusal cancels only still-owned work; submission-uncertain cleanup never returns backing to Free. Verify stable warmed normal-route allocations and finite quarantine accounting.
5. Headless readback consumes the same sealed command owner as the native renderer. No (SurfaceId, arbitrary command) authentication helper or test-only production bypass remains. All affected normal/example/test consumers compile, including no-frost explicit raw export/manual submission and normal submit/present.
6. Run the focused frosted_glass test owner and package check, affected submission/custody regressions, and the ORIGINAL ordinary App A/B/Timeline-IDLE comparison with sharp foreground. Reuse unchanged independent optical/control receipts only at their qualified inputs; verify changed end-to-end paths after the repair. Do not replay the unrelated timed-out broad renderer suite.

Existing section 8.9 remains the finished visual gate. Preserve its source/GPU/native distinctions and all unclassified winit diagnostics. JC optical and physical-scanout acceptance remain separate. Return every outcome to Primary; no silent stop or duplicate writer.

## 10. Primary bounded technical acceptance (2026-11-13)

Primary reviewed live HEAD 3b2e2a640632bc8a7dbd1e31208c69a649a04cae against adopted HAL385 sections 8-9, HAL040/081B and PM028. At encoder.finish, a private non-Clone EncodedTargetCommands owns the original command, exact FrostUse and origin Arc<Queue>. Normal submit validates queue and SDF custody, marks the original use submission-uncertain before queue.submit, and registers real completion. Sealed cancellation disposes the original command first. Consuming raw export marks its backing Unconfirmed before exposing the command; reconstruction cannot restore reuse. SDF/HUD and multi-target encoding retain the same owner.

Original typed evidence under the retained local evidence was reviewed without replaying unchanged checks. Metal command-replacement regression now holds A unsubmitted while unrelated B completes: allocations 1 to 2, 27288 to 54576 bytes; two raw exports remain charged at 3 allocations and 81864 bytes. Focused frosted_glass passed 9/9, export regression 1/1, public API proof 1 positive and 2 intended compile failures, all-target check exited 0, and affected custody/Z/frame regressions passed. DPR1/2 Gaussian replacement retains the fixed two-encoded-code tolerance. The ordinary native App produced owned A, B and finite Timeline-IDLE captures; this is native-window evidence, not physical scanout.

ACCEPTED for source/API, focused CPU/Metal and ordinary native-window A/B/IDLE boundaries. The unsafe original RED remains failed history. JC optical acceptance, physical input, scanout and attempt correlation remain OPEN. The two winit diagnostics remain unclassified and the broad renderer_z_order timeout is not PASS. No product adoption, unrelated effect or additional implementation task is authorized by this closure.

## 11. Adopted S2: configurable front optics, opacity, edge refraction and emission (2026-11-14)

**Status: ADOPTED / BINDING design under JC's explicit visual-correction mandate.** Section10's bounded technical acceptance is preserved, but the supplied S1 appearance was rejected by JC. Reuse the real same-surface prefix, graph sequence, complete failure and inseparable command custody. No constitutional or source-authority change. HAL386 section11 owns the common checked GlassSurfaceOptics and exact reflection equation; HAL388 section10 owns independent SurfaceEmission. This section adds them to the real glass, not a blurred mockup or implicit Smoked Glass substitution.

### 11.1 Additive checked appearance and exact absence

Keep try_new(sigma,tint,transmission), with_micrograin and push_frosted_glass signatures. Existing requests default to glass_optics=None, refraction_logical=0, coverage_opacity=1 and surface_emission=None. Add try_with_optics(self, optics:Option<GlassSurfaceOptics>, refraction_logical:f32, coverage_opacity:f32)->Result<Self,FrostedGlassError>, plus read-only getters and with_surface_emission as defined by HAL388. Refraction is finite in[-32,32] logical pixels; coverage opacity is[0,1]. Nonzero refraction requires an optical value with positive bevel width. Add explicit InvalidOptics, InvalidRefraction and InvalidOpacity reasons where needed; do not silently repair a coupled request. Own geometry validates coating bevel<=half the shorter side. Empty geometry is still absent.

Coverage opacity controls the entire replacing body/reflective front independently of tint alpha and transmission. An explicitly selected emission is independent of body opacity. No-op elision must account for all effects: sigma0/t1 may still reflect/refract/emit. The old sigma0/t1 identity is elided only with no effective coating/refraction/emission; body opacity0 and absent effective emission is absent. Zero-strength/color effects must not resurrect hidden work. No grain is applied to the sampled background.

### 11.2 Bounded screen-space edge lens

Use d,g,e from the checked HAL386 optical coating's actual SDF, not a second inset rectangle. Define delta_logical=refraction_logical*4*e*(1-e)*g, with zero when no refraction, zero gradient or outside the own silhouette. Its magnitude is bounded by abs(refraction_logical); it is zero at the inner bevel boundary and mathematical outer edge. This is a deliberately bounded 2.5D edge-lens displacement, not a claimed solution of a 3D refractive medium, IOR or environment map. Thin surfaces set displacement0; lens-like profiles set a wider bevel and nonzero displacement. Reflection/light direction and refraction remain independent.

Do not warp own coverage, foreground glyphs, input coordinates or ancestor clips. Only the qualified blurred same-frame prefix sample is displaced. Changing displacement cannot select another surface, texture, earlier frame or hidden capture.

### 11.3 Complete sampling region and memory

Let V be the current outward-integer raster footprint, including only actual emission halo support when selected, plus existing two-physical-pixel AA margin, intersected with the actual target and ordinary scissor. Let D be the admitted renderer conversion and R the unchanged exact Gaussian support. With refraction0 set Q=V. With nonzero refraction set M=ceil(abs(refraction_logical)*D)+1 and Q=expand(V,M) intersect target. Set S=expand(Q,R) intersect target. All coordinates/areas/arithmetic are checked; invalid projection/geometry or excess memory is typed refusal BEFORE allocation/execution, never a shortened kernel or warp.

Snapshot B covers S; horizontal Hx covers S; filtered F now covers Q. The old field visible remains V for final replacement, and the new filtered_domain stores Q. Vertical coordinates use Q's origin and extent relative to S; replacement coordinates stay global. No needed horizontal/vertical/displaced tap may be lost at an artificial ROI edge. The graph retains the same finite copy/horizontal/vertical/replacement nodes and dependency/alias proof; there is no extra pass.

For nonzero refraction, sample F manually bilinearly in linear-premultiplied RGBA. At physical fragment center p, q=clamp(p+D*delta_logical,(0.5,0.5),(W-0.5,H-0.5)); convert x=q-0.5-Q.origin, use floor(x), fractional weights and four bounded textureLoad taps. At the actual target boundary only, repeated edge texels implement this explicitly authored edge-extension law. Q's padded region guarantees that an interior sample never needs artificial ROI clamping. No filtering sampler feature is required. With refraction0 use the exact old integer textureLoad path and Q=V, preserving prior sample math and output.

The exact per-occurrence charge becomes12*area(S)+8*area(Q)+1344 bytes; retain4*W*H and one1344-byte terminal uniform per participating surface. Existing256MiB complete-plan and768MiB resident ceilings still apply, including quarantined entries. Pool matching must use actual snapshot/filtered dimensions and revised binding sizes. Reuse only completed/cancelled backing under section9; unchanged optical content never authenticates another command. No change to the sealed command, queue validation, raw-export quarantine or budget-exhaustion semantics.

### 11.4 Full four-channel composition

Let Bp be original undisplaced prefix from snapshot S. Let Fp be the current filtered Q sample at the qualified displaced coordinate (integer old path when displacement0). Apply existing optional micrograin to authored tint only, then P=(tint.rgb*tint.a,tint.a), G0=t*Fp+(1-t)*P. Apply HAL386's coating function to G0 to obtain G; no dark-base relative cap suppresses the new reflection. Let c=own_AA, o=coverage_opacity, a=original_ancestor_coverage. Define U0=(1-o*c)*Bp+o*c*G. Obtain premultiplied E from HAL388's connected surface emission and U=E+(1-E.a)*U0. Final replacement O=(1-a)*Bp+a*U, with blending disabled and the existing rectangular scissor. All operations are bounded linear-premultiplied; body and emission each receive the inherited mask once, not twice. When E=0 and either c=0 or o=0, O=Bp. A nonzero independently authored E still contributes according to the stated equation even when body opacity is zero; no body-opacity shortcut may erase it.

For the exact old default tuple (no coating/emission, refraction0, coverage_opacity1), execute the existing section8.6 expression/order unchanged; no new arithmetic drift is permitted in old evidence. New values must preserve strict lower-prefix/marker/foreground order, current background invalidation, transparent source and separate SurfaceId boundaries. F includes previous valid replacements, never this marker or its foreground text.

### 11.5 Exact record and closure

FrostedGlassParams becomes1344 bytes with old bytes0..1039 unchanged in meaning/offset (the selected physical domains V/S now follow this section). Append Q:u32x4 at1040..1055, surface_controls:vec4<f32>=(coverage_opacity,refraction_logical,0,0) at1056..1071, extensions:u32x4=(optics_present,emission_present,0,0) at1072..1087, GlassSurfaceOpticsParams192 bytes at1088..1279, SurfaceEmissionParams64 bytes at1280..1343. Presence bits describe checked appearance values, not hidden implementation modes. All four shader declarations/binding checks, logical uniform descriptors, actual storage/budget accounting and CPU ABI tests must migrate together. Group0/1 bindings, entry points, texture types, Pipeline14/SceneKind24 and command custody remain.

Complete the original requested material through HAL386's native live-adjustable lab: compare unchanged S1 and configurable S2 on identical large-form and ordinary-UI backdrops, plus clear/frost/lens controls and sharp foreground. Required numerical proof includes refraction0 identity, both displacement signs, maximum bounded displacement, tiny/target-edge ROIs, actual1x/2x and sigma24/DPR2 radius144, new filtered-domain padding, transparent premultiplied samples, inherited original mask, sequential overlapping glass, current background under retained glass, emission coverage and safe allocation reuse/quarantine. No full old suite replay without changed inputs. The original bounded technical success does not certify the new appearance; actual original-window pixels must be returned for independent Primary and JC assessment.
## 2026-11-18 coordinated scoped Frosted coating and readiness admission: HAL-394/395 [S1 Binding]

The first FrostedGlassAppearance may carry the existing GlassSurfaceOptics coating with HAL-394's separately checked optional thin-film value, extending its versioned per-material shader record from 1344 to 1360 bytes without changing the old prefix, blur, real current lower-Z backdrop sampling, tint/alpha or native behavior when absent. HAL-395 separately admits one explicit SurfaceBloom carried by the same selected coating with positive Frosted body opacity; effective Bloom with coverage_opacity zero returns typed UnsupportedBloomOpacity rather than silently disappearing. No new Frosted material family, source image, hidden fallback, or change to the existing Frosted replacement equation is allowed.

**Scoped replacement of section 8.3's browser Pending limitation:** in the HAL-395 first qualified rendering profile only, asynchronous browser HAL-040 renderer-owned resource-scope qualification MAY cover Bloom-only and Frosted+Bloom as well as existing Frosted alone, through the SAME RendererPreparationIdentity and Result<RendererCompileOutcome<T>,RendererCompileError> containing Ready, NoTargets, Pending and Err. One immutable preparation generation owns all required scopes; none of its graph may Encode/Present while incomplete. Preserve last valid front as historical display, never claim a current successful render. One completed wake revalidates current source/target/clip/device revisions; stale/failed/superseded generations cannot publish. No extra timer/scheduler, polling, second GPU resource owner, or Partial-Ready state. The HAL-395 typed RendererCompileError::Bloom and DrawPlanBuildError::Bloom additions are narrowly admitted alongside untouched existing Surface/FrostedGlass and HAL-385 section 8.3 causes; true OOM remains Surface(OutOfMemory). Non-Bloom Frosted paths retain identical old outcomes. Browser and native implementation/evidence are OPEN; this adopted contract does not assert they now run.

