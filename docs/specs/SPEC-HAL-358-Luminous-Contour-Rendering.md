# SPEC-HAL-358: Luminous Contour Rendering

## Pre-Flight

- Governing SPEC and read status: SPEC-HAL-002, SPEC-HAL-002A,
  SPEC-HAL-024, SPEC-HAL-083, SPEC-HAL-085A, SPEC-HAL-266, SPEC-R-003, and
  SPEC-R-004 read before writing this authority: YES
- Widget policy: N/A — renderer-owned paint data and scene lowering only
- Interaction added and policy authority: NO
- Applicable FORBID rules: FORBID-358-TEMPORAL-SEMANTICS,
  FORBID-358-INFERRED-TOPOLOGY, FORBID-358-BLOOM,
  FORBID-358-ORDINARY-STROKE-DRIFT, FORBID-358-UNBOUNDED-HALO,
  FORBID-358-FRONT-MARKER, FORBID-358-HIDDEN-PACKING, and
  FORBID-358-SCOPE-SMUGGLING
- Existing framework mechanism inspected: `PaintSink`, immutable `SceneNode`
  paint data, SPEC-R-003 constrained polyline segments, the active
  `ShapePipeline`, renderer-owned target globals/DPR, premultiplied OVER,
  deterministic batch keys, and capacity-reusing GPU shape buffers
- Reinvention risk: extends the existing analytic shape pass; does not add a
  second renderer, path framework, post-process graph, texture effect, timing
  system, or consumer-domain model
- Demo/example compliance: dedicated display-only native example; no Escape
  handling or product interaction

**Author:** JC
**Status:** Adopted / Binding
**Date:** 2026-09-01
**Layer:** 2D paint description / SceneGraph render data / analytic shape pass
**Owner:** Halcyon renderer
**Depends on:** SPEC-HAL-002, SPEC-HAL-002A, SPEC-HAL-024, SPEC-HAL-083,
SPEC-HAL-085A, SPEC-HAL-266, SPEC-R-003, SPEC-R-004
**Extends:** the SPEC-R-003 constrained line/polyline family and the
SPEC-HAL-085A shape-pipeline parameter contract
**Implementation status:** Not implemented by adoption; conformance requires
live source and executed §10 proof

This SPEC authorizes one bounded rendering capability. It does not establish
implemented truth until the source and proof named below exist.

---

## 1. Problem and Authority Decision

Halcyon can render ordinary 2D lines and polylines, but it has no general
render-description for a thin luminous contour. Existing glow mechanisms are
widget- or shape-specific, while SPEC-R-004 explicitly defers arbitrary path
blur/shadow effects. A consumer would otherwise have to approximate a halo by
emitting several independently widened strokes, duplicating geometry and
turning one visual material into ordering-sensitive consumer policy.

The authority decision is:

```text
consumer-owned already-visible contour geometry
    + zero or more consumer-supplied visual front locations
    -> checked Halcyon LuminousContour paint description
    -> immutable LuminousContour SceneNode
    -> existing deterministic shape batch
    -> one analytic ShapePipeline pass
    -> premultiplied OVER target composition
```

Halcyon owns only validation, screen-space appearance, mechanical front-range
lowering, shader packing, and rendering. The consumer owns what the contour
means, which portions exist, where visual fronts are located, and when any of
that data changes.

**INV-358-AUTHORITY:** A `LuminousContour` is presentation data. It contains no
clock, progress, reveal direction, animation state, topology operation, domain
identity, semantic value, callback, or successor-state rule.

---

## 2. Admitted Public Model

### 2.1 Appearance

The paint layer owns one checked value:

```rust
pub struct LuminousContourAppearance {
    halo_radius: f32,
    halo_intensity: f32,
    halo_falloff: f32,
}
```

`try_new(halo_radius, halo_intensity, halo_falloff)` admits only:

- finite `halo_radius` in `0.0..=24.0` logical pixels;
- finite `halo_intensity` in `0.0..=1.0`; and
- finite `halo_falloff` in `1.0..=8.0`.

The contour's existing `Color` supplies the linear core/halo hue and alpha.
The contour's `core_width` supplies the crisp core width. No second halo color,
blend mode, texture, or unconstrained material record is admitted.

### 2.2 Front emphasis

One visual front is:

```rust
pub struct LuminousContourFront {
    distance: f32,
    half_extent: f32,
    intensity: f32,
}
```

- `distance` is finite non-negative logical arc length from the first contour
  point along the ordered supplied segments;
- `half_extent` is finite and in `2.0..=32.0` logical pixels; and
- `intensity` is finite and in `0.0..=1.0`.

`LuminousContourFronts` is a value-owned inline set containing zero through
eight fronts in stable caller order. It performs no heap allocation. More than
eight fronts is rejected; it is not silently truncated.

The complete contour validates every front against its geometry:

- `distance <= total_arc_length`;
- `half_extent >= core_width`; and
- the resolved range stays finite.

A front range has target length `2 * half_extent`. Near either contour endpoint
the range shifts inward before clamping so that it retains that length whenever
the complete contour is long enough. This makes an endpoint front a short
contour-aligned energy range rather than a circular endpoint marker.

### 2.3 Contour emission

The public paint boundary is one checked operation:

```rust
fn push_luminous_contour(
    &mut self,
    points: Arc<[Point]>,
    core_width: f32,
    color: Color,
    appearance: LuminousContourAppearance,
    fronts: LuminousContourFronts,
    z_index: ZIndex,
    key: Option<SceneNodeKey>,
) -> Result<(), LuminousContourError>;
```

The operation admits:

- `2..=16_385` ordered finite points;
- `core_width` finite and in `0.25..=4.0` logical pixels;
- finite linear RGBA channels, each in `0.0..=1.0`;
- every adjacent segment with positive finite length; and
- a positive finite total arc length.

The caller closes a contour by repeating its first point at the end. A line is
two points. A square or sampled circle is an ordinary closed polyline. This
SPEC does not add Bezier curves, an arbitrary path framework, or inferred
closure.

The node takes shared immutable point storage. Construction and SceneGraph to
batch lowering clone the `Arc`, not the point array. A consumer that changes
only front locations may reuse the same point allocation.

**INV-358-IDENTITY:** The new render primitive has
`SceneNodeKind::LuminousContour = 21`. Existing discriminants remain unchanged.
Its optional `SceneNodeKey` obeys the unchanged SPEC-HAL-083 identity rules.

---

## 3. Mechanical Front-Range Lowering

Halcyon resolves each admitted front into zero or more ordered subsegments of
the supplied contour. Resolution is pure and deterministic:

1. compute the shifted/clamped arc-length range;
2. visit source segments in input order;
3. intersect each segment's cumulative arc interval with the front range;
4. linearly interpolate the two subsegment endpoints; and
5. emit only positive-length finite subsegments.

The implementation uses one shared visitor for count calculation and GPU
vertex generation. It must not allocate a second point list or allow batch
counts and emitted geometry to use different lowering algorithms.

Multiple fronts remain independent and are lowered in caller order. Overlap is
legal and composes through the existing premultiplied OVER rule. Halcyon does
not merge fronts or infer that two locations describe one event.

---

## 4. Shape-Pipeline Rendering Contract

### 4.1 Existing pipeline only

`LuminousContour` uses `ShapeType::Polyline` (`shape_type = 3`) in the existing
`ShapePipeline`. It introduces no shader module, entry point, bind group,
texture, sampler, render target, or post-process pass.

Each source or resolved-front segment emits one expanded quad. Shape indices
are `u32` so activating the formerly scaffolded shape path cannot wrap aggregate
multi-surface vertex bases at `u16::MAX`.

### 4.2 Stable parameter packing

For a luminous segment, `ShapeVertex::params1` means:

```text
x = core half-width in logical pixels
y = halo radius beyond the core edge in logical pixels
z = halo intensity in [0, 1]
w = halo falloff exponent in [1, 8]
```

Ordinary existing analytic shape test data retains
`[half_width, 0.0, 0.0, 0.0]`. No flag is hidden in float bits, signs, NaNs,
shape IDs, colors, or unused padding.

The quad expands by:

```text
core_half_width + halo_radius + one logical AA pad
```

### 4.3 Fragment coverage

Let `sd` be signed distance from the fragment to the core stroke boundary and
`aa` the existing target-derived logical AA radius.

```text
core = 1 - smoothstep(-aa, aa, sd)
outside = max(sd, 0)
t = clamp(1 - outside / halo_radius, 0, 1)
halo_edge = 1 - smoothstep(max(halo_radius - aa, 0), halo_radius + aa, outside)
halo = halo_intensity * pow(t, halo_falloff) * halo_edge
coverage = core + (1 - core) * halo
```

When `halo_radius == 0` or `halo_intensity == 0`, the shader executes the exact
legacy `core` coverage branch and does not divide or evaluate `pow` for the
halo. Output remains premultiplied:

```text
alpha = color.a * coverage
output = (color.rgb * alpha, alpha)
```

### 4.4 Front appearance

Front emphasis emits additional contour-local subsegment quads after the base
contour quads. For front intensity `f`:

```text
front_rgb = mix(base_rgb, vec3(1), 0.32 * f)
front_alpha = base_alpha * f
front_halo_intensity = min(1, base_halo_intensity + 0.25 * f)
```

Core width, halo radius, and halo falloff remain identical to the base contour.
Front emphasis therefore raises local energy without changing cross-contour
thickness or emitting a marker circle.

---

## 5. Coordinates, DPR, Clipping, and Ordering

- Points, widths, radii, distances, and extents are absolute logical 2D paint
  coordinates.
- The renderer's immutable per-target globals derive AA from the target's
  logical projection and physical surface size. Retina/high-DPI changes sample
  density, not logical contour dimensions.
- Existing scroll translation is captured during batching without copying the
  shared point array.
- Existing clip state and deterministic z/batch ordering apply unchanged.
- A luminous contour has no layout size, hit target, input policy, or focus
  behavior.

---

## 6. Ordinary Stroke Compatibility

Existing `LineNode`, `PolylineNode`, `SceneBuilder::push_line`,
`SceneBuilder::push_polyline`, and their path-stroke lowering do not change.
They never acquire luminous defaults, expanded bounds, front data, or shape
pipeline routing.

`LuminousContour` is a separate explicit primitive. Reducing its halo intensity
toward zero continuously removes halo coverage; zero halo intensity with no
fronts leaves only its analytic core. This convergence does not claim pixel
identity between two separately governed stroke implementations.

**INV-358-ORDINARY-COMPAT:** A scene containing no `LuminousContour` nodes must
produce the same ordinary line/polyline scene data, path draws, shader inputs,
and visible result as before this SPEC.

---

## 7. Allocation, Update, and Lifecycle

- Contour points are shared immutable `Arc<[Point]>` data. Scene and batch
  transitions perform reference-count increments only.
- The inline front set is copied by value. Front movement creates no front-list
  heap allocation.
- Front subsegments are visited directly into the renderer's shape vertex/index
  build; there is no intermediate subsegment vector.
- Existing shape GPU buffers grow geometrically and reuse capacity. Changed
  contours rewrite the relevant frame's packed vertices/indices through the
  normal renderer-owned staging path.
- Static keyed/retained scene fragments retain the complete immutable node under
  SPEC-HAL-354. This SPEC adds no mutable retained handle or consumer-writable
  GPU resource.
- Destruction, target loss, resize, suspension, and recovery remain ordinary
  SceneGraph/renderer lifecycle. No contour-owned cleanup callback exists.

The current renderer still rebuilds transient CPU shape vectors for a changed
paint frame. This SPEC does not claim in-place persistent GPU contour mutation.
Adding such a resource API would require separate lifecycle and budget
authority.

---

## 8. Invariants and Prohibitions

**INV-358-VALIDATED:** Invalid geometry, color, appearance, front capacity, or
front association returns `LuminousContourError` before a node enters the
SceneGraph. No clamp, truncation, NaN sentinel, or partial node is permitted.

**INV-358-ONE-PASS:** All luminous base and front quads use the existing shape
render pass and premultiplied OVER target composition.

**INV-358-LOCAL-HALO:** Halo coverage is bounded by the admitted logical radius
around each supplied segment. It cannot brighten unrelated scene content.

**INV-358-MULTIPLE-FRONTS:** Zero, one, and multiple front ranges are ordinary
values of the same API and rendering path.

**FORBID-358-TEMPORAL-SEMANTICS:** Halcyon must not store or infer reveal
progress, time, speed, direction, play state, event identity, or animation.

**FORBID-358-INFERRED-TOPOLOGY:** Halcyon must not infer missing segments,
closure, paths, contours, surfaces, or product topology from visual proximity.

**FORBID-358-BLOOM:** No offscreen bloom, blur pass, post-process graph,
emissive scene model, texture glow, or global light/theme state is admitted.

**FORBID-358-ORDINARY-STROKE-DRIFT:** Existing ordinary line/polyline nodes,
lowering, batching, and appearance must not change.

**FORBID-358-UNBOUNDED-HALO:** The renderer must not accept non-finite or
out-of-range halo/front values or expand geometry beyond the admitted radius.

**FORBID-358-FRONT-MARKER:** A front must not lower to an independent thick dot
or circle. It is always a positive-length range on supplied contour segments.

**FORBID-358-HIDDEN-PACKING:** Shader behavior must not depend on undocumented
float bits, negative sentinels, NaNs, padding, or color-channel overloading.

**FORBID-358-SCOPE-SMUGGLING:** This unit must not add Eidos types, temporal
models, path authoring, selection, hit testing, interaction, 3D emission,
labels, global bloom, or arbitrary effects.

---

## 9. Required Example

The repository provides one native black-background example that shows:

1. ordinary and luminous strokes side by side;
2. a two-point line, an open sampled curve, a closed square, and a sampled
   closed circle;
3. restrained cyan/teal and amber colors;
4. low and medium halo settings;
5. zero, one, and multiple supplied fronts; and
6. example-local moving front locations without exposing animation or time to
   the luminous API.

The example must resize in logical coordinates, run on the normal native app
path, preserve framework Escape ownership, and expose renderer cadence evidence
under the existing `render-audit` feature.

---

## 10. Conformance Proof

Implementation is conforming only with executed proof of:

1. all appearance, geometry, color, front, and capacity validation boundaries;
2. stable front range shifting/clamping and deterministic multi-segment
   lowering, including endpoint and multiple-front cases;
3. exact `params1 = [half_width, radius, intensity, falloff]` packing;
4. quad expansion by core half-width plus halo radius plus AA pad;
5. front overlays retaining the base core width/radius/falloff and following
   contour subsegments rather than marker circles;
6. `u32` shape indices and correct multi-surface rebasing;
7. ordinary `LineNode`/`PolylineNode` continuing through their unchanged path
   route when no luminous node exists;
8. clip, scroll, z-order, resize, and DPR integration through the existing
   renderer contracts;
9. the dedicated native example and render-audit cadence evidence; and
10. one package check after focused tests.

Visual owner review remains the acceptance boundary for the final intensity,
radius, and front-emphasis calibration. A green test cannot prove taste.

---

## 11. Deliberately Excluded Authority

This SPEC does not authorize:

- reveal/progress/timeline state or Eidos-specific concepts;
- full-screen bloom, HDR, offscreen blur, or post-processing;
- arbitrary path effects, Bezier stroking, SVG, or a generic vector framework;
- 3D luminous geometry, emissive materials, scene lights, or depth-aware halos;
- texture-backed contours, gradients, dashes, labels, picking, or interaction;
- consumer-writable GPU buffers or a persistent contour resource API; or
- inference of topology, closure, semantics, or front locations.

