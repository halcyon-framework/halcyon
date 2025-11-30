# **RFC-HAL-084 — RenderGraph v2 (GPU Pass Orchestration Law)**

**RFC-HAL-084**
**RenderGraph v2 (GPU Pass Orchestration Law)**
**Author:** Halcyon Architect
**Status:** Design – Not Implemented
**Version:** 1.0

**Depends On:**

* RFC-HAL-004 WGPU/Winit Integration
* RFC-HAL-005 Scene Graph
* RFC-HAL-024 Unified Coordinate Model
* RFC-HAL-028 Renderer Architecture v1
* RFC-HAL-040 GPU Resource Lifetime & Pools
* RFC-HAL-041 Unified Timing & Animation Clock
* RFC-HAL-081 The Halcyon Compositor v1
* RFC-HAL-082 Multi-Window Architecture
* RFC-HAL-083 Unified SceneGraph Diff Engine v2

---

## Implementation Status

**Not implemented**

The formal RenderGraph described in this RFC is not implemented. Rendering is currently performed in a single render pass.

---

**Implements:**
A formal **RenderGraph v2** that drives all GPU work in Halcyon:

1. Pass graph (nodes + edges)
2. Attachment/resource model (textures, buffers)
3. Scheduling and execution (topological order)
4. Integration with SceneGraph, Compositor, and R-series GPU RFCs
5. Multi-window / multi-swapchain support
6. Deterministic ordering for shapes, images, text, and effects

This is the orchestration law for the GPU side of Halcyon.

---

## **1. Motivation**

Current renderer has:

* Implicit render pass order
* Ad-hoc pipeline creation and binding
* Weak separation between scene building and GPU work
* No explicit notion of “graph” or dependencies
* No standard way to insert new passes (blur, shadows, SDF, etc.)

With compositor (081), diff engine (083), and R-series GPU RFCs, Halcyon now needs a **canonical RenderGraph**:

* deterministic
* explicit
* composable
* multi-window capable

---

## **2. Goals**

### **2.1 Primary**

* A single **RenderGraph** abstraction used by all targets
* Clear pass ordering with explicit dependencies
* Formal resource model for textures, attachments, and transient buffers
* Integration with Compositor v1: swapchains as sinks, scene layers as sources
* Support for multiple windows and surfaces

### **2.2 Secondary**

* Easy injection of extra passes (blur, SDF prepass, drop shadow, etc.)
* Debug visualization of the graph
* Deterministic pipeline state creation and reuse

---

## **3. Architecture Overview**

High-level flow:

```
SceneGraph + Diff (083)          Timing (041)
              ↓                        ↓
      Compositor v1 (081) aggregates layers
              ↓
        RenderGraph v2 builds pass graph
              ↓
        GPU execution (WGPU backend)
              ↓
       Swapchain presentation (per window)
```

The **RenderGraph** is the contract between “logical scene world” and “raw GPU work.”

---

## **4. RenderGraph Model**

### **4.1 Core Types**

```rust
pub struct RenderGraph {
    pub passes: Vec<RenderPassNodeId>,
    pub resources: RenderResources,
}

pub struct RenderResources {
    pub textures: Arena<TextureHandle>,
    pub buffers: Arena<BufferHandle>,
    pub attachments: Arena<AttachmentHandle>,
}

pub struct RenderPassNode {
    pub id: RenderPassNodeId,
    pub name: &'static str,
    pub inputs: SmallVec<[ResourceRef; 4]>,
    pub outputs: SmallVec<[ResourceRef; 4]>,
    pub dependencies: SmallVec<[RenderPassNodeId; 4]>,
    pub kind: RenderPassKind,
}
```

### **4.2 Pass Kinds**

```rust
pub enum RenderPassKind {
    /// Classic WGPU render pass
    Graphics(RenderPassGraphics),
    /// Compute pass (for effects, SDF, etc.)
    Compute(RenderPassCompute),
    /// Transfer / copy
    Transfer(RenderPassTransfer),
}
```

---

## **5. Resource Model**

### **5.1 Logical vs Physical**

* Logical resources: declared by RenderGraph (size, format, usage)
* Physical resources: backed by WGPU textures/buffers via resource pools (040)

### **5.2 Attachments**

```rust
pub struct AttachmentDesc {
    pub size: AttachmentSize, // Absolute pixels or relative to swapchain
    pub format: TextureFormat,
    pub samples: u32,
    pub clear_color: Option<Color>,
    pub load_op: LoadOp,
    pub store_op: StoreOp,
}
```

Used for:

* main color
* UI overlay
* intermediate effects

### **5.3 AttachmentSize**

```rust
pub enum AttachmentSize {
    Absolute { width: u32, height: u32 },
    SwapchainRelative { factor_x: f32, factor_y: f32 },
}
```

---

## **6. Pass Graph Structure**

### **6.1 Standard Passes (Single Window)**

Baseline graph for one window:

1. `clear_background`
2. `scene_opaque` (shapes, images, text, no blending tricks)
3. `scene_translucent` (alpha-blended layers)
4. `ui_overlay` (HUD/overlays if separated)
5. `postprocess` (optional; SDF, blur, color grading)
6. `composite_to_swapchain`

### **6.2 Dependencies**

Example:

```text
clear_background → scene_opaque → scene_translucent → ui_overlay → postprocess → composite_to_swapchain
```

Each pass declares:

* which attachments it reads
* which attachments it writes
* explicit `dependencies` array

No hidden ordering.

---

## **7. Scheduling and Execution**

### **7.1 Build Phase**

At frame begin:

1. Compositor v1 produces a **FramePlan** (layers, surfaces, targets)
2. RenderGraphBuilder constructs RenderGraph from FramePlan
3. Resources and passes are registered; dependencies recorded

### **7.2 Compile Phase**

* Topological sort of passes
* Resolve resource lifetimes and aliasing (reusing textures where safe)
* Acquire WGPU textures/buffers from pools (040)

### **7.3 Execute Phase**

For each sorted pass:

1. Begin WGPU encoder commands
2. Set up appropriate render/compute/transfer pass
3. Call into **pass executor** closure:

```rust
type PassExecutor = fn(&mut PassContext);

pub struct RenderPassGraphics {
    pub attachment: AttachmentHandle,
    pub depth: Option<AttachmentHandle>,
    pub executor: PassExecutor,
}
```

4. Submit command buffers
5. At end of frame, present swapchain textures

---

## **8. Integration With SceneGraph and Compositor**

### **8.1 SceneGraph Phases**

Diff engine (083) produces:

* draw lists / layers
* per-layer geometry and text runs
* per-layer clip stacks

### **8.2 Compositor v1**

Compositor groups layers into:

* Render surfaces
* Offscreen targets
* Final window compositions

Each **surface** becomes a subtree in the RenderGraph:

* Offscreen target (attachment)
* Passes that draw into it
* Final composition node that blends into main window

### **8.3 R-Series Integration**

R-series defines GPU clip, path, and SDF behavior.
RenderGraph v2 simply defines **where** those shaders and passes run:

* clip mask generation pass
* path raster pass
* text SDF prepass or direct draw
* postprocess effects

---

## **9. Multi-Window Support**

Each window has:

* its own swapchain attachment
* its own root subgraph

RenderGraph v2 treats each swapchain as a **sink** node.

Implementation: either

* one aggregated RenderGraph with multiple sinks, or
* one graph per window, executed sequentially

The spec only mandates:

* deterministic order per window
* correct resource aliasing per window

---

## **10. Debugging and Tools**

RenderGraph v2 must support:

* textual dump of passes and resources
* debug UI to inspect pass order and attachments
* per-pass GPU timing (optional)

This is critical for debugging complex path / SDF pipelines later.

---

## **11. Testing Matrix**

**Graph Tests**

* cycle detection (should panic or hard-fail)
* deterministic topological ordering
* resource lifetime correctness (no use-before-allocate)

**Rendering Tests**

* simple scene renders identically with and without postprocess passes
* multi-window: both windows present correct content
* resizing: attachments resize correctly and graph rebuilds without leaks

---

## **12. Implementation Plan**

### **Phase 1 — Core Graph Types**

* RenderGraph, RenderPassNode, RenderResources
* Node registration and dependency recording

### **Phase 2 — Scheduler & Executor**

* topological sort
* WGPU integration for graphics/compute/transfer passes

### **Phase 3 — Compositor Integration**

* FramePlan → RenderGraphBuilder
* surfaces → attachments

### **Phase 4 — Migration of Existing Renderer**

* move current implicit passes into RenderGraph
* no feature change, only orchestration

### **Phase 5 — Multi-Window Support**

* add swapchain-per-window sinks
* test with two windows

### **Phase 6 — Debug Tools**

* textual dump
* optional debug overlay

---

## **13. Implementation Notes**

* RenderGraph v2 is **mandatory** for all future GPU features
* All R-series GPU RFCs must target this abstraction
* No one-off passes are allowed to bypass the graph
