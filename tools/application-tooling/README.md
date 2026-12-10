# Local application tooling

This unpublished development crate creates a standalone native Cargo/Git
application from the accepted desktop or Web profile. It is not a public installer,
distribution interface, project upgrader or Adopt implementation.

Have the installed native Rust/Cargo 1.100.1 pair and Git available first.
Only Apple Silicon macOS generation, desktop/Web profiles and registry Halcyon 0.280.0-beta
are admitted. No command installs tools, builds the application or launches it.

From the Halcyon repository root:

```sh
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- --help
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- create /tmp/halcyon-my-app --name my-app --offline
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- create /tmp/halcyon-my-web-app --name my-web-app --profile web --offline
```

The destination must be absent, including a broken link, and its parent must
already exist. Both profiles admit package names starting with an ASCII
letter or underscore, followed by ASCII letters, digits, hyphens or underscores;
Cargo also validates the rendered package and binary target. `--offline` is optional; without it Cargo uses its normal cache
and network policy. The command prints the selected pins, final path and ordinary
locked build/run commands. The generated source belongs to the application.
It has its own new lock and Git repository, with no staged files, remote or commit.
Create never regenerates edited application code.

Before writing a project stage, enclosing Cargo membership is checked with the
selected Cargo in an isolated equivalent topology. A standard virtual workspace
with local literal members, `crates/*` and an exact target exclusion is supported.
An excluded nested destination can succeed; an unexcluded member match refuses.
Empty stage, populated stage and final placement must all preserve the original
member and target model. Actual workspace inputs are revalidated before population
and publication. A changed input refuses instead of editing the parent workspace.

This first projection refuses multiple enclosing Cargo roots, external path
dependencies, linked/special workspace inputs and workspace-local Cargo config
whose relative identities cannot be preserved. Compiler/runner overrides that
cannot represent the exact native pair also refuse with their input path/reason.
Effective source policy is not silently overridden. No broader workspace
configuration support is implied.

Publication uses Darwin's descriptor-relative `renameatx_np` with `RENAME_EXCL`.
An entry created concurrently is never replaced, even an empty directory.
Failure cleans only the still-owned stage. Ownership or source changes retain
the directory and report its exact path rather than deleting another writer's bytes.

The tooling's own lock is separate from generated application locks. The six
embedded desktop template files remain the independent source of UI and sizing;
Create changes only package identity and corresponding instructions.

Desktop remains the default and emits the same six files. Web reuses the same
`src/app.rs`, ignore rules and toolchain file, with its own library manifest,
browser adapter and HTML. A hyphenated package such as `my-web-app` exports
`my_web_app.wasm` and imports `my_web_app.js`. Its README gives locked WASM
build, pinned wasm-bindgen 0.2.127 export and loopback serving commands.
The WASM target, CMake, bindgen and WebGPU browser are build/run prerequisites,
not dependencies of Create. No browser, server, target or tool is installed or
started by generation. Web runtime qualification is separate from project creation.
