# Local Halcyon browser probe

This uses the ordinary Halcyon retained tree, text, input and WebGPU renderer.
The HTML file hosts the canvas and reports startup errors. It contains no DOM
buttons, text inputs, application state or remote resources.

The supported probe target is non-atomic `wasm32-unknown-unknown`. Browser
clipboard operations and native agent/network services are unavailable. Native
builds retain their original services and clipboard implementation.

From the Halcyon repository root, use the matching wasm-bindgen CLI
0.2.116 and make CMake available on PATH. The historical build was locked
and offline. Its local test server bound only to 127.0.0.1 and disabled caching.
The following commands build, export and serve the same canvas locally.

```sh
CMAKE=cmake CARGO_INCREMENTAL=0 cargo build --offline --locked --target wasm32-unknown-unknown --target-dir target --example web_local_probe
mkdir -p target/web-local-probe
wasm-bindgen --target web --out-dir target/web-local-probe --out-name halcyon_probe target/wasm32-unknown-unknown/debug/examples/web_local_probe.wasm
cp examples/web_local_probe/index.html target/web-local-probe/index.html
python3 -m http.server 8787 --bind 127.0.0.1 --directory target/web-local-probe
```

Open `http://127.0.0.1:8787/` in Safari. The intended test is the real Halcyon
Button changing `Clicks: 0` to `Clicks: 1`, typing in the real TextField, and
resizing the browser. A compiled module, HTTP response, prepared-text receipt
or `present` call alone does not establish browser pixels or input success.
The private evidence report records the actual achieved boundary.

Stop only the owned static host with Ctrl-C in its terminal. No public host,
domain, TLS configuration, external application backend, CMS or product integration is used.

## Development live reload (HAL392)

From the source root, set HALCYON_PROBE_WORKSPACE_ID to its registered Grip WorkspaceId
and put the matching wasm-bindgen CLI on PATH. Start one explicit session.

```sh
CMAKE=cmake python3 scripts/web_dev.py examples/web_local_probe/live_reload.json \
  --workspace "${HALCYON_PROBE_WORKSPACE_ID:?Set the registered Grip WorkspaceId}" \
  --wasm-bindgen "$(command -v wasm-bindgen)"
```

In that same foreground terminal, type `build` and press Enter. After the first
`published …`, open **http://127.0.0.1:8790/** once in Safari. Save changes to the
probe or local Halcyon source, then type `build` again when you want them compiled.
Startup and saves leave compilation idle. Grip runs offline/locked Cargo and the
installed matching wasm-bindgen. One attempt runs at a time, with at most one
waiting explicit build request. A change during a build invalidates that attempt.
After an invalidation or compile error, the previous page remains usable. A retry
requires an explicit build request. Successful builds publish complete immutable
HTML/JS/WASM/assets and EventSource reloads the canvas page. A reload starts a new
App, so volatile input and click state reset.
Ctrl+C stops the session and leaves Safari open.

`live_reload.json` declares the project, package/example, HTML, output, source
watch roots and static assets. Paths are relative to the declared project;
`project` itself is relative to the JSON file. A consumer such as the consuming application uses
the same command with its own declaration and registered Grip WorkspaceId.
Set `halcyon` to its actual local path dependency. Halcyon's source, manifests,
build script and assets are watched automatically, alongside the consumer's
`watch` list, HTML and declared static assets. Static entries use
`{"source":"path/to/asset","destination":"assets/name"}`. Keep asset references
relative: the generated page's base URL binds every request to one generation.
Restart the session to change its declaration, executable paths or address.

This V1 needs a foreground terminal, macOS/BSD kqueue, Python 3.9+, a compatible Cargo.lock,
installed WASM tools and registered local Grip workspace. It never fetches or
updates dependencies. An occupied port/output is refused. Existing probe 8787
and Showcase 8788 are untouched. Generated sessions and raw attempt diagnostics
stay beneath `target/web-dev-probe`; `/__hal_dev/status` reports current status.
There is no production bootstrap change, hot swap or hidden browser state.

A separate application can use the same development tool with its own configuration,
ordinary entry point, loopback address and output directory.
Run only one live build against overlapping inputs. Ctrl-C stops the owned session and host.
Source qualification of the separate application remained separate from the Halcyon probe’s browser qualification.
