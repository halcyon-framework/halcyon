# SPEC-HAL-385: True Frosted Backdrop Glass

**Status:** CANDIDATE / INACTIVE / NON-BINDING. No implementation authority.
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

**INV-385-006 LOCAL SCOPE:** No requested glass samples from another compositor surface without independent lawful source admission. A visually overlapping OS window is not automatically an image source. No inactive HAL-363/364 mechanism or retired composition graph is activated by this candidate.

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
