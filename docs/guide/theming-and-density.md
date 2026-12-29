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
  - SPEC-HAL-425E
---

# Theme and density

The current stock instrument surfaces use the same desktop design in Light and
Dark. Gauge tracks and ordinary progress use neutral ink; plot, timeline and log
chrome uses the data well, seams and secondary captions. Explicit gauge zones,
series colors, ANSI spans and instance appearances retain their own meaning.
`Theme.colors.gauge` and `Theme.colors.plot` configure their own families.
Progress and busy indicators retain authored accent channels and track surfaces
from `colors.surfaces.content`. Sparkline's series color wins over its authored
primary accent fallback. A gauge-only recolor affects none of those consumers.

Compact status badges use an 18px minimum height, 6px horizontal padding and an
11px SemiBold caption. Dense readout labels use one point below the density's
body size; values use the body size in Medium. Larger actual content still has
to fit. The [compact readout owner](../../src/widgets/readout/compact.rs) retains
explicit `ReadoutAppearance` values and a common measured baseline.

Choose an application theme with `Theme`, then pass it to
`AppConfig::with_theme`. Start with a stock light or dark configuration;
choose a density explicitly when the application's layout calls for one.

The toolbar exercise and the [live-theme section](#change-a-running-applications-theme)
have separate source pins and verification scopes. For the original theme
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

An ordinary App opens in Halcyon Dark. Leave the theme unset to use it.
Passing `Theme::dark()` selects the same stock regular recipe. To start in Light, pass
`Theme::light()` to `AppConfig::with_theme`. An explicit product theme or
system-following choice still controls the application's appearance.

The `0.307.0-beta` stock desktop recipe uses neutral workspace,
panel and field surfaces. Standard Buttons have a fine upper highlight at
rest and an inset shade when pressed. A selected segment has a neutral bottom
bar. Slider tracks have a neutral extent and rectangular thumbs within the
existing hit targets. Eligible keyboard focus uses a cyan outline, while
Capture uses a separate neutral cue. A standalone stock SpinBox
keeps its value and editor right-aligned beside one trailing stepper.
The upper half increments and the lower half decrements.
Field captions use secondary ink.
Selecting `SdfV3` explicitly still requests the existing optical profiles.
See the [Halcyon Dark amendment](../specs/SPEC-HAL-012-Theming.md#halcyon-dark--stock-desktop-presentation-2026-12-29).

Light and Dark share this geometry, IBM Plex typography and paint structure;
the palette changes ink alone. Light selected through System has the same
design. A same-density palette change preserves the mounted controls, text
geometry, editor draft, caret, selection and scroll. Authored styles and
explicit material requests keep their precedence. See the
[shared desktop contract](../specs/SPEC-HAL-012-Theming.md#halcyon-light--the-shared-desktop-design-2026-12-29).

A regular stock toolbar uses 8 logical pixels of main-axis inset and 5
on the cross axis. A row of ordinary 26-pixel controls measures 36 pixels
before parent constraints. The tab strip reserves 28 pixels at Regular,
24 at Compact and 32 at Comfortable, growing to fit larger content.
An ordinary stock `form_field` uses a 4-pixel gap and 12-pixel caption
and message roles. Explicit spacing and message sizes still apply.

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

In both stock palettes these nominal sizes are in logical pixels. Content and
explicit metrics can require a larger allocation.

| Density | Control height | Data row height | Text size | Row gap | Pane padding |
| --- | ---: | ---: | ---: | ---: | ---: |
| Compact | 22 | 20 | 12 | 4 | 8 |
| Regular | 26 | 24 | 13 | 6 | 12 |
| Comfortable | 30 | 28 | 14 | 8 | 16 |

With stock geometry and typography, these control heights include the
vertical padding reserve. Controls grow when their measured content needs
more room. Explicit padding and typography retain their additive sizing.
See the [stock Dark control fit rule](../specs/SPEC-HAL-012-Theming.md#stock-dark-control-height-and-font-fit-2026-12-29).

`Intermediate30` remains a separate recipe in both palettes.
`Theme::set_density` rebuilds geometry and spacing. It also updates each
stock typography metric that still matches the previous
stock recipe. Divergent typography values and the selected Button material
remain in effect. Publish the changed theme through the application context
to apply it to a running application. See [the Theme owner](../../src/core/theme.rs)
and [its shared desktop inputs](../../src/core/theme/graphite.rs).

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

The most recent explicit appearance request takes precedence over the
stored material preference. Requests include prepared appearance,
inline chrome, toolbar chrome and an ordinary action tone. An explicit material withdrawal through
`request_sdf_material(None)` excludes inherited material until
`use_theme_material()` restores it. Selection still goes through the
existing resource, target and readiness checks. A requested material is not
proof that a target has admitted and rendered it.

The fallible `Button::set_appearance` is a separate prepared-appearance
interface. Its error result belongs to that operation. Do not treat it as an
unrestricted skin parser or replace the Button's input behavior to obtain
different chrome.

Use an ordinary action tone where an action needs emphasis.

```rust
use halcyon::prelude::{Button, ButtonTone};

let save = Button::with_text("Save").with_tone(ButtonTone::Primary);
let remove = Button::with_text("Remove").with_tone(ButtonTone::Destructive);
let confirm = Button::with_text("Delete permanently").with_tone(ButtonTone::Danger);
```

`set_tone` replaces the request and reports whether it changed. Ordinary
Update publishes the appearance. `use_default_appearance` restores the
ordinary appearance and its stored material preference. On a `Dialog`,
use `with_button_tone("delete", ButtonTone::Danger)?` for one configured
action key. The key must identify exactly one Button. Default and cancel
flags and destructive heading emphasis keep their own meaning.

[Button](../../src/widgets/button.rs) ·
[Dialog](../../src/widgets/dialog.rs) ·
[Action appearance and desktop chrome](../specs/SPEC-HAL-012-Theming.md#action-appearance-and-desktop-chrome-2026-12-29).

## Change a running application's theme

This section describes the native `0.299.0-beta` source checkout with
default features at `8b14b7b082c7388b100d817e428c66f71a39a696`,
reviewed on 2026-12-29.

| Your choice | Public operation |
| --- | --- |
| Start with a chosen appearance | Pass a complete Theme to `AppConfig::with_theme`. Leaving it unset uses stock graphite Dark. |
| Select an explicit theme while running | Call `AppContext::set_theme` or its `ScreenContext::set_theme` delegate from the ordinary update or action path. |
| Follow System while running | Call `AppContext::follow_system_theme(light, dark)` with two complete application-authored themes. |

The [TODO theme-selection match](../../examples/todo/screens/home.rs#L528-L532)
shows all three menu choices. Light and Dark call `set_theme`;
System calls `follow_system_theme`.

System selects a supplied slot using the latest primary-window scheme
observation. If none is known, it uses the current theme's Light/Dark class
until an observation arrives. Unknown remains unknown.
Calling `set_theme` exits System following and retains the last observation.
The app continues recording observations during explicit selection.
Use `is_system_theme()` to distinguish the policy from the visible palette.

Both live setters mark the selection pending, including an equal
replacement, and attempt a wake if an attached waker exists. Neither returns
the wake outcome or confirms immediate rendering. Request changes through
these setters. Leave `take_theme_changed` to the runtime, since reading it
consumes the pending flag.

The ordinary App frame path and UI worker share `publish_pending_theme`.
Each consumes the pending selection once at its normal pre-layout cutoff.
It compares the final requested Theme with the last published Theme using
exact equality of the complete value, including colors, geometry,
typography, density and material policy. An equal result adds no
theme-caused layout, paint or composition work. Idle frames without a
pending selection perform no full-theme comparison or traversal.

| If a switch seems ineffective | What to check |
| --- | --- |
| Published Dark, then Light → the same Dark before publication | The final value equals the published one, so there is no theme-caused invalidation. |
| Light is published in one frame, then Dark is requested for a later frame | Each actual change reaches publication separately. |
| Following System, then explicitly selecting the currently published Theme | Following ends even though the appearance can stay identical. |

A changed Theme invalidates paint and composition across the existing
subtree. Layout stays conservative for each widget unless its
`theme_change_requires_layout` guarantee proves its own layout inputs
unaffected. Children, ancestors, changed constraints and other dirty work
retain their independent requirements. Mounted widgets stay installed.
A color change alone cannot establish that layout is unaffected.

`Theme::toggle` changes a local value to the opposite stock Light/Dark
palette. It preserves geometry, typography, density, material and authored
cue metrics. Only colors that still match the old stock palette follow the
new palette; divergent authored colors remain. Submit the changed value
through the context setter, or select a complete authored theme.

The following links locate the implementation owners at this section's revision.

- [AppConfig::with_theme](../../src/core/app.rs#L9789) selects startup appearance.
  [AppContext's live setters and publication](../../src/core/app.rs#L8740-L8837)
  own selection, following and comparison. The
  [ScreenContext delegate](../../src/core/app.rs#L9299) uses the same setter.
- The [App frame path](../../src/core/app/run.rs#L2383) and
  [UI worker](../../src/core/app/ui_loop.rs#L704) call that publication owner.
- [WidgetTree::invalidate_theme](../../src/core/widget_tree.rs#L4287-L4315)
  applies subtree paint/composition and qualified local layout requirements.
  The [Widget default](../../src/core/widget/mod.rs#L3700) requires layout.
  [Theme::toggle](../../src/core/theme.rs) changes stock ink while retaining metric inputs.

The governing boundaries are [HAL-012](../specs/SPEC-HAL-012-Theming.md)
§§5, 8 and 13, [HAL-018 §20](../specs/SPEC-HAL-018-App-Framework.md#20-app-local-system-color-scheme-following-2026-12-02)
and [scoped HAL-425E](../specs/SPEC-HAL-425E-Live-Theme-Publication-and-Layout-Invalidation.md#1-scope).

From the repository root, `cargo test -p halcyon-rs hal425e_` checks the
native default-feature path without opening an app.
The [round-trip test](../../src/core/app/hal425e_theme_tests.rs#L157),
`hal425e_equal_and_round_trip_selection_preserve_all_retained_work`, and the
[qualified-layout test](../../src/core/app/hal425e_theme_tests.rs#L240),
`hal425e_qualified_color_paint_and_real_metrics_use_existing_layout_owner`,
cover equal requests, retained reuse, actual paint changes and layout
requirements. The prior graphite qualification at
`76c55cb6a315c1ef6f6007f0320d9720e7474858` passed nine tests on 2026-12-28.
That state/retained-output evidence is separate from the historical
startup-window observations below. This section adds source and link
review, with no new test run or UI observation.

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
| Live theme publication retains mounts and skips theme work for equal final values | **binding**: HAL-012 §§5, 8 and 13, HAL-018 §20 and scoped HAL-425E | **implemented** at the live section's pin: shared `publish_pending_theme` compares complete values. `WidgetTree::invalidate_theme` repaints the subtree and requests layout conservatively unless each owner qualifies preservation. |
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
