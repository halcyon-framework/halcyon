# SPEC-HAL-333: Menu Bar Host and Native Projection

**Status:** Binding
**Revision:** 3 — supersedes Revision 2 in full (see §6)
**Layer:** Host / Application Integration / Interaction Contract
**Scope:** Menu host layer — the application menu bar, its framework-rendered realization, and its application-level integration. Excludes menu surfaces, menu items, and in-menu interaction (SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223).
**Ground Truth:** SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223, SPEC-HAL-132, SPEC-HAL-332, SPEC-HAL-020 / 020A–D, SPEC-HAL-018, SPEC-HAL-158, SPEC-HAL-176, SPEC-HAL-269

> The filename retains the Revision 1/2 title for cross-reference stability. Native projection is retired by ruling (§6); this document governs the in-house menu host.

---

## 0. Purpose

This SPEC defines the contract for the **menu host**: the layer that realizes an application menu bar as a framework-rendered in-window bar — on every platform, by ruling (JC, 2026-06-10). There is no native menu projection in Halcyon: no `NSMenu`, no dbusmenu, no `HMENU`. The menu system is sovereign everywhere.

This SPEC exists to prevent:

- menu bars built from generic Button primitives
- OS menu APIs entering the dependency graph, the render path, or the event path
- a second (or third) command or shortcut registry parallel to the Action System
- host-local item state diverging from the model
- divergent menu definitions across platforms
- a menu strip occupying window space when no menu exists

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

**MenuHost** — the concrete bridge between AppRoot and the in-window `MenuBar` widget. Exactly one exists per application. It holds no tree access and no authoritative state: projection data and activations flow through the shared **MenuBarMailbox** (the SPEC-HAL-269 ToastManager shared-state pattern). The WidgetTree remains the sole owner of the widget instance.

**MenuBar** — the in-window bar widget (Class D). Mounted by `App::run` as a child of the root container; claims the top strip via the root container's strip allocation (Class G).

There is no host *resolution*. One realization exists; `App::run` constructs it unconditionally after window creation.

---

## 2. Sovereignty

### INV-S1: Surface Sovereignty
The wgpu surface is sovereign. No OS menu API renders into, queries, or mutates the render graph, the layout tree, or the paint pipeline.

### INV-S2: The Menu System Is Sovereign-Total
The menu bar and its popups render entirely within the framework on every target. Zero OS menu involvement exists — as law, not as fallback. (Revision 2's INV-S3 fallback clause is subsumed here; the fallback became the only path.)

---

## Invariant Class A — Model & Authority

### INV-A1: Model Purity
MenuModel is built only on `MenuItem` (SPEC-HAL-222), `MenuItemId`, `ActionId` bindings, and `MenuItemState`. It holds no pixels, geometry, theme, focus, or platform state.

### INV-A2: Single Source of Truth
The MenuModel owns all live item state — enabled, checked, label. The host holds no authoritative item state and does not define, augment, or reorder menu content. Structural change occurs by replacing the model; state change occurs only through the MenuModel mutation API.

### INV-A3: Content Authority Unchanged
In-menu layout, hover, keyboard navigation, submenu expansion, and dismissal remain owned by MenuSurface (SPEC-HAL-223) under the interaction contract (SPEC-HAL-122). This SPEC governs only the bar, the host bridge, and application integration.

### INV-A4: Action Binding
Every activatable leaf item binds `MenuItemId → ActionId`. Separators and submenu-carrier items bind nothing. There is no menu-local command registry and no menu-local keymap; command identity, execution, and shortcuts belong to the Action System (SPEC-HAL-020 / 020A–D).

### INV-A5: Mutation Discipline
Application code mutates the model only — `set_enabled`, `set_checked`, `set_label`. A mutation applies to the model immediately and queues the item id as dirty. AppRoot drains dirty ids each frame and mirrors them to the host via `sync_item`. `sync_item` is a projection refresh of an already-applied model change — never an independent edit channel. Direct host or mailbox mutation by application code is forbidden. Model and projection are structurally unable to diverge: `install` re-realizes the model; it reverts nothing because nothing host-local exists to revert.

### INV-A6: Shortcut Hints Are Derived, Never Stored
Shortcut display hints are derived at `bind` time from the bound Action's structured `Shortcut` via `Shortcut::to_display_string`, written into the item's hint slot — derived output replaces any authored hint unconditionally; an unregistered action clears the slot. **The menu system stores no `Shortcut` anywhere** (Revision 2's per-binding snapshot existed for native key equivalents and is retired with them). Hint freshness relies on Action definitions being immutable after registration; if SPEC-HAL-020 ever gains runtime shortcut mutation, hint refresh must be revisited in the same amendment.

---

## Invariant Class B — retired

Revision 2's Class B (Host Resolution: `MenuHostKind`, native-first fallback, the Linux session probe, the per-platform host table) is retired in full. One host kind exists; nothing resolves. The class letter is not reused.

---

## Invariant Class C — retired

Revision 2's Class C (Native Projection: macOS `NSMenu`, Linux dbusmenu, threading, tracking stall) is retired in full by ruling. The class letter is not reused.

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

Mounting, strip allocation, and per-frame duties for the bar are owned by Class G.

> Popup-side emphasis (panel on `surfaces.level3`, selection-grade highlight, strong border) was corrected in MenuSurfaceOverlay during this revision cycle and applies to all its consumers. Those tokens are SPEC-HAL-223 surface territory; codifying them there is a queued 223 amendment. The light-theme `surfaces.level3` value remains a SPEC-HAL-332 §9 recalibration item.

---

## Invariant Class E — Activation & Commands

### INV-E1: Uniform Dispatch Through the Action System
Every activation resolves `MenuItemId → ActionId` through the model's binding table and executes through the **existing** action execution model (SPEC-HAL-020): the registered handler is extracted and invoked with `&mut AppContext` in AppRoot's mutation-legal phase. No new dispatch machinery exists.

**Menu bindings are app-scope commands.** Engine-ranged ActionIds (SPEC-HAL-176) are keyboard-router territory; a menu binding one is an authoring error — rejected at dispatch with a diagnostic, never half-dispatched.

### INV-E2: Drain Re-Entry
Activations are buffered (bar → mailbox). AppRoot drains `drain_activations()` once per frame on the UI loop, in the same per-frame phase as existing action flushing, and dispatches per INV-E1. There is no push path.

### INV-E3: Single Shortcut Authority
Structured shortcuts live on `Action` (SPEC-HAL-020). The `BindingRegistry` remains the only dispatch table. No menu-local shortcut storage exists (INV-A6). The menu displays derived hints; it never dispatches keys.

---

## Invariant Class F — Dependencies & Module Boundaries

### INV-F1: No GTK, No C UI Toolkit
Unchanged as law. Trivially satisfied: the menu system links nothing.

### INV-F2: Zero Dependencies
The menu system introduces **no crates**. Revision 2's target-gated native dependencies (`zbus`; the planned objc2 set) are removed with native projection.

### INV-F3: Module Placement
- `src/model/menu_model.rs` — `MenuModel`, `MenuItemState`.
- `src/widgets/menu_bar.rs` — the `MenuBar` widget, the `MenuBarMailbox`, and the concrete `MenuHost` bridge. The bridge lives in the widget layer because its data contract is the widget's mailbox.

`src/platform/menu_host.rs` is deleted. The platform layer has no menu knowledge.

---

## Invariant Class G — Application Integration

### INV-G1: Host Ownership
AppRoot owns the host: `menu_host: Option<MenuHost>` (concrete, unboxed), sibling of `toast_widget_node`, with `menu_bar_node: Option<NodeId>` alongside. `App::run` constructs the host unconditionally after window creation and hands both to AppRoot via `set_menu_host`. The application supplies the MenuModel through `AppContext::set_menu_model`; AppRoot installs it on the host at startup and on every model replacement (install-once flag cleared by `set_menu_model`).

### INV-G2: Mount and Strip Mechanics
`App::run` mounts the `MenuBar` widget as a child of the root `ScreenHost` and retains its `NodeId` — the SPEC-HAL-269 toast ownership pattern. Data flows host ↔ widget exclusively through the shared `MenuBarMailbox`; **no tree access crosses the host bridge**. `ScreenHost` is told the bar's `NodeId` (`set_menu_bar_child`) and allocates the top strip: the bar is laid out first at full width with loose height; every other child takes the remainder below the strip. With no registered bar — or a zero-height bar (INV-D6) — layout is identical to the pre-menu behavior.

Consequences, recorded: modal subtrees and the toast overlay lay out below the strip; the bar stays visible above modal scrims; modal-first input routing (SPEC-HAL-137) keeps the bar inert while a modal is mounted.

### INV-G3: Per-Frame Duties
Each frame, in AppRoot's existing flush phase (`flush_pending_actions_all`, after `sync_toast_widget`) — never during layout or paint:

1. install the model on the host if newly supplied or replaced (INV-G1);
2. drain MenuModel dirty ids → `host.sync_item` (INV-A5);
3. drain host activations → dispatch per Class E;
4. apply the mailbox to the bar widget (`apply_mailbox`) and, when it reports a change, mark the bar node layout-dirty — **dirty authority lives in AppRoot, never in the widget** (SPEC-HAL-158).

SPEC-HAL-002's phase separation and deferred-mutation semantics are preserved: all dispatch occurs in the mutation-legal phase.

(Revision 2's INV-G4 — native means no bar node — is retired with native projection. The letter is not reused.)

---

## 3. Interface

### MenuModel

```rust
pub struct MenuItemState {
    pub enabled: bool,
    pub checked: Option<bool>,
}

pub struct MenuModel { /* structure, bindings (MenuItemId → ActionId), live state, dirty queue */ }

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

### MenuHost (concrete bridge)

```rust
pub struct MenuHost { /* Rc<RefCell<MenuBarMailbox>> */ }

impl MenuHost {
    pub fn new(mailbox: Rc<RefCell<MenuBarMailbox>>) -> Self;
    /// Realize the full model into the mailbox: projected titles with live
    /// enabled state applied; stale per-item syncs dropped.
    pub fn install(&mut self, model: &MenuModel);
    /// Mirror one item's current model state (enabled / label; checked is
    /// the named SPEC-HAL-223 popup-visuals gap) into the mailbox (INV-A5).
    pub fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);
    /// Drain activations buffered since the last call (INV-E2).
    pub fn drain_activations(&mut self) -> Vec<MenuItemId>;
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

The bar declares its interaction policy.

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

- Native menus on any platform — macOS `NSMenu`, Linux dbusmenu / `_KDE_NET_WM_APPMENU_*` / Wayland `org_kde_kwin_appmenu`, Windows `HMENU` — retired by ruling, permanently.
- Tray, dock, and status-item menus.
- Dynamic menu morphing beyond MenuModel replacement and state sync.
- Checked-state popup visuals — the named SPEC-HAL-223 gap; `MenuItemState.checked` and `set_checkable` exist in the model and await the 223 amendment.
- Submenu expansion in bar popups — pending MenuSurfaceOverlay verification (SPEC-HAL-223 territory).
- Alt-mnemonic bar activation — named candidate §4 extension, not yet ruled.
- Any change to SPEC-HAL-020: `Action` remains a stateless definition; the registry remains stateless.
- Any change to SPEC-HAL-222: the `MenuItem` data shape is untouched.

---

## 6. Revision Record

**Revision 3 supersedes Revision 2 in full.** Ruling (JC, 2026-06-10): **in-house solution all the way** — the in-window Halcyon-rendered menu bar is the only menu host on every platform. Changes:

- Retired Class B (resolution) and Class C (native projection) in full: `MenuHostKind`, `resolve_menu_host_kind`, the Linux session/registrar probes, the per-platform host table, macOS/Linux projection law, threading law, and the tracking-stall record. Class letters B, C, and invariant G4 are not reused.
- Collapsed the `MenuHost` trait to a concrete bridge struct (single realization; the trait's `occupies_in_window_bar` answered a question only resolution asked). `src/platform/menu_host.rs` deleted; `zbus` removed from the dependency graph (INV-F2: the menu system introduces zero crates).
- INV-A6 rewritten: display hints derive at bind time; the per-binding `Shortcut` snapshot and `bound_shortcut` query — whose only purpose was native key equivalents — are removed. No `Shortcut` is stored anywhere in the menu system.
- INV-G2 corrected against the implementation: the host bridge addresses the widget through the shared `MenuBarMailbox` (SPEC-HAL-269 pattern), never through the tree; `ScreenHost` owns strip allocation via the registered bar child; AppRoot owns layout-dirty marking (SPEC-HAL-158). Revision 2's "addressing the widget through the tree" wording was wrong on both mechanism and authority.
- INV-E1 extended with the implemented dispatch law: menu bindings are app-scope; engine-ranged ActionIds are rejected with a diagnostic.
- Codified from validated implementation: INV-D6 (empty projection occupies nothing — no model, no strip) and the INV-D3 open-title emphasis contract (active-open title paints `surfaces.level3`, connecting visually to the popup). Popup-side token corrections live in MenuSurfaceOverlay pending the queued SPEC-HAL-223 amendment; light-theme `level3` remains a SPEC-HAL-332 §9 item.

**Revision 2 superseded Revision 1 in full.** Corrections of Type-D character (internally contradictory or unimplementable clauses), resolved before implementation: defined `MenuItemState` and fixed its ownership; bound dispatch and shortcut authority to the existing Action System; rewrote macOS projection around NSApp standard roles; replaced the nonexistent platform event channel with buffered drain; split resolution from construction; gated the Linux probe on session type; added threading law, the macOS tracking-stall record, and Class G.
