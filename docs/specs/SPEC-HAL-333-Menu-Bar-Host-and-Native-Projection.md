# SPEC-HAL-333: Menu Bar Host and Native Projection

**Status:** Binding
**Revision:** 4 — supersedes Revision 3 in full (see §6)
**Layer:** Host / Platform Projection / Application Integration / Interaction Contract
**Scope:** Menu host layer — the application main menu, its macOS native projection, its framework-rendered in-window realization, and its application-level integration. Excludes context menus, dropdowns, popovers, menu surfaces, menu items, and in-menu interaction (SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223).
**Ground Truth:** SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-018, SPEC-HAL-020 / 020A–D, SPEC-HAL-047, SPEC-HAL-103, SPEC-HAL-122, SPEC-HAL-132, SPEC-HAL-139, SPEC-HAL-158, SPEC-HAL-176, SPEC-HAL-222, SPEC-HAL-223, SPEC-HAL-269, SPEC-HAL-332

> Revision 4 restores macOS native projection for the application main menu only. Native projection is the same integration class as native text backends: a target-gated platform backend behind a normalized Halcyon contract. Halcyon remains the semantic authority.

---

## 0. Purpose

This SPEC defines the contract for the **menu host**: the layer that realizes the application main menu either as a macOS-native `NSMenu` projection or as a framework-rendered in-window bar. The selection is platform-specific and follows the native text backend pattern: one normalized model, target-gated backends, and no platform semantic authority.

This SPEC exists to prevent:

- menu bars built from generic Button primitives
- OS menu APIs entering the render graph, layout tree, paint pipeline, routing authority, focus authority, edit authority, or model authority
- a second (or third) command or shortcut registry parallel to the Action System
- host-local item state diverging from the model
- divergent menu definitions across platforms
- a menu strip occupying window space when no menu exists
- macOS users receiving a non-native main menu without a structural need
- native main-menu roles bypassing Halcyon's Action System, clipboard system, lifecycle policy, or window/domain authority

Menu content and in-menu behavior remain owned by SPEC-HAL-222 / SPEC-HAL-223 / SPEC-HAL-122. Command identity, execution, and shortcuts remain owned by the Action System (SPEC-HAL-020 / 020A–D).

---

## 1. Conceptual Definition

**MenuModel** — the single source of truth for the application menu. It owns exactly three tables:

1. **Structure** — an ordered set of top-level titles, each bound to a `MenuItem` tree (SPEC-HAL-222). Presentation data: labels, icons, separators, submenu shape.
2. **Bindings** — `MenuItemId → ActionId`. Command identity per activatable item, resolved against the Action System.
3. **Live state** — `MenuItemId → MenuItemState`. Runtime enabled / checked state.

It carries no rendering, geometry, theme, focus, or platform knowledge.

**MenuItemState** — the live state of one item:

```rust
pub struct MenuItemState {
    pub enabled: bool,
    /// None = not checkable (no check slot rendered).
    /// Some(b) = checkable, current value b.
    pub checked: Option<bool>,
}
```

State is owned by the MenuModel and *provided externally* to MenuItem — satisfying SPEC-HAL-222 INV-A2 literally. SPEC-HAL-222 and the `MenuItem` data shape are untouched by this SPEC.

**MenuHost** — the active realization of a `MenuModel` on the current platform. Exactly one exists per application process. It holds no authoritative menu state. It may present, mirror, and report; it may not decide, mutate, route, validate, focus, edit, or own state.

**MacOsMenuHost** — a platform backend under `src/platform/`, target-gated to macOS. It projects the `MenuModel` into `NSApp.mainMenu`, occupies no in-window space, and buffers `MenuItemId` activations back to AppRoot.

**InWindowMenuHost** — the framework-rendered fallback host. It projects the `MenuModel` into the in-window `MenuBar` widget through the shared **MenuBarMailbox** (the SPEC-HAL-269 ToastManager shared-state pattern). The WidgetTree remains the sole owner of the widget instance.

**MenuBar** — the in-window bar widget (Class D). Mounted only when the active host kind is in-window; claims the top strip via the root container's strip allocation (Class G).

**MenuHostKind** — the output of host resolution. Resolution is the menu equivalent of `FontManagerTextEngine::new_with_system_ui()` / native text backend selection: target-aware, deterministic, and separate from construction.

---

## 2. Sovereignty

### INV-S1: Surface Sovereignty
The wgpu surface is sovereign. No OS menu API renders into, queries, or mutates the render graph, the layout tree, or the paint pipeline.

### INV-S2: Native Menu Projection Is Outward Only
On macOS, the native main menu is an outward projection of Halcyon state. AppKit owns pixels and menu tracking for the system menu bar; Halcyon owns content, state, command identity, dispatch, lifecycle policy, text editing, clipboard semantics, focus, routing, and window/domain interpretation.

### INV-S3: Sovereign Fallback Is Total
The in-window host renders entirely within the framework, with zero OS menu involvement, and is available on every target. Windows, Linux, WASM, and unsupported platforms use this host unless a later SPEC explicitly adds a native backend.

---

## Invariant Class A — Model & Authority

### INV-A1: Model Purity
MenuModel is built only on `MenuItem` (SPEC-HAL-222), `MenuItemId`, `ActionId` bindings, and `MenuItemState`. It holds no pixels, geometry, theme, focus, or platform state.

### INV-A2: Single Source of Truth
The MenuModel owns all live item state — enabled, checked, label. The host holds no authoritative item state and does not define, augment, or reorder menu content. Structural change occurs by replacing the model; state change occurs only through the MenuModel mutation API.

### INV-A3: Content Authority Unchanged
In-window menu-surface layout, hover, keyboard navigation, submenu expansion, and dismissal remain owned by MenuSurface (SPEC-HAL-223) under the interaction contract (SPEC-HAL-122). Native macOS menu interaction is OS-owned presentation behavior only; it is not Halcyon semantic authority. This SPEC governs only the main-menu host, host selection, projection, and application integration.

### INV-A4: Action Binding
Every activatable leaf item binds `MenuItemId → ActionId`. Separators and submenu-carrier items bind nothing. There is no menu-local command registry and no menu-local keymap; command identity, execution, and shortcuts belong to the Action System (SPEC-HAL-020 / 020A–D).

### INV-A5: Mutation Discipline
Application code mutates the model only — `set_enabled`, `set_checked`, `set_label`. A mutation applies to the model immediately and queues the item id as dirty. AppRoot drains dirty ids each frame and mirrors them to the host via `sync_item`. `sync_item` is a projection refresh of an already-applied model change — never an independent edit channel. Direct host or mailbox mutation by application code is forbidden. Model and projection are structurally unable to diverge: `install` re-realizes the model; it reverts nothing because nothing host-local exists to revert.

### INV-A6: Shortcut Data Has One Authority
Structured shortcuts live on `Action` (SPEC-HAL-020). `MenuModel::bind` derives the display hint from the bound Action's structured `Shortcut` via `Shortcut::to_display_string`, writes it into the item's hint slot, and replaces any authored hint unconditionally; an unregistered action clears the slot.

Native macOS key equivalents are sourced at host install time from `ActionRegistry` through `MenuModel` bindings. `MenuModel` stores no `Shortcut`; hosts store only the OS projection required to mirror the installed menu. This preserves one shortcut authority, exact display/key-equivalent agreement, and no menu-local key dispatch table. If SPEC-HAL-020 ever gains runtime shortcut mutation, this clause must be amended in the same change.

---

## Invariant Class B — Host Resolution

### INV-B1: Exactly One Host
Resolution yields exactly one `MenuHostKind`; construction yields exactly one active `MenuHost`. Resolution never fails. Absence of a native capability yields `InWindow`.

### INV-B2: Backend Pattern Matches Native Text
Host selection follows the native text backend pattern (SPEC-HAL-047 / SPEC-HAL-103): platform-specific backends live behind one normalized Halcyon contract. Applications provide one `MenuModel`. The active backend realizes it without leaking platform details into widgets, layout, rendering, or application code.

### INV-B3: Per-Platform Host Policy

| Platform | Host |
|---|---|
| macOS | Native main menu (`NSMenu`) |
| Windows | In-window menu bar |
| Linux | In-window menu bar |
| WASM / other | In-window menu bar |

Windows native `HMENU` is not a host under this SPEC. Linux native global menus are not a host under this SPEC; DBus appmenu and Wayland appmenu protocols require separate empirical SPECs before re-entry.

### INV-B4: Resolution Is Split From Construction
`resolve_menu_host_kind()` is a deterministic probe returning the kind only. It performs no host construction, requires no widget tree access, and does not mutate the OS. `App::run` constructs the active host after window creation and hands it to AppRoot.

### INV-B5: Host Kind Is Process-Stable
The host kind is resolved once at startup and remains fixed for the process lifetime. Runtime platform changes do not re-resolve the main-menu host.

---

## Invariant Class C — Native macOS Projection

### INV-C1: Zero In-Window Footprint
When the active host is native macOS, AppRoot creates no `MenuBar` node and no top menu strip exists in the widget tree. The application content receives the same root layout it would receive with no menu bar.

### INV-C2: Projection Only
`MacOsMenuHost` translates the `MenuModel` into `NSMenu` / `NSMenuItem` objects and mirrors live item state from the model on `install` and `sync_item`. It holds no authoritative content or state. Reinstalling from the model replaces the projection; it does not merge host-local edits.

### INV-C3: Thin Projection Law
The macOS host may present, mirror, and report. It may not decide, mutate, route, validate, focus, edit, or own state. No AppKit callback may directly mutate Halcyon state. AppKit callbacks buffer `MenuItemId` activations only; AppRoot drains and dispatches in the mutation-legal frame phase.

### INV-C4: Standard App Roles
Native selectors are allowed only for narrowly scoped application-system roles whose semantics are already OS-owned or lifecycle-mediated: About, Hide, Hide Others, Show All, and a Quit request that enters Halcyon's lifecycle/shutdown policy unless the implementation proves direct `NSApp.terminate` preserves that policy.

Settings, Help, Window, and all document/application commands are ordinary Halcyon actions. They project as menu items but activate through `MenuItemId -> ActionId`.

### INV-C5: Edit Menu Is Halcyon-Owned
The Edit menu must never use AppKit responder-chain editing selectors for Cut, Copy, Paste, Undo, Redo, Select All, or related text commands. Halcyon's text editing, clipboard, undo, and selection systems are sovereign inside the wgpu surface. Edit items route through the Action System exactly like any other command.

### INV-C6: Services Are Capability-Mediated
macOS Services may exist only through explicit Halcyon capabilities. The obvious first bridge is clipboard/selection mediation through Halcyon's clipboard and text-selection contracts. No service may read, write, or mutate selection, clipboard, focus, or document state except through Halcyon-owned capability APIs.

### INV-C7: Window Menu Reflects Halcyon Window/Domain State
The native Window menu may only reflect Halcyon window/domain state. It may not create an independent window registry, decide focus, or mutate window/domain state outside Halcyon's lifecycle and focus contracts. Until multi-window focus/domain projection is implemented, Window-menu entries beyond inert standard presentation are optional and must not lie.

### INV-C8: Key Equivalents Re-Enter Through Activation
Native key equivalents are installed from structured `Action::shortcut` data. When AppKit consumes a key equivalent, the native target/action buffers the corresponding `MenuItemId`; the raw key path must not also dispatch the same command. Every shortcut dispatches at most once and always through AppRoot's menu activation drain.

### INV-C9: Main Thread
`MacOsMenuHost` is main-thread-only. Install, sync, and target/action callbacks occur on the main thread. This mirrors AppKit ownership and keeps UI mutation confined to the existing frame phase.

### INV-C10: Tracking Stall Accepted
Native macOS menu tracking may enter an OS-modal run loop and stall Halcyon's frame loop while a menu is open. This is accepted platform behavior for native main-menu projection and must not be filed as a defect unless state dispatch escapes the drain contract.

---

## Invariant Class D — In-Window Menu Bar

### INV-D1: Composition Over Reinvention
The bar drives one MenuSurface (SPEC-HAL-223) per open title. It does not implement menu list layout, hover, or dismissal internally.

### INV-D2: Bar-Level Ownership Only
The bar owns: title open and close, hover-switch between titles while a menu is open, horizontal Left/Right traversal, and title chrome state (rest, hover, active-open). All vertical and in-menu behavior delegates to SPEC-HAL-122 / SPEC-HAL-223.

### INV-D3: Title Chrome
Titles are flat: no button fill at rest, no caret, no disclosure indicator. Hover paints `controls.background_hover`. **The active-open title paints the popover surface (`surfaces.level3`) so title and popup read as one connected surface** — the open state must never be a near-invisible step off the bar color.

### INV-D4: Square Corners
The bar and its title cells use zero corner radius (SPEC-HAL-332). `push_rect`, never rounded.

### INV-D5: Theme-Resolved Color
All bar colors are resolved from the active theme at paint. No baked or hardcoded color values.

### INV-D6: Empty Projection Occupies Nothing
With zero titles, the bar lays out at zero height and paints no chrome. No model ⇒ no strip: an application that never supplies a MenuModel carries no menu footprint. (The strip follows the bar's reported height — Class G.)

Mounting, strip allocation, and per-frame duties for the bar are owned by Class G. Class D applies only when the active host is in-window.

> Popup-side emphasis (panel on `surfaces.level3`, selection-grade highlight, strong border) was corrected in MenuSurfaceOverlay during this revision cycle and applies to all its consumers. Those tokens are SPEC-HAL-223 surface territory; codifying them there is a queued 223 amendment. The light-theme `surfaces.level3` value remains a SPEC-HAL-332 §9 recalibration item.

---

## Invariant Class E — Activation & Commands

### INV-E1: Uniform Dispatch Through the Action System
Every non-standard-role activation, native or in-window, resolves `MenuItemId → ActionId` through the model's binding table and executes through the **existing** action execution model (SPEC-HAL-020): the registered handler is extracted and invoked with `&mut AppContext` in AppRoot's mutation-legal phase. No new dispatch machinery exists.

**Menu bindings are app-scope commands.** Engine-ranged ActionIds (SPEC-HAL-176) are keyboard-router territory; a menu binding one is an authoring error — rejected at dispatch with a diagnostic, never half-dispatched.

### INV-E2: Drain Re-Entry
Activations are buffered by the active host. AppRoot drains `drain_activations()` once per frame on the UI loop, in the same per-frame phase as existing action flushing, and dispatches per INV-E1. There is no push path.

### INV-E3: Single Shortcut Authority
Structured shortcuts live on `Action` (SPEC-HAL-020). The `BindingRegistry` remains the only framework dispatch table. Native key equivalents are projection data only; in-window hints are projection data only. No host owns a shortcut dispatch table.

---

## Invariant Class F — Dependencies & Module Boundaries

### INV-F1: No GTK, No General UI Toolkit
No menu host links GTK or any C/general-purpose UI toolkit. Native integration uses direct platform bindings only.

### INV-F2: Target-Gated Native Dependencies
macOS native menu dependencies must be declared under `[target.'cfg(target_os = "macos")'.dependencies]`, matching the native font backend pattern. The intended family is `objc2`, `objc2-foundation`, and `objc2-app-kit`, version-aligned with the tree already compatible with winit. No macOS menu dependency may be visible to Windows, Linux, WASM, or unsupported targets.

### INV-F3: Module Placement
- `src/model/menu_model.rs` — `MenuModel`, `MenuItemState`.
- `src/platform/menu_host.rs` — `MenuHost` trait, `MenuHostKind`, and `resolve_menu_host_kind()`.
- `src/platform/native_menu_macos.rs` — `MacOsMenuHost`, `cfg(target_os = "macos")`.
- `src/widgets/menu_bar.rs` — the `MenuBar` widget, `MenuBarMailbox`, and `InWindowMenuHost`. The in-window host lives in the widget layer because its data contract is the widget's mailbox.

Native hosts are platform backends, parallel to native text/font backends. Widgets never import AppKit types.

---

## Invariant Class G — Application Integration

### INV-G1: Host Ownership
AppRoot owns the active host: `menu_host: Option<Box<dyn MenuHost>>`, sibling of `toast_widget_node`, with `menu_bar_node: Option<NodeId>` alongside for the in-window host only. `App::run` resolves the host kind, constructs the host after window creation, and hands it to AppRoot via `set_menu_host`. The application supplies the MenuModel through `AppContext::set_menu_model`; AppRoot installs it on the host at startup and on every model replacement (install-once flag cleared by `set_menu_model`).

### INV-G2: In-Window Mount and Strip Mechanics
When the active host is in-window, `App::run` mounts the `MenuBar` widget as a child of the root `ScreenHost` and retains its `NodeId` — the SPEC-HAL-269 toast ownership pattern. Data flows host ↔ widget exclusively through the shared `MenuBarMailbox`; **no tree access crosses the host bridge**. `ScreenHost` is told the bar's `NodeId` (`set_menu_bar_child`) and allocates the top strip: the bar is laid out first at full width with loose height; every other child takes the remainder below the strip. With no registered bar — or a zero-height bar (INV-D6) — layout is identical to the pre-menu behavior.

Consequences, recorded: modal subtrees and the toast overlay lay out below the strip; the bar stays visible above modal scrims; modal-first input routing (SPEC-HAL-137) keeps the bar inert while a modal is mounted.

### INV-G3: Native Means No Bar Node
When the active host is native macOS, AppRoot creates no bar node and does not register a menu-bar strip child with `ScreenHost`. This is the sole owner of INV-C1's footprint guarantee.

### INV-G4: Per-Frame Duties
Each frame, in AppRoot's existing flush phase (`flush_pending_actions_all`, after `sync_toast_widget`) — never during layout or paint:

1. install the model on the host if newly supplied or replaced (INV-G1);
2. drain MenuModel dirty ids → `host.sync_item` (INV-A5);
3. drain host activations → dispatch per Class E;
4. if and only if `menu_bar_node` exists, apply the mailbox to the bar widget (`apply_mailbox`) and, when it reports a change, mark the bar node layout-dirty — **dirty authority lives in AppRoot, never in the widget** (SPEC-HAL-158).

SPEC-HAL-002's phase separation and deferred-mutation semantics are preserved: all dispatch occurs in the mutation-legal phase.

---

## 3. Interface

### MenuModel

Interface excerpts below show public API only; all fields are private unless shown.

```rust
pub struct MenuItemState {
    pub enabled: bool,
    pub checked: Option<bool>,
}

pub struct MenuModel;

impl MenuModel {
    // Build (application setup):
    pub fn add_title(&mut self, title: &str, items: Vec<MenuItem>);
    /// Binds an activatable leaf to its Action; derives the display hint
    /// from the Action's structured Shortcut (INV-A6). No Shortcut is stored.
    pub fn bind(&mut self, id: MenuItemId, action: ActionId, registry: &ActionRegistry);
    /// Declares an item checkable; initial value false.
    pub fn set_checkable(&mut self, id: MenuItemId);

    // Mutation (application runtime — INV-A5):
    pub fn set_enabled(&mut self, id: MenuItemId, enabled: bool);
    pub fn set_checked(&mut self, id: MenuItemId, checked: bool);
    pub fn set_label(&mut self, id: MenuItemId, label: String);

    // Drain & queries (AppRoot / host):
    pub fn drain_dirty(&mut self) -> Vec<MenuItemId>;
    pub fn item_state(&self, id: MenuItemId) -> Option<MenuItemState>;
    pub fn item_label(&self, id: MenuItemId) -> Option<&str>;
    pub fn bound_action(&self, id: MenuItemId) -> Option<ActionId>;
}
```

### MenuHost

```rust
pub trait MenuHost {
    /// Realize the full model: structure, bindings, live state, and
    /// host-specific projection data such as native key equivalents.
    fn install(&mut self, model: &MenuModel, registry: &ActionRegistry);

    /// Mirror one item's current model state into the projection. The model
    /// is the only source (INV-A5). Implementations mirror enabled + label;
    /// checked state is mirrored where the active host supports a check slot.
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
    InWindow,
}

pub fn resolve_menu_host_kind() -> MenuHostKind {
    #[cfg(target_os = "macos")]
    {
        return MenuHostKind::MacOsNative;
    }

    #[cfg(not(target_os = "macos"))]
    {
        return MenuHostKind::InWindow;
    }
}
```

### InWindowMenuHost

```rust
pub struct InWindowMenuHost;

impl InWindowMenuHost {
    pub fn new(mailbox: Rc<RefCell<MenuBarMailbox>>) -> Self;
}

impl MenuHost for InWindowMenuHost {
    fn install(&mut self, model: &MenuModel, registry: &ActionRegistry);
    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);
    fn drain_activations(&mut self) -> Vec<MenuItemId>;
    fn occupies_in_window_bar(&self) -> bool;
}
```

### MacOsMenuHost

```rust
#[cfg(target_os = "macos")]
pub struct MacOsMenuHost;

#[cfg(target_os = "macos")]
impl MacOsMenuHost {
    pub fn new() -> Self;
}

#[cfg(target_os = "macos")]
impl MenuHost for MacOsMenuHost {
    fn install(&mut self, model: &MenuModel, registry: &ActionRegistry);
    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);
    fn drain_activations(&mut self) -> Vec<MenuItemId>;
    fn occupies_in_window_bar(&self) -> bool;
}
```

### Application entry points

```rust
impl AppContext {
    /// Supply or replace the application menu model (INV-G1).
    pub fn set_menu_model(&mut self, model: MenuModel);
    /// Runtime mutation access (INV-A5).
    pub fn menu_model_mut(&mut self) -> Option<&mut MenuModel>;
}
```

---

## 4. Policy Surface

The in-window bar declares its interaction policy. Native macOS is exempt; AppKit owns menu tracking and presentation behavior, while Halcyon owns state and dispatch.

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

Naming note, recorded: `widgets::menu_bar::DismissPolicy` shares its name with the SPEC-HAL-127 type in `core/overlay_root.rs`; it stays module-scoped (not re-exported). A rename remains available as a one-line errata if ruled.

---

## 5. Out of Scope

- Windows native `HMENU` menu bars.
- Linux dbusmenu / `_KDE_NET_WM_APPMENU_*` / Wayland `org_kde_kwin_appmenu`.
- Tray, dock, and status-item menus.
- Dynamic menu morphing beyond MenuModel replacement and state sync.
- Checked-state popup visuals — the named SPEC-HAL-223 gap; `MenuItemState.checked` and `set_checkable` exist in the model and await the 223 amendment.
- Submenu expansion in in-window bar popups — pending MenuSurfaceOverlay verification (SPEC-HAL-223 territory). Native macOS submenus are projection of the existing `MenuItem` tree and do not validate in-window submenu behavior.
- Alt-mnemonic bar activation — named candidate §4 extension, not yet ruled.
- macOS native behavior beyond this SPEC's named main-menu roles and projection rules.
- Any change to SPEC-HAL-020: `Action` remains a stateless definition; the registry remains stateless.
- Any change to SPEC-HAL-222: the `MenuItem` data shape is untouched.

---

## 6. Revision Record

**Revision 4 supersedes Revision 3 in full.** Ruling (JC, 2026-06-11): macOS returns to native main-menu projection; Windows/Linux/WASM keep the in-window host. The architecture follows native text backend precedent: one normalized Halcyon model, target-gated platform backends, deterministic host resolution, and strict projection-only OS authority. Changes:

- Restored Class B host resolution with `MacOsNative` and `InWindow`; Linux native probing remains out of scope and Windows native `HMENU` remains forbidden.
- Restored Class C as macOS-only native projection: `NSMenu` may present, mirror, and report, but may not decide, mutate, route, validate, focus, edit, or own state.
- Bound Edit menu commands unconditionally to Halcyon actions; AppKit responder-chain edit selectors are forbidden for Halcyon text.
- Bound Services to explicit Halcyon capabilities, starting with clipboard/selection mediation; no ambient service access is allowed.
- Bound Window menu projection to Halcyon window/domain state and forbade independent window authority.
- Reintroduced a `MenuHost` trait and host-kind resolution; `InWindowMenuHost` returns as the widget-layer backend and `MacOsMenuHost` becomes the macOS platform backend.
- Changed `MenuHost::install` to receive `ActionRegistry`, so native key equivalents derive from `Action::shortcut` without restoring `Shortcut` storage to `MenuModel`.
- Restored the native zero-footprint law: macOS native host creates no `MenuBar` node and no top strip.

**Revision 3 supersedes Revision 2 in full.** Ruling (JC, 2026-06-10): **in-house solution all the way** — the in-window Halcyon-rendered menu bar is the only menu host on every platform. Changes:

- Retired Class B (resolution) and Class C (native projection) in full: `MenuHostKind`, `resolve_menu_host_kind`, the Linux session/registrar probes, the per-platform host table, macOS/Linux projection law, threading law, and the tracking-stall record. Class letters B, C, and invariant G4 are not reused.
- Collapsed the `MenuHost` trait to a concrete bridge struct (single realization; the trait's `occupies_in_window_bar` answered a question only resolution asked). `src/platform/menu_host.rs` deleted; `zbus` removed from the dependency graph (INV-F2: the menu system introduces zero crates).
- INV-A6 rewritten: display hints derive at bind time; the per-binding `Shortcut` snapshot and `bound_shortcut` query — whose only purpose was native key equivalents — are removed. No `Shortcut` is stored anywhere in the menu system.
- INV-G2 corrected against the implementation: the host bridge addresses the widget through the shared `MenuBarMailbox` (SPEC-HAL-269 pattern), never through the tree; `ScreenHost` owns strip allocation via the registered bar child; AppRoot owns layout-dirty marking (SPEC-HAL-158). Revision 2's "addressing the widget through the tree" wording was wrong on both mechanism and authority.
- INV-E1 extended with the implemented dispatch law: menu bindings are app-scope; engine-ranged ActionIds are rejected with a diagnostic.
- Codified from validated implementation: INV-D6 (empty projection occupies nothing — no model, no strip) and the INV-D3 open-title emphasis contract (active-open title paints `surfaces.level3`, connecting visually to the popup). Popup-side token corrections live in MenuSurfaceOverlay pending the queued SPEC-HAL-223 amendment; light-theme `level3` remains a SPEC-HAL-332 §9 item.

**Revision 2 superseded Revision 1 in full.** Corrections of Type-D character (internally contradictory or unimplementable clauses), resolved before implementation: defined `MenuItemState` and fixed its ownership; bound dispatch and shortcut authority to the existing Action System; rewrote macOS projection around NSApp standard roles; replaced the nonexistent platform event channel with buffered drain; split resolution from construction; gated the Linux probe on session type; added threading law, the macOS tracking-stall record, and Class G.
