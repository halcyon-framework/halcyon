# SPEC-HAL-387: Surface Micrograin

**Status:** CANDIDATE / INACTIVE / NON-BINDING. No implementation authority.
**Date:** 2026-11-13.
**Owner:** Halcyon renderer/color transfer and existing appearance values.
**Confirmed JC direction:** Grain is independently meaningful and must not be inseparably bundled with Frosted Glass, Smoked Glass or glow.
**Governing owners:** HAL-002/002A, HAL-012, HAL-024, HAL-085A, HAL-354, HAL-359, HAL-085A section 6.8 and PM-026.
**First user result:** A stationary, fine-grained real material texture on glass that is neither flickering nor the previously rejected repeating dark-gradient dither.

## 1. Purpose and optical identity

Surface Micrograin describes small-scale visual material irregularity, such as matte etching or fine glass scatter. It is not a noise-based concealment of a broken gradient, post-process film grain across the entire screen, a third kind of glass or a new anti-banding solution. It is an explicit optical decoration supplied only to a component that authors it.

It is optional on independently adopted Frosted Glass (HAL-385) and Smoked Glass (HAL-386); it may be applied to another verified surface material with its own admitted integration. Those material definitions do not require grain. Text and pictograms must remain legible and free of inherited grain.

## 2. Appearance and sampling

**INV-387-001 EXPLICIT TARGETED INPUT:** A validated value carries immutable material-local seed, physical grain scale (candidate 0.75..=3.0 target pixels), signed pattern amplitude and local anchoring. The first admissible amplitude is 0..=2.0/255.0 *of SDR sRGB-encoded luminance*, never linear RGB or a target-independent '8-bit step'. The first target profile explicitly requires a known SDR sRGB output transfer (Rec.709 linear luminance weights and IEC sRGB encode/decode); HDR, PQ, HLG, wide-gamut or unknown output transfers are unsupported until separately qualified. No assumption that every macOS/native target is sRGB is allowed. These candidate bounds are not adopted product defaults.

**INV-387-002 STABLE MATERIAL COORDINATES:** Grain is attached to current material-local coordinates and its validated seed. It does not redraw randomly as frames advance, depend on wall time or jump because unrelated siblings repaint. A moving panel carries its grain with it; a fixed panel remains stable. DPR conversion and fractional positioning must not make the pattern swim or flicker.

**INV-387-003 SPATIAL CHARACTER:** The source pattern has bounded mean, finite variance, no persistent horizontal/vertical bands, no visually dominant tiling harmonic and no accidental checkerboard at 1x/2x. A deterministic hash is not itself a spatial-quality proof. A candidate blue-noise pattern, band-limited analytic noise or immutable shared tile may be selected by the renderer owner only after real output spectrum/aliasing comparison, not by a product shader script.

**INV-387-004 NO SEMANTIC PARTICLES:** No particles, moving dots, procedural scratches, glass damage, animated scanlines or frequency response derived from user input are implied. Grain is small-scale surface texture, not content or a status indicator.

## 3. Color and compositing

**INV-387-005 EXACT SDR LIGHTNESS RESPONSE:** Work on the material's straight-linear face RGB C with its existing alpha a, not on already premultiplied interpolated framebuffer pixels. Define linear Y=dot(C,(0.2126,0.7152,0.0722)), s=srgb_encode(Y), and signed deterministic spatial sample n in [-1,1] with zero mean. Let d=n*author_amplitude, s'=clamp(s+d,0,1), and Y'=srgb_decode(s'). If a=0 or Y=0, do not introduce new colored energy (output face remains black where Y=0). Otherwise let N=C/max(C.r,C.g,C.b), Q=N*(Y'/dot(N,Rec709)), then use a single hue-preserving gamut normalization Q=Q/max(1,max(Q.r,Q.g,Q.b)). Re-premultiply Q by the original a exactly once in the ordinary renderer output path. No channelwise clamp, unguarded Y'/Y, alpha change, second sRGB conversion or separate post-blend screen perturbation is allowed. The output-profile-aware encoded luminance excursion is measured after gamut normalization and MUST remain within 2/255 for this SDR profile.

**INV-387-006 MATERIAL-LOCAL ORDER:** Grain is evaluated in the own material face before its final premultiplied/AA/ancestor clip projection, never as postprocessing on an already composited backdrop. On Frosted Glass it modulates the separate authored tint/material face only; it must not alter the actual Gaussian source sample F or add frequency content to a supposedly blurred background. On Smoked Glass it modifies the admitted direct material face. It does not touch text/icons or act on the full screen.

**INV-387-007 ZERO-EQUIVALENCE:** Strength zero produces the exact ordinary baseline path without material noise sampling or extra resource work. An absent grain selection has no effect on existing quiet gradient or solid surfaces.

## 4. Lifetime, resource and performance

**INV-387-008 RETAINED:** Equal style, seed, geometry, target scale and material generation yield stable output without continuing frame demand. Real changes invalidate only the affected fragment. No new source Image per widget, independent worker, mutable global noise table or hidden phase is admitted.

**INV-387-009 EXACT ADMISSION AND COST:** Source grain inputs and the actual output transfer/format are checked by the existing appearance/renderer owners. Unknown transfer or HDR/wide-gamut without a separately adopted profile returns typed unsupported, not a silently incorrect near-black dither. Static material grain requires no extra full-screen pass or frame clock; a shared immutable lookup pattern, if selected, is renderer-owned with bounded memory. The existing PM-026 correction for gradient anti-banding is preserved unchanged.

## 5. Forbidden recurrence

**FORBID-387-001:** Do not reintroduce PM-026's near-black display-transfer amplification as decorative grain. Anti-banding dither and visible grain are independently authored, independently bounded mechanisms.
**FORBID-387-002:** Do not randomize by frame, render arbitrary screen-wide noise, derive stable seeds from hidden globals, affect text/glyph/color semantics, change alpha or clipping, or compensate for missing blur/reflection.
**FORBID-387-003:** Do not substitute unverified periodic coordinate hashing for spatial-quality proof or silently clamp excessive requested grain.

## 6. Future conformance and adoption

Before implementation the renderer owner must qualify the actual spatial spectrum and finite noise sample n, with fixed seed and no frame correlation; prove repeat-frame bitwise stability; local anchoring through subpixel movement, DPR, scroll and resize; exact SDR transfer equations and hue-preserving gamut normalization for RGB black, near-black, near-white, saturated colors and a=0/partial/full; the measured encoded luminance change <=2/255 on the supported transfer; explicit HDR/wide-gamut/unknown-target refusal; no modification of anti-banding gradients and no recurrence of PM-026. Real 1x/2x native captures must show no periodic bands or distracting texture. JC separately accepts actual material texture. No source implementation is established by this candidate.

No source behavior or runtime capability changes follow from this inactive candidate.
