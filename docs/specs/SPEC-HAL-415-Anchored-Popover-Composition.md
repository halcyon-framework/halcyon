# SPEC-HAL-415: Anchored Popover Composition

- **Date:** 2026-12-09
- **Authority status:** Accepted / binding for the first native profile in §7.
  §§1–6 describe the wider design and its consumer acceptance boundary.
- **Implementation status:** Implemented for the first native primary profile
  in §7. Controlled routing, Metal readback and native macOS presentation are
  qualified. Broader profiles and published-package support are not claimed.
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

This design does not adopt HAL-199 wholesale. The first implementation and
the precisely scoped amendments to existing window paint and input owners are
specified below.

## 7. Adopted first native profile — 2026-12-09

### 7.1 Entry and output

Add `core::composition::open_popover(tree, &anchor, body)`. The anchor is an
existing typed `WidgetHandle<W>` and the body is one ordinary consumed `Mount`
recipe. Return `Result<(PopoverHandle, R::Output), PopoverOpenError>`. The normal
body output keeps its exact existing Rust shape and one ordinary tree lifetime.
The application does not supply a body root, window position, overlay rank,
layout invalidation or focus policy. No signal store or shared binding engine
is required. Reuse existing installation, checked mount and failure rollback;
a refused recipe leaves no body, routing, paint, focus or application value
change.

The existing native primary `AppRoot` authorizes this structural operation only
while calling the current attached base screen's ordinary `Screen::update`.
The tree checks that exact live host, screen and anchor mount and that no modal
is pending or active. Do not infer the host from `WidgetTree::root()`, a widget
name, an unqualified ID, focus, or last scene. Missing owner phase, stale or
foreign anchor, unavailable primary host, an outstanding occurrence and recipe
failure are recoverable refusals. An identical second request does not replace
or remount an open body. The caller implements a toggle by requesting close on
its own existing occurrence. This profile admits one pending/open occurrence.
It does not add ownership for a secondary window, an iframe/browser or a modal
child host. An ordinary native primary window may have secondary windows;
none of them is a routing, layout, paint or focus participant in its Popover.

`PopoverHandle` is a qualified occurrence capability. Its read-only `status()`
returns `Pending`, `Open` or `Closed(PopoverCloseReason)`. The terminal reasons
distinguish `Requested`, `OutsidePress`, `Escape`, `AnchorUnavailable`,
`PlacementUnavailable`, `FocusLeft` and `HostUnavailable`. Its
`close(&self, tree: &mut WidgetTree) -> bool` requests `Requested` only for this
current occurrence through the same screen update owner. Repeated, foreign or
stale calls do nothing and return false. A pending handle is evidence of a
successful structural mount, not of visible placement. The first completed,
eligible geometry and focus settlement admits it. If eligibility or placement
fails before admission, the occurrence retires without exposure. A retired
status is final even when another occurrence opens. Retirement invalidates the
body's exact mounted outputs by the existing tree teardown path. Retiring the
owner or dropping its tree cannot leave an external capability reporting Open.

Apply and Cancel are ordinary control actions. The application owns the draft
and only an accepted Apply changes its applied values. It may close after that
decision. `Requested` records the mechanical explicit close, not whether the
application applied or discarded a value. Involuntary close reasons never
become a synthetic control action. Dismissing an occurrence does not rebuild
the screen or discard unrelated retained state.

### 7.2 One attached subtree, acquired geometry and paint

Mount one engine-owned Popover body branch directly under that primary
`ScreenHost` as part of the one tree, separate from the anchor's clipped
ancestor branch. It is not a new layout root, compositor surface, exported
arbitrary overlay, modal entry, simulated widget, or second retained tree.
The host owns the branch mount, and links it to the exact anchor and base
screen mount. Only that closed branch can have the role. Its mount does not
participate in the base flex/list allocation or stretch the base content and
does not inherit the anchor's scroll/clip. Normal body layout and its own
clips/scroll offsets still apply. The branch does not admit a second Popover
or another full-window authority in its descendants.

Use ordinary bounded body measurement under the current finite primary host
viewport in the one native Layout entry. Measure no more than once for the
same current body constraints. After current scroll settlement, while that
same Layout authority is held, resolve the anchor's actual displayed
rectangle and enclosing visibility, measured body size and host boundary.
Position below the visible anchor if it fits, otherwise above if it fits.
Clamp horizontally to the host. Reuse the stock pure placement helper where
its assumptions hold. No second Layout entry, layout from paint, late raw
rectangle write or custom hit-only translation. If neither candidate fits,
decline the placement and close the occurrence, without guessing a different
anchor. The first profile requires a positive visible, available anchor with
completed rectangular ancestor geometry. An unprovable clip or invalid
anchor does not justify a permissive rectangle. A widget's physical
presentation interpolation is not added as a new authority by this profile.
If the anchor is actively presented at different coordinates than the
qualified settled rectangle, do not expose stale placement.

Publish the same resolved body allocation and descendant absolutes/viewports
to the scene, ordinary hit/grid, focus and existing child popup geometry.
Existing traversal may materialize canonical scroll-free geometry to perform
its own scroll work; provisional body geometry is not admissible output.
Qualify/invalidate any derived body geometry and routing projections before
consumers observe them, and preserve the existing one-pass and geometry-effect
cutoff laws. The anchor's moves, resize, density and current scroll use the
same frame input facts. Anchor clipping, hide, disable, retirement, or loss of
the admitted root makes the body immediately ineligible for presentation and
routing. Complete cleanup at the existing deferred owner boundary and cancel
any scoped body interaction through its actual owners. An uncommitted or
retirement-pending subtree is never published as base content. Do not enable
new geometry watch or capture policies for ordinary children.

[HAL-359 §2.6.4](SPEC-HAL-359-Cross-Pipeline-Z-Order-Execution.md#264-hal-415-anchored-popover-window-band--2026-12-09)
is the exact limited visual order. All ordinary body paint and existing
eligible descendant stock exports retain the same admitted prefix. No renderer
or compositor decides input order or exposes a caller-selected band. Continue
to use the current target, scale, batching and retained resource dependencies.
The existing scoped child-stock popup path remains the only way such a popup
may extend outside the generic body's rectangle.

### 7.3 Input and focus settlement

While admitted, the body remains in the same primary input root and interaction
domain. Only intended higher window-owned foreground and an eligible current
stock child precede the ordinary body. An overlapping base scrollbar, grid
candidate or stale stock sidecar cannot win below it. Use the same qualified
normal descendant route for pointer, nested scrolling, navigation, focus and
ordinary capture. The body does not push a modal root, claim pointer or
keyboard capture, or install a focus trap. ModalStack/OverlayRoot parity,
existing modal dismissal, and previously adopted stock routes outside the
Popover keep their authority. Opening a modal or replacing/withdrawing the
base host retires the Popover before another incompatible publication.

Use existing capture arbitration before outside dismissal. If no eligible
scoped capture or higher blocking owner has the original input, an outside
primary sequence closes the Popover and consumes the physical Down, its
related motion/drag and the corresponding terminal Up/Cancel. Use the
existing native session identity and teardown. No foreground/background Screen
action, duplicated widget delivery, simulated event, or pointer replay is
permitted for that consumed sequence. An outside wheel does not route to the
base or reuse a previous base wheel capture. Inside, ordinary routing resolves
the current child hit and its appropriate scroll owner. Existing unrelated
pointer captures and physical/key reservation precedence are not bypassed.

Child controls in this witness include two ordinary date-mode DateTimePickers.
Their active stock popup region, including a portion outside the body, belongs
to the occurrence only when both the exact stock owner and descendant mount
are current. A press on an eligible child selection is ordinary stock routing.
A primary press elsewhere in the body dismisses the active child first and
continues the same original press once to its real body target, using the
existing stock exception. If the press is outside both, settle the scoped
child dismissal and consume the sequence at the generic parent. No base action
receives it. An unrelated selector gets no extra input privileges from the
generic body. These statements do not authorize a new generic nesting policy.

Offer Escape to existing higher structural/physical/keyboard capture
precedence first, then the eligible active stock descendant's owned dismissal,
then the Popover. The consuming level prevents a second dismissal or a
background command for the same key. Ordinary structural navigation inside a
child keeps its existing authority. A Popover with no eligible child/capture
consumes Escape to close, without entering its own capture mode.

After the first eligible geometry is available and before ordinary input may
reach the body, the current focus owner records the exact previous focus mount
and requests the first eligible visible, enabled ordinary body target in
existing focus order. Do not request Capture merely by moving focus. A body
without an eligible initial target is not opened. Leaving the body through
ordinary focus navigation or a later explicit eligible focus assignment closes
it without overwriting the new target. For other dismissal, restore the exact
prior mount only if it remains eligible in the same current domain and no
newer focus owner has already won. If no exact restoration can be made the
focus owner clears dead ownership; do not apply the generic destroyed-control
nearest/index fallback as the Popover's restore rule. No modal focus code is
given new authority by this profile. Application close and every close on
anchor loss, resize, host retirement and input must converge on the same
qualified lifecycle and cleanup.

### 7.4 Acceptance for the profile

One current public `examples/filter_popover.rs` consumer opens from a
scroll-clipped toolbar above real list content, mounts ordinary retained form
controls (two date fields, at least one checkbox, Apply and Cancel), and keeps
a separate draft until Apply. The example uses supported public input and
composition without a private geometry/capture hook or second demo model.
Use the same public seam for a smaller independent content recipe in code
and tests. Do not alter the existing TODO toolbar or change a stock picker to
manufacture a successful example. See §6 for acceptance outcomes. The
first profile's modal proof is noninterference and retirement before modal
entry; anchoring inside a modal remains unadopted. The proof covers keyboard
and pointer activation, real descendant targets, scroll and resize geometry
parity, focus restore and rejection, consuming sequences, child selection and
Escape, stale and cancelled lifetime and strict native window paint order.
Keep implementation and actual display evidence separate. A compiled or
launched example by itself is not evidence that these interaction outcomes ran.
