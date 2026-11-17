# SPEC-HAL-392 — Browser Development Live Reload

**Status:** Draft design record / non-binding SPEC; V1 execution directly authorized by JC on 2026-11-17. **Owner:** Halcyon development tooling.
**Authority:** HAL-002/002A; existing web application, build, resource and renderer owners remain unchanged.

## 1. Objective

Keep one local development server and one open browser tab alive while Halcyon or a Rust/WASM consumer changes. Rebuild automatically and reload the browser **only after a complete successful generation**. The currently displayed build remains usable during compilation or failure.

First implementation target: the ordinary `wasm32-unknown-unknown` WebGPU application path already exercised by `examples/web_local_probe` and external application landing. This is a development convenience, not a product runtime feature.

## 2. V1 contract

1. A developer explicitly starts one local live-reload session with a declared project, example/package, watch roots, build inputs, output directory and loopback address. A second session does not silently take over an occupied address. The developer, not a verification agent, owns its lifetime and explicit stop.
2. An event-driven file watcher observes relevant Rust sources, manifests, templates and assets, including a declared local Halcyon path dependency. Exclude build output, generated artifacts and unrelated projects. Coalesce bursts and allow **one active build at a time**; if inputs change while building, schedule the next complete build instead of racing or publishing superseded output.
3. Reuse the existing normal offline/locked Cargo WASM build and the matching installed `wasm-bindgen` stage. No download, implicit dependency update or alternate compiler path. Capture diagnostics for the current attempt.
4. Build and bind into a private generation directory. Publish a generation only after **all required HTML, JS, WASM and declared static assets** are present and complete. Immutable generation-qualified URLs prevent a browser from mixing old JS with new WASM if publication occurs between individual HTTP requests. The active-generation pointer changes atomically.
5. A development-only same-origin `EventSource` channel announces a newly published generation. The thin browser bootstrap then performs an ordinary page reload. On initial connection or reconnect it checks the current generation and reloads only when it differs. The browser UI remains the normal Halcyon canvas; the dev bootstrap does not create product controls or own application state.
6. A failed build publishes nothing, emits no reload event, preserves the last successful generation and reports a concise error through the local development session. The next valid change can recover without restarting Safari.
7. The server binds only to loopback and serves only explicit immutable output generations and the dev notification/status endpoints. Development URLs and scripts never enter production artifacts. No external telemetry, credentials, CMS, agent, public listener or deployment.
8. Stopping the development session terminates only its owned watcher/build/host. Browser tabs and unrelated processes remain under their own owners; no automatic Safari termination after a test. A bounded cleanup policy may retire unreferenced historical generations without touching the currently served generation.

## 3. Ownership and invariants

- This is a **development tool** around the existing build and WebGPU runtime, not a second renderer, a new Halcyon widget, a replacement resource manager or a new event-routing authority.
- A source change alone is not a successful generation. Build success alone is not evidence that the new page presented real GPU pixels. Never claim visual acceptance without an actual browser observation.
- The page reload creates a **new application instance**: volatile state such as the external application Email draft resets by default. V1 adds no persistence or hidden state handoff. Existing product semantics remain unchanged.
- Existing HAL-012 runtime appearance replacement remains a separate capability; this spec does not reinterpret it as a file-watcher or CSS-like authoring system.
- The watcher never changes the source, manifests, lockfile or application configuration as a side effect of rebuilding.
- The dev server must not seize or kill a foreign listener. Source/asset writes and build outputs must not cause a rebuild loop.

## 4. Minimum acceptance

- Start the session once, open Safari once, edit a visible Rust caption and observe **one** successful rebuild followed by automatic reload showing the changed Halcyon-rendered caption.
- Edit a watched local Halcyon dependency and observe the same mechanism without manual reconfiguration.
- Introduce a syntax error: Safari stays on the last working generation and reports no successful reload. Repair it: one subsequent build/reload succeeds.
- Verify a reload never serves mismatched HTML/JS/WASM generations, and manual session stop leaves Safari and foreign processes untouched.
- Run only these focused end-to-end scenarios and the affected tool check. No broad renderer or product suite is required by this tooling change.

## 5. Deferred: hot swap

True in-place WASM/module replacement without page reload is **not** V1. It may be practical later, but requires an explicit protocol for compatible application-state snapshot/restore, widget identity, input/focus/capture ownership, GPU resource lifetime and failed-transition rollback. No such protocol is selected or authorized here. Treat it as a separate future proposal, not as a hidden extension to live reload.

**Scoped execution authority:** JC directly requested implementation of V1 under sections 2–4 after the existing owner's safe boundary. The Draft label adds no approval cycle. This does not authorize the deferred hot-swap protocol or change existing application/renderer authority.

## 6. Implemented V1

`scripts/web_dev.py` uses native kqueue notifications, the installed Grip build supervisor and matching wasm-bindgen. The original probe and a sibling external application configuration use the same command and generation protocol; see `examples/web_local_probe/README.md` for runnable local commands. The Rust library version/API is unchanged by this development tool.

The section 4 scenarios were observed in one Safari window on 2026-11-17: Rust caption save and local HAL source change each triggered one successful automatic reload; an actual syntax error retained the working generation and state; repair recovered; old/new generation-qualified HTML/JS/WASM remained coherent. Manual Ctrl+C during an active build stopped the owned compiler/watcher/host while the existing browser page remained usable. Evidence is retained in `the retained local evidence`. No external application source or browser was changed for this qualification; its supplied configuration is source-qualified, not a claim of a second consumer browser run.
