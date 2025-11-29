# RFC-HAL-048: Paragraph & Text Layout Engine

Line Breaking, Runs, Spans, Multi-Line Rendering

Status: Implemented
Author: Daedalus
Depends on:

* **RFC-HAL-006** (Text & Font System)
* **RFC-HAL-047** (Native Text Rendering Backends)
* **RFC-HAL-001** (Core Architecture)
* **RFC-HAL-008** (Layout Engine)

Planned follow-ups:

* RFC-HAL-049 (Font Collections & Fallback Rules)
* RFC-HAL-050 (HarfBuzz Integration / Complex Shaping)

---

## 1. Summary

This RFC introduces Halcyon’s **Paragraph Layout Engine**:

* Multi-line text layout
* Word/cluster line breaking
* Per-span styles (font size, weight, color)
* Runs grouped by font face
* Integration with the new NativeFontBackend
* Pixel-perfect logical-to-physical mapping
* Deterministic metrics across platforms

Today Halcyon supports only **single-line** text. Widgets requiring:

* multi-line labels
* long-form text blocks
* editors / textfields
* dynamic wrapping

need a proper paragraph subsystem.

---

## 2. Motivation

Current limitations:

* Only single-line shaping via Glyphon.
* No word/cluster breaking.
* No multiple runs per paragraph.
* No span-level styling.
* No correct handling of RTL or mixed scripts.
* No authoritative separation of:

    * logical line layout
    * run shaping
    * physical glyph placement

We cannot build:

* TextField
* RichLabel
* CodeEditor
* LogView
* ChatView

until paragraph-level layout is defined.

Native backends will give us accurate shaping + metrics, but **we must define how Halcyon arranges lines**.

This RFC provides the missing middle layer.

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: Given a paragraph (text + spans), layout into lines respecting:

    * max width constraint
    * soft breaks (spaces)
    * hard breaks (`\n`)
* R2: Each line contains one or more **runs**, each run has:

    * font face
    * style (weight, italic, size)
    * shaped glyphs
* R3: Line height = max ascent/descent among runs in that line.
* R4: Indentation and alignment must be supported later, but design must not block it.
* R5: Paragraph layout produces:

    * logical line positions
    * logical run positions
    * physical glyph positions (from backend) expressed as logical space via scale factor

### 3.2 Styling requirements

* S1: Paragraph structure contains spans:

  ```
  [start..end) + style
  ```
* S2: Span style includes:

    * font family
    * weight
    * italic
    * font size
    * color (used at render time)
* S3: Adjacent spans with identical style are merged.

### 3.3 Invariants

* I1: Line breaking must be **cluster-aware**, not byte/char aware.
* I2: Shaping always happens **per run**, not per line.
* I3: Physical glyph x/y must always convert to logical via divide-by-scale.
* I4: Layout engine owns *line breaking*; backend owns *shaping* only.
* I5: No backend-dependent logic in line breaking.

---

## 4. Data Model

### 4.1 Paragraph

```
pub struct Paragraph {
    pub text: String,
    pub spans: Vec<Span>,
}
```

### 4.2 Span

```
pub struct Span {
    pub range: Range<usize>,
    pub style: TextStyle,
}
```

### 4.3 TextStyle

```
pub struct TextStyle {
    pub font_family: FontFamily,
    pub font_size: f32,   // logical
    pub weight: FontWeight,
    pub italic: bool,
    pub color: Color,
}
```

### 4.4 Run

A run = contiguous text with uniform style and a single font face.

```
pub struct Run {
    pub range: Range<usize>,
    pub style: TextStyle,
    pub font_id: u64,
    pub glyphs: Vec<ShapedGlyph>, // physical coords
    pub metrics: TextMetrics,     // logical
}
```

### 4.5 Line

```
pub struct Line {
    pub runs: Vec<Run>,
    pub width: f32,       // logical
    pub ascent: f32,      // logical
    pub descent: f32,     // logical
    pub height: f32,      // logical (ascent + descent)
    pub baseline: f32,    // logical offset from line top
}
```

---

## 5. Pipeline Overview

The pipeline has four strict stages:

### Stage 1 — Span segmentation

* Merge adjacent spans with identical style.
* Ensure coverage of full paragraph.

### Stage 2 — Run creation

* For each span:

    * Resolve font face → `font_id`
    * Call backend `shape_text(span_text, font_size, scale)`
    * Produce `Run { glyphs, metrics }`

### Stage 3 — Line breaking

* Iterate runs in order:

    * Walk glyph clusters until width exceeds max logical width.
    * Break on legal break opportunities.
    * Hard break on `\n`.
    * Continue accumulating into next line.

### Stage 4 — Line assembly

* Compute each line’s:

    * max ascent, descent
    * height
    * baseline
* Normalize run vertical positions within line.

---

## 6. Detailed Spec: Line Breaking

### 6.1 Cluster boundaries

Line breaking must use **shaping cluster boundaries**, not Unicode graphemes.

From backend:

```
ShapedGlyph {
    key,
    x_phys, y_phys,
    advance_phys
}
```

Backend provides glyphs in visual order; cluster logic is implicit:

* Consecutive glyphs with no gap between `range` are same cluster.
* Line boundary must not split cluster.

### 6.2 Soft breaks

Soft break positions:

* Space `' '` (U+0020)
* Tab `\t` (converted to fixed width or 4 spaces)
* Hyphens that allow line break (later RFC)

### 6.3 Hard breaks

A `\n` always terminates current line.

### 6.4 Width accumulation

For each glyph:

```
logical_advance = advance_phys / scale
current_line_width += logical_advance
```

If `current_line_width > max_width`:

* If there is a soft break between this cluster and the previous one:
  → break at that soft break.
* Else:
  → break before current cluster (forced break).

### 6.5 Empty-line handling

If run starts with `\n` → produce empty line with height = default font line height.

---

## 7. Detailed Spec: Line Assembly

For each line:

* Collect all runs in that line.
* Compute:

  ```
  ascent  = max(run.metrics.ascent)
  descent = max(run.metrics.descent)
  height  = ascent + descent
  baseline = ascent
  ```

Run vertical origin:

```
run_y_logical = line_top + ascent - run.metrics.ascent
```

Each glyph position:

```
x_logical = glyph.x_phys / scale
y_logical = (glyph.y_phys / scale) + run_y_logical
```

---

## 8. Renderer Integration

Renderer receives:

```
Vec<Line>
```

For each line:

1. For each run:
2. For each glyph:

    * Build GlyphKey.
    * Lookup in atlas.
    * On miss: rasterize via backend.
    * Build TextQuad:

      ```
      pos = RectF::new(
          x_logical,
          y_logical,
          width_phys / scale,
          height_phys / scale
      )
      ```

Color comes from run’s style.

Paragraph widget handles:

* line spacing
* alignment (future RFC)
* cursor/selection (enhanced later)

---

## 9. Migration Plan

### Phase 0 — Implement data structures

Introduce `Paragraph`, `Span`, `Run`, `Line` without integrating them.

### Phase 1 — Migrate single-line text widget

* Replace current shaping logic by ParagraphEngine limited to one line.

### Phase 2 — Enable multi-line layout in renderer

* Integrate into SceneNode::Text or new Paragraph node.

### Phase 3 — Add TextBlock widget

* Wraps ParagraphEngine.

### Phase 4 — Integrate into TextField

* Full editor logic requires RFC-049 + RFC-050.

---

## 10. Testing Strategy

* Soft break tests.
* Hard break tests (`\n`).
* Long word forced break tests.
* Mixed-style spans.
* Mixed font sizes.
* RTL (stub for now; real support via RFC-050).
* Golden glyph positioning tests.
* Baseline consistency tests.

---

## 11. Performance Notes

* Shaping is cached per run (text + style + size).
* Line breaking is linear in number of shaped glyphs.
* Rendering uses atlas fast path.
* Paragraph layout may be amortized: only re-run layout on text/style changes.

---

## 12. Security Considerations

* Unicode text may contain malformed sequences; shaping must validate inputs.
* No backend-specific logic must leak into line breaking.
* Avoid uncontrolled allocations for pathological input (e.g., thousands of spans).

---

## 13. Implementation Notes

### 13.1 Completed

Implementation in `src/core/paragraph.rs` provides:

#### Data Structures
* `FontFamily` - Font family identifier (wraps String)
* `TextStyle` - Per-span styling: family, size, weight, italic, color
* `Span` - Range + TextStyle for styled text segments
* `Paragraph` - Container with text + spans
* `ShapedGlyph` - Shaped glyph with logical coordinates
* `Run` - Shaped run with glyphs, metrics, style
* `Line` - Line of runs with width, ascent, descent, height, baseline

#### Pipeline Stages
* **Stage 1 - Span Segmentation**: `merge_spans()` merges adjacent spans with identical style
* **Stage 2 - Run Creation**: `create_runs()` shapes each span using `TextShaper` (rustybuzz)
* **Stage 3 - Line Breaking**: `break_and_assemble()` with cluster-aware breaking
* **Stage 4 - Line Assembly**: `assemble_line()` computes baseline alignment

#### Line Breaking Features
* Hard breaks on `\n` (recursive processing for multiple newlines)
* Soft breaks on whitespace (space, tab)
* Cluster-aware: uses `ShapedCluster.cluster` field to identify boundaries
* Forced breaks: when word exceeds max_width, breaks at cluster boundary

### 13.2 Tests Added

* `test_text_style_same_as` - Style comparison for merging
* `test_span_merging` - Adjacent span consolidation
* `test_empty_paragraph` - Empty text handling
* `test_single_line_no_wrap` - Unbounded width layout
* `test_hard_break_newline` - Multi-line with `\n`
* `test_line_metrics` - Ascent/descent/baseline computation
* `test_paragraph_with_spans` - Multi-style spans

### 13.3 Integration Notes

* Uses existing `TextShaper` from RFC-HAL-065 for shaping
* Uses existing `FontWeight` from RFC-HAL-051
* Output `Vec<Line>` ready for renderer consumption
* Does NOT modify existing `text_linebreaker.rs` (backwards compatible)
* Existing `TextBlock` widget continues to work with old path
