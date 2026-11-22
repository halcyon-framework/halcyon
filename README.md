# Halcyon

Halcyon is a GPU-first Rust UI framework for building native and browser
applications with a retained widget tree. The starter runs one Screen on
macOS and WebAssembly.

This is an experimental beta. Public APIs and integration requirements can
change between releases. The getting-started route was tested with Rust and
Cargo 1.100.0 on Apple Silicon macOS and with the WASM build in local Brave
at DPR 1. Use native build tools, `cmake` on `PATH`, and Python 3.9 or later
to serve the Web examples.

From the provided Halcyon source root, run Showcase:

```sh
cargo run --locked -p halcyon --example showcase
```

A separate Cargo application must select Halcyon’s corrected `winit` and
`wgpu-hal` sources in its own root manifest. The standalone example in the
guide includes the exact pins and patches.

- [Getting started](docs/guide/getting-started.md)
- [Documentation index](docs/guide/index.md)
- [Web Showcase](examples/web_showcase/README.md)
- [Web Touch Input](examples/web_touch_input/README.md)
- [Contributing](CONTRIBUTING.md)
