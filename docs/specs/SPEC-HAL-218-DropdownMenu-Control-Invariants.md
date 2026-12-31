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
Icon artwork does not alter the trigger allocation. The separately governed trigger height follows "Trigger height alignment with ordinary Button (2026-12-05)" below.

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

## Trigger caption baseline alignment (2026-12-05)

**Status: Binding, scoped visual correction.** Ordinary and opted SdfV3 DropdownMenu text triggers, including the descriptive text fallback of an unavailable icon, use the same control-caption baseline as ordinary Button.

For the actual displayed font size, obtain the current TextEngine ascent/descent and compute:

```text
baseline_y = rect.y + compute_control_text_baseline_y(
    rect.height, ascent, descent, theme.typography.baseline_offset
)
caption_origin_y = baseline_y - ascent
```

Use the ordinary TextEngine drawing path with this origin. If icon fallback has reduced the font size to fit, use metrics for that actual reduced size. Centering a caption by ShapedText::height/run.height/line-height or an application-specific pixel offset is not an admitted substitute.

Apart from the separately governed trigger height alignment below, preserve the allocated control/hit rectangle, natural trigger height, horizontal label/caret compartments, seam and centered vector icon, clips, explicit Z, material publication, focus/capture, enabledness and action/menu behavior. This caption correction changes text placement only. The existing pure TriggerChrome helper follows this same scoped caption rule when consumed by DropdownMenu; no global adoption of Draft HAL-104/225 or renderer/font/rasterizer redesign is implied.

Qualification compares real ordinary Button and DropdownMenu caption baselines at equal control geometry under the same typography, with a nonzero Theme baseline offset, ordinary and SDF paths, enabled/disabled projection and fitted descriptive fallback. Actual current native and headed Web TODO output must show Actions/Sort aligned within their triggers and consistently with New task; do not simulate alignment by moving the toolbar or caret.

## Trigger height alignment with ordinary Button (2026-12-05)

**Status: Binding, scoped layout correction.** Under the same current Theme, TextEngine and vertical constraints, ordinary and SdfV3 DropdownMenu triggers use the natural height of a standard text Button with no instance padding or typography override. This replaces the fixed 30-logical-unit trigger height and the earlier clauses preserving that allocation; it does not change ordinary Button sizing.

During DropdownMenu layout, obtain font metrics at the current theme.typography.font_size and compute:

```text
content_height = compute_control_line_height(
    theme.typography.line_height, metrics, theme.typography.baseline_offset
)
natural_height = content_height + 2 * theme.geometry.button.padding_y
height = natural_height.min(constraints.max_height).max(constraints.min_height)
```

Reuse the existing pure control-line-height helper and Theme metric values directly. Do not resolve DropdownMenu through BUTTON_BODY or ButtonAppearanceContract, construct a Button, invent Button facts, add a second metric schema, or infer height from paint. Do not substitute theme.geometry.button.height, a replacement fixed constant, or an application-specific height override for actual text metrics.

Preserve existing text-trigger width negotiation. For the icon-only trigger, the preferred width is the resolved height above, bounded by the existing horizontal constraints; it remains square wherever those constraints permit. Preserve the existing vector icon size and clipping, descriptive fallback, horizontal label/caret partition, seam, local Z and caption baseline rule. Layout remains the sole geometry owner. Paint, hit testing, material requests and popup anchoring consume the resulting actual trigger rectangle without independent offsets or enlarged hit regions.

Enabledness, hover, open state, focus, capture and material availability do not select a different height. Retain all action emission, menu navigation, dismissal, ownership and retained-lifetime behavior. Theme metrics and parent constraints remain authoritative; this clause adopts no general density policy or Draft/Proposed HAL-091/094/096B/104/225 contract.

Qualification must compare actual ordinary Button and DropdownMenu layout results and aligned bounds in the same centered toolbar, including text and icon triggers, ordinary/SdfV3 selection, current Light/Dark themes, existing density variants, changed actual font metrics/nonzero baseline offset and constrained heights. Tests must exercise real layout rather than assign identical paint rectangles. Current native and headed-Web TODO output must visibly align New task, Actions, Sort and the theme trigger in the normal toolbar while their existing menu and Button behavior remains usable. Preserve and identify earlier caption-only evidence as evidence of its original inputs.

## Stock Dark trigger height (2026-12-29)

**Status: Adopted / Binding.** The stock Dark fit rule in HAL-012
"Stock Dark control height and font fit" replaces the additive padding
step of the 2026-12-05 formula for those same stock inputs. Keep the
trigger aligned with the actual standard Button via the shared pure
metric rule. The other input, icon, popup and qualification requirements
remain in force.

## Stock Light desktop presentation (2026-12-29)

**Status: Adopted / Binding under HAL-012 INV-012-DESKTOP-PARITY.**
The desktop stock trigger height and padding reserve extend to Light.
Keep the same Button, popup, caption, adornment and override owners.

## Stock text triggers for command menus (2026-12-31)

**Binding correction under HAL-012.** A stock desktop DropdownMenu with the ordinary text and disclosure presentation shares the visual treatment of the standalone, non-editable ComboBox trigger at the same allocation. This supersedes the ordinary raised Button material, text weight, disclosure depiction and horizontal compartment metrics for that case only. The trigger remains the sole command-menu owner. Its label always names the action family. There is no stored command selection, current option, text editor, value change, implicit command or new input owner. Preserve the existing HAL-218 trigger height and width negotiation, full trigger hit extent, text baseline rule, current font fitting, activation, dismissal and focus policy.

**INV-218-ORDINARY-TRIGGER.** Reuse the stock selector's common pure visual operations, ordinary selector surface and perimeter, body text treatment and padding, separated trailing compartment, snapped inset divider and centered stroked chevron. Preserve the existing one-pixel physical rule, stock stroke width 1.25, default half extents 3 and 1.5 logical pixels, and caption clip. Point down at rest and up when the owning menu is open. An open menu does not change the allocation or label position. Resolve hover, enablement, focus cue and Capture from that trigger's own admitted facts. Opening is neither pointer press nor focus acquisition. A current focus or Capture cue stays truthful in both palettes. No overlapping caption and disclosure, clip escape, second focus perimeter or clipped caption bleed through the arrow at narrow widths. The stock Dark and Light layouts are identical.

Preserve explicit nonstock appearance and geometry, existing icon-only including descriptive fallback, selected SdfV3 including its pending fallback, and unchanged non-menu uses of TriggerChrome. Preserve existing editable, integrated, joined, frosted, marked and custom ComboBox behavior, overrides and popup admission. No dependence on an example, label, action ID, slot number or specific size. No simulated choice, Button, preview, fabricated appearance fact or second implementation of a stock trigger.

**REQ-218-ORDINARY-TRIGGER.** Compare live mounted text triggers at equal and unequal widths, including narrow and fractional geometry, open, close, navigation, disabled, hover, cue, Capture, loss, activation and both palettes. Verify real text runs and baselines, divider, stroke, bounds, orientation, current hit extents, absence of duplicate focus or press, and unrelated-override continuity. A command remains repeatable, a choice retains only its accepted identity. Verify icon-only and SdfV3 continuity with the existing owners.
