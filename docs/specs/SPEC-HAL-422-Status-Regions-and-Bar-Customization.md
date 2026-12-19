# SPEC-HAL-422: Status Regions and Bar Customization

**Author:** JC
**Date:** 2026-12-11
**Revision:** 3; canonical registration 2026-12-12; bounded technical adoption 2026-12-19

**Status:** Accepted, sections 1–5, for the initial retained status and local bar-customization composition. Composition under HAL-020/A-D, HAL-404 sections 4 and 7.8, HAL-405, HAL-408 and the interactive native primary profile of HAL-415 section 7. This does not adopt HAL-423 or extend platform support.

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

## 5. Retained implementation contract

The public StatusBar is an ordinary retained composition of real start/end
content groups and, when declared, an independent customization affordance.
BarCustomization is reusable for a status region and a pinned command strip;
it owns local presentation and occurrence-qualified intents, not application
preferences, domain values, action registration or other bars.

INV-HAL422-CATALOG-ORDER and INV-HAL422-REQUIRED-ADMISSION: a catalog has
unique typed bar-local presentation identifiers in authored order. Its
required admissions are always included. Optional admissions resolve from
the current authored defaults and explicit saved overrides. Duplicate
catalog identifiers are rejected before publishing anything. Action
availability is orthogonal to membership.

INV-HAL422-PREFERENCE-OWNER, INV-HAL422-UNKNOWN-KEY-RETENTION and
INV-HAL422-LOCAL-PREFERENCES: resolution is pure, never writes the saved
record and never consults a prior live arrangement. A visibility request
can change only a currently offered optional item of its own bar. Explicit
Restore Defaults clears visibility overrides for currently offered optional
items of that bar; it preserves unknown keys and does not change any other
bar. The hosting application accepts or refuses a proposed preference edit
and publishes the accepted preference and corresponding live presentation
together at its ordinary update boundary. A request is not an acceptance.

INV-HAL422-SETTLED-PROJECTION: use the existing native primary interactive
anchored profile, normal control inputs, dismissal and focus. Requests are
qualified by the current customization occurrence, owning bar and exact
offered entry (or explicit Restore Defaults). A retired, foreign or no
longer eligible request cannot change preferences. Required entries are
not editable. Named optional controls display the accepted values; a refused
request leaves the previously accepted selection visible, including when
the occurrence remains open. The trigger is outside the editable collection.

INV-HAL422-RETAINED-PEERS and INV-HAL422-DRAFT-REFUSAL: an accepted change
retains every unaffected real item mount, preserves authored order and
retires only removed mounts using existing exact subtree lifetime, capture,
focus and popup owners. Newly visible items receive ordinary new mounts
from their current real state. Before publication the hosting owner must
refuse any change that would discard a live editor draft. Refusal preserves
both saved preferences and current mounts; hide is never Apply or Cancel.

INV-HAL422-OVERFLOW-NOT-PREFERENCE and INV-HAL422-TRIGGER-INDEPENDENT:
ordinary local horizontal scrolling for the compact one-line composition
preserves the configured visible set and makes required items reachable
when a usable viewport can be allocated. The customization trigger is a
stable sibling outside that viewport. Geometry, theme, disabled state
and scrolling never change preferences. No paint-only custom control or
unreachable active control is admitted.

INV-HAL422-EXPOSURE-OWNER: ordinary actions continue to resolve their
existing action identity, availability, target and applicable scope, even
when separately exposed in other bars or menus. Passive readouts have no
action. Neither composition creates a domain command, value, focus,
persistence, storage or global customization authority.

## 6. Prepared local projection participant

**Status:** Accepted additive composition seam for HAL-423. Sections 1–5
remain unchanged.

**INV-HAL422-PREPARED-PARTICIPANT.** The existing `reconcile_bar_items`
algorithm admits a synchronous scoped companion preparation, through
`reconcile_bar_items_with<T, O>` in the same composition module. Its first
five arguments are identical to `reconcile_bar_items<T>`; the sixth is
`after_bar_prepared: impl FnOnce(&mut WidgetTree) -> Result<O, BarCustomizationError>`.
It returns `Result<(bool, O), BarCustomizationError>`, with the same changed
boolean as the existing function. After all candidate item mounts, binding
preparation and exact child-order qualification succeed, invoke this companion
exactly once, including when bar membership is unchanged. Before that call
no old item has been reordered, retired or replaced and no preference has
been published. An earlier refusal never invokes it. On companion refusal
remove only the candidate bar items through the existing teardown. The
companion is responsible for checked cleanup of its own disjoint candidates
on error. On success reuse the existing qualified, non-fallible bar
publication path and return its owned result. The application completes the
disjoint projection and publishes its own preferences in that same update.

The companion may prepare only its own disjoint ordinary branch and may not
alter the qualified bar groups, run layout/input, invoke unrelated callbacks
or publish any independently visible or external effect. No plan, token or
borrow escapes the synchronous call. The original `reconcile_bar_items` is
the same algorithm with a trivially successful companion; existing HAL-422
request and failure semantics are unchanged. This is not a generic
transaction/rollback service or a new phase, action or preference owner.
