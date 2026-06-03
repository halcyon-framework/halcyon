# SPEC-HAL-333: Menu Bar Host and Native Projection

**Status:** Binding  
**Layer:** Host / OS Integration / Interaction Contract  
**Scope:** Menu host layer — the application menu bar and its native or in-window realization. Excludes menu surfaces, menu items, and in-menu interaction (SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223).  
**Ground Truth:** SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223, SPEC-HAL-139, SPEC-HAL-132, SPEC-HAL-047, SPEC-HAL-103, SPEC-HAL-332

---

## 0. Purpose

This SPEC defines the contract for the **menu host**: the layer that realizes an application menu bar either as a native OS menu (projected outward) or as a framework-rendered in-window bar (sovereign), selected per platform.

This SPEC exists to prevent:
- menu bars built from generic Button primitives
- OS menu APIs reaching into the render graph, layout tree, or paint pipeline
- divergent menu definitions across platforms
- GTK or any other C UI toolkit entering the dependency graph

The menu host is the **single authority** for where a menu bar lives and how it is realized. Menu content and in-menu behavior remain owned by SPEC-HAL-222 / SPEC-HAL-223 / SPEC-HAL-122.

---

## 1. Conceptual Definition

**MenuModel** — the platform-agnostic definition of the application menu: an ordered set of top-level titles, each bound to a `MenuItem` tree (SPEC-HAL-222), plus a command sink keyed by `MenuItemId`. It carries no rendering, geometry, theme, or platform knowledge.

**MenuHost** — the realization of a MenuModel on the current platform. Exactly one is active per application. There are two kinds:
- **Native host** — projects the MenuModel into OS-owned menu chrome (macOS menu bar, Linux global menu). Occupies no in-window space.
- **In-window host** — renders the MenuModel as a framework-drawn menu bar via MenuSurface (SPEC-HAL-223). Occupies the top strip of the window.

The MenuModel is shared input; the host is the platform-variant realization. This is the native-text architecture of SPEC-HAL-047 / SPEC-HAL-103 applied to menus: one normalized definition, per-target backends, a sovereign fallback.

---

## 2. Sovereignty Boundary

### INV-S1: Surface Sovereignty
The wgpu surface is sovereign. No OS menu API renders into, queries, or mutates the render graph, the layout tree, or the paint pipeline.

### INV-S2: Native Menus Are Outward Projections
A native host emits a copy of the MenuModel into OS chrome and receives activations back as events. This is the same integration class as the native window frame (SPEC-HAL-139). The OS draws the menu; it does not enter the framework.

### INV-S3: Sovereign Fallback Is Total
The in-window host renders entirely within the framework, with zero OS menu involvement, and is available on every target.

---

## Invariant Class A — Model & Authority

### INV-A1: Model Purity
MenuModel is built only on `MenuItem` (SPEC-HAL-222) and `MenuItemId`. It holds no pixels, geometry, theme, focus, or platform state.

### INV-A2: Single Source of Truth
All hosts realize the same MenuModel. No host defines, augments, or reorders menu content. Per-context changes occur by replacing the model, never by host-local edits.

### INV-A3: Content Authority Unchanged
In-menu layout, hover, keyboard navigation, submenu expansion, and dismissal remain owned by MenuSurface (SPEC-HAL-223) under the interaction contract (SPEC-HAL-122). This SPEC governs only the bar and host selection.

---

## Invariant Class B — Host Resolution

### INV-B1: Exactly One Host
`resolve_menu_host()` returns exactly one active `MenuHost`. Resolution never fails; absence of a native host yields the in-window host.

### INV-B2: Native-First, Fallback-Total
Resolution selects a native host where the platform provides one, and falls back to the in-window host otherwise — the structure of `new_with_system_ui()` (SPEC-HAL-103).

### INV-B3: Linux Selection Is Runtime
On Linux, native availability is determined at **runtime** by global-menu registrar presence on the session bus, not at compile time. This differs from SPEC-HAL-103, where native font availability is a compile-time `cfg`.

### INV-B4: Per-Platform Host Policy
The active host is fixed by platform:

| Platform | Host |
|---|---|
| macOS | Native menu bar (`NSMenu`) |
| Linux — global-menu registrar present | Native global menu (DBus dbusmenu) |
| Linux — no registrar | In-window menu bar |
| Windows | In-window menu bar |
| WASM / other | In-window menu bar |

Windows uses the in-window host. The Win32 `HMENU` bar is not a native host under this SPEC.

---

## Invariant Class C — Native Projection

### INV-C1: Zero In-Window Footprint
A native host reports `occupies_in_window_bar() == false`. The application allocates no top menu strip when a native host is active.

### INV-C2: Projection Only
A native host translates the MenuModel into OS menu objects and propagates live item state (enabled, checked, label). It performs no in-window rendering.

### INV-C3: macOS Projection
The macOS host installs the MenuModel as `NSApp.mainMenu`. Standard roles are populated: the application menu (About, Hide, Quit) and an Edit menu wired to the responder chain (Undo, Redo, Cut, Copy, Paste, Select All). Item shortcuts are handed to the OS as key equivalents.

### INV-C4: Linux Projection
The Linux native host exposes the MenuModel over the `com.canonical.dbusmenu` / `AppMenu.Registrar` protocol, spoken directly on the session bus.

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

---

## Invariant Class E — Activation & Commands

### INV-E1: Uniform Dispatch
Every activation — native or in-window — dispatches through the command registry by `MenuItemId`. The dispatch path is identical regardless of host.

### INV-E2: Event Re-Entry
Native activations re-enter the application through the platform event channel and are dispatched on the application event loop, identically to in-window activations.

### INV-E3: Single Shortcut Registry
Keyboard shortcuts are owned by one command registry keyed by `MenuItemId`. A native host may delegate key-equivalent handling to the OS from this registry; the in-window and Windows/Linux paths dispatch shortcuts through the framework keymap from the same registry.

---

## Invariant Class F — Dependencies & Module Boundaries

### INV-F1: No GTK
No menu host links GTK or any C UI toolkit. Native integration uses direct, pure-Rust bindings only.

### INV-F2: Target-Gated Native Dependencies
Native dependencies are declared under `[target.'cfg(...)'.dependencies]`, as the native font crates are:
- macOS: `objc2` (with AppKit bindings)
- Linux: `zbus`

### INV-F3: Module Placement
- `src/model/menu_model.rs` — MenuModel, command registry.
- `src/platform/menu_host.rs` — `MenuHost` trait, `resolve_menu_host()`.
- `src/platform/native_menu_macos.rs` — `cfg(target_os = "macos")`.
- `src/platform/native_menu_linux.rs` — `cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))`.
- `src/widgets/menu_bar.rs` — in-window MenuBar host widget.

Native hosts are siblings of `native_font_backend.rs`, `clipboard.rs`, and `window.rs` under `src/platform/`.

---

## 3. Interface

### MenuHost

```rust
pub trait MenuHost {
    /// Realize the full model.
    fn install(&mut self, model: &MenuModel);

    /// Apply a live state change to one item (enabled / checked / label).
    fn sync_item(&mut self, id: MenuItemId, state: MenuItemState);

    /// Drain activations accumulated since the last call.
    fn drain_activations(&mut self) -> Vec<MenuItemId>;

    /// True only for the in-window host.
    fn occupies_in_window_bar(&self) -> bool;
}
```

### Resolution

```rust
pub fn resolve_menu_host() -> Box<dyn MenuHost> {
    #[cfg(target_os = "macos")]
    {
        return Box::new(MacOsMenuHost::new());
    }

    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    {
        if dbus_global_menu_registrar_available() {
            return Box::new(DbusMenuHost::new());
        }
        return Box::new(InWindowMenuBar::new());
    }

    #[cfg(any(target_os = "windows", target_arch = "wasm32"))]
    {
        return Box::new(InWindowMenuBar::new());
    }
}
```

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
- Dynamic menu morphing beyond MenuModel replacement.
- Windows native `HMENU` menu bars.
- macOS native behavior beyond the standard roles named in INV-C3.
