# Hosted TODO

This current-source example mounts the [canonical TODO](../todo/README.md) inside
one parent Screen. The parent owns a visible Workspace header and a flexible
content frame; TODO owns the contents of that frame. There is one App, retained
tree, input route, modal stack and renderer. Importing the module has no startup
side effect. Native and Web call the same `hosted_todo::run()`.

From the repository root:

```sh
cargo run --locked -p halcyon-rs --example hosted_todo
cargo test --locked -p halcyon-rs --example hosted_todo
```

The native window starts in TODO's ordinary Light theme at 1080 × 720 logical
pixels. Resize to 720 pixels wide to exercise the existing wrapping toolbar
and scrollable inspector. The header occupies 44 logical pixels; the actual
layout owner allocates the remaining frame to the child, without manual geometry.
An ordinary `ScreenHost` widget passes that tight allocation to TODO's root;
it creates no additional App, registration or navigation stack.

## Browser entry

Use the [existing Web prerequisites](../web_todo/README.md), including CMake,
the Rust WebAssembly target, Python 3, a desktop WebGPU browser and the matching
wasm-bindgen CLI. With those tools already available, run from the repository root:

```sh
CMAKE=cmake cargo build --locked -p halcyon-rs --target wasm32-unknown-unknown --example web_hosted_todo
mkdir -p target/web-hosted-todo
./target/halcyon-tools/wasm-bindgen-0.2.127/bin/wasm-bindgen --target web --out-dir target/web-hosted-todo --out-name web_hosted_todo target/wasm32-unknown-unknown/debug/examples/web_hosted_todo.wasm
cp examples/web_hosted_todo/index.html target/web-hosted-todo/index.html
python3 -u -m http.server 0 --bind 127.0.0.1 --directory target/web-hosted-todo
```

Open the loopback address and actual port printed by the server. Stop only the
server you started. The page reports startup errors in its panel and console.
The [Web entry](../web_hosted_todo.rs) imports this same host and its canonical
TODO module; it contains no separate model or UI.

## Explicit one-child integration

The complete parent is [hosted_todo.rs](../hosted_todo.rs). Its unit-returning
`mount` installs one enclosing root, header and allocated frame, then reborrows
the existing App/tree into a `ScreenFrameContext` for `TodoScreen::mount`.
The parent uses ordinary construction recipes and resolves its captured content
frame only for that immediate child mount. TODO implements `mount` directly and
constructs its own root inside the frame, without a legacy build placeholder.
Only the parent is registered with AppRoot.

| Forwarded hooks | Purpose |
| --- | --- |
| `on_enter`, `on_leave` | Deliver the child's activation/retirement lifecycle once. |
| `handle_input` | Preserve the actual consuming result and ordinary modal/domain eligibility. |
| `flush_pending_actions` | Settle typed field values and commands at the existing post-route boundary. |
| `update` | Project retained values once, without changing structure. |
| `mark_rebuild`, `take_rebuild_flag` | Honor child requests through the registered parent. |
| `action_definitions` | Enroll the child's definitions on the registered provider. |
| `default_action_request` | Resolve its actual ID-only defaults. |
| `evaluate_action` | Publish its current subject-qualified availability and marks. |
| `execute_action` | Hand off admitted requests to the actual TODO owner. |
| `evaluate_action_confirmation` | Revalidate the captured subject at continuation. |
| `complete_action` | Complete the qualified Delete operation after confirmation. |

Mounting widgets alone does not publish child operations: AppRoot indexes the
registered parent's definitions. These six action delegates preserve the
existing owner, arguments and outcomes; the host adds no registry or command
policy. New task and Delete use the ordinary App modal stack.

Ordinary editing retains the parent and child roots. A deliberate child rebuild
rebuilds the whole enclosing Screen, including its static header; leaving and
returning remounts fresh concrete handles. This example does not promise an
independent child-only rebuild or persistence of the header across remount.

This is a concrete one-child integration, not transparent hosting of arbitrary
Screens. It does not forward startup readiness, app events, signals, child-window
painting or modal-as-child policy, and does not provide multiple action namespaces
or independent nested navigation. Plain composition is sufficient for subviews
that do not need an independent Screen lifecycle; no required app architecture
follows from this example. Retained multi-window attachment remains separate.

## Qualification boundary

The focused [consumer tests](tests.rs) use public AppRoot and the ordinary UI
worker, registering `HostedTodo` itself and observing its published scenes
without an observer Screen. They check parent/frame placement and mount retirement, then
route editing, Apply/Cancel, New task and Delete confirmation through the
registered parent. Native and headed desktop WebGPU qualification uses the
same host source and ordinary controls. Injected NSEvent/CDP observations are
not physical HID, scanout, an OS IME session or subjective visual acceptance.

On 2026-12-04, the ordinary macOS entry and headed desktop WebGPU host were
exercised with Name Apply/Cancel, one task creation, cancellation of another
modal draft, Delete cancellation and confirmation, and reachable inspector
actions at 720 pixels wide. Owner tests separately check concrete root identity
through quiet retained updates, deliberate rebuild and leave/return. These observations
do not establish other platforms or more general Screen composition.

The Screen/composition APIs used here are unreleased current-source APIs,
absent from published `0.274.0-beta`. This is a runnable bounded recipe, not a
released Starter Kit or completion claim for arbitrary Screen composition or SRW.
