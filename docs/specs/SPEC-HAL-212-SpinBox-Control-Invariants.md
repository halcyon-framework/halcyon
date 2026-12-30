# SPEC-HAL-212: SpinBox Control Invariants

**Status:** Binding  
**Layer:** Widget Contract  
**Scope:** SpinBox (numeric increment / decrement control)  
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-207, SPEC-HAL-208, SPEC-HAL-210

---

## 0. Purpose

This SPEC defines **engine-grade invariants** for the SpinBox control.

A SpinBox is a **numeric value editor** with explicit increment/decrement affordances.
It combines **direct value input semantics** with **step-based adjustment**, without hiding
or inventing behavior.

This SPEC exists to prevent SpinBoxes from becoming:
- mini state machines
- implicit validators
- magic numeric widgets with hidden rules

SpinBox must remain **boring, explicit, and predictable**.

---

## 1. Conceptual Definition

A SpinBox represents a **single scalar numeric value**.

It allows the user to:
- increment
- decrement
- optionally type (if a text surface is present)

It must **never**:
- guess intent
- auto-correct silently
- infer ranges
- manage formatting policies implicitly

---

## Invariant Class A — Ownership & Authority

### INV-A1: Value Is External

SpinBox does not own the authoritative value.

It emits **explicit change intents** only.
The application layer owns the value.

---

### INV-A2: No Hidden State

SpinBox must not store:
- cached numeric history
- accumulated deltas
- derived state

All visible state is derived from the current value.

---

### INV-A3: No Async Ownership

SpinBox must not:
- debounce internally
- delay commits
- animate toward values

All timing belongs outside.

**INV-A4: Tree-owned text entry.** When direct text editing is supported, SpinBox uses the stable WidgetTree-owned TextField child and qualified engine session of HAL-101 section 2.4. SpinBox owns numeric value/domain, edit-start state and existing explicit parsing/commit/cancel/step behavior, never the child's Widget or editing state. Owned draft observations are not numeric authority. Runtime force-commit and draft replacement must use the explicit qualified owner boundary before emitting their result; no silent queue or stale draft is permitted. Numeric alignment, immediate exactly-once value emission and INV-A3's prohibition of animation toward numeric values remain. The separate motion extension remains inactive until jointly adopted.

**INV-A4: Shared Value-Entry Text Presentation Only.** Only an already active SpinBox text-entry region may consume HAL-101 section 8.4.6 after its ownership admission. INV-A3 continues to prohibit debounce, delayed commits and animation toward numeric values; its timing exclusion permits only this existing engine-owned finite text/caret projection. Increment/decrement, numeric domain, parsing, alignment and exactly-once explicit emission remain unchanged. Centered text does not become eligible for left-aligned P6/P7 presentation.

**FORBID-A4.** No numeric value smoothing, timing-dependent stepping, hidden commit or duplicated TextField engine.

The closed host adapter preserves this widget's current command, resolver/value/tag, callback and clear/reset order under HAL-101 section 2.5; ordinary standalone TextField Enter/Cancel shall not replace host policy. Runtime child-dependent API calls require the scoped owner context; no no-context peer replacement or silently queued sync is admitted.

---

## Invariant Class B — Numeric Semantics

### INV-B1: Explicit Numeric Domain

SpinBox operates on a declared numeric domain:

- integer or floating-point
- optional min / max
- explicit step

No implicit defaults.

---

### INV-B2: Step Is Declarative

Increment/decrement behavior uses a **declared step**.

No acceleration.
No variable step size.
No modifier-key magic unless explicitly specified.

---

### INV-B3: No Silent Clamping

If a change would exceed bounds:

- behavior must be explicit (reject / clamp / no-op)
- default behavior must be documented

Silent correction is forbidden.

---

## Invariant Class C — Input & Commit Semantics

### INV-C1: Explicit Change Emission

SpinBox emits a change only when:

- increment/decrement is activated
- text input commits (if supported)

No emission on hover, focus, or layout.

---

### INV-C2: Exactly-Once Per Action

Each user action produces **at most one change emission**.

No cascading or repeated emission.

---

### INV-C3: No Auto-Commit Guessing

SpinBox must not infer commit points.

If text editing exists:
- commit is explicit (Enter / focus loss if defined)

---

## Invariant Class D — Visual & Layout Contract

### INV-D1: Three Logical Regions

A SpinBox consists of:
- value display region
- increment control
- decrement control

These regions must be visually and semantically distinct.

---

### INV-D2: Label Ownership (Optional)

If a label exists:
- it is owned by the SpinBox
- it is non-interactive
- clicking label does **not** change value

(Label ≠ toggle)

---

### INV-D3: Hit Regions Are Exact

Increment/decrement hit regions must be precise.

No full-row accidental activation.

---

### INV-D4: Single-owner button/value seams (2026-11-23)

A standalone SpinBox projects exactly one border at each internal seam
between the numeric TextField region and its decrement/increment controls.
The shared TextField input surface paints those internal borders; the SpinBox
paints only the two button zones' top and bottom segments and the outer left
and right edges. The complete control uses the existing layout-cached region
geometry and physical-pixel snapping. Closed button-zone borders overlapping
the TextField's own edges are forbidden.

This is a paint-ownership clarification only. Preserve the unchanged
CellIntegrated presentation, stable tree-owned editor, value/step semantics,
existing Focus/Capture, text selection, disabled behavior, and exact region
hit testing.

## Invariant Class E — Keyboard Semantics

### INV-E1: Arrow Keys Are Explicit

If arrow keys are supported:
- Up = increment
- Down = decrement

No acceleration.
No wrapping.

---

### INV-E2: Modifier Keys Are Inert

Unless explicitly specified, modifiers do nothing.

No hidden Shift / Ctrl semantics.

---

## Invariant Class F — Disabled & Focus Semantics

### INV-F1: Disabled Is Absolute

When disabled:
- no emission
- no value change
- visual state only

---

### INV-F2: Focus Does Not Change Value

Gaining or losing focus must not mutate value.

---

## Invariant Class G — Binding & Integration

### INV-G1: Application-Layer Binding

SpinBox integrates via **explicit binding / emission**, not polling.

---

### INV-G2: No Self-Synchronization

SpinBox never reads from models directly.
It reacts only to provided value props.

---

## Invariant Class H — Determinism & Safety

### INV-H1: Deterministic Behavior

Given the same input sequence and values,
SpinBox behavior is identical.

---

### INV-H2: No Per-Frame Allocation

No allocations during idle or steady interaction.

---

### INV-H3: Invariant Supremacy

No invariant may be violated for:
- “better UX”
- “platform parity”
- “expected behavior”

New behavior requires a new SPEC.

---

## 2. Non-Goals (Explicit)

This SPEC does **not** define:
- number formatting
- locale rules
- text parsing strategies
- value display precision

Those belong to higher-level abstractions.

---

## 3. Summary (Non-Normative)

- SpinBox is a **strict numeric editor**
- No magic, no inference, no guessing
- Every change is explicit
- Application owns meaning

This SPEC locks SpinBox as a **mechanical control**, not a smart one.

Scoped composite-editor adoption — 2026-10-29: the composite-editor additions and replacements in this document are Binding under the supervising technical reviewer's coordinated adoption, with JC's final ownership and veto retained. The exact three source bindings and adopted scope remain in the retained adoption record. No implementation or conformance result is asserted; all unrelated declared statuses remain unchanged.

## Scoped unified Light SpinBox body amendment (2026-12-01)

**Status: Adopted / Binding.** The maintainer replaces the visibly
three-piece standalone Light material with one continuous numeric input
body. This supersedes INV-D4 only for the ordinary standalone Light
presentation. HAL-012's coordinated unified input material amendment
owns the exact visual recipe, single exterior shell, subdued internal
dividers and value-region-only focus/capture underline. The SpinBox
paint owner emits this complete assembly surface; the existing real
tree-owned embedded TextField supplies its normal content, never a
second independent outer shell. Existing region allocations, three
semantic roles and precise hit testing remain unchanged. INV-D4
continues to govern unaffected Dark and CellIntegrated presentation.

## Stock Dark desktop stepper (2026-12-29)

**Status: Adopted / Binding.** For stock Dark standalone SpinBox, the
HAL-012 desktop stepper is one trailing 16 logical pixel column inside
the numeric assembly. This replaces the earlier INV-D4 allocation and
seam recipe in that scope. Reserve the value region to its left. Split
the stepper into upper Increment and lower Decrement halves. The shared
midpoint belongs to Decrement. Keep arrow centers and all hit regions
inside their actual allocation, including under narrow constraints. Keep
one outer shell, a single vertical separator, one local horizontal rule
and 7 by 4 arrows. Retain the actual owner for value focus and Capture.
Right-align the displayed value and the real resident editor with the
same inset. Preserve scrolling of overlong input.

Use the same layout-owned regions for editor allocation, display,
pointer, hover, touch and cursor feedback. Keep three exact logical
targets and the label exclusion. A live palette switch must update
geometry and editing alignment together without replacing the editor.
Preserve existing explicit alternatives, Light and CellIntegrated
geometry and divider ownership, decimal and integer editing behavior,
keyboard steps, clamp, cancellation and exactly-once emission.

## Stock Light desktop presentation (2026-12-29)

**Status: Adopted / Binding under HAL-012 INV-012-DESKTOP-PARITY.**
The ordinary desktop stepper, right-aligned resident editor, measured
fit and matching hit regions apply to Light as in Dark. Preserve the
separate Intermediate30, explicit-width and integrated allocations.

## Numeric units and the standalone desktop allocation (2026-12-30)

**Status: Adopted / Binding.** This extension implements the numeric unit slot in HAL-012 INV-012-DESKTOP-CONTROLS and its Light counterpart. It preserves INV-A4, INV-C1 through INV-C3, all existing label behavior and the three actions under INV-D1 through INV-D3.

**INV-212-UNIT.** The application may supply a single-line unit of measure through `SpinBox::with_unit`. The last supplied text replaces the previous unit. Empty text clears it. The unit is display content of the same SpinBox. It never becomes part of the numeric string, selection, clipboard value, domain, keyboard input, commit payload or step operation. No conversion or parsing of units occurs. Keep `with_label` as an independent, external, noninteractive caption. The two can coexist. An existing SpinBox without a unit keeps its behavior and presentation.

**INV-212-UNIT-FIT.** Layout owns the numeric and unit extents, the resident editor allocation and the matching pointer regions. Inside a standalone desktop SpinBox with a unit, place the unit immediately after the right-aligned numeric text and before the trailing step column. At Regular allocate a stable slot of about 28 logical pixels for a short unit using measured 12 px subdued text and the shared baseline. Use the existing disabled ink and respect explicit typography. The unit belongs inside the continuous input face. It has no border, step, separate action or edit target. Neither value text nor its real active editor may cover the unit or extend over a step. Keep the existing stepper seam, midpoint and hit ownership.

Reserve the separate external caption when present. For this numeric assembly use the ordinary intrinsic numeric and step extents plus the measured unit slot, growing the numeric region to honor a finite lower width bound left after the caption, bounded by the actual available width. A tight 150 by 26 Regular standalone desktop allocation for 1450 with rpm and no external caption fills all 150 pixels and ends in a 16 pixel step column. A loose maximum alone never requests expansion. Preserve the existing narrow-step policy and numeric usability when constrained. Reduce and clip the unit before displacing necessary numeric or step content. Never extend across the available clip. Other existing geometries keep their step arrangement and the same separation of display content from editing. There is one layout and interaction path for both palettes. Changing theme cannot replace the retained editor or discard a draft.

**REQ-212-UNIT.** Verify the measured mark, numeric and unit extents, rightmost step hits and editor on an actual SpinBox, including constrained and ordinary layouts, both palettes, retained editing and the existing label and no-unit paths. Qualify the real Control Room consumer in native and browser presentation.
