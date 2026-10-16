# **SPEC-HAL-024 — Coordinate Model (Authoritative)**

> **Paired amendment status — Proposed (2026-10-05):** The scoped
> SPEC-HAL-363/364 text in this document is part of the proposed paired adoption
> package, not an independent adoption or implementation claim. It becomes
> effective only with joint adoption of
> [SPEC-HAL-363](SPEC-HAL-363-Transient-Presentation-Coordination-and-Lifetime.md)
> and [SPEC-HAL-364](SPEC-HAL-364-Presentation-Occurrences-Coverage-and-Execution-Admission.md)
> and their required scoped amendments. The existing declared status and
> implementation evidence apply to the pre-existing contract. All unlisted
> clauses and ordinary-owner boundaries remain unchanged.

**Status:** Stable
**Implementation:** Complete
**Supersedes:** All coordinate-related content in SPEC-HAL-001…011
**Enforced by:** Claude Code, Halcyon Core
**Scope:** Layout → Paint → Scene → Renderer → Events → Hit-Test

> **App-local UI Scale — Draft for review (2026-10-16):** Layer E is an
> inactive proposal under JC's specification-only assignment. It does not change
> the Stable/Complete status of the existing coordinate contract, adopt the
> separate 363/364 proposals, or authorize runtime implementation. Constitution
> SPEC-HAL-002 outranks every clause of this document.

This SPEC defines the **only allowed coordinate model** for Halcyon.
It overrides and replaces all older definitions.

## Implementation Status

| Stage | Description | Status |
|-------|-------------|--------|
| Stage 2 | `absolute_xy` layout plumbing | Complete |
| Stage 3 | `absolute_paint_rect` stored per node | Complete |
| Stage 3B | Scroll-aware `absolute_paint_rect` for hit-testing | Complete |
| Stage 4 | Hit-test uses `absolute_paint_rect` | Complete |
| Stage 5 | Platform boundary normalizes pointer coords | Complete |
| Stage 6 | Event router uses `absolute_paint_rect` | Complete |
| Stage 7 | Renderer uses `absolute_paint_rect` as canonical geometry | Complete |

---

# ============================================================

# **LAYER A — THE HAMMER (NON-NEGOTIABLE LAWS)**

# ============================================================

These laws override *all* other documentation.
Claude Code must treat them as **absolute truth**.

Short. Brutal. Final.

---

## **1. Only three coordinate spaces exist. No others.**

1. **Relative Logical Space**
   Output of layout. Rect.x/y are **relative to parent**.

2. **Absolute Logical Space**
   Computed **only during traversal** (paint + hit-test).
   `abs = parent_abs + rect`.

3. **Physical Space**
   Exists **only inside the renderer**.
   Used for scissor rects, glyph rasterization, GPU operations.

Nothing else is allowed.
No “root UI”, no “window space”, no “widget local”, no hybrids.

---

## **2. Layout produces ONLY relative logical rects**

Widgets MUST store:

* `rect.x` and `rect.y` relative to parent
* `rect.width` and `rect.height` in logical units

Widgets must NOT store nor compute:

* absolute coordinates
* physical coordinates
* DPI-scaled values
* global positions

---

## **3. Absolute logical coordinates are computed ONLY by traversal**

Only two functions are allowed to compute absolute coordinates:

1. **paint_node()**
2. **hit_test_node()**

Both MUST compute:

```
abs_x = parent_abs_x + rect.x
abs_y = parent_abs_y + rect.y
```

Widgets must NEVER do this.
SceneNodes must NEVER do this.
Renderer must NEVER do this.

Traversal owns absolute space.

**363/364 scoped amendment:** Traversal remains sole producer of canonical absolute logical
coordinates, authoritative clip/scroll scope and hit-test geometry. The engine
may additionally publish a SPEC-HAL-364-certified presentation occurrence with
an explicit source-to-host mapping. The renderer MAY execute that already-resolved
mapping only under its admitted profile; it SHALL NOT infer parent geometry,
recompute layout or choose a logical transform.

---

## **4. Widgets NEVER:**

* compute absolute coordinates
* compute physical coordinates
* apply scroll offsets
* apply clip rects
* paint children
* produce scissor rects
* use scale_factor
* read window size directly
* read DPI or physical resolution
* do “+ padding” in global/screen space
* apply transformations

Widgets operate ONLY in relative logical coordinates.

---

## **5. Clipping is applied ONLY by traversal**

* Widgets must NOT clip.
* ScrollArea must NOT call begin_clip / end_clip.
* No widget may generate its own ClipNode.
* Only traversal may push ClipNodes.

Clips are axis-aligned rectangles in **absolute logical** space.

**363/364 scoped amendment:** Canonical clips retain their owner-generated geometry and ordering.
SPEC-HAL-364 presentation masks and certified transported historical internal
coverage are distinct engine-authored paint data, not widget-generated canonical
ClipNodes. No widget gains child-paint, absolute-coordinate, scroll or clipping
authority. Ordinary axis-aligned/scissor behavior is unchanged; affine or
soft-mask execution needs an explicit pipeline profile.

---

## **6. Scroll offsets are applied ONLY by traversal**

ScrollArea stores:

* `scroll_x`, `scroll_y`
* `viewport_size`
* `content_size`

Traversal applies:

```
content_abs_x = parent_abs_x + rect.x - scroll_x
content_abs_y = parent_abs_y + rect.y - scroll_y
```

Widgets do NOT offset their children.
Widgets do NOT compute clipped child rects.

**363/364 scoped amendment:** An occurrence records actual pre/applied-scroll provenance and
applies each owner mapping once. It cannot change the scroll owner's state or
invent a second scroll transform.

---

## **7. Logical → Physical conversion happens ONLY inside renderer**

Allowed conversion operations:

* logical → physical scissor
* logical → physical text bounds
* logical → physical glyph positions
* logical → NDC (width/height)

Widgets NEVER touch physical space.

**363/364 scoped amendment:** SPEC-HAL-364 source/host mappings remain logical presentation
values. Exactly-once DPR conversion still belongs to the existing renderer
owner; a profile must preserve each pipeline's admitted conversion path.

---

## **8. Clip bounds propagate to BOTH rects and text**

* Traversal creates ClipNodes with absolute logical bounds
* Renderer converts those bounds to physical
* Rects MUST respect scissor
* Text MUST respect TextBounds derived from clip

If rect clips but text doesn’t → it violates this SPEC.

---

## **9. Event coordinates transform in exactly this order**

1. **Physical (raw winit)**
2. **Logical**
   (`/ scale_factor`)
3. **Absolute logical**
4. **Local logical = absolute − widget_abs**

Widgets receive ONLY local logical coordinates.

---

## **10. Hit-testing must mirror paint traversal EXACTLY**

Absolute logical computation MUST be identical to paint.

Clip boundaries MUST be respected.

Scroll offsets MUST be respected.

Same formula, same ordering, same rules.

**363/364 scoped amendment:** Paint and hit testing SHALL share canonical traversal geometry,
authoritative clips and scroll computation. Additional admitted presentation
mapping affects paint only and SHALL NOT be inverted into input geometry.
“Exactly” in this section refers to canonical traversal, not projected pixels.

---

## **11. No ad-hoc math anywhere**

Forbidden:

* rect.x + some_global_offset
* mixing logical & physical
* mixing relative & absolute
* doing layout using physical
* computing clip rects in widgets
* pushing ClipNodes from widgets
* widget-specific coordinate hacks

---

## **12. Renderer cannot infer logical coordinates**

Renderer receives:

* absolute logical positions from scene graph
* logical clip rects
* conversion rules
* scale_factor

Renderer must not:

* recompute layout
* interpret child-parent relationships
* reorder clips
* invent logical → logical transforms; only upstream-certified SPEC-HAL-364 mapping execution is permitted within the paired scope
* compute absolute logical

Renderer = pure translation layer.

**363/364 scoped amendment:** Renderer-invented logical transforms are forbidden. Mechanical
execution of an upstream-certified SPEC-HAL-364 transform is permitted only
under its admitted profile; coordinate bases, clip classes, mapping order and
exactly-once DPR conversion SHALL be explicit. This is no canonical coordinate
system or permission to infer absolute positions.

---

# ============================================================

# **LAYER B — FORMAL STRUCTURED SPEC (PROFESSIONAL, COMPLETE)**

# ============================================================

This section expands Layer A into a full professional specification.
Layer A always overrides ambiguities.

---

# **1. Coordinate Spaces**

## **1.1 Relative Logical Space (layout space)**

* Origin: top-left of widget’s parent
* Units: logical pixels
* Output of `layout()`
* Stored in widget tree (`rect.x`, `rect.y`, `rect.w`, `rect.h`)

## **1.2 Absolute Logical Space**

* Origin: root widget’s top-left
* Units: logical pixels
* Computed during traversal (paint + hit-test)
* Defines the scene graph nodes fed to renderer

## **1.3 Physical Space (GPU space)**

* Units: physical pixels
* Only renderer uses it
* Renderer receives logical values and converts them using `scale_factor`

---

# **2. Transform Graph**

Allowed conversions:

```
physical → logical (platform layer only)
logical → physical (renderer only)
relative logical → absolute logical (paint + hit-test only)
absolute logical → local logical (event routing only)
```

All other conversions forbidden.

**363/364 scoped amendment:** The Layer A §12 exception is mechanical execution of a resolved
presentation mapping, not an additional canonical conversion or inferred layout.
“All other conversions” does not prohibit that expressly admitted execution.

---

# **3. Layout Model**

### **3.1 Layout produces relative logical rects**

Layout must:

* not compute absolute
* not apply DPI
* not apply scroll
* not apply clip
* not read physical sizes
* not access scale_factor

### **3.2 Constraints**

Constraints are always logical.

### **3.3 ScrollArea layout**

ScrollArea:

* determines viewport_size
* lays out content with width constrained to viewport width
* content_size stored
* no clip applied
* no scroll applied
* no child offset applied

---

# **4. Paint Traversal**

Traversal is the **canonical owner** of:

* absolute logical coords
* scroll offsets
* clip propagation
* z-order
* scene graph construction

### **4.1 Absolute coordinate computation**

```
abs_x = parent_abs_x + rect.x
abs_y = parent_abs_y + rect.y
```

Scroll offset applied when descending into content.

### **4.2 Clip propagation**

Traversal creates:

```
SceneNode::Clip { rect: abs_clip_rect, children: [...] }
```

**363/364 scoped amendment:** Layer A §§5/12 and SPEC-HAL-364 C1–C10 distinguish current
authoritative clips, certified historical InternalCoverage, live barriers and
additional presentation masks. Their scope, geometry and coverage multiplicity
cannot be collapsed into one root crop.

### **4.3 Scroll propagation**

When entering content node of ScrollArea:

```
content_abs_x -= scroll_x
content_abs_y -= scroll_y
```

### **4.4 Scene Graph**

Traversal builds a scene of:

* Rects
* Text
* Clips
* Layers

All in **absolute logical** coordinates.

---

# **5. Renderer Model**

Renderer receives a scene graph of **absolute logical** nodes.

### **5.1 Logical → Physical Conversion**

Renderer converts:

* scissor rects
* text bounds
* glyph positions
* NDC coordinates

Only renderer may use scale_factor.

### **5.2 Clip → Scissor**

`SceneNode::Clip` → push scissor rectangle

### **5.3 Text Bounds**

Every text node must receive **clip bounds** propagated from traversal.

Renderer resolves:

```
TextBounds {
  left   = logical_left * scale_factor
  top    = logical_top * scale_factor
  right  = logical_right * scale_factor
  bottom = logical_bottom * scale_factor
}
```

If this does not match clip, violation.

**363/364 scoped amendment:** The Layer A §12 exception permits only mechanical execution of
upstream-certified presentation values. It transfers no logical-geometry,
clip-policy, layout, timing or source-admission authority to the renderer.

---

# **6. Hit-Testing Model**

Must mirror paint traversal exactly:

* same absolute computation
* same scroll offset logic
* clip boundaries enforced
* depth-first recursion
* returns deepest hit

Conversions:

```
physical → logical (platform)
logical → absolute (unchanged)
local = absolute − widget_abs
```

**363/364 scoped amendment:** The canonical traversal equivalence in Layer A §10 remains;
presentation projection never changes these hit-test conversions or regions.

---

# **7. Event Routing Model**

### **7.1 Physical → Logical**

Platform converts:

```
logical = physical / scale_factor
```

### **7.2 Logical → Local**

Routers subtract widget absolute coordinates computed from hit-testing.

### **7.3 Widgets receive only local logical**

Widgets must never see absolute or physical coordinates.

---

# **8. DPI Model**

### **8.1 Core NEVER sees DPI**

Core is purely logical.

### **8.2 Renderer ONLY uses scale_factor**

Renderer converts logical → physical.

---

# **9. Clip & Scroll Invariants**

1. Clip applies to rects **and** text
2. Clip propagated as absolute logical
3. Scroll offset applied only once in traversal
4. Nested ScrollAreas allowed
5. Widgets never manipulate scroll of parent

**363/364 scoped amendment:** For occurrences, the Layer A §§5–7/12 scoped distinction applies.
Canonical clips and scroll mappings remain owner-generated; transported
historical coverage and presentation masks require SPEC-HAL-364 certification.

---

# **10. Forbidden Operations (Formal)**

Widgets may NOT:

* compute absolute coords
* compute physical coords
* compute clip rects
* offset children manually
* clip manually
* do any geometry in physical space
* use DPI or scale_factor
* read window size
* paint children
* apply transformations
* generate ClipNodes

Renderer may NOT:

* compute absolute logical
* interpret widget structure
* reorder Clips
* generate logical coords

LayoutContext may NOT:

* access renderer
* use scale_factor

**363/364 scoped amendment:** The logical-transform prohibition excludes only mechanical
execution expressly admitted by Layer A §12. All widget-specific coordinate,
layout, clip, scroll and DPR prohibitions remain.

---

# **11. Invariants**

The following MUST hold at all times:

1. All widget rects in tree = relative logical
2. Scene graph = absolute logical
3. GPU scissor = physical
4. TextBounds = physical from logical clip
5. Paint traversal = only producer of absolute & clip
6. Event routing uses the same absolute model as paint
7. No coordinate math exists outside these rules

**363/364 scoped amendment:** Canonical absolute positions remain traversal-produced.
The separate immutable presentation mapping described in Layer A §12 may be
executed downstream; it is not another source of canonical coordinates.

---

# ============================================================

# **LAYER C — COORDINATE SPACES (CANONICAL)**

# ============================================================

This section defines the canonical coordinate space names used throughout
the codebase and documentation. All code and comments must use these names.

---

## **Canonical Coordinate Spaces**

### **1. Local**

Widget-local coordinates; origin at the widget's own top-left.
Used inside widgets during layout and painting.

- Origin: top-left of the widget itself
- Units: logical pixels
- Usage: internal widget calculations, event handlers receiving local positions

### **2. Layout Logical**

Coordinates in logical units, relative to the parent widget, with DPI stripped out.
This is what the layout engine works in.

- Origin: top-left of parent widget
- Units: logical pixels
- Usage: layout output (`rect.x`, `rect.y` stored in widget tree)
- Equivalent to "Relative Logical Space" in Layer A/B

### **3. Absolute Logical**

Coordinates in logical units, relative to the root window.
This is what hit testing and scene graph use as the "global" space.

- Origin: top-left of root widget / window content area
- Units: logical pixels
- Usage: scene graph nodes, hit-testing, paint traversal output
- Computed only during traversal: `abs = parent_abs + rect`

### **4. Physical**

Pixel / device units, after applying DPI scale.
This is what the OS / windowing system and GPU surfaces operate in.

- Origin: top-left of window surface
- Units: physical pixels (device pixels)
- Usage: scissor rects, glyph rasterization, GPU operations, winit events
- Conversion: `physical = logical * scale_factor`

### **5. NDC (Normalized Device Coordinates)**

Normalized device coordinates in clip space ([-1, 1]²).
GPU-only, produced just before the vertex shader writes positions.

- Origin: center of viewport
- Range: x ∈ [-1, 1], y ∈ [-1, 1]
- Usage: vertex shader output, GPU clip space
- Conversion: done in vertex shader from physical coordinates

---

## **Current Code Terms → Canonical Names**

| Current Code Location / Term | Canonical Name |
|------------------------------|----------------|
| Widget rects in `widget_tree` (`rect.x`, `rect.y`) | **Layout Logical** |
| Window/event positions from winit | **Physical** |
| `RectF` used by renderer batching | **Absolute Logical** (target model) |
| Scene graph node positions | **Absolute Logical** |
| Hit-test input coordinates (after `/scale_factor`) | **Absolute Logical** |
| Event coordinates delivered to widget handlers | **Local** |
| GPU scissor rect values | **Physical** |
| Vertex shader position output | **NDC** |

---

## **Conversion Rules**

**Rule:** All layout and widget logic work in **Logical** space (Local, Layout Logical, or Absolute Logical depending on context).

**Rule:** All platform/window/event APIs talk **Physical**.

**Rule:** Conversion between Logical and Physical goes through a **single helper module** (`utils::coords`), not hand-rolled `* scale` math.

**Rule:** Only traversal (paint/hit-test) may convert Layout Logical → Absolute Logical.

**Rule:** Only the renderer may convert Absolute Logical → Physical → NDC.

---

## **Stage 5: Platform Boundary Normalization**

All inbound pointer positions from winit (`CursorMoved`, `MouseInput`, `MouseWheel`, `Touch`)
are in **Physical** coordinates.

**Conversion requirement:** These must be converted to **Absolute Logical** using
`utils::coords::physical_xy_to_logical_point()` **once** at the platform boundary
(in `platform/window.rs`), before being passed to any core systems.

**Consumers:** `WidgetTree::hit_test(x, y)` and widget pointer handlers must assume
all incoming coordinates are **Absolute Logical**. No ad-hoc `/scale_factor` math
is allowed outside of `utils::coords`.

---

# ============================================================

# **LAYER D — SCROLL GEOMETRY INVARIANTS**

# ============================================================

**Added**: 2025-12-23 (virtualization black gap fix)

This section formalizes geometry invariants for ScrollArea content coverage.

---

## **ScrollArea Content Coverage**

**INV-COORD-SCROLL-1 — Content Rect Coverage**

ScrollArea MUST assign its content child a rect height >= viewport_height.

```
child_rect_height = max(content_layout_result.size.height, viewport_height)
child_rect_width  = max(content_layout_result.size.width, viewport_width)
```

**Rationale:**
In virtualized mode, the realized content height may be smaller than the
viewport (e.g., only 25 items realized when viewport shows 30). The child
rect MUST still cover the viewport to prevent black gaps.

**Clarification:**
- This is **visual coverage**, not scroll extent
- `content_size` still represents full logical content (e.g., 100k items)
- `child_rect` is allowed to be larger than realized content

**INV-COORD-SCROLL-2 — Scroll Transform Application**

Scroll transform (`scene.begin_scroll(offset)`) is applied by traversal
AFTER layout completes. The transform subtracts scroll offset from
rendered positions:

```
rendered_y = layout_y - scroll_offset_y
```

Child widgets MUST be laid out at their **logical positions** (not scrolled).
Scroll transform is applied during paint traversal.

**INV-COORD-SCROLL-3 — Layout-Paint Ordering**

For virtualized content:
1. Pre-layout sync updates visible_range from current scroll_y
2. Layout positions children at logical positions
3. Paint applies scroll transform

Reordering is forbidden. See SPEC-HAL-131A Section L.4.

---

See: SPEC-HAL-131A Section L.3 (INV-SA-GEOM-1)

---

# LAYER E — App-local UI Scale proposal (not active)

**Author:** JC. **Status:** Draft for JC/Daedalus review, 2026-10-16.
**Assignment:** Halcyon Actual.
JC owns final authority; Daedalus owns design/specification decisions and
independent review. This section records proposed details, not their acceptance.

## Pre-Flight

- Objective: specify App-local UI Scale in the existing coordinate/DPI owner;
  stop at a reviewable documentation draft.
- Mandatory startup and authority entry chain completed: full AGENTS,
  PRE-FLIGHT, ENGINEERING, PROJECT-ENTRY, Constitution/002A previously read;
  all six SHA-256 values verified unchanged for this assignment. Conditional
  DESIGN-INTELLIGENCE read fully as advisory material.
- Governing authority and status: supreme Foundational 002, Permanent 002A,
  Stable 024 and the status-bound owners in E.1; JC's direct mandate permits
  this draft, not adoption or runtime behavior.
- Authority change, if any: none active; E.2–E.6 propose a scoped extension.
- Target layer and existing state verified: `master`,
  `9de8c867d7072f10fa52d811e30a022bfc3feaf7`, `0.215.0-beta`;
  empty index, no tracked worktree changes, unrelated untracked `.codex/`.
- Owned mechanisms and files: documentation in this file only.
- Named invariants: logical-only layout; traversal-owned placement/clips;
  exactly-once conversion; coherent per-target metrics; retained identity.
- Forbidden behavior: constitutional weakening, widget DPI math, a second
  scaling/rendering engine, implicit input/editor commits or competing SPECs.
- Existing mechanisms inspected and reuse decision: E.1 records the existing
  configuration, coordinate, target, text, image, input and retained owners.
- Relevant external or dependent boundaries: product sizing/persistence remain
  product-owned; no Trainer, asset or consumer adoption.
- Test ownership and placement: N/A for runtime tests; this unit changes no
  executable behavior. E.6 records compact future functional acceptance.
- Exact runnable verification commands and expected proof:
  from the repository root, `git diff --check -- docs/specs/SPEC-HAL-024-Coordinate-Model.md`
  must report no errors; review the complete owned diff and resolve its links
  and source references against the inspected baseline.
- Output or artifact completeness boundary: complete inactive proposal,
  evidence, compatibility limits and explicit review decisions in one file.
- SemVer and changelog impact: N/A; inactive documentation proposal changes no
  delivered capability or supported runtime surface.
- Git, history-rewrite, destructive, and external effects: one local signed
  documentation commit under standing authorization; no push, branch/worktree,
  history rewrite, deletion, installation or writer activation.
- Out of scope: implementation, native proof, pixel-test families, new widget
  interactions, density adoption and unrelated SPEC rewrites.

## Halcyon Pre-Flight

- Governing SPEC and read status: Constitution/002A and 024 fully read;
  relevant status-bound clauses in E.1 inspected.
- Widget policy or N/A: N/A; no widget behavior changes in this unit.
- Interaction added and policy authority: none; proposed App setting only.
- Applicable FORBID rules: 002 permanent prohibitions; 024 widget coordinate
  prohibitions; 266 no DPR in layout; 354 no stale fragment/fresh-world rebuild.
- Existing framework mechanism inspected: existing owners listed in E.1.
- Reinvention risk: extend those boundaries; no parallel scale engine or SPEC.
- Demo/example compliance: no demo, asset, UI or runtime edits/launches.

## E.1 Existing authority and source evidence

024 already owns coordinate conversion, DPI and input/paint equivalence. It is
the proposal's owner; 266 owns propagation, not application preference policy.
No constitutional amendment is proposed. Any conflict must be resolved under
002A before adoption; this draft cannot relax permanent law.

| Existing authority | Exact declared status and boundary |
|---|---|
| [002](SPEC-HAL-002-Constitution-and-Architectural-Invariants.md), [002A](SPEC-HAL-002A-Constitution-Amendment-Guidelines.md) | Foundational; Permanent Appendix. Sovereignty, IDs, phases and deferred mutation are supreme. |
| This 024; [026](SPEC-HAL-026-Dirty-Flag-Layout-Invalidation.md) | Stable / Implementation Complete; Final, extended by 354. Logical geometry and lawful reflow. |
| [018](SPEC-HAL-018-App-Framework.md) §§15–16 | Document-wide Draft; only the scoped startup fullscreen/first-frame additions are binding. Obtained physical extent and first-visible-frame ordering remain binding. |
| [266](SPEC-HAL-266-Device-Pixel-Ratio-Scene-Propagation.md), [266A](SPEC-HAL-266A-Per-Target-Custom-Render-Preparation.md) §§3–6 | Active, amended by Adopted / Binding 266A. Immutable target density/metrics; no DPR in layout. Their proposed 363/364 clauses remain inactive. |
| [048](SPEC-HAL-048-Text-Layout-Engine.md) scoped typography contract | Body status Implemented; scoped 2026-10-10 acceptance retains its own proof/review history. Shared logical shaping/measurement and complete text realization, not font-size multiplication in widgets. |
| [012](SPEC-HAL-012-Theming.md), [R-019](SPEC-R-019-Nine-Patch-and-Border-Image-Rendering.md), [263](SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md) | 012 Adopted / Binding, not whole-contract implemented; R-019 Adopted / Binding, Implemented; 263 Implemented, amended by binding 263A/263B. Appearance, logical NinePatch destinations and Image resource owners remain separate. |
| [128](SPEC-HAL-128-Pointer-Capture-and-Gesture-Arbitration.md) geometry-dependent cancellation; [362](SPEC-HAL-362-Relative-Locked-Pointer-Motion-and-Cursor-Restoration.md) §8.2 | Implemented; Adopted / Binding. Changed geometry/normalization can require terminal cancellation. |
| [151](SPEC-HAL-151-Multi-Window-Focus-and-Interaction-Domains.md), [176](SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md), [354](SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md) §§2–3 | IMPLEMENTED (engine-level); Design / Binding; Binding. Window-domain isolation, keyboard authority and exact retained dependencies. |

[004](SPEC-HAL-004-WGPU-Winit-Integration.md),
[008](SPEC-HAL-008-Layout-Engine.md) and
[104](SPEC-HAL-104-Pixel-Stable-Text-Metrics-and-Glyph-Quad-Normalization.md)
declare Draft; [091](SPEC-HAL-091-Adaptive-Density-Modes.md) and the general
[092](SPEC-HAL-092-Unified-Typography-Rules.md) declare PROPOSED. Their descriptive
text or implementation references do not adopt their remaining scope.

Source anchors below are bound to the baseline above, not permanent line IDs:

| Actual owner | Verified implementation boundary |
|---|---|
| `src/utils/coords.rs:20–105`; `src/platform/window.rs:367–460` | Existing multiply/divide helpers; OS pointer/pixel-wheel conversion uses window DPI. Helpers do not validate factors. Line-wheel units are distinct. |
| `src/core/app.rs:11010–11046,11203–11214,13219–13240` | AppConfig has no UI Scale; requested window dimensions are OS logical units. Startup normalizes obtained physical extent before Screen construction. |
| `src/renderer/render_target.rs:161–194,430–442`; `src/renderer/wgpu_renderer.rs:5477–5517,6265–6293` | Per-target physical extent and scale; existing density invalidation and geometry/path projection. |
| `src/renderer/text_realization.rs:147–225,258–282`; `src/renderer/wgpu_renderer.rs:6974–6999` | Target-specific shaping/rasterization and physical text origin, with primitive clip retained. |
| `src/core/paint.rs:989–1018,1141–1219`; `src/renderer/batcher.rs:1412–1450` | Normalized source splits, logical NinePatch borders, ordinary Image lowering and shared clip/scroll state. |
| `src/renderer/render_graph/executor.rs:57–79`; `src/renderer/pixel_coverage.rs:87–164` | Existing target-metrics coverage/scissor conversion and finite/extent rejection. |
| `src/core/app.rs:3137–3202,3671–3688,4216–4269,7310–7476` | Clean-layout reuse; retained scale dependency invalidates paint, not layout; Screen rebuild removes mounted nodes. |
| `src/core/widget_tree.rs:405–427,2387–2422,2790–2911`; `src/core/event_router.rs:4679–4716` | Geometry-basis observation, hit geometry/clips and existing SystemCancel owner. |
| `src/core/app.rs:13651–13698,15613–15666,15860–15888`; `src/core/input_fusion.rs:922–1047` | Resize/DPI settlement, child-target isolation and relative-normalization cancellation. |
| `src/platform/window.rs:467–627`; `src/core/event_router.rs:3051–3083,3213–3247` | Keyboard/text ingress and keyboard Capture lifecycle. Audited native event conversion has no explicit winit IME arm; full native composition preservation is not established. |

## E.2 Direction and proposed scale meaning

**JC-approved direction:** platform DPI and App-local user-selected UI Scale are
independent; UI Scale defaults to `1.0`. Product element sizing remains separate.
**Proposed details below require JC/Daedalus acceptance.**

For one App and one target, let `D` be the accepted platform density, `S` the
App's uniform dimensionless UI Scale, `E = D × S` the effective physical pixels
per canonical logical unit, and `P` the obtained physical client extent.
These are boundary quantities, not new coordinate spaces:

- logical target extent = `P / E`;
- physical output = canonical absolute logical geometry × `E`;
- incoming physical positions and pixel deltas = physical value / `E`;
- event-local position = normalized absolute logical position − canonical
  widget absolute position, under the existing router.

Each conversion occurs once at its existing boundary through the canonical
coordinate owners. Do not first divide input by `D` and then treat it as raw
physical input, or multiply scene geometry by `S` before a renderer already
using `E`. Semantic line-wheel steps and keyboard/text values are not lengths.
No rounded logical intermediate may become a second geometry authority.

Changing `S` does not request a different physical window size, alter OS DPI,
rewrite AppConfig's requested OS-logical window size, or change fullscreen mode.
At `S = 1.0` the existing behavior is preserved. Trainer action bars and
unit/party/raid frames keep product-owned logical sizes and optional local size
choices. Do not rewrite/multiply those stored element settings by `S`, apply
them globally, infer them from OS DPI, or adopt density modes. No Blizzard
internal implementation is inferred from screenshots.

## E.3 Configuration, change and persistence

App owns `S`; each App starts independently at `1.0` unless its assembly supplies
an explicitly selected value. Validate and settle the initial value before the
first Screen build/layout and the binding first-frame visibility gate. The
product owns loading/saving the preference, storage key/schema and explicit
save/apply policy. Halcyon performs no automatic global preference IO or OS
preference synchronization; persistence stores `S`, never `D` or `E`.

A runtime change is an explicit App command, settled by the existing lawful
Update/deferred mutation owner before affected input/layout/scene work. Never
apply it inside widget callbacks holding tree borrows, Layout, Paint or Compile.
Finish already admitted input under its captured normalization basis before
activation; discard pending coalesced motion through the existing cancellation
owner when retiring that basis. Do not rescale or replay an old logical event
under the new basis.
Refresh retained cursor/hover coordinates from physical provenance, rather than
reinterpreting an old logical point under the new factor. Equal `S` is a no-op.

Publish one coherent target snapshot for the successor frame. Recompute logical
allocation when `P / E` changes, then final geometry, hit regions, clips and
viewports before use. Refresh scale-dependent retained fragments, text/raster
preparation and target resources under 026/354/266A even if allocation is equal;
paint dirtiness alone cannot authorize stale layout or hit geometry. Preserve
widget/mount IDs; do not use Screen rebuild, navigation, a fresh tree or a repair
frame as a scale mechanism. A hidden startup cannot reveal mixed-scale content.

## E.4 Geometry, text, images and interaction compatibility

Layout/text style inputs remain logical and do not read `D`, `S` or `E`.
Measurement, wrapping, selection/caret geometry and paint consume the existing
shared logical text result. Rasterization and existing physical snapping use
the same target `E` as geometry, paths, Image, text bounds and scissor conversion.
No per-widget DPI workaround, new renderer, glyph-quad scaling shortcut or
duplicate rounding policy is admitted.

Image UVs/source texels, identity and binding lifetime remain unchanged.
NinePatch retains normalized source splits, logical destination borders and its
existing small-destination compression; lower its logical cells once through
the ordinary Image path. App scale does not modify texture metadata, invent
intrinsic sizing/padding, or multiply destination borders a second time.

Scale alone does not change focus, keyboard authority mode, editor value,
selection/caret indices, undo history, modal/Screen lifetime or navigation.
Preserve actual keyboard Capture without synthetic leave/re-enter, commit,
cancel or focus-loss events. Pointer capture remains governed by 128: ordinary
capture must not be retargeted; geometry-dependent sessions retire with the
existing SystemCancel before new-basis input or the first affected scene.
Relative-pointer normalization changes retain 362's forced cancellation and
pending-motion disposal. Blanket preservation of all Capture is forbidden.
Actual unrelated focus loss/unmount retains its existing teardown authority;
scale cannot synthesize that lifecycle.

For an actually supported IME composition path, scale must preserve preedit,
selection and composition ownership without commit/cancel/restart; only its
projected caret/candidate placement changes through the same conversion.
This is a proposed compatibility obligation, not a claim of current native IME
support. 176 excludes IME; E.1's ingress evidence does not prove it. Resolution
of that owner/proof gap is required before claiming IME parity or implementing
new IME behavior under this contract.

## E.5 Targets, resize and failure bounds

No process-global `S` or primary-window DPI may supply another App/target.
All supported targets of one App use that App's `S` with their own `D` and `P`;
independent Apps may choose different values. Native and offscreen targets use
their existing admitted target metrics; no OS query is fabricated for an
offscreen target. This does not activate 151's deferred per-window widget trees.
Windows/macOS/Unix/WASM must share the same contract; source parity alone is not
observed target acceptance.

Resize changes `P`; accepted DPI change changes `D`; neither changes persisted
`S`. Settle combined changes through existing coalesced resize/DPI and lifecycle
owners, with one immutable target snapshot for preparation/paint/Compile/execute.
266A custom resources consume that target's effective ratio and physical extent,
never a global scalar. Apply existing geometry/normalization cancellation rules
also when a different `D`/`S` pair yields equal `E` but invalidates a watched basis.

Require finite `S > 0`, finite positive representable `E`, finite representable
logical extents and existing physical/resource limits before activation. Reject
NaN, infinity, zero/negative scale, arithmetic overflow and unrepresentable or
unsupported target extents explicitly in release as well as debug builds. No
clamping, silent `1.0` substitution or partially activated target set. Invalid
startup configuration fails before reveal; a rejected runtime request keeps the
prior coherent state and reports rejection. A minimized/zero-area target follows
its existing suspended lifecycle; division/validation cannot invent a viewport.
Resource loss retains existing unavailable/failure semantics, without mixed-scale
submission or a new recovery engine.

## E.6 Review decisions and compact functional acceptance

JC/Daedalus must decide before implementation:

1. Accept or revise the proposed `E = D × S` boundary contract and the exact
   scoped wording changes to 024 A§9/B§§5,7,8/C normalization, 018's App entry,
   and 266/266A's target-density meaning. No unrelated Draft or 363/364 adoption.
2. Approve the public configuration/request/readback and rejection API, legal
   settlement checkpoint and whether a fixed minimum/maximum `S` is required
   beyond E.5's mathematical/resource bounds. No arbitrary numeric range is
   presented as existing authority.
3. Resolve supported native IME continuity evidence and target-specific proof
   boundaries. Missing IME support is not permission to build it in this unit.

Future implementation acceptance is functional and bounded:

- `S = 1` preserves current startup/window behavior; a non-default initial value
  is coherent in the first visible frame, with product dimensions unchanged.
- At a fractional `D` and non-default `S`, one representative retained view
  keeps geometry/text/Image/NinePatch, nested clip/scroll and pointer hit/local
  coordinates consistent; text remains measured/rasterized through its owner.
- Runtime change preserves focus/keyboard Capture/editor identity and data,
  uses required gesture cancellation, and has no stale first-successor geometry,
  hit sidecars or target resources; equal requests cause no extra invalidation.
- Resize/DPI changes preserve `S`; two Apps and distinct admitted targets prove
  isolation and coherent per-target conversion without claiming deferred trees.
- Invalid supplied scale/extent is rejected without mutation or hidden repair;
  any claimed native IME/target continuity has explicit observed proof.

Use nearest existing owner tests and a compact native functional observation
where required. No pixel-test families, unsupported-space enumeration or
unrelated refactors. This draft records no executed runtime acceptance.
Stop for Daedalus review; implementation needs a separate accepted instruction.

# **END OF SPEC-HAL-024**
