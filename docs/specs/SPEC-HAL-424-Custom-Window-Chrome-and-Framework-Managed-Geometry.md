# SPEC-HAL-424: Custom Window Chrome and Framework-Managed Geometry

**Author:** JC
**Date:** 2026-12-17
**Revision:** 6; editorial consolidation of revision 5

**Status:** Draft / Inactive. Proposed native integration and comparative
investigation. No API, implementation, platform support or production geometry
profile is adopted here.

## 1. Consumer outcome

An application author can compose the title bar, borders, window controls and
resize regions of a genuine native window using ordinary Halcyon controls and
layout. The application chooses its appearance without giving up native window
behavior.

Custom chrome and framework-managed movement/resizing are independent
capabilities. A custom title bar or resize region can delegate to the native
windowing system. Alternatively, Halcyon can determine the progression of an
admitted geometry interaction and request native position and extent changes.

The investigation asks whether the latter approach eliminates or materially
reduces visible deformation during live resize. A fixed-width Button must not
appear wider merely because the OS stretches an older surface to fit a new
window extent. Distinguish legitimate layout changes, incorrect scene
geometry, incompatible target projection, an older coherent frame and native
compositor transformations. Correct internal rendering alone does not
establish displayed stability.

The initial investigation targets macOS. Keep the architectural contract
platform-independent where capabilities permit. Custom chrome can qualify
independently even if framework-managed geometry proves unsuitable.

## 2. Existing authority and ownership

HAL-002 and HAL-002A retain engine sovereignty, explicit state and ordered
execution. HAL-082A keeps native Window and WindowManager as transport owners.
HAL-410 and HAL-411 govern Screen composition, explicit attachments and the
common multi-window frame. HAL-128 and HAL-151 retain gesture, capture and
domain authority; HAL-162 governs retirement.

| Owner | Responsibility |
| --- | --- |
| App integration | Explicit window configuration, retained chrome composition and qualified geometry progression. |
| Interaction domain | Existing gesture admission, focus, capture, modality and terminal delivery. |
| Platform adapter | Native operations, coordinate provenance, observed geometry, capabilities and settlement evidence. |
| Layout and target owners | Ordinary allocation, admitted metrics, input geometry and retained dependencies. |
| Renderer and backend | Surface configuration, acquisition, submission and presentation under existing contracts. |

Requested native geometry, observed native geometry, admitted target metrics
and finalized logical layout are distinct facts, not competing sources of
truth. No new global geometry manager, independent scheduler, native windowing
framework, compositor, renderer or per-window WidgetTree/AppContext is
introduced. Native callbacks report transport facts or enqueue authorized
work; they do not execute semantic layout or rendering.

## 3. Custom window chrome

Select native or custom chrome explicitly in the actual window configuration,
extending existing App and retained-window creation contracts. Existing
applications keep native appearance and behavior by default. A theme, widget
type or renderer backend does not implicitly select custom chrome.

Compose titles, icons, move regions, borders, resize regions,
minimize/maximize/restore/close and fullscreen controls, menus, document tabs,
toolbars and application-defined retained components. These are available
composition roles, not a prescribed arrangement. HAL-404 and the applicable
command-surface and component-composition contracts retain their authority.
Use ordinary theme, appearance and styling owners; derive active/inactive
appearance from the actual window and domain, not child focus.

For retained windows, the actual ScreenHost remains the attachment boundary.
Persistent chrome and replaceable Screen content occupy distinct composition
positions in that same attachment and domain. Preserve the actual Screen mount
parent, single content root, allocation and modal composition contracts under
HAL-410/411. Establish the exact seam against current source before adoption.
Ordinary navigation or rebuilding of content does not recreate unaffected
chrome.

The complete client extent supplies the target allocation. Ordinary retained
layout allocates chrome and content under HAL-024. Widgets do not query native
dimensions, subtract OS title-bar heights, calculate DPI-dependent borders or
independently derive viewports. No separate tree, context or rendering path is
needed.

Chrome emits authorized window-operation intent through the existing App or
native operation owner. Close uses the same policy as an equivalent native
request, including HAL-411/162 for retained secondary windows and existing
primary application exit semantics. Preserve applicable native keyboard
operations, minimize, maximize, restore and fullscreen. Native shadows, outer
shape, animations, desktop integration, system menus and accessibility depend
on actual platform capabilities; visual equivalence does not prove behavioral
equivalence.

Declare ordinary interactive content, movement regions, resize regions and
noninteractive chrome separately. Qualify regions using current admitted
geometry. A Button, menu or tab is not a drag region by location alone.
Resolve one eligible operation before acquiring ownership; one activation
cannot initiate competing widget and geometry interactions. Support the eight
conventional resize directions subject to native state and resizability, with
the existing cursor owner presenting the qualified direction. Chrome and
commands remain subject to the actual domain's modal shielding and input
admission.

## 4. Framework-managed movement and resizing

### Admission and geometry basis

Native delegation starts the ordinary platform move/resize session and leaves
progression to the OS. Framework-managed geometry instead uses qualified
pointer input to determine requests through the App owner; the platform still
applies supported native operations. Do not start a competing native
interactive session.

Before commitment, qualify the live window, domain, explicit region, current
observed geometry, stable pointer basis, constraints, platform support and
existing gesture/capture admission. A refusal leaves no partial geometry
change or acquired capture. Use existing gesture registration, threshold,
commitment and exclusive capture; Pointer Down alone does not authorize
mutation. The initial profile uses existing Mouse legality, not a new Touch or
Pen policy.

Associate bounded interaction state with the originating App, WindowId,
InteractionDomainId, native lifetime, interaction and pointer identity. Retain
the operation/direction, initial observed rectangle and pointer position,
applicable constraints and validity basis, latest qualified sample and desired
geometry, request progression/settlement evidence and terminal intent where
needed.

The adapter normalizes desktop geometry to rightward x and downward y with
compatible units and qualified display-coordinate provenance. Native outer
rectangle and client extent are distinct. Axis conversion, decoration offsets,
unit conversion and representable rounding belong to the platform boundary.
Window-local pointer coordinates are not stable desktop displacement while the
window moves. Do not expose a second canonical coordinate space to widgets or
multiply native desktop movement by App UI Scale.

Let G0 be the initial observed rectangle, Q0 the initial pointer and delta = Q
- Q0 in that same basis. For movement, translate all four edges by the
corresponding delta. For resizing, add delta.x to the selected left or right
edge and delta.y to the selected top or bottom edge, keeping the opposite
edges fixed; corners combine the two axes. Calculate from the initial basis,
not accumulated requested rectangles.

Respect minimum/maximum native and application extents, resizability,
maximized/fullscreen state, platform restrictions and
representability/resource limits. Clamp the moving edge and preserve the
stationary edge or corner wherever representable. Report actual
platform-imposed deviations rather than compensating in content geometry.

### Progression and terminal behavior

Requested geometry is not proof of applied geometry or atomic position/extent
application. The platform may delay, constrain, reject or modify requests.
Preserve enough identity and ordering evidence to distinguish actual
observations and causal settlement; do not treat an unrelated delayed
observation as confirmation. Earlier requests or unsent intent must not
overwrite a later authorized geometry operation.

Keep progression state bounded. Intermediate samples may coalesce without
losing the final qualified release intent. Serialization, coalescing and
pipelining are implementation choices to evaluate for responsiveness, not
requirements selected by this draft. Retirement or expiry does not revoke an
already issued native operation. Unreliable progression terminates without
indefinite waiting, blocking ordinary frames or delaying native destruction.

Move and Resize are direct native operations, not transactional widget
previews. Release ends active interaction authority and the final qualified
pointer sample determines terminal desired geometry. Authorized remaining
intent can settle only while its destination and basis remain valid; do not
retain capture for settlement. Observations continue through ordinary
admission, without synthetic activation, duplicate terminal delivery or widget
commands.

Loss of required authority or basis terminates the operation through its
existing owner: applicable focus loss, capture cancellation, window/domain
retirement, destruction, incompatible window-state transition, invalid pointer
provenance or platform refusal. Discard unsent intent. Already applied
geometry remains; neither release nor forced termination restores the initial
rectangle. Escape has no special Move/Resize semantics in this proposed
profile.

HAL-128's current Escape and exact rollback requirements remain binding.
Explicitly reconcile this scoped direct profile with HAL-128 before execution
or adoption; ordinary widget cancellation is unchanged. Do not enroll native
geometry progression in HAL-128 section 14's geometry-dependent Absolute Drag
opt-in. Expected native position/extent changes do not themselves invalidate a
stable pointer basis. Preserve actual capture, mount, session, window, domain,
lifetime and other interactions' causal watches. No global capture,
cross-window capture transfer or unqualified native input interception.

A display or density change that invalidates the original coordinate basis
terminates the interaction. Ordinary geometry/density admission continues
under HAL-024. Continuous interaction across incompatible bases needs a
separately qualified rebasing contract.

On Closing, admit no new geometry interaction or request for that destination.
Retire the interaction before native resources are destroyed, discard unsent
terminal intent and do not assume issued operations revoked. Late observations
cannot revive authority, issue requests or affect a replacement window.
HAL-162 teardown does not wait for geometry settlement.

## 5. Geometry admission and presentation

### Ordinary frame and target basis

Use the existing App frame under HAL-042. The dependency order is qualified
interaction, authorized native request, observed native geometry, App-owned
target-metrics admission, ordinary Update/G1/Layout, finalized geometry/input
publication, target preparation and scene extraction, then existing
Compile/Execute/Present. This is not a new pipeline or a requirement to render
every pointer sample.

HAL-024 remains authoritative: P is observed physical client extent, D the
admitted device factor, S App UI Scale and E = D * S. Logical allocation is P
/ E. Input normalization and renderer projection use existing exactly-once
conversions. No second DPI policy or canonical coordinate system is
introduced.

Fresh target output uses one immutable admitted basis: attachment and surface
identity, physical client extent, effective scale, logical root allocation,
finalized layout, scene/fragment dependencies, projection and compatible
configured surface/drawable. Later observations after the geometry cutoff
belong to the next ordinary frame attempt. Ordinary coordinate-dependent input
must not use stale geometry after admission. The active geometry interaction
may use its own qualified native pointer provenance, not stale widget hit
geometry.

Existing layout and retained dependency owners determine invalidation.
Preserve reusable clean resources and unaffected mounts; no Screen
reconstruction, tree replacement, unconditional cache destruction or global
invalidation as a resize mechanism. HAL-411's one global Layout consumes each
eligible attachment's own allocation. A resize in window B does not alter
window A's allocation, capture, focus, scene or target configuration merely
because they share an App. No primary-window fallback or shared mutable target
basis.

### Surface and output coordination

WgpuRenderer remains the sole owner of complete surface configuration, using
admitted metrics before acquisition. Geometry progression does not configure
surfaces, acquire drawables or submit GPU work. Preserve HAL-030/030A,
HAL-150, HAL-163, HAL-266/266A, HAL-354 and HAL-403: existing presentation,
projection, surface-qualified scene, target preparation and retained
composition owners.

The initial investigation keeps AutoVsync and desired maximum frame latency 2
through the existing registration and reconfiguration path. On macOS retain
HAL-030A sections 7 and 7.1, including CAMetalLayer.presentsWithTransaction =
true, backend-owned command-buffer commit/scheduling/drawable presentation and
existing native output-batch transaction settlement. Do not temporarily change
present mode, queue depth or swapchain configuration policy for resizing.

The App owner coordinates geometry progression with existing target admission
and output settlement. Investigate whether native geometry application and
compatible drawable presentation can participate coherently in the existing
Metal transaction contract. Establish ordering, pacing and overlap from actual
platform and comparative evidence. Distinguish native operation, observed
extent, target admission, compatible fresh output and batch settlement.
Position-only changes need not render afresh if output dependencies remain
valid.

No separate resize loop, recursive frame, additional Timeline advance or
Layout, independent submission, scheduler, Core Animation transaction, command
buffer, blocking GPU completion wait, per-window flush or global output
barrier. If the existing mechanisms cannot provide necessary coordination,
report the limitation; explicitly reconcile any required HAL-030/030A
amendment before dependent implementation or adoption.

Do not submit fresh output with incompatible scene geometry, projection or
drawable extent. Do not stretch, translate or scale canonical content or an
incompatible previous complete surface to conceal mismatch. Lawful
retained-resource reuse and damage-aware composition remain permitted.
Zero-area, minimized, lost, outdated or otherwise unavailable targets follow
existing eligibility/recovery; no fabricated positive extent, previous extent
represented as current, or global barrier.

The OS may independently display or transform older submitted pixels. Neither
request return, surface configuration, GPU submission, Present nor transaction
flush proves physical pixel coherence or scanout synchronization. Output
settlement is not native request acknowledgment. Serialization and successful
ordinary rendering alone do not qualify displayed stability.

## 6. Platform capability boundary

The adapter establishes actual native operations and qualified facts,
including stable pointer provenance, coordinate conversion, observed
movement/extent, anchoring, constraints, native commands and causal settlement
(including refusal, no-op and finite failure handling). The App owner
qualifies progression and geometry-output coordination with existing
target/output owners.

Qualify custom chrome, native move/resize delegation and framework-managed
movement/resizing independently. Unsupported operations and missing guarantees
are explicit results. An unsupported framework-managed operation must not
silently fall back to native resizing during qualification. A platform that
supports custom chrome but lacks reliable managed positioning can still
support custom chrome. No platform-specific support follows from this draft.
Keep platform-specific geometry and compositor behavior out of ordinary
widget, layout and application-content implementations.

## 7. Comparative investigation

### Configurations and controls

| Configuration | Chrome | Interactive resize |
| --- | --- | --- |
| A | Native | Native |
| B | Framework-rendered | Native |
| C | Framework-rendered | Framework-managed |

A establishes the baseline, B isolates chrome and C evaluates managed
progression. These are controlled investigation configurations, not competing
production architectures.

Use equivalent application content, canonical constraints, fixed references,
renderer/backend, presentation policy, App UI Scale, device density, refresh
conditions and initial client extent. Compare equivalent content-relative
regions despite different outer decorations. Record necessary platform
differences; do not alter unrelated rendering, layout, styling or pacing to
favor one configuration.

Use ordinary retained content with fixed-width/height controls, stable text,
repeated fixed-spacing rows, fixed rectangles, references anchored to
stationary edges, legitimately expanding content and clipped content. No
special reference scaling or paint correction.

Exercise expansion/contraction on both axes, all edges/corners, slow and fast
continuous resize, reversals, minimum extent, release, applicable
focus/capture loss and ordinary movement. Physical pointer interaction is the
primary comparison; record trajectories and velocities and compare equivalent
direction, extent and velocity ranges. Deterministic replay separately
qualifies ordering, supersession, terminal delivery, geometry calculation and
owner invariants, not physical live resize.

Cover device factors 1 and 2 where actual native display conditions permit and
fractional effective scale through App UI Scale where appropriate. Identify
unavailable conditions; simulated/offscreen density is not native display
evidence.

### Measurement

Correlate input identity/timestamps, requested and observed geometry, admitted
metrics/revision, finalized allocation and reference geometry, configured
surface and drawable extent where observable, frame admission/completion, GPU
submission, Present and existing native transaction settlement. Instrument
ordinary owners without adding frame demand or altering progression.

Observe actual native output to distinguish stable reference dimensions,
lawful displacement, whole-surface deformation, anchor displacement,
repeated/skipped updates and discontinuities. Record observation method,
sampling limitations and uncertainty; screen recording, native capture and
external display observation are not interchangeable.

For a reference with unchanged logical extent and effective target scale,
expected physical extent is logical extent * E, accounting for lawful
rasterization and rounding. Report expected dimensions, observed
minima/maxima, maximum absolute deviation, temporal variation, anchor
displacement, uncertainty, frequency and duration beyond tolerance and
cumulative visible deformation. Use one physical pixel tolerance for fixed
dimensions and anchored positions where observation precision permits.
Distinguish amplitude, frequency and duration; a smaller maximum alone is
insufficient. Do not report unsupported passes.

Measure pointer-to-observed-geometry and geometry-to-admitted-frame latency,
frame processing, acquisition/reconfiguration cost, submission/presentation
cadence, pointer-to-visible-output latency where directly measurable, visible
stalls/discontinuities and final settlement. Report median, 95th percentile
and maximum durations with sufficient samples. Internal timestamps are not
physical display latency.

Include a bounded ordinary continuous high-refresh observation without screen
recording. Preserve existing HAL-030A queue-depth and transaction benefits;
report material steady-state cadence/presentation regressions.

## 8. Acceptance

### Independent capability qualification

- An actual native window displays ordinary retained custom chrome and content
  with correct allocation, stable unaffected chrome across Screen navigation,
  current domain appearance, exclusive region arbitration and modal shielding.
  Supported window commands use their existing owners. Native-default
  applications and ordinary lifecycle/failed admission behavior remain
  unchanged.
- Actual managed movement and supported edge/corner resizing follow qualified
  input with stable pointer basis, opposite-edge anchoring and correct
  minimum/maximum constraints. Requested and observed geometry remain
  distinct. Bounded progression preserves final qualified intent, handles
  unreliable settlement without blocking, and prevents prior requests from
  overwriting successor operations.
- Release and forced termination preserve applied geometry without rollback;
  capture and unsent intent retire as specified. Escape has no special
  semantics in the reconciled direct profile. Closing and late observations
  preserve lifetime boundaries.
- Fresh output uses a compatible admitted target basis and ordinary input uses
  current published geometry. Unrelated windows retain their ownership and
  state. Existing frame and HAL-030A presentation policies remain intact.

### Comparative acceptance

Before collecting acceptance evidence, declare numerical bounds for
deformation frequency, amplitude and duration, pointer-to-geometry and
pointer-to-visible-output latency, stalls, terminal settlement and
steady-state cadence regression. Justify them against actual display
conditions, measurement precision and responsiveness objective; do not choose
them retrospectively.

Recommend managed resizing for production only if C materially improves
displayed stability over A and has an independently measurable advantage over
B under those bounds. Require coherent fresh output, correct final settlement,
acceptable responsiveness, preserved interaction/lifecycle/layout/presentation
invariants and no material steady-state regression. Improvement from chrome
alone does not qualify managed progression. Exceeding latency, stall or
regression bounds fails comparative acceptance. Do not weaken the criteria to
conceal a negative result.

Architectural validity, implementation, platform support, displayed
improvement and suitability for production are separate conclusions. Establish
exact additive APIs against current native creation, attachment, interaction
and admission seams before adoption. Any required binding owner-contract
change must be explicitly reconciled; no constitutional amendment is proposed
here.

Docking, cross-window widget migration or drag-and-drop, placement
persistence, a new application state framework, mandatory custom chrome,
universal platform parity and guaranteed physical scanout synchronization
remain outside this draft. No existing functionality is retired or replaced.
