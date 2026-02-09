# RFC-HAL-236: Overlay Layer Composition and Hit-Test Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Composition Engine / Surface Orchestration
**Owner:** Core Architecture
**Depends On:** RFC-HAL-081, HAL-081C, HAL-127, HAL-234, HAL-235
**Applies To:** Tooltips, popovers, modals, coachmarks, input-capturing overlays

---

## 0. Purpose

This RFC governs how overlays are composed, layered, and hit-tested across Halcyon's runtime. It establishes projection ownership, input authority, and z-order jurisdiction within the Compositor.

It prevents uncontrolled stacking, rogue input capture, and unsound visual/interaction layering.

---

## 1. Motivation

Overlays are inherently fragile:
- Unordered stacking leads to occlusion bugs
- Rogue focus or input capture breaks accessibility
- Dismissals fail to return surfaces to correct state

Without authority law, the overlay layer becomes a visual and interaction gray zone.

HAL-236 makes overlay composition declarative, jurisdictional, and host-bound.

---

## 2. Overlay Classes

This RFC applies to all overlays including:
- Tooltips
- Popovers
- Dialogs / modals
- Menus
- Coachmarks
- Surface-anchored projection helpers

---

## 3. Binding Invariants

### INV-236-A: All overlays are projected through NavigationHost

No overlay may be manually pushed into the compositor. All must be routed through the host.

### INV-236-B: Overlay z-order must be declared

Every overlay must declare one of:
- `OverlayZ::AboveHost`
- `OverlayZ::Modal`
- `OverlayZ::BelowPointer`

### INV-236-C: Hit-test participation is explicit

Overlays must declare their `HitTestParticipation`:
- `CaptureAll`
- `PassThrough`
- `InteractiveBoundsOnly`

### INV-236-D: Input capture must be host-routed

Overlays may not intercept input directly. They must request input routing from the host.

### INV-236-E: Dismissal must route through NavigationIntent

All dismissal (escape, outside click, timer expiry) must be routed via `NavigationIntent::Dismiss`.

---

## 4. Composition Stack Ownership

- Compositor owns visual and hit-test order
- NavigationHost owns projection and lifecycle
- Overlay stack lives in a separate visual partition
- Overlay tree does not exist within the main scene graph

---

## 5. Overlay Context Identity

Overlays must declare:
- Their anchor (optional)
- Their modal group (optional)
- Their dismissal policy:
  - `on_escape`
  - `on_click_outside`
  - `explicit_only`

Overlays with unresolved anchors are invalid projections and must fail resolution.

---

## 6. Forward and Reverse Composition Flow

- Projection of an overlay triggers compositor allocation
- Host pushes overlay node with z-order and hit-test flags
- Input fusion layer routes pointer/focus events
- Overlay emits lifecycle events to host
- On dismissal, host deallocates compositor slot

---

## 7. Multiroot and Isolation

Overlays may not span across NavigationHost domains (see HAL-237). Each host is responsible for overlay isolation and cleanup.

Modal overlays are scoped per host and must not block unrelated surfaces.

---

## 8. Forbidden Patterns

- `add_overlay(child)` from within a widget
- Raw view construction injected into compositor
- Focus-stealing via imperative `.focus()` on overlay entry
- Overlays spawning other overlays without host projection

---

## 9. Status

Draft. To become Binding upon adoption.
