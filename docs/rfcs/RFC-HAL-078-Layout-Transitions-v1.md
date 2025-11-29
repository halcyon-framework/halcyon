# **RFC-HAL-078 — Layout Transitions v1 (Smooth Cross-Layout Interpolation)**

**RFC-HAL-078**
**Layout Transitions v1 — Smooth Geometry Animation Layer**
**Author:** Halcyon Architect
**Status:** Draft
**Version:** 1.0

**Depends On:**

* RFC-HAL-046 Widget Model v2
* RFC-HAL-033 Input Fusion Layer
* RFC-HAL-032 Hit-Test Acceleration
* RFC-HAL-074 Style Runtime Engine
* RFC-HAL-075 SIMD Merge Engine
* RFC-HAL-076 StyleCache v2
* RFC-HAL-077 Style Animations v1
* RFC-HAL-115 Unified Timing & Animation Clock

**Implements:**
A **geometry interpolation framework** that animates layout results across frames without breaking determinism or forcing full-tree relayout.

---

# **1. Motivation**

Halcyon layout is deterministic and fast — but abrupt.

Modern UI frameworks implement:

* smooth resize transitions
* panel expand/collapse
* accordion animations
* list insert/remove animations
* modal fade+slide
* reflow with continuity

However, naïve interpolation breaks:

* hit-test logic
* spatial grid acceleration
* focus routing
* pointer events

078 introduces layout-level transitions that:

* maintain strict determinism
* avoid secondary layout passes
* don’t interfere with widget logic
* keep hit-testing stable
* allow multi-frame geometry movement

---

# **2. Core Concept: LayoutTransitionLayer**

Widgets produce layout rectangles:

```
RectF { x, y, width, height }
```

078 adds a **transition layer** that maps:

```
FinalLayoutRect = lerp(prev_layout_rect, target_layout_rect, t)
```

Each widget receives a new state field:

```
struct LayoutTransition {
    from: RectF,        // previous frame rect
    to: RectF,          // current layout engine result
    started_at: TimePoint,
    duration: f32,
    easing: EasingCurve,
    mode: TransitionMode,
}
```

And every frame, before paint:

```
effective_rect = interpolate_rect(transition)
```

Hit-testing still uses `to` (target layout) — never the interpolated rect.

---

# **3. Transition Modes**

```
enum TransitionMode {
    Entrance,   // appearing widgets
    Exit,       // disappearing widgets
    Move,       // reorder / drag
    Resize,     // smooth width/height change
}
```

This enables:

* adding items to list with slide-down
* removing items with slide-up or fade-out
* smooth movement when reordering
* smooth resizing of panels

---

# **4. Application Rules**

### **4.1 Transitions attach when:**

* widget appears
* widget disappears
* widget changes position
* widget changes size

### **4.2 Conditions to *not* animate**

* during drag/gesture
* during hit-test critical operations
* when widget is explicitly marked “no-animate-layout”
* if parent is animating scroll offset
* if layout result is unstable (oscillating)

---

# **5. Geometry Interpolation (Lerp Rules)**

```
fn lerp_rect(a: RectF, b: RectF, t: f32) -> RectF
```

Interpolates:

* x
* y
* width
* height

Using independent easing per dimension:

* Move animations → ease(x), ease(y)
* Resize animations → ease(width), ease(height)

No rounding.
Performed in **absolute logical space**.

---

# **6. Hit-Testing & Widget Tree Behavior**

### **6.1 Hit Testing never uses interpolated values**

Hit testing always references **target rect** (`to`).

This avoids:

* drift
* visual/hit mismatch
* broken spatial grid
* inconsistent pointer tracking

### **6.2 WidgetTree stores two rects**

```
stored_rect: final absolute logical rect for hit-test
transition_rect: optional animated rect
```

Only `transition_rect` goes to SceneBuilder.

---

# **7. Scene Integration**

Renderer receives:

```
SceneNode::Rect { rect: transition_rect }
SceneNode::Text { position: transition_rect.xy }
SceneNode::Clip { rect: transition_rect }
```

No other changes required.

Animations are purely pre-paint.

---

# **8. Avoiding Layout Looping (“stable reflow invariant”)**

Animating layout often causes layout-feedback loops.
078 prevents this via:

### **8.1 Layout always uses static target rects**

No interpolation fed back into layout.
Only base target rect ever used.

### **8.2 Transition computed after layout has fully stabilized**

Flow:

```
layout pass → target rects  
compare with previous rects  
create transitions  
paint with interpolated rects
```

Never the other way around.

---

# **9. Declarative Syntax Integration (RFC-072)**

```
ListItem {
    on:enter {
        layout-transition: 150ms ease-out move;
    }

    on:exit {
        layout-transition: 120ms ease-in slide-up;
    }

    on:reorder {
        layout-transition: 180ms ease-out move;
    }
}
```

Compiler expands into LayoutTransition structs.

---

# **10. Multi-Child Layout Support**

Useful for:

* Flex reflows
* Grid transitions
* Stack inserts/removals
* Animated List
* Accordions
* Multi-pane editors

078 defines a stable matching algorithm:

### **10.1 Matching children by WidgetId**

Children are matched descending:

1. Reuse widget.id
2. If disappeared → animate exit
3. If appeared → animate entrance
4. If moved → animate move
5. If resized → animate size

### **10.2 Reorder-friendly**

078 ensures widgets get coherent movement, not chaotic reflow jitter.

---

# **11. Scroll Integration**

Scrolling is non-layout animation and must not conflict.

Rules:

* scrolling modifies **viewport offset**
* layout transitions modify **child geometry inside viewport**
* transitions always happen in logical space before scroll offset applied

---

# **12. Testing Matrix**

### Unit Tests

* rect interpolation
* easing
* move vs resize
* entrance vs exit
* zero-duration
* nested transitions
* stable matching

### Integration Tests

* animated list
* grid transitions
* flex wrap changes
* drag + reorder
* theme change with simultaneous layout change

### Stress Tests

* 10k animated widgets
* rapid mass insert/remove
* reorder storms

---

# **13. Implementation Plan**

### **Phase 1 – Core layer**

* LayoutTransition struct
* interpolation routines
* easing support reuse from 077

### **Phase 2 – WidgetTree integration**

* prev_rect → new_rect → diff
* attach transitions

### **Phase 3 – SceneBuilder integration**

* use interpolated rect for paint
* use target rect for hit-test

### **Phase 4 – Declarative syntax**

* `layout-transition:` rules
* compiler mapping

### **Phase 5 – Performance tuning**

* SIMD lerp
* batch interpolation for 100k nodes
* memory layout flattening

### **Phase 6 – Visual tests**

* list
* flex
* grid
* accordion
* panel expansion
