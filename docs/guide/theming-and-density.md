---
doc-id: halcyon-guide-theming
class: first-class
authority: explanatory-non-binding
halcyon-revision: 870160ac68c2703bd0c02f254fab45886714de79
verified-at: 2026-12-05
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-012
  - SPEC-HAL-018
  - SPEC-HAL-309
  - SPEC-HAL-406
  - SPEC-HAL-408
  - SPEC-HAL-410
---

# Theme and density

Choose an application theme with `Theme`, then pass it to
`AppConfig::with_theme`. Start with a stock light or dark configuration;
choose a density explicitly when the application's layout calls for one.

This guide targets the source revision recorded in its metadata. Use the
separate path-dependency application setup in
[Getting Started](getting-started.md#current-source-your-first-native-application)
for the complete `Screen::mount` program below.

## A complete application

Replace that application's `src/main.rs` with this program:

```rust
use halcyon::core::app::{App, AppConfig, Screen, ScreenFrameContext};
use halcyon::core::composition::{flex, widget};
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::theme::{DensityMode, Theme};
use halcyon::prelude::{Button, Flex, Label};

fn main() {
    let theme = Theme::light_with_density(DensityMode::Regular);
    let config = AppConfig::new("Theme and density")
        .with_size(640.0, 280.0)
        .with_theme(theme);
    App::new(config).run(AppearanceScreen { rebuild: true });
}

struct AppearanceScreen {
    rebuild: bool,
}

impl Screen for AppearanceScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(flex(
            Flex::column()
                .with_padding(EdgeInsets::all(24.0))
                .with_spacing(12.0),
            (
                widget(Label::new("Theme and density"))
                    .with_flex(FlexParams::fixed(24.0)),
                widget(Button::with_text("Sample button"))
                    .with_flex(FlexParams::fixed(40.0)),
                widget(Label::new("Change the Theme constructor, then run again."))
                    .with_flex(FlexParams::fixed(24.0)),
            ),
        ))
        .expect("AppearanceScreen constructs one valid root");
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
```

Run it from the separate application directory:

```sh
cargo run --locked --bin halcyon-counter
```

The two Labels and the sample Button use the selected theme. The Button shows
ordinary control appearance and has no application callback. The Screen builds
one Flex root; WidgetTree owns the mounted controls.

Change only `Theme::light_with_density(DensityMode::Regular)` to
`Theme::dark_with_density(DensityMode::Regular)`, then run the same command
again. This changes the application configuration through its public startup
API. No renderer access or replacement widget painter is needed.

The example deliberately gives its three rows fixed heights of 24, 40 and 24
logical units. Those are application layout constraints. Selecting another
density does not replace these allocations or scale the entire window.

## Theme defaults and density

| Selection | Current result |
| --- | --- |
| `Theme::default()` | Light theme, Regular density. |
| `Theme::light()` | Light theme, Regular density. |
| `Theme::dark()` | Dark theme, Regular density. |
| `Theme::light_with_density(density)` | Light theme with the supplied density. |
| `Theme::dark_with_density(density)` | Dark theme with the supplied density. |
| `DensityMode::default()` | `Regular`. |

The current enum has four variants: `Compact`, `Regular`, `Comfortable`
and `Intermediate30`. A density selects a control/layout recipe; it is not
a global geometric scale or a guarantee that every control has one common
height.

`Theme::set_density` updates the density field and recomputes `geometry`,
`spacing` and `list_geom` through their existing recipes. It uses the
theme's typography and preserves the other configuration fields, including
Button material policy. Changing a local Theme value alone does not publish
that value to an already running application.

Sources: [DensityMode and Theme](../../src/core/theme.rs), including
`DensityMode` at line 50, stock constructors at lines 3435–3490,
`set_density` at line 3510 and `Default for Theme` at line 3686.
These locations refer to the recorded source revision, not a claim that the
line numbers remain stable after later edits.

## What the Theme contains

The existing Theme is a set of typed configuration fields owned by the
application.

| Concern | Current fields |
| --- | --- |
| Selected recipe | `density`, `button_material_policy` |
| Control and text metrics | `geometry`, `typography` |
| Content and surface colors | `colors` |
| Interaction presentation defaults | `interaction`, `styles` |
| Spacing and shape values | `spacing`, `padding`, `borders`, `radii` |
| Specialized geometry | `scrollbar_geom`, `list_geom` |
| Other appearance defaults | `shadows`, `focus_ring`, `tooltip` |

Read the actual field types and values in
[Theme](../../src/core/theme.rs), starting at line 2253. The light/dark flag
is private and exposed through `is_dark()`. A field's presence does not
establish that every widget consumes it or that a whole skin contract is
implemented.

For text, use the admitted typography APIs described in
[Text and typography](text-and-typography.md). Text style validation, font
admission and later family resolution have distinct owners. A typography
value is not a component surface material or input-routing policy.

## Choose a component's appearance through its own API

Ordinary controls already consume their theme and framework state. A custom
appearance must use the particular component's admitted interface; similarly
named fields on different controls are not proof of interchangeable support.

Button has a theme-level `ButtonMaterialPolicy` with `Standard` and
`SdfV3` choices. The stock Theme constructors select `Standard`.
Explicitly selecting `SdfV3` requests the existing LightV3 or DarkV3 family
according to the selected theme; density does not select that family.

The Button selection order is prepared appearance, then an explicit instance
material override, then the theme policy. An explicit withdrawal through
`request_sdf_material(None)` excludes inherited material until
`use_theme_material()` restores it. Selection still goes through the
existing resource, target and readiness checks. A requested material is not
proof that a target has admitted and rendered it.

The fallible `Button::set_appearance` is a separate prepared-appearance
interface. Its error result belongs to that operation. Do not treat it as an
unrestricted skin parser or replace the Button's input behavior to obtain
different chrome.

Sources: [Button](../../src/widgets/button.rs), `set_appearance` at line 772,
`request_sdf_material` at line 835 and `use_theme_material` at line 848;
the adopted scoped
[theme-selected material contract](../specs/SPEC-HAL-012-Theming.md#explicit-theme-selected-button-material-2026-11-22).
This guide does not qualify every material, target or decorative capability.

## Change a running application's theme

`AppConfig::with_theme` selects the startup configuration.
`AppContext::set_theme` replaces the application's selected Theme and raises
the existing change notification. `ScreenContext::set_theme` delegates to
that operation. Use the application's ordinary update or action path.

The existing App frame path or UI worker consumes that notification before
layout, takes the new theme for the frame and marks the existing root
subtree dirty for layout, paint and composition. It retains the mounted
nodes and does not itself request a Screen rebuild. An application does not
need to copy the engine loop to propagate a theme. The setter raises the
notification even for an equal replacement and does not itself wake the
loop; this is not a promise of immediate output or a minimal paint-only
update.

Calling `set_theme` also exits the following policy established by
`AppContext::follow_system_theme(light, dark)`. That following operation
holds two complete application-authored themes and selects from them using
the observed primary-window scheme. Supplying a manual replacement clears
the pair while retaining the last scheme observation. Startup
`AppConfig::with_theme` simply supplies one theme; it does not enable this
following policy.

`Theme::toggle` changes a local Theme value. It replaces that value with the
opposite stock light/dark configuration and preserves **density and Button
material policy only**. Custom palette values, typography and other
customizations are not merged into the opposite stock theme. An application
with its own light and dark configurations should select its intended
complete configuration explicitly, then publish it through the context.

The accepted contract keeps widget identity, input, focus, capture,
selection and domain state with their existing owners. It requires
invalidation according to the actual dependency change. The current broad
subtree invalidation described above does not establish a dependency-minimal
implementation of the complete contract.

Sources at the recorded revision:

- [AppConfig and AppContext](../../src/core/app.rs):
  `with_theme` at line 9860, `set_theme` at line 8485,
  `follow_system_theme` at line 8493 and `take_theme_changed` at line 8538;
  `ScreenContext::set_theme` at line 8928.
- [Ordinary App frame path](../../src/core/app/run.rs), notification
  consumption at line 2195; [UI worker](../../src/core/app/ui_loop.rs),
  corresponding consumption at line 799.
- [WidgetTree](../../src/core/widget_tree.rs),
  `mark_subtree_dirty` at line 3926; [Theme](../../src/core/theme.rs),
  `toggle` at line 3498.
- [HAL-012 §§5, 8 and 13](../specs/SPEC-HAL-012-Theming.md) for the governing
  configuration, phase and ownership contract.

## Configuration authority and implementation evidence

[HAL-012](../specs/SPEC-HAL-012-Theming.md) is **Adopted / Binding**, adopted
on October 3, 2026. Its declared implementation status says the complete
contract is not yet implemented. Existing fields, a working example or an
individual material do not establish whole-contract conformance.

The proposed paired HAL-363/364 amendments retain their separately declared
status. They are not adopted by this guide. Earlier explanatory references
to the superseded Draft “Theming 2.0” are not current architecture.

| Claim | Authority | Implementation evidence |
| --- | --- | --- |
| Application-owned startup and replacement configuration | **binding**: HAL-012 §§1, 5 and 8; existing HAL-002 owner boundaries | **implemented** for the described constructors and App configuration methods, at the exact source locators above. |
| Stock light/dark and explicit density selection | **binding**: selected configuration under HAL-012 | **implemented**: current `DensityMode`, Theme constructors and `set_density`; density does not override explicit application allocations. |
| Theme-selected Button material policy and admission seam | **binding**: HAL-012's adopted scoped extension of November 22, 2026 | **implemented** for the described Theme field and Button selection interface; complete target/rendering qualification is outside this guide. |
| Runtime replacement retains mounted nodes and invalidates their layout, paint and composition | **binding**: HAL-012 §§5, 8 and 13; existing retained invalidation authority | **implemented**: current `AppContext::set_theme`, App/UI-worker notification consumption and `WidgetTree::mark_subtree_dirty`, located above. This is broad subtree invalidation. |
| Complete HAL-012 conformance | **binding**: adopted contract and explicit conformance requirements in §18 | **unknown** from this guide's bounded review. HAL-012 declares the complete contract not yet implemented; no whole-contract completion is claimed. |

## Consumer qualification

The complete Light/Regular program above and the sole constructor change to
Dark/Regular were built and run at the source revision in this guide's
metadata on December 5, 2026. Qualification used macOS 27.2 on
`aarch64-apple-darwin`, with Cargo and rustc 1.100.1.

The separate application had its own workspace, lockfile and target
directory, one direct canonical Halcyon path dependency, and Halcyon's normal
`default` features without `test-harness`. Its exclusive immediate-child
directory was named `halcyon-theming-qualification` instead of the setup's
`halcyon-counter`; the package name, `path = ".."`, program bytes and Cargo
commands were unchanged. Lockfile generation, locked metadata, both locked
builds and both ordinary `cargo run --locked --bin halcyon-counter` runs
succeeded. The same lockfile served both variants.

Each unmodified program visibly showed both complete Label captions and
the sample Button under its selected theme, then closed normally with exit
status 0. No observer Screen, extra callback or feature gate was added.
The original whole-window captures were 1280 × 624 pixels; the program
requests 640 × 280 logical content units. Native window decorations remain
host-owned. No separate backing-scale or content-rectangle measurement was
made.

These runs qualify static startup appearance at Regular density. Runtime
theme replacement, system following, other densities and materials are
described from the source owners above, but were not exercised in these
runs. Web, other operating systems, performance, physical input or scanout,
and subjective visual acceptance are outside this qualification.
