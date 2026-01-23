# RFC-HAL-176: Explicit Keyboard Authority Modes

**Status:** Draft
**Layer:** Interaction / Input Semantics
**Scope:** Keyboard routing, focus, capture, and authority transitions
**Depends on:** RFC-HAL-079, RFC-HAL-140, RFC-HAL-150, RFC-HAL-151
**Non-Goals:** Implementation, keybinding defaults, UI affordances

---

## 1. Problem Statement

Most GUI systems conflate three distinct concepts:

* focus (which widget is pointed at),
* capture (which widget consumes input),
* navigation (how the user moves intent across the UI).

This conflation causes:

* accidental state mutation during navigation,
* unreliable Escape semantics,
* focus traps,
* ambiguous keyboard ownership,
* inconsistent professional ergonomics.

Halcyon requires **explicit authority separation** to support high-precision, keyboard-centric workflows.

---

## 2. Core Concept

Halcyon introduces **Explicit Keyboard Authority Modes**.

Keyboard input is always routed according to a **single active authority mode**, never heuristically.

There are exactly two modes.

---

## 3. Authority Modes

### 3.1 Navigation Mode

**Definition:**
Keyboard input is interpreted as **navigation intent**, not state mutation.

**Properties:**

* No widget owns the keyboard.
* Keys traverse the focus graph.
* Widgets receive *no mutating input*.
* Navigation is side-effect free.

**Examples:**

* Arrow keys / hjkl move focus.
* Tab / Shift-Tab move focus.
* No text entry.
* No value changes.

---

### 3.2 Capture Mode

**Definition:**
Keyboard input is routed **exclusively** to a single widget.

**Properties:**

* A widget owns the keyboard.
* Keystrokes mutate widget state.
* Navigation keys are interpreted by the widget.
* Other widgets receive no keyboard input.

**Examples:**

* TextField consumes characters.
* Sliders consume arrows.
* Lists consume page navigation.

---

## 4. Authority Transitions

### 4.1 Entering Capture Mode

Capture mode is entered **explicitly** via intent.

Valid transitions:

1. **Keyboard-initiated capture**

    * `Enter`, `Space`, `i`, or equivalent.
    * Emits `RequestCapture(widget_id)`.

2. **Pointer-initiated capture (mitigation path)**

    * Pointer click on a widget **immediately captures** it.
    * Mouse interaction implies intent to edit.
    * This preserves mouse ergonomics without polluting keyboard semantics.

No implicit capture via focus alone is permitted.

---

### 4.2 Exiting Capture Mode

**Escape semantics are strict.**

* `Escape` **releases capture only**.
* No rollback.
* No cancellation.
* No state reset.
* No widget-specific behavior.

Effect:

* Emits `ReleaseCapture`.
* Returns system to Navigation Mode.
* Focus remains unchanged.

---

## 5. Explicit Non-Semantics

The following are explicitly forbidden:

* Escape meaning “cancel changes”
* Escape clearing text or reverting values
* Focus loss implicitly releasing capture
* Navigation keys mutating state outside Capture Mode
* Widgets stealing capture implicitly

If rollback or cancel behavior is desired, it must be modeled as an explicit widget-level intent, not bound to Escape.

---

## 6. Interaction with Existing Halcyon Architecture

This RFC is **purely semantic** and aligns with existing Halcyon primitives:

* Focus remains orthogonal to capture.
* Capture is a first-class authority, not a side effect.
* Interaction Domains remain intact.
* Intent routing remains the sole mutation mechanism.

This RFC introduces **no new widget behavior**, only **authority rules**.

---

## 7. Rationale

This model mirrors proven systems used by professionals:

* modal editors,
* CAD tools,
* trading terminals,
* advanced IDEs.

It optimizes for:

* precision,
* speed,
* predictability,
* zero accidental mutation.

Mouse workflows remain supported via pointer-initiated capture without compromising keyboard rigor.

---

## 8. Deferred Implementation

This RFC intentionally does **not** specify:

* keybinding defaults,
* UI indicators,
* visual affordances,
* widget-specific policies.

These are deferred until an explicit execution phase.

---

## 9. Summary

Keyboard authority in Halcyon is **explicit, exclusive, and mode-driven**.

* Navigation never mutates.
* Capture is intentional.
* Escape changes authority, not state.
* Mouse capture is allowed as a mitigation, not a shortcut.

This RFC is foundational and intentionally parked.

