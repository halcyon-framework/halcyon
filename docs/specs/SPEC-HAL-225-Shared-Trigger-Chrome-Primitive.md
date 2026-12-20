# SPEC-HAL-225: Shared Trigger Chrome Primitive (Visual-Only)

**Status:** Draft (Binding upon adoption)
**Layer:** Visual Primitives / Control Chrome
**Scope:** Paint/layout helpers only (no semantics)
**Applies To:** DropdownMenu trigger, ComboBox trigger, future button-like triggers
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-207, SPEC-HAL-208

---

## 0. Purpose

Define a shared, reusable trigger "chrome" primitive that unifies visual appearance only for button-like triggers across controls.

This SPEC exists to prevent:
- semantic reuse via "shared trigger widgets"
- behavior leakage between ComboBox / DropdownMenu
- state creeping into visuals

This is chrome, not a control.

---

## 1. Conceptual Definition

TriggerChrome is a pure visual primitive that:
- paints a trigger surface (background, border, focus ring)
- paints label + optional adornments (caret, icon)
- optionally computes intrinsic geometry

TriggerChrome is not a widget.

---

## 2. Public Surface

### Inputs (all explicit)

Provided per paint call by the owning control:
- `rect: RectF`
- `label: &str` (or pre-shaped run)
- state flags (all external):
  - `enabled: bool`
  - `hovered: bool`
  - `pressed: bool`
  - `focused: bool`
  - `open: bool` (visual-only)
- adornments:
  - caret on/off
  - optional icon
- theme access via PaintContext

### Outputs

- Emits paint commands only.
- May optionally return:
  - intrinsic height
  - content rects (label bounds, caret bounds)

---

## 3. Binding Invariants

### INV-225-A1: Zero Semantics Ownership

TriggerChrome must not open, close, select, infer, or decide anything.

---

### INV-225-A2: No Input Handling

No hit-testing, no events, no focus, no keyboard logic.

---

### INV-225-A3: No Persistent State

No cached geometry, flags, or remembered values.

---

### INV-225-A4: No Cross-Control Coupling

Must not depend on ComboBox, DropdownMenu, PopupMenu, or ContextMenu code.

---

### INV-225-A5: Deterministic Rendering

Same inputs → same pixels.

---

### INV-225-A6: Allocation Discipline

No per-frame allocation introduced by TriggerChrome itself.

---

## 4. Non-Goals

TriggerChrome does not define:
- keyboard behavior
- focus policy
- disabled semantics beyond visuals
- menu anchoring

---

## 5. Acceptance Criteria

- DropdownMenu can adopt TriggerChrome without gaining ComboBox semantics.
- ComboBox can later adopt TriggerChrome without behavior change.
- Visual consistency improves without architectural coupling.

## 6. Scoped standard menu-trigger appearance — 2026-12-20

**Status:** Adopted / Binding for this section. Earlier proposal status and unrelated control contracts are preserved.

**INV-225-STANDARD-CHROME.** The ordinary menu trigger uses the existing Theme control-chrome geometry, palette and density. Resolve its button-like surface under the existing RaisedClickable category, with the corresponding rounded surface, border and actual focus contour. For an ordinary non-round menu trigger, the contour radius is Theme::chrome_radius(RaisedClickable, Theme.radii.s, false), bounded by half the nonnegative allocated width and height; the palette result's radius and the legacy Button geometry token do not replace this rule. Its caption baseline, horizontal inset and trailing caret allocation belong to the same resolved control geometry. Its appearance must form a coherent family with ordinary Button and ComboBox in the same Theme; role-specific treatment remains explicit. Do not impersonate a Button appearance selector or change the ComboBox's editing/selection authority to obtain shared chrome.

**INV-225-TRUTHFUL-STATE.** The owning control supplies actual enabled, hover, press, open and focus-cue facts. Open may select the declared engaged surface; it never creates another input press. Disabled content remains readable and visibly unavailable. Focus contour follows the actual admitted focus cue and the same rounded perimeter, without changing allocation or hits.

**INV-225-EXISTING-OWNER.** Keep the existing stateless TriggerChrome paint helper and normal Theme/paint primitives. No new trigger Widget, input owner, action route, cache, parser or painter callback is introduced. Existing menu sessions, anchoring, keyboard behavior and resource/material admissions remain with their actual owners. Changes to paint values use existing retained invalidation.

**REQ-225-STANDARD-CHROME.** Inspect actual ordinary DropdownMenu triggers beside Button and ComboBox in Light/Dark at normal and constrained allocation, including disabled, hovered, open and focused states. Actual contours, caret/content clipping and baseline must be coherent. Qualify affected menu input/dismissal independently through the existing nearest owner witness.
