# SPEC-HAL-386: Smoked Glass Surface Material

**Status:** CANDIDATE / INACTIVE / NON-BINDING. No implementation authority.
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
