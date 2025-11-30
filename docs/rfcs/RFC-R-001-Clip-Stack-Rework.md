# **RFC-R-001: Clip Stack Rework**

**Author:** Daedalus
**Date:** 2025-11-24
**Status:** Design – Not Implemented
**Scope:** Overhaul the clip stack in the renderer
**Purpose:** Fix incorrect clip propagation, prepare for per-pass modular pipelines, and enable high-performance nested clipping for scrolling, panels, overlays, charts, and complex composite widgets.

---

## Implementation Status

**Not implemented**

The advanced GPU-side clip stack described in this RFC is not implemented. Basic CPU-side scissor clipping exists in the batcher.

---

## 1. Problem Statement

Halcyon’s current clip model is minimal and fragile:

* Clipping is applied directly during scene emission.
* Nested clips do not propagate safely.
* Some widgets (ScrollArea, Container) rely on “local hacks” to simulate clipping.
* There is no GPU-side clip stack; each draw call injects clip state inline.
* Scene batching conflicts with the current clipping approach.

This prevents:

* Proper independent scroll regions
* Nested clipping (scroll inside panel inside tab inside dock)
* GPU batching (clip invalidates batch groups)
* Modular shader pipelines
* Complex charting overlays with masked layers

We need a real clip stack.

---

## 2. Goals

1. **Introduce a global clip stack**
   Pushed/popped during scene graph traversal.

2. **Store clips in scene nodes**, not widget code
   Widgets only request clip; they don’t apply it.

3. **Renderer maintains its own GPU clip state**
   No more inline mutation per draw call.

4. **Clip rects operate strictly in absolute logical coordinates**
   No “relative to widget” ambiguity.

5. **Support nested clipping with no ambiguity**
   Correct push/pop behavior at any depth.

6. **Clips integrate cleanly with batching**
   Batching is segmented by clip hash.

7. **Clips propagate into shader pipelines**
   Required for future pipelines: rounded rects, blur, shadows.

---

## 3. Non-Goals

* No CSS-style overflow models
* No complex mask layers (future: pipeline pass)
* No stencil buffer for now — WGPU has performance pitfalls

---

## 4. Design

### 4.1 ClipNode Scene Node

Add a new node type:

```
ClipNode {
    rect: RectF,
    radius: f32   // optional for future rounded clipping
}
```

Two kinds:

* `PushClip(rect, radius)`
* `PopClip`

### 4.2 Widget → Scene Emission

Widgets request clipping through:

```rust
ctx.scene.push_clip(rect, radius);
...
ctx.scene.pop_clip();
```

They **do not** draw clipped content by themselves.

### 4.3 Scene Graph Traversal

Traversal produces a flattened list:

```
[PushClip, Draw, Draw, PopClip, ...]
```

Batcher sees:

* `PushClip` = start new batch region
* `PopClip` = restore previous region

### 4.4 Renderer-side Clip Stack

Renderer maintains:

```
gpu_clip_stack: Vec<ClipState>
```

Each draw call uses the **current top**.

### 4.5 Shader Integration

Pipeline receives:

```
uniform ClipState {
    float x, y, w, h;
    float radius;
};
```

Applied inside vertex/fragment shader:

* reject fragment outside clip bounds
* support soft clipping for future pipelines

---

## 5. Implementation Plan

### Step 1 — Add ClipNode types

File: `src/core/scene.rs`

### Step 2 — Add push_clip/pop_clip to SceneBuilder

File: `src/core/scene.rs`

### Step 3 — Update widgets to use clipping

Minimal changes:

* ScrollArea
* Container
* Panel
* Legend (uses inner padding clipping)

### Step 4 — Flattened scene traversal now emits clip nodes

File: `src/core/app.rs`

### Step 5 — Renderer clip stack

File: `src/platform/wgpu_renderer.rs`

### Step 6 — Shaders accept clip uniforms

File: `src/platform/shaders/*.wgsl`

### Step 7 — Batching segmentation

File: `src/core/scene.rs` or `src/platform/wgpu_renderer.rs`
Batch key includes `clip_hash`.

---

## 6. Precautions

* Clip push/pop **must be balanced**.
  Add debug assertions in debug builds.

* Clip rects must always be **absolute logical**, never relative.

* All draw operations must assume clip uniform changes break batching.

* Rounded-rect clipping requires per-pixel test; must be opt-in.

---

## 7. Notes for Claude Code

**Do not write shaders yet.**
This RFC only defines the CPU & scene-level architecture.

Claude must:

* Implement CPU-side scene changes
* Implement clip stack in renderer
* Integrate clip segmentation into batching
* Leave shader logic as stubs or no-op pass-through
