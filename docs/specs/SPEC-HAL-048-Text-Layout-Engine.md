# SPEC-HAL-048: Paragraph & Text Layout Engine

Status: Implemented
Author: JC
Amended: 2026-09-13 — SPEC-HAL-359 requires explicit producer-owned Z on every visible draw.
Amended: 2026-09-21 — Retired the unimplemented background-bounds/prepass requirement for the current grayscale renderer.

Depends on:

* **SPEC-HAL-006** (Text & Font System)
* **SPEC-HAL-047** (Native Text Rendering Backends)
* **SPEC-HAL-001** (Core Architecture)
* **SPEC-HAL-008** (Layout Engine)

Related:

* **SPEC-HAL-049** (Font Collections & Fallback Rules)
* **SPEC-HAL-051** (FontManager & Font Resolution)
* **SPEC-HAL-065** (TextShaper)

---

## 1. Purpose

This SPEC defines Halcyon's **Paragraph Layout Engine**:

* Multi-line text layout with word/cluster line breaking
* Per-span styling (font size, weight, color)
* Runs grouped by font face
* Integration with TextEngine for shaping
* Proper baseline alignment across runs
* Text alignment (left, center, right)

The ParagraphLayoutEngine is the **canonical** multi-line text layout system. The legacy `LineBreaker` in `text_linebreaker.rs` is deprecated.

---

## 2. Architecture Overview

The paragraph layout pipeline consists of:

```
Paragraph (text + spans)
    ↓
ParagraphLayoutEngine::layout()
    ↓ (receives shaper from TextEngine)
Vec<Line> (runs with metrics)
    ↓
Widget paint() → TextEngine::shape() + draw()
    ↓
SceneGraph (push_text only)
    ↓
Renderer (glyph rasterization)
```

**Key architectural invariant**: The paragraph engine is **font-agnostic**. It receives a shaper from the TextEngine and performs layout operations without embedding, loading, or managing fonts.

---

## 3. TextEngine as the Sole Shaper Source

The **only** allowed source of a `TextShaper` is the `TextEngine`.

### TextEngine Trait

```rust
pub trait TextEngine {
    fn measure(&mut self, text: &str, font_size: f32) -> (f32, f32);
    fn metrics(&mut self, text: &str, font_size: f32) -> TextMetrics;
    fn shape(&mut self, text: &str, font_size: f32) -> GlyphRun;
    fn draw(
        &mut self,
        run: &GlyphRun,
        x: f32,
        y: f32,
        color: Color,
        z_index: ZIndex,
        builder: &mut SceneBuilder,
    );

    /// Optional access to the underlying TextShaper.
    /// Engines that own a shaper (like FontManagerTextEngine) override this.
    fn shaper(&self) -> Option<&TextShaper> {
        None
    }
}
```

### Architectural Laws

1. **ParagraphLayoutEngine always receives the shaper from the TextEngine.**
2. **Widgets NEVER construct shapers.**
3. **Core NEVER includes fonts.** (Font embedding occurs in `platform/`, not `core/`.)
4. **Shaping only occurs via TextEngine.**

Implementations:
- `FontManagerTextEngine` returns `Some(&self.shaper)` from `shaper()`
- `BackendTextEngine` returns `Some(&self.shaper)` from `shaper()`

---

## 4. Paragraph Data Model

### 4.1 Paragraph

```rust
pub struct Paragraph {
    pub text: String,
    pub spans: Vec<Span>,
}
```

### 4.2 Span

```rust
pub struct Span {
    pub range: Range<usize>,  // Byte range into paragraph text
    pub style: TextStyle,
}
```

### 4.3 TextStyle

```rust
pub struct TextStyle {
    pub font_family: FontFamily,
    pub font_size: f32,
    pub weight: FontWeight,
    pub italic: bool,
    pub color: Color,
}
```

### 4.4 Run

A run is contiguous text with uniform style and a single font face.

```rust
pub struct Run {
    pub range: Range<usize>,
    pub style: TextStyle,
    pub font_id: u64,
    pub glyphs: Vec<ShapedGlyph>,  // Logical coordinates
    pub metrics: TextMetrics,
    pub width: f32,
}
```

### 4.5 Line

```rust
pub struct Line {
    pub runs: Vec<Run>,
    pub width: f32,      // Total width in logical pixels
    pub ascent: f32,     // Maximum ascent among runs
    pub descent: f32,    // Maximum descent among runs
    pub height: f32,     // ascent + descent
    pub baseline: f32,   // Offset from line top (equals ascent)
}
```

### 4.6 TextAlign

```rust
pub enum TextAlign {
    Left,    // Default for LTR text
    Center,
    Right,   // Default for RTL text
}

impl TextAlign {
    pub fn offset(&self, line_width: f32, container_width: f32) -> f32;
}
```

---

## 5. Layout Pipeline (with TextEngine::shaper)

### Widget Layout Phase

**TextBlock::layout()** executes:

1. Build `Paragraph::from_plain_text(text, size, color)`
2. Get shaper from `cx.text_engine.shaper()`
3. Call `ParagraphLayoutEngine::layout(&paragraph, shaper, &params)`
4. Store resulting `Vec<Line>` as paragraph lines
5. Compute height as sum of `line.height`

### ParagraphLayoutEngine::layout()

```rust
pub fn layout(
    paragraph: &Paragraph,
    shaper: &TextShaper,
    params: &LayoutParams,
) -> Vec<Line>
```

The layout function performs four stages:

**Stage 1 — Span Segmentation**
- Merge adjacent spans with identical style
- Ensure coverage of full paragraph

**Stage 2 — Run Creation**
- For each span:
  - Shape text using provided shaper
  - Produce `Run { glyphs, metrics, width }`

**Stage 3 — Line Breaking**
- Cluster-aware breaking (not byte/char aware)
- Hard breaks on `\n`
- Soft breaks on whitespace (space, tab)
- Forced breaks when word exceeds max_width

**Stage 4 — Line Assembly**
- Compute line metrics: `ascent = max(run.metrics.ascent)`, `descent = max(run.metrics.descent)`
- `height = ascent + descent`
- `baseline = ascent`

---

## 6. Paint Pipeline (with TextEngine::shape + draw)

**TextBlock::paint()** executes:

1. For each Line in stored lines:
   - Compute x_offset via `TextAlign::offset(line.width, container_width)`
   - Compute line position: `(rect.x + x_offset, rect.y + cumulative_y)`
2. For each Line, extract text substring via run ranges
3. Re-shape substring via `cx.text_engine.shape(&line_text, font_size)`
4. Draw via `cx.text_engine.draw(&run, x, y, color, z_index, scene)`, where the
   layout-owning widget supplies an explicit Z value strictly above every
   overlapping primitive that the text must cover (SPEC-HAL-359 / SPEC-PM-007)
5. Advance cumulative_y by `line.height`

**Note**: No glyph runs are stored in the widget. Shaping occurs at paint time for each line. This accepts redundant shaping for architectural integrity.

---

## 7. Renderer Compositing Boundary

Text layout exposes no background-reconstruction bounds API. The former requirement for:

```rust
fn text_background_bounds(&self) -> Rect
```

was never implemented and is retired. Current grayscale text rendering consumes glyph coverage, color, clip, and producer-owned Z without a background prepass.

This does not change shaping or metrics. SPEC-HAL-064 and SPEC-HAL-067 remain future, not-implemented LCD/subpixel designs; any future layout-facing background-reconstruction contract requires new authority rather than being inferred from this retired API.

---

## 8. Interaction with FontResolver (High-Level Notes)

For multi-font paragraphs with fallback, use:

```rust
ParagraphLayoutEngine::layout_with_fonts(
    paragraph: &Paragraph,
    font_manager: &FontManager,
    params: &LayoutParams,
) -> Vec<Line>
```

This integrates with SPEC-049/SPEC-051:

- Font resolution uses `FontResolver` which queries `FontManager`
- Missing glyph detection (glyph_id == 0) triggers fallback
- Runs are split and re-shaped with fallback fonts
- All font lookup and glyph selection are consistent with FontManager

**ParagraphEngine relies on the TextShaper provided by the active TextEngine. All font fallback, font lookup, and glyph selection are guaranteed to be consistent with FontManager and NativeFontBackend.**

---

## 9. SceneGraph Integration (push_text Only)

### SceneGraph Contract

SceneGraph only stores **logical text nodes** via `push_text`:

```rust
pub struct TextNode {
    pub position: Point,
    pub text: String,
    pub font_size: f32,
    pub color: Color,
    pub z_index: ZIndex,
}
```

### SceneGraph Must NOT Store

- Glyph IDs
- Glyph positions
- Font fallback information
- Pre-shaped glyph data
- Per-glyph SceneNode variants

**No `PreShapedTextNode` or equivalent structures are ever permitted.**

The SceneGraph is a logical representation. All shaping and glyph-level operations occur in the Renderer.

---

## 10. Renderer Integration (Unchanged)

The Renderer receives `SceneGraph` containing `TextNode` entries.

For each TextNode:

1. Shape text using platform backend
2. Rasterize glyphs on-demand into atlas
3. Build GPU quads with atlas UV coordinates
4. Apply pixel-perfect snapping at physical coordinates

The Renderer owns the glyph atlas and performs all physical-coordinate operations.

---

## 11. Removed Legacy Mechanisms

The following are **removed** or **deprecated**:

| Removed | Replacement |
|---------|-------------|
| `LineBreaker` | `ParagraphLayoutEngine` |
| `LineModel` | `Line` struct |
| Embedded fonts in core | Fonts in `platform/` only |
| Scene-node-level shaping | Renderer-level shaping |
| Glyph-level scene nodes | `TextNode` with logical text |
| `embedded_shaper()` helpers | `TextEngine::shaper()` |
| OS fallback in layout | `FontResolver` in platform |
| fontdb/glyphon in paragraph | TextShaper abstraction |

---

## 12. Implementation Guarantees

### Positional Invariants

1. **Shaping produces absolute logical positions inside a Line**
2. **Drawing uses `(x, y)` based on widget rect**
3. **Renderer performs pixel snapping at physical coordinates**
4. **No glyph-level absolute positioning is stored anywhere upstream of Renderer**

### Alignment & Measurement Rules

1. Horizontal alignment computed via `TextAlign.offset(width, container_width)`
2. Lines carry: `width`, `height`, baseline metrics from `TextMetrics`
3. Layout remains fully in logical pixels throughout the paragraph engine

### Strict Warning Clause

> **No part of the text system may bypass TextEngine for shaping or font resolution. SceneGraph and Renderer must never contain glyph-level structures. ParagraphEngine is font-agnostic and must never embed or load fonts.**

---

## 13. Future Extensions (RichText Spans)

Future SPECs will add:

- **SPEC-HAL-050**: HarfBuzz integration for complex shaping (RTL, ligatures)
- **Rich text spans**: Mixed styles within paragraphs with proper run splitting
- **Inline elements**: Images, links, custom widgets within text flow
- **Selection/editing**: Cursor positioning and text selection APIs

The current architecture supports these extensions without breaking changes.

---

## Appendix: Implementation Location

| Component | Location |
|-----------|----------|
| TextEngine trait | `src/core/text_engine.rs` |
| ParagraphLayoutEngine | `src/core/paragraph.rs` |
| TextShaper | `src/core/text_shaper.rs` |
| FontManagerTextEngine | `src/platform/font_manager_text_engine.rs` |
| FontResolver | `src/platform/font_resolver.rs` |
| FontManager | `src/platform/font_manager.rs` |
| TextBlock widget | `src/widgets/text_block.rs` |
| SceneGraph | `src/core/scene.rs` |
