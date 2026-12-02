# SPEC-HAL-218: DropdownMenu Control Invariants

**Status:** Binding  
**Layer:** Control / Action Surface  
**Scope:** DropdownMenu control only  
**Ground Truth:** SPEC-HAL-201, SPEC-HAL-206, SPEC-HAL-207, SPEC-HAL-216, SPEC-HAL-217

---

## 0. Purpose

This SPEC defines **engine-grade invariants** for the DropdownMenu control.

A DropdownMenu is an **action selector**, not a value selector.

This SPEC exists to prevent DropdownMenus from drifting into:
- ComboBox-like value controls
- implicit state containers
- navigation or hierarchy authorities

DropdownMenu is **about choosing an action**, not storing a choice.

---

## 1. Conceptual Definition

A **DropdownMenu** is a control that:

- presents a compact trigger (usually a button-like affordance)
- opens a menu of **actions**
- emits **one explicit action** per user selection
- immediately closes after selection

It must **never**:
- retain selected state
- expose a persistent value
- synchronize with application models
- masquerade as a ComboBox

---

## 2. Relationship to Other Controls (Non-Overlapping)

| Control        | Purpose                         | Persistent Value |
|---------------|----------------------------------|------------------|
| ComboBox      | Select **value** from options    | Yes              |
| DropdownMenu  | Select **action** to execute     | No               |
| PopupMenu     | Display action list (surface)    | No               |
| ContextMenu   | Context-bound action list        | No               |

**DropdownMenu ≠ ComboBox.**  
If the result must be remembered, synchronized, or displayed as a value — **DropdownMenu is forbidden**.

---

## Invariant Class A — Ownership & Authority

### INV-A1: No Value Ownership

DropdownMenu does not own:
- selected values
- last chosen items
- remembered state

It emits **actions only**.

---

### INV-A2: No Model Synchronization

DropdownMenu must not:
- read application models
- write persistent state
- participate in FormBinder or value binding

---

## Invariant Class B — Action Semantics

### INV-B1: Exactly-One Action Emission

Each menu activation emits:
- **at most one action**
- synchronously
- deterministically

No multi-select.
No batching.
No chaining.

---

### INV-B2: Immediate Dismissal

After an action is chosen:
- the menu closes immediately
- no lingering state is preserved

---

### INV-B3: No Implicit Defaults

DropdownMenu must not:
- auto-select a default action
- re-emit the last action
- assume a preferred choice

Every emission is explicit.

---

## Invariant Class C — Input & Interaction

### INV-C1: Explicit Trigger

DropdownMenu opens only via:
- pointer activation
- keyboard activation (Enter / Space)

No hover-open by default.

---

### INV-C2: Keyboard Parity

Keyboard interaction must fully mirror pointer behavior:
- open
- navigate
- select
- dismiss

---

### INV-C3: Escape Cancels Silently

Pressing Escape:
- closes the menu
- emits no action

---

## Invariant Class D — Visual & Layout Contract

### INV-D1: Compact Trigger

DropdownMenu exposes a **single compact trigger**:
- typically button-like
- may include label + caret

It is not a list control.

---

### INV-D2: Menu Is a Popup Surface

The opened menu:
- uses PopupMenu infrastructure
- owns no layout outside its surface
- does not reflow surrounding UI

---

### INV-D3: No Value Display

The trigger must not display:
- the last selected action
- any “current choice” state

If such display is needed → wrong control.

---

## Invariant Class E — Menu Structure

### INV-E1: Flat or Hierarchical Actions

DropdownMenu may present:
- flat action lists
- hierarchical submenus

Hierarchy is **structural only**, not semantic state.

---

### INV-E2: Submenus Are Navigational

Submenus:
- exist only to reach actions
- do not represent categories or values

---

## Invariant Class F — Disabled & Availability Semantics

### INV-F1: Disabled Is Absolute

When disabled:
- trigger does nothing
- menu cannot open
- no action emitted

---

### INV-F2: Per-Action Availability

Individual actions may be:
- disabled
- hidden

This affects **visibility and activation only**, not structure.

---

## Invariant Class G — Determinism & Safety

### INV-G1: Deterministic Emission

Given the same:
- menu structure
- input sequence

The same action is emitted.

---

### INV-G2: No Per-Frame Allocation

Idle and steady interaction must not allocate.

---

### INV-G3: Invariant Supremacy

No invariant may be violated for:
- convenience
- platform imitation
- UX expectations

New behavior requires a new SPEC.

---

## 3. Non-Goals (Explicit)

This SPEC does **not** define:
- visual styling
- animation behavior
- menu positioning heuristics
- accessibility narration

These are layered concerns.

---

## 4. Summary (Non-Normative)

- DropdownMenu selects **actions**, never values
- No persistence, no memory, no binding
- One action → one emission → immediate close
- Clear separation from ComboBox semantics

This SPEC locks DropdownMenu as a **pure, honest action selector**.

## Explicit icon-only action trigger (2026-12-02)

**Status:** Binding scoped visual qualification of INV-D1/D3 under
HAL-404/405. DropdownMenu may explicitly replace its label/caret artwork
with a centered registry icon in the same single trigger allocation,
including distinct caller-authored Light/Dark icons resolved from the
actual current Theme. Retain a descriptive action-surface name and use
ordinary TooltipHost in the consumer. This does not grant selected-value
ownership, last-action memory, or model binding. Menu marks are supplied
by their existing owners.

The icon-only variant omits the caret compartment and seam. Preserve the
ordinary trigger material, including admitted SdfV3, existing focus,
availability and popup/activation/dismissal behavior. Bound the centered
ordinary toolbar-size icon to the actual rect/clip. Missing icon lookup
must retain an identifiable descriptive fallback. Preserve the existing
text trigger and all its APIs/consumers. Add only the necessary compatible
explicit construction surface, using existing pure chrome and icon
lowering. No new menu, renderer or interaction owner.

Admit two conventional monochrome built-in symbols through the existing
IconBuilder/registry/validation path: SUN (IconId 22, "sun") and MOON
(IconId 23, "moon"). Preserve every existing IconId. Verify recognizable
bounded geometry, an open crescent interior and actual rendered ink at
normal and fractional scales. No adoption of other Proposed HAL-265
clauses. Qualify actual ordinary and SDF trigger input, clipping, focus,
menu selection/dismissal and settled reuse.

### Exact sun and moon optical correction (2026-12-02)

The previous faceted filled crescent is rejected. Both theme symbols
shall use the same refined monochrome outline family. Keep the 24 x 24
viewbox, stable SUN/MOON identities, Base layer color, the existing
14-logical-pixel trigger size and actual-theme color resolution. Use
2.0 viewbox units of stroke width (7/6 logical px at the trigger size).
Do not enlarge or alter the trigger allocation.

Use the existing IconBuilder::arc_stroke primitive, which emits cubic
Bezier segments, not a sampled polygon. Use separate simple filled arc
layers rather than relying on an unsupported hole or self-intersecting
contour. The normative authoring geometry is:

SUN:
- Outline circle: center (12,12), centerline radius 4.5, width 2.0.
  Two separate semicircular arc layers, angles 0..180 and 180..360.
- Eight radial rays, equally spaced at angles 0,45,...,315 degrees.
  Each centerline extends from radius 7.5 to radius 10.0 about (12,12).
  Width 2.0, straight square ends, using IconBuilder::line.
  Group four axial rays in one Base layer and four diagonal rays in
  another. Compute the diagonal endpoints from those radii and angles;
  they are computed geometry, not manually rounded polygon vertices.

MOON:
- Outer contour centerline: center (12,12), radius 9.0, arc from
  -90 to -360 degrees (negative sweep, through left and bottom to
  the right tip), width 2.0.
- Inner concave contour centerline: center (21,3), radius 9.0,
  arc from 90 to 180 degrees, width 2.0.
- Each contour is its own Base layer. In a third Base layer add
  radius-1.0 circles at (12,3) and (21,12) to round the two joins.
  All arcs follow the existing screen-coordinate angle convention.
  This is an outlined crescent with a clear unfilled body, not the
  previous solid angular crescent.

Both icons retain IconRole::Action and IconRenderMode::Fill because
the builder emits the actual filled stroke geometry. No fonts, raster
assets, new painter or renderer changes. Validate the existing registry
and complexity contract. At 1x, 1.25x and 2x, inspect the real ordinary
and SDF trigger output for uninterrupted smooth contours, round moon
joins, open negative spaces, distinct sun rays and legible contrast.
Check the real TODO trigger in both themes. Replace obsolete
polygon-specific test expectations with the new geometry, not weaker
ink-only tests. This is the selected optical reference; do not
substitute other proportions or broaden the icon inventory.
