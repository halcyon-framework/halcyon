# **RFC-HAL-083 — Unified SceneGraph Diff Engine v2**

**RFC-HAL-083**
**Unified SceneGraph Diff Engine v2**
**Author:** Halcyon Architect
**Status:** Draft
**Version:** 1.0

**Depends On:**

* RFC-HAL-005 Scene Graph
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-028 RenderPass Architecture
* RFC-HAL-039 Scene Diff Compression
* RFC-HAL-041 Unified Timing & Animation Clock
* RFC-HAL-045 GPU Resource Lifetime
* RFC-HAL-074 Style Runtime
* RFC-HAL-075 Layout Stability Guarantees
* RFC-HAL-076 StyleCache v2
* RFC-HAL-077 Style Animations
* RFC-HAL-078 Layout Transitions
* RFC-HAL-079 Unified Event Flow v3
* RFC-HAL-080 Interaction Engine
* RFC-HAL-081 Style Reflow Model v2
* RFC-HAL-082 Paint Order Model v2

**Implements:**
A fully deterministic, incremental, stable **SceneGraph diff engine** that transforms widget output frames into minimal GPU-ready deltas, guaranteeing order stability, spatial stability, and animation continuity.

---

## **1. Motivation**

The existing SceneGraph diff (v1) is too naive:

* compares nodes structurally instead of semantically
* causes redundant rerenders
* induces flicker during transitions
* fails to preserve instance identity across frames
* runs O(n) per node instead of O(1) amortized
* doesn’t integrate with StyleCache v2
* doesn’t preserve paint-order contracts from RFC-082

Halcyon needs a deterministic, stable, compression-friendly SceneGraph diff that works at scale (thousands of nodes).

---

## **2. Goals**

### **2.1 Primary Goals**

* Stable scene identity across frames
* Deterministic minimal diffs
* Zero flicker on widget recreation
* O(1) amortized diff cost per node
* Full paint-order correctness
* Reflow-aware diffing (RFC-081)
* Style transition compatibility
* Animation frame continuity

### **2.2 Secondary Goals**

* GPU-friendly delta structure
* Easy instance-based caching
* Seamless batching and reordering
* Compression-friendly node encoding

---

## **3. Architecture Overview**

```
Widget Tree → Layout → Paint → Raw SceneGraph
                          ↓
                   SceneGraph v2
                          ↓
                 Diff Engine v2
                          ↓
              SceneDelta (GPU-ready)
                          ↓
                 Renderer (wgpu)
```

Diff Engine v2 operates on **semantic identity**, not structural shape.

---

## **4. SceneNode Identity Model**

Every SceneNode receives a **StableSceneId**:

```
struct StableSceneId(u64);
```

Generated from:

* widget ID
* local paint index
* paint-order slot
* element subtype (Rect, Text, Image, Clip…)

Stable across frames unless the widget tree structure truly changes.

---

## **5. Node Key**

Each node produces a canonical key:

```
SceneKey {
    id: StableSceneId,
    kind: SceneKind,
    order: PaintOrderSlot,     // from RFC-082
    bbox: RectF,               // absolute (RFC-024)
}
```

This key drives diffing.

---

## **6. Diff Algorithm**

### **Input:**

* Previous SceneGraph
* New SceneGraph

### **Output:**

```
SceneDelta {
    inserts: Vec<SceneNode>,
    updates: Vec<SceneUpdate>,
    removes: Vec<StableSceneId>,
}
```

### **Core Rules:**

#### **6.1 Match by StableSceneId**

Not index.
Not structural position.

#### **6.2 Only diff meaningful fields**

Position
Color
Opacity
Paint-mode
Texture UVs
Glyph quads
Clip rects

Ignore fields irrelevant to rendering (like debug tags).

#### **6.3 Stability Rules**

If:

* widget exists
* but layout changed
* but identity remains

→ emit **update**, not remove/insert.

#### **6.4 Removal Rules**

Node removed only if:

* widget unmounted
* or paint-order context changed
* or SceneKind changed

---

## **7. Scene Update Compression**

RFC-039 integrates here.

Compression applied to:

* floats (pos, size)
* clip rects
* color values
* UVs
* glyph quad groups
* style values

Using:

* delta-of-delta
* run-length groups
* uniform-value collapse
* shared-style tables (from RFC-076)

---

## **8. GPU-Ready Delta Model**

The delta is split into:

```
DeltaRect       → rect batch
DeltaText       → text batch
DeltaImage      → image batch
DeltaClip       → clip batch
DeltaComposite  → blend batch
```

Each is tightly packed with GPU-ready structs aligned to 16 bytes.

---

## **9. Handling Animations (RFC-041)**

Animations require special handling:

* If value is animated → diff stores **target**, not intermediate
* Renderer samples via unified animation clock
* No re-diff during animation frames
* Only structural changes trigger deltas

Result: extremely cheap animation frames.

---

## **10. Style Integration**

From RFC-074/076/077:

* StyleCache v2 provides semantic style keys
* Diff engine compares style keys instead of raw style fields
* Guarantees stable identity even if style colors animate

---

## **11. Layout Integration**

RFC-075/081 ensure:

* coordinates deterministic
* no layout jitter
* diff engine sees only true semantic changes
* stable transitions during wrapping, font fallback, or reflow

---

## **12. Implementation Plan**

### **Phase 1 — Identity & Keying**

* Implement StableSceneId
* Integrate into all SceneNodes
* PaintContext assigns identity slots

### **Phase 2 — Diff Core**

* Build lookup tables
* Implement match/update/remove logic
* Add compression hooks

### **Phase 3 — GPU Delta Encoding**

* Define DeltaX structs
* Add alignment + packing rules
* Implement instanced encoding

### **Phase 4 — Renderer Integration**

* Modify wgpu renderer to consume SceneDelta
* Add per-pass batching

### **Phase 5 — Optimizations**

* Deduplicate style tables
* Implement advanced compression
* Add GPU reuse paths

### **Phase 6 — Testing**

* Stress test with 10k nodes
* Rapid reflow
* Rapid style changes
* Rapid scene rebuild
* Directionality (RTL/LTR)
* Animated text & layout

---

## **13. Status**

* Draft ready
* Implements the required sequence for stable, flicker-free, minimal SceneGraph diffing in Halcyon v2
* Specification clean; no legacy drift
