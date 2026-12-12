# SPEC-HAL-421: Choice Presentation and Associated Actions

**Author:** JC
**Date:** 2026-12-11
**Revision:** 2; canonical registration 2026-12-12

**Status** Draft. Additive presentation and composed choice actions under
HAL-020/A-D, HAL-115, HAL-140, HAL-207, HAL-405, HAL-408 and HAL-415
section 7.

## 1. Distinguish two control shapes

| Shape | What a row does |
| --- | --- |
| `ComboBox` with `ChoiceItemPresentation` | Selects one value. Text, marks, and a swatch describe it. |
| `ChoiceActionPopover` | Presents a choice and separately targetable actions associated with that choice. |

Several images in a row do not make a menu of several actions. Conversely,
an image that can change application state is an action and cannot use the
selection hit area or be modeled as a passive image.

## 2. Rich presentation in ComboBox

Associate optional immutable presentation data with the existing
`OptionId`. `ChoiceItemPresentation` supplies an ordered list of marks.
A mark can be an icon, a color swatch, or a status label. Meaningful marks
have a textual name. The existing option label is still primary and still
supplies the name for selection, search, and type-to-select. Decorative
marks need not be announced.

The closed selected presentation and corresponding popup row use the
same accepted option snapshot. A grouped list changes visual order only.
Group headers remain non-options. Duplicate labels are legal, and a
presentation update must not change the selected identity or cause a
selection commit. Mappings to missing identities or conflicting duplicate
entries are refused before changing the current projection. Absent
presentation preserves the ordinary text-only path.

Measure the actual leading and trailing contents in the existing
measurement path. Reserve the disclosure region independently. Clip or
elide the marks and text where required by the existing allocation without
making hidden content a hit target. The option remains reachable and
identifiable by its name. Marks are not separate focus stops. Popup
placement, opening, highlight, explicit commit, cancellation, focus
return, and editable text behavior remain the existing ComboBox contract.
Installing in a Toolbar changes none of them.

## 3. Interactive choice composition

`ChoiceActionPopover` uses one ordinary trigger and the existing anchored
body from `open_popover` in the attached native primary base Screen's
ordinary update. The first slice is HAL-415 section 7, with no additional
focus or platform profile. Use the existing scroll owner for a bounded
long list. Each row has a primary choice control and zero or
more independently named action controls, with disjoint layout and input
targets. Present the currently accepted choice on the trigger. Row
availability for selection and availability of each action are distinct.
The selected state comes from the value owner; marks and action state come
from their own owners.

The host admits the first visible eligible ordinary target in focus order
after geometry settles. The selected choice is a separate fact, not a way
to assign initial focus. If none qualifies, the body does not open.
Ordinary focus navigation traverses the actual row controls and closes
the body on exit without overriding the new target. For other dismissal
the host restores the exact eligible previous focus mount in the same
domain, only if a newer focus request has not won. No independent focus
trap or forced return to the trigger. Row actions support ordinary
keyboard activation as well as pointer input.

The primary control records a proposed `OptionId` with the exact current
`PopoverHandle` and the installed primary control's mount identity. The
application value owner consumes that request once, in the ordinary base
Screen update after input dismissal routing. It qualifies the original
occurrence, the original eligible row mount under that occurrence, and
the option's current offer and value admission. An index, caption, or a
replacement row with the same option ID is not a substitute.

Prepare accepted value changes without writing them. Then use that same
occurrence's `PopoverHandle::close` in the same update. Only on accepted
close publish the prepared value and settle its display. An already
accepted choice can close without a new value write. A refused value
leaves the live popup available. A closed, retired, replaced or no longer
admitted occurrence, or a refused close, leaves the value untouched and
must not close a successor. No asynchronous value write started during
preparation can bypass this settlement boundary.

A secondary control requests its own qualified action against a stable
choice subject. This
does not select the row or close the popover. Its effect is produced
exactly once by the action owner, then reflected by the projection.
If that effect removes a row or dismisses the calling context, ordinary
retirement and focus recovery apply. A reordered or retired row cannot
retarget a pending release by index.

Escape and outside dismissal abandon uncommitted navigation or selection
intent. They do not undo a secondary action that already settled. The
popup does not own domain marks, writable choice state, or an extra
action registry. The composition does not change the closed cell-editor
admissions or make arbitrary controls legal children of a ComboBox
option popup.

## 4. Acceptance

- Select between options with repetitive captions and multiple marks by
  pointer and keyboard. Change the marks and reorder the options while
  open. The selected ID and commit count establish that presentation did
  not write a value.
- Put the selector in a real toolbar. Show the selected label and marks
  in the closed trigger, preserve popup geometry, and retain ordinary
  confirmation and cancellation in constrained space.
- Focus and activate a row action on a nonselected item. The target's
  status changes once, the popup stays open, and the original selection
  stays selected. Activate the item's choice control and observe one
  selection commit and normal close. Exercise a disabled action, a
  selection refusal, and retirement without changing the existing
  ComboBox or cell-editor paths.
- With the selected item later than the first eligible control, show
  first-target focus and keep the selected value. Navigate out and keep
  the new focus. Verify ordinary dismissal with a previous focus mount
  different from the trigger. Dismiss and reopen after recording a
  primary request but before its owner update. The old request neither
  writes a value nor closes the new occurrence.
