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
