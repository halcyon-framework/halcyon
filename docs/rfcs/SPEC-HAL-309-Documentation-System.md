# SPEC-HAL-309: **Documentation System**

### *AI-First Reference Documentation for Halcyon*

**Author:** Daedalus
**Status:** Draft
**Depends on:** SPEC-HAL-002 (Constitution)

---

# 1. Problem

Halcyon has 250+ SPECs, 75+ widgets, a full rendering pipeline,
a text engine, a layout system, and a Plot subsystem. None of
this is documented for consumers. Every new conversation — human
or AI — starts with rediscovery: reading mod.rs, grepping for
symbols, guessing at APIs, asking questions that the codebase
already answers.

Current documentation:
- **SPECs** — design specs, not usage guides. Valuable for
  understanding *why*, useless for "how do I add a button."
- **ENGINEERING.md** — code quality standards, not API reference.
- **CLAUDE.md** — CC operational rules, not Halcyon docs.
- **Code comments** — SPEC citations on public items (good), but
  scattered and not browsable.
- **Examples** — exist but aren't indexed or explained.
- **No API reference.** No widget catalog. No getting-started
  guide. No architecture overview for consumers.

The primary consumers of Halcyon documentation are AI agents
(Claude instances building applications on Halcyon). Human
developers benefit from the same docs, but the structure must
be optimized for how LLMs consume information: dense, flat,
searchable, with complete type signatures and concrete examples.

---

# 2. Documentation Structure

All documentation lives in `docs/`. SPECs stay in `docs/SPECs/`.
New documentation goes in `docs/guide/`.

```
docs/
├── SPECs/                          # Existing (unchanged)
├── guide/
│   ├── OVERVIEW.md                # Architecture at a glance
│   ├── GETTING-STARTED.md         # First app in 50 lines
│   ├── WIDGET-CATALOG.md          # Every widget, one file
│   ├── PLOT-GUIDE.md              # Chart/Plot subsystem
│   ├── LAYOUT-GUIDE.md            # Flex, constraints, density
│   ├── THEMING-GUIDE.md           # Colors, typography, geometry
│   ├── TEXT-GUIDE.md              # Text engine, shaping, editing
│   ├── EVENT-GUIDE.md             # Input, focus, capture
│   ├── DATA-PATTERNS.md           # Channels, live updates, ring buffers
│   ├── EXAMPLES-INDEX.md          # Every example, what it shows
│   └── API-QUICK-REF.md           # Type signatures, no prose
├── CHANGELOG.md                   # Version history
├── ENGINEERING.md                 # Existing (unchanged)
└── roadmap.md                     # Existing (unchanged)
```

---

# 3. Document Specifications

## 3.1 OVERVIEW.md — Architecture at a Glance

One file. An AI agent reads this first and understands the
entire system.

Contents:
- What Halcyon is (GPU-first retained-mode UI framework in Rust)
- The frame loop (intake → mutations → rebuild → layout → scene → paint)
- Widget tree model (IDs, not references; deferred mutation)
- The rendering pipeline (scene graph → batcher → GPU)
- Text engine (HarfBuzz shaping, glyph atlas, pixel-stable metrics)
- Layout model (Flex, constraints, density modes)
- State model (AppState, widget local state, ephemeral)
- Event model (pointer, keyboard, focus, capture)
- Navigation model (screen stack, NavEvents)
- The Plot subsystem (offscreen texture, own GPU pipeline, own color scheme)
- File structure: `src/core/`, `src/widgets/`, `src/plot/`, `src/renderer/`

Target length: 300-500 lines. Dense. No fluff.

## 3.2 GETTING-STARTED.md — First App in 50 Lines

The minimum viable Halcyon application:

```rust
use halcyon::core::app::{App, AppConfig, Screen, ...};
// ... complete, runnable example
```

Covers:
- App + Screen pattern
- Adding widgets to the tree
- Handling input
- Running the app

Then a second example: adding a button that updates state.
Then a third: a custom widget implementing the Widget trait.

Every example must compile and run. No pseudocode. No
`// ...` elisions in critical paths.

## 3.3 WIDGET-CATALOG.md — Every Widget, One File

The most important document for AI consumers. A single file
containing every public widget with:

```
## Button

**File:** `src/widgets/button.rs`
**SPEC:** SPEC-HAL-112

**Purpose:** Interactive push button with label, icon, and
activation callback.

**Construction:**
\`\`\`rust
Button::new("Click me")
    .with_icon(icon_id)
    .on_click(|cx| { cx.update(|s| s.count += 1); })
\`\`\`

**Key Methods:**
- `set_label(&mut self, text: &str)`
- `set_disabled(&mut self, disabled: bool)`
- `with_style(self, style: ButtonStyle) -> Self`

**Layout:** Intrinsic width from text + padding. Height from
theme `button_geom.height`. Expands to fill if in Flex with
flex > 0.

**Events:** Emits activation on pointer click or Enter key
when focused. Does NOT emit on Space (Space is for scrolling).

**Notes:** Supports hover animation via `hover_t: Cell<f32>`.
Gradient background via `paint_vertical_gradient`.
```

This block repeats for EVERY widget. The format is:
1. Name + file + SPEC
2. One-sentence purpose
3. Construction example (runnable)
4. Key methods (signatures only, one-line description)
5. Layout behavior
6. Events emitted
7. Notes (gotchas, relationships to other widgets)

**Critical rule:** The catalog must be regenerated or updated
whenever a widget is added, renamed, or has its public API
changed. This is part of the task definition for any widget
work.

The widget list is read from `src/widgets/mod.rs` — the
authoritative inventory.

## 3.4 PLOT-GUIDE.md — Chart/Plot Subsystem

The Plot subsystem is complex enough for its own guide:

- Plot architecture (offscreen texture, PlotRenderer, PlotRenderPool)
- Creating a Plot (GpuResources, init, render registration)
- Series types: CandleSeries, LineSeries, AreaSeries, BarSeries,
  HistogramSeries, DepthBarSeries
- Data model: RenderCandle, LinePoint, BarPoint, AreaPoint
- Live data: with_data_channel() + DataUpdate enum
- PlotColorScheme (dark/light, own theme)
- ViewState (pan, zoom, auto-scale Y)
- Axis labels: LabelConfig, formatters
- Price levels: PriceLevel, PriceLevelLine, PriceLevelEvent
- Tags: PlotTag, TagAnchor, TagLine
- Regions: PlotRegion (world-coordinate rectangles)
- Tools: PlotTool trait, MeasureTool
- Interaction: box zoom, selection, series toggle
- Multi-panel: AxisAuthority, shared X/Y, Probe
- Examples: which demo shows what

For each series type:
```
### LineSeries

**Purpose:** Polyline connecting data points. Used for MAs,
indicators, any continuous line.

**Data:** Vec<LinePoint> where LinePoint { x: f64, y: f64 }

**Construction:**
\`\`\`rust
let line = LineSeries::new()
    .with_style(LineStyle { color: Color::from_hex(0xFFAA00), width: 1.5 })
    .with_auto_scale_y(true);
line.set_points(points);
plot.add_series(Box::new(line));
\`\`\`

**Viewport culling:** Yes. Only builds vertices for visible
range + 1-point margin.

**Live updates:** ReplaceLinePoints, AppendLinePoint, UpdateLastLinePoint
```

## 3.5 LAYOUT-GUIDE.md

- Flex model (row/column, spacing, alignment, flex weights)
- Constraints (min/max width/height)
- Density modes (Compact, Regular, Comfortable)
- SplitPane (horizontal/vertical, resizable)
- ScrollArea (vertical/horizontal, scrollbar visibility)
- FixedSpacer, FlexSpacer
- How layout relates to the Widget trait's `layout()` method

## 3.6 THEMING-GUIDE.md

- Theme structure (ColorSpec, TypographySpec, GeometrySpec)
- Color tokens (surfaces, typography, borders, accents, semantic, list)
- Dark theme values (actual hex codes)
- Light theme (when it exists)
- How widgets read from `cx.theme`
- Density modes and geometry specs per widget

## 3.7 TEXT-GUIDE.md

- Text engine architecture (HarfBuzz, glyph atlas, font manager)
- TextEngine trait: shape(), measure(), draw(), metrics()
- GlyphRun model
- TextField / TextArea / TextBlock usage
- Text editing substrate
- Pixel-stable metrics (SPEC-HAL-104)

## 3.8 EVENT-GUIDE.md

- Event types: Pointer, Key, Focus, Capture
- Event phases: Tunnel, Target, Bubble
- Focus model (focusable, tab order)
- Pointer capture (capture_eligible, on_capture_escape)
- Input fusion (raw OS → FusedInputEvent)
- Event handling in Widget::handle_event

## 3.9 DATA-PATTERNS.md

- Channel pattern (crossbeam_channel for cross-thread data)
- Draining in update() (try_recv loop)
- Ring buffers (VecDeque with capacity)
- Data update channels (Plot's with_data_channel)
- OrderBook's update channel pattern
- When to use Rc<RefCell> shared state vs channels

## 3.10 EXAMPLES-INDEX.md

Every file in `examples/` with:
- Name
- What it demonstrates
- Key widgets/APIs used
- How to run it

## 3.11 API-QUICK-REF.md

Dense type-signature-only reference. No prose. An AI agent
that needs to know "what methods does ListView have" goes
here. Format:

```
## ListView
pub fn new() -> Self
pub fn with_adapter(self, adapter: Box<dyn ListAdapter>) -> Self
pub fn with_columns(self, cols: Vec<ColumnDef>) -> Self
pub fn selected_row_id(&self) -> Option<RowId>
pub fn set_selected(&mut self, row_id: RowId)
// ... every public method
```

This is auto-generatable from `cargo doc` output or from
`grip:symbols` with `top_level=false`. The AI-first format
is a flat markdown file, not HTML — LLMs read markdown
directly.

---

# 4. AI-First Design Principles

## 4.1 One File Per Topic

An AI agent has a context window. It reads one file at a time.
Every guide must be self-contained within its topic. No chains
of "see also" that require reading 5 files to understand one
concept.

## 4.2 Complete Examples

Every code example must be complete enough to compile if
dropped into a file. No `fn main()` elisions. No `use ...`
hand-waving. The AI copies the example, it runs.

## 4.3 Flat Structure

No nested directories beyond `docs/guide/`. An AI reading the
file tree sees every guide at a glance. No `docs/guide/widgets/
buttons/advanced/` nesting.

## 4.4 Type Signatures First

For reference docs, put the type signature before the
explanation. An AI searching for "how to set ListView
selection" finds `pub fn set_selected(&mut self, row_id: RowId)`
immediately, then reads the explanation if needed.

## 4.5 No Stale Docs

Documentation that doesn't match the code is worse than no
documentation. Every task that modifies a public API must
include a documentation update step. The task template
(authored by Daedalus) includes:

```
## Documentation Update
Update the following docs if affected:
- docs/guide/WIDGET-CATALOG.md (if widget API changed)
- docs/guide/PLOT-GUIDE.md (if Plot API changed)
- docs/guide/API-QUICK-REF.md (if any public signature changed)
```

## 4.6 Changelog as Memory

`CHANGELOG.md` at the workspace root is the chronological
record. An AI reading the changelog understands what changed
between any two points in time. Format:

```
## [Unreleased]

### Added
- Sparkline widget (SPEC-HAL-308) — fill mode, Phase 1
- PlotColorScheme — dark/light presets, own theme for Plot

### Changed
- OrderBook: 12px font, 19px rows, no headers, spread = ratio bar
- Chart info: colored OHLCV spans (labels dim, values bright, Close by direction)

### Fixed
- LabelConfig defaults: from_linear → from_srgb
- OrderBook hover: blue tint + edge bar (reads through depth bars)
```

Each entry is one line, precise, grep-able. Date + version
when released.

---

# 5. Document Ownership

| Document | Updated by | When |
|----------|-----------|------|
| WIDGET-CATALOG.md | Daedalus (in task) | Any widget add/rename/API change |
| PLOT-GUIDE.md | Daedalus (in task) | Any Plot API change |
| API-QUICK-REF.md | CC (automated) | Every commit that touches public API |
| CHANGELOG.md | CC | Every commit |
| OVERVIEW.md | Daedalus | Major architectural changes |
| GETTING-STARTED.md | Daedalus | Rarely (core patterns are stable) |
| Other guides | Daedalus | When the covered subsystem changes |

---

# 6. Implementation Phases

**Phase 1: Foundation** (immediate)
- Create `docs/guide/` directory
- Write OVERVIEW.md (architecture at a glance)
- Write WIDGET-CATALOG.md (all 75+ widgets)
- Write GETTING-STARTED.md (first app)
- Create CHANGELOG.md at workspace root

**Phase 2: Subsystem Guides**
- PLOT-GUIDE.md
- LAYOUT-GUIDE.md
- THEMING-GUIDE.md
- DATA-PATTERNS.md
- EXAMPLES-INDEX.md

**Phase 3: Reference**
- API-QUICK-REF.md (auto-generatable)
- TEXT-GUIDE.md
- EVENT-GUIDE.md

**Phase 4: Maintenance Integration**
- Add documentation update step to task template
- Verify CHANGELOG.md is updated every commit

---

# 7. Invariants

**INV-309-0:** WIDGET-CATALOG.md must list every public module
in `src/widgets/mod.rs`. If a widget exists in mod.rs but not
in the catalog, the catalog is incomplete.

**INV-309-1:** Every code example in the docs must compile.
No pseudocode, no elisions in critical paths.

**INV-309-2:** CHANGELOG.md is updated with every commit that
changes behavior. Documentation-only commits are exempt.

**INV-309-3:** Docs are markdown. No HTML, no generated sites.
AI agents read markdown directly.

---

# 8. Forbidden Behaviors

**FORBID-309-0:** No auto-generated rustdoc as the primary
documentation. Rustdoc is HTML, nested, and optimized for
human browser navigation — hostile to LLM consumption. Flat
markdown files are the primary format.

**FORBID-309-1:** No documentation that requires running a
build step to read. The docs are plain text files in the repo.

**FORBID-309-2:** No "see X for details" without the critical
information also being present in the current document. Cross-
references are fine for depth; the current document must be
self-sufficient for the reader's immediate need.

---

# 9. Consistency Matrix (SPEC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | N/A — documentation, not code |
| B — Phase Separation | N/A |
| C — ID-based Identity | N/A |
| D — Pure Data | N/A |
| E — GPU-First | N/A |
| F — Sovereignty | N/A |

No permanent invariants affected. This SPEC adds documentation
infrastructure only.
