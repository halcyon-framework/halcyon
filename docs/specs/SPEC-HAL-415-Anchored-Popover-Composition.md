# SPEC-HAL-415: Anchored Popover Composition

- **Date:** 2026-12-09
- **Authority status:** Draft - proposed public composition over existing
  overlay owners.
- **Implementation status:** No stock generic interactive Popover meeting this
  Draft. Placement utilities and specialized popups exist separately.
- **Layer:** Tier 2 transient composition.

## 1. Consumer outcome

A toolbar button named Filters opens a small panel next to itself. The
developer supplies two date fields, a checkbox group and Apply/Cancel buttons
using ordinary widget composition. The panel appears over the list, not
inside the toolbar's scroll clip. Opening it does not change the applied
filters. Apply uses the same application action the screen would otherwise
use. Closing or dismissing it does not accidentally select a list row or
commit half-edited values.

A specialized ComboBox menu is not general composition. A tooltip is
noninteractive. A Dialog's modal or placement semantics are not equivalent
to placing composed content beside a particular control.

## 2. Authority and inspected baseline

- [HAL-127](SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract.md) owns stack,
  focus, capture, dismissal, scroll and outside input authority.
  [HAL-328](SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md) owns keyboard
  precedence and the adopted scoped policy for stock widget selectors.
- [HAL-199](SPEC-HAL-199-Popup-ComboBox-and-Anchored-Selection-Controls.md)
  already sketches an anchored popup foundation as a Draft. This is a
  narrowed generic-content proposal, not adoption of all HAL-199 suggestions.
  In particular, a focused Popover need not acquire exclusive capture.
- [HAL-408](SPEC-HAL-408-Component-Composition-and-Lifecycle.md) supplies the
  one lawful tree and public child construction approach.
  [HAL-410](SPEC-HAL-410-Application-Screen-and-Window-Integration.md) keeps
  activation, visibility, attachment and retirement separate.
- [Popup geometry](../../src/core/popup.rs),
  [OverlayRoot](../../src/core/overlay_root.rs),
  [DatePickerField](../../src/widgets/date_picker_field.rs),
  [ComboBox](../../src/widgets/combo_box.rs) and
  [TooltipHost](../../src/widgets/tooltip_host.rs) are existing related
  mechanisms. No fact about their internals proves that arbitrary interactive
  subtrees are already admitted/positioned by a generic public adapter.

## 3. Roles and public seam

| Role | Supplies or owns |
| --- | --- |
| Screen or parent composition | A qualified live anchor, content recipe, lifecycle key for this occurrence, supported open/dismissal choices and app actions. |
| Content widgets and recipe | Ordinary children and typed outputs. Rules for editing, value selection, enabled state and user actions stay with their existing owners. |
| Engine overlay, domain and interaction owners | Admission, attachment to the same lawful tree/domain, overlay order, input and scroll routing, current geometry and focus. |
| Application | Filter draft, validity, accepted values and handling of close/cancel. Dismissing a popup does not implicitly accept a domain action. |

The public consumer should provide a live anchor and an ordinary content
recipe and receive only current qualified mounted state/outputs and typed
lifecycle outcomes as needed. It must not calculate an overlay z offset,
attach to a private ScrollArea node, copy a specialized picker, or provide
private WidgetTree references. A popup content layout has no authority over
its anchor, host window or peers.

A Popover belongs to that anchor's current view/domain and the host's exact
request occurrence. Reopening or reusing the same caption does not make an
old close command, focus restore or rectangle current. No implied global
popup manager or second application runtime.

## 4. Placement and visibility

The first profile anchors to an admitted live widget in the same window and
interaction domain. Derive placement from current settled anchor geometry
and current overlay viewport, using existing lawful placement primitives.
Placement may flip or constrain to available space. The content uses ordinary
layout and may contain a ScrollArea if it needs scrolling. Neither a fixed
screen coordinate nor an old measured widget rectangle is a stable anchor.

Render under the overlay owner's normal window clipping and order rather
than the anchor's parent viewport clip. Apply the same current geometry to
paint and hit testing. A move, resize, density change or scroll that leaves a
viable anchor re-evaluates placement through the normal owner. A fully
clipped, hidden, retired or otherwise inadmissible anchor dismisses the
instance. Do not leave an invisible input target or jump to a different
anchor. The owner chooses a supported fallback for finite placement failure,
including declining to open. Multi-window anchoring, placement across system
windows and unconstrained nested arbitrary Popovers are not part of this
initial profile.

**INV-415-OWNER.** Allocation, clipping, order and hit eligibility come from
one existing engine path. Anchor and content are linked by explicit
qualification, not by capture of live sibling objects or a parallel render
pass.

## 5. Opening, dismissal and focus

An ordinary pointer/keyboard activation records the open intent. Existing
owner settlement admits only a live anchor and valid current domain/modal
boundary, mounts content once and publishes visibility, hit and focus
consistently. Refused construction must not leave a visible empty panel,
registered target, focus theft or pending filter commit. Display of an
already-open instance is not a second mount or fresh action.

The initial interactive profile assigns the declared or ordinary initial
eligible content focus through the existing overlay/focus owner. It does
not acquire exclusive pointer or keyboard capture merely to stay open.
Ordinary controls may obtain their existing scoped capture. Nothing here
admits a new independent focus trap. An open Popover must not bypass a modal
barrier or make the base window the authority for raw or forwarded events.

The first profile uses the ordinary configured consuming outside-primary
dismissal under HAL-127. The original trigger event must not be synthesized
or replayed to the list. The stock widget-local nonmodal selector exception
in HAL-127/HAL-328 is explicitly scoped and is not inherited by a generic
Popover. If an admitted stock date/choice control opens its own local popup
inside this composition, preserve that child's current settlement, focus and
dismissal contract. The overlay owners process the actual event at the
currently eligible level without duplicate routing. Prove this for the
initial filter consumer rather than claiming arbitrary nested Popover
support.

Escape reaches the eligible current dismissal owner through the normal
keyboard precedence. An eligible topmost child consumes its dismissal
once. It does not close two layers or fall through as a background command.
An Apply button emits its ordinary action and closes only under accepted
host policy. Cancel, outside dismissal and anchor loss are distinguishable
from Apply. A stale Cancel cannot close the next occurrence.

On dismissal restore the qualified previous focus as admitted by HAL-127
and the current focus/domain rules. If the original target is no longer
eligible, the existing owner handles the absence. Do not focus the same
numeric ID in a replacement tree, a different domain, or a heuristically
chosen adjacent control. A new explicit target chosen by the user is not
overwritten by a deferred close. Wheel and background scroll follow the
current overlay owner's scroll rules. Popover does not manufacture a
background scroll route to keep anchoring working. Cleanup retiring children,
view and overlay registration preserves current effect order and leaves
live peers.

**INV-415-NOREPLAY.** A Popover cannot reinterpret an outside press, synthetic
keyboard event, or dismissal as an application command. Only admitted
ordinary actions may commit host values.

## 6. Consumer proof

| Witness | Required outcome before a public implementation claim |
| --- | --- |
| Toolbar Filters | The ordinary independently composed dates, checkboxes and two actions appear above a scroll-clipped toolbar and the list. No private placement or list cloning. |
| Pointer and keyboard | Open via either activation, reach real controls, apply once or cancel. Escape and outside dismissal follow the exact owner and consumption profile. No leaked press selects a row or triggers another command. |
| Anchored motion and viewport | Resize the window and scroll the anchor while it remains eligible. Placement and hit geometry agree. Retire or fully clip the anchor and verify dismissal without ghost input or focus. |
| Nested stock selector | Open an admitted date/choice selector in the filter content, select/cancel it through its existing route, and verify correct parent state and Escape order. An unsupported surface path is not replaced with a screenshot or hidden special case. |
| Modal and retirement | A containing modal or window domain keeps its own policy. Close/replace the parent, refuse a candidate mount and reopen it. Old close/selection/focus events cannot target the new content. |
| Reuse | Another ordinary screen supplies different interactive content using the same public anchor and lifecycle seam without a private overlay registry. Existing menus, tooltips, ComboBox and Dialog keep behavior. |

This Draft neither adopts the older HAL-199 design wholesale nor changes a
shipped outside-press, keyboard, capture, modality or popup API. It does not
introduce UI implementation, platform support, a chart widget or a release.
