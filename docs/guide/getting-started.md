---
doc-id: halcyon-guide-getting-started
class: first-class
authority: explanatory-non-binding
halcyon-revision: 6c4872ede0155f58d8d5090e35f097640e52efc4
verified-at: 2026-12-10
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-011
  - SPEC-HAL-018
  - SPEC-HAL-309
  - SPEC-HAL-398
  - SPEC-HAL-400
  - SPEC-HAL-406
  - SPEC-HAL-407
  - SPEC-HAL-408
  - SPEC-HAL-409
  - SPEC-HAL-410
  - SPEC-HAL-425F
---

# Getting started

Start with the current-source counter below if you are working from a Halcyon
checkout. It links the complete application and explains how its state and
mounted controls fit together. The [published-package recipe](#published-package-native-and-web)
is a separate native and Web application pinned to published `0.280.0-beta`.

## Current source: your first native application

You will build a small window, make one button change a number and check
what happens when the number cannot grow any further. Use the
[native checkout for Learn by building](index.md#learn-by-building) with
Rust and Cargo. The counter uses `settle_readout_with` and
`LocalCommandProjection::checked`.

Run [Hello World](../../examples/hello_world.rs) from the checkout root.

~~~sh
cargo run --locked -p halcyon-rs --example hello_world
~~~

A 440 × 260 logical-pixel window starts with **Hello, world!**, **Click me** and
**Clicks: 0**. Activations increment the application counter. Close the window
before continuing with the separate Cargo application below. This source
`main` is native. The [published native/Web recipe](#published-package-native-and-web),
[Web Showcase](../../examples/web_showcase/README.md) and
[Web TODO](../../examples/todo/README.md) retain their own browser entry points.

### Create a separate Cargo application

Start in the same Halcyon checkout root. On macOS, the native build requires
Rust/Cargo and Apple's Xcode command-line tools. The older qualification records
below keep their own dated source and platform scope. They do not establish a
native runtime result for this revision.

~~~sh
mkdir halcyon-counter && cd halcyon-counter && mkdir src
~~~

Continue only after this command succeeds. It refuses to reuse an existing
`halcyon-counter` path. Save the following as `Cargo.toml` in the new directory.

~~~toml
[package]
name = "halcyon-counter"
version = "0.1.0"
edition = "2024"
publish = false

[workspace]

[dependencies]
halcyon = { package = "halcyon-rs", path = ".." }
~~~

`path = ".."` points to the Halcyon checkout immediately above the new
application. Its own `[workspace]` gives it a separate Cargo root and lockfile.
You can leave Halcyon's manifest untouched. The dependency is named
`halcyon` in Rust and selects the package `halcyon-rs`.

In the new directory, start from the example and the dependency versions
that built it. Use these copy commands only in the fresh project above.

~~~sh
cp ../examples/hello_world.rs src/main.rs
cp ../Cargo.lock Cargo.lock
cargo check --bin halcyon-counter
cargo run --locked --bin halcyon-counter
~~~

The first check lets Cargo add your new package to its own lockfile.
The project keeps its own build profiles and development dependencies.
Starting with the checkout's versions also avoids a fresh resolution that
can fail when an older dependency has been withdrawn. Keep the resulting
lockfile. Use `--locked` for later builds. With a populated Cargo cache,
you can add `--offline` to both commands. The first build on a new machine
may need to download dependencies.

Your copy of `main.rs` can now change independently. The dependency still
points to the parent checkout, so keep that checkout at the same revision
while following the exercises.

### The complete program

The [Hello World source](../../examples/hello_world.rs) is the complete program
you just copied. Follow its `mount` and `flush_pending_actions` methods as you
read the next two sections. The command at the top of the file runs the
checkout example. In the new application, use `cargo run --locked --bin halcyon-counter`.

### Read the window from the outside in

Start at `main`. `App::run` receives one `HelloWorld` value implementing
`Screen`. Halcyon calls its `mount` method to create the window contents.
A **mount** is one installation in the widget tree. A new installation
of the same kind of control has a new identity. **Retained** means
the tree keeps the installed controls between updates. A click can
change a label without constructing a new window, button or label.

Here is the body of the column builder in [`HelloWorld::mount`](../../examples/hello_world.rs#L44-L59).

~~~rust
scope.mount(widget(Label::new("Hello, world!")))?;
scope.mount(widget(button))?;
scope.mount(widget(Label::new(self.counter.text())).capture())
~~~

Read those three calls in the order you see the controls. The greeting
never changes. The button already knows where to send a click. Only the
last label needs a name that this code can use again, so only that recipe
calls `capture()`. The builder returns the resulting handle to the screen.
The tree owns all three widgets.

### What the Screen owns

`HelloWorld` keeps three values between clicks.

| Field | Purpose |
| --- | --- |
| `counter: Counter` | Application-owned click count and visible failure text |
| `commands: LocalCommands<()>` | The bounded instance-local receiving scope |
| `status: Option<WidgetHandle<Label>>` | A handle to the installed count Label, absent before mounting |

The Button callback holds a weak emitter for this receiver. It can submit a
click without borrowing the counter or the tree. `WidgetTree` owns the Label.
The handle identifies one installed Label and cannot keep it alive after removal.

### Mount and settle

1. `main` starts the App with a `HelloWorld` screen and the default Theme.
2. `mount` binds the receiver to the screen, creates the greeting and Button,
   and captures the count Label's handle.
3. Activating **Click me** asks the emitter to enqueue one `()` command.
   Each accepted command asks for one increment.
4. After the screen has mounted, `flush_pending_actions` passes the counter and
   two operations to the receiver.

~~~rust
let project = |counter: &mut Counter, cx: &mut ScreenContext<'_>| {
    LocalCommandProjection::checked(
        cx,
        |tree| tree.set_label_text(status, counter.text()),
        |error| eprintln!("Hello World projection refused: {error}"),
    )
};

// Recovery projects the current counter without incrementing it again.
let result = self.commands.settle_readout_with(cx, &mut self.counter, Counter::increment, project);
~~~

`Counter::increment` adds one using checked arithmetic. It uses only
application state. The screen's `project` closure owns the Label write and the
typed-error diagnostic. The label only reports the count. If the write is
refused, further clicks still count. On a later eligible recovery, settlement
runs only `project` to write the latest count without adding another click.
Use [required settlement](local-commands.md#failure-retry-and-bounded-work)
when the write determines how later input is interpreted.

`checked` returns `Complete` both when the label already has the text and
when the setter installs new text. The setter leaves equal text alone and
marks changed text for ordinary layout and paint. The first traversal
installs the Button and Label. The default keeps them mounted on later
traversals, so this constant structure needs only the checked label write.

### Why the example uses expect

Only the fixed construction owner and composition use `expect`. At the numeric
limit the count stays unchanged and the Label shows **Count limit reached**.
The screen inspects the settlement result, records receipt or access failures
and presents them through the same checked setter when the output is available.
A suspended screen waits. A blocked projection waits for an eligible checkpoint.
A retired receiver cannot submit work to a replacement screen.

For dynamic target retirement and the existing access-error distinctions, see
[typed access](data-and-update-patterns.md#current-source-update-a-mounted-widget).
A retained handle does not authorize access to a removed or replacement view.

### Make one change, then continue

First try changing the greeting in your copy of `src/main.rs` to
`Label::new("Hello from my app!")` and restarting the program. The
counter still works because the greeting has no role in the click.

Now find `Counter::increment` in your copy. Change
`self.clicks.checked_add(1)` to `self.clicks.checked_add(2)`.
Keep the button and label code as they are. Restart the application.

~~~sh
cargo run --locked --bin halcyon-counter
~~~

Predict the caption after three clicks. It should read **Clicks: 6**.
If you see **Clicks: 3**, check which program you started. Running the
original example from the checkout still uses the original increment.

Now use a test to check the same change without opening a window. The
copied file includes a test that calls `increment` twice and expects
`Clicks: 2`. Change the expectation in `ordinary_counter_state_keeps_every_increment`
to `Clicks: 4`. Leave the overflow test alone.

~~~sh
cargo test --locked --bin halcyon-counter
~~~

Both tests should pass. The first checks your new rule. The second starts
at `u64::MAX` and checks that another click leaves the count at the limit
and produces an error message. Neither test needs a widget tree. Restore
the two original numbers in your copy if you want to follow the rest of
the guide one click at a time.

Keep `src/main.rs` in your project.
For the repository examples, return to the checkout root with `cd ..`. Continue with
[ordered commands and editor input](local-commands.md), then
[validate a title](data-and-update-patterns.md#current-source-show-validation-beside-a-retained-field).
When you reach the [three-step review](application-structure.md#keep-one-screen-while-the-user-moves-through-steps),
add `src/bin/review.rs` in `halcyon-counter`. Both binaries use the same
manifest. Run `cargo test --locked --bin review` from that project.
For a window with several panels, try
[a resizable workspace](application-structure.md#build-a-resizable-workspace).
The [examples index](examples-index.md#current-source-checked-command-projection-2026-12-27)
lists the commands. [Hosted TODO](../../examples/hosted_todo/README.md)
covers the separate case of embedding a child screen.

### Source contract and qualification scope

[HAL-425F](../specs/SPEC-HAL-425F-Ordinary-Application-Local-Command-Intake.md)
defines command settlement and the checked projection adapter.
[HAL-410 §3.1](../specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md#31-rebuild-policy-binding-amendment-2026-12-27)
defines the retained default in the [`0.296.0-beta` source checkout](index.md#learn-by-building).
The example and its routed tests were checked with default features.
The [Hello World test](../../src/tests/app/local_commands_tests.rs#L376)
exercises three routed clicks on the retained Label and checks overflow. The
[independent readout test](../../src/tests/app/local_commands_tests.rs#L849)
checks that a refused count write leaves peer input and Escape working.
The [local-command guide](local-commands.md#trace-a-failed-projection) follows
a failed write through recovery.

The independent readout and required editor were qualified at
`0.295.0-beta` at `b89282527d6e1fb2b08db102faef20e94c794725`.
The native checkout counter and its routed tests were also checked at
`0.293.0-beta` at `ca6fa32e51f9cd53891c41c1d9ccb6d1631d3721`.
The separate counter copy built with the path dependency at `0.294.0-beta`.
Its two tests passed after changing the increment to two.

On 2026-12-26 the earlier `0.292.0-beta` example at
`29388647dd6dc9e5bbea177c94b09425194b16c4` passed a locked compile check,
two counter tests and the routed click test. At that revision the separate
copy with the two-step increment passed an offline check and both
modified-program tests on macOS arm64. Those results belong to the earlier
programs. The source recipe above uses the checked projection adapter.

#### Historical source qualification (2026-12-09 and 2026-12-04)

The following evidence applies to the named earlier programs and revisions.
The current counter uses `settle_readout_with` with the retained Screen default.
The contracts below were binding/implemented at
`f575c417d5898663a3dee9a4c16c23c5ba872501`.

| Contract | Governing source | Implementation |
| --- | --- | --- |
| Checked access to a particular installed widget, explicit effects and Label text updates | [HAL-407](../specs/SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md) | [Typed access](../../src/core/widget_tree/typed_access.rs) |
| Consumed recipes and captured child handles | [HAL-408](../specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md) | [Composition](../../src/core/composition.rs) |
| Screen construction, settlement and retained update | [HAL-410](../specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md) | [Screen](../../src/core/app.rs) and [AppRoot](../../src/core/app/app_root.rs) |

On 2026-12-09, a separate Cargo workspace using the manifest above resolved its
own lockfile offline and passed `cargo check --locked` with the exact current
program. The canonical `hello_world` example built and presented its initial
window on native macOS. Tests verified that changed text reached the render
scene and equal text left the scene unchanged. This check did not drive a
Button click in the current native binary or run a browser.

At `d89987d5e6547d90bd27696e40a4e2678e0f9112` on 2026-12-04, a separate
Cargo workspace using the manifest above resolved its
own lockfile and passed a locked native build on Apple Silicon macOS 27.2 with
Rust/Cargo 1.100.1 and Xcode. Ordinary `cargo run --locked --bin halcyon-counter`
opened the unmodified copy with **Clicks: 0**, then opened the greeting-edited
copy with **Hello from my app!** and the Button/counter intact. A separate
read-only observer around the unchanged HelloWorld Screen, linked against that
application's dependency outputs, recorded real AppKit Button input and visible
**0 → 1 → 3** updates. That controlled run was not the unmodified application
binary. These native agent checks establish neither physical input/scanout nor
Windows, Linux, Web runtime or human comprehension.

This section establishes a source-based native workflow. The published recipe
below retains its separately dated package and platform evidence. A successful
agent qualification establishes the operations actually checked; it is not
evidence of a human usability study.

## Published package: native and Web

Build a native and WebAssembly App from the published `halcyon-rs`
0.280.0-beta using the four files below. For an existing application, run
`cargo add halcyon-rs@=0.280.0-beta` at its Cargo root. Rust imports use `halcyon`.

For the complete current-source TODO reference application and its organization,
see [Application structure](application-structure.md). Starter Kits are deferred.

### Create a standalone application

The tested Mac setup uses Apple Silicon macOS, Rust and Cargo 1.100.1, and
Apple's Xcode command-line tools. The Web build also uses rustup,
`cmake` on `PATH`, Python 3.9 or later for local serving, and a browser
with WebGPU enabled and a compatible adapter.

Create a directory for the application and enter it.

```sh
mkdir halcyon-starter && cd halcyon-starter && mkdir src
```

Continue only after this command succeeds; it refuses to reuse an existing
application directory. Save the four files below. The `[workspace]` section
gives the application its own Cargo workspace and lockfile. Use `halcyon::winit` for windowing
types shared with Halcyon. The native build uses registry `winit` 0.30.12.
The WebAssembly build uses `halcyon-winit` 0.30.14, whose types are distinct
from upstream `winit` on WebAssembly.

#### `Cargo.toml`

```toml
[package]
name = "halcyon-starter"
version = "0.1.0"
edition = "2024"
publish = false

[workspace]

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
halcyon-rs = "=0.280.0-beta"
tracing = "0.1.41"
tracing-subscriber = "0.3.19"

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = "=0.2.127"
web-sys = { version = "=0.3.104", features = ["console", "Window", "Document", "Element", "Node"] }
```

#### `src/lib.rs`

```rust
use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{flex, widget},
        event::FusedInputEvent,
        layout::EdgeInsets,
        widget_tree::{WidgetHandle, WidgetTree},
    },
    prelude::{Button, Flex, Label, TextField},
    widgets::combo_box::ComboBox,
};
use std::{cell::Cell, rc::Rc};

pub fn run() {
    App::new(AppConfig::new("Halcyon Starter").with_size(440.0, 320.0)).run(StarterScreen {
        rebuild:        true,
        tap_count:      0,
        pending_taps:   Rc::new(Cell::new(0)),
        tap_status:     None,
        displayed_taps: 0,
    });
}

struct StarterScreen {
    rebuild:        bool,
    tap_count:      u64,
    pending_taps:   Rc<Cell<u64>>,
    tap_status:     Option<WidgetHandle<Label>>,
    displayed_taps: u64,
}

impl Screen for StarterScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let mut options = ComboBox::simple(vec!["Option 1".into(), "Option 2".into(), "Option 3".into()]);
        options.set_text_input_enabled(false);

        let pending_taps = Rc::clone(&self.pending_taps);
        let tap = Button::with_text("Test tap").on_click(move || {
            pending_taps.set(pending_taps.get().checked_add(1).expect("pending tap count overflow"));
        });
        self.displayed_taps = self.tap_count;
        let ((), (), (), (), status) = cx
            .mount(flex(
                Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(12.0),
                (
                    widget(Label::new("Halcyon Starter")),
                    widget(TextField::new().with_placeholder("Type here")),
                    widget(options),
                    widget(tap),
                    widget(Label::new(format!("Test tap count: {}", self.displayed_taps))).capture(),
                ),
            ))
            .expect("Starter composition");
        self.tap_status = Some(status);
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {
        let pending = self.pending_taps.replace(0);
        self.tap_count = self.tap_count.checked_add(pending).expect("tap count overflow");
    }

    fn update(&mut self, tree: &mut WidgetTree) {
        let count = self.tap_count;
        if count == self.displayed_taps {
            return;
        }
        let Some(status) = self.tap_status.as_ref() else {
            return;
        };
        tree.set_label_text(status, format!("Test tap count: {count}"))
            .expect("current Starter status mount");
        self.displayed_taps = count;
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn browser_start() {
    if let Err(error) = tracing_subscriber::fmt()
        .with_ansi(false)
        .without_time()
        .with_target(false)
        .with_max_level(tracing::Level::ERROR)
        .with_writer(|| BrowserErrors(String::new()))
        .try_init()
    {
        report_error(&error.to_string());
    }
    std::panic::set_hook(Box::new(|info| report_error(&info.to_string())));
    run();
}

#[cfg(target_arch = "wasm32")]
struct BrowserErrors(String);

#[cfg(target_arch = "wasm32")]
impl std::io::Write for BrowserErrors {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.push_str(&String::from_utf8_lossy(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
impl Drop for BrowserErrors {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            report_error(&self.0);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn report_error(message: &str) {
    web_sys::console::error_1(&message.into());
    if let Some(output) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("boot-error"))
    {
        if output.text_content().is_none_or(|text| text.is_empty()) {
            output.set_text_content(Some(message));
        }
        if let Err(error) = output.remove_attribute("hidden") {
            web_sys::console::error_1(&error);
        }
    }
}
```

#### `src/main.rs`

```rust
fn main() {
    halcyon_starter::run();
}
```

#### `index.html`

```html
<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Halcyon Starter</title>
<style>
html, body { margin: 0; width: 100%; height: 100%; overflow: hidden; }
canvas { display: block; width: 100vw !important; height: 100vh !important; }
#boot-error {
    position: fixed; bottom: 0; left: 0; right: 0; max-height: 30vh;
    z-index: 1; margin: 0; overflow: auto; white-space: pre-wrap;
    padding: 12px; background: #fff; color: #900;
}
</style>
<body>
<pre id="boot-error" hidden></pre>
<script type="module">
try {
    if (!navigator.gpu) throw new Error('WebGPU is unavailable in this browser.');
    const { default: init } = await import('./halcyon_starter.js');
    await init();
} catch (error) {
    const output = document.getElementById('boot-error');
    output.textContent ||= String(error?.stack ?? error);
    output.hidden = false;
    console.error(error);
}
</script>
</body>
</html>
```

### Build and run the standalone application

From `halcyon-starter`, generate the application's lockfile from crates.io
and keep it for subsequent locked builds.

```sh
cargo generate-lockfile
cargo build --locked --bin halcyon-starter
cargo run --locked --bin halcyon-starter
```

An existing Windows application lockfile can retain an incompatible
`gpu-allocator` dependency. To refresh that package and its dependencies,
run `cargo update -p gpu-allocator --recursive` in the application root.

The native window opens at 440 × 320 logical pixels using the default Theme
and its Regular control sizing. The column uses each widget's natural
measurement rather than assigning control heights; padding and spacing remain
explicit layout choices.
Type in the TextField, open the ComboBox, and click **Test tap** to increase the
visible count. `mount` installs one Flex column and its five children in order;
only the changing status Label requests a captured handle. `WidgetTree` owns
all five controls. The stored `WidgetHandle<Label>` identifies this installation;
it is not a Label reference and does not keep a removed control alive.

The callback records pending intent without borrowing the Screen or tree.
`flush_pending_actions` drains it into the Screen-owned `tap_count`, and
`update` projects a changed count with `set_label_text`. Equal counts skip
formatting. The checked operation moves the formatted String into the same
Label, reports layout (including paint) and leaves frame execution to the
framework. Equal Label bytes would return `Ok(false)` without a setter or new
effects; changed bytes return `Ok(true)`. The numeric guard advances only after
the call succeeds.

The `expect` calls assert the fixed recipe, checked counter bounds and current
status mount. A removable view must instead handle expected retirement as
explained in [typed access](data-and-update-patterns.md#current-source-update-a-mounted-widget).
The explicit rebuild flag retains TextField input, ComboBox selection and the
Button through count updates. A requested rebuild creates new controls and
captures a fresh status handle, initializing its count from the Screen.
`handle_input` leaves ordinary event handling to the framework.

#### Run it in a browser

From `halcyon-starter`, install the WASM target and the CLI version matching
the pinned `wasm-bindgen` library.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked --version 0.2.127 --root target/halcyon-tools/wasm-bindgen-0.2.127 wasm-bindgen-cli
./target/halcyon-tools/wasm-bindgen-0.2.127/bin/wasm-bindgen --version
```

Build and export from the same directory.

```sh
CMAKE=cmake cargo build --locked --target wasm32-unknown-unknown --target-dir target --lib
mkdir -p target/web
./target/halcyon-tools/wasm-bindgen-0.2.127/bin/wasm-bindgen --target web --out-dir target/web --out-name halcyon_starter target/wasm32-unknown-unknown/debug/halcyon_starter.wasm
cp index.html target/web/index.html
python3 -m http.server 8796 --bind 127.0.0.1 --directory target/web
```

Open [the local starter](http://127.0.0.1:8796/) on the same machine. If port
8796 is occupied, pick another unused port in the server command and use
that port in the browser URL. Keep the server bound to `127.0.0.1` and stop
it with Ctrl+C. After changing Rust code, rebuild, rerun bindgen, and reload.
The canvas fills the browser viewport. Both entry points call the same
synchronous `run()`, and `App::run` handles platform scheduling. Browser
startup errors appear in the page and console.

## Run a source-tree example

From the Halcyon source root:

```sh
cargo run --locked -p halcyon-rs --example showcase
cargo run --locked -p halcyon-rs --example checkbox
```

Each command opens its own application. Close the first before running the
second.
See the [Web Showcase](../../examples/web_showcase/README.md) and
[Web Touch Input](../../examples/web_touch_input/README.md) for the same
source-root workflow in a WebGPU-capable desktop browser.

For the smallest native `App`, start with [`hello_world`](../../examples/hello_world.rs). It mounts a greeting, Button and live click counter through the ordinary Screen lifecycle:

```sh
cargo run --locked -p halcyon-rs --example hello_world
```

For a small data-backed view instead of the larger stress demonstrations:

```sh
cargo run --locked -p halcyon-rs --example listview_basic
cargo run --locked -p halcyon-rs --example treeview_basic
```

The three examples compiled and linked under Halcyon `0.270.2-beta` on Apple Silicon. This does not establish GUI interaction or support on other platforms. The existing [advanced ListView](../../examples/listview.rs) and [TreeView](../../examples/treeview.rs) remain separate stress demonstrations.

## Published-package qualification (2026-12-10)

This qualification uses the final Regular-size starter above in an external application
created from the four literal files,
with no Halcyon checkout dependency, dependency patches or copied lockfile.
Its own `cargo generate-lockfile` and locked metadata resolved
`halcyon-rs` **0.280.0-beta** from crates.io; the starter itself was the only
local package. The [registry record](https://crates.io/api/v1/crates/halcyon-rs/0.280.0-beta)
reported the version as non-yanked. The downloaded archive SHA-256 was
`6416a6a13d4306d509486369e1c270ba6dfe273b535de7a91c1004a414253cc7`,
and its recorded Git revision was `6c4872ede0155f58d8d5090e35f097640e52efc4`.
The application selected `wgpu` 31.0.1, native `winit` 0.30.12, Web
`halcyon-winit` 0.30.14, `wasm-bindgen` 0.2.127 and `web-sys` 0.3.104.

- **Native build and Button interaction:** the locked application built on
  Apple Silicon macOS 27.2 with Rust/Cargo 1.100.1 and Xcode 27.2.
  `cargo run --locked --bin halcyon-starter` presented the actual 440 × 320
  logical-pixel client with all five controls at their natural sizes.
  One automated native Button click changed `Test tap count: 0` to
  `Test tap count: 1` in the same window. The application closed normally
  with exit 0. Native input coverage here is limited to that Button.
- **Web build and runtime:** the locked WASM command above passed with CMake
  4.5.1, and the matching `wasm-bindgen` 0.2.127 exported the library. A loopback
  server served that export to an isolated headless desktop WebGPU browser
  (engine version 159.0.8154.59), with a configured canvas at 440 × 320 and DPR 1.
  Browser-protocol keyboard events displayed `hello λ`; mouse input selected
  **Option 2** and one Button activation displayed `Test tap count: 1`.
  The controls used their natural Regular measurements, and the text and
  selection remained visible through the counter update.
  The starter's error panel stayed hidden and empty, with no page exception
  or reported WebGPU error. The browser closed normally and the local server
  was stopped.

These are agent-driven desktop checks, not physical input, scanout or a human
usability study. Windows, Linux, mobile and other browser runtimes were not
qualified here. The earlier dated results below retain their original package
and source versions independently of this 0.280.0-beta run.

## Registry qualification (2026-11-29)

The installation recipe and observations have authority `none` and
implementation status `implemented` for the setup below. A fresh
`cargo generate-lockfile` and `cargo metadata --locked --format-version 1`
resolved crates.io dependencies in the standalone workspace. The application
itself was the only local package. The lockfile recorded the source
`registry+https://github.com/rust-lang/crates.io-index` for both archives.

| Published package | Registry archive SHA-256 |
| --- | --- |
| [halcyon-rs 0.272.0-beta](https://crates.io/crates/halcyon-rs/0.272.0-beta) | `37269d84e18d59d013dfec24a8e5b1c1b9e1e48a4fee6ac21833e745a6f9f092` |
| [halcyon-winit 0.30.14](https://crates.io/crates/halcyon-winit/0.30.14) | `0f9368eb6c93148bc07db1e19539348b5b3a85b7cbdb01420c69a0bf27328fcb` |

Both archives record Git revision `85202ba1d138eca028c3ecdb363799c27cdceaeb`
in `.cargo_vcs_info.json`. The native build selected registry `winit` 0.30.12
and `wgpu-hal` 30.0.2. The WebAssembly build selected registry
`halcyon-winit` 0.30.14.

- On Apple M4 Max macOS 27.2 (26B123), Rust and Cargo 1.100.0 and Xcode 27.2
  (27B52) built and ran the locked native executable. The 440 × 320 logical
  client rendered at 2× backing scale. One window-local AppKit Button click
  changed the visible count from 0 to 1 in a successor frame.
- The locked `wasm32-unknown-unknown` build completed with CMake 4.5.0 and
  Web export succeeded with `wasm-bindgen` 0.2.127. A Python 3.9.6 loopback
  server served the exported files on port 8796.
- A headless desktop WebGPU browser drew a 440 × 320 canvas
  at DPR 1 using the Apple Metal WebGPU adapter on the same Mac. The TextField
  displayed `hello λ` after trusted browser keyboard events. Mouse input
  selected **Option 2** and one Button click displayed `Test tap count: 1`.
  The browser logged a 404 for the optional favicon. The starter's error panel
  stayed hidden and the WebGPU device reported no errors.

Input was driven by the test, with native coverage limited to the Button
and browser coverage limited to these desktop interactions. Physical input,
Linux and Windows runtime, mobile, other browsers, and shared-memory
WebAssembly were outside this qualification.

## Source and authority

The table documents the original Halcyon 0.268.2-beta walkthrough at
`eec0b3045b653195d3b9d43c761d2b3170fe8dc9`. That historical pin is independent
of the current-source revision in this guide's metadata. The
[documentation index](index.md) records each guide's verification scope.

| Behavior | Authority | Implementation at the verified revision |
| --- | --- | --- |
| App runs a Screen with a platform-specific event loop. | `draft-intent` for the general App description in [HAL-018](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-018-App-Framework.md), whose declared status is Draft. Native first-frame ordering is `binding` under §16. | `implemented` by [`App::run`](../../src/core/app/run.rs#L14) and the [`Screen` trait](../../src/core/app.rs#L8830). |
| The Screen builds a widget tree and projects the Button count during `update`. | `binding` phase ownership under [HAL-002](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md). [HAL-011](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-011-Tier1-Widgets.md) declares Implemented for Tier-1 widgets. | `implemented` with [`ScreenFrameContext::mount_child`](../../src/core/app.rs#L8760), the public widget APIs, and the same callback and Update pattern as [Touch Input](../../examples/touch_input.rs). |
| Browser text editing and host-mediated touch choices use the ordinary App. | `binding` in [HAL-398](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-398-Web-Text-Input-and-Virtual-Keyboard-Bridge.md) and [HAL-400](https://github.com/halcyon-framework/halcyon/blob/master/docs/specs/SPEC-HAL-400-Host-Native-Choice-Picker-For-Touch.md). | `implemented` in the [Web text bridge](../../src/platform/web/text_input.rs) and [`ComboBox`](../../src/widgets/combo_box.rs). The starter uses the ordinary mouse popup for the desktop choice scenario. |

## What was verified

The historical source-based observations retain the original
0.268.2-beta verification pin and the two separately dated source
qualifications below.

- **Build:** Cargo resolved the starter as a separate workspace with the
  corrected `winit` 0.30.12 and `wgpu-hal` 30.0.2 paths and one wgpu/Naga
  30.0.2 family. The locked native and WASM builds and bindgen completed.
- **Native runtime:** On Apple Silicon macOS, the starter showed its first
  window and a successor frame. One AppKit-routed Button click displayed
  `Test tap count: 1`.
- **Browser runtime:** A headless desktop WebGPU browser at DPR 1 displayed
  the initial Web Showcase and Touch Input screens. The starter displayed
  `hello λ` after a trusted browser text event, **Option 2** after mouse
  selection in the Halcyon popup, and `Test tap count: 1` after one click.

These observations cover the tested desktop setup. Physical mobile input,
the system picker, and browser 3D have separate verification paths.

### Separate source-distribution build qualification (2026-11-24)

The four literal starter file blocks were built from an isolated copy of
the prepared Halcyon 0.270.2-beta public source set, based on original
revision `51beb5c3e5a1c86b3cc7b75e1c94cb4b4c9f6c71` and the selected source
candidate bytes. The copy excluded private repository metadata, configuration,
and internal development materials. The standalone application's manifest
owned both dependency patches, and Cargo resolved its own lockfile.

- Native Apple Silicon macOS starter check and executable linking: passed.
- Locked WASM starter library build and matching `wasm-bindgen` 0.2.127
  Web export: passed.
- Locked `x86_64-pc-windows-msvc` starter check: passed. This establishes
  cross-target compilation, not Windows linking or native execution.
- Dependency resolution: corrected `winit` 0.30.12 and `wgpu-hal` 30.0.2
  selected from the isolated source tree, with one Winit, one wgpu-hal,
  and one wgpu/Naga 30.0.2 family. The Windows DX12 dependencies of
  wgpu-hal and gpu-allocator 0.28.0 select the same `windows` 0.62.0.

This is a separate build qualification, not an advancement of the original
runtime verification pin. No new native or browser interaction observation
is implied by these builds.

### Release qualification (2026-11-24)

The prepared Halcyon 0.270.3-beta source distribution was qualified using
the same standalone application and corrected dependency sources.
The native executable, WebAssembly library, and matching Web export built
successfully. Source-tree native examples and Web examples also built.

The Apple Silicon macOS run produced its first window and a successor
frame, and an AppKit-routed Button event incremented the visible counter.
Native text input was not exercised in that run. The browser run produced
its first visible frame, accepted trusted input of `hello λ`, selected
**Option 2**, and incremented the Button counter to 1. No page or GPU errors
were observed in that run. These results do not establish physical device
input or runtime acceptance on other platforms.

The earlier Windows cross-target result is retained at its 0.270.2-beta
basis; the release qualification did not repeat native Windows validation.
