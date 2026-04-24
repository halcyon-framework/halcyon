# Changelog

All notable changes to the Halcyon UI framework.

## [Unreleased]

## [0.7.0-alpha] — 2026-04-24

### Changed
- **ListView expansion heights** — removed show-more/show-less machinery. Expansion areas now size to full natural content height via `ExpandedHeightPolicy::Natural`. Breaking: removed `RowExpansion::is_detail_expanded`, `toggle_detail_expanded`, `clear_detail_expanded` and the `detail_expanded` field.
- **ListView body layout** — measures newly mounted expansion children *before* `resolve_layout_geometry`, eliminating the one-frame overflow glitch on first expand.
- **EventLog** — switched to `ExpandedHeightPolicy::Natural`.

### Fixed
- **Scroll lerp tail snap** — `ScrollContainer::update_visual` snaps visual offset to target when within 0.5 logical pixels, eliminating the sub-pixel jitter tail at the end of smooth scrolls.
- **TextBlock truncation** — paint uses `rect.height` for available vertical space, so children that report natural size render only what fits their allocated rect.



### Added
- **Read-only text selection subsystem** (SPEC-HAL-315 Phase 1+2) — `core::text_selection` module. `ReadOnlyTextSelection` state + `TextSelectionPolicy` (Disabled/Enabled/OnCapture/OnModifier). Free functions `hit_test_run`, `x_for_offset`, `selection_spans`, `find_word_boundaries` operating on `GlyphRun`. Single-click/drag character selection, double-click word, triple-click select-all, shift+click extend, Ctrl+A, clipboard extraction. 17 unit tests. Infrastructure only — no widget integration yet.
- **Sparkline widget** (SPEC-HAL-308) — Phase 1 fill mode. Miniature inline chart via scene graph Path. No GPU pipeline overhead.
- **PlotColorScheme** — Plot-owned dark/light color presets. Plot's visual theme is independent of the widget theme.
- **Chart info coloring** — OHLCV labels dim, values bright, Close colored green/red by candle direction. Instrument name brightened.
- **OrderBook spread percentages** — bid/ask percentage labels at edges of the spread ratio bar.
- **OrderBook mirrored zebra** — stripe pattern continuous across spread row boundary.
- **SPECs 305-308** — Console Widget, Pie/Donut Chart, Gauge Widget, Sparkline Widget.

### Changed
- **OrderBook visual overhaul** — 12px font, 19px rows, no headers, no bottom bar, spread row as green/red ratio bar with centered delta.
- **OrderBook architecture** — rewritten to ScrollArea + OrderBookBody (ListView pattern). Space re-centers on spread. Initial scroll to midpoint.
- **OrderBook hover** — blue tint (`accents.primary.with_alpha(0.25)`) + 3px left-edge accent bar. Reads through depth bars.
- **Plot `[f32; 4]` → `Color`** — all public color fields in the Plot system migrated to `Color` type.

### Fixed
- **LabelConfig defaults** — `from_linear` → `from_srgb` (sRGB values were being interpreted as linear).
- **OrderBook sRGB colors** — replaced `Color::from_linear` with `Color::from_hex` / `Color::from_srgb` throughout.
- **Flash flickering** — bulk guard on flash effects (>30% consumed/new/changed = skip).
- **Measure tool label** — repositioned to top-right corner instead of hypotenuse midpoint.

---

*Earlier history not yet reconstructed. See `git log` for full commit history.*
