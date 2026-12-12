# SPEC-HAL-420: Tab Strip Composition

**Author:** JC
**Date:** 2026-12-11
**Revision:** 2; canonical registration 2026-12-12

**Status** Draft. Proposed additive selection-presentation and composition
contract under HAL-219, HAL-404 section 12, HAL-086, HAL-140, HAL-151,
and HAL-408.

## 1. Separate shape from purpose

| Composition | What the active identity denotes | Owner |
| --- | --- | --- |
| `TabbedCommandBar` | A visible command category | The command composition |
| `DocumentTabs` | An open working item | The document/session owner |
| `ViewTabs` | A view within an already active working item. A sheet is one such view. | The document's view owner |
| Tabbed `ToolPalette` | A collection of related tools | The palette composition |

Use one selection primitive, `TabBar`, for these roles. These are recipes or
roles, not four tab widget implementations. Tool buttons within the palette
remain ordinary commands or modes. Switching the palette category is not
selecting a tool. Switching a view does not change the open document.

## 2. TabBar presentation extension

Provide tab entries with a stable `TabId`, a label, optional icon, enabled
state, and a declared display of text, icon, or both. The label remains
available as the identifying name in icon-only presentation. Item metrics
come from these fields and the actual theme, density and allocation.
Caption edits, reorder, and status changes do not replace the identity.
The checked entry projection refuses duplicate `TabId` values before
changing props, navigation or geometry. Prepare the entry data at its
ordinary owner update boundary. A settled strip does not rebuild item
lists, resolve content, or allocate per frame.

The strip takes a horizontal or vertical axis. The axis orders its cells,
measurement, overflow, and directional navigation. It does not own the
position or lifetime of the selected content. Vertical stacks use readable
unrotated labels in the initial slice. Existing horizontal text-only
construction and default appearance are unchanged.

Retain scrolling along the strip's axis as the constrained-space policy.
A tab clipped by scrolling remains reachable. Directional navigation uses
Left/Right on a horizontal strip and Up/Down on a vertical strip, skips
disabled entries, and can reveal the navigation target through the current
scroll owner. The unowned directional axis is not intercepted by the strip.
Focus motion, hover, scroll, and clipping do not select content. Explicit
activation uses the existing TabBar selection intent. Reselect is a no-op.
Changing offered tabs never implicitly chooses a replacement document or
view. Selection remains projected by the owner.

On entry change, preserve the current roving target by `TabId` if it is
still offered and enabled, even when it moved. If it is gone or disabled,
take the first eligible entry at or after its former ordinal in the new
list, otherwise the nearest eligible preceding entry. With no former
target use the first eligible entry. With no eligible entries there is
no roving target. Reconcile the roving target silently, without moving
the actual framework focus to another widget or emitting selection.

`TabBar` paints the selected, resting, hovered, unavailable, and focus states
as distinct facts. A compact treatment can omit separators and still make
inactive tab units legible. Where an adopted attachment contract applies,
the placing composition supplies one surface for the active face and its
content. Shared-edge, fill and clip rules are owned there. Ordinary
standalone strips do not acquire a frame or panel dependency here.

## 3. Associated operations

Document identity, dirty state, close eligibility, content, and replacement
selection belong to the existing document owner. A dirty mark is passive
item metadata, not an extra hit target. Its meaning also reaches the item's
accessible description. A close request may be refused or may require an
ordinary confirmation. The strip changes only on the owner's returned
projection. It never saves, closes, or selects another open item on its own.

`DocumentTabs` may place an Add action beside the strip as an ordinary
control. The first composed per-item Close topology is:

```text
DocumentTabs composition
  ScrollArea (one viewport)
    TabBar (one strip layout and selection owner)
      Close controls (ordinary, separately mounted by the composition)
```

The composition mounts Close controls as direct chrome children of
the TabBar and binds each child to one offered `TabId` and its own
document action. These are control slots, not document views. Only
this admitted composition supplies such children. The TabBar's one
layout measures the actual close control and publishes both the entry's
primary hit region and its reserved trailing suffix in content
coordinates. The primary region excludes the suffix, even when Close
is disabled. The Close control owns ordinary input, focus and action
in its allocated suffix. Nothing overlays the selection region.

The ancestor ScrollArea owns the entire clip and scroll transform for
this composed strip, including its body, Close controls and focus
reveals. The TabBar reuses its entry layout and paint geometry in
content coordinates, without its own wheel capture or a second local
scroll offset on this path. Paint and hit testing use the same
allocation and clip. Standalone TabBar retains its own existing strip
overflow path; no second tab selection implementation is introduced.

For real Close focus use the ordinary ancestor ScrollArea reveal route.
For roving tab navigation, pass the current eligible primary rectangle
from the TabBar's actual layout to that same viewport's reveal owner
after the event borrow, with current mount, identity and viewport
membership checked at use. Use its nearest reveal and existing
gesture/anchor precedence. Do not reveal the whole TabBar or adjust
both scroll owners in one frame. Clicking or keyboard-activating a
Close control never emits tab selection. The TabBar itself emits
selection only.

This layout and slot contract is a proposed narrow extension to
HAL-219 and HAL-404 section 12.3, not an available public API. The
placing composition mounts the controls. The TabBar never mounts,
owns, or layouts the document's content.

`ViewTabs` may have an end action to create a view, scoped to the current
working item. Its request is distinct from adding a document. `ToolPalette`
uses the same tab captions and axes over ordinary tool content, with no
document metadata or close behavior inferred from the layout.

## 4. Acceptance

- Change labels and reorder entries with repeated captions. Click, scroll
  and traverse both orientations. The same identities, disabled behavior,
  active selection, and distinct keyboard target remain correct.
  Reorder while focus is on a different tab from the active one, then
  activate the retained target by ID. Remove that target and prove
  fallback navigation without activation. Refuse duplicate IDs without
  altering the live strip.
- Switch between two open items with independent view selections. Change
  one item's view and return to it after selecting the other item. Only the
  app's own projection controls which content appears.
- Close a nonactive item through pointer and keyboard without selecting it.
  Refuse closure of an item with unsaved edits and preserve both the dirty
  mark and selection. Scroll through a partially clipped item and reveal
  either the roving target or the actual Close control. Both use the same
  viewport and their hit regions remain disjoint, including disabled Close.
- Change a palette category and a command category without changing the
  active document, view, or tool mode.

Reorder gestures, pinning documents, tear-off, docking, and document
recovery are separate capabilities. None is admitted by this draft.
