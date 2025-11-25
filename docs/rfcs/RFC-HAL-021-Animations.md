**RFC-HAL-021: Halcyon — Animations & Transitions Engine**
**Author:** Daedalus
**Date:** 2025-11-17
**Status:** Draft
**Scope:** Time-based animations, property tweening, interpolators, transitions, and integration with the scene graph.
**Purpose:** Add polish, clarity, and smoothness without introducing bloat or complexity.
**Non-Goal:** Turning Halcyon into a “motion graphics” engine. This is minimal, tasteful, and controlled.

---

# 1. Philosophy

Halcyon’s animation system must be:

* **Retained-mode friendly**
* **Scene-graph native**
* **Zero-magic**
* **Stateless at the widget API level**
* **Low-overhead**
* **Trading-safe (no lag, no blocking)**
* **Purely opt-in**

The animation engine is not for flashy UI nonsense.
It’s for subtle things:

* fade-in panel
* scale button on hover
* smooth expand/collapse
* scroll inertia
* transitions between screens
* chart overlay fades

This RFC defines a microscopic core that supports all of that.

---

# 2. Core Concepts

### 2.1. Animation is just “property over time”

A single animation is:

```rust
struct Animation<T> {
    from: T,
    to: T,
    duration: f32,   // seconds
    easing: Easing,
    start_time: f64, // monotonic timestamp
}
```

Supported `T` types:

* `f32`
* `f64`
* `Vec2`
* `Color`
* (extensions later)

### 2.2. Timeline

A runtime-owned component that:

* tracks all running animations
* updates them every frame based on time
* kills finished animations
* returns interpolated values

```rust
struct Timeline {
    animations: Vec<ActiveAnimation>,
}
```

### 2.3. TransitionHandle

Widget internal state holds references to running animations:

```rust
struct TransitionHandle {
    id: AnimationId,
}
```

So widgets can be told:

```
start transition
update via timeline
stop when done
```

---

# 3. Easing Functions

We support 5 essentials:

* Linear
* EaseIn
* EaseOut
* EaseInOut
* CubicBezier(p1, p2)

Implementation is tiny.
Cubic bezier handles 95% of design needs.

---

# 4. How Animations Integrate with Widget Tree

Widgets remain declarative.

Animation state lives in widget *internal state*:

Example: button hover:

```rust
struct ButtonState {
    hover_progress: f32,     // 0..1
    hover_anim: Option<TransitionHandle>,
}
```

On pointer enter:

```rust
self.hover_anim = Some(
    timeline.start(Animation {
        from: self.hover_progress,
        to: 1.0,
        duration: 0.12,
        easing: EaseOut,
    })
);
```

On pointer leave:

```rust
self.hover_anim = Some(
    timeline.start(Animation {
        from: self.hover_progress,
        to: 0.0,
        duration: 0.12,
        easing: EaseIn,
    })
);
```

During paint:

```rust
let alpha = self.hover_progress;
builder.rect(x, y, w, h, theme.primary.with_alpha(alpha), radius);
```

### Widget never computes time.

### Widget never spawns threads.

### Widget only has interpolated value.

---

# 5. Rendering Integration

Timeline ticks at the beginning of frame:

```
fn render_frame(dt):
    timeline.update(now)
    widget_tree.rebuild()
    widget_tree.layout()
    widget_tree.paint()
    renderer.draw()
```

Animations influence:

* opacity
* color
* scale
* position
* border / radius
* scroll offsets
* size transitions

Since Halcyon uses a retained scene graph, animation results are just normal properties in paint stage.

---

# 6. Transitions (Screen-to-Screen)

Screen transitions (push/pop):

* fade in
* slide in
* slide out
* fade out
* scale + fade

Implemented by wrapping screen widget in a `TransitionLayer` widget:

```
TransitionLayer {
    child,
    progress: f32
}
```

Screen push:

```
progress 0 → 1 over 0.25s
child moves in while fading
```

Screen pop:

```
progress 1 → 0 over 0.25s
child slides out
```

You get auto-animated navigation.

---

# 7. Scroll Inertia

ScrollArea can use animation engine to provide buttery smooth scroll:

On mouse wheel:

```
velocity += event.delta
start deceleration animation
```

Timeline computes interpolated scroll offset
→ smooth inertia.

---

# 8. Spec: Timeline API

```rust
pub struct AnimationId(u64);

pub struct Timeline {
    next_id: u64,
    active: Vec<ActiveAnimation>,
}

impl Timeline {
    pub fn start<T: Interpolatable>(
        &mut self,
        anim: Animation<T>,
    ) -> TransitionHandle;

    pub fn update(&mut self, now: f64);

    pub fn get_value<T>(&self, handle: &TransitionHandle) -> Option<T>;
}
```

Animations that expire are removed automatically.

---

# 9. Interpolatable Trait

```rust
pub trait Interpolatable: Clone {
    fn lerp(a: &Self, b: &Self, t: f32) -> Self;
}
```

We implement for:

* f32
* f64
* Vec2
* Color

Color interpolation uses linear space.

---

# 10. Trading-Specific Use Cases

### 10.1. Order-Flow / Charting

Halcyon’s animation system will power:

* fade-in selection rectangles
* highlight hovered candles
* smooth crosshair transitions
* smooth chart panning (if chosen)
* hover fade on wick/body outlines
* animated object insertion (trendlines, markers)

### 10.2 Ladder / DOM

* flashing price levels
* fade-out fill indicators
* animated highlight of sweep
* smooth movement of best bid/ask columns

### 10.3 Panels & Workspace

* smooth panel resize
* tab transitions
* docking / undocking effects
* tooltip fade-in

All optional but extremely helpful for readability.

---

# 11. Performance Requirements

**Must be trading-safe:**

* 240 FPS stable
* Zero allocations during animation
* Linear interpolation is trivial cost
* Timeline list is tiny (<100 animations)
* GPU cost: none (just new colors/sizes each frame)

The scene graph diff will pick up changed primitives.

---

# 12. Implementation Checklist (Claude Code)

### Core Engine

* [ ] Add `Timeline`, `ActiveAnimation`, `AnimationId`
* [ ] Add `Interpolatable` trait
* [ ] Implement easing functions
* [ ] Implement `start()`, `update()`, `get_value()`

### Integrate with Halcyon Runtime

* [ ] Add timeline to `AppRunner` or `HalcyonRuntime`
* [ ] Tick `timeline.update(now)` each frame
* [ ] Inject interpolated values into widget state during `paint`

### Widget Integration

* [ ] Add `ButtonState` with hover animation
* [ ] Add `TransitionLayer` widget for screen transitions
* [ ] Add scroll inertia in `ScrollArea`

### Example

* [ ] Add example with a growing/shrinking panel
* [ ] Add fade-in/fade-out text example
* [ ] Add hover-animated button

---

# 13. Result

Once RFC-HAL-020 is implemented:

* Halcyon becomes smooth without being flashy.
* No magic, no performance drift, no accidental complexity.
* Every animation is explicitly created and fully controlled.
* Trading-critical widgets benefit from clarity and subtle motion cues.
* Future complicated components (dock panels, chart overlays) slide in effortlessly.
