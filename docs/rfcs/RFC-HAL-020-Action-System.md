**RFC-HAL-020: Halcyon — Global Action System & Command Palette**
**Author:** Daedalus
**Date:** 2025-11-17
**Status:** Draft
**Scope:** A unified system for actions, shortcuts, palette invocation, searchable command lists, screen- and widget-scoped actions.
**Purpose:** Give Halcyon a *single, deterministic, high-performance* action engine — the backbone for shortcuts, palette, automation hooks, and trading hotkeys.
**Why now:** Because once this is in place, **every future feature plugs into one unified action pipeline** instead of scattershot ad-hoc shortcuts and widget callbacks.

This RFC is small in surface area but huge in long-term leverage.

---

# 1. What This Solves

Trading interfaces require:

* **Global hotkeys** (F1-F12, Ctrl+L, Ctrl+Shift+X etc.)
* **Contextual actions** (close orders in this panel only)
* **Palette-style fast command execution** (like VSCode)
* **“Any screen can expose actions”**
* **“Any widget can expose actions”**
* **Event routing with priority**
* **Searchable commands**
* **Zero cost at runtime**

This RFC defines *the action model* — a language Halcyon uses internally for triggering behavior.

---

# 2. The Core: `ActionId` + `ActionRegistry`

We define a globally unique action identifier:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionId(pub u64);
```

Each action has:

```rust
pub struct Action {
    pub id: ActionId,
    pub name: &'static str,            // display name
    pub description: &'static str,     // for palette search
    pub category: &'static str,        // "Chart", "App", "Orders"
    pub shortcut: Option<Shortcut>,    // optional default shortcut
    pub handler: fn(&mut AppContext),  // stateless function
}
```

`AppContext` provides full access to:

* App state
* Screen state
* Clipboard
* Drag state
* Navigator
* Focus manager

You can execute anything.

### Registry

A singleton-like structure owned by `HalcyonRuntime`:

```rust
pub struct ActionRegistry {
    pub actions: HashMap<ActionId, Action>,
    pub shortcut_map: HashMap<Shortcut, ActionId>,
}
```

Actions are registered at app startup.

---

# 3. Shortcuts

Shortcuts are small value types:

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub key: KeyCode,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}
```

Examples:

```
Ctrl+P
Ctrl+Shift+R
F5
Alt+X
```

**Shortcuts resolve through the ActionRegistry**, not widgets.

---

# 4. Action Execution Order

When a key event arrives (HAL-009):

1. Focused widget receives it (Target phase).
2. If widget marks it handled → STOP.
3. Otherwise → Bubble to root.
4. At root → shortcut lookup:

    * if matches → execute action
    * else → ignore

This guarantees:

* TextField eats keys (letters, arrows) before global hotkeys.
* Global hotkeys always work outside text editing contexts.
* No shortcut ever reaches widgets unless they want it.

---

# 5. Command Palette (K-bar)

A lightweight searchable modal.

## 5.1 Trigger

Shortcut example:

```
Ctrl+Shift+P
```

mapped to:

```
ActionId(“halcyon.show_palette”)
```

Handler:

```rust
fn show_palette(cx: &mut AppContext) {
    cx.navigator.push_modal(Modal::CommandPalette);
}
```

## 5.2 UI Model

Palette widget:

* TextField on top
* Scrollable list of actions
* Live fuzzy search

Layout:

```
+-----------------------------------------+
| >  search...                            |
+-----------------------------------------+
|  New Chart (Ctrl+N)                     |
|  Close All Panels                       |
|  Toggle Dark Theme                      |
|  Reset Layout                           |
|  Connect to Exchange...                 |
|  Import File...                         |
+-----------------------------------------+
```

## 5.3 Search Engine

Very small, very fast:

* Lowercase preprocessed action names
* Takes typed text
* Uses lightweight scoring: prefix match > substring > fuzzy
* Returns sorted Vec<ActionId>

### No heap churn:

* Reuse search buffers
* Preallocate action metadata

---

# 6. Scoped Actions (Critical)

Not all actions are global.

We support **three scopes**:

1. **Global**
   Always available.
2. **Screen**
   Only when a certain screen is active.
3. **Widget-local**
   Only when a widget is focused/selected.

### Combined listing in palette:

```
[Global]        Open Settings
[Chart]         Add Horizontal Line
[Chart]         Reset Zoom
[Ladder]        Cancel All Orders At Price
[Blotter]       Export Fill History
```

### Execution rules:

When palette selects an action:

* If screen-local: call handler on screen
* If widget-local: call handler with widget context
* If global: call handler on app context

This is flexible and covers every trading environment need.

---

# 7. Action Context (`AppContext`, `ScreenContext`, `WidgetContext`)

To run an action, Halcyon passes the proper context:

```rust
fn(&mut AppContext)
```

AppContext exposes:

* current screen
* navigation stack
* clipboard
* drag state
* focused widget
* theme
* runtime globals
* ability to modify app state

ScreenContext and WidgetContext are derived subsets:

* ScreenContext → access to screen state
* WidgetContext → access to specific widget

Executed via:

```rust
(action.handler)(cx);
```

---

# 8. Trading-Specific Actions (Examples)

These will live in Babylon integration (RFC-016).
But Halcyon must support them cleanly.

### Chart

* Reset Zoom
* Center Price
* Toggle Crosshair
* Add Annotation
* Add Trendline
* Delete Selected Objects
* Screenshot Chart (future)

### Ladder / DOM

* Cancel All
* Cancel All At Price
* Reverse Position
* Flatten Position

### Workspace

* New Panel
* Split Panel Right
* Split Panel Down
* Close Panel
* Move Panel to New Window

### System

* Toggle Dark Theme
* Reload Plugins
* Show Logs
* Restart Connection

Halcyon itself is just the architecture these actions plug into.

---

# 9. API Design for Registering Actions

At app startup:

```rust
fn register_actions(reg: &mut ActionRegistry) {
    reg.add(Action {
        id: ActionId(1),
        name: "New Chart",
        description: "Open a new chart panel",
        category: "Workspace",
        shortcut: Some(Shortcut::ctrl('N')),
        handler: |cx| {
            cx.workspace.open_chart();
        },
    });

    reg.add(Action {
        id: ActionId(2),
        name: "Toggle Theme",
        description: "Switch between light and dark theme",
        category: "System",
        shortcut: Some(Shortcut::ctrl_shift('L')),
        handler: |cx| {
            cx.theme.toggle();
        },
    });
}
```

Super explicit.
Zero magic.

---

# 10. Palette & Shortcut Execution with High Performance

**All lookups are O(1)**:

* Shortcut → ActionId
* ActionId → handler

Palette search is O(N) where N = number of actions (tiny, typically < 200).

### No allocations in hot loops:

* Prebuffer text
* Reuse vectors
* Actions stored in static memory

---

# 11. Implementation Checklist for Claude Code

### Core

* [ ] Add `ActionId`, `Action`, `ActionRegistry`
* [ ] Add `Shortcut` struct, parsing, comparison
* [ ] Integrate shortcut checking into HAL-009 event system
* [ ] Add global action dispatch inside AppRunner

### Palette UI

* [ ] Implement `CommandPalette` widget
* [ ] Implement fuzzy search
* [ ] Add modal navigation API
* [ ] Add styled palette window

### Context

* [ ] Implement `AppContext`, `ScreenContext`, `WidgetContext`
* [ ] Route correct context to handler functions

### Integration

* [ ] Register default actions (palette, theme toggle)
* [ ] Integrate shortcut → action pipeline
* [ ] Add example showing palette in action

---

# 12. Outcome

Once RFC-HAL-019 is implemented:

* You gain a **single, unified way** to implement every interaction in Halcyon.
* Keyboard shortcuts are clean, reliable, and globally managed.
* The command palette gives instant access to all features.
* Widgets and screens can expose actions without spaghetti.
* Trading hotkeys integrate cleanly without polluting widget code.
* Future: macro recording, scripting, plugin commands — all plug into the same engine.

This RFC elevates Halcyon from “UI renderer” to “full application framework”.
