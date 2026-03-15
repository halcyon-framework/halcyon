# RFC-PM-006: **Rendering Pre-Flight Checklist**

### *Mandatory Process for Any Widget That Paints Visual Elements*

**Author:** Daedalus
**Series:** RFC-PM (Pathology & Mistake Prevention)
**Status:** Permanent Process Document (Binding)
**Applies To:** Every task authored for CC that involves `paint()`, `paint_overlay()`, or any rendering code.

---

# 1. Purpose

This document exists because the same rendering bug has occurred **seven times** across ColorPicker, RangeSlider Bar, and TimePicker development. The bug class is always the same: **cross-pipeline z-ordering failure** — elements painted via different GPU pipelines render in pipeline dispatch order, not z-index order.

This RFC establishes a **mandatory pre-flight checklist** that must be included in every CC task that involves widget rendering. CC must read this document before writing any `paint()` or `paint_overlay()` code.

---

# 2. The Bug (Memorize This)

Halcyon's renderer dispatches pipelines in this fixed order per render pass:

```
Shadow → Gradient → ColorPickerSv → RadialGauge → Rect → Image → Path → Text
```

**Z-index values only sort within a single pipeline.** A `push_rect` at z=10 will ALWAYS render before a `push_rounded_rect` at z=1 because Rect pipeline dispatches before Path pipeline.

This means:
- `push_rect` (Rect pipeline) renders BEFORE `push_rounded_rect` (Path pipeline)
- `push_rounded_rect` (Path pipeline) renders AFTER `push_rect` (Rect pipeline)
- Gradient fills render BEFORE Rect elements
- All of the above render BEFORE Text

**If you mix pipelines within a single visual unit, z-ordering WILL break.**

---

# 3. The Rule

### RULE 1: Single Pipeline Per Visual Unit

Every distinct visual unit (widget background, popup, overlay panel) must use **exactly one pipeline** for all its non-text elements.

| If you need... | Use ONLY... | Never mix with... |
|----------------|-------------|-------------------|
| Square corners | `push_rect`, `push_border_rect` | `push_rounded_rect` |
| Rounded corners | `push_rounded_rect`, `push_border_rounded_rect` | `push_rect` |
| Gradient fill | `paint_linear_gradient` | `push_rect` for elements that must layer with it |
| Radial gauge | `push_radial_gauge` | anything else |

### RULE 2: Overlay Content Pipeline Consistency

`paint_overlay()` content follows the same rule. The popup background, popup border, popup content fill, and any indicators MUST all use the same pipeline.

If the popup uses `push_rect` for background, ALL elements inside the popup must also use `push_rect`.

### RULE 3: Text Is Always Safe

Text (`push_text_with_backgrounds`, `text_engine.draw`) renders in its own pass AFTER all shape pipelines. Text can be mixed with any pipeline without z-ordering issues. This rule applies ONLY to shape primitives.

### RULE 4: DecorationStack Is Mixed-Pipeline

`DecorationStack` uses `push_rounded_rect` internally. Do NOT use DecorationStack if other elements in the same visual unit use `push_rect`. Either use DecorationStack for everything, or `push_rect` for everything.

---

# 4. Checklist (Include in Every Rendering Task)

CC must answer these questions before writing paint code:

```
□ 1. Which pipeline does the BACKGROUND use?
      → push_rect = Rect pipeline
      → push_rounded_rect = Path pipeline
      → DecorationStack = Path pipeline (internally uses rounded rect)

□ 2. Do ALL foreground elements (fill, indicators, handles, highlights)
      use the SAME pipeline as the background?
      → If NO: change them to match. Square corners are acceptable.

□ 3. Does paint_overlay() exist?
      → If YES: does the overlay popup background use the same pipeline
        as all overlay content?

□ 4. Is any element using gradient pipeline (paint_linear_gradient)?
      → If YES: everything else must also use Path pipeline or be
        independent (no z-ordering dependency with gradient elements).

□ 5. After all paint code is written, grep the paint method for mixed calls:
      → If both `push_rect` AND `push_rounded_rect` appear in the same
        method: THIS IS A BUG. Fix before proceeding.

□ 6. Is `push_text_with_backgrounds` / `TextBackgroundSpan` used for anything
      other than inline text highlights?
      → If used as a solid background rectangle: THIS IS A BUG.
        Use `push_rect` instead. TextBackgroundSpan goes through the text
        pipeline (renders last) and will cover rect-pipeline content.
```

---

# 5. Quick Reference: What Goes Where

| Primitive Call | Pipeline | Renders In Order |
|---------------|----------|-----------------|
| `push_rect` | Rect | 5th |
| `push_border_rect` | Rect | 5th |
| `push_rounded_rect` | Path | 7th |
| `push_border_rounded_rect` | Path | 7th |
| `paint_linear_gradient` | Gradient | 3rd |
| `paint_vertical_gradient` | Gradient | 3rd |
| `paint_radial_gradient` | Gradient | 3rd |
| `push_radial_gauge` | RadialGauge | 4th |
| `push_color_picker_sv` | ColorPickerSv | 3rd |
| `push_image` | Image | 6th |
| `TextBackgroundSpan` | Text | 8th (always last — do NOT use for solid backgrounds!) |
| `text_engine.draw` | Text | 8th (always last) |

Elements within the SAME pipeline respect z-index ordering.
Elements in DIFFERENT pipelines render in pipeline dispatch order regardless of z-index.

---

# 6. Common Mistakes and Fixes

### Mistake: Rounded background + rect indicators
```rust
// BROKEN — background is Path pipeline, indicators are Rect pipeline
cx.scene.push_rounded_rect(bg_rect, bg_color, corners, 1, None);  // Path
cx.scene.push_rect(indicator_rect, ind_color, 5, None);           // Rect — renders BEFORE bg!
```

**Fix:** Use `push_rect` for background too (accept square corners), OR use `push_rounded_rect` for indicators.

### Mistake: DecorationStack + manual push_rect
```rust
// BROKEN — DecorationStack uses Path pipeline internally
stack.paint(cx.scene, rect, state, 1);                            // Path
cx.scene.push_rect(fill_rect, fill_color, 3, None);              // Rect — renders BEFORE stack!
```

**Fix:** Don't mix DecorationStack with `push_rect`. Use all-DecorationStack or all-`push_rect`.

### Mistake: Popup background rounded + popup content rect
```rust
// BROKEN in paint_overlay:
cx.scene.push_rounded_rect(popup_bg, bg_color, corners, z, None); // Path
cx.scene.push_rect(column_highlight, hl_color, z+1, None);       // Rect — renders BEFORE popup bg!
```

**Fix:** Use `push_rect` for popup background too.

### Mistake: TextBackgroundSpan as solid background
```rust
// BROKEN — TextBackgroundSpan goes through text pipeline (renders LAST)
cx.scene.push_text_with_backgrounds(&run, x, y, color,
    vec![TextBackgroundSpan { width: w, height: h, color: bg, .. }],
    LAYER_OVERLAY + 1, None);
// Picker content at LAYER_OVERLAY + 2 via push_rect — renders BEFORE the text bg!
```

**Fix:** Use `push_rect` for solid backgrounds. `TextBackgroundSpan` is ONLY for inline text highlights.

---

# 7. Enforcement

This checklist MUST be referenced in the "Do NOT" section of every CC task that involves rendering. The standard phrasing:

```
## Do NOT
- Mix push_rect and push_rounded_rect in the same paint method (see RFC-PM-006)
- Use DecorationStack alongside push_rect calls (see RFC-PM-006)
- Skip the rendering pipeline checklist (RFC-PM-006 §4)
```

If a task does not include this reference and involves painting, the task is incomplete.

---

# 8. History

| Occurrence | Widget | Bug | Root Cause |
|-----------|--------|-----|-----------|
| 1 | ColorPicker overlay | SV quad covered indicators | ColorPickerSv pipeline before Rect in overlay pass |
| 2 | RangeSlider Bar | Fill covered grips | `push_rounded_rect` (fill) after `push_rect` (grips) |
| 3 | RangeSlider Bar | Background covered fill | `push_rounded_rect` (bg) after `push_rect` (fill) |
| 4 | RangeSlider Bar | Grips invisible (alpha) | Misdiagnosed as color — was actually pipeline ordering |
| 5 | RangeSlider Pill | Same class as #2/#3 | Pill used rounded rect, mixed with rect elements |
| 6 | Radial gauge | Not rendering | Coordinate space mismatch (physical vs logical) |
| 7 | TimePicker popup | Popup content invisible | Picker at LAYER_CONTENT, backdrop at LAYER_OVERLAY |
| 8 | TimePicker popup | Background covers content | `TextBackgroundSpan` (text pipeline) covers `push_rect` (rect pipeline) |
