# SPEC-PM-011: Overlay Text Rendering Pipeline Mismatch

**Status:** Active
**Series:** SPEC-PM (Pathology & Mistake Prevention)
**Layer:** Meta-Architecture / Failure Law
**Owner:** Core Architecture
**Audience:** Widget, Renderer
**Applies To:** Any widget with paint_overlay that renders text

---

## 0. Pathology Name

**Overlay Text Rendering Pipeline Mismatch**

Also known as:
- "Text invisible in popup"
- "Labels don't show in overlay"
- "cx.text_engine.draw() doesn't work in overlay"

---

## 1. Summary of the Failure

Widgets rendering text inside `paint_overlay()` using
`cx.text_engine.draw()` produce invisible text. The text
pipeline's `draw()` method emits text nodes at z=0
(LAYER_CONTENT), which is behind the overlay background
blocker. The text is painted but occluded.

This failure appeared in ColorPickerField's OK/Cancel
button labels, which were invisible despite correct
positioning and colors.

---

## 2. Root Cause

The overlay paint context operates at z-indices
LAYER_OVERLAY (100) and above. The standard text drawing
path (`cx.text_engine.draw()`) emits text at the default
content layer, not at the caller's overlay z-index. The
text exists but is buried under the overlay background.

---

## 3. Prevention Rules

**RULE-PM-011-1: All overlay text MUST use
push_text_with_backgrounds.**

Never use `cx.text_engine.draw()` inside `paint_overlay()`.
Always use:
```rust
cx.scene.push_text_with_backgrounds(
    &run, x, y, color,
    vec![],                    // or with background spans
    LAYER_OVERLAY + 2,         // must be overlay z-index
    None,
);
```

**RULE-PM-011-2: Overlay text z-index MUST be
LAYER_OVERLAY + 2.**

LAYER_OVERLAY + 2 is the proven working z-index for overlay
text (used by DatePickerWidget's embedded text). Higher
values (e.g., +3, +4) may fail depending on batcher text
batch boundaries. Always use +2 unless a specific higher
layer is verified to work.

**RULE-PM-011-3: Popup background blocker MUST be at
LAYER_OVERLAY + 1.**

The background blocker (TextBackgroundSpan technique)
must be at LAYER_OVERLAY + 1, below overlay text at +2.

---

## 4. Affected Systems

- ColorPickerField popup buttons
- DatePickerField popup buttons (future)
- Any future overlay popup with text labels

---

## 5. Forbidden Patterns

FORBID-PM-011-1: `cx.text_engine.draw()` inside any
`paint_overlay()` implementation.

FORBID-PM-011-2: Overlay text at z-index below
LAYER_OVERLAY + 1 (will be behind background blocker).
