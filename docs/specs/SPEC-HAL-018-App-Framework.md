**SPEC-HAL-018: Halcyon App Framework
(Screens, Navigation, Modals, App Context, Global Shortcuts)**

**Author:** JC
**Date:** 2025-11-17
**Status:** Draft
**Scope:** High-level application structure for Halcyon: screen stack, routing, dialogs, global shortcuts, persistent context.
**Primary Use-Case:** Large trading applications (multi-screen dashboards, modal order tickets, context-aware hotkeys).

---

# 1. Purpose

Halcyon’s low-level primitives (widgets, events, scene) are solid.
But a real trading application **cannot** be built with raw widgets alone.

You need:

* screen navigation
* screen stack
* modals
* app-level context & services
* persistent settings/state
* global shortcuts (ESC, Cmd+S, etc.)
* predictable routing
* clear app lifecycle hooks

This SPEC defines the **minimal** high-level framework Halcyon must provide
without turning into a bloated React/Elm/XAML monstrosity.

---

# 2. Core Concepts

The Halcyon App Framework introduces:

1. **Screen**
   A widget + its own internal logic. Example: Login screen, Dashboard screen, Settings screen.

2. **ScreenStack**
   Classic push/pop navigation:

    * push(new screen)
    * replace(screen)
    * pop()

3. **Modal**
   A screen rendered “above” the current screen, blocking interaction behind.

4. **Global Shortcut Layer**
   Key handlers not tied to any widget:

    * ESC closes modals
    * F1 opens help
    * Ctrl+S saves workspace
    * etc.

5. **AppContext**
   A global object accessible to all screens:

    * persistent settings
    * workspace state
    * data connections
    * theme switching

6. **AppRoot**
   Top-level orchestrator: owns context + screen stack + routing.

---

# 3. Diagram

```
                 +--------------------+
                 |     Trading App    |
                 |--------------------|
                 |    AppRoot         |
                 |    AppContext      |
                 |    ScreenStack     |
                 |    ModalStack      |
                 |    GlobalShortcuts |
                 +--------------------+
                        |
                        v
                +-----------------+
                | Current Screen  |
                +-----------------+
                        |
                        v
                +-----------------+
                |   Halcyon UI   |
                +-----------------+
```

---

# 4. Screen API

A **Screen** is a small wrapper around a Halcyon widget tree:

```rust
pub trait Screen {
    fn build(&mut self, cx: &mut ScreenContext) -> &mut dyn Widget;

    fn on_enter(&mut self, _cx: &mut ScreenContext) {}
    fn on_leave(&mut self, _cx: &mut ScreenContext) {}

    fn handle_app_event(&mut self, _event: &AppEvent, _cx: &mut ScreenContext) {}
}
```

`build()` gives Halcyon the root widget for that screen.

`handle_app_event()` is for app-level events not routed through widget tree (e.g., “connection lost” or “new chart data arrived”).

---

# 5. ScreenContext (Context per Screen)

Allows screen to interact with the app environment:

```rust
pub struct ScreenContext<'a> {
    pub app: &'a mut AppContext,
    pub screens: &'a mut ScreenStack,
    pub modals: &'a mut ModalStack,
    pub shortcuts: &'a mut GlobalShortcuts,
}
```

A screen can:

```rust
cx.screens.push(Box::new(SettingsScreen::new()));
cx.modals.open(Box::new(ConfirmDialog::new("Delete user?")));
cx.app.set_workspace_layout(new_layout);
cx.shortcuts.register(...);
```

---

# 6. ScreenStack

Basics:

```rust
pub struct ScreenStack {
    stack: Vec<Box<dyn Screen>>,
}

impl ScreenStack {
    pub fn current(&mut self) -> &mut dyn Screen;
    pub fn push(&mut self, scr: Box<dyn Screen>);
    pub fn pop(&mut self);
    pub fn replace(&mut self, scr: Box<dyn Screen>);
}
```

Rules:

* Only **top screen** receives widget focus.
* When switching:

    * `on_leave()` is fired for old
    * `on_enter()` for new

This gives classic mobile/desktop navigation without any complexity.

---

# 7. Modal Stack

Halcyon supports **modal overlays**:

```rust
pub struct ModalStack {
    modals: Vec<Box<dyn Screen>>,   
}
```

Modal is just another screen, but:

* rendered **above** the main screen
* receives **all pointer + key events first**
* background is dimmed (Halcyon draws a translucent layer)
* ESC closes top modal (unless disabled)

This allows:

* confirmations
* order tickets
* input dialogs
* alerts
* symbol search

All without fighting the widget tree.

---

# 8. AppContext

A global “service + storage” container:

```rust
pub struct AppContext {
    pub theme: Theme,
    pub settings: Settings,
    pub workspace: WorkspaceState,
    pub data_bus: DataBus,
    pub api: TradingApi,
    pub session: SessionInfo,
}
```

Use-case examples:

* `data_bus`: shared streaming channels
* `workspace`: current layout (which charts, panes, symbols)
* `api`: ability to send orders
* `theme`: runtime theme switching

Every screen gets a mutable reference.

---

# 9. Global Shortcut Layer

A lightweight routing table:

```rust
pub struct GlobalShortcuts {
    bindings: Vec<(Shortcut, ShortcutHandler)>,
}

pub enum Shortcut {
    Key(KeyCode, Modifiers),
}

pub type ShortcutHandler = Box<dyn Fn(&mut ScreenContext) -> bool>;
```

Example registration:

```rust
cx.shortcuts.bind(
    Shortcut::Key(KeyCode::Escape, Modifiers::NONE),
    |cx| {
        if cx.modals.close_top() {
            return true;
        }
        cx.screens.pop();
        true
    },
);
```

Shortcut rules:

1. If a modal is open → modal screen gets events first
2. Else → focused widget
3. Else → global shortcuts

This covers all trading flows cleanly.

---

# 10. AppRoot

The top-level structure:

```rust
pub struct AppRoot {
    pub context: AppContext,
    pub screens: ScreenStack,
    pub modals: ModalStack,
    pub shortcuts: GlobalShortcuts,
}
```

It implements Halcyon’s `App` trait:

```rust
impl App for AppRoot {
    fn handle_event(&mut self, event: &Event) {
        let mut screen_cx = ScreenContext {
            app: &mut self.context,
            screens: &mut self.screens,
            modals: &mut self.modals,
            shortcuts: &mut self.shortcuts,
        };

        // 1. Modal first
        if let Some(modal) = self.modals.top_mut() {
            if modal.handle_event(event, &mut screen_cx) {
                return;
            }
        }

        // 2. Active screen
        if let Some(scr) = self.screens.current_mut() {
            scr.handle_event(event, &mut screen_cx);
        }

        // 3. Global shortcuts (keyboard only)
        if let Event::Key(k) = event {
            self.shortcuts.try_handle(k, &mut screen_cx);
        }
    }

    fn root_widget(&mut self) -> &mut dyn Widget {
        // Delegates to current screen’s widget
        self.screens.current_mut().build(&mut ScreenContext {
            app: &mut self.context,
            screens: &mut self.screens,
            modals: &mut self.modals,
            shortcuts: &mut self.shortcuts,
        })
    }

    fn build_scene(&mut self) -> Scene {
        // Halcyon builds scene from widget
        // Modal overlays draw last
        unimplemented!()
    }
}
```

This is the “engine room” of the app framework.

---

# 11. Navigation Patterns

### 11.1 Simple stack

```rust
WelcomeScreen
    → push(LoginScreen)
        → replace(DashboardScreen)
```

### 11.2 Modal

```rust
Dashboard
   + modal(OrderTicket)
```

### 11.3 Nested screens

You can embed ScreenStacks inside panels if you want sub-navigation.

---

# 12. Trading-Specific Flows Supported

### 12.1 Chart + Ladder + Blotter Workspace

Screen = WorkspaceScreen
WorkspaceScreen widget = DockingLayout → contains panels.

Modal = Order ticket / symbol search / preferences.

Global shortcuts:

* F1 help
* ESC close modal
* Ctrl+S save workspace
* 1/2/3 switch layout
* ` (backtick) show command palette (if you want)

### 12.2 Multi-account or multi-exchange navigation

Each “area” can be a Screen, switching as needed.

### 12.3 Alert dialogs, confirmations

Modals built cleanly over screen.

---

# 13. Implementation Checklist

For Claude Code when integrating:

### Framework

* [ ] Define `Screen` trait
* [ ] Implement `ScreenStack`
* [ ] Implement `ModalStack`
* [ ] Implement `AppContext`
* [ ] Implement `GlobalShortcuts`
* [ ] Implement `AppRoot`
* [ ] Extend Halcyon `App` runner to use these structures

### Rendering

* [ ] Support modal dimming layer in scene graph
* [ ] Support overlay rendering for dialogs

### Input

* [ ] Event routing rules matching the SPEC
* [ ] Integrate focus + shortcuts with HAL-009

### UX

* [ ] Provide basic widgets for modal frames, status bars, toolbars
* [ ] Provide helper screens (ConfirmDialog, TextPrompt, etc.)

---

# 14. Result

With this SPEC implemented:

* Halcyon becomes a **full application platform**, not just a widget library.
* You get **deterministic, simple navigation**, avoiding React/XAML hell.
* Babylon chart integration becomes first-class and composable.
* Trading apps become clean to structure:

  ```
  AppRoot → Screens → Widgets → Scene → GPU
  ```
* Modals, dialogs, and workspace layouts become trivial to implement.
* No unnecessary complexity, no data-binding swamp, no magic.

This is the **final structural layer** before you start using Halcyon to build your real trading workstation.

---

# 15. Scoped Native Startup Fullscreen — Binding Addition (2026-10-10)

**Author:** JC. **Decision:** Daedalus's delegated
HAL-STARTUP-FULLSCREEN-2026-10-10-F1 decision under JC's native-fullscreen
startup mandate. Only this addition is binding; the document-wide Draft status
and the unrelated HAL-018/HAL-082 proposals remain unchanged. HAL-002/002A,
HAL-082A's transport-only window boundary and HAL-024's coordinate authority
continue to govern.

`AppConfig.fullscreen: bool` defaults to `false` and is configured through
`with_fullscreen(bool)`. `with_size` continues to specify the requested windowed
logical size. Existing `Window::new` and `Window::with_endpoint` signatures and
default windowed behavior remain compatible.

The one native window creation uses a common attributes path. Opt-in startup
requests `Some(winit::window::Fullscreen::Borderless(None))` before
`create_window`; windowed startup requests `None`. This is native fullscreen,
not maximize, manual border removal, an exclusive video-mode takeover or a
second window. Title, requested windowed size, minimum size, signal endpoint,
cursor and scale handling retain their existing owners.

Initial renderer target dimensions use the obtained physical `window.inner_size()`.
The compositor, base surface and navigation viewport use that same obtained
extent normalized once with the actual window scale through
`physical_rect_to_logical` and `DpiScale::uniform`. Requested config dimensions
must not substitute for the obtained startup viewport. Subsequent resize and
scale events keep the existing projection/layout pipeline and single-root
lifetime; no synthetic resize or repair frame is introduced.

Startup configuration is applied once. Existing native fullscreen exit/re-entry,
Shift+F toggle and normal OS controls remain unchanged; redraw never re-forces
fullscreen and no new Escape or navigation behavior is added. Window remains
OS transport only and gains no compositor, tree, renderer or input authority.

**Implementation:** Candidate in 0.209.0-beta. Executor refresh/check, build and
four `startup_fullscreen_` tests passed on 2026-10-10; independent source review
is pending. Creation-attribute and obtained-extent tests establish the source
contract, not observed native fullscreen timing or platform quality.

RV1 source acceptance (Daedalus, 2026-10-10): the complete seven-file F1 candidate has been independently source-reviewed and accepted. The recorded four-test/check/build receipt remains its executor evidence. The F1 unstaged hold is released only for an isolated ordinary local commit; native observation, original-worktree integration and consumer adoption remain separate.
