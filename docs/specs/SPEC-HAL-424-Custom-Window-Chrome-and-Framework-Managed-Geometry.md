# SPEC-HAL-424: Custom Window Chrome and Framework-Managed Geometry

- **Date:** 2026-12-17
- **Revision:** 5
- **Status:** Draft / Inactive
- **Layer:** App Integration, Native Windowing, Interaction and Presentation
- **Scope:** Framework-rendered native window chrome, framework-managed window movement and resizing, geometry admission
  and coordinated surface presentation.
- **Depends on:** HAL-002, HAL-002A, HAL-024, HAL-030, HAL-030A, HAL-042, HAL-082A, HAL-128, HAL-150, HAL-151, HAL-162,
  HAL-163, HAL-266, HAL-266A, HAL-354, HAL-403, HAL-404, HAL-410 and HAL-411.

---

## 1. Purpose

Halcyon SHALL be capable of rendering and managing the complete visual chrome of a native application window, including
its title bar, borders, window controls and interactive resize regions.

Beyond visual customization, Halcyon SHALL investigate whether framework-managed native window geometry can provide more
coherent and perceptually stable interactive resizing than the ordinary OS-managed live-resize mechanism.

These are two distinct capabilities:

1. Framework ownership of window chrome presentation.
2. Framework ownership of interactive window geometry requests.

Neither capability inherently requires the other.

The objective is not merely to replace native window decorations with custom-painted equivalents. It is to establish
whether Halcyon can coordinate native window geometry, retained layout, surface configuration and presentation
sufficiently to eliminate or materially reduce visible geometry instability during interactive resizing.

The initial investigation targets macOS. The architectural contract SHALL remain platform-independent wherever the
underlying platform capabilities permit.

## 2. Problem Statement

### 2.1 Native interactive resizing

During native interactive resizing, several independently operating systems participate in the visible result:

- Native window geometry management.
- Platform event delivery.
- Halcyon frame admission.
- Retained layout and scene construction.
- GPU surface configuration.
- Drawable acquisition and rendering.
- Native compositor presentation.

These systems do not necessarily observe or apply a geometry change simultaneously.

The native compositor may temporarily display previously submitted content within a changed native window extent.
Depending on platform behavior, this can produce visible stretching, compression, displacement or oscillation of content
whose canonical logical geometry has not changed.

A correctly constructed Halcyon scene is therefore not sufficient evidence of geometrically stable displayed output.

### 2.2 Geometry instability

During resizing, a fixed-size control SHALL retain its declared logical dimensions unless an existing layout constraint
legitimately changes those dimensions.

For example, increasing the width of a window must not temporarily increase the displayed width of a fixed-width Button
merely because the previously rendered surface is being stretched to occupy the new window extent.

The following phenomena must be distinguished:

- Legitimate layout changes caused by new constraints.
- Incorrect framework-generated geometry.
- Incorrect target projection or surface configuration.
- Presentation of an older, geometrically coherent frame.
- Native compositor transformation of previously submitted pixels.

These are different conditions with different owners and corrective mechanisms.

### 2.3 Existing presentation authority

HAL-030 remains the authority for presentation policy.

HAL-030A establishes the canonical surface queue-depth policy and the native macOS Metal transaction-presentation
contract, including its ordinary output-batch settlement.

This SPEC does not replace those mechanisms.

The investigation SHALL determine whether controlling the initiation and progression of native geometry changes, while
preserving the existing presentation contracts, improves the displayed result.

## 3. Architectural Principles

### PRINCIPLE-424-001 — Native window, framework chrome

A custom-chrome window remains a genuine native OS window.

Removing native decorations does not replace the native window with an independently simulated desktop, compositor or
windowing environment.

### PRINCIPLE-424-002 — Presentation and geometry are independent

Ownership of chrome presentation does not imply ownership of native interactive movement or resizing.

A framework-rendered title bar may delegate movement to the native windowing system.

A framework-rendered resize region may delegate resizing to the native windowing system.

Framework-managed geometry is a separate capability with its own admission, ownership and qualification requirements.

### PRINCIPLE-424-003 — Geometry truth is singular

Requested native geometry, observed native geometry, admitted target metrics and finalized logical layout are distinct
facts.

They SHALL NOT become competing authorities for the same geometry.

### PRINCIPLE-424-004 — Engine sovereignty

The existing App engine remains responsible for semantic interaction, geometry admission, layout coordination and frame
execution.

Native windows and WindowManager retain their transport responsibilities under HAL-082A.

### PRINCIPLE-424-005 — Presentation does not repair geometry

Neither the Halcyon compositor nor the renderer may compensate for native presentation instability by inventing widget
positions, modifying canonical layout or applying unauthorized content transformations.

### PRINCIPLE-424-006 — Evidence precedes adoption

Framework-managed resizing SHALL NOT be declared superior to native resizing without comparative native execution
evidence.

The existence of a working custom title bar or borderless native window is not evidence that the interactive resize
problem has been solved.

## 4. Terminology

| Term                        | Meaning                                                                                                                                 |
|-----------------------------|-----------------------------------------------------------------------------------------------------------------------------------------|
| Native Window               | Actual OS-managed window associated with an existing WindowId and physical surface.                                                     |
| Native Chrome               | Window decorations presented and managed by the operating system.                                                                       |
| Custom Window Chrome        | Window decorations presented through ordinary Halcyon rendering and interaction mechanisms.                                             |
| Native Interactive Geometry | Movement or resizing whose progression is managed by the native windowing system.                                                       |
| Framework-Managed Geometry  | Movement or resizing whose progression is determined by an admitted Halcyon interaction and expressed through native geometry requests. |
| Requested Geometry          | Native position and extent requested by the authorized engine owner.                                                                    |
| Observed Geometry           | Position and extent actually reported or obtained through the platform boundary.                                                        |
| Admitted Target Metrics     | Immutable target-qualified metrics accepted for an ordinary App frame attempt.                                                          |
| Geometry Interaction        | Bounded, explicitly owned movement or resize interaction associated with one live native window and its interaction domain.             |
| Geometry Revision           | Existing or explicitly qualified revision identifying the admitted geometry basis consumed by dependent owners.                         |

Native desktop geometry is platform transport data. It does not introduce another canonical widget coordinate space
under HAL-024.

## 5. Custom Window Chrome

### 5.1 Explicit configuration

**INV-424-CHROME-EXPLICIT**

The selection of native or custom window chrome SHALL be explicit and associated with the actual native window
configuration.

Existing applications that do not request custom chrome SHALL retain their existing native appearance and behavior.

Custom chrome SHALL NOT be activated implicitly by a theme, application-wide appearance change, widget type or renderer
backend.

The initial configuration surface SHALL extend the existing App and retained-window creation contracts rather than
introduce another window creation framework.

### 5.2 Chrome composition

Custom Window Chrome may contain:

- Title presentation.
- Application icon.
- Window movement regions.
- Minimize, maximize, restore and close controls.
- Fullscreen controls.
- Menus and application command surfaces.
- Document tabs.
- Toolbars.
- Borders and resize regions.
- Application-defined retained components.

This list defines supported composition categories, not a mandatory visual arrangement.

HAL-404 and the applicable command-surface and component-composition contracts retain their authority.

Custom Window Chrome SHALL NOT impose a fixed title-bar design, mandatory control ordering or universal window
appearance.

### 5.3 Retained ownership

**INV-424-CHROME-RETAINED**

Custom chrome SHALL participate in the existing retained ownership and rendering architecture.

For a retained native window, chrome and application content belong to the same actual attachment and interaction
domain.

The existing App integration owner SHALL coordinate their composition within the attachment's lawful retained subtree.

**INV-424-CHROME-ATTACHMENT**

The actual attachment's ScreenHost SHALL remain the attachment boundary.
Persistent chrome and replaceable Screen content SHALL occupy distinct
retained composition positions within that attachment. Neither may establish
another attachment root or interaction domain.

The existing App integration owner SHALL preserve the actual Screen mount
parent, content allocation and modal composition contracts under HAL-410
and HAL-411. The exact composition seam SHALL be established against the
current implementation before adoption.

Chrome SHALL NOT bypass modal shielding. Chrome interaction and window
commands remain subject to the actual owning domain's applicable input,
modality and command admission policies.

Chrome lifetime SHALL remain distinct from the lifetime of replaceable Screen content.

Ordinary Screen navigation or rebuilding SHALL NOT recreate window chrome solely because application content changes.

The existing Screen mount contract remains intact. A Screen continues to install exactly one actual content root beneath
its supplied parent.

No separate WidgetTree, AppContext, renderer, compositor or frame engine is admitted for window chrome.

### 5.4 Layout participation

**INV-424-CHROME-LAYOUT**

Chrome geometry SHALL be produced through the ordinary layout architecture.

The complete client extent of a custom-chrome window supplies the target allocation. The retained composition determines
the allocation available to chrome and application content.

Widgets SHALL NOT subtract native title-bar heights, query native window dimensions, calculate DPI-dependent border
geometry or independently derive content viewports.

All canonical chrome and content geometry SHALL obey HAL-024.

### 5.5 Appearance

Custom chrome SHALL consume the existing theme, appearance and styling authorities.

Active and inactive window appearance SHALL be derived from the actual owning window and interaction domain.

A custom title bar SHALL NOT establish an independent focus authority or infer window activity from the presence of a
focused child widget.

Applications SHALL retain control over the visual design of their chrome through the ordinary framework styling and
composition mechanisms.

### 5.6 Native window characteristics

Custom chrome does not imply removal of all native window characteristics.

Native shadows, outer shape, platform animation, desktop integration and other OS-managed characteristics remain subject
to actual platform capabilities.

Halcyon SHALL distinguish the characteristics it controls from those retained by the native windowing system.

Unsupported native customization SHALL NOT be advertised as implemented functionality.

## 6. Window Commands and Interaction Regions

### 6.1 Semantic commands

**INV-424-WINDOW-COMMAND-OWNER**

Window commands originating from custom chrome SHALL be routed to their existing legitimate App or native window
operation owner.

These include:

- Move.
- Resize.
- Minimize.
- Maximize.
- Restore.
- Enter or leave fullscreen.
- Request close.

A chrome widget emits authorized intent. It does not directly acquire native window ownership.

A close control SHALL use the same applicable close policy as an equivalent native close request.

For retained secondary windows, HAL-411 and HAL-162 remain authoritative.

For the primary window, existing application exit semantics remain unchanged.

### 6.2 Explicit interaction regions

Custom chrome SHALL distinguish:

- Ordinary interactive content.
- Window movement regions.
- Window resize regions.
- Noninteractive chrome.

Movement and resize eligibility SHALL be derived from actual admitted geometry and explicit region semantics.

A region SHALL NOT acquire movement authority merely because it occupies the upper portion of a window.

A Button, menu, document tab or other ordinary interactive control SHALL NOT implicitly become a window movement region.

### 6.3 Interaction arbitration

**INV-424-REGION-EXCLUSIVE**

One pointer activation SHALL NOT simultaneously initiate an ordinary widget interaction and a native window geometry
interaction.

Region qualification SHALL use existing canonical geometry and interaction arbitration.

The selected operation SHALL be resolved before acquiring the corresponding interaction ownership.

Framework-managed movement and resizing SHALL use the existing gesture
registration, threshold recognition, commitment and exclusive capture
owners. Pointer Down alone SHALL NOT authorize native geometry mutation.

The initial investigation SHALL use the existing Mouse gesture legality
profile. No additional pointer-type legality or recognition policy is
adopted by this draft.

Ambiguous or conflicting region declarations SHALL NOT result in competing captures or simultaneous movement and resize
operations.

### 6.4 Resize directions

The resize interaction vocabulary SHALL support all eight conventional directions:

- Left.
- Right.
- Top.
- Bottom.
- Top-left.
- Top-right.
- Bottom-left.
- Bottom-right.

The actual available directions SHALL respect the window's admitted resizability and native window state.

Cursor presentation SHALL use the existing cursor authority and the currently qualified resize direction.

### 6.5 Native behavioral compatibility

Custom chrome SHALL preserve applicable native window capabilities, including ordinary close, minimize, maximize,
restore, fullscreen and keyboard-driven window operations.

Platform-specific desktop behaviors, system menus, accessibility and native window-management integration require
explicit qualification.

The framework SHALL NOT claim native behavioral equivalence solely from the presence of visually equivalent controls.

## 7. Geometry Management

### 7.1 Native geometry delegation

Under native geometry delegation, Halcyon resolves the authorized movement or resize intent and requests the
corresponding native operation.

The platform manages the subsequent interactive geometry progression.

Observed native geometry changes continue through the existing App geometry-admission path.

Custom chrome does not change this contract.

### 7.2 Framework-managed geometry

Under framework-managed geometry, Halcyon owns the progression of an admitted geometry interaction.

The native platform continues to own the actual native window and the application of supported position and extent
requests.

Framework-managed geometry SHALL NOT initiate a competing native interactive move or resize session for the same
interaction.

The framework SHALL determine the requested geometry from qualified input and the interaction's explicit initial
geometry basis.

The platform adapter SHALL execute only the authorized native geometry operations.

### 7.3 Ownership

**INV-424-GEOMETRY-OWNER**

Framework-managed geometry SHALL be coordinated by the existing App engine.

Interaction ownership remains within the actual window's existing interaction domain.

The geometry interaction state SHALL be explicitly associated with its originating App, WindowId, InteractionDomainId
and current native window lifetime.

The native Window and WindowManager SHALL NOT become semantic geometry managers.

The renderer SHALL NOT initiate or progress geometry interactions.

No new global WindowGeometryManager, independent interaction scheduler or competing lifecycle authority is admitted.

### 7.4 Geometry interaction admission

Before initiating a framework-managed geometry interaction, the engine SHALL establish:

1. A live and eligible native window.
2. Its actual owning interaction domain.
3. An authorized movement or resize region.
4. The current native geometry.
5. A qualified pointer position in a stable platform geometry basis.
6. Applicable native and application geometry constraints.
7. Platform support for the requested operation.
8. Successful admission through existing pointer capture and interaction arbitration.

Failure to establish any required fact SHALL prevent the interaction from starting.

A rejected interaction SHALL NOT partially modify native geometry or leave behind an acquired capture.

### 7.5 Interaction state

An admitted geometry interaction SHALL retain only the state required to determine and qualify its progression:

- Originating window and domain identities.
- Interaction identity and initiating pointer.
- Movement or resize direction.
- Initial observed native geometry.
- Initial qualified pointer position.
- Applicable geometry constraints and their validity basis.
- Latest qualified pointer sample and desired geometry.
- Bounded request progression and settlement evidence.
- Terminal release intent, where required.

**INV-424-BOUNDED-PROGRESSION**

The App owner SHALL keep geometry progression state bounded and associated
with the actual window lifetime. Intermediate pointer samples may be
coalesced without losing the final qualified release intent.

Earlier requests and unsent intent SHALL NOT overwrite a later authorized
geometry operation. Requested and observed geometry SHALL remain distinct.
Retirement or expiry SHALL NOT be mistaken for revocation of an issued
native operation.

Release ends active interaction authority. Any remaining authorized
terminal intent SHALL respect the current native destination and geometry
basis. Forced termination discards unsent intent without rollback.

The investigation SHALL establish a responsive progression and settlement
mechanism using actual platform capabilities. Request serialization,
coalescing and pipelining are implementation choices to be evaluated,
not prescribed by this draft.

Failure to establish reliable progression SHALL terminate the affected
operation without indefinite waiting, blocking ordinary frame execution
or delaying native destruction. Existing native command and lifecycle
authorities remain intact.


### 7.6 Stable pointer basis

**INV-424-STABLE-POINTER-BASIS**

Movement and resizing SHALL use pointer displacement expressed in a platform geometry basis that remains stable while
the native window itself moves or changes extent.

Successive window-local pointer coordinates SHALL NOT be treated as stable desktop displacement when the window origin
is changing.

The platform boundary SHALL supply the required native coordinate provenance.

Platform geometry values SHALL NOT be delivered to widgets as an additional canonical coordinate system.

If the platform cannot provide a reliable basis for the operation, framework-managed geometry SHALL be unavailable for
that operation.

### 7.7 Anchored geometry calculation

For a geometry interaction, let:

- `G0` be the initial observed native window rectangle.
- `Q0` be the initial qualified pointer position.
- `Q` be the current qualified pointer position.
- `delta = Q - Q0`.

All values used in this calculation SHALL share the same qualified platform geometry basis.

**INV-424-NORMALIZED-NATIVE-GEOMETRY**

The platform boundary SHALL normalize native geometry into a consistent
desktop rectangle basis with horizontal coordinates increasing rightward
and vertical coordinates increasing downward.

Pointer displacement, rectangle edges and geometry constraints SHALL use
compatible units and the same qualified display-coordinate basis.

Native outer geometry and client geometry SHALL remain distinct.
Platform-specific axis conversion, decoration offsets, unit conversion
and representable rounding belong exclusively to the platform boundary.

Rounding SHALL preserve the stationary edge wherever representable.
The existing HAL-024 target-metrics owner SHALL independently consume
actual observed physical client extent.

An incompatible display-coordinate basis SHALL NOT be combined with the
original interaction basis.

For movement:

```text
left   = G0.left   + delta.x
right  = G0.right  + delta.x
top    = G0.top    + delta.y
bottom = G0.bottom + delta.y
```

For right-edge resizing:

```text
left  = G0.left
right = G0.right + delta.x
```

For left-edge resizing:

```text
left  = G0.left + delta.x
right = G0.right
```

For bottom-edge resizing:

```text
top    = G0.top
bottom = G0.bottom + delta.y
```

For top-edge resizing:

```text
top    = G0.top + delta.y
bottom = G0.bottom
```

Corner resizing combines the corresponding horizontal and vertical operations.

The requested rectangle SHALL be calculated from the initial interaction basis rather than by repeatedly accumulating
displacement into previously requested geometry.

### 7.8 Opposite-edge stability

**INV-424-RESIZE-ANCHOR**

A framework-managed resize SHALL preserve the opposite edge or corner of the initial geometry rectangle, subject to
actual platform constraints.

Applying a minimum or maximum extent SHALL constrain the moving edge rather than arbitrarily displace the opposite edge.

A platform-imposed deviation SHALL be recorded as an observed geometry result. It SHALL NOT be concealed by modifying
canonical content geometry.

### 7.9 Geometry constraints

Requested geometry SHALL respect applicable:

- Minimum and maximum native window extents.
- Existing application-defined window constraints.
- Native resizability.
- Maximized and fullscreen state.
- Platform-imposed geometry restrictions.
- Representability and resource limits.

Native outer geometry, native client extent and canonical logical content allocation SHALL remain distinct.

Application UI Scale SHALL NOT be used as a multiplier for native desktop movement or native window position.

### 7.10 Requested and observed geometry

**INV-424-OBSERVED-GEOMETRY**

A native geometry request is not evidence that the requested geometry has been applied.

The App SHALL derive its admitted target extent from actual observed native client geometry through the existing
target-metrics owner.

A platform may constrain, delay, reject or otherwise modify a geometry request.

The framework SHALL NOT:

- Publish requested extent as observed extent.
- Assume that requesting a position and extent establishes atomic native application.
- Configure a target using fabricated native geometry.
- Treat a delayed observation as confirmation of an unrelated request.

Request settlement SHALL retain sufficient identity and ordering evidence to distinguish these conditions.

## 8. Geometry Interaction Lifecycle

### 8.1 Admission and progression

Framework-managed Move and Resize are direct native window geometry
operations, not transactional widget previews.

The proposed interaction profile has the following conceptual states:

```text
Idle
  |
  | Qualified gesture commitment and capture
  v
Active
  |
  | Qualified pointer displacement
  | Authorized native geometry request
  | Native geometry observation
  | Ordinary frame admission
  |
  +---- Release ----------------> Finished
  |
  +---- Authority invalidation -> Terminated
```

These are interaction states, not additional native window lifecycle
states.

Existing gesture, capture, App and lifecycle owners retain their
respective authorities.

### 8.2 Ordinary release

Pointer release SHALL end active interaction authority through its
existing owner.

The final qualified pointer sample SHALL determine the terminal desired
geometry. Any authorized unsent terminal request SHALL remain eligible
for settlement under section 7.5 while the native destination and
geometry basis remain valid.

Capture SHALL NOT remain acquired merely because native request
settlement is outstanding.

Subsequently observed native geometry SHALL continue through ordinary
geometry admission.

No synthetic activation, duplicate terminal event or widget command
is admitted.

### 8.3 Forced termination

**INV-424-DIRECT-GEOMETRY-TERMINAL**

Move and Resize SHALL terminate when their required interaction
authority or native geometry basis becomes invalid.

Applicable conditions include:

- Focus loss that retires the actual interaction authority.
- Pointer capture cancellation.
- Window or interaction-domain retirement.
- Native window destruction.
- Incompatible native window-state transition.
- Invalidated pointer or geometry basis.
- Platform refusal preventing reliable progression.

Forced termination SHALL use existing owner-qualified interaction
teardown and discard unsent geometry requests.

Already applied native geometry SHALL remain in effect. Neither ordinary
release nor forced termination SHALL restore the initial native geometry.

Escape SHALL have no special Move or Resize semantics.

This is a proposed direct native geometry profile, not an amendment
already in force. HAL-128's existing Escape and exact rollback
requirements remain binding for its current gesture profiles.

Before adopting or executing this proposed profile, its scoped
interaction contract SHALL be reconciled explicitly with HAL-128.
Existing widget gesture cancellation semantics SHALL remain unchanged.

### 8.4 Geometry changes during an active interaction

**INV-424-GEOMETRY-DEPENDENCY**

Framework-managed native geometry progression SHALL NOT use the
geometry-dependent Absolute Drag opt-in profile defined by HAL-128
section 14.

Expected native position and extent changes SHALL NOT themselves
invalidate the stable native pointer basis.

The actual originating capture owner, mount, session, window, domain,
native lifetime and platform coordinate basis SHALL remain valid.

HAL-128 geometry-dependent watches belonging to other interactions
retain their existing causal retirement semantics. No watch, capture
or cancellation authority may be bypassed or suppressed.

### 8.5 Display and density changes

A change of display, device density or another relevant native coordinate
basis SHALL terminate an interaction whose original calculation basis
is no longer valid.

The framework SHALL NOT infer a replacement basis or combine
incompatible coordinate values.

Ordinary native geometry and density admission SHALL continue under
HAL-024.

Continuous cross-display geometry interaction across incompatible
coordinate bases requires a separately qualified rebasing contract.

## 9. Geometry Admission and Frame Coordination

### 9.1 Ordinary frame execution

**INV-424-ORDINARY-FRAME**

Framework-managed geometry SHALL use the existing App frame-admission and execution architecture.

It SHALL NOT introduce:

- A separate resize event loop.
- A recursive frame invocation.
- A second Timeline advance.
- An additional global Layout invocation.
- An independent renderer submission path.
- A resize-specific frame scheduler.

Native callbacks may report transport facts or enqueue authorized work. They SHALL NOT directly execute semantic layout
or rendering phases.

### 9.2 Geometry admission sequence

The required dependency ordering is:

```text
Qualified geometry interaction
    |
    v
Authorized native geometry request
    |
    v
Observed native geometry
    |
    v
App-owned target-metrics admission
    |
    v
Ordinary Update / G1 / Layout
    |
    v
Finalized geometry and input publication
    |
    v
Target-qualified preparation and scene extraction
    |
    v
Existing Compile / Execute / Present
```

This sequence describes dependencies within existing owners and phases.

It does not establish a new frame pipeline or require every pointer sample to produce a separate frame.

Surface configuration remains renderer-owned and SHALL consume the applicable admitted target metrics before the
corresponding acquisition.

### 9.2.1 Geometry-presentation coordination

**REQ-424-GEOMETRY-PRESENTATION-COORDINATION**

Ordinary frame coherence alone does not establish displayed geometry
coherence during native resizing.

The App owner SHALL coordinate authorized native geometry request
progression with the existing target admission and output settlement
mechanisms.

The initial macOS investigation SHALL establish whether actual native
geometry application and corresponding drawable presentation can
participate coherently in the existing HAL-030A transaction-presentation
contract.

The platform operation, observed native extent, target admission,
compatible fresh output and existing native output-batch settlement
SHALL be independently distinguishable in the evidence.

The investigation SHALL evaluate how native geometry progression can be
coordinated with compatible output while preserving responsiveness.
The appropriate ordering, pacing and degree of overlap SHALL be established
from actual platform and comparative evidence, not assumed in advance.

Position-only changes need not require fresh rendering when output
dependencies remain valid. Output settlement SHALL NOT be misrepresented
as native request acknowledgment or physical display presentation.

The coordination contract SHALL NOT introduce blocking GPU completion
waits, independent Core Animation transactions, additional frame
execution, per-window transaction flushes or global output barriers.

If the existing platform and presentation mechanisms cannot provide
the necessary coordination, the investigation SHALL report the actual
limitation. Any required change to HAL-030A SHALL be explicitly specified
and reconciled before dependent implementation or adoption.

Request serialization and successful ordinary rendering alone SHALL
NOT qualify the displayed geometry stability objective.

### 9.3 Immutable frame basis

**INV-424-GEOMETRY-REVISION**

Every fresh target output SHALL consume a coherent admitted geometry basis.

The following dependencies SHALL agree:

- Actual attachment identity.
- Surface identity.
- Admitted physical client extent.
- Effective target scale.
- Logical root allocation.
- Finalized layout geometry.
- Current scene and retained-fragment dependencies.
- Target projection.
- Configured surface and acquired drawable compatibility.

A later native geometry observation SHALL NOT mutate an already admitted frame snapshot.

Changes arriving after the existing geometry cutoff belong to the next ordinary frame attempt.

### 9.4 Coordinate model

HAL-024 remains authoritative.

For each admitted target:

```text
P = observed physical client extent
D = admitted platform device factor
S = admitted App UI Scale
E = D * S

logical allocation = P / E
```

Canonical layout remains logical.

Input normalization and renderer projection SHALL use their existing exactly-once conversion boundaries.

Framework-managed native geometry SHALL NOT introduce a second DPI policy, a second App scale or an additional canonical
coordinate system.

### 9.5 Input geometry publication

**INV-424-INPUT-COHERENCE**

Ordinary coordinate-dependent widget input SHALL NOT be routed through stale geometry after a new target basis has been
admitted.

The existing geometry-readiness and input-publication contracts remain authoritative.

An active geometry interaction may continue consuming its own qualified native pointer provenance without treating that
provenance as current widget hit-test geometry.

This does not grant ordinary widgets access to unnormalized native pointer coordinates.

### 9.6 Retained identity and invalidation

A native geometry change SHALL NOT inherently require:

- Screen reconstruction.
- WidgetTree replacement.
- Widget identity retirement.
- Unconditional scene-cache destruction.
- Global invalidation of unrelated attachments.

Existing layout and retained dependency owners SHALL determine the required invalidation.

Clean geometry and retained resources SHALL remain reusable when their actual dependencies remain valid.

### 9.7 Multi-window isolation

HAL-411 remains authoritative for retained multi-window frame execution.

A geometry interaction in window B SHALL NOT modify window A's allocation, capture, focus, retained scene or target
configuration merely because both belong to the same App.

The one ordinary global Layout invocation SHALL consume each eligible attachment's own admitted allocation.

No primary-window fallback, shared mutable target basis or global presentation barrier is admitted.

## 10. Surface Configuration and Presentation

### 10.1 Existing renderer authority

WgpuRenderer remains the sole owner of complete surface configuration values.

Framework-managed geometry SHALL NOT directly configure a WGPU surface, acquire a drawable or submit GPU work.

The existing target registry, renderer and resource owners retain their responsibilities.

### 10.2 Presentation policy preservation

**INV-424-PRESENTATION-POLICY**

The initial geometry investigation SHALL preserve the existing binding HAL-030A policy:

```text
Present mode:                    AutoVsync
Desired maximum frame latency:   2
```

Registration and reconfiguration SHALL continue through the existing renderer-owned configuration construction path.

No alternative queue-depth policy, temporary present-mode override or resize-specific swapchain configuration is
admitted by this SPEC.

### 10.3 macOS transaction presentation

The initial macOS investigation SHALL preserve HAL-030A sections 7 and 7.1:

- Existing Metal transaction-presentation policy.
- `CAMetalLayer.presentsWithTransaction = true` on the applicable native Metal surface.
- Existing backend-owned command-buffer commit, scheduling and drawable presentation.
- Existing native output-batch transaction settlement.

Framework-managed geometry SHALL NOT introduce an independent Core Animation transaction, additional command buffer,
explicit GPU completion wait or separate presentation owner.

Any proposed modification to the existing native transaction contract requires an explicit amendment under HAL-030/030A.

### 10.4 Fresh output coherence

**INV-424-FRESH-OUTPUT**

Halcyon SHALL NOT knowingly submit a fresh output whose scene geometry, projection and drawable extent are incompatible
with its admitted target basis.

A target that cannot produce compatible output SHALL follow its existing unavailability and recovery contracts.

A fresh frame SHALL NOT be produced by stretching an incompatible previously rendered complete surface merely to satisfy
the new extent.

Lawful retained-resource reuse and damage-aware composition under HAL-354 and HAL-403 remain permitted.

### 10.5 Native compositor behavior

The operating system may continue displaying or transforming previously submitted pixels independently of Halcyon's
current geometry admission.

Such behavior SHALL be distinguished from fresh Halcyon output.

This SPEC does not assume that native geometry application, drawable presentation and physical display scanout can be
made atomic through existing platform APIs.

A returned geometry request, successful surface configuration, GPU submission, Present call or native transaction flush
SHALL NOT individually be treated as evidence of physically displayed pixel coherence.

### 10.6 Unavailable targets

Zero-area, minimized, lost, outdated or otherwise unavailable targets SHALL retain their existing eligibility and
recovery semantics.

No positive extent may be fabricated from a zero-area target.

The previous configured extent SHALL NOT be represented as the current observed viewport.

Unavailability of one target SHALL NOT establish a global presentation barrier.

## 11. Platform Capability Boundary

Framework-managed native geometry depends on actual platform capabilities.

The platform adapter SHALL establish the available native operations and
provide qualified platform facts and settlement evidence. The App owner
SHALL qualify request progression and geometry-output coordination using
those facts and the existing target and output owners. The following
capabilities require evidence from their respective legitimate owners:

| Capability                 | Required evidence                                                                        |
|----------------------------|------------------------------------------------------------------------------------------|
| Custom native chrome       | Actual native window with framework-rendered decorations.                                |
| Native movement delegation | Successful initiation of the ordinary native move operation.                             |
| Native resize delegation   | Successful initiation of the ordinary native resize operation.                           |
| Stable pointer provenance  | Pointer displacement remains valid while the native window origin changes.               |
| Framework-managed movement | Authorized native position requests produce observable movement.                         |
| Framework-managed resizing | Authorized native geometry requests produce observable extent changes.                   |
| Anchored edge resizing     | Actual native geometry preserves the required opposite edge within platform constraints. |
| Geometry observation       | Requested and observed geometry remain distinguishable.                                  |
| Request settlement         | Causal settlement, refusal, no-op and finite failure handling are qualified.              |
| Geometry-output coordination | Actual coordination mechanism and limitations are established under section 9.2.1. |
| Native window commands     | Actual native operations and applicable state transitions are preserved.                 |

Support for one capability does not imply support for another.

A platform that permits custom chrome but does not permit reliable framework-managed positioning SHALL remain capable of
supporting custom chrome independently.

Unsupported operations SHALL be reported explicitly.

The framework SHALL NOT silently substitute native interactive resizing when framework-managed resizing has been
explicitly selected for qualification.

No platform-specific capability is established by this draft alone.

## 12. Comparative Investigation

### 12.1 Objective

The investigation SHALL establish whether framework-managed geometry improves interactive native resizing relative to
the existing native mechanism.

It SHALL distinguish the effect of replacing native decorations from the effect of replacing native interactive geometry
progression.

### 12.2 Required configurations

The investigation SHALL compare three configurations.

| Configuration | Chrome presentation | Interactive resize progression |
|---------------|---------------------|--------------------------------|
| A             | Native              | Native                         |
| B             | Framework-rendered  | Native                         |
| C             | Framework-rendered  | Framework-managed              |

Configuration A establishes the ordinary native baseline.

Configuration B isolates the effect of custom chrome while retaining native interactive resizing.

Configuration C evaluates framework-managed resizing.

These are controlled investigation configurations, not three competing production architectures.

### 12.3 Controlled conditions

All configurations SHALL use equivalent:

- Application content.
- Canonical layout constraints.
- Fixed-size reference geometry.
- Renderer and GPU backend.
- Presentation policy.
- App UI Scale.
- Device density.
- Display refresh conditions.
- Initial client extent.
- Comparable resize trajectories and velocities.

The same content-relative measurement regions SHALL be used even where native and custom chrome occupy different
outer-window areas.

Differences required by the actual platform SHALL be recorded.

The investigation SHALL NOT modify unrelated rendering, layout, widget styling or frame pacing behavior to improve one
configuration's apparent result.

### 12.4 Reference content

The qualifying application SHALL use ordinary Halcyon rendering and retained layout.

Its content SHALL include sufficient stable visual references to detect whole-surface transformation and distinguish it
from legitimate layout changes.

Required reference categories:

- Fixed-width and fixed-height controls.
- Stable text geometry.
- Repeated rows with fixed spacing.
- Fixed-size rectangular reference elements.
- Content anchored to nonmoving edges.
- Content that legitimately expands with available layout constraints.
- Clipped content.

Reference geometry SHALL remain governed by ordinary widget and layout contracts.

No special paint correction or resize-dependent reference scaling is admitted.

### 12.5 Interaction coverage

Each applicable configuration SHALL be exercised through actual native interaction:

- Horizontal expansion and contraction.
- Vertical expansion and contraction.
- All four edges.
- All four corners.
- Slow continuous resizing.
- Fast continuous resizing.
- Reversal of resize direction.
- Minimum-extent constraint.
- Pointer release after active resizing.
- Focus loss or capture cancellation.
- Ordinary movement without resizing.

The primary comparison SHALL use physical pointer interaction.

Deterministic replay SHALL separately qualify request ordering,
supersession, terminal delivery, geometry calculation and owner
invariants. It SHALL NOT substitute for physical live-resize evidence.

Physical comparisons SHALL record actual pointer trajectories and
velocities. Results SHALL be compared within equivalent direction,
extent and velocity ranges rather than by assuming identical human
pointer movement.

### 12.6 Density coverage

The investigation SHALL include device factors 1 and 2 where actual native display conditions permit.

Fractional effective scale SHALL be covered through the existing App UI Scale contract where appropriate.

Unavailable display conditions SHALL be identified explicitly.

An offscreen rendering test or simulated device factor SHALL NOT be represented as an actual native display observation.

## 13. Measurement and Evidence

### 13.1 Internal geometry evidence

For each observed resize sequence, instrumentation SHALL establish the applicable relationships between:

- Input sample identity and timestamp.
- Requested native geometry.
- Observed native geometry.
- Admitted target metrics and revision.
- Finalized logical allocation.
- Reference widget geometry.
- Surface configuration extent.
- Acquired drawable extent where observable.
- Frame admission and completion.
- GPU submission and Present calls.
- Existing native transaction settlement.

Instrumentation SHALL observe the ordinary owners without introducing additional frame demand or changing geometry
progression.

### 13.2 Displayed-output evidence

Internal engine evidence SHALL be complemented by observation of the actual native window output.

The observation SHALL be capable of distinguishing:

- Stable reference dimensions.
- Legitimate layout displacement.
- Whole-surface stretching or compression.
- Temporary displacement of anchored content.
- Repeated or skipped visible updates.
- Visible discontinuities during resize progression.

The observation mechanism, sampling limitations and measurement uncertainty SHALL be recorded.

Screen recording, native window capture and external display observation SHALL NOT be treated as interchangeable
evidence.

### 13.3 Geometry stability

For a reference element with unchanged canonical logical extent and unchanged effective target scale, the expected
physical extent is:

```text
expected physical extent = logical extent * E
```

Measured displayed extent SHALL be compared with the expected extent after accounting for the existing lawful
rasterization and pixel-rounding behavior.

For each reference, report:

- Expected physical dimensions.
- Minimum and maximum observed dimensions.
- Maximum absolute deviation.
- Temporal variation.
- Anchor displacement.
- Measurement uncertainty.
- Frequency and duration of deviations exceeding the declared tolerance.
- Cumulative duration of visible geometric deformation.

The initial investigation uses a tolerance of one physical pixel for
fixed reference dimensions and anchored reference positions, where the
observation mechanism has sufficient precision.

Measurements SHALL distinguish deviation amplitude, frequency and
duration. A lower maximum deviation alone SHALL NOT establish improved
overall stability.

Measurement uncertainty SHALL NOT be concealed by reporting an
unsupported pass.

### 13.4 Temporal behavior

Geometry stability alone is insufficient.

The investigation SHALL also evaluate:

- Pointer-to-observed-native-geometry latency.
- Native-geometry-to-admitted-frame latency.
- Frame processing duration.
- Surface acquisition and reconfiguration cost.
- Submission and presentation cadence.
- Pointer-to-visible-output latency where directly measurable.
- Visible stalls and discontinuities.
- Final settlement after release.

Report median, 95th-percentile and maximum measured durations where sufficient samples exist.

Internal timestamps SHALL NOT be presented as physical display latency without corresponding display evidence.

### 13.5 Steady-state regression

Framework-managed geometry SHALL NOT obtain an apparent resize improvement by materially degrading ordinary steady-state
rendering.

The investigation SHALL include a bounded ordinary continuous high-refresh observation without screen recording.

Existing HAL-030A queue-depth and transaction-presentation benefits SHALL remain preserved.

Any material cadence or presentation regression SHALL be reported before adoption.

## 14. Failure Handling

### 14.1 Unsupported operation

If the platform cannot reliably execute a required framework-managed geometry operation, the capability SHALL be
reported as unsupported.

The investigation SHALL record the specific unavailable operation or missing platform guarantee.

Custom chrome qualification remains independent of that result.

### 14.2 Native request refusal

A refused or constrained native geometry request SHALL NOT cause fabricated target metrics.

The existing observed native geometry remains the basis for ordinary admission.

The geometry interaction SHALL terminate if reliable progression cannot be maintained.

### 14.3 Incompatible target output

If the current admitted geometry cannot produce compatible output, the affected target SHALL follow its existing
unavailability contract.

The renderer SHALL NOT invent geometry or modify layout to compensate.

### 14.4 Lifecycle retirement

When a native window or its interaction domain enters Closing, no new
geometry interaction or geometry request from that destination may be
admitted.

The existing geometry interaction SHALL be retired through its actual
owner before destruction of the required native resources.

Unsent requests, including pending terminal intent, SHALL be discarded.
Already issued native requests SHALL NOT be assumed revoked.

Late observations SHALL NOT revive retired interaction authority,
initiate further requests or affect a replacement window.

Geometry settlement SHALL NOT delay owner-ordered native destruction.

HAL-162 retains lifecycle and teardown authority.

## 15. Forbidden Operations

The following operations are forbidden within this SPEC's proposed scope.

**FORBID-424-001 — Competing geometry authority**

Native Window, WindowManager, renderer, compositor or ordinary chrome widgets independently owning semantic geometry
progression.

**FORBID-424-002 — Fabricated geometry**

Treating requested native geometry as observed native geometry.

**FORBID-424-003 — Visual compensation**

Scaling, stretching, translating or otherwise modifying canonical content solely to conceal native presentation
mismatch.

**FORBID-424-004 — Parallel frame execution**

Introducing an independent resize loop, recursive frame execution, additional Layout invocation or competing scheduler.

**FORBID-424-005 — Coordinate contamination**

Introducing native desktop coordinates into canonical widget geometry or duplicating HAL-024 conversion authority.

**FORBID-424-006 — Capture bypass**

Implementing geometry interaction through global capture, cross-window capture transfer or unqualified native input
interception.

**FORBID-424-007 — Presentation authority duplication**

Introducing independent surface configuration, command-buffer submission, transaction presentation or queue-depth
policy.

**FORBID-424-008 — Retained ownership violation**

Recreating Screens, replacing the WidgetTree or retiring unrelated widget identities as a geometry-management mechanism.

**FORBID-424-009 — Hidden capability substitution**

Silently replacing an unsupported framework-managed geometry operation with native interactive geometry during
qualification.

**FORBID-424-010 — Unsupported presentation claims**

Claiming physical pixel stability, scanout synchronization or atomic native geometry presentation from internal frame
execution alone.

**FORBID-424-011 — Platform-specific architectural leakage**

Introducing platform-specific geometry or compositor behavior into ordinary widget, layout or application-content
implementations.

## 16. Qualification and Acceptance

### 16.1 Custom chrome qualification

Custom chrome is independently qualified when:

| Witness                 | Required result                                                                                                   |
|-------------------------|-------------------------------------------------------------------------------------------------------------------|
| Native window identity  | A genuine native window remains associated with its existing engine identities.                                   |
| Chrome rendering        | Framework-rendered title bar, controls, borders and declared interaction regions use ordinary retained rendering. |
| Content composition     | Chrome and application content receive correct allocations through ordinary Layout.                               |
| Retained lifetime       | Screen navigation and content rebuilding preserve unaffected chrome identity.                                     |
| Interaction arbitration | Ordinary controls, movement regions and resize regions do not acquire competing interaction ownership.            |
| Window commands         | Supported native window operations execute through their legitimate owners.                                       |
| Domain isolation        | Chrome input and appearance resolve only against the actual owning window and domain.                             |
| Modal shielding         | Chrome interactions and commands preserve applicable modal admission and shielding.                               |
| Native compatibility    | Existing native-chrome applications retain their behavior.                                                        |
| Lifecycle               | Closing and failed admission preserve existing owner-ordered cleanup.                                             |

### 16.2 Framework-managed geometry qualification

Framework-managed geometry is independently qualified when:

| Witness                   | Required result                                                                         |
|---------------------------|-----------------------------------------------------------------------------------------|
| Stable input basis        | Pointer displacement remains coherent while the native window moves or resizes.         |
| Movement                  | Actual native position follows authorized geometry requests.                            |
| Edge resizing             | All supported edge and corner operations produce the intended observed native geometry. |
| Anchoring                 | Opposite edges and corners remain stable within applicable native constraints.          |
| Constraints               | Minimum and maximum extents constrain the moving geometry correctly.                    |
| Request observation       | Requested and observed native geometry remain distinguishable.                          |
| Request progression       | State remains bounded and final qualified intent is preserved.                          |
| Settlement failures       | Unreliable progression terminates without blocking ordinary execution.                   |
| Successor interaction     | Prior requests and terminal intent cannot overwrite a successor interaction.           |
| Frame coherence           | Fresh output uses one compatible admitted target basis.                                 |
| Geometry-output coordination | The evaluated mechanism preserves output coherence and meets comparative acceptance criteria. |
| Input coherence           | Ordinary widget input does not use stale geometry after basis admission.                |
| Terminal interaction      | Release preserves qualified terminal intent; forced termination discards unsent intent. |
| Direct geometry semantics | Neither release nor forced termination restores initial geometry; Escape has no special semantics. |
| Multi-window isolation    | Unrelated attachments retain their geometry, interaction and output ownership.          |
| Presentation preservation | Existing HAL-030A policies and ordinary frame execution remain intact.                  |

### 16.3 Comparative acceptance

Framework-managed resizing SHALL NOT be recommended for production adoption unless the comparative investigation
establishes:

1. A material improvement in displayed geometry stability relative to the native baseline.
2. Coherent framework-generated output throughout the qualified resize sequence.
3. Acceptable temporal responsiveness without replacing geometric instability with excessive visible latency or stalls.
4. Correct final geometry settlement.
5. Preservation of existing interaction, lifecycle, layout and presentation invariants.
6. No material regression in ordinary steady-state rendering.

The investigation SHALL identify whether the observed improvement originates from custom chrome, framework-managed
geometry progression or their combination.

Failure to establish superiority SHALL NOT be concealed by weakening the acceptance criteria or redefining the
objective.

Before collecting comparative acceptance evidence, the investigation
SHALL establish numerical acceptance bounds for deformation frequency,
amplitude and duration, pointer-to-geometry latency, pointer-to-visible
output latency, visible stalls, terminal settlement and steady-state
cadence regression.

Bounds SHALL be justified against the actual display conditions,
measurement precision and authorized responsiveness objective.
They SHALL NOT be selected retrospectively to qualify observed results.

Configuration C SHALL demonstrate improvement over configuration A and
an independently measurable advantage over configuration B under the
predeclared comparative acceptance criteria. Improvement attributable
only to custom chrome SHALL NOT qualify framework-managed progression
for production adoption.

An improvement obtained by exceeding the declared latency, stall or
steady-state regression bounds SHALL fail comparative acceptance.

### 16.4 Evidence limits

The following conclusions remain independent:

- Custom chrome is architecturally valid.
- Custom chrome is implemented.
- Framework-managed geometry is implemented.
- Framework-managed geometry is supported on a particular platform.
- Framework-managed resizing produces more stable displayed output.
- Framework-managed resizing is suitable for production adoption.

Evidence establishing one conclusion SHALL NOT automatically establish another.

## 17. Constitutional Consistency

| Authority          | Preservation                                                                                                   |
|--------------------|----------------------------------------------------------------------------------------------------------------|
| HAL-002 / HAL-002A | Existing engine sovereignty, retained ownership, explicit state and ordered execution remain supreme.          |
| HAL-024            | Canonical logical geometry and exactly-once coordinate conversion remain unchanged.                            |
| HAL-030 / HAL-030A | Presentation policy, queue depth and native Metal transaction ownership remain unchanged.                      |
| HAL-042            | Ordinary frame admission and execution remain authoritative.                                                   |
| HAL-082A           | Native windows and WindowManager remain transport owners without semantic authority.                           |
| HAL-128 / HAL-151  | Existing capture, gesture arbitration and interaction-domain isolation remain binding.                         |
| HAL-150            | Compositor remains a projection layer without geometry or semantic authority.                                  |
| HAL-162            | Lifecycle validity, retirement and teardown remain with their existing owners.                                 |
| HAL-163            | Surface-qualified scene ownership remains intact.                                                              |
| HAL-266 / HAL-266A | Target metrics and preparation remain explicitly target-qualified.                                             |
| HAL-354 / HAL-403  | Retained dependency and composition ownership remain unchanged.                                                |
| HAL-404            | Existing application chrome and command-surface composition remain authoritative within their scope.           |
| HAL-410 / HAL-411  | Existing Screen contracts, one persistent tree, explicit attachments and common frame execution remain intact. |

No constitutional amendment is proposed.

Any implementation requiring modification of an existing binding owner contract SHALL identify and reconcile that
modification before adoption.

## 18. Explicit Non-Goals

This SPEC does not establish:

- A replacement native windowing framework.
- A replacement OS compositor.
- A second Halcyon renderer.
- Per-window WidgetTrees.
- Independent per-window frame engines.
- A new presentation policy.
- A new application state framework.
- Mandatory custom chrome for existing applications.
- Docking or cross-window widget migration.
- Window-placement persistence.
- A new cross-window drag-and-drop protocol.
- Universal native window-management capability across platforms.
- Guaranteed synchronization with physical display scanout.

These exclusions SHALL NOT be used to weaken the stated custom-chrome or framework-managed geometry objectives.

## 19. Adoption and Implementation Status

**Status: Draft / Inactive.**

This document establishes a proposed architectural contract and comparative investigation requirements.

No production behavior, public API signature, platform capability or implementation is adopted by this draft.

The exact additive configuration and operation APIs SHALL be specified after inspection of the current native creation,
attachment, interaction and geometry-admission seams.

The initial comparative investigation SHALL determine whether framework-managed geometry warrants production adoption
and whether any existing owner contract requires a scoped amendment.

The investigation may qualify custom chrome independently of framework-managed resizing.

No existing functionality is retired or replaced by this document.

---

**END OF SPEC-HAL-424**
