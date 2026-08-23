# SPEC-HAL-356: 3D Camera Navigation

## Pre-Flight

- SPEC: SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-002A, SPEC-HAL-021, SPEC-HAL-038, SPEC-HAL-042, SPEC-HAL-140, SPEC-HAL-142, SPEC-HAL-151, SPEC-HAL-152, SPEC-HAL-328, SPEC-HAL-343, SPEC-HAL-354, and SPEC-HAL-355 read before writing this task: YES
- Policy: Interactive — optional application/widget camera policy over an ordinary retained `Viewport3D`
- Interaction added: YES — explicit pointer gestures and keyboard-capture-gated camera navigation are authorized by this SPEC
- Forbidden behaviors checked: FORBID-356-RENDERER-CONTROLLER, FORBID-356-MODEL-MUTATION, FORBID-356-SECOND-CLOCK, FORBID-356-REPEAT-MOTION, FORBID-356-IMPLICIT-CAPTURE, FORBID-356-NAVIGATION-LEAKAGE, FORBID-356-PLATFORM-SHORTCUT, FORBID-356-FALSE-RELATIVE-POINTER, FORBID-356-UNBOUNDED-MOTION, FORBID-356-2D-CONTAMINATION
- Existing infrastructure: immutable `ViewDescriptor3`; checked `RigidPose3`, `Projection3`, and world-space math; mechanical `Viewport3D::set_request`; retained widget event/update lifecycle; EventRouter focus and pointer/keyboard capture; `KeyboardAuthorityMode`; canonical key/pointer events; `EngineTicker` frame `dt`; ordinary invalidation; Timeline interpolation; Showcase 3D orbit demo
- Reinvention risk: Adds one optional pure camera state/controller policy and reuses the existing router, capture domains, widget update phase, frame clock, 3D math, immutable view request, and Showcase. It does not add a renderer camera, second input system, second scheduler, 3D scene graph, platform event path, or generic 2D/3D spatial framework.

**Status:** Adopted / Binding
**Date:** 2026-08-24
**Layer:** Public 3D presentation state / optional widget interaction policy
**Owner:** 3D Camera Navigation Architecture
**Depends on:** SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-002A, SPEC-HAL-021, SPEC-HAL-038, SPEC-HAL-042, SPEC-HAL-140, SPEC-HAL-142, SPEC-HAL-151, SPEC-HAL-152, SPEC-HAL-328, SPEC-HAL-343, SPEC-HAL-354, SPEC-HAL-355
**Extends without amending:** SPEC-HAL-355 durable camera/controller non-goal by supplying the separately authorized application/widget policy
**Implementation status:** Not implemented by this document

This document is adopted and binding. It authorizes first-class reusable 3D
camera navigation without transferring camera, input, timing, or semantic
authority into `Viewport3D` or the renderer.

---

## 1. Purpose and Authority Decision

Halcyon has a first-class immutable 3D presentation request, but the rendering
substrate deliberately does not own a durable camera or controller. Applications
need a reusable policy for orbit, true camera pan, perspective dolly,
orthographic zoom, and optional game-style fly motion.

The authority decision is:

```text
canonical routed input + explicit interaction-domain capture
    -> optional CameraNavigationController3 owned by a retained widget/application
    -> camera-only CameraState3 mutation during event/update authority
    -> immutable ViewDescriptor3 with a new view revision
    -> existing Viewport3D request/publication path
```

`CameraNavigationController3` is a presentation controller. It may mutate only
its own checked camera state and transient navigation state. It never mutates
`ModelState`, `RenderSnapshot`, geometry, model placements, the WidgetTree, or
renderer-owned resources.

---

## 2. Ownership Matrix

| Concern | Sole owner | Camera navigation role |
|---|---|---|
| Camera pose, projection, orbit anchor, mode | Retained application/widget controller state | Mutates checked camera state and emits an immutable view |
| Camera binding and gesture policy | `CameraNavigationPolicy3` supplied by the application/widget | Defines defaults and configurable mappings |
| Keyboard focus and capture | Existing EventRouter interaction domain | Controller consumes routed keys only while authority mode is `Capture` |
| Pointer capture | Existing EventRouter interaction domain | Widget requests/releases capture around an active gesture |
| Window-focus teardown | Existing interaction-domain lifecycle | Controller clears transient input when capture/focus is released |
| Canonical key/pointer normalization | Existing platform ingress and input fusion | Controller consumes canonical events only |
| Held-motion time and cadence | Existing frame loop / `EngineTicker` / widget `update(dt)` | Integrates movement from supplied `dt`; may request continued frames |
| Optional interpolation/easing | Existing Timeline owned by the caller | May animate explicit camera transitions; never drives held input |
| Immutable render view | `ViewDescriptor3` | Controller constructs the next checked descriptor |
| 3D rendering and publication | `Viewport3D` / `Context3D` / custom-render lifecycle | Mechanical consumer only; owns no navigation state or policy |
| Model/world transforms | Application model owner | Never changed by camera navigation |
| Showcase diagnostics | Showcase | Reads controller state at a decimated diagnostic cadence |

No owner in this table may be duplicated for convenience.

---

## 3. Coordinate and Camera-State Contract

### 3.1 Coordinate Convention

Navigation uses the existing right-handed 3D convention:

- camera-local right is `+X`;
- camera-local up is `+Y`;
- camera-local forward is `-Z`;
- yaw rotates around world `+Y`;
- pitch rotates around the yawed camera-local `+X` axis;
- roll is not introduced by the baseline controller.

Yaw and pitch are finite radians. Yaw is normalized to a bounded canonical
interval. Pitch is clamped to the policy's finite open-pole range so the camera
never crosses or reaches a singular vertical orientation.

### 3.2 Canonical State

`CameraState3` is checked pure presentation data containing:

- camera world position;
- finite yaw and bounded pitch;
- a world-space orbit target;
- a finite positive orbit distance;
- the checked `Projection3`.

The state always yields one `RigidPose3` and one `ViewDescriptor3`. The pose is
canonical presentation truth. Orbit target and distance are controller metadata,
not model geometry and not renderer state.

In Orbit mode, position is derived from target, forward direction, and distance.
In Fly mode, movement translates both position and the retained orbit target;
look changes re-anchor the target along the new forward ray at the retained orbit
distance. This keeps the metadata coherent and makes mode switching
pose-preserving.

All state constructors and operations are transactional: invalid or
non-representable input returns an error without partially mutating state.

### 3.3 Projection Ownership

Projection is part of camera presentation state. Switching between checked
perspective and orthographic projections changes only the emitted view.

- Perspective wheel input performs camera dolly.
- Orthographic wheel input changes the checked vertical span and does not fake
  zoom by moving a camera whose projection scale is distance-independent.

Projection near/far semantics remain exactly those of SPEC-HAL-355.

---

## 4. Modes and Pose-Preserving Switching

The baseline controller exposes exactly two policies:

```text
CameraNavigationMode3::Orbit
CameraNavigationMode3::Fly
```

Orbit supports rotate-about-target, true camera pan, dolly/zoom, and reset.
Fly supports yaw/pitch look, forward/back, strafe left/right, world-vertical
up/down, true camera pan, dolly/zoom, and reset.

Mode switching:

1. preserves current camera pose and projection;
2. clears every held key and active pointer gesture before the new policy is
   active;
3. keeps keyboard focus/capture ownership with the EventRouter rather than
   silently entering or releasing capture;
4. re-anchors Orbit metadata along the current forward ray when required; and
5. emits no model or geometry change.

Orbit to Fly and Fly to Orbit therefore have no visual jump before a subsequent
explicit navigation input.

---

## 5. Explicit Policy and Default Bindings

Navigation behavior is supplied through a checked
`CameraNavigationPolicy3`. `Viewport3D` and the renderer contain no key names,
mouse gestures, speeds, or mode logic.

The default policy is:

| Input | Orbit | Fly |
|---|---|---|
| Primary drag | yaw/pitch orbit | yaw/pitch look |
| Auxiliary drag | true camera pan | true camera pan |
| Wheel | perspective dolly or orthographic zoom | perspective forward dolly or orthographic zoom |
| `W` / `S` | no camera mutation | forward / back |
| `A` / `D` | no camera mutation | strafe left / right |
| `E` / `Q` | no camera mutation | world-vertical up / down |
| Shift | no camera mutation | speed modifier while held |
| Escape | EventRouter releases keyboard capture; controller cancels transient input in capture-leave lifecycle |

The fly keys are configuration, not renderer constants. The current canonical
`KeyCode::Character` ingress is logical-layout-first. This SPEC does not claim
physical-key-layout portability. A future physical-key binding surface must be
added at canonical input ingress and then consumed through the same policy; it
must not be read directly from a platform event by this controller.

Policy parameters are finite and checked, including look sensitivity, pan scale,
fly speed, speed multiplier, pitch limit, dolly/zoom response, orbit/zoom bounds,
maximum pointer/scroll delta, and maximum admitted frame `dt`.

---

## 6. Focus, Capture, and Routing Lifecycle

### 6.1 Entry

The controller never enters focus or capture itself. A consuming widget uses the
existing `EventContext` API.

On an authorized primary or auxiliary pointer down, an interactive consumer:

1. requests focus;
2. requests keyboard capture;
3. requests pointer capture for that gesture's button; and
4. begins the matching controller gesture only after the routed target event.

Scroll over the viewport may adjust the camera without stealing keyboard focus
or capture. Secondary pointer input remains unclaimed by the default policy so
application context-menu conventions can coexist.

### 6.2 Keyboard Authority

Focused-only Navigation mode never authorizes camera keys. The controller must
return unhandled and make no state change unless the supplied
`KeyboardAuthorityMode` is `Capture`.

While captured, bound keys are consumed by the controller. Unbound keys and all
text-input events remain unhandled. No global shortcut, screen-level polling, or
raw platform event may bypass this rule.

### 6.3 Exit and Cancellation

Capture/focus lifecycle remains governed by SPEC-HAL-151 and SPEC-HAL-328:

- Escape unconditionally releases keyboard capture while preserving focus;
- focus movement, window focus loss, widget destruction, and unmount release
  capture according to existing interaction-domain rules;
- keyboard, pointer, and scroll capture remain distinct domains.

On keyboard-capture leave, focus loss, or unmount, the consumer must clear the
controller's complete transient input state and release any active pointer
capture. A later frame cannot continue motion from a stale key or gesture.

Pointer up ends the active gesture and releases pointer capture. It does not
implicitly release keyboard capture; the user may continue keyboard navigation
until Escape or an existing focus/capture transition.

### 6.4 Accessibility and Text Input

The interactive viewport must expose visible control instructions and a visible
mode control in the Showcase. Keyboard capture is explicit and escapable. Text
editors, IME composition, screen-level navigation, and unrelated focused widgets
retain their existing authority because camera bindings are inactive outside the
viewport's Capture mode.

This SPEC does not claim a new accessibility semantic role or platform relative
pointer capability. Those require their owning authorities.

---

## 7. Pointer Gestures and Platform Capability

The portable baseline uses Halcyon's existing routed pointer events and pointer
capture. Pointer motion is computed from successive finite widget-local absolute
positions while a gesture is active.

Current native ingress exposes neither raw relative mouse motion nor cursor
confinement/pointer lock. Therefore:

- Fly look is pointer-captured drag, not unbounded mouse-look;
- the controller does not hide, warp, recenter, confine, or lock the cursor;
- reaching a platform/window edge may end available absolute motion; and
- no support claim may describe the baseline as relative-pointer or FPS mouse
  lock.

A later relative-pointer vertical belongs in platform ingress, canonical input
normalization, interaction-domain capture semantics, and accessibility review.
Once normalized, it may feed the same checked look operation. It must not create
a controller-private platform path or make OS cursor-grab state semantic
authority.

Pointer deltas are finite and bounded by policy before rotation or translation.
Non-finite input is rejected without mutation.

---

## 8. Held-Key Motion and Timing

Held-key motion is state plus frame integration, never key-repeat integration.

1. A non-repeat captured `KeyDown` changes one held-key bit.
2. A captured `KeyUp` clears that bit.
3. Repeated key events may be consumed but never add distance, acceleration, or
   another state transition.
4. The widget requests a frame on a held-state transition.
5. `Widget::needs_update` remains true while Fly movement is active.
6. Each admitted `Widget::update(dt)` calls the controller once with the
   engine-supplied `dt`.
7. The controller normalizes combined movement axes so diagonal input does not
   exceed configured scalar speed.
8. Translation is `normalized_direction * configured_speed * admitted_dt`, with
   the optional checked speed multiplier.

The controller has no `Instant`, wall clock, frame counter, Timeline, worker,
timer, or private scheduler. Non-finite or negative `dt` is rejected. Admitted
`dt` is capped by the checked policy bound to prevent a stall from producing an
unbounded teleport. Within that admitted bound, equal total elapsed time and
equal held state produce cadence-independent displacement.

Timeline remains available to a caller for explicit camera transitions, but it
does not own held motion and does not become a second camera authority.

---

## 9. Camera Operations

All baseline operations are composable checked mutations of `CameraState3`:

### 9.1 Orbit Rotate / Fly Look

Finite pointer delta updates yaw and pitch under policy sensitivity and bounds.
Orbit recomputes position around its unchanged target. Fly keeps position fixed
and re-anchors the retained target on the new forward ray.

### 9.2 True Camera Pan

Pan translates both camera position and orbit target along camera right/up axes.
It never applies an inverse transform to the scene and never changes model
placements. Pan scale is finite, bounded, and proportional to retained orbit
distance so interaction remains usable across scale.

### 9.3 Perspective Dolly

In Orbit, dolly changes bounded positive orbit distance and recomputes position.
In Fly, dolly translates position and target together along camera forward.

### 9.4 Orthographic Zoom

Orthographic zoom changes bounded positive vertical span while preserving pose,
near distance, and far distance.

### 9.5 Fly Translation

Fly translation combines forward/back, right/left, and world-vertical axes,
normalizes the result, and translates position and target together. It is inactive
in Orbit mode.

### 9.6 Reset

Reset is an explicit consumer-provided checked `CameraState3`. It clears transient
input and atomically replaces camera presentation state without touching model
state.

---

## 10. Public API Boundary

The public navigation module provides the following conceptual units:

```text
CameraNavigationMode3
CameraNavigationPolicyDescriptor3
CameraNavigationPolicy3
FlyKeyBindings3
CameraState3
CameraNavigationController3
CameraNavigationError
```

The checked policy type is constructed from a descriptor. The controller accepts
canonical `KeyEvent` plus `KeyboardAuthorityMode`, explicit pointer gesture
operations, explicit mode/projection/reset operations, and frame `dt`.

The controller exposes read-only state, mode, active-motion state, and immutable
`ViewDescriptor3` output. It does not depend on `Viewport3D`, `ModelState`,
`RenderSnapshot`, `EventContext`, a renderer, GPU resources, Timeline, or an OS
window type.

Framework requests such as focus, capture, invalidation, and continuous frames
remain in the consuming widget because only the widget's routed `EventContext`
and `UpdateContext` have that authority.

---

## 11. Showcase Contract

The Showcase 3D tab is the reference consumer and visibly exercises both modes.
It must:

- provide an Orbit/Fly control;
- preserve existing projection, MSAA, double-sided, model-spin, and renderer
  lifecycle controls;
- use primary drag for Orbit rotate or Fly look;
- use auxiliary drag for true camera pan;
- use wheel for perspective dolly or orthographic zoom;
- enter keyboard capture explicitly on camera-gesture activation;
- document the configurable default Fly bindings and Escape release;
- generate every camera view through `CameraNavigationController3`;
- leave the existing `ModelState` unchanged for camera-only input; and
- add mode/pose/held-state information to the existing decimated diagnostics
  rather than logging on every event or frame.

The existing model-spin Timeline remains model animation and is independent of
camera navigation.

---

## 12. Normative Invariants

**INV-356-OWNER:** Camera state and navigation policy are owned by the retained
application/widget controller, never `Viewport3D`, `Context3D`, renderer, or OS.

**INV-356-CAMERA-ONLY:** Every navigation operation mutates only camera state and
transient controller state. Camera-only input leaves `ModelState`, render snapshot,
geometry, and placements byte-for-byte/identity unchanged.

**INV-356-IMMUTABLE-VIEW:** Rendering receives only an immutable checked
`ViewDescriptor3` under a fresh view revision when camera presentation changes.

**INV-356-CAPTURE:** Character bindings mutate camera state only when routed to
the focused controller consumer in keyboard `Capture` mode.

**INV-356-RELEASE:** Capture leave, focus loss, unmount, and explicit cancel clear
all held keys and pointer gesture state before another update can move the camera.

**INV-356-TIME:** Held motion uses only engine-supplied update `dt`; key repeat,
wall clock, Timeline, and private schedulers contribute zero movement authority.

**INV-356-CADENCE:** For admitted `dt` values within policy bounds, equal total
elapsed time and equal held state produce equal displacement within the declared
floating-point tolerance, independent of update cadence.

**INV-356-BOUNDED:** State, policy, pointer/scroll input, `dt`, orientation, orbit
distance, orthographic span, speed, and resulting pose remain finite and within
declared bounds. Failure is transactional.

**INV-356-MODE:** Mode switching clears transient input and preserves camera pose
and projection until subsequent explicit input.

**INV-356-PAN:** Pan and Fly strafe translate camera presentation state; they do
not simulate camera movement by modifying world/model transforms.

**INV-356-ROUTING:** Navigation consumes only canonical routed events. No direct
platform or global input path exists.

**INV-356-ISOLATION:** A default application with no camera controller and every
ordinary 2D widget has identical input routing, update scheduling, layout, paint,
and rendering behavior.

---

## 13. Forbidden Behaviors

**FORBID-356-RENDERER-CONTROLLER:** No camera state, key map, gesture state,
orbit/fly policy, or held-key integration inside `Viewport3D`, `Context3D`, the
custom-render participant, renderer, or GPU resource owner.

**FORBID-356-MODEL-MUTATION:** No camera operation may mutate `ModelState`,
`RenderSnapshot`, geometry, model placement, or application world data.

**FORBID-356-SECOND-CLOCK:** No controller-owned `Instant`, wall clock, timer,
worker cadence, frame counter, or scheduler for navigation motion.

**FORBID-356-REPEAT-MOTION:** No distance or rotation derived from key-repeat
count or repeat cadence.

**FORBID-356-IMPLICIT-CAPTURE:** Focus alone, hover, scroll, construction, mode
selection, or a global key must not silently enter keyboard capture.

**FORBID-356-NAVIGATION-LEAKAGE:** No camera mutation from Navigation mode,
unfocused routing, text input, unbound keys, stale held state, or another window's
interaction domain.

**FORBID-356-PLATFORM-SHORTCUT:** No direct `winit`, OS, raw device-event, cursor,
or window call from the controller to bypass canonical ingress or engine capture.

**FORBID-356-FALSE-RELATIVE-POINTER:** No pointer-lock, relative-mouse,
unbounded-look, or cross-platform physical-key claim without the corresponding
implemented and verified input authority.

**FORBID-356-UNBOUNDED-MOTION:** No unchecked non-finite input, unbounded pitch,
zero/negative distance or zoom span, unbounded stall `dt`, or arithmetic overflow
committed to camera state.

**FORBID-356-2D-CONTAMINATION:** No navigation branch, state, update request, or
input interception in ordinary 2D widgets, shared 2D spatial state, the 2D
renderer, or an application that did not instantiate the controller.

---

## 14. Conformance Proof

A conforming implementation includes executable proof for:

1. camera-only mutation leaves model/snapshot identity unchanged;
2. Orbit rotate, true pan, perspective dolly, and orthographic zoom preserve
   finite checked state and existing view semantics;
3. Fly forward/back, strafe, vertical motion, and speed modifier use normalized
   engine-`dt` integration;
4. equal-duration 60 Hz and 120 Hz held motion produce equal displacement within
   tolerance;
5. repeat events add no motion and key-up stops motion;
6. capture leave/cancel/unmount lifecycle clears held and gesture state;
7. Navigation mode and unbound/text input do not leak into camera state;
8. Orbit/Fly switching is pose-preserving and clears transient input;
9. existing Orbit behavior remains available after Fly integration;
10. Showcase exercises both modes and reports decimated diagnostics; and
11. no-controller and ordinary 2D paths remain structurally isolated.

Tests may use the pure controller directly for deterministic camera proofs.
Existing EventRouter tests remain authoritative for engine-owned focus/capture
routing; the camera vertical must additionally prove it invokes the required
consumer lifecycle hooks.

---

## 15. Portability Boundary

| Capability | Binding baseline |
|---|---|
| Routed absolute pointer drag | Required now |
| Engine pointer capture | Required now |
| Engine keyboard capture and Escape release | Required now |
| Logical character bindings | Required now, configurable |
| Engine-`dt` held motion | Required now |
| Relative raw mouse motion | Not implemented / not claimed |
| Cursor confinement or pointer lock | Not implemented / not claimed |
| Physical-layout key bindings | Not implemented / not claimed |
| Browser pointer lock | Not implemented / not claimed |
| Gamepad/touch fly policy | Not implemented / not claimed |

The absent rows do not block the portable captured-drag baseline and do not
authorize stand-alone negative proof work. They become work only under separate
owner authority admitting the intended capability.

---

## 16. Compatibility and Non-Goals

This SPEC preserves:

- SPEC-HAL-355 immutable rendering and `Viewport3D` mechanical ownership;
- existing Viewport3D consumers that supply `ViewDescriptor3` directly;
- existing Orbit/dolly behavior in the Showcase;
- ordinary EventRouter focus/capture semantics;
- Timeline as generic interpolation rather than input timing;
- SPEC-HAL-343's 2D affine spatial substrate without extending it into a
  perspective/3D transform framework; and
- default 2D input/update/render behavior.

Non-goals are collision, gravity, acceleration curves, inertia, target following,
scene picking, gizmos, selection semantics, camera persistence, key-rebinding UI,
gamepad/touch control, relative-pointer platform ingress, and a generalized
multi-dimensional navigation framework. Applications may build such policies
above the same camera state only under their own authority.

---

## 17. Constitutional Consistency Matrix

| Pillar | Compliance |
|---|---|
| A — Retained-Mode Ownership | Controller state lives in one retained widget/application owner; no second tree or renderer ownership |
| B — Phase Separation | Input changes transient/camera state during routed event authority; held motion updates during `Widget::update`; layout/paint/render consume immutable state |
| C — ID-based Identity | Focus/capture routing remains WidgetId/domain based; controller stores no widget references |
| D — Pure Data / Explicit Actions | Checked camera/policy data in; explicit routed operations and immutable view out |
| E — GPU-First Rendering | Renderer receives a frozen checked view and no controller mutation during preparation/paint/submission |
| F — Engine Sovereignty | EventRouter owns focus/capture/routing and EngineTicker owns time; OS remains transport only |

This SPEC does not amend SPEC-HAL-002. It supplies a subordinate interaction
policy that preserves every permanent invariant.

---

## 18. Adoption Decision

Adoption creates binding authority for the optional camera navigation policy and
exactly these implementation units:

1. checked public camera state, policy, and pure controller operations;
2. existing-router capture integration in a consuming widget;
3. engine-`dt` Fly held motion without a second clock;
4. pose-preserving Orbit/Fly switching;
5. Showcase controls and decimated diagnostics; and
6. the conformance proof in §14.

Adoption does not mark any implementation complete and does not alter
SPEC-HAL-355 rendering conformance. Implementation claims require live source and
executed tests against the claiming revision.
