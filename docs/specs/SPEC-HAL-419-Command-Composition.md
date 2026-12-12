# SPEC-HAL-419: Command Composition

**Author:** JC
**Date:** 2026-12-11
**Revision:** 2; canonical registration 2026-12-12

**Status** Draft. Additive composition over HAL-020/A-D, HAL-122,
HAL-218, HAL-223, HAL-333, HAL-404, HAL-405, HAL-408, and the admitted
anchored composition in HAL-415 section 7.

## 1. Scope and vocabulary

| Part | Job |
| --- | --- |
| `MenuBar` | The existing main-menu presentation, including cascaded submenus |
| `ApplicationMenu` | One explicit trigger for a task-relevant set of application commands |
| `Toolbar` and `ToolbarGroup` | The existing strip and grouping for commands, modes, editors, and readouts |
| `PinnedCommands` | A small persistent toolbar composition with an explicitly authored or user-selected command set |
| `TabbedCommandBar` | A tab strip whose active item determines the visible command groups |
| `GroupDetails` | An explicit disclosure of additional controls for one command group |
| `SplitAction` | Two distinct controls presented together, one for a default action and one for related choices |

Only the existing menu host presents the application main menu. An
`ApplicationMenu` can re-expose a chosen subset of app actions through an
ordinary trigger and menu, but must not install a second main-menu host.
Cascade navigation, placement, dismissal, and activation stay with the
existing menu surface. A submenu opener is not an implicit command.

## 2. Existing Toolbar is the substrate

Mount real controls in the existing Toolbar content or a ToolbarGroup.
Horizontal and vertical arrangement and Scroll/Wrap remain the HAL-405
policies. A ComboBox, numeric field, toggle, or application control in a
strip retains its original action, value, focus, and popup owner.

Command controls may display text, an icon, or both. An icon-only command
still has a meaningful name. A compact, flat resting treatment may omit
per-item outlines and group separators. Hover, current mode, unavailable,
pressed, and keyboard focus remain distinguishable. Use existing theme and
density owners. Separators identify declared groups only. A group does not
give adjacent controls a shared action scope or exclusive selection.

`PinnedCommands` is a Toolbar composition, not a second registry. Its
ordered entries identify particular compatible exposures. Switching a
document or command category does not reorder, remount, or rebind the strip.
When an exposure concerns the current document, the admitted current target
changes through the existing action owner. An unavailable target does not
send the action to the previously active document. Optional pinning belongs
to [Bar Customization](SPEC-HAL-422-Status-Regions-and-Bar-Customization.md).

## 3. Command groups selected by tabs

`TabbedCommandBar` mounts one ordinary TabBar and one working band for the
active category. Selection intent is settled by the placing component, then
reflected as the active tab and the group's actual projection. It may show
ordinary ToolbarGroups for commands, tool modes, and value controls. The
tab changes command presentation only. It must not change document, view,
domain selection, or working mode by implication.

Persistent strips remain outside the selected category. Each category has
a stable identity independent of its label. Availability and captions
derive from their real owners after a target change. A control on another
exposure of the same action still reaches the same qualified operation.
If selection removes an active popup or captured target, use the normal
retirement and focus recovery path. Category-owned drafts and values stay
with their owners when their widgets are not displayed.

`GroupDetails` is a separately labeled disclosure in a group. Its first
interactive composition uses `open_popover` from the attached native
primary base Screen's ordinary update, within HAL-415 section 7. The
ordinary button is the anchor; extra controls remain ordinary editable
children. The existing focus owner admits the first eligible visible
body target. Normal traversal out closes the surface without stealing
the new focus. Other dismissal restores only the exact eligible prior
focus under the same owner. No separate focus trap or broader platform
profile is supplied by the disclosure.

Visible group controls keep their mounts. A simple list of alternative
commands uses the existing menu. The disclosure does not select a
category, choose a tool, or run the first action.

## 4. Default action and related choices

A menu-only control exposes one open-menu action over its whole target.
`SplitAction` instead places an ordinary action button and an ordinary
menu trigger in two nonoverlapping allocations. Each has a name, its own
enabled state, and an ordinary keyboard route. Activating the primary
target requests only the declared default. Activating the secondary
target opens the menu without executing that default.

Disabling the default does not disable a still-admitted menu. Neither
region covers the other's hit area. If the two regions share chrome,
appearance composition may join their outline without merging input,
focus, capture, or action dispatch. Existing one-target menu triggers are
unchanged.

## 5. Acceptance

- One action exposed in the main menu, a pinned strip and a command group
  targets the same current eligible working item from every surface.
- In horizontal and vertical toolbars, labeled, icon-only and mixed
  controls retain their actual input. An embedded selector opens and
  settles through its own popup even when the bar is constrained.
- Switching categories changes only the command band. A contextual
  action disappears or becomes unavailable through its declared owner.
- Open extra group controls by pointer and keyboard; dismiss them without
  a hidden action or replacement of visible controls. In `SplitAction`,
  each target activates separately, including when its neighbor is disabled.

No separate command engine, global bar registry, prescribed window bands,
or mandatory change to existing toolbar defaults.
