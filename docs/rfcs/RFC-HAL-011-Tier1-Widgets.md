# **RFC-HAL-011 — Tier-1 Widgets**

**RFC-HAL-011**
**Tier-1 Widgets**
**Author:** Halcyon Architect
**Status:** Implemented
**Version:** 2.0

**Depends On:**

* RFC-HAL-000 Glossary & Naming
* RFC-HAL-001 Core Architecture
* RFC-HAL-005 Scene Graph
* RFC-HAL-006 Text & Font System
* RFC-HAL-007 State Model
* RFC-HAL-008 Layout Engine
* RFC-HAL-009 Event Routing & Hit-Testing
* RFC-HAL-015 Caching & Diffing
* RFC-HAL-018 App Framework
* RFC-HAL-020 Action System
* RFC-HAL-024 Coordinate Model
* RFC-HAL-026 Layout Invalidation
* RFC-HAL-033 Input Fusion Layer
* RFC-HAL-036 Input Coalescing
* RFC-HAL-038 Focus Model
* RFC-HAL-040 GPU Resource Lifetime
* RFC-HAL-041 Timing & Animation Clock
* RFC-HAL-045 Triple-Buffer Scene Streaming
* RFC-HAL-086 Scroll & Viewport System
* RFC-HAL-087 Widget Identity Model

---

## Implementation Status

**Fully implemented**

The entire Tier-1 surface exists in the codebase:

* FlexRow / FlexColumn
* Container
* Panel
* Label
* Button
* Divider
* ScrollArea
* FixedSpacer
* FlexSpacer
* FlowGrid (Tier-2 wrapper on Flex)

Legacy Row / Column / Spacer have been removed from the codebase.

---

**Implements:**

A minimal, complete UI widget set providing:

1. Linear layout in both directions
2. Box-model containers
3. Panels (background, border, titles)
4. Text labels
5. Buttons with interaction states
6. Dividers
7. Scrollable viewports (full RFC-086 integration)
8. Responsive grids (Flex-based, Tier-2)

This RFC defines the canonical Tier-1 API and deprecates the pre-Flex Row/Column/Spacer widgets.

---

## **1. Motivation**

A retained-mode UI engine requires a minimal “first layer” of widgets:

* layout primitives
* content primitives
* interaction primitives
* viewport primitives

Higher-level components (menus, trees, list views, inspectors, code editors) must all be buildable out of these.

The old Tier-1 RFC was written **before Flex existed**, making it obsolete.
The current engine uses **Flex as the sole layout model**.
This RFC updates the Tier-1 specification to match the real system.

---

## **2. Goals**

### **2.1 Primary Goals**

* Define **canonical Tier-1 widget API** aligned with the real engine
* Use **Flex** as the universal layout primitive
* Standardize Container, Panel, Label, Button, Divider, ScrollArea
* Remove ambiguity around Row / Column / Spacer
* Integrate widget identity (RFC-087)
* Integrate scroll system (RFC-086)

### **2.2 Secondary Goals**

* Ensure all Tier-1 widgets are **theme-driven**
* Ensure pure layout widgets do not perform event logic
* Ensure event handlers do not run timing or animations directly
* Ensure all widgets behave predictably in diffing + caching

---

## **3. Architecture Overview**

```
  Widget (impl)
        ↓
  Layout Pass (Flex / Box Model)
        ↓
  Scene Graph (rects, text nodes, overlay layers)
        ↓
  Renderer (triple buffer)
        ↓
  GPU (wgpu pipelines)
```

All Tier-1 widgets participate in:

* layout pass
* scene build
* event routing
* identity model
* diffing + caching
* scroll & viewport model if applicable

---

## **4. Tier-1 Widget Set**

The canonical set:

1. **FlexRow / FlexColumn** — linear layout (wrap/no-wrap, grow/shrink/basis)
2. **Container** — padding, background, border, radius
3. **Panel** — decorated container (margin, padding, border, title)
4. **Label** — static text
5. **Button** — pointer-driven interaction widget
6. **Divider** — horizontal/vertical rule
7. **ScrollArea** — viewport + scrollbars (RFC-086)
8. **FixedSpacer** — fixed-size spacing element
9. **FlexSpacer** — flexible spacing element (expands with FlexParams)

Tier-2:

* **FlowGrid** — responsive grid wrapper on Flex

Legacy Row / Column / Spacer have been **removed**. Use FlexRow/FlexColumn with FixedSpacer/FlexSpacer instead.

---

## **5. Layout Model**

### **5.1 FlexRow / FlexColumn**

Flex is the only layout engine in Tier-1.

```
axis: Horizontal / Vertical  
grow / shrink / basis per child  
spacing  
padding  
align_items  
justify_content  
wrap or no-wrap  
```

Supports:

* single-line layouts
* multi-line responsive layouts
* shrink-to-fit
* stretch alignment
* main-axis distribution modes:

    * Start / End / Center
    * SpaceBetween
    * SpaceAround
    * SpaceEvenly

### **5.2 FlexParams**

```
grow: share of free space
shrink: shrink weight
basis: preferred main-size
```

### **5.3 Spacer Widgets**

Two dedicated spacer widgets replace the legacy `Spacer`:

**FixedSpacer** — Fixed-size spacing:
```rust
// Vertical spacer (100px) in a FlexColumn
tree.add_child(column, Box::new(FixedSpacer::vertical(100.0)), None, 0);

// Horizontal spacer (50px) in a FlexRow
tree.add_child(row, Box::new(FixedSpacer::horizontal(50.0)), None, 0);
```

**FlexSpacer** — Flexible spacing (absorbs remaining space):
```rust
// Flexible spacer between two buttons
let spacer = tree.add_child(row, Box::new(FlexSpacer::new()), None, 0);
tree.set_flex(spacer, FlexParams::flexible(1.0));
```

Both widgets:
* Have no children
* Paint nothing
* Are not hit-testable
* Are simpler than the legacy `Spacer` widget

### **5.4 FlowGrid (Tier-2)**

A preset FlexRow with:

* wrap enabled
* children given `basis = min_item_width`
* children `grow = 1.0, shrink = 1.0`

Used for responsive tile/grid layouts.

---

## **6. Core Containers**

### **6.1 Container**

Provides:

* background
* padding
* border
* radius
* single child (or subtree node)
* hit-test transparency unless styled otherwise

Uses `shrink_constraints` for inner layout.

### **6.2 Panel**

Extends Container with:

* margins
* stronger border semantics
* optional header/title region
* boxed-panel visual patterns

---

## **7. Content Widgets**

### **7.1 Label**

Static text widget.

* measured via text engine
* shaped via HarfBuzz / native backends
* painted through unified glyph pipeline
* no event handling
* hit-test transparent

Supports:

* color
* font size
* font face (via text engine)
* optional max-width wrapping (via parent constraints / RFC-048)

---

## **8. Interactive Widgets**

### **8.1 Button**

Has:

* child subtree
* padding
* hover / pressed states
* pointer capture
* FnMut() callback (later replaced by action system)

State transitions:

```
Normal → Hovered → Pressed → (click)
```

Paint uses theme colors based on state.

Buttons do not:

* run timers
* run animations directly
* perform layout logic on events

All visual changes happen through state and the theme.

---

## **9. Decorative Widgets**

### **9.1 Divider**

Horizontal or vertical rule:

* fixed thickness
* max available size in the other axis
* single rect push

No events.

---

## **10. Scroll Widgets**

### **10.1 ScrollArea**

Tier-1 viewport with full RFC-086 integration.

Responsibilities:

* layout child with loose constraints
* compute content size
* maintain scroll offsets via ScrollContainer
* translate child content
* clip to viewport rect
* paint scrollbars (overlay scene nodes)
* pointer capture for scrollbar dragging
* scroll wheel / drag / touch / trackpad input

ScrollArea is the foundational scrolling primitive.

---

## **11. Event Model**

Tier-1 widgets follow:

* RFC-009 routing
* RFC-033 fusion
* RFC-036 coalescing
* RFC-038 focus rules
* RFC-087 widget identity

Widgets receive fused, routed events that already account for:

* pointer capture
* scroll deltas
* hover states
* focus direction
* coordinate transforms

### **11.1 Event Handler Restrictions**

Event handlers **must not**:

* create timers
* read wall-clock time
* perform animations directly
* trigger layout in loops

They may request:

* layout invalidation
* repaint invalidation
* focus changes
* pointer capture

Timing is handled by RFC-041.

---

## **12. Theming**

All Tier-1 widgets use theme-provided:

* background colors
* border colors
* text colors
* button visual states
* divider color

No hard-coded colors.

---

## **13. Implementation Plan**

### **Phase 1 — Flex Engine**

* implement Flex (row/column)
* implement wrap / no-wrap
* implement grow / shrink / basis
* implement alignment & justification

### **Phase 2 — Containers**

* Container
* Panel

### **Phase 3 — Content**

* Label

### **Phase 4 — Interaction**

* Button
* event-driven state machine

### **Phase 5 — Viewport**

* ScrollArea (RFC-086)

### **Phase 6 — Tier-2**

* FlowGrid

---

## **14. Implementation Notes**

### **14.1 Legacy Cleanup**

Row / Column / Spacer have been **deleted** from the codebase:

* Row → FlexRow (Flex::row())
* Column → FlexColumn (Flex::column())
* Spacer::fixed(N) → FixedSpacer::vertical(N) or FixedSpacer::horizontal(N)
* Spacer::flex() → FlexSpacer::new() with tree.set_flex(node, FlexParams::flexible(1.0))

All examples and tests have been migrated to use Flex-based layouts with proper spacer widgets.

### **14.2 Performance**

* Flex is O(n)
* Container/Panel negligible
* Button negligible
* ScrollArea cost dominated by overscroll/scrollbar logic
* Label cost dominated by shaping (cached)

### **14.3 Future Work**

Tier-2 and Tier-3 components:

* ListView
* TreeView
* Menu / Toolbar
* TextField (multi-RFC system)
* Splitters / Tabs
* Windows / Layers

These depend on the Tier-1 foundation.
