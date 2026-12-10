# Local application tooling

This unpublished development crate creates a standalone native Cargo/Git
application from the accepted desktop or Web profile. It is not a public installer,
distribution interface or project upgrader.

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

## Attach to an existing native binary

Main-crate Adopt uses the existing package and Cargo binary; it does not create
another executable, workspace or Git repository. The owner supplies exact comments
at a crate-root item boundary and in an existing synchronous root `fn main` branch:

```rust
// halcyon:desktop-module
fn main() {
    if std::env::args_os().any(|arg| arg == "--halcyon-view") {
        // halcyon:desktop-launch
        return;
    }
    println!("ordinary startup");
}
```

From this repository root, for existing package `ordinary-app` and binary `ordinary`:

```sh
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- adopt /tmp/ordinary-app --placement main --package ordinary-app --bin ordinary --plan --offline
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- adopt /tmp/ordinary-app --placement main --package ordinary-app --bin ordinary --offline
```

`--plan` is read-only for the application. Omit it to apply the verified write set.
The lossless parser checks actual comment tokens and candidate AST positions;
lookalikes, partial/conflicting, attributed, async or closure boundaries refuse.
Exactly `mod halcyon_ui;` and `crate::halcyon_ui::run();` follow the anchors with
existing indentation/line endings. Other source bytes and the predicate remain.
The shared UI becomes sibling `halcyon_ui/mod.rs` next to the selected crate root,
including under `src/bin/`, without an extra binary.

Without `--rust`, effective Rustup selection is resolved at the owning Cargo root
with auto-install disabled, then only bound installed binaries run. Explicit
`--rust 1.100.1` uses that installed pair for this operation without altering
project selection. Native Apple Silicon macOS and exact registry Halcyon
0.280.0-beta remain the admitted catalog. Unrepresentable compiler/configuration
or necessary path topology refuses with its input rather than falling back.

Full original/candidate graphs resolve outside the application. Existing locks
validate unchanged; absent locks resolve only on the scratch original, then seed
the candidate. Preserve prior package identities/checksums, named/target-kind
edges and targets, permitting only attributable Halcyon additions. Compatible
exact renamed/inherited dependency declarations keep their features/spelling;
actual resolved Cargo binding determines the Rust import. A complete attachment
is a no-op even after UI-module edits, only after isolated full source validation.
Registry declarations overridden by a local replacement do not qualify. A no-op
keeps an absent live lock absent and does not report locked launch commands ready.

Apply rechecks concrete inputs, publishes additions without replacement and swaps
existing files atomically with displaced originals. Each operation has an external
durable transaction record; this is not transaction-wide atomicity. Failure
restores only still-owned bytes. Changed outputs retain their exact recovery
record, originals and paths. Interrupted records require inspection/recovery;
reapplication does not merge an incomplete attachment. Git index/config/history
and unrelated dirty files remain untouched. Adopt never builds or runs app code.

After successful apply, use ordinary Cargo from the printed application root:

```sh
cargo build --locked --bin ordinary
cargo run --locked --bin ordinary
cargo run --locked --bin ordinary -- --halcyon-view
```

The last argument belongs to the shown owner's predicate; Adopt does not invent
or interpret a launch switch. Web adoption into the existing main crate is not admitted.

## Add an application member to an existing workspace

Select an already explicit Cargo workspace, new package and absent relative path.
From this repository root:

```sh
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- adopt /tmp/ordinary-workspace --placement member --package my-view --member crates/my-view --default-member crates/ordinary-cli --plan --offline
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- adopt /tmp/ordinary-workspace --placement member --package my-view --member crates/my-view --default-member crates/ordinary-cli --offline
```

Cargo evaluates the existing membership rules first. A matching glob needs no
manifest edit; otherwise a narrow literal is added. Existing exclusions are not
overridden. The operation never changes old source or adds a nested workspace,
Git repository, lockfile or toolchain file. The member uses the owning workspace's
resolver, effective installed toolchain and exact verified shared lock.

Before apply, original and candidate default packages and binary identities are
compared, including `default-run` and required-feature declarations. A previously
unique root `cargo run` must still select that same package and target. Otherwise
the operation refuses with both selections. Only explicit `--default-member`
arguments authorize preserving the named existing paths in `default-members`;
repeat the option for multiple paths. Existing explicit defaults need no edit
when they already match. If the original root had no unique launch, no previous
working target is asserted. The new application is always selected explicitly:

```sh
cargo build --locked -p my-view --bin my-view
cargo run --locked -p my-view --bin my-view
```

Those commands run from the owning workspace root. Web member placement uses the
same checked transaction and shared application source:

```sh
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- adopt /tmp/ordinary-workspace --placement member --package my-web-view --member crates/my-web-view --profile web --offline
```

Its README gives the named workspace WASM build, pinned wasm-bindgen 0.2.127 export
and loopback serving commands. A hyphenated package exports `my_web_view.wasm`
and the matching `my_web_view.js` import. The existing WASM target, CMake, bindgen
and WebGPU browser remain separate prerequisites; adoption installs or runs none.

The complete member and all transaction temporaries are prepared outside live
workspace discovery on a verified common filesystem, then published without
replacement. Cross-filesystem or unrepresentable staging refuses before project
writes. The common owned recovery retains a changed member or lock rather than
deleting another writer's output. A satisfied member is a registry-verified,
read-only no-op even after source edits, without asserting template provenance.
Occupied/partial paths, name collisions, stale inputs and source substitutions
refuse without repairing or regenerating application code.

## Build a macOS development package

`package` consumes existing files; it never compiles or launches application code.
This adapter admits a thin macOS arm64 executable and the local-system development profile.
The native packaging, plist, architecture, digest and inspection tools
must already be installed. No tool, certificate or trust setting is installed.

The caller supplies a strict UTF-8 JSON record. All fields are required; unknown
or repeated fields are refused. For an existing build in `/private/tmp/halcyon-build`:

```json
{
  "executable": "/private/tmp/halcyon-build/halcyon-starter",
  "target": "aarch64-apple-darwin",
  "display_name": "Halcyon Starter",
  "application_id": "org.example.halcyon-starter",
  "install_basename": "Halcyon Starter",
  "entry_name": "halcyon-starter",
  "application_version": "0.1.1",
  "installer_revision": 3,
  "install_scope": "local-system",
  "resources": [
    {
      "source": "/private/tmp/halcyon-build/welcome.txt",
      "destination": "templates/welcome.txt"
    }
  ]
}
```

Use canonical absolute input paths, without links or traversal. Resources are
explicit regular files under `Contents/Resources`; directories and application
data are not collected implicitly. The version is canonical numeric
major.minor.patch, and the positive installer revision is independent of the
framework and compiler. Keep application ID, install basename and entry stable:
they bind the bundle, `<application_id>.installer` receipt and
`/Applications/<install_basename>.app`. The revision becomes CFBundleVersion
and the component package version; application_version is CFBundleShortVersionString.

Save that record as `/private/tmp/halcyon-build/build-record.json`. From this
repository root, with an absent output and an existing canonical parent:

```sh
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- package /private/tmp/halcyon-build/build-record.json --output /private/tmp/halcyon-development-package
```

The final directory contains only the flat `*-arm64-development.pkg` and
`artifact.json`. Native expansion checks executable/resource bytes, bundle
identity/version/entry, arm64-only/local-system distribution, strict version-checked
nonrelocatable placement and absence of scripts. Descriptor schema 1 records
identity, target, scope, archive filename/length/lowercase SHA-256 and dated
structure, architecture, contents and actual signing-check results. It contains
no host source paths or credentials and is not authenticated updater metadata.

The archive is **unsigned development output**. A failed bundle verification is
recorded as failed; it is not release attestation. Building this artifact does
not establish installation, launch, upgrade, removal or distribution acceptance.
This command performs none of those actions and has no release-signing switch.

Input identities/modes/bytes remain bound through the handoff. Whole-directory
publication never replaces an existing entry, including a concurrent empty
directory. Cleanup removes only still-bound work. Failed native work that could
not be bound, or files changed by another writer, retain their exact staging path
for inspection instead of being silently deleted. A late cleanup custody loss
after a verified publication reports the retained stage separately.

## Build a Debian development package

The same `package` command selects the adapter from the record's explicit target;
there is no host or target fallback. On Debian 13 amd64 it accepts an existing
thin GNU ELF with `/lib64/ld-linux-x86-64.so.2` as interpreter. The installed
`readelf`, `dpkg-deb`, `dpkg` and `sha256sum` programs inspect and construct the
artifact without running the application or installing tools.

For existing files in `/tmp/halcyon-build`, save this strict record there as
`build-record.json`. Unknown, duplicate and absent required fields are refused:

```json
{
  "executable": "/tmp/halcyon-build/halcyon-starter",
  "target": "x86_64-unknown-linux-gnu",
  "display_name": "Halcyon Starter",
  "application_id": "org.example.halcyon-starter",
  "application_version": "0.1.1",
  "installer_revision": 3,
  "install_scope": "local-system",
  "maintainer": "Application Maintainer <maintainer@example.invalid>",
  "description": "An ordinary Halcyon application",
  "dependencies": [
    { "package": "libc6", "minimum_version": "2.34" },
    { "package": "zlib1g", "minimum_version": null }
  ],
  "resources": [
    { "source": "/tmp/halcyon-build/welcome.txt", "destination": "templates/welcome.txt" }
  ]
}
```

From the repository root, using an absent output and an existing canonical parent:

```sh
cargo run --locked --manifest-path tools/application-tooling/Cargo.toml -- package /tmp/halcyon-build/build-record.json --output /tmp/halcyon-development-package
```

The application ID must already be a Debian lowercase package identifier; it is
never normalized. Canonical `major.minor.patch` plus a positive installer revision
becomes `major.minor.patch-revision`; Debian owns version ordering. Maintainer,
description and display name are single-line values without surrounding whitespace
or control characters. Dependencies are explicit package identities with an
optional minimum version, not inferred from the build host. The author supplies
the complete application runtime requirements. ELF `NEEDED` entries and symbol
versions are recorded; a declared libc6 minimum is checked against its symbol floor.
This inspection does not qualify an installed runtime or GUI.

The executable lands at `/usr/bin/<application_id>`, explicit resources beneath
`/usr/share/<application_id>`, and the ordinary launcher at
`/usr/share/applications/<application_id>.desktop`. Sources must be absolute,
ordinary files without links. Traversal, aliased or conflicting destinations and
launcher collisions are refused. No maintainer scripts or implicit application
data are included.

The output contains only `<application_id>_<version>_amd64.deb` and `artifact.json`.
Before exclusive publication, native extraction checks the exact control fields,
closed payload inventory, executable/resource/launcher bytes and modes, and direct
ELF ABI. Descriptor schema 1 binds identity, version/revision, Debian version,
target/scope, declared dependencies, ABI evidence, dated checks and the exact
archive filename/length/SHA-256. It contains no source paths or credentials.
Linux publication uses directory-relative `renameat2(RENAME_NOREPLACE)` with no
replacement fallback. The same input/stage custody and retained-failure rules
apply as for macOS.

This is unsigned development artifact construction only. It does not install,
sign, launch, update or distribute an application. Managed Debian installations
remain the package manager's responsibility; the local TUF staging profile below
does not take them over.

## Authenticate and stage local update content

The unpublished `update` Rust module is an application/operator integration surface.
It has no install, restart or update CLI. `ObservedInstallation` must come from the
actual owner of the installed bundle and receipt. Creating that value does not
inspect the system or prove an installation; a caller-supplied revision is not
exposed as an installed-state command.

Construct `ManagedUpdate` from the exact application/install identity, channel,
local repository path, protected per-installation state path and required
Developer ID Installer team. The first profile is macOS arm64, `macos-pkg`,
local-system, application-managed. The repository has ordinary `metadata/` and
`targets/` directories. There is no default endpoint or server.

Call `initialize` once with an independently obtained out-of-band TUF root and
the owner's installation observation. It exclusively creates private state;
existing state is never replaced. Then `check` authenticates normal TUF 1.0 roles
through pinned tough 0.24.1 with safe expiry enforcement. `stage` reloads the same
current trust and selection checks before streaming the selected bytes. It does
not consume an old eligibility report as authority. `Disabled` and `Delegated`
policies do not read state or repository media.

Authenticated top-level targets use their `custom.halcyon` object for
application ID, channel, target, package format, scope, bundle/receipt IDs,
canonical numeric application version and positive installer revision. Ordinary
TUF target length/SHA-256 bind the archive. Selection requires a strictly newer
observed installer revision, refuses ambiguous newest releases and preserves
per-revision version/length/digest checkpoints. Another channel or platform
cannot change the configured authority.

The protected owner serializes operations with an OS lock. A durable atomic
checkpoint contains verified role progress, highest root, clock, observed
revision and release bindings. Each load starts from that highest root, including
after a later metadata refusal. It never takes a fresh root directly from media
as a reset. Missing/corrupt state, a backward clock, substituted state or an
interrupted operation refuse explicitly. Interrupted working state remains at
its reported path for separately authorized owner recovery.

Fresh authenticated content is published no-replace beneath the protected
`stages/` directory, with `artifact.pkg` and `content.json`. Streaming verifies
exact length/SHA-256 and independently rereads the bound completed file. A
preexisting stage is never merged or replaced. Native installer signature and
OS trust assessment, followed by the shared package identity/structure and
architecture checks, are separate from TUF authorization. The development
package's unsigned status cannot pass that clearance.

`ContentAuthenticated` is not installation readiness. Its platform result may
be `Refused`; `content.json` explicitly records `installation_ready: false`.
The module never executes the payload, invokes an installer, changes trust or
keys, infers application data policy, or reports an installed update. A signed
installation lifecycle, app-owned readiness and actual installed-version
readback require their separately qualified owner route.
