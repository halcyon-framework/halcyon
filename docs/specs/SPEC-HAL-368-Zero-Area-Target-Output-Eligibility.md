# SPEC-HAL-368: Withdrawn Zero-Area Reopening Proposal

**Status:** Withdrawn / non-binding — 2026-10-16.
**Author:** JC (direct assignment); Daedalus owns the superseding disposition.

The subsequent governing-owner decision expressly supersedes the earlier
reopening instruction. HAL-081B INV-P2-007 requires the base surface
(`scene_key = 1`) to remain present and Visible. It does not require
successful GPU output when that target's actual physical extent is zero.
No reopening SPEC is needed solely for this case.

Keep the base registered and Visible. App retains actual current zero physical
extent as inactive; the existing target eligibility/Compile boundary omits the
unusable target before positive-size assertions, resource acquisition and
submission. Other valid child targets remain independently eligible. Stale
configured extents and fabricated positive dimensions cannot replace current
physical extent.

The original Proposed draft is retained in signed documentation commit
`06f444e28915c932650c3f945f202d0aac3f8175` as history. It was never accepted.
This withdrawal creates no new contract, amends no HAL-081B clause and requires
no replacement proposal. HAL-024 records the current owner disposition and
verified canonical transport seam; independent implementation review remains
with Daedalus.
