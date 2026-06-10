# SPEC-HAL-333: Menu Bar Host and Native Projection

**Status:** Binding
**Revision:** 2 — supersedes Revision 1 in full (see §6)
**Layer:** Host / OS Integration / Interaction Contract
**Scope:** Menu host layer — the application menu bar, its native or in-window realization, and its application-level integration. Excludes menu surfaces, menu items, and in-menu interaction (SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223).
**Ground Truth:** SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223, SPEC-HAL-139, SPEC-HAL-132, SPEC-HAL-047, SPEC-HAL-103, SPEC-HAL-332, SPEC-HAL-020 / 020A–D, SPEC-HAL-018, SPEC-HAL-176

---

## 0. Purpose

This SPEC defines the contract for the **menu host**: the layer that realizes an application menu bar either as a native OS menu (projected outward) or as a framework-rendered in-window bar (sovereign), selected per platform, and the application-level integration that owns it.

This SPEC exists to prevent:

- menu bars built from generic Button primitives
- OS menu APIs reaching into the render graph, layout tree, or paint pipeline
- divergent menu definitions across platforms
- GTK or any other C UI toolkit entering the dependency graph
- a second (or third) command or shortcut registry parallel to the Action System
- host-local item state diverging from the model
- key-equivalent handling that bypasses action dispatch

The menu host is the **single authority** for where a menu bar lives and how it is realized. Menu content and in-menu behavior remain owned by SPEC-HAL-222 / SPEC-HAL-223 / SPEC-HAL-122. Command identity, execution, and shortcuts remain owned by the Action System (SPEC-HAL-020 / 020A–D).

---

## 1. Conceptual Definition

**MenuModel** — the single source of truth for the application menu. It owns exactly three tables:

1. **Structure** — an ordered set of top-level titles, each bound to a `MenuItem` tree (SPEC-HAL-222). Presentation data: labels, icons, separators, submenu shape.
2. **Bindings** — `MenuItemId → ActionId`. Command identity per activatable item, resolved against the Action System.
3. **Live state** — `MenuItemId → MenuItemState`. Runtime enabled / checked state.

It carries no rendering, geometry, theme, focus, or platform knowledge.

**MenuItemState** — the live, host-mirrored state of one item:

```rust
pub struct MenuItemState {
    pub enabled: bool,
    /// None = not checkable (no check slot rendered).
    /// Some(b) = checkable, current value b.
    pub checked: Option<bool>,
}
```

State is owned by the MenuModel and *provided externally* to MenuItem — satisfying SPEC-HAL-222 INV-A2 literally. SPEC-HAL-222 and the `MenuItem` data shape are untouched by this SPEC.

**MenuHost** — the realization of a MenuModel on the current platform. Exactly one is active per application. Two kinds:

- **Native host** — projects the MenuModel into OS-owned menu chrome (macOS menu bar, Linux global menu). Occupies no in-window space.
- **In-window host** — renders the MenuModel as a framework-drawn menu bar via MenuSurface (SPEC-HAL-223). Occupies the top strip of the window.

**MenuHostKind** — the output of host *resolution*. Resolution (a pure platform probe) is deliberately separated from host *construction* (performed by `App::run`).

This is the native-text architecture of SPEC-HAL-047 / SPEC-HAL-103 applied to menus — one normalized definition, per-target backends, a sovereign total fallback — with one deliberate difference: font backends are constructed by their resolver; menu hosts are constructed by `App::run`, because construction requires window identity (Linux) and widget-tree access (in-window), neither of which the platform layer may hold.

---

## 2. Sovereignty Boundary

### INV-S1: Surface Sovereignty
The wgpu surface is sovereign. No OS menu API renders into, queries, or mutates the render graph, the layout tree, or the paint pipeline.

### INV-S2: Native Menus Are Outward Projections
A native host emits a copy of the MenuModel into OS chrome and receives activations back as buffered events drained on the frame loop. This is the same integration class as the native window frame (SPEC-HAL-139). The OS draws the menu; it does not enter the framework.

### INV-S3: Sovereign Fallback Is Total
The in-window host renders entirely within the framework, with zero OS menu involvement, and is available on every target.

---

## Invariant Class A — Model & Authority

### INV-A1: Model Purity
MenuModel is built only on `MenuItem` (SPEC-HAL-222), `MenuItemId`, `ActionId` bindings, and `MenuItemState`. It holds no pixels, geometry, theme, focus, or platform state.

### INV-A2: Single Source of Truth
The MenuModel owns all live item state — enabled, checked, label. Hosts hold no authoritative item state. No host defines, augments, or reorders menu content. Structural change occurs by replacing the model; state change occurs only through the MenuModel mutation API.

### INV-A3: Content Authority Unchanged
In-menu layout, hover, keyboard navigation, submenu expansion, and dismissal remain owned by MenuSurface (SPEC-HAL-223) under the interaction contract (SPEC-HAL-122). This SPEC governs only the bar, host selection, and application integration.

### INV-A4: Action Binding
Every activatable leaf item binds `MenuItemId → ActionId`. Separators and submenu-carrier items bind nothing. There is no menu-local command registry and no menu-local keymap; command identity, execution, and shortcuts belong to the Action System (SPEC-HAL-020 / 020A–D).

### INV-A5: Mutation Discipline
Application code mutates the model only — `set_enabled`, `set_checked`, `set_label`. A mutation applies to the model immediately and queues the item id as dirty. AppRoot drains dirty ids each frame and mirrors them to the host via `sync_item`. `sync_item` is a projection refresh of an already-applied model change — never an independent edit channel. Direct host mutation by application code is forbidden. Model and projection are structurally unable to diverge: `install` re-realizes the model; it reverts nothing because nothing host-local exists to revert.

### INV-A6: Shortcut Derivation
Shortcut display hints are derived, never authored. At model build, the binding snapshots the bound Action's structured `Shortcut` and derives the display hint via `Shortcut::to_display_string`. `MenuItem.shortcut` is derived output for the application menu. Native key equivalents are sourced from the same structured `Shortcut`. This snapshot is lawful because Action definitions are immutable after registration (`ActionRegistry` exposes no shortcut mutation); if SPEC-HAL-020 ever gains runtime shortcut mutation, this clause must be revisited in the same amendment.

---

## Invariant Class B — Host Resolution

### INV-B1: Exactly One Host
Resolution yields exactly one `MenuHostKind`; construction yields exactly one active `MenuHost`. Resolution never fails; absence of a native capability yields `InWindow`.

### INV-B2: Native-First, Fallback-Total
Resolution selects a native kind where the platform provides one and falls back to `InWindow` otherwise — the structure of `new_with_system_ui()` (SPEC-HAL-103), with compile-time selection on macOS / Windows / WASM and a runtime probe on Linux.

### INV-B3: Linux Selection Is Runtime, Gated on Session Type
On Linux, the kind is `LinuxDbus` if and only if **both** hold:

1. the session is X11 — `XDG_SESSION_TYPE == "x11"`;
2. `com.canonical.AppMenu.Registrar` is owned on the session bus (`org.freedesktop.DBus.NameHasOwner`).

A Wayland session resolves to `InWindow` unconditionally — including XWayland-backed windows under a Wayland session; the `XDG_SESSION_TYPE` gate is deliberately conservative, because the Wayland window-association path does not exist through winit and a registrar-only probe there would install a projection that never displays. Registrar presence alone is never sufficient.

The probe runs once at startup. The host kind is fixed for the process lifetime; a registrar appearing or disappearing later does not re-resolve.

### INV-B4: Per-Platform Host Policy

| Platform | Host |
|---|---|
| macOS | Native menu bar (`NSMenu`) |
| Linux — X11 session, registrar owned | Native global menu (DBus dbusmenu) |
| Linux — X11 session, no registrar | In-window menu bar |
| Linux — Wayland session | In-window menu bar (unconditional) |
| Windows | In-window menu bar |
| WASM / other | In-window menu bar |

Windows uses the in-window host. The Win32 `HMENU` bar is not a native host under this SPEC.

### INV-B5: Resolution Is Split From Construction
`resolve_menu_host_kind()` is a pure probe: no construction, no window requirement, no tree access. `App::run` constructs the active host after window creation. The platform layer never touches the widget tree.

---

## Invariant Class C — Native Projection

### INV-C1: Zero In-Window Footprint
A native host reports `occupies_in_window_bar() == false`. When the kind is native, AppRoot mounts no bar node and no top menu strip exists in the widget tree at any time (ownership: INV-G4).

### INV-C2: Projection Only
A native host translates the MenuModel into OS menu objects and mirrors live item state (enabled, checked, label) from the model on `sync_item`. It performs no in-window rendering and stores no authoritative state.

### INV-C3: macOS Projection
The macOS host installs the MenuModel as `NSApp.mainMenu`.

Native selectors are used **only** for the application-menu standard roles targeting NSApp: About, Hide, Hide Others, Show All, Quit.

**Every other item — the entire Edit menu included — is an ordinary bound item:** the host's target/action buffers the `MenuItemId`; dispatch follows Class E. Rationale, recorded: Halcyon renders text sovereignly inside the wgpu surface; the first responder is the winit view, which implements no edit selectors. Responder-chain-wired Edit items would be permanently disabled by NSMenu validation, and force-enabled they would reach nothing. Edit commands route through the Action System into the framework's text-editing and clipboard machinery like every other command.

Item key equivalents are set from the bound Action's structured `Shortcut` (INV-A6). Consequence, recorded: a key equivalent handed to the OS is consumed by menu dispatch and never arrives as a raw key event; its activation re-enters via the drain path (INV-E2). Dispatch therefore occurs exactly once by construction.

### INV-C4: Linux Projection
The Linux native host exports the MenuModel as a `com.canonical.dbusmenu` object on the session bus and associates it with the window via `com.canonical.AppMenu.Registrar.RegisterWindow`, passing the X11 window id obtained from the window handle.

This Registrar path is the presumed-correct v1 association mechanism, reachable with zero dependencies beyond `zbus`. The `_KDE_NET_WM_APPMENU_*` window-property path (the mechanism Qt's platform theme uses on Plasma) requires an X11 client connection and is **out of scope** pending empirical verification on a Plasma X11 session. Open question, recorded: if verification shows Plasma's Global Menu requires window properties rather than Registrar registration, the property path arrives as an amendment to this SPEC (adding `x11rb`), or Linux-native is withdrawn to in-window. This is a named empirical constraint, not a silent assumption.

### INV-C5: Threading
- **macOS:** the host is main-thread-only — install, sync, and target/action callbacks all occur on the main thread. Activations are buffered host-internally and drained on the frame loop.
- **Linux:** the dbusmenu object is served on zbus's internal executor thread (blocking connection — no async runtime is introduced). Activations cross to the UI thread via channel (`crossbeam-channel`, existing dependency). The off-thread side carries `MenuItemId` values only — it never touches the MenuModel, the widget tree, or any UI state. Host state crossing threads must be `Send`.

This preserves SPEC-HAL-002's prohibition on async UI mutation: no thread other than the UI thread mutates anything.

### INV-C6: macOS Tracking Stall — Accepted
Native menu tracking on macOS runs an OS-modal run loop on the main thread; the frame loop stalls for the duration of tracking and resumes on dismissal. This is an accepted platform consequence of outward projection, recorded here so it is never filed as a defect.

---

## Invariant Class D — In-Window Menu Bar

### INV-D1: Composition Over Reinvention
The in-window bar drives one MenuSurface (SPEC-HAL-223) per open title. It does not implement menu list layout, hover, or dismissal internally.

### INV-D2: Bar-Level Ownership Only
The bar owns: title open and close, hover-switch between titles while a menu is open, horizontal Left/Right traversal, and title chrome state (rest, hover, active-open). All vertical and in-menu behavior delegates to SPEC-HAL-122 / SPEC-HAL-223.

### INV-D3: Title Chrome
Titles are flat: no button fill, no caret, no disclosure indicator. Hover and active-open states are visually distinct.

### INV-D4: Square Corners
The bar and its title cells use zero corner radius (SPEC-HAL-332). `push_rect`, never rounded.

### INV-D5: Theme-Resolved Color
All bar colors are resolved from the active theme at paint. No baked or hardcoded color values.

Mounting, strip allocation, and per-frame duties for the in-window bar are owned by Class G.

---

## Invariant Class E — Activation & Commands

### INV-E1: Uniform Dispatch Through the Action System
Every activation — native or in-window — resolves `MenuItemId → ActionId` through the model's binding table and executes through the **existing** action execution model (SPEC-HAL-020 / SPEC-HAL-176): engine-ranged ActionIds via router dispatch, application actions via their registered handler. No new dispatch machinery exists. The dispatch path is identical regardless of host.

### INV-E2: Drain Re-Entry
Hosts buffer activations internally. AppRoot drains `drain_activations()` once per frame on the UI loop, in the same per-frame phase as existing action flushing, and dispatches per INV-E1. There is no push path and no platform event channel.

### INV-E3: Single Shortcut Authority
Structured shortcuts live on `Action` (SPEC-HAL-020). The `BindingRegistry` remains the only framework dispatch table. Native hosts source key equivalents from the same `Action::shortcut`. No menu-local shortcut storage exists. OS-owned key equivalents never reach the framework as raw key events; their activations re-enter via INV-E2 — every shortcut dispatches exactly once on every platform.

---

## Invariant Class F — Dependencies & Module Boundaries

### INV-F1: No GTK
No menu host links GTK or any C UI toolkit. Native integration uses direct, pure-Rust bindings only.

### INV-F2: Target-Gated Native Dependencies
Native dependencies are declared under `[target.'cfg(...)'.dependencies]`, exactly as the native font crates are:

- macOS: `objc2`, `objc2-foundation`, `objc2-app-kit` — version-aligned with winit 0.30's own objc2 tree
- Linux: `zbus` (blocking API; no async runtime enters the dependency graph)

### INV-F3: Module Placement
- `src/model/menu_model.rs` — `MenuModel`, `MenuItemState`.
- `src/platform/menu_host.rs` — `MenuHost` trait, `MenuHostKind`, `resolve_menu_host_kind()`.
- `src/platform/native_menu_macos.rs` — `cfg(target_os = "macos")`.
- `src/platform/native_menu_linux.rs` — `cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))`.
- `src/widgets/menu_bar.rs` — the in-window `MenuBar` widget **and** the `InWindowMenuHost` controller. The controller lives in the widget layer, not the platform layer, because it requires widget-tree access.

Native hosts are siblings of `native_font_backend.rs`, `clipboard.rs`, and `window.rs` under `src/platform/`.

---

## Invariant Class G — Application Integration

### INV-G1: Host Ownership
AppRoot owns the active host (`Box<dyn MenuHost>` field, sibling of `toast_widget_node`). `App::run` resolves the kind, constructs the host after window creation, and hands it to AppRoot. The application supplies the MenuModel; AppRoot installs it on the active host at startup and on every model replacement.

### INV-G2: In-Window Mount
When the kind is `InWindow`, AppRoot mounts the `MenuBar` widget under `root_node` and retains its `NodeId` — the SPEC-HAL-269 toast ownership pattern. `InWindowMenuHost` wraps that `NodeId` and implements `MenuHost` by addressing the widget through the tree; the WidgetTree remains the sole owner of the widget instance. The bar claims the top strip of root layout; the base screen takes the remainder. Exact root-container mechanics are verified at task time against `App::run`'s actual root construction.

### INV-G3: Per-Frame Duties
Each frame, in AppRoot's existing update phase — never during layout or paint:

1. drain host activations → dispatch per Class E;
2. drain MenuModel dirty ids → `host.sync_item`.

SPEC-HAL-002's phase separation and deferred-mutation semantics are preserved: all dispatch occurs in the mutation-legal phase.

### INV-G4: Native Means No Bar Node
When the active host is native, AppRoot creates no bar node, ever. INV-C1's footprint guarantee has exactly one owner: AppRoot.

---

## 3. Interface

### MenuModel

```rust
pub struct MenuItemState {
    pub enabled: bool,
    pub checked: Option<bool>,
}

pub struct MenuModel { /* structure, bindings, live state, dirty queue */ }

impl MenuModel {
    // Build (application setup):
    pub fn add_title(&mut self, title: &str, items: Vec<MenuItem>);
    /// Binds an activatable leaf to its Action; snapshots the Action's
    /// structured Shortcut and derives the display hint (INV-A6).
    pub fn bind(&mut self, id: MenuItemId, action: ActionId, registry: &ActionRegistry);
    /// Declares an item checkable; initial value false.
    pub fn set_checkable(&mut self, id: MenuItemId);

    // Mutation (application runtime — INV-A5):
    pub fn set_enabled(&mut self, id: MenuItemId, enabled: bool);
    pub fn set_checked(&mut self, id: MenuItemId, checked: bool);
    pub fn set_label(&mut self, id: MenuItemId, label: String);

    // Drain & queries (AppRoot / hosts):
    pub fn drain_dirty(&mut self) -> Vec<MenuItemId>;
    pub fn item_state(&self, id: MenuItemId) -> Option<MenuItemState>;
    pub fn bound_action(&self, id: MenuItemId) -> Option<ActionId>;
}
```

### MenuHost

```rust
pub trait MenuHost {
    /// Realize the full model: structure, bindings, state.
    fn install(&mut self, model: &MenuModel);

    /// Mirror one item's current model state (enabled / checked / label)
    /// into the projection. The model is the only source (INV-A5).
    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);

    /// Drain activations buffered since the last call (INV-E2).
    fn drain_activations(&mut self) -> Vec<MenuItemId>;

    /// True only for the in-window host.
    fn occupies_in_window_bar(&self) -> bool;
}
```

### Resolution

```rust
pub enum MenuHostKind {
    MacOsNative,
    LinuxDbus,
    InWindow,
}

/// Pure probe. No construction, no window, no tree access (INV-B5).
pub fn resolve_menu_host_kind() -> MenuHostKind {
    #[cfg(target_os = "macos")]
    {
        return MenuHostKind::MacOsNative;
    }

    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    {
        if session_is_x11() && appmenu_registrar_owned() {
            return MenuHostKind::LinuxDbus;
        }
        return MenuHostKind::InWindow;
    }

    #[cfg(any(target_os = "windows", target_arch = "wasm32"))]
    {
        return MenuHostKind::InWindow;
    }
}
```

`session_is_x11()` reads `XDG_SESSION_TYPE`. `appmenu_registrar_owned()` issues `NameHasOwner("com.canonical.AppMenu.Registrar")` on the session bus. Construction of the concrete hosts occurs in `App::run` per Class G.

---

## 4. Policy Surface

The in-window bar declares its interaction policy. Native hosts are exempt — OS-owned interaction governs native menus.

```rust
pub struct MenuBarPolicy {
    /// How a closed menu opens.
    pub open_trigger: OpenTrigger,
    /// With one menu open, hovering another title switches to it.
    pub hover_switch_while_open: bool,
    /// Left/Right move between titles.
    pub horizontal_traversal: bool,
    /// Clicking the open title closes it.
    pub close_on_reactivate_title: bool,
    /// Conditions that dismiss the open menu.
    pub dismiss: DismissPolicy,
}

pub enum OpenTrigger {
    ClickToOpen,
    HoverToOpen,
}

pub struct DismissPolicy {
    pub on_click_outside: bool,
    pub on_escape: bool,
    pub on_activation: bool,
}
```

Canonical defaults: `open_trigger = ClickToOpen`, `hover_switch_while_open = true`, `horizontal_traversal = true`, `close_on_reactivate_title = true`, and every `DismissPolicy` field `true`.

---

## 5. Out of Scope

- Tray, dock, and status-item menus.
- Dynamic menu morphing beyond MenuModel replacement and state sync.
- Windows native `HMENU` menu bars.
- macOS native behavior beyond the standard roles named in INV-C3.
- The `_KDE_NET_WM_APPMENU_*` window-property association path — pending empirical Plasma verification; amendment path named in INV-C4.
- Wayland `org_kde_kwin_appmenu` protocol support.
- Any change to SPEC-HAL-020: `Action` remains a stateless definition; the registry remains stateless.
- Any change to SPEC-HAL-222: the `MenuItem` data shape is untouched.

---

## 6. Revision Record

**Revision 2 supersedes Revision 1 in full.** Corrections of Type-D character (internally contradictory or unimplementable clauses), resolved before implementation:

- Defined `MenuItemState` and fixed its ownership in the MenuModel; Revision 1 referenced the type without defining it and mandated a `checked` state with no owner anywhere in the system.
- Bound activation dispatch and shortcut authority to the existing Action System (SPEC-HAL-020 / 020A–D); Revision 1 invented a parallel "command registry" and "framework keymap" — a third shortcut authority.
- Rewrote macOS projection: Edit-menu responder-chain wiring contradicted uniform dispatch and is dead under sovereign text rendering; native selectors are now confined to NSApp standard roles.
- Replaced the nonexistent "platform event channel" re-entry with buffered drain on the frame loop.
- Split resolution (`MenuHostKind`, pure probe) from construction (`App::run`), removing the unimplementable nullary constructor on Linux and keeping the platform layer tree-free.
- Gated the Linux probe on X11 session type in addition to registrar presence; Wayland resolves in-window unconditionally. Recorded the Registrar-vs-window-property empirical question.
- Added threading law (INV-C5), the accepted macOS tracking stall (INV-C6), and the Application Integration class (G) defining host ownership, in-window mounting, and per-frame duties.
