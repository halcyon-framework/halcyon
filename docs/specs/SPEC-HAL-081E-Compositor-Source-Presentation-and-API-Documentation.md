# SPEC-HAL-081E — Compositor Source Presentation and API Documentation

**Status:** Adopted / Binding, 2026-12-31

**Owner:** Halcyon Primary

**Authority:** JC's standing source-quality work; technical documentation and presentation only

**Amends:** The documentation/presentation restriction of the compositor closure

**Preserves:** [HAL-081A](SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md), [HAL-081B](SPEC-HAL-081B-Multi-Surface-Compositor.md), [HAL-081C](SPEC-HAL-081C-Overlay-Surface-Integration.md), and [HAL-081D](SPEC-HAL-081D-Compositor-Rustdoc-Examples.md)

## 1. Narrow Admission

**INV-081E-SCOPE.** Source-quality work may correct explanatory prose, document existing public items, and improve whitespace or ordinary phase comments in exactly these files:

- [contract.rs](../../src/compositor/contract.rs)
- [mod.rs](../../src/compositor/mod.rs)
- [stack.rs](../../src/compositor/stack.rs)
- [surface.rs](../../src/compositor/surface.rs)
- [surface_role.rs](../../src/compositor/surface_role.rs)

This is the explicit amendment required by the closed compositor module for those edits. It grants no implementation or contract reopening. Each operation still requires an authorized objective, an owned diff, independent Primary acceptance and a local commit under the Work Doctrine.

## 2. Preserved Contracts

**INV-081E-CODE.** Preserve every ordered executable Rust token, declaration, signature, field shape, visibility, constant, attribute, error string and test. A documented, optional trailing comma may be added solely to format an existing member as a multiline declaration. Record that exact exception; it authorizes no other token change.

**INV-081E-OWNERS.** Preserve all existing authority boundaries and declared implementation statuses. Documentation cannot add navigation, focus, overlay, input, layout, rendering, lifecycle or surface-selection authority, change a consumer, or introduce a feature gate. HAL-081A/B remain closed for implementation and contract changes. HAL-081C's upstream-routing status is unchanged.

**INV-081E-PROSE.** Describe actual admitted behavior against its governing contracts. A marker selects a generic contract; prose must not promise checks or capabilities the marker does not itself implement. A documentation correction is not permission to normalize a discovered implementation/SPEC contradiction. Record such a contradiction separately without changing behavior or normative semantics.

**INV-081E-EXAMPLES.** Preserve the five executable Rustdoc examples qualified by HAL-081D byte for byte, including their language tags. Its completed one-time correction is neither reopened nor extended here. Adding or changing executable examples requires a separate admission.

## 3. Verification and Presentation

**INV-081E-PROOF.** Establish exact code-token preservation, any permitted comma exception, unchanged tests and bytes outside the owned scope. Use exact-file formatting and scoped whitespace checks. For changed public prose, obtain one qualified package documentation build and independently compare the actual normal Rustdoc bodies, code spans and links with their source. Reuse unchanged qualified evidence; no blanket suite, native app, rendering or window qualification is implied.

**INV-081E-FORMAT.** Apply the current ENGINEERING presentation rules with judgment: documented members form distinct visual units, while bare cohesive fields and tiny local bodies stay compact. Separate real phases and consecutive multiline guards with accurate local or group comments. Preserve safety justifications and meaningful existing documentation; do not generate private boilerplate or reformat unrelated code.

## 4. Corrective Baseline Record

Source-only changes already entered these signed local commits:

- `e7ac4df2ec0fc62fbc345d0cc309bf7d90174ef7`: surface values and role metadata.
- `7227dd296108f099f076d5b7c6c6dbc70a6dafb7`: navigation-frame projection documentation.
- `49aec7f0ead01d18cbd2006e20bb31bf398abd0d`: surface-batch documentation and presentation.
- `43a30bd3b7f32fda81bbf449a79c0ff9c7090a89`: snapshot contract descriptions.

Primary completed their owned-diff, code-preservation, documentation, rendered-body and signed-commit checks. The existing closure nevertheless required an explicit documentation amendment, and none had been supplied for those operations. This is a recorded execution omission.

This amendment reviews and admits that existing documentation/presentation baseline within the narrow scope above. It does not assert that the missing permission existed earlier, rewrite history, reopen runtime contracts or replay unchanged qualification. The existing code-preservation evidence includes the single optional field comma in the surface-batch error variant.

## 5. Continuing Boundary

Any edit beyond this admission still requires its own applicable SPEC amendment. The closure declaration remains in force. Source-quality work must stop at a discovered semantic change rather than smuggling it through documentation or formatting.
