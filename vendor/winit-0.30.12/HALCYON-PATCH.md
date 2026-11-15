# Same-key browser modifier ordering

Base: the published `winit` 0.30.12 crate, SHA-256
`c66d4b9ed69c4009f6321f762d6e61ad8a2389cd431b97cb1e146812e9e6c732`.
The original package and LICENSE are retained.

Only `src/platform_impl/web/event_loop/window_target.rs` is changed. In the
existing canvas keyboard-press and keyboard-release callbacks, the optional
`ModifiersChanged` derived from that callback's `active_modifiers` is delivered
before its original `KeyboardInput`. Each callback still emits exactly one key
and zero or one modifier event. All original key fields and modifier-change
conditions are preserved.

This lets the ordinary application consume the same physical key's modifier
snapshot even when a browser did not previously deliver the modifier key's own
edge. It adds no listener, event, replay, queue, public API, or native-path change.
Every other published upstream file is unchanged. The package remains 0.30.12.
