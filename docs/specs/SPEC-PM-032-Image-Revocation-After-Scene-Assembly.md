# SPEC-PM-032 - Image revocation after scene assembly

**Status:** Recorded postmortem under [HAL-263B §7](SPEC-HAL-263B-Image-Registration-Lifetime-Correction.md#7-app-frame-image-publication-cutoff-2026-12-09).

An ordinary debug App painted an admitted image while its current binding
was still available. With a same-number RGBA8 upload in the pending queue,
the App's next drain replaced that image after scene assembly and before
Compile. The correct exact-generation check then stopped the frame with
`INV-IMG-005`. CPU availability at Paint described the live resource at
that instant. It did not pin the resource across a later replacement.

Settle the App-owned shared registration mutations at the common
pre-Paint cutoff from HAL-263B §7. Consumption of current admission and
post-cutoff resource changes are not interchangeable. Never solve a
self-invalidated scene by admitting a newer generation under the old number,
relaxing Compile validation, or making a display widget own resource
lifetime. Preserve the observed ordinary App failure and test the same path.
Specialized resource custody remains under its existing owning contracts.
