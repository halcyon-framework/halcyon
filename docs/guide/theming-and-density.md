---
doc-id: halcyon-guide-theming
class: first-class
authority: explanatory-non-binding
halcyon-revision: 870160ac68c2703bd0c02f254fab45886714de79
verified-at: 2026-12-05
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-011
  - SPEC-HAL-012
  - SPEC-HAL-018
  - SPEC-HAL-309
  - SPEC-HAL-405
  - SPEC-HAL-406
  - SPEC-HAL-408
  - SPEC-HAL-410
  - SPEC-HAL-420
---

# Theme and density

Choose an application theme with `Theme`, then pass it to
`AppConfig::with_theme`. Start with a stock light or dark configuration;
choose a density explicitly when the application's layout calls for one.

The toolbar exercise has its own source pin. For the original theme
program at the revision in the metadata, use the separate project in
[Getting Started](getting-started.md#current-source-your-first-native-application)
with the indicated revision.

## Why does a toolbar button look different?

Use the native `0.292.0-beta` checkout at
`b6945ecbf40837cd08723d8a7588f087657851c2` with default features.

Run the [button appearance example](../../examples/button_appearance.rs).
Look for the row containing **Add item**, **Refresh**, **Filters** and
**Remove item**.

~~~sh
cargo run --locked --example button_appearance
~~~

All four are ordinary `Button` instances. `Toolbar` owns the band,
boundaries and arrangement of its children. The author of each button
chooses its appearance. This lets a primary command carry more visual
weight than the surrounding controls without changing how it activates.

### Where does SDF fit?

A signed distance field (SDF) is one way of rendering the button's
material. It does not define a separate interactive control. In the
example, [the builder](../../examples/button_appearance.rs#L161-L173)
first attaches an action. Its final expression is the following.

~~~rust
match tone {
    Some(tone) => button.with_toolbar_chrome(tone).with_focus_cue_modality(FocusCueModality::KeyboardOnly),
    None => button,
}
~~~

**Add item** takes the `None` branch. It keeps the ordinary material
policy. The example uses `Theme::default()`, so being the primary
action does not by itself select `SdfV3`. **Refresh** takes the
neutral quiet appearance. An enabled **Remove item** uses destructive
ink even at rest. Its tone describes appearance. The application still
decides when removal is legal.

Try this in a copy of the example. In `main` replace
`let theme = Theme::default();` with the following two lines before
the screen is constructed.

~~~rust
let mut theme = Theme::default();
theme.button_material_policy = halcyon::core::appearance::ButtonMaterialPolicy::SdfV3;
~~~

Rebuild and compare the ordinary buttons with Refresh. An ordinary
button can now request the theme's SDF material, subject to resource
and target admission. An installed toolbar appearance supplies its
own paint values and suppresses material publication. The preference
survives. `use_default_appearance` returns the button to ordinary
selection. `with_inline_chrome` is a separate choice for tight inline
controls. Toolbar chrome keeps ordinary button metrics and explicit
padding. These appearances replace one another.

### Test a mode, a press and a disabled command

1. Hold the pointer down on **Filters**. Release inside, then move away.
   The summary changes to `Filters: on`. Its accent perimeter remains.
   A press is temporary. The filter mode belongs to the screen.
2. Activate **Refresh**. The refresh count changes while the filter
   mode stays on. Press Filters again to turn it off.
3. Starting with three items, remove all three. At zero the screen
   requests that Remove item be disabled. Add one item and check it
   again. Try keyboard focus separately from pointer hover.
4. Narrow the window. This example explicitly asks for
   `ToolbarOverflow::Wrap`. No command silently turns into an overflow
   menu item. Decide separately which commands your application exposes.

The [initial selection](../../examples/button_appearance.rs#L245-L260)
and [subsequent updates](../../examples/button_appearance.rs#L400-L422)
supply the same `ProductSelectionFact` owner. The callback queues an
action. `AppearanceDemo::update` changes the mode and projects it back.
`set_toolbar_chrome` returns whether the **request** changed. Ordinary
widget update resolves that request. It sends no click, requests no
frame and supplies no evidence of presentation.

Keyboard-only cues are an explicit choice in this builder. The
[theme](../../src/core/theme.rs#L3621-L3694) keeps focus independent
from destructive ink. A disabled control paints without a box. Disabling
a selected button does not erase the mode. Reenable it to see the
current selection again.

Run `cargo test --locked --lib button_toolbar_chrome_` to check metrics,
material replacement, selection, disablement, destructive tone and
focus. The example built, and the SDF edit also passed a separate compile
check. The desktop walkthrough is manual. The [HAL-405 toolbar amendment](../specs/SPEC-HAL-405-Toolbar-and-Tool-Groups.md#15-explicit-quiet-button-chrome-in-toolbars---2026-12-25)
is binding. The example and tests exercise the implemented scope.
The earlier theme guide below retains its original source revision.

## A complete application

In the [separate application](getting-started.md#create-a-separate-cargo-application),
replace `src/main.rs` with the following program.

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

Starting with the `0.299.0-beta` source checkout, an ordinary App opens in
graphite Dark. Leave the theme unset to use it. To start in Light, pass
`Theme::light()` to `AppConfig::with_theme`. An explicit product theme or
system-following choice still controls the application's appearance.

Dark uses flat value wells, raised controls and section headers with narrow
directional edges. Steel blue distinguishes values and keyboard cues.
Standard Buttons use this material directly. Selecting `SdfV3` explicitly
still requests the existing optical profiles. See the [stock Dark
amendment](../specs/SPEC-HAL-012-Theming.md#stock-graphite-dark-defaults-2026-12-28).

In stock Dark, silver thumbs stand out against the track. A light upper
edge marks the parts you press, while the value well has a dark upper
edge and a lighter lower lip. Field captions use secondary text so the
value is easier to pick out.

For a separate caption, import `LabelColorRole` from
`halcyon::widgets::label` and use
`Label::new("Target node").with_color_role(LabelColorRole::Secondary)`.
A plain Label uses `Primary`. Use `Muted` for quieter information. These
[color roles](../specs/SPEC-HAL-011-Tier1-Widgets.md#theme-relative-label-color-roles-2026-12-28)
follow the current theme in both Light and Dark. A literal `with_color`
override wins in either builder order. The role leaves text size and
layout unchanged. See [the input controls](../../examples/showcase/tab_inputs.rs)
for captions alongside actual values.

| Selection | Current result |
| --- | --- |
| `Theme::default()` | Dark theme, Regular density, Standard Button material. |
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

The following results describe the earlier default at the pinned revision.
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
