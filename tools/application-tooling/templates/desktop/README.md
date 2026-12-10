# Standalone desktop starter

Copy this directory into a new independent directory to create a native Cargo
application using published `halcyon-rs = "=0.280.0-beta"`. The copied source
belongs to your application; no Halcyon checkout is needed to build or run it.

Have Rust and Cargo **1.100.1** available before invoking Cargo. The included
`rust-toolchain.toml` pins that version. No browser tooling is required.
From the independent copy, generate its own lockfile and run:

```sh
cargo generate-lockfile
cargo run --locked --bin halcyon-starter
```

Keep the generated `Cargo.lock` with your application. Only `/target/` is
ignored; the template does not supply or copy a framework lockfile.

`src/main.rs` is the native entry. `src/app.rs` contains the shared UI body:
a heading, TextField, Option 1/2/3 ComboBox, Test tap Button and counter Label.
The 440 × 320 logical-pixel window uses stock controls at their natural Regular
size, with ordinary padding and spacing. The Button records pending intent,
Screen settlement updates the owned count, and checked Label projection updates
the retained status. Close the window normally to exit.

This template was qualified on macOS 27.2 arm64 with Rust/Cargo 1.100.1:
registry resolution, native build, actual window presentation and ordinary close.
That qualification does not announce support for other hosts, a published
Starter Kit, an installer or an update mechanism.
