# RFC-HAL-053: IME Composition Model

Inline Composition, Pre-Edit Text, Candidate Windows, Commit/Cancel Semantics

Status: Draft
Author: Daedalus
Depends on:

* **RFC-HAL-052** (Interactive Text Editing Model)
* **RFC-HAL-048** (Paragraph & Text Layout Engine)
* **RFC-HAL-050** (HarfBuzz Integration)
* **RFC-HAL-033/036** (Input Fusion & Coalescing)
* **RFC-HAL-009** (Event Routing)

Planned follow-ups:

* RFC-HAL-054 (TextField Architecture & Editable Paragraph Node)
* RFC-HAL-055 (Undo/Redo Model)
* RFC-HAL-056 (Clipboard Integration)

---

## 1. Summary

This RFC defines Halcyon’s **IME (Input Method Editor) composition model**, covering:

* Pre-edit text (ongoing composition)
* Composition spans and temporary shaping
* Integration with ParagraphEngine
* Mapping OS-level IME events → Halcyon text editing pipeline
* Candidate window positioning (optional, provided by OS)
* Commit/cancel semantics
* Cursor behavior during composition
* Selection merging rules

IME is required for:

* CJK input (Chinese, Japanese, Korean)
* Complex-script keyboard entry (Indic, Thai)
* Phonetic input (Zhuyin, Pinyin)
* Predictive composition
* OS-provided autocorrect / candidate systems

This RFC defines **how Halcyon must treat IME events**, and how they integrate into the authoritative editing model defined in RFC-HAL-052.

---

## 2. Motivation

All serious UI frameworks need:

* Inline IME composition
* Accurate positioning of composition text
* Stable pre-edit caret
* Synchronized commit/cancel with text editing model

Current Halcyon has:

* No IME integration
* No concept of pre-edit text
* No support for IME caret or composition spans

IME MUST NOT be simulated with normal text insertion — that leads to corrupted text, broken clusters, or lost candidate-state metadata.

We need a dedicated IME subsystem.

---

## 3. Requirements & Invariants

### 3.1 Functional requirements

* R1: Support inline pre-edit text with composition styling.
* R2: Pre-edit glyphs must be shaped normally (HarfBuzz).
* R3: Composition does not modify the underlying text until commit.
* R4: Cancelling composition restores the previous editing state.
* R5: Cursor must move inside composition region if needed.
* R6: IME events must not corrupt grapheme or cluster boundaries.
* R7: Selection logic must integrate with IME:

    * starting composition deletes selection
* R8: Pre-edit region must be visually distinguished (underlines, colors).

### 3.2 Event invariants

* I1: OS IME events are authoritative:

    * BeginComposition
    * UpdateComposition
    * CommitComposition
    * CancelComposition
* I2: Halcyon never guesses composition state.
* I3: All IME text must pass UTF-8 validation.
* I4: Composition may consist of multiple clusters.

### 3.3 Editing invariants

* E1: EditingState stores:

    * underlying text
    * composition text
    * composition cursor
* E2: Composition text is shaped separately but integrated visually into paragraph.
* E3: ParagraphEngine sees composition text as a temporary span.

---

## 4. Data Model

### 4.1 CompositionState

```
pub struct CompositionState {
    pub active: bool,
    pub text: String,              // pre-edit text
    pub cursor: usize,             // position inside composition text (UTF-8 boundary)
    pub underline: CompositionDecoration,
}
```

### 4.2 CompositionDecoration

```
pub enum CompositionDecoration {
    Underline,
    DotUnderline,
    Highlight(Color),
    None,
}
```

These indicate IME visual feedback (platform-dependent).

### 4.3 EditingState extension

```
pub struct EditingState {
    pub text: String,
    pub cursor: TextCursor,
    pub selection: Option<TextSelection>,
    pub composition: Option<CompositionState>,
}
```

### 4.4 ParagraphEngine integration

Composition text becomes an inserted span:

```
… underlying text before cursor …
[composition text]  <-- special style
… underlying text after cursor …
```

But underlying text does NOT change until commit.

---

## 5. IME Event Model

Halcyon’s internal event model must handle IME-specific types:

### 5.1 BeginComposition

Triggered by OS IME start event.

Behavior:

* If selection exists → delete selection.
* Create `composition = CompositionState { active=true, text="", cursor=0 }`.
* Cursor remains at boundary inside composition.

### 5.2 UpdateComposition(text, caret_pos, decoration?)

Triggered when IME updates candidate string.

Behavior:

* composition.active must be true.
* Replace `composition.text` with new pre-edit string.
* Update `composition.cursor = caret_pos` (cluster boundary).
* Update decoration (underline/highlight).
* Underlying text remains unchanged.

ParagraphEngine is re-run to display composition visually.

### 5.3 CommitComposition(text)

Triggered when IME finalizes the pre-edit text.

Behavior:

* Delete selection if exists (already done at begin).
* Insert `text` at cursor.position.
* cursor.position moves to end of inserted text.
* composition = None.

### 5.4 CancelComposition

Triggered when IME abandons pre-edit text.

Behavior:

* composition = None.
* Underlying text remains unchanged.
* Cursor remains where it was at begin.

---

## 6. Rendering of Composition Text

Composition text must:

* Use paragraph shaping with special span style.
* Typically drawn with:

    * underline
    * highlighted background
    * dotted underline

### 6.1 Special composition span style

```
TextStyle {
    families: same as base style,
    weight: same,
    italic: same,
    font_size: same,
    color: base color,
    composition_decoration: Some(decoration)
}
```

Decoration is applied in the renderer (not ParagraphEngine).

### 6.2 Cursor inside composition

Cursor is drawn inside the composition span at:

```
composition.byte_cursor_position → cluster boundary
```

---

## 7. Cluster-Safe IME Cursor Handling

Cursor inside composition text must follow cluster boundaries determined by:

* Composition text → shaped independently
* HarfBuzz clusters → authoritative
* ParagraphEngine merges composition glyphs temporarily

Cursor Left/Right inside composition:

* Move within composition text clusters, not underlying text.

When exiting composition (commit/cancel), cursor jumps back to underlying text boundary.

---

## 8. Composition & Selection Interactions

### 8.1 If selection exists when composition begins:

Behavior:

```
delete selection
cursor = selection.anchor
start composition at cursor
```

### 8.2 During composition

Selections cannot span across composition boundaries.
If user tries to select underlying + composition region simultaneously:

* Selection applies only to composition text (expected IME behavior).

### 8.3 After commit

A new selection is not created; cursor ends at end of committed text.

---

## 9. Hit-Testing With Composition Text

Hit-testing must:

* Treat composition glyphs as part of text flow.
* Map pointer position → cluster start in:

    * composition text if pointer hits composition glyphs
    * underlying text otherwise

Separate mapping needed for:

* underlying clusters
* composition clusters

ParagraphEngine merges both for visual layout; hit-test uses merged cluster list.

---

## 10. Integration With ParagraphEngine

ParagraphEngine must treat composition text as a temporary span inserted at runtime.

Pipeline:

```
underlying text  
insert: composition text at cursor.position  
shaping  
cluster creation  
line breaking  
visual assembly  
```

Composition spans should not affect:

* line metrics across paragraphs
* font fallback caches
* resolved font faces

Composition spans are ephemeral.

---

## 11. Backend Integration

IME composition is not backend-specific.
Native backends (DirectWrite, CoreText, FreeType) have **no awareness** of composition state.

IME handling occurs purely inside:

* EditingState
* ParagraphEngine
* Renderer (for decoration)
* Event routing

---

## 12. Migration Plan

### Phase 0 — Extend EditingState with composition field

Infra only.

### Phase 1 — Handle Begin/Update/Commit/Cancel IME events

Map OS IME events → Halcyon events.

### Phase 2 — Integrate composition shaping

ParagraphEngine merges composition span.

### Phase 3 — Cursor + selection rewrite

Composition-aware cursor logic.

### Phase 4 — Hit-testing support

Cluster mapping includes temporary composition clusters.

### Phase 5 — Render-time decoration

Underline, highlight, IME-caret.

### Phase 6 — Full TextField integration

Finish in RFC-HAL-054.

---

## 13. Testing Strategy

* Japanese Hiragana → Kanji conversion sequences.
* Korean Hangul composition (NFC):

    * ㄱ + ㅏ → 가
    * full multi-step sequences
* Chinese Pinyin → Hanzi
* Candidate cycling without commit
* Cancel mid-sequence
* Insert composition into middle of paragraph
* RTL text with IME (Arabic shaping)

---

## 14. Performance Notes

* Composition re-layout is cheap; text size small.
* Composition updates must be near-instant.
* Shaping via HarfBuzz is fast enough for real-time IME.

---

## 15. Security Considerations

* UTF-8 validation mandatory.
* Composition text must not escape visual bounds.
* IME-provided offsets must be validated (no OOB).
