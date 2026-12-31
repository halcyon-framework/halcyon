---
doc-id: halcyon-guide-text
class: first-class
authority: explanatory-non-binding
halcyon-revision: 55494f082ce85c31d2f002aab3f0e6feb53b62d7
verified-at: 2026-12-05
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-018
  - SPEC-HAL-029
  - SPEC-HAL-047
  - SPEC-HAL-048
  - SPEC-HAL-049
  - SPEC-HAL-051
  - SPEC-HAL-065
  - SPEC-HAL-066
  - SPEC-HAL-085A
  - SPEC-HAL-265
  - SPEC-HAL-309
  - SPEC-HAL-354
  - SPEC-HAL-360
  - SPEC-HAL-406
  - SPEC-HAL-408
  - SPEC-HAL-410
  - SPEC-HAL-424
---

# Text and typography

Stock single-line controls and tooltips use
`TypographySpec::default().baseline_offset == -1.0` logical pixels on every
target. Apply this signed glyph-origin adjustment once through
[`compute_control_text_baseline_y`](../../src/core/text_engine.rs).
Explicit offsets, including zero, keep their exact meaning. The stock editor's
selection and caret remain on the control axis; the optical glyph adjustment
does not shift their marks. Placeholder alpha is the configured
`TypographySpec::placeholder_opacity` applied to muted ink, without a separate
opacity override in the editor.

Use `Label` for a caption and `TextBlock` for a wrapping paragraph. They use
the application's text engine and admitted fonts. An ordinary application
does not need to construct a rasterizer, manage the glyph atlas, or obtain
the renderer to display text.

The typography examples and historical native runs use the revision in
the metadata. The pixel and icon exercises use separate source checkouts.
The amended startup program uses `0.301.0-beta` source at
`25ba9957fabb50f4fabe0b8d05c9cf370786db2b`, reviewed on 2026-12-29.
Its current qualification is an offline compile check in a separate native
consumer. Use the current-source application setup in
[Getting Started](getting-started.md#current-source-your-first-native-application).
The published `0.274.0-beta` package does not provide the typed startup-error entry.

## A complete screen with a heading and paragraph

The heading requests Medium through default-family selection at 24 logical pixels.
The paragraph uses 18 logical pixels and wraps at its allocated width.
Both retain their widget/theme text colors. `TextStyle::color` is not a
replacement for `Label::with_color` or Button appearance.

In the separate Cargo application created by Getting Started, replace
`src/main.rs` with this complete program:

```rust
use halcyon::core::app::{App, AppConfig, Screen, ScreenFrameContext};
use halcyon::core::composition::{flex, widget};
use halcyon::core::layout::{EdgeInsets, FlexParams};
use halcyon::core::paragraph::TextStyle;
use halcyon::platform::font_manager::FontWeight;
use halcyon::prelude::{Flex, Label, TextBlock};

fn main() {
    let config = AppConfig::new("Typography").with_size(640.0, 320.0);
    App::new(config).run(TypographyScreen { rebuild: true });
}

struct TypographyScreen {
    rebuild: bool,
}

impl Screen for TypographyScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let title_style = TextStyle::new()
            .with_size(24.0)
            .with_weight(FontWeight::Medium);
        let title = Label::new("Experiment summary")
            .with_typography(title_style)
            .expect("constant title typography is valid");
        let body = TextBlock::new(
            "A Label displays the heading. This TextBlock wraps the description \
             within its allocated width. Resize the window to see the lines change.\n\n\
             The Screen constructs these widgets; WidgetTree owns them after mounting.",
        )
        .with_size(18.0);

        cx.mount(flex(
            Flex::column()
                .with_padding(EdgeInsets::all(24.0))
                .with_spacing(12.0),
            (
                widget(title).with_flex(FlexParams::fixed(36.0)),
                widget(body).with_flex(FlexParams::fixed(180.0)),
            ),
        ))
        .expect("TypographyScreen constructs one valid root");
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
```

Run the application with its existing manifest and lockfile:

```sh
cargo run --locked --bin halcyon-counter
```

`mount` installs one Flex root. `WidgetTree` owns the title and paragraph
after installation; this Screen keeps only its rebuild flag. No widget
handle is needed because the program does not change their content.
To make a small change, replace the heading's `.with_size(24.0)` with
`.with_size(30.0)` and run the same command again. The heading becomes
larger; the paragraph retains its independently chosen 18-pixel size.

The two `expect` calls check programmer-owned constants and a fixed
composition recipe. They are not a policy for handling user-supplied
typography or font files.

The example reserves 36 logical pixels for the heading and 180 for the
paragraph. It demonstrates wrapping within a fixed allocation; a very narrow
or short window can clip content. It does not provide scrolling or a minimum
window-size policy.

For mutable text, follow the retained handle and update flow in
[Getting Started](getting-started.md#mount-and-settle). A typography
change can affect layout, not just color.

## Choose and change typography

Import `TextStyle` from `halcyon::core::paragraph` and `FontWeight` from
`halcyon::platform::font_manager`. The prelude exports the ordinary
widgets, but not the complete font API.

| Task | Existing public API and behavior |
| --- | --- |
| Set a Label's size or color | `Label::with_size` and `Label::with_color`; absent overrides use the theme. An explicit typography request supplies its own size. |
| Request family, size, weight or italic | `TextStyle::new().with_family(...).with_size(...).with_weight(...).with_italic(...)`. Family and weight describe a request; the actual admitted face is resolved later. |
| Add space between shaped clusters | `TextStyle::with_cluster_gap` returns `Result<TextStyle, TextInputError>`. The gap must be finite and nonnegative. It does not insert characters or add a trailing gap. |
| Apply a Label request while constructing it | `Label::with_typography` returns `Result<Label, TextInputError>`. It validates the style; it does not prove that a named font is admitted. |
| Replace a mounted Label request | `Label::set_typography` takes `Option<TextStyle>` and an `UpdateContext`, and returns `Result<bool, TextInputError>`. A change invalidates layout; an equal request returns `false`; `None` restores the ordinary widget/theme path. Use the context supplied by the existing tree update operation. |
| Style a Button caption | Standalone text Buttons support the corresponding typography methods. A Button with a child receives that child's text projection and rejects its own nonempty typography request. Button appearance continues to own colors and padding. |
| Wrap and align a paragraph | `TextBlock::with_size`, `with_color`, `with_wrap` and `with_align`. `TextAlign` is exported by the prelude. `TextBlock` does not expose Label's `with_typography` method. |

If a size, gap or family comes from application input, handle the relevant
`Result` at that input's owner. Successful style validation and successful
font resolution are separate checks. In particular, a valid positive size
does not make an unavailable named face available. The fallible resolution
operation is `TextEngine::resolve_text_style`. Ordinary Label layout and
paint currently expect that resolution to succeed, so the constructor
alone does not provide a recoverable path for an unavailable family.

Stock Light and Dark UI roles use the same bundled IBM Plex bindings.
Ordinary copy uses Sans Regular.
Buttons, numeric values and column captions use Medium. Active emphasis
uses SemiBold, status-grid error values use Bold, and Console uses Mono
Regular. Native and web startup admit the same faces. The bindings govern
measurement and paint. Text editors keep the resolved face and cluster map for
selection and caret placement. The existing font paths cover text the stock
face cannot render. A palette switch alone does not change font metrics or
replace an editor. Explicit application styles retain their own font
selection, including an explicit empty `TextStyle` family.

The unstyled text engine still uses its existing default family. An upright
Medium request through the empty `TextStyle` family may use a genuine weight-500
Inter face when the primary family has no exact Medium face. Explicit
family requests retain their own resolution rules. Closest-weight
selection reports the actual resolved face; it does not synthesize weight
or pretend that a Regular face is Medium.

**Sources:** [Label](../../src/widgets/label.rs),
[Button](../../src/widgets/button.rs),
[TextBlock](../../src/widgets/text_block.rs),
[TextStyle](../../src/core/paragraph.rs), and
[font catalog resolution](../../src/platform/font_manager.rs).
The scoped typography and default Medium contracts are in
[HAL-048](../specs/SPEC-HAL-048-Text-Layout-Engine.md).

## Supply application fonts at startup

`AppConfig::with_font_assets` accepts `Vec<FontAsset>`. The public asset
type is `halcyon::platform::font_manager::FontAsset`; its fields are:

| Field | Type | Meaning |
| --- | --- | --- |
| `family_name` | `String` | Family metadata supplied for admission. |
| `weight` | `FontWeight` | Face weight metadata. |
| `italic` | `bool` | Whether the supplied face is italic. |
| `data` | `Arc<Vec<u8>>` | Owned font bytes shared with the admitted face backing. |

Supply real TTF/OTF bytes and truthful metadata in the configuration before
running the App. Loading those bytes from a file, an embedded resource or
another application-owned source is the application's responsibility.
A file-read error occurs before font admission and remains yours to handle.

The ordinary renderer admits the configured assets before entering,
mounting or measuring the Screen. You have already constructed the Rust
Screen value passed to `run`; successful font admission is required before
the framework activates it. Omitting assets preserves the normal bootstrap
fonts. This API does not provide live font replacement after rendering begins.

After admission, request an asset's family with `TextStyle::with_family`
and apply that request to a supporting text widget such as `Label`.
Registering a family makes it available; it does not change every widget's
family or replace the application's default binding.

### Handle a refused asset

`App::run_with_startup_error_handler` delivers the first returned startup
refusal through `halcyon::core::app::AppStartupError`.

| Variant | Original cause |
| --- | --- |
| `GpuInitialization(RendererInitError)` | A returned GPU initialization or surface-creation refusal. |
| `FontAdmission(TextInputError)` | A returned application-font admission refusal. |
| `WindowChrome(WindowChromeError)` | An unsupported window configuration or a failure to install retained window chrome. |

All three variants retain the returned error. `std::error::Error::source`
exposes that original cause. Font admission currently maps an unusable asset
to `TextInputError::FontUnavailable`; the error does not identify a file
path or an index within the supplied asset vector.

App checks window configuration before creating an event loop. It then
creates the GPU renderer, admits immutable application font assets, creates
the initial surface, and installs retained chrome before activating the
Screen. See the [configuration check](../../src/core/app/run.rs#L250-L253),
[renderer, font and surface setup](../../src/core/app/run.rs#L445-L453),
and [chrome installation](../../src/core/app/run.rs#L533-L534).

Choose the entry that matches the errors your application needs to present.

| App entry | Failure handling |
| --- | --- |
| `run` | The default diagnostic reports the first refusal from any of the three categories. |
| `run_with_startup_error_handler` | Your `FnOnce(AppStartupError)` callback receives the first returned failure once. It has no `Send` requirement. |
| `run_with_gpu_init_error_handler` | Your existing callback receives GPU errors only. Font and chrome refusals use their default diagnostics. |

Successful startup does not invoke an error callback. Native startup blocks
until refusal or ordinary application exit. Web schedules startup
asynchronously and returns immediately. For a refusal after bootstrap, the
Web continuation cleans up its canvas and overlay and initiates termination
before invoking the callback, without waiting for `LoopExiting`. An early
unsupported configuration has no event loop or canvas to remove. See the
[refusal delivery](../../src/core/app/run.rs#L334-L347) and
[bootstrap cleanup](../../src/platform/web/mod.rs#L210-L230).

By default, GPU and font refusals use error tracing when enabled and fall
back to native stderr or the browser console. The chrome branch calls error
tracing and also writes to native stderr or the browser console. A custom
startup handler owns its presentation. See the
[default diagnostics and GPU-only dispatch](../../src/core/app/run.rs#L112-L153).

Here is a second **complete native program**, using the same Cargo application
and manifest as the first example. Replace `src/main.rs` with it and run
the same `cargo run --locked --bin halcyon-counter` command.
Its empty bytes deliberately exercise font refusal; no external font file
is required:

```rust
use std::sync::Arc;

use halcyon::core::app::{App, AppConfig, AppStartupError, Screen, ScreenFrameContext};
use halcyon::core::composition::widget;
use halcyon::platform::font_manager::{FontAsset, FontWeight};
use halcyon::prelude::Label;

fn main() {
    // Deliberately invalid: this complete example demonstrates a refused asset.
    let invalid_font = FontAsset {
        family_name: "Invalid example font".to_owned(),
        weight: FontWeight::Regular,
        italic: false,
        data: Arc::new(Vec::new()),
    };
    let config = AppConfig::new("Font startup")
        .with_size(640.0, 320.0)
        .with_font_assets(vec![invalid_font]);

    App::new(config).run_with_startup_error_handler(
        StartupScreen { rebuild: true },
        |error| match error {
            AppStartupError::FontAdmission(cause) => {
                eprintln!("Application fonts were refused: {cause}");
            }
            AppStartupError::GpuInitialization(cause) => {
                eprintln!("Graphics initialization failed: {cause}");
            }
            AppStartupError::WindowChrome(cause) => {
                eprintln!("Window chrome unavailable: {cause}");
            }
        },
    );
}

struct StartupScreen {
    rebuild: bool,
}

impl Screen for StartupScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(widget(Label::new("Application started")))
            .expect("StartupScreen constructs one valid root");
    }

    fn mark_rebuild(&mut self) {
        self.rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.rebuild)
    }
}
```

If configuration and GPU creation succeed, the empty asset yields
`FontAdmission` before `StartupScreen` can mount. If either earlier step refuses,
the callback receives that first cause. Remove the
`.with_font_assets(vec![invalid_font])` call to run the same Screen with the
ordinary default fonts. On success, the heading comes from its real `Label`.

A refused startup drops the supplied Screen without calling its lifecycle,
mount, update or input methods. The existing startup owner retires any
partial native window and loading presentation. For a refusal after Web
bootstrap, the touch overlay is still detached. Successful runtime
installation is what attaches it.
A refusal leaves the normal runtime inactive. App does not retry admission
or silently discard the bad font. If an earlier asset
in the same vector was valid, its partial catalog is not published after a
later refusal.

This handler covers the three categories of returned startup refusal.
It does not turn an unavailable family requested later by a
widget, a missing glyph during rendering, or an arbitrary window/event-loop
failure into an `AppStartupError`. Handle input validation and later text
operations at their existing owners.

### Bootstrap and lookup

Font lookup during layout uses the already admitted immutable catalog.
A family string does not trigger an arbitrary OS font search. In the
ordinary source path, Windows attempts Segoe UI and Apple targets attempt
their system UI font. The current provider returns no system font on
other targets, which therefore use the bundled fallback. This provider
does not implement Linux fontconfig discovery.

Both bootstrap branches admit the genuine Medium and dedicated stock
caption faces. The embedded fallback constructor additionally registers
its bundled Regular, Bold, Italic and BoldItalic styles; successful
system-font bootstrap does not run that style loop. These are admitted
assets with actual identities, not synthetic emboldening or a general
variable-font API.

**Sources:** [App and AppConfig](../../src/core/app.rs),
[ordinary startup and its error adapters](../../src/core/app/run.rs),
[renderer bootstrap and admission](../../src/renderer/wgpu_renderer.rs),
[bootstrap font owner](../../src/platform/font_manager_text_engine.rs), and
[system font provider](../../src/platform/system_font_provider.rs).
[HAL-018 section 22](../specs/SPEC-HAL-018-App-Framework.md#22-application-font-admission-failure--binding-addition-2026-12-05)
and [HAL-048](../specs/SPEC-HAL-048-Text-Layout-Engine.md) govern this startup
boundary. Source wiring does not establish an OS runtime result for every target.

## How measurement, fallback and painting fit together

| Owner | Responsibility |
| --- | --- |
| Application and `FontManager` | Supply and admit immutable font bytes before use. |
| `FontFaceCatalog` and existing resolution policy | Resolve requests against admitted faces without carrying native font handles. |
| `TextEngine` and shared `TextShaper` | Produce metrics and shape complete text using the actual selected backing. The shared shaper calls rustybuzz. |
| Paragraph layout and its widget consumer | Paragraph layout breaks lines and preserves source ranges, visual order and each resolved face. TextBlock applies its requested line alignment when painting. |
| Logical scene | Carry text, producer-owned Z, style/effect values and immutable face binding. It does not retain glyph arrays or layout authority. |
| Renderer Compile and platform rasterizer | Reproduce the bound runs, realize glyph coverage and admit the complete required atlas working set before final lowering. |

The ordinary `BackendTextEngine::measure` calls the same internal shaping
path as `shape`. Do not assume measuring text avoids shaping because an
older trait comment says so. `font_metrics` provides content-independent
ascent, descent and line height. `TextEngine::draw` accepts a **top-left
origin**, not a baseline, and requires the producer's Z value.

The ordinary renderer selects CoreText on Apple targets, DirectWrite on
Windows, FreeType on other supported Unix targets and Glyphon on WASM.
These adapters rasterize using the same admitted bytes and identity as
the shaper; they are not alternate shaping authorities.

`TextBlock` uses catalog-based paragraph layout when its text engine
exposes a catalog. Its existing compatibility path uses the engine's
single shaper when no catalog is available. Registered fallback is bounded
by the faces already admitted. Painting a mixed-face line must preserve
its resolved runs rather than join the text and reshape it with the
primary face.

For a custom paragraph consumer, `ParagraphLayoutEngine::try_layout_with_catalog`
is the fallible public layout entry, and `shape_laid_out_run` reconstructs
one final run against the current engine. Preserve its original line
baseline and visual order. A `GlyphRun` contains ephemeral glyphs and
source-cluster geometry plus its binding; it is not application state or
a persistent scene representation.

**Sources:** [text engine contract](../../src/core/text_engine.rs),
[ordinary backend engine](../../src/platform/backend_text_engine.rs),
[shared shaper](../../src/core/text_shaper.rs),
[paragraph layout](../../src/core/paragraph.rs), and
[TextBlock](../../src/widgets/text_block.rs).
The relevant contracts are HAL-048, HAL-049, HAL-051 and HAL-354.

## Missing glyphs and atlas failures

Current text realization distinguishes three results:

| Result | Meaning |
| --- | --- |
| `Complete` | All requested text was prepared successfully. |
| `Degraded` | Otherwise valid ordinary text has missing clusters. The framework draws explicit geometric markers for those clusters and preserves the remaining surface. |
| `Unavailable` | Required realization failed, for example because shaping/backing is invalid, rasterization failed or atlas admission failed. That surface is not ready for ordinary output. |

Missing-cluster markers preserve source bytes, selection, clipboard,
advances and line breaks. They are neither substitute characters nor a
successful fallback-font claim. A degraded result is renderable but must
not be reported as complete.

Compile first gathers the surface's text demand, protects its required
working set during atlas admission, and only then finishes lowering.
Atlas identity includes the actual font, size, scale, glyph format and
horizontal subpixel phase. Phase quantization does not itself establish
LCD color antialiasing. Likewise, the existence of a `SubpixelRgb` format
does not establish an active background-aware LCD renderer. The current
[text](../../src/renderer/shaders/text.wgsl) and
[Metal text](../../src/renderer/shaders/text_macos.wgsl) shaders apply one
scalar glyph coverage to the requested foreground RGB and alpha. They do
not apply a different edge opacity to each color channel.

**Sources:** [text realization](../../src/renderer/text_realization.rs),
[glyph atlas](../../src/renderer/glyph_atlas.rs), and
[HAL-360](../specs/SPEC-HAL-360-Complete-Text-Realization.md), especially its
adopted missing-cluster containment section.

## Where do the pixels of a letter come from?

Use the native `0.292.0-beta` checkout at
`b6945ecbf40837cd08723d8a7588f087657851c2` with default features.

Run `cargo run --locked --example text_quality_test`. The
[sample](../../examples/text_quality_test.rs#L35-L66) repeats a
sentence at sizes 6 through 55. Pick one vertical stem of a letter,
one diagonal and a pair of adjacent letters. A change to a stem's
edge and a change to the distance between two letters have different
causes.

**Shaping** chooses the glyphs and where to place them. Halcyon's
[shaper](../../src/core/text_shaper.rs) uses rustybuzz. **Rasterization**
turns a positioned glyph from a particular font into coverage samples.
A glyph ID is meaningful only with the face that supplied it. The
[renderer setup](../../src/renderer/wgpu_renderer.rs#L1931-L1953)
connects these steps using the admitted font data.

### Is native text a library or a Halcyon implementation?

Both parts have a job. Halcyon implements the
[backend interface](../../src/platform/native_font_backend.rs) and
adapters. The adapters use existing libraries to obtain glyph bitmaps.

| Build target | Raster path in this source |
| --- | --- |
| macOS and iOS | [CoreText and Core Graphics](../../src/platform/native_font_backend_coretext.rs) via Rust bindings. The drawing context for the mask is grayscale. |
| Windows | [DirectWrite](../../src/platform/native_font_backend_directwrite.rs#L244-L269) via `dwrote`. This adapter extracts coverage from the returned mask. |
| Other supported Unix builds | [FreeType](../../src/platform/native_font_backend_freetype.rs) using the Rust bindings and gray bitmap mode. |
| wasm32 | The [Glyphon compatibility backend](../../src/platform/native_font_backend_glyphon.rs) uses `cosmic_text::SwashCache` for rasterization. |

Changing the backend can change edge coverage. A wrong glyph or
incorrect line break calls for checking the face, shaping and available
width first. Keep the same string, face, size and output scale when
comparing two renderings.

### Does subpixel positioning mean colored edges?

A stem can begin at a fractional X coordinate. The
[atlas key](../../src/renderer/glyph_atlas.rs#L39-L84) can distinguish
horizontal positions. This is separate from applying different coverage
to the red, green and blue components of a display pixel.

Read the last few lines of the [macOS shader](../../src/renderer/shaders/text_macos.wgsl)
and the [other text shader](../../src/renderer/shaders/text.wgsl).
For ordinary glyphs both sample **one** coverage channel, apply a gamma
adjustment and multiply the ink by the resulting alpha. The
[atlas](https://github.com/halcyon-framework/halcyon/blob/1a8a505230736d741a80640e43caa4d83a01f59c/src/renderer/glyph_atlas.rs#L545-L567) stores grayscale
coverage in equal RGB channels of an `Rgba8Unorm` texture. Four bytes
of storage per texel do not imply LCD subpixel antialiasing.

A useful check is to render neutral ink over an opaque neutral
background and inspect a lossless capture at its original pixel size.
Magnify with nearest-neighbor sampling. One scalar applied to equal
color components keeps those components equal. If the channels already
differ in that capture, inspect the actual ink, background, blending
and later processing. If the difference appears only after rescaling
or on one display, preserve the original capture for comparison.
Changing RGB to BGR cannot correct a layout or spacing error.

### Would a single-channel mask help SVG icons?

First find the texture you intend to shrink. Use the `0.294.0-beta`
source checkout for the gallery. The text exercises keep their separate
`0.292.0-beta` pin.

~~~sh
cargo run --locked --example icon_gallery
cargo test --locked --example icon_gallery
~~~

The [installed registry](../../src/core/icons/mod.rs#L332-L360) supplies
the definitions. [Gallery paint](../../examples/icon_gallery.rs#L111-L123)
borrows them through [`IconRegistry::iter`](../../src/core/icon.rs#L284) for
each of the 12, 16 and 20 logical-pixel sizes. It computes a cell from
the allocated rectangle and passes the definition directly to the sink.

~~~rust
for (icon_index, definition) in cx.icon_registry.iter().enumerate() {
    let dest = grid.icon_rect(size_index, icon_index);
    cx.scene.push_icon(definition, dest.x, dest.y, dest.width, color, LAYER_CONTENT);
}
~~~

[`push_icon`](../../src/core/scene/mod.rs#L2473-L2485) snaps the origin,
transforms each layer, resolves its color and emits a path with its fill
rule. The icon path stays separate from glyph-atlas sampling.

For your own geometry, [`icon_from_svg`](../../src/core/svg_import.rs#L10-L32)
takes **path data** from an SVG `d` attribute. Supply the viewbox size
and identity explicitly. `icon_from_svg_layers` accepts several paths
with layer roles. Passing an entire SVG document, stylesheet or
`currentColor` expression as path data is outside that API. The paint
call supplies the base color.

For comparison, a hypothetical one-channel 16 × 16 mask needs 256 bytes
of texel payload. An RGBA8 copy needs 1,024. To reuse that mask in a
different color, supply the color when sampling. To recolor independent
layers you also need to preserve their separate coverage. These numbers
describe a possible raster cache. They are **not a saving measured on
Halcyon's vector icons**.

~~~sh
cargo test --locked --lib tests::svg_import::
cargo test --locked --lib tests::icon_scene_integration::
cargo test --locked --lib glyph_atlas::tests
~~~

The import tests cover valid and invalid paths. Scene tests check the
emitted geometry and missing-ID behavior. Atlas tests cover keying and
packing. The gallery tests check 72 distinct built-in sample cells at
the default window size, the paths emitted by the gallery widget, and
the Light and Dark theme colors.

At `b6945ecbf40837cd08723d8a7588f087657851c2` (`0.292.0-beta`), the
gallery constructor expected 20 definitions and failed against the
24-entry registry before drawing. The separate geometry check used the
former 20-entry list.

These paths were checked in source. The examples built on macOS arm64.
Other platform rows describe the selected code, without cross-platform
visual verification. The
[scoped HAL-265 amendment](../specs/SPEC-HAL-265-Iconography-System-and-Vector-Symbol-Architecture.md#scoped-read-only-icon-registry-traversal--2026-12-27)
governs the borrowed traversal. The gallery tests exercise scene output.
For texture capacity and the CPU mirror, see
[estimating memory](diagnosing-a-frame.md#how-much-memory-does-the-atlas-use).

## Advanced: foreground effects on source ranges

The existing source-ink operations apply to a current, fully shaped,
bound, non-editing run. `qualify_source_range` qualifies a UTF-8 byte
range at whole grapheme and shaped-cluster boundaries;
`draw_with_source_range_effects` validates disjoint ranges before emitting
the complete text run. Foreground scale is restricted to `0.90..=1.15`.
The effect changes covered ink while preserving advances, baseline,
layout, clipping, Z and input geometry.

`source_ink_geometry` returns geometry borrowed from the current run.
`SourceInkEffect::try_new` and `draw_with_source_ink` carry that qualification
into painting. Geometry from another run or catalog can be refused as
`StaleGeometry`. Keep these values within their admitted run lifetime;
do not use substring shaping or a retained glyph cache to bypass the
qualification.

See [the public TextEngine methods](../../src/core/text_engine.rs),
[source-ink types](../../src/core/text_engine/source_ink.rs) and HAL-048's
accepted source-range contract. These operations do not implement the
inactive GlyphCascade proposal.

## Authority and verification scope

This guide explains the inspected source; it creates no typography or
rendering contract. HAL-048 and its accepted amendments govern the scoped
typography operations; HAL-018 section 22 governs the scoped App startup
failure boundary. HAL-049 and HAL-051 govern registered font owners;
HAL-354 and HAL-360 govern retained phase boundaries and realization.

Preserve the distinction between declared authority and observed code:
HAL-006, HAL-047 and HAL-065 are Draft. HAL-034 remains Design – Not
Implemented; HAL-103's document-wide status also remains Design – Not
Implemented despite the system-font bootstrap present in source. HAL-379
is Draft / Inactive / Not Binding. The guide does not upgrade these documents
or claim the planned text-merging layer exists. HAL-018 remains Draft at the
document level; its section 22 is Accepted / Binding for this scoped addition.
HAL-354's pre-existing contract is Binding; its separately marked Proposed
paired amendment is not activated here.

### Claim classification and source evidence

The citations outside the updated startup row refer to source revision
`55494f082ce85c31d2f002aab3f0e6feb53b62d7`, also recorded in the metadata.
The implementation column classifies inspected code. The separate consumer
qualification below records what was actually compiled and observed.

| Claims in this guide | Authority and declared scope | Implementation and exact source locator |
| --- | --- | --- |
| Label/Button requests, paragraph layout and retained typography changes | **binding**: [HAL-048](../specs/SPEC-HAL-048-Text-Layout-Engine.md), accepted scoped UI typography Contract at line 68, sections 3/5/6/9, and registered TextBlock face-run addition at line 580; document-wide status Implemented. [HAL-354](../specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md), pre-existing Binding retained phase contract. | **implemented**: [label.rs](../../src/widgets/label.rs), `Label::with_typography` at line 37 and `set_typography` at line 46; [button.rs](../../src/widgets/button.rs), `Button::with_typography` at line 495; [text_block.rs](../../src/widgets/text_block.rs), `TextBlock::layout` at line 227; [backend_text_engine.rs](../../src/platform/backend_text_engine.rs), `BackendTextEngine::measure` at line 576. |
| Immutable font assets, actual face resolution and default Medium | **binding**: [HAL-048](../specs/SPEC-HAL-048-Text-Layout-Engine.md), scoped Contract at line 68 and real Medium amendment at line 664; [HAL-049](../specs/SPEC-HAL-049-Font-Collections-and-Fallback.md), scoped catalog addition at line 5 and sections 15-16; [HAL-051](../specs/SPEC-HAL-051-Font-Loading-and-Asset-Management.md), scoped bootstrap addition at line 8 and section 5.4. HAL-049/051 declare Implemented. | **implemented**: [font_manager.rs](../../src/platform/font_manager.rs), `FontFaceCatalog::resolve` at line 64 and `FontManager::register_font_asset` at line 631; [wgpu_renderer.rs](../../src/renderer/wgpu_renderer.rs), `WgpuRenderer::admit_font_assets` at line 2564. The bootstrap/source links above establish platform selection; this is not a runtime qualification of every OS. |
| Typed App startup refusal and preserved existing entries | **contradictory**. [HAL-018 §22.2](../specs/SPEC-HAL-018-App-Framework.md#222-app-owned-typed-delivery) declares two variants. HAL-018 §22 and the [HAL-048 companion](../specs/SPEC-HAL-048-Text-Layout-Engine.md#app-owned-refusal-for-application-font-admission-2026-12-05) remain **Accepted / Binding for this scoped addition**. [HAL-424 revision 8](../specs/SPEC-HAL-424-Custom-Window-Chrome-and-Framework-Managed-Geometry.md) remains **Draft / Inactive for production**. [C19](audits/contradictions.md#c19-appstartuperror) records the discrepancy. | **implemented** in `0.301.0-beta` at `25ba9957fabb50f4fabe0b8d05c9cf370786db2b`, reviewed 2026-12-29. [`AppStartupError`](../../src/core/app.rs#L9913-L9920) also has `WindowChrome`. See [`App::run_with_startup_error_handler`](../../src/core/app/run.rs#L185-L244), the [early configuration refusal](../../src/core/app/run.rs#L250-L253), the [retained chrome refusal](../../src/core/app/run.rs#L533-L534), and [`BrowserAppLoop::refuse_startup`](../../src/platform/web/mod.rs#L210-L230). |
| Complete, degraded and unavailable realization; required atlas working set | **binding**: [HAL-360](../specs/SPEC-HAL-360-Complete-Text-Realization.md), Adopted / Binding sections 2-4, qualified by section 7 at line 233, SELECTED / BINDING. Section 7 supersedes the earlier strict result only for its missing-cluster case. | **implemented**: [text_realization.rs](../../src/renderer/text_realization.rs), `TextRealizationOutcome` at line 36, `SurfaceTextRealization::is_prepared_for_output` at line 85 and the Compile-local demand owner; [glyph_atlas.rs](../../src/renderer/glyph_atlas.rs), required working-set and phase-key owners. |
| Current scalar grayscale coverage and premultiplied text output | **binding**: [HAL-085A](../specs/SPEC-HAL-085A-Shader-Suite-v2-Binding.md), Binding sections 6.3 and 7; [HAL-066](../specs/SPEC-HAL-066-Unified-Glyph-Raster-Pipeline.md), Implemented, current grayscale stage distinguished from future RGB work at lines 19-26. | **implemented**: [text.wgsl](../../src/renderer/shaders/text.wgsl), `fs_main` at line 68; [text_macos.wgsl](../../src/renderer/shaders/text_macos.wgsl), `fs_main` at line 66. Both use a single scalar coverage; this guide makes no matched-device visual-quality or performance claim. |
| Qualified source-range foreground effects | **binding**: [HAL-048](../specs/SPEC-HAL-048-Text-Layout-Engine.md), accepted non-editing source-range contract at line 120 and Apple source-range outline realization at line 660. | **implemented**: [text_engine.rs](../../src/core/text_engine.rs), `TextEngine::qualify_source_range` at line 678, `draw_with_source_range_effects` at line 689 and `source_ink_geometry` at line 707; [backend_text_engine.rs](../../src/platform/backend_text_engine.rs), concrete qualification at line 483; [source_ink.rs](../../src/core/text_engine/source_ink.rs), checked run/catalog lifetime. |

The historical "pending source proof" sentences inside scoped amendments
describe their adoption record. They are not execution evidence. The
implementation classifications above come from the cited source.

The broader unadopted proposals named above are **draft-intent** for their
design scope; their full implementation status is **unknown** from this
guide's bounded review. Observed shaping, backend selection or system-font
bootstrap does not adopt those documents as a whole. No supported usage
of the inactive GlyphCascade or planned text-merging layer is claimed.

### Consumer qualification

At the 2026-12-05 revision in the metadata, the typography program, the
original two-variant startup program, and the two documented edits were
built and run on macOS through
`cargo run --locked --bin halcyon-counter`, using the Getting Started manifest,
an independent
workspace, its own lockfile and target directory, and normal default
features. All four ordinary runs exited successfully:

- The unchanged typography program displayed the heading and complete
  paragraph.
- Changing only the heading request from 24 to 30 visibly enlarged the
  heading; the paragraph retained its separate 18-pixel request.
- The unchanged malformed-font program delivered one
  `AppStartupError::FontAdmission` callback carrying `FontUnavailable`
  and returned without a GPU-category refusal or panic.
- Removing only the `with_font_assets` call displayed `Application started`
  without an error callback.

The qualification used an exclusive application directory named
`halcyon-typography-qualification` instead of `halcyon-counter`.
The package name, relative `path = ".."` dependency, program text and Cargo
commands were unchanged.

A separate same-process AppKit observer included the unchanged typography
program and `TypographyScreen`, linked against that independent consumer's
dependency outputs. At a content height of 320 logical pixels and scale
factor 2, resizing the content width from 640 to 480 and back to 640 changed
the paragraph's occupied text lines from three to five and back to the same
three lines. The fixed 36/180 allocations and clipping behavior described
above remained in effect. These resize observations came from the observer;
the four ordinary runs used the copied programs with only their stated edits.

This is bounded macOS native qualification with captured output and
same-process window operations. It does not establish physical input,
scanout, other-platform runtime behavior, performance or human comprehension.
