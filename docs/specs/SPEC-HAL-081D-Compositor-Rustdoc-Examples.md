# SPEC-HAL-081D — Compositor Rustdoc examples

Five examples in [contract.rs](../../src/compositor/contract.rs) relied on
missing inputs, incomplete functions or obsolete marker syntax. Rustdoc
skipped all five, so readers could not check them against the public API.

**Adopted 2026-12-29.** This amendment grants one documentation change
under the [compositor closure](../../src/compositor/mod.rs).
[HAL-081A](SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md)
and [HAL-081B](SPEC-HAL-081B-Multi-Surface-Compositor.md) remain closed
for implementation and contract changes.

## Scope

**INV-081D-1.** Only the contents and language tags of the five existing
Rustdoc code blocks below may change. Preserve every other byte of the
module, including its declarations, enforcement, tests and surrounding
documentation. This permission ends with this correction.

## Examples and verification

Use public imports and local inputs under
[HAL-309 §17](SPEC-HAL-309-Documentation-System.md). Verify each example
as a separate executable doctest.

- The module example obtains a typed base snapshot from a compositor.
- `SceneKey` rejects zero through checked construction and demonstrates
  the base key on a surface descriptor.
- `AssertBaseContract` constrains a generic operation to the base contract.
- `AssertMultiSurfaceContract` constrains an operation on a multi-surface
  snapshot.
- `Contracted` carries a concrete contract through a generic type.

Compare the source outside the five blocks byte for byte. Check the four
public item pages and the module example in the Rustdoc source view.
These checks cover the examples only. Rendering and window behavior
retain their existing owners and verification requirements.
