# SPEC-HAL-422: Status Regions and Bar Customization

**Author:** JC
**Date:** 2026-12-11
**Revision:** 2; canonical registration 2026-12-12

**Status** Draft. Composition under HAL-020/A-D, HAL-404 sections 4
and 7.8, HAL-405, HAL-408 and the interactive profile of HAL-415
section 7.

## 1. StatusBar composition

A `StatusBar` is an allocated status region for a declared app, window,
document or pane. It may be a footer or be local to its target. The initial
composition uses ordinary row layout with compact start and end groups.
Application authors choose the displayed order, natural density, and
whether there is a separate identified settings affordance.

Each entry is a real mounted child or authored composition. It can be a
passive readout, an ordinary toggle, a value selector, an action or a
transient-surface trigger. Domain values, readout text and progress
belong to the existing state owners. Do not infer completion from
dispatch, focus, button appearance or a transient message. Inert text
does not acquire an input handler simply by being in a StatusBar. A
status toggle uses the existing value/mode owner and its settled state.

Whole-band appearance and group separation are theme and layout
decisions. Use ordinary spacing and real optional separators. Passive
status stays legible at its natural density. Changed items update their
own projection. An idle bar does not impose polling or frame demand.

## 2. Local customization

`BarCustomization` is a control for one explicit bar instance. A bar
owner publishes a stable ordered catalog of `BarItemId` entries with
names and a required or optional admission. An item ID identifies a
presentation in that bar. It is not a label, array position or command ID.
The same action can have two independent presentations. A user can
choose visibility of optional entries through a small ordinary popup
with individually named controls. Show the owner-accepted preference,
not an unconfirmed request. In a pinned command strip, this is pinning
or unpinning the offered exposure. The initial slice keeps the bar's
authored order and does not add a reorder gesture or editor.
The interactive anchored customization body uses the HAL-415 section 7
native primary profile, with ordinary traversal and dismissal. The
composition does not claim another focus trap, initial focus policy,
or additional platform support for that body.

The customization trigger lives outside the editable item collection.
It cannot be hidden by that collection's settings. Only an offered,
optional entry can be hidden or shown through this control. A required
entry and other bars are unchanged. Restore the authored default
explicitly and only for this bar.

Resolve bar preferences in the current authored catalog order. Start
with the current default visibility of each offered item. Required items
keep their authored admission. An offered optional item takes its saved
visibility override if one exists, otherwise its authored default, never
the current arrangement's incidental visibility. An offered item stays
in its configured position when its action is disabled. A key not
offered by this catalog contributes no live item and is retained in the
saved value. Temporary command enablement is not catalog membership.
Only explicit preference edits or a deliberate app migration change
saved values.

Customizing presentation does not unregister commands, change shortcuts,
alter scope, clear a document selection, or reset an editor draft.
Apply the change in the owner's ordinary update phase. Retire only
mounts actually removed, using existing focus, popup, and capture rules.
Preserve unrelated mounts. A remounted editor seeds from its real state
owner and gets a new mount identity. Hiding an editor is not Apply or
Cancel. If the hosting owner cannot represent the proposed change
without losing a live draft, it refuses it and keeps the prior projection.

## 3. Width is not a preference

Runtime overflow never writes the configured set of visible entries.
Where a bar needs a narrow-space policy, use its existing local scroll
or wrap owner. In the compact one-line status composition, allocate the
customization trigger as a stable sibling of the scrollable content
region. A required ordered entry is reachable through that region when
the bar can allocate a usable viewport. No clipping that presents
an unreachable active target, automatic removal of saved pins, or
silent flattening of a value editor into a command.

The same local customization contract can serve `PinnedCommands` and
`StatusBar`. The app chooses if and where it persists bar preferences.
[Workspace Presets](SPEC-HAL-423-Workspace-Presets.md) can carry copies of them as
declarative settings. Neither bar owns storage, a settings singleton,
or a registry of other bars.

## 4. Acceptance

- Compose a visible readout, mode switch, selector, and owner-qualified
  action in one status region. Each retains its original input and
  state owner. A passive readout never fires an action.
- Hide one optional item in a status region and pin one compatible
  exposure in a different bar. Restore one bar's default without
  affecting the other. The same existing action still works through
  its other exposure.
- Resize between a roomy region and a narrow scroll viewport. The
  configured set stays exact, required entries stay reachable, and
  the customization trigger remains independent. Exercise a focused
  removed control and verify normal retirement of that target only.
- Resolve an older record from two different current arrangements under
  the same catalog. Both produce the same order and visibility, including
  the default for a new optional entry, the previous pin for an offered
  disabled command, and omission of a no-longer-offered key without
  deleting its saved preference.
