# SPEC-HAL-101: TextField Widget (Single-Line Text Input)

Single-Line Editable Text Widget: State, Interaction, Hit-Testing, Scrolling, Painting

**Status:** Stage-4 Implemented (Proper Frame Timing + Vertical Alignment)
**Author:** Daedalus

**Depends on:**

* SPEC-HAL-007 – State Model
* SPEC-HAL-009 – Event Routing & Hit Testing
* SPEC-HAL-018 – App Framework & Screens
* SPEC-HAL-020 – Action System (for “commit” hooks / bindings)
* SPEC-HAL-033/036 – Input Fusion & Coalescing
* SPEC-HAL-048 – Paragraph & Text Layout Engine
* SPEC-HAL-049 – Font Collections & Fallback Rules
* SPEC-HAL-050 – Unified Text Shaping Architecture
* SPEC-HAL-052 – Interactive Text Editing Model
* SPEC-HAL-090–099 – Layout Grid, Typography, Pointer, Input Precision
* SPEC-HAL-100 – Widget Interaction State Machine

**Planned follow-ups:**

* SPEC-HAL-055 – Clipboard, Undo/Redo & History Model
* SPEC-HAL-056 – Widget-Level IME Composition Model
* SPEC-HAL-057 – PasswordField / SecureEntry variants
* SPEC-HAL-058 – TextField Validation & Formatting Rules

---

## 0. Purpose

This SPEC defines the **single-line TextField widget** in Halcyon:

* The **state** it owns (document, selection, caret, scroll offset, focus flags, config).
* How it **maps events** (pointer + keyboard) into the SPEC-HAL-052 editing substrate.
* How **hit-testing** works in widget-local coordinates.
* How **caret + selection** are painted for a *single visual line* with horizontal scrolling.
* How it integrates with **input fusion**, **focus**, **action system**, and **grid/typography** rules.

Scope is strictly **single-line** editing with horizontal scroll, no wrapping.
Multi-line text areas will have their own SPEC; this one is the basic input box.

The main goal: give the coding agent a **lossless contract** so it **never re-invents selection rules or cluster math**.
All editing semantics live in SPEC-HAL-052; TextField is just the shell.

---

## 1. Role & Non-Goals

### 1.1 Role

TextField is the canonical:

* “Enter a value” widget: search bars, small forms, prefixes/symbols, numbers when we still use plain text.
* Single logical paragraph, single visual line at a time.
* May contain arbitrary Unicode; layout is still delegated to ParagraphEngine and text engine.

It must:

* Use **cluster-safe editing** from SPEC-HAL-052.
* Honor **word selection, double-click, triple-click** like a normal text input.
* Handle **horizontal overflow** by scrolling the content, never wrapping.
* Integrate cleanly with **focus, tab navigation, actions**.

### 1.2 Non-Goals

This SPEC does **not** cover:

* Multi-line editing or soft wrapping (that will be TextEdit / TextArea SPEC).
* Rich text (spans, inline widgets, syntax highlighting).
* IME composition details (preedit, candidate windows).
* Clipboard and undo/redo semantics.
* Password masking specifics beyond “masking exists”.

Those are separate SPECs stacked on top of this one.

---

## 2. Data Model (TextFieldState)

Everything here is widget-level state; editing logic and cluster invariants come from SPEC-HAL-052.

### 2.1 Core Types

The TextField widget owns a dedicated state struct:

```rust
/// Stateful backing for a single-line TextField widget.
pub struct TextFieldState {
    /// Editable document, single paragraph, UTF-8.
    pub document: TextDocument,        // or EditingState<SimpleTextBuffer> if we go pure-HAL-052

    /// Caret and selection, per SPEC-HAL-052.
    pub cursor: TextCursor,
    pub selection: Selection,

    /// Text layout cache for a single paragraph.
    pub layout: TextLayoutCache,

    /// Horizontal scroll offset, logical units (same space as x_logical).
    pub scroll_x: f32,

    /// Preferred X for vertical navigation (mostly unused for single-line,
    /// but kept for consistency with SPEC-HAL-052; can be reused by future variants).
    pub preferred_x: Option<f32>,

    /// Focus and interaction.
    pub is_focused: bool,
    pub is_enabled: bool,
    pub is_read_only: bool,

    /// Visual caret blinking.
    pub caret_visible: bool,
    pub last_blink: Instant,
    pub blink_interval: Duration,

    /// Pointer drag mode for selection (word/line semantics).
    pub drag_mode: TextFieldDragMode,

    /// Cached widget size for hit-testing and scroll behavior.
    pub bounds: Size,

    /// Cached last known text width (for scroll clamping).
    pub content_width: f32,

    /// TextField configuration (behavior & appearance).
    pub config: TextFieldConfig,
}
```

### 2.2 Drag Mode

Widget-level notion of what kind of drag is in effect.
Anchor is handled **here**, not in the substrate.

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextFieldDragMode {
    None,

    /// Single-click drag: character-based expansion.
    /// Anchor is the byte position set on mouse down.
    Character { anchor: usize },

    /// Double-click drag: word-based expansion.
    /// `initial` is the word boundary selected at double-click.
    Word { initial: WordBoundary },

    /// Triple-click drag: line-based expansion (whole line).
    /// `anchor_line` is logical line index; for TextField it's always 0,
    /// but we keep the shape identical to multi-line widgets.
    Line { anchor_line: usize },
}
```

### 2.3 Config

Behavioral and visual knobs. The agent must not improvise them; they’re declared here.

```rust
pub struct TextFieldConfig {
    /// Placeholder text when empty (not editable).
    pub placeholder: Option<String>,

    /// If true, mask characters for password entry.
    /// Rendering logic changes, underlying text and editing logic do not.
    pub is_password: bool,

    /// If true, select all text on first focus gained via pointer or Tab.
    pub select_all_on_focus: bool,

    /// If true, pressing Enter triggers a "commit" action (Action System)
    /// and does not insert a newline (TextField is always single-line).
    pub commit_on_enter: bool,

    /// If Some, forcibly restrict text length to this many bytes (UTF-8).
    /// Editing operations must clamp inserts.
    pub max_len_bytes: Option<usize>,

    /// Horizontal text alignment inside the field (before scroll).
    pub align: TextAlign, // Left, Center, Right

    /// Internal padding between widget rect and text region.
    pub padding: f32,

    /// Colors, radii and thicknesses follow typography/color SPECs.
    pub colors: TextFieldColors,
}
```

Where:

```rust
pub enum TextAlign {
    Left,
    Center,
    Right,
}

pub struct TextFieldColors {
    pub bg_normal: Color,
    pub bg_focused: Color,
    pub bg_disabled: Color,

    pub border_normal: Color,
    pub border_focused: Color,
    pub border_error: Color,

    pub text_normal: Color,
    pub text_disabled: Color,

    pub placeholder: Color,
    pub selection: Color,
    pub caret: Color,
}
```

These are wired into the global semantic palette, but the widget treats them as given.

---

## 3. Geometry & Hit-Testing

### 3.1 Text Region

Given the widget rect `R`:

```text
R.x, R.y, R.width, R.height
```

Text region:

```text
text_x0 = R.x + padding
text_y0 = R.y + padding
text_width  = R.width  - 2 * padding
text_height = R.height - 2 * padding
```

All hits and rendering are defined relative to this region.

### 3.2 Coordinate Spaces

1. **Widget-local**: `(local_x, local_y)` from pointer event.
2. **Text-region-local**: `(tx, ty) = (local_x - padding, local_y - padding)`.
3. **Scrolled text space**: logically, the text starts at `x = -scroll_x` from the left edge.
   So when hit-testing, we feed `tx + scroll_x` into the layout / cluster hit-test.

### 3.3 Hit-Testing to Caret Index

Given widget-local `(local_x, local_y)`:

1. Transform to text-region:

   ```text
   tx = local_x - padding
   ty = local_y - padding
   ```

2. Clamp `ty` to the vertical extent of the single visual line:

    * TextField always has at least one line in layout (`line_index = 0`).
    * Clicking above or below still hits that line.

   ```text
   line_index = 0
   ```

3. Effective X for cluster map (accounting for scroll):

   ```text
   x_for_hit = tx + scroll_x
   ```

4. Call into layout/cluster helpers (SPEC-HAL-052):

   ```rust
   let boundaries = state.layout.boundaries();
   let lines = state.layout.lines(); // single visual line for TextField
   let pos = hit_test(boundaries, lines, x_for_hit, /* y ignored or 0.0 */ 0.0);
   ```

5. Clamp:

   ```rust
   let pos = pos.min(state.document.len());
   ```

This is **the only** place the widget converts pointer coordinates into a byte index.

---

## 4. Focus & Lifecycle

### 4.1 Focus Acquisition

TextField becomes focused when:

* Pointer **Down** inside its rect (primary button), and it’s enabled.
* Focus traversal (Tab / Shift+Tab) chooses it (via App Framework rules).

On focus:

* `state.is_focused = true`

* If `config.select_all_on_focus` and the field was previously unfocused:

  ```rust
  state.selection.anchor = 0;
  state.selection.head   = state.document.len();
  state.cursor.pos       = state.document.len();
  ```

* `state.caret_visible = true`

* `state.last_blink = now`

### 4.2 Blur

On blur (focus moved elsewhere or widget disabled):

* `state.is_focused = false`
* `state.drag_mode = TextFieldDragMode::None`
* Selection is retained (copy-on-blur is allowed); caret is simply not painted.

### 4.3 Enabled vs Read-Only

* `is_enabled == false`:

    * No pointer focus acquisition.
    * No edits allowed.
    * Selection and caret movement may be allowed **only** via pointer (like a read-only label) if we decide so, but by default for TextField we can say: **no interaction**, it’s visually disabled.

* `is_read_only == true` while enabled:

    * Focus allowed.
    * Selection allowed (pointer & keyboard).
    * Editing calls (insert/delete) are ignored or short-circuited.

This detail is important for search bars and logs.

---

## 5. Pointer Interaction Semantics

### 5.1 Single Click (Primary Button, No Modifiers)

On `PointerDown` with primary button inside widget rect:

1. Request focus (if enabled).

2. Compute `pos = hit_test_local_to_index(local_x, local_y)` as per §3.

3. If `Shift` is not pressed:

    * Collapse selection:

      ```rust
      state.selection.anchor = pos;
      state.selection.head   = pos;
      state.cursor.pos       = pos;
      state.cursor.preferred_x = None;
      ```

4. If `Shift` **is** pressed:

    * If selection is empty:

        * Anchor = old `cursor.pos`, head = `pos`.

    * Else: anchor stays, only head moves to `pos`.

5. Set drag mode:

   ```rust
   state.drag_mode = TextFieldDragMode::Character { anchor: state.selection.anchor };
   ```

6. Capture pointer (primary button) via EventContext.

### 5.2 Drag (Character-wise)

On `PointerMove` while primary button down:

* If `drag_mode == Character { anchor }`:

    1. Compute `pos` via hit-test.
    2. Clamp as usual.
    3. Update:

       ```rust
       state.selection.anchor = anchor;
       state.selection.head   = pos;
       state.cursor.pos       = pos;
       state.cursor.preferred_x = None;
       ```

* Selection is purely expanded/shrunk; anchor does not move.

### 5.3 Double-Click (Word Selection)

Double-click uses **existing click-count** from fused events + optional `PointerEventKind::DoubleClick`, but semantics are:

On double-click at `(local_x, local_y)`:

1. Compute `pos` via hit-test.

2. Compute word boundaries per SPEC-HAL-052:

   ```rust
   let wb = find_word_at(boundaries, text, pos);
   ```

3. Set selection and cursor:

   ```rust
   state.selection.anchor = wb.start;
   state.selection.head   = wb.end;
   state.cursor.pos       = wb.end;
   state.cursor.preferred_x = None;
   ```

4. Drag mode:

   ```rust
   state.drag_mode = TextFieldDragMode::Word { initial: wb };
   ```

### 5.4 Double-Click + Drag (Word-wise)

On `PointerMove` while primary button down and `drag_mode == Word { initial }`:

1. Compute `pos` via hit-test.

2. Compute current word boundary:

   ```rust
   let current = find_word_at(boundaries, text, pos);
   ```

3. Determine range:

    * If `current.start <= initial.start`:

      ```rust
      start = current.start;
      end   = initial.end;
      ```

    * Else:

      ```rust
      start = initial.start;
      end   = current.end;
      ```

4. Update:

   ```rust
   state.selection.anchor = start;
   state.selection.head   = end;
   state.cursor.pos       = end;
   state.cursor.preferred_x = None;
   ```

### 5.5 Triple-Click (Line Selection)

For TextField, there is exactly **one logical line** (line 0).

On triple-click:

1. `line_index = 0`.

2. Compute logical line boundaries per SPEC-HAL-052:

   ```rust
   let lb = find_line_boundary(boundaries, line_index);
   ```

   For TextField, this is basically `[0, text.len())` unless we allow internal `\n`, but TextField semantics say: no newline insertion.

3. Set selection:

   ```rust
   state.selection.anchor = lb.start; // usually 0
   state.selection.head   = lb.end;   // usually text.len()
   state.cursor.pos       = lb.end;
   state.cursor.preferred_x = None;
   ```

4. Drag mode:

   ```rust
   state.drag_mode = TextFieldDragMode::Line { anchor_line: line_index };
   ```

### 5.6 Triple-Click + Drag (Line-wise)

For single-line TextField, triple-click drag degenerates to “select-all and stay that way”; dragging has no new line to expand to.

Implementation:

* `drag_mode == Line { anchor_line: 0 }` and any drag keep selection at `[0, text.len())`.

This keeps behavior consistent with multi-line text areas but trivial here.

### 5.7 Pointer Up

On `PointerUp` (primary button):

* `state.drag_mode = TextFieldDragMode::None`
* Release pointer capture.

---

## 6. Keyboard Semantics (Single-Line)

Keyboard behavior is strictly derived from SPEC-HAL-052 with **single-line constraints**.

### 6.1 Movement Without Shift

If `is_focused && is_enabled`:

* `Left` / `Right`:

    * Use `move_left_collapse`, `move_right_collapse` from editing.rs.
    * This handles breaking out from selection: Left → start, Right → end.

* `Home`:

    * Move to logical line start (`move_home`).

* `End`:

    * Move to logical line end (`move_end`).

* `Ctrl+Left` / `Ctrl+Right`:

    * `move_word_left`, `move_word_right`.

* `Up` / `Down`:

    * For TextField, **no vertical movement** is needed.
    * Options:

        * No-op (recommended default).
        * Or later: pass focus upward/downward via App Framework (but that’s outside this SPEC).

After any movement without Shift:

* Selection cleared.
* `cursor.pos` set by the editing function.
* `cursor.preferred_x` updated inside editing.rs as needed.

### 6.2 Movement With Shift

Same as SPEC-HAL-052:

* First Shift-movement:

    * Anchor = old `cursor.pos`.
    * Head = new position.

* Subsequent Shift-movement:

    * Anchor unchanged, head moves.

`Shift` variants:

* `Shift+Left` / `Shift+Right` → `move_left_select`, `move_right_select`.
* `Ctrl+Shift+Left` / `Ctrl+Shift+Right` → `move_word_left_select`, `move_word_right_select`.
* `Shift+Home` / `Shift+End` → `move_home_select`, `move_end_select`.

### 6.3 Deletion

TextField never inserts newlines. So:

* `Enter` never inserts `\n`.

Deletion operations:

* If selection non-empty:

    * Backspace/Delete both delete `[start, end)` and collapse at `start`.

* If selection empty:

    * `Backspace`:

        * Delete cluster before cursor (`TextEditOp::Backspace` / `apply_edit_op` or `apply_delete_word_back` when with Ctrl).

    * `Delete`:

        * Delete cluster at cursor (`TextEditOp::Delete` / `apply_delete_word_forward` when with Ctrl).

All mutation calls must:

1. Use the **existing** `apply_*` functions from editing.rs with **fresh cluster boundaries**.
2. On success:

    * `document.mark_modified()`
    * `layout.invalidate()`
    * `cx.invalidate_layout()` (or an equivalent “needs layout” flag).

### 6.4 Character Input

On `KeyCode::Character(ch)` or text input events:

* If `is_read_only`: ignore.

* If `max_len_bytes` is set:

    * Compute potential new length; if it’d exceed, ignore or partially accept (up to max) — define this clearly in implementation.

* Insert via:

  ```rust
  let boundaries_vec = state.layout.boundaries().to_vec();
  apply_insert_op(
      state.document.content_mut(),
      &mut state.selection,
      &mut state.cursor,
      &boundaries_vec,
      &s,
  );
  ```

Then mark document modified, invalidate layout, reset caret blink.

### 6.5 Enter Key

TextField is always single-line.

On `Enter`:

* If `config.commit_on_enter` is true:

    * Do **not** insert newline.
    * Invoke an action or callback:

        * Example: `cx.emit_action(TextFieldCommit(self.id))` or use Action System.

* If `commit_on_enter` is false:

    * Recommended: no-op in TextField.
    * Multi-line widgets will handle newline insertion.

---

## 7. Horizontal Scrolling Behavior

TextField must maintain `scroll_x` such that the caret and (optionally) selection remain visible.

### 7.1 Content Width

After layout rebuild (`TextLayoutCache::rebuild`):

* `state.content_width = layout.content_width()`

### 7.2 Visible Region

Text region width: `text_width`.

Visible horizontal range in text space:

```text
visible_start = scroll_x
visible_end   = scroll_x + text_width
```

### 7.3 Keeping Caret Visible

After any operation that changes `cursor.pos`:

1. Find caret cluster:

   ```rust
   let boundaries = state.layout.boundaries();
   let cluster = visual_cluster_for_pos(boundaries, state.cursor.pos);
   let caret_x = cluster.x_logical;
   ```

2. Define a small margin inside visible region (optional, but nice): `margin = text_width * 0.1` clamped to some min/max.

3. Adjust `scroll_x`:

    * If `caret_x < visible_start + margin`:

      ```rust
      scroll_x = (caret_x - margin).max(0.0);
      ```

    * If `caret_x > visible_end - margin`:

      ```rust
      scroll_x = (caret_x + margin - text_width).max(0.0);
      ```

4. Clamp:

   ```rust
   let max_scroll = (state.content_width - text_width).max(0.0);
   scroll_x = scroll_x.clamp(0.0, max_scroll);
   ```

**Resize boundary clarification — JC incident contract, 2026-10-24:** Section
7.1 uses the existing layout-cache scroll extent, which already includes trailing
caret space; the glyph-boundary width used for text placement is unchanged.
Visibility considers the complete caret interval and is settled after viewport
resize as well as cursor movement. Clamp to the current extent before early
returns; optional margins remain best-effort within that bound. Full containment
is required whenever the text viewport is at least as wide as the caret. Below
that width, including zero, scrolling remains finite, nonnegative and bounded,
without claiming impossible full visibility. Shrink and restoration do not change
text, cursor, selection, focus, Capture or callbacks.

### 7.4 Hit-Testing with Scroll

Reminder: hit-test uses `x_for_hit = tx + scroll_x`.
So clicking to the right of visible area will move caret near the rightmost visible cluster; text will scroll as the caret moves.

---

## 8. Painting Semantics

Painting has three layers:

1. **Background + border**
2. **Selection + text**
3. **Caret + debug overlay (optional)**

### 8.1 Background & Border

* Background color chosen from:

    * `bg_disabled` if not enabled.
    * `bg_focused` if focused and enabled.
    * Otherwise `bg_normal`.

* Border:

    * `border_focused` if focused & enabled.
    * `border_error` if external validation marks field as invalid.
    * `border_normal` otherwise.

Rounded rect and radii come from typography/layout SPECs; TextField just consumes.

### 8.2 Selection Painting

Text selection is drawn as a solid rect under the text.

Given:

* `selection.start()`, `selection.end()` from SPEC-HAL-052 helper.
* Single line `line_index = 0`.

Steps:

1. Get clusters:

   ```rust
   let boundaries = layout.boundaries();
   let lines = layout.lines(); // one line
   let line = &lines[0];
   ```

2. Find the first cluster that intersects selection:

    * A cluster intersects `[sel_start, sel_end)` if:

      ```text
      cluster.byte_end > sel_start && cluster.byte_start < sel_end
      ```

3. Compute `x0` and `x1` in text space:

    * `x0` = `x_logical` of the first intersecting cluster (or caret’s cluster if selection is degenerate).
    * `x1` =

        * Either `x_logical` of the first cluster whose `byte_start >= sel_end`,
        * Or `line.width` if selection goes to the end.

4. Convert to widget coordinates, accounting for scroll:

   ```rust
   let visible_x0 = x0 - scroll_x;
   let visible_x1 = x1 - scroll_x;
   ```

5. Clamp to visible region `[0, text_width]` and draw a rect:

   ```rust
   let sel_rect = RectF::new(
       R.x + padding + visible_x0.max(0.0),
       R.y + padding,
       (visible_x1 - visible_x0).max(2.0).min(text_width),
       line.height,
   );
   ```

6. Use `colors.selection` for fill and a Z-order above background but below text.

### 8.3 Text Painting

Text is drawn once, scrolled horizontally.

1. Determine the displayed string:

    * If `is_password`:

        * Do **not** change underlying text, but shape a string of mask characters of equal grapheme count (e.g. `"●●●●"`).
        * Or use a single glyph repeated per cluster.

    * Else:

        * Use `state.document.text()`.

2. Use layout lines and runs:

    * `TextLayoutCache` should already be computed for the full line.
    * Instead of reshaping substrings, the ideal is to reuse existing glyph runs and draw them offset by `-scroll_x`.

3. Effective draw offset:

   ```text
   draw_x = R.x + padding - scroll_x
   draw_y = R.y + padding
   ```

4. For each run in the single line:

    * Ask text engine to draw it at `(draw_x, draw_y)`, with `colors.text_normal` or `colors.text_disabled`.

Placeholder:

* If document is empty and placeholder is set and field is not focused:

    * Draw placeholder text instead of actual text, **without** scrolling, in `colors.placeholder`.

### 8.4 Caret Painting

Caret is shown if:

* `is_focused == true`
* `is_enabled == true`
* `selection.is_empty() == true`
* `caret_visible == true`

Steps:

1. Get caret cluster for current `cursor.pos`:

   ```rust
   let boundaries = layout.boundaries();
   let cluster = visual_cluster_for_pos(boundaries, state.cursor.pos);
   ```

2. Compute x in text space and then in widget space:

   ```text
   caret_x_text = cluster.x_logical
   caret_x_vis  = caret_x_text - scroll_x
   ```

3. Caret rect:

   ```rust
   let line = &layout.lines()[0];
   let caret_rect = RectF::new(
       R.x + padding + caret_x_vis,
       R.y + padding,
       1.5,               // caret thickness (from typography SPEC)
       line.height,
   );
   ```

4. Draw with `colors.caret`.

Blinking:

* `update_blink()` toggles `caret_visible` every `blink_interval` when focused.
* Any cursor movement / selection change calls `reset_blink()` to force caret visible.

---

## 9. Edge Cases & Constraints

1. **Empty text**:

    * Hit-test always returns position `0`.
    * Caret at `0`.
    * Placeholder displayed if configured.

2. **Max length**:

    * If `max_len_bytes` is set and insertion would exceed:

        * Either reject whole insert, or truncate to available space.
        * SPEC decision: simplest first — reject entire insert; do not partially accept.

3. **Non-printable characters**:

    * Editing substrate may allow them; TextField does not add them intentionally.
    * If present (e.g. pasted later when clipboard is wired): they are shaped and drawn as usual.

4. **Scroll clamping**:

    * If content shrinks (deletions), after layout rebuild, `scroll_x` must be clamped again to `[0, max_scroll]`.

5. **Read-only**:

    * All selection and caret movement allowed.
    * Any mutation call becomes a no-op, but still keeps invariants valid.

---

## 10. Implementation Plan (Stages for Claude)

This is the part you hand directly to the coding agent.
Every stage must compile and keep all existing tests green.

### Stage 1 – Minimal TextFieldState Skeleton

* Add `TextFieldState` and `TextFieldConfig` structs with fields from §2.

* No behavior yet, just `new()` and basic defaults:

    * `padding = 4.0`
    * `is_enabled = true`
    * `is_read_only = false`
    * `blink_interval = 530ms` (match current).
    * Default colors via some `TextFieldColors::default()` from palette.

* No widget implementation yet; just types.

### Stage 2 – Widget Shell & Layout

* Add `TextField` struct wrapping `TextFieldState` and an internal `WidgetInternalId`.

* Implement `Widget for TextField`:

    * `layout`:

        * Rebuild `layout` when `document.version()` or width changes.
        * Compute `content_width = layout.content_width()`.
        * Set `bounds` and return `LayoutResult` with min one-line height.

    * `paint`:

        * Background + border only for now.
        * No text/selection/caret yet.

* Add constructors:

    * `TextField::new()`
    * `with_text`, `with_placeholder`, `with_password`, `with_max_len`, `with_align`.

### Stage 3 – Hit-Testing and Pointer Down/Up

* Implement `hit_test_local_to_index` as in §3.

* Implement:

    * `handle_pointer_down(local_x, local_y, click_count, modifiers, cx)`.
    * `handle_pointer_move(local_x, local_y)`.
    * `handle_pointer_up(cx)`.

* Wire them into `Widget::handle_event` for `Event::Pointer`:

    * Use `cx.click_count()` for click count.
    * Support `PointerEventKind::DoubleClick` explicitly as `click_count=2`.
    * Triple-click via `click_count=3` from fusion layer (no separate kind required).

* Implement drag modes per §5, but do not paint yet.

### Stage 4 – Keyboard Handling (No Mutation)

* Implement `handle_key`:

    * Movement only: left/right, home/end, Ctrl+left/right, plus Shift variants.

    * Use existing editing.rs functions:

        * `move_left_collapse`, `move_left_select`, etc.

    * No deletion or insertion yet.

* Wire `handle_key` from `Widget::handle_event` when focused.

* Ensure selection invariants still hold after movement.

### Stage 5 – Caret & Selection Painting

* Implement `paint_selection` and `paint_caret` per §8.

* Integrate them into `Widget::paint` after background.

* Add caret blinking:

    * `update_blink()` called from `layout`.
    * `reset_blink()` called on any movement or click.

* Make selection behavior match SPEC-HAL-052 exactly.

### Stage 6 – Text Insertion & Deletion

* Hook character input:

    * `KeyCode::Character(ch)` → insert if allowed.
    * `KeyCode::Space` → insert `" "` if allowed.
    * `KeyCode::Backspace` / `Delete` → use `apply_edit_op` / `apply_delete_word_*` with cluster vector.

* Respect `max_len_bytes` when inserting.

* After mutation:

    * `document.mark_modified()`
    * `layout.invalidate()`
    * `cx.invalidate_layout()`
    * `reset_blink()`

### Stage 7 – Horizontal Scrolling

* Implement `scroll_x` logic:

    * Compute `content_width` from `layout`.
    * Adjust `scroll_x` on:

        * Layout changes.
        * Any caret movement or click that moves caret.
        * Clamp to `[0, max_scroll]`.

* Modify hit-test and paint to account for `scroll_x` exactly as in §7.

* Add small margin logic around caret when scrolling.

### Stage 8 – Commit-on-Enter & Read-Only

* Implement `commit_on_enter`:

    * If `config.commit_on_enter` and Enter pressed:

        * Emit an action or call a callback via Action System.
        * No mutation to document.

* Implement `is_read_only`:

    * Block all mutation paths when true (insert/delete/word-delete).

* Implement `is_enabled`:

    * Disable focus acquisition and pointer capture when false.
    * Paint disabled colors.
