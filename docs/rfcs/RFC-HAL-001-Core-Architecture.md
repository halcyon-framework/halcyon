# RFC-HAL-001: **Core Architecture**

### *Definitive Specification of the Halcyon UI Engine*

**Author:** Daedalus
**Status:** Foundational
**Depends on:**

* **RFC-HAL-002** (Constitution & Architectural Invariants)
* **RFC-HAL-002A** (Amendment Guidelines)
* RFC-HAL-018 (App/Screen framework)
* RFC-HAL-007 (State Model)
* RFC-HAL-009 (Event Routing)
* RFC-HAL-024/026 (Coordinate & Layout Invalidation Models)
* RFC-HAL-047–067 (Text & Font System)
* RFC-HAL-092 (Unified Typography Rules)
* RFC-HAL-103/104 (Font Metrics & Pixel Stability)

---

# 1. Purpose

This RFC defines the **core architectural model** of the Halcyon UI Engine.

It documents:

* The structural identity of Halcyon
* How apps are organized
* How screens and navigation function
* How the widget tree is formed
* How state flows through the system
* How phases are orchestrated
* How safety and determinism are enforced
* How rendering is derived from pure state

This RFC is the **central authoritative overview** that all later RFCs refine.

---

# 2. Architectural Overview

Halcyon is a **retained-mode, GPU-first UI framework** designed for:

* correctness
* determinism
* architectural safety
* extremely high rendering stability
* high-performance text systems
* complex application flows

The architecture is built around **Constitutional invariants** (RFC-HAL-002) that prevent all known failure modes of Rust UI engines.

At the highest level, Halcyon is composed of:

1. **App** (root controller, owns state and navigation)
2. **Screens** (top-level UI containers)
3. **WidgetTree** (retained-mode UI structure)
4. **Phased engine** (rebuild → layout → scene → paint)
5. **Scene graph + renderer**
6. **Event routing & input fusion**
7. **Font, text, and typography pipelines**

This document describes how these parts interrelate.

---

# 3. The App

The **App** is the root of the entire UI system.

Responsibilities:

* Own the global `AppState`
* Maintain the `NavigationStack`
* Execute all phase orchestration
* Accept OS events
* Schedule deferred mutations
* Host global services (fonts, theme, time, etc.)
* Provide a stable root widget (AppRoot)
* Trigger frame rendering

The App never stores widget references.
It stores:

* IDs
* State
* Screen stack
* Global environment

---

# 4. Screens

A **Screen** is a top-level view.
Only one screen is active at a time, but the stack may contain many.

Screens:

* Are pure factories: `(state) -> WidgetTree`
* Do not store references to other screens
* Communicate solely via navigation events
* May mutate AppState during callbacks
* Are rebuilt whenever navigated to

Navigation is entirely **event-driven**, per RFC-HAL-018 and Constitution.

Screens must obey:

* no persistent references to parents
* no mutation outside callbacks
* no direct access to other screens
* no cross-tree references

Screens render via a root widget just like any other UI node.

---

# 5. WidgetTree (Retained-Mode UI Structure)

The WidgetTree is Halcyon’s persistent UI structure.

### Properties:

* Owned exclusively by the App
* Indexed by stable `WidgetId`
* Nodes store widget instances and widget-local state
* Rebuilt partially or fully every frame depending on dirtiness
* Used for:

  * event routing
  * layout
  * scene building

This tree is **not a DOM**.
There are no pointers — only IDs.

Conforms to constitutional rules:

* No parent references inside nodes
* No sibling references
* No persistent borrows across frames
* All relationships via integer IDs

Widget instances are purely retained-mode objects with:

* props
* internal state
* children
* identity key

---

# 6. State Model

Halcyon uses a **unidirectional state flow**:

### 6.1 Global State (`AppState`)

* Application-level data
* Shared across screens
* Mutated through explicit `cx.update(...)` calls
* Never mutated implicitly

### 6.2 Widget Local State

* Lives inside the WidgetTree
* Identified by `WidgetId`
* Survives rebuilds
* Immutable during layout and paint
* Only mutated during designated state update phase

### 6.3 Ephemeral State (layout/text/etc.)

* Recreated each frame
* Not stored persistently
* Not referenced by widgets
* Not accessible outside their phase

This model ensures deterministic updates and safe memory behavior.

---

# 7. Event System & Input Fusion

Events flow:

1. OS input events arrive
2. InputFusion normalizes them
3. EventRouter dispatches them to widgets using:

  * hit-testing
  * focus model
  * routing rules
4. Widget callbacks may:

  * update local state
  * update AppState
  * emit navigation events
  * request tree mutations

**Direct tree mutation is forbidden** outside the mutation queue.

Event-handling must be:

* synchronous
* pure except for controlled mutations
* order-deterministic

---

# 8. Navigation Model

Navigation is a **stack**:

```
ScreenStack = Vec<ScreenInstance>
```

Screens push, pop, or replace via **NavEvents**, not direct calls.

Screens themselves:

* never hold references to one another
* are rebuilt fresh from AppState when navigated to
* cannot mutate navigation during layout or paint

Valid actions:

* `Push(ScreenId)`
* `Pop`
* `PopTo(index)`
* `Replace(ScreenId)`
* `Custom(...)`

Navigation events are applied only during Deferred Mutation phase.

---

# 9. The Frame Phases

Every frame is organized strictly as defined in RFC-HAL-002:

### **Phase 1 — Intake**

Raw OS events captured.

### **Phase 2 — Deferred Mutations**

All requested mutations applied:

* navigation
* widget tree edits
* internal state transitions
* async results applied safely

### **Phase 3 — Rebuild**

Widgets rebuilt from:

* AppState
* old retained children
* props

Rebuild is deterministic and identity-based.

### **Phase 4 — Layout**

Layout engine computes:

* sizes
* positions
* constraints
* baselines
* scroll ranges

No mutation allowed.

### **Phase 5 — Scene Build**

WidgetTree generates:

* draw commands
* text runs
* vector shapes
* quad lists

Scene graph is immutable once built.

### **Phase 6 — GPU Render**

Renderer consumes scene graph.
No tree access allowed.

---

# 10. Renderer Overview

Rendering follows these rules:

* scene graph is immutable per-frame
* text quads follow pixel-stability rules (104)
* batching by brush/material
* GPU passes deterministic
* shader inputs never mutate widget state
* renderer never accesses AppState directly

The renderer must always operate on a **frozen snapshot**.

---

# 11. Text & Typography Pipeline (Foundational Summary)

Halcyon’s text engine integrates:

* HarfBuzz shaping (RFC-050)
* Paragraph layout engine (RFC-048)
* Font management (047–051)
* Pixel-stable metrics (103 & 104)
* Unified typography rules (092)
* Glyph atlas + subpixel model (066–067)
* MacOS/CoreText and system fonts (047, 103)

All text layout structures are **ephemeral**.
All formatting is **pure**.
No widget stores references to paragraph internals.

Quad construction follows:

* physical pixel rounding
* atlas offset baking
* subpixel binning when required
* strict coordinate normalization

---

# 12. Identity Model

Every widget instance has:

* a stable `WidgetId`
* internal retained state
* optional identity key for reusing state across rebuilds
* deterministic parent-child order

Identity must remain stable:

* across rebuilds
* across screen transitions
* across async updates

Widget IDs must never be reused within a single rebuild cycle.

---

# 13. Coordination with Constitution (RFC-HAL-002)

RFC-HAL-001 must always be interpreted in compliance with RFC-HAL-002:

* No cross-widget references
* No mutation during traversal
* Deferred mutation only
* Navigation must be event-driven
* Layout and paint must be pure
* Ephemeral types must not escape their phases
* WidgetTree is the sole owner

Any ambiguity must be resolved in favor of the Constitution.

---

# 14. Extensibility and Future Systems

Halcyon must remain compatible with:

* portals
* popups
* overlays
* composition layers
* docking systems
* multi-window output
* embedded surfaces
* 3D backdrops
* accessibility nodes

All extensions must obey constitutional invariants:

* ID-based identity
* clean phase separation
* deferred mutation
* ephemeral layout products
* snapshot-based rendering

No extension may weaken RFC-HAL-002.

---

# 15. Conclusion

RFC-HAL-001 defines the **complete, modern core architecture** of Halcyon:

* App as conductor
* Screens as pure factories
* WidgetTree as retained state owner
* Unidirectional state flow
* Event-driven navigation
* Pure functional layout
* Immutable scene graph
* GPU-first rendering model
* Text pipeline designed for absolute pixel stability
* Constitution guarding architectural safety

This RFC forms the stable foundation for the entire system.
