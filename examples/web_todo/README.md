# TODO on WebGPU

This entry runs the same [TODO source](../todo/README.md) through Halcyon's ordinary browser App path. Use a desktop browser with WebGPU and hardware acceleration, Rust with the WebAssembly target, CMake, Python 3, and the matching wasm-bindgen CLI. No shared-memory flags or hosting changes are required.

Run from the repository root:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked --version 0.2.127 --root target/halcyon-tools/wasm-bindgen-0.2.127 wasm-bindgen-cli
./target/halcyon-tools/wasm-bindgen-0.2.127/bin/wasm-bindgen --version
CMAKE=cmake cargo build --locked --target wasm32-unknown-unknown --example web_todo
mkdir -p target/web-todo
./target/halcyon-tools/wasm-bindgen-0.2.127/bin/wasm-bindgen --target web --out-dir target/web-todo --out-name web_todo target/wasm32-unknown-unknown/debug/examples/web_todo.wasm
cp examples/web_todo/index.html target/web-todo/index.html
python3 -u -m http.server 8796 --bind 127.0.0.1 --directory target/web-todo
```

Open `http://127.0.0.1:8796/`. If that port is occupied, select another unused loopback port, or pass `0` to the server and use the actual port printed at startup. Stop only the server you started. The page reports startup errors in its error panel and browser console.

`examples/web_todo.rs` contains the browser startup/error adapter. It imports the canonical TODO module; the application source is not copied here. The same mount-only Screen, component views, typed handles and FormBinder inputs are used on both targets. For an existing single-App host, mount `todo::TodoScreen` through its normal parent Screen frame instead of calling the standalone browser start function. The existing App owns modals and input. See [parent mounting](../todo/README.md#mounting-under-an-existing-app).

This is a current-source reference example, not a released Starter Kit. Desktop WebGPU qualification and native product qualification are separate. The natural-size date popup cannot guarantee complete visibility in a window too small for either legal placement; no mobile or browser-wide conformance is claimed.
