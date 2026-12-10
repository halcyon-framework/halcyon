# Web application

This independent Cargo application uses registry Halcyon 0.280.0-beta and
Rust/Cargo 1.100.1. Its own lock is already resolved. The application source
belongs to you; no generator invocation is needed after editing it.

Build prerequisites are the installed `wasm32-unknown-unknown` target,
`cmake` on PATH, wasm-bindgen CLI exactly 0.2.127, Python 3.9 or later and
a desktop WebGPU browser with a compatible adapter. Create installs none of these.

From this project root, with the matching CLI on PATH:

```sh
test "$(wasm-bindgen --version)" = 'wasm-bindgen 0.2.127'
CMAKE=cmake cargo build --locked --target wasm32-unknown-unknown --target-dir target --lib
mkdir -p target/web
wasm-bindgen --target web --out-dir target/web --out-name halcyon_starter target/wasm32-unknown-unknown/debug/halcyon_starter.wasm
cp index.html target/web/index.html
python3 -m http.server 8796 --bind 127.0.0.1 --directory target/web
```

Open http://127.0.0.1:8796/ on the same machine. If that port is occupied,
choose another free port in the command and URL. Stop the server with Ctrl+C.
Type in the TextField, select Option 2 and click Test tap. The count changes
in the existing Label while the input and choice stay mounted. Startup errors
appear in the page and console.

`src/app.rs` is the same stock Regular-size UI used by the desktop profile;
`src/lib.rs` owns only browser startup and error reporting. The manifest,
export stem and HTML import agree. There is no native main or binary target.
After changing Rust, rebuild, re-export and reload. Build/export and browser
execution are separate operations; Create performs neither.
