# macOS first-frame backport

This is the published wgpu-hal 30.0.2 crate with the two Metal source changes
from [upstream PR 10302](https://github.com/gfx-rs/wgpu/pull/10302), merged as
[`05ae83af5ed55e826b91ea339f4210d586dfa337`](https://github.com/gfx-rs/wgpu/commit/05ae83af5ed55e826b91ea339f4210d586dfa337).
The constructor and acquisition import use the release's
`core::sync::atomic` API. Each macOS surface starts with
`has_been_visible = false` and keeps the first actual Visible observation
across configure and unconfigure. Later occluded acquisitions still refuse.

The published backend can reject Halcyon's first hidden drawable before the
App can prepare and reveal its first frame. Keep this temporary backport until
a compatible published family includes the fix and passes native first-window
verification.

Halcyon's root Cargo patch applies in this workspace. External applications
must select the same patched source in their own root Cargo manifests to
receive the repair.
