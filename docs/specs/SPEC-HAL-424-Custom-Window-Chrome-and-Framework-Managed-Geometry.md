# SPEC-HAL-424: Custom Window Chrome and Framework-Managed Geometry

**Author:** JC
**Date:** 2026-12-17
**Revision:** 8; bounded native capability and implementation investigation (2026-12-19)

**Status:** Draft / Inactive for production. The bounded investigation of the
ordinary owner paths and configurations A/B/C is authorized. The scoped
HAL-128 direct and native-handoff amendments govern the investigation. Neither
this authority nor a working candidate establishes production adoption,
platform parity or comparative improvement.

## 1. Consumer outcome

**PRINCIPLE-424-001.** An application author can compose the title bar, borders,
window controls and resize regions of a genuine native window using ordinary
Halcyon controls and layout. Removing native decorations does not replace the
native window or desktop environment. The application chooses its appearance
without giving up native window behavior.

**PRINCIPLE-424-002.** Custom chrome and framework-managed movement/resizing
are independent capabilities. A custom title bar or resize region can delegate to the native
windowing system. Alternatively, Halcyon can determine the progression of an
admitted geometry interaction and request native position and extent changes.

**PRINCIPLE-424-006.** Comparative native evidence under REQ-424-COMPARATIVE,
not working custom chrome or correct internal rendering alone, determines
whether managed geometry improves the displayed result. The investigation asks
whether it eliminates or materially reduces visible deformation during live
resize and establishes the tracking, responsiveness and final settlement of
native movement and resizing. A fixed-width Button must not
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

**PRINCIPLE-424-003.** Requested native geometry, observed native geometry, admitted target metrics
and finalized logical layout are distinct facts, not competing sources of
truth.

**PRINCIPLE-424-004.** The existing App engine retains semantic interaction, geometry
admission, layout coordination and frame authority. No new global geometry manager,
independent scheduler, native windowing framework, compositor, renderer or per-window
WidgetTree/AppContext is introduced. Native callbacks report transport facts or
enqueue authorized work; they do not execute semantic layout or rendering.

### Current implementation seams (informative, not additional authority)

| Existing source (at revision 7 audit) | Necessary integration or qualification |
| --- | --- |
| `src/core/app.rs` (`AppConfig`, 8933–8985); `src/platform/window.rs` (118–190); `src/core/app/window_views.rs` (798–855, 930–1015) | Primary and retained-secondary creation have separate native attributes. Extend both actual creation owners; reuse retained close admission, not a parallel lifecycle. |
| `src/widgets/screen_host.rs` (147–184); `src/core/app/app_root.rs` (`rebuild_active_view`); HAL-410 §2.2, HAL-411 §§2, 4.3, 6 | Existing menu allocation and Screen attachment are explicit; other ordinary children share the content allocation. An arbitrary chrome sibling or wrapper is not a qualified chrome/content split. |
| `src/core/event/mod.rs` (`GestureCandidate`, `CursorIcon`); `src/core/event_router.rs` (2511–2575, 2739–2768, 6473–6493, 6666–6673) | Existing winning widget gesture, capture and Escape/cancellation path is the admission seam; diagonal resize cursors and the proposed direct terminal profile need explicit integration. |
| `src/platform/window.rs` (427–469); `src/core/app/run.rs` (3185–3187, 3242–3273); `src/core/app/window_views.rs` (2458–2569) | Ordinary client-coordinate pointer translation and native geometry events do not establish stable correlated desktop pointer displacement or request settlement. Qualify those platform facts, not a new widget coordinate authority. |
| `src/core/app/run.rs` (1340–1378, 1612–1681); `src/core/app/window_views.rs` (1841–1873, 2461–2515) | Primary coalesced and secondary immediate resize/scale paths differ today. Establish the common admission/revision cut across both, including deferred input. |
| `src/renderer/wgpu_renderer.rs` (5917–5933, 6000–6026); `src/core/app.rs` (6404–6425) | Existing surface configuration, target invalidation and App native output-batch settlement are the reuse boundary; they do not prove native geometry/output synchronization. |

These are source seams, not claims that a capability is already implemented.
Principle, INV, FORBID and REQ labels identify the single canonical clause in
which they are defined; paired labels address the same clause, not independent
rules. References elsewhere do not establish another normative definition.

## 3. Custom window chrome

**INV-424-CHROME-EXPLICIT.** Select native or custom chrome explicitly in the actual
window configuration, extending existing App and retained-window creation contracts.
Existing applications keep native appearance and behavior by default. A theme, widget
type, application-wide appearance change or renderer backend does not implicitly
select custom chrome.

**INV-424-CHROME-RETAINED.** Compose titles, icons, move regions, borders, resize regions,
minimize/maximize/restore/close and fullscreen controls, menus, document tabs,
toolbars and application-defined retained components. These are available
composition roles, not a prescribed arrangement. HAL-404 and the applicable
command-surface and component-composition contracts retain their authority.
Use ordinary theme, appearance and styling owners; derive active/inactive
appearance from the actual window and domain, not child focus.

**INV-424-CHROME-ATTACHMENT.** For retained windows, the actual ScreenHost remains
the attachment boundary. Persistent chrome and replaceable Screen content occupy
distinct composition positions in that same attachment and domain. Preserve the
actual Screen mount parent, single content root, allocation and modal composition
contracts under HAL-410/411. A persistent chrome role and its allocation belong to
the same actual host; do not make a chrome wrapper the Screen mount parent, assume
child order identifies content, or allocate an overlapping content-sized chrome
sibling. Preserve native menu versus in-window menu ownership under HAL-404 §8 and
the actual base/modal composition membership and hit coverage. Ordinary navigation or
rebuilding of content does not recreate unaffected chrome. Scene-only child surfaces
are not implicitly converted to retained windows.

**INV-424-CHROME-LAYOUT.** The complete client extent supplies the target allocation.
Ordinary retained layout allocates chrome and content under HAL-024. Widgets do not
query native dimensions, subtract OS title-bar heights, calculate DPI-dependent
borders or independently derive viewports. No separate tree, context or rendering
path is needed.

**INV-424-WINDOW-COMMAND-OWNER.** Chrome emits authorized window-operation intent
through the existing App or native operation owner. Close uses the same policy as an
equivalent native request, including HAL-411/162 for retained secondary windows and
existing primary application exit semantics. Preserve applicable native keyboard
operations, minimize, maximize, restore and fullscreen. Native shadows, outer shape,
animations, desktop integration, system menus and accessibility depend on actual
platform capabilities; visual equivalence does not prove behavioral equivalence.
State which native characteristics the application can control, which remain native
and which are unsupported; do not advertise unavailable behavior.

**INV-424-REGION-EXCLUSIVE.** Declare ordinary interactive content, movement regions,
resize regions and noninteractive chrome separately. Qualify regions using current
admitted geometry. A Button, menu or tab is not a drag region by location alone.
Resolve one eligible operation before acquiring ownership; one activation cannot
initiate competing widget and geometry interactions. Support the eight conventional
resize directions subject to native state and resizability, with the existing cursor
owner presenting the qualified direction. Extend the existing cursor vocabulary and
platform conversion for the two diagonal directions where supported; do not introduce
a separate cursor owner. Chrome and commands remain subject to the actual domain's
modal shielding and input admission.
### Investigation API contract (bounded A/B/C candidate)

Select `WindowChrome::Native` (default) or an explicit custom declaration
through `AppConfig::with_window_chrome` and
`WindowOptions::with_window_chrome`. A custom declaration provides a
construction-only factory for the actual host's retained chrome;
`WindowChrome::custom` takes an owned, cloneable factory with a
`WindowChromeContext` construction argument. The context mounts ordinary
composition recipes into explicitly identified Top, Bottom, Left and Right
chrome slots, retaining their typed build results. Empty slots allocate
nothing. Top and Bottom occupy measured full-width strips; Left and Right
occupy measured strips in the remaining height; content occupies the
remaining rectangle. The existing in-window menu retains its own measured
strip within this content allocation; anchored overlay placement and actual
modal shielding use their existing owners. No arbitrary child order determines
these roles. The factory mounts once for the window lifetime, not per Screen.
WindowOptions retains its existing Clone/Debug/Eq capabilities; a cloned
custom factory denotes the same declaration identity, not equality inferred
from code or closure contents.

Expose explicit retained movement and directional resize declarations through
ordinary composition, and checked command binding for ordinary mounted
Buttons. Window commands are typed Close, Minimize, Maximize, Restore and
SetFullscreen(bool) intents to the actual bound window. A command binding
does not extend authority to an unrelated or retired mount, another App or
window, or a shielded domain. Native state is observed rather than inferred
from the command. Restore exits native minimized/maximized state;
SetFullscreen controls fullscreen separately. Construction has no native
operation or navigation authority. The ordinary native host, menu, control
and Screen APIs remain source-compatible.

Select progression separately through `WindowGeometry::Native` (default)
or `WindowGeometry::Managed` in the same actual creation configuration
(`with_window_geometry`). Explicitly qualified retained regions use the
selected supported path; platform-owned external native edges do not masquerade
as retained regions. C must not use a native interactive resize as its managed
witness. A capability unavailable on the target is refused rather than
silently substituted. These additive candidate shapes do not constitute a
production-support declaration.

## 4. Framework-managed movement and resizing

### Admission and geometry basis

**INV-424-GEOMETRY-OWNER / FORBID-424-001.** Native delegation starts the
ordinary platform move/resize session and leaves progression to the OS.
Framework-managed geometry instead uses qualified pointer input to determine
requests through the App owner; the platform still applies supported native
operations. Neither Native Window nor WindowManager owns semantic progression
(HAL-082A §5). Do not start a competing native interactive session.

**INV-424-DELEGATION-HANDOFF.** Native delegation requires a qualified physical
initiating press and actual platform admission, including any native initiating
event requirement. Exactly one owner transfers progression to the native
operation; the framework must not retain an independent active geometry capture
or assume that the OS will return a matching Up. Qualify its actual terminal
and capture retirement in the existing interaction domain. Do not synthesize
release, bypass modality or admit a competing widget gesture. If the necessary
handoff cannot satisfy HAL-128 §7 (INV-PC6) and terminal delivery, reconcile that exact
contract before executing the delegated profile.

**INV-424-PRECOMMIT-REGION.** Before commitment, qualify the live window, domain,
explicit region, current observed geometry, stable pointer basis, constraints,
platform support and existing gesture/capture admission. A refusal leaves no partial
geometry change or acquired capture. Use existing gesture registration, threshold,
commitment and exclusive capture; Pointer Down alone does not authorize mutation. The
initial profile uses existing Mouse legality, not a new Touch or Pen policy. Retain
the identity of the original physical press, eligible region/mount and gesture
candidate; before commitment revalidate that same live declaration, actual domain and
session against current admitted geometry. Do not reassign the press to a replacement
region or another control after relayout; retire invalid tentative eligibility
through the existing owner. Preserve other candidates and causal watches.

**INV-424-MULTIWINDOW.** Associate bounded interaction state with the originating App, WindowId,
InteractionDomainId, native lifetime, interaction and pointer identity. Retain
the operation/direction, initial observed rectangle and pointer position,
applicable constraints and validity basis, latest qualified sample and desired
geometry, request progression/settlement evidence and terminal intent where
needed. HAL-411's one global Layout consumes each eligible attachment's own
allocation. A resize in window B does not alter window A's allocation, capture,
focus, scene or target configuration merely because they share an App. No
primary-window fallback or shared mutable target basis.

**INV-424-NORMALIZED-NATIVE-GEOMETRY.** The adapter normalizes desktop geometry to
rightward x and downward y with compatible units and qualified display-coordinate
provenance. Native outer rectangle and client extent are distinct. Axis conversion,
decoration offsets, unit conversion and representable rounding belong to the platform
boundary.

**INV-424-STABLE-POINTER-BASIS / FORBID-424-005.** Window-local pointer coordinates
are not stable desktop displacement while the window moves. Qualify the actual
originating native samples (identity, order/time, desktop basis and terminal
provenance), including outside-client travel through the existing interaction owner.
A cached client position plus an independently observed window origin is not proof of
a correlated desktop sample, particularly across displays. Do not expose a second
canonical coordinate space to widgets or multiply native desktop movement by App UI
Scale.

**INV-424-RESIZE-ANCHOR.** Let G0 be the initial observed rectangle, Q0 the initial
pointer and delta = Q - Q0 in that same basis. For movement, translate all four edges
by the corresponding delta. For resizing, add delta.x to the selected left or right
edge and delta.y to the selected top or bottom edge, keeping the opposite edges
fixed; corners combine the two axes. Calculate from the initial basis, not
accumulated requested rectangles.

Respect minimum/maximum native and application extents, resizability,
maximized/fullscreen state, platform restrictions and
representability/resource limits. Clamp the moving edge and preserve the
stationary edge or corner wherever representable. Report actual
platform-imposed deviations rather than compensating in content geometry.

### Progression and terminal behavior

**INV-424-OBSERVED-GEOMETRY / FORBID-424-002.** Requested geometry is not proof of
applied geometry or atomic position/extent application. The platform may delay,
constrain, reject or modify requests. Preserve enough identity and ordering evidence
to distinguish actual observations and causal settlement; do not treat an unrelated
delayed observation as confirmation. On refusal or constraint, actual observed
geometry remains the ordinary admission basis. Earlier requests or unsent intent must
not overwrite a later authorized geometry operation. Qualify causal ordering or a
settlement boundary before admitting a conflicting successor; if the platform cannot
exclude a late effect of an unresolved issued request, the conflicting successor
operation is unavailable until safe. A local sequence number, expiry, no-op or
request return alone is not a native ordering guarantee. Such refusal must not block
ordinary frames, unrelated windows or teardown.

**INV-424-BOUNDED-PROGRESSION.** Keep progression state bounded. Intermediate samples
may coalesce without losing the final qualified release intent. Serialization,
coalescing and pipelining are implementation choices to evaluate for responsiveness,
not requirements selected by this draft. Retirement or expiry does not revoke an
already issued native operation. Unreliable progression terminates without indefinite
waiting, blocking ordinary frames or delaying native destruction.

**INV-424-DIRECT-GEOMETRY-TERMINAL.** Move and Resize are direct native operations,
not transactional widget previews. Release ends active interaction authority and the
final qualified pointer sample determines terminal desired geometry. Authorized
remaining intent can settle only while its destination and basis remain valid; do not
retain capture for settlement. Observations continue through ordinary admission,
without synthetic activation, duplicate terminal delivery or widget commands.

Loss of required authority or basis terminates the operation through its
existing owner: applicable focus loss, capture cancellation, window/domain
retirement, destruction, incompatible window-state transition, invalid pointer
provenance or platform refusal. Discard unsent intent. Already applied
geometry remains; neither release nor forced termination restores the initial
rectangle. Escape does not cancel the committed direct geometry operation;
ordinary Escape handling remains intact, including termination if it causes
actual authority loss.

**REQ-424-HAL128-AMENDMENT.** HAL-128 INV-PC-NATIVE-DIRECT now reconciles
the scoped direct terminal with INV-PC4, INV-PC5, section 10 and INV-GS7 for
this bounded investigation; INV-PC-NATIVE-HANDOFF separately reconciles only
the native transfer under INV-PC3 and INV-PC6. Both are prerequisites to their
respective execution and do not adopt the production profiles. Preserve
ordinary widget Escape, terminal, commit and rollback contracts as specified
there. Qualification of these owner paths and the native operation is still
required.

**INV-424-GEOMETRY-DEPENDENCY / FORBID-424-006.** Do not enroll managed native
geometry progression in HAL-128 §14's geometry-dependent Absolute Drag opt-in.
Expected native position/extent changes do not themselves invalidate a stable
pointer basis. Preserve actual capture, mount, session, window, domain, lifetime
and other interactions' causal watches and HAL-151 focus/domain admission.
HAL-024 E.4 and E.5.3 continue to govern ordinary watched widget and relative
pointer bases. UI Scale is not a desktop movement factor; its changes still
settle ordinary layout/input validity. No global capture, cross-window capture
transfer, pointer warp/relative lock as a desktop-coordinate substitute, or
unqualified native input interception.

A display or density change that invalidates the original coordinate basis
terminates the interaction. Ordinary geometry/density admission continues
under HAL-024. Continuous interaction across incompatible bases needs a
separately qualified rebasing contract.

**INV-424-RETIREMENT.** On Closing, admit no new geometry interaction or request for
that destination. Retire the interaction before native resources are destroyed,
discard unsent terminal intent and do not assume issued operations revoked. Late
observations cannot revive authority, issue requests or affect a replacement window.
HAL-162 teardown does not wait for geometry settlement.

## 5. Geometry admission and presentation

### Ordinary frame and target basis

**INV-424-ORDINARY-FRAME / FORBID-424-004.** Use the existing App frame under
HAL-042. No separate resize loop, recursive frame, additional Layout or
competing scheduler. The dependency order is qualified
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

**INV-424-GEOMETRY-REVISION.** Fresh target output uses one immutable admitted basis:
attachment and surface identity, physical client extent, effective scale, logical
root allocation, finalized layout, scene/fragment dependencies, projection and
compatible configured surface/drawable. Later observations after the geometry cutoff
belong to the next ordinary frame attempt. Reconcile both native resize/scale ingress
paths with this cutoff, including suspended/resumed target preparation; an
incompatible previously prepared target must not be executed under a new basis.
Withhold or reprepare that target through ordinary eligibility and preparation,
without changing another target's basis.

**INV-424-INPUT-COHERENCE.** Ordinary coordinate-dependent input must not use
stale geometry after admission. The active geometry interaction may use its own
qualified native pointer provenance, not stale widget hit geometry. A geometry-
readiness deferral must not lose or indefinitely defer the exact active owner's
qualified release or forced terminal delivery; no ordinary input bypass follows.

**FORBID-424-008.** Existing layout and retained dependency owners determine invalidation.
Preserve reusable clean resources and unaffected mounts; a resize does not itself
require widget identity retirement. No Screen reconstruction, tree replacement,
unconditional cache destruction or global invalidation as a resize mechanism.

### Surface and output coordination

**FORBID-424-007.** WgpuRenderer remains the sole owner of complete surface configuration, using
admitted metrics before acquisition. Geometry progression does not configure
surfaces, acquire drawables or submit GPU work. Preserve HAL-030/030A,
HAL-150, HAL-163, HAL-266/266A, HAL-354 and HAL-403: existing presentation,
projection, surface-qualified scene, target preparation and retained
composition owners. Preserve INV-424-ORDINARY-FRAME. No additional Timeline
advance, independent submission, Core Animation transaction, command buffer,
blocking GPU completion wait, per-window flush or global output barrier.

**INV-424-PRESENTATION-POLICY.** The initial investigation keeps AutoVsync and
desired maximum frame latency 2 through the existing registration and reconfiguration
path. On macOS retain HAL-030A sections 7 and 7.1, including
CAMetalLayer.presentsWithTransaction = true, backend-owned command-buffer
commit/scheduling/drawable presentation and existing native output-batch transaction
settlement (INV-030A-007). The App finisher requests one flush of the current
implicit transaction after original submission, present and frame-epoch maintenance
for a batch with at least one successfully submitted native window output on the
actual Metal backend; none for a batch without successful output. Ordinary and
resumed attempts use the same finisher. Do not temporarily change present mode, queue
depth or swapchain configuration policy for resizing.

**REQ-424-GEOMETRY-PRESENTATION-COORDINATION.** The App owner coordinates geometry
progression with existing target admission and output settlement. Investigate whether
native geometry application and compatible drawable presentation can participate
coherently in the existing Metal transaction contract. Establish ordering, pacing and
overlap from actual platform and comparative evidence. Distinguish native operation,
observed extent, target admission, compatible fresh output and batch settlement.
Position-only changes need not render afresh if output dependencies remain valid.

If the existing mechanisms cannot provide necessary coordination,
report the limitation; explicitly reconcile any required HAL-030/030A
amendment before dependent implementation or adoption.

**INV-424-FRESH-OUTPUT.** Do not submit fresh output with incompatible scene
geometry, projection or drawable extent.

**PRINCIPLE-424-005 / FORBID-424-003.** Do not stretch, translate or scale canonical
content or an incompatible previous complete surface to conceal mismatch. Lawful
retained-resource reuse and damage-aware composition remain permitted.
Zero-area, minimized, lost, outdated or otherwise unavailable targets follow
existing eligibility/recovery; no fabricated positive extent, previous extent
represented as current, or global barrier.

**FORBID-424-010.** The OS may independently display or transform older submitted pixels. Neither
request return, surface configuration, GPU submission, Present nor transaction
flush proves physical pixel coherence or scanout synchronization. Output
settlement is not native request acknowledgment. Serialization and successful
ordinary rendering alone do not qualify displayed stability.

## 6. Platform capability boundary

**REQ-424-CAPABILITY.** The adapter establishes actual native operations and qualified facts,
including stable pointer provenance, coordinate conversion, observed
movement/extent, anchoring, constraints, native commands and causal settlement
(including refusal, no-op and finite failure handling). The App owner
qualifies progression and geometry-output coordination with existing
target/output owners. Establish each applicable capability by its own witness:

| Capability | Required actual evidence |
| --- | --- |
| Custom chrome | Native window with retained decorations and ordinary content. |
| Native move / native resize delegation | Successful initiation, native progression and actual terminal handling of each ordinary platform operation. |
| Stable pointer provenance | Qualified displacement while the native origin changes. |
| Managed move / managed resize | Real authorized position / extent requests produce their respective native effects. |
| Anchored resize | Observed opposite edge or corner under actual constraints. |
| Geometry observation and settlement | Distinct requested/observed values; causal settlement including refusal, no-op, late observations and finite failure. |
| Geometry-output coordination | Actual mechanism, ordering and limits under REQ-424-GEOMETRY-PRESENTATION-COORDINATION. |
| Native window commands | Actual native operations and applicable state transitions. |

**FORBID-424-009.** Qualify custom chrome, native move/resize delegation and framework-managed
movement/resizing independently. Unsupported operations and missing guarantees
are explicit results. An unsupported framework-managed operation must not
silently fall back to native resizing during qualification. A platform that
supports custom chrome but lacks reliable managed positioning can still
support custom chrome. No platform-specific support follows from this draft.
**FORBID-424-011.** Keep platform-specific geometry and compositor behavior out of ordinary
widget, layout and application-content implementations.
### Initial native investigation disposition (informative, 2026-12-19)

On the actual macOS host, the exact registry winit 0.30.12 borderless,
resizable probe moved from a delivered native primary Down and resized via
ordinary OS outer edges. Observed right, bottom, corner, left and top
operations preserved their sampled opposite anchors. The native custom-region
drag-resize API remains unsupported. Native outer-edge operations are the
platform's existing non-content operations, not retained resize-region gesture
admissions; preserve their ordinary native policy. The probe does not qualify
retained-region handoff after Halcyon's deferred input and threshold routing.
The implementation must qualify that original event and actual terminal under
HAL-128 INV-PC-NATIVE-HANDOFF, not call an unrelated current native event.

The ordinary native comparison prerequisite observed two fixed-reference
width deviations of two capture pixels in actual display-space resize crops.
Capture request midpoint spacing was about 35 ms on a reported 144 Hz mode;
continuous one-pixel and temporal acceptance remain unresolved. These are
capability and measurement-feasibility results, not B/C results or adoption
evidence. The private evidence receipt is
`.codex/evidence/window-geometry-hal424-20261219/result.md`.

## 7. Comparative investigation

### Configurations and controls

| Configuration | Chrome | Interactive move and resize |
| --- | --- | --- |
| A | Native | Native |
| B | Framework-rendered | Native |
| C | Framework-rendered | Framework-managed |

A establishes the baseline, B isolates chrome and C evaluates managed progression.
These are controlled investigation configurations, not competing production
architectures, feature switches or shadow runtime paths. Qualify the actual B native
operation independently for both move and resize before using it as a control. In the
audited source native builds select registry winit 0.30.12 (`Cargo.toml` 53–54), not
the vendored WASM path. The current native adapter does not implement these
delegations; the repository's winit reference copy reports macOS `drag_resize_window`
unsupported (`vendor/winit-0.30.12/src/platform_impl/macos/window_delegate.rs`,
1164–1175). Qualify the actual connected native backend; this reference is not proof
of its behavior. Without a legal, equivalent B for an operation, the A/C comparison
can show a combined effect only, not isolate managed progression or pass its
comparative production criterion. Separate custom-chrome qualification remains
possible.

Use equivalent application content, canonical constraints, fixed references,
renderer/backend, presentation policy, App UI Scale, device density, refresh
conditions and initial client extent. Compare equivalent content-relative
regions despite different outer decorations. Record necessary platform
differences; do not alter unrelated rendering, layout, styling or pacing to
favor one configuration. Predeclare comparable trajectory/velocity bins,
repetitions, observation accuracy, run ordering (interleave or control drift),
summary statistics and uncertainty before collecting acceptance data. Preserve
per-configuration, per-operation and per-condition results; do not pool unlike
conditions or choose favorable segments after observation.

Use ordinary retained content with fixed-width/height controls, stable text,
repeated fixed-spacing rows, fixed rectangles, references anchored to
stationary edges, legitimately expanding content and clipped content. No
special reference scaling or paint correction.

Exercise expansion/contraction on both axes, all edges/corners, slow and fast
continuous resize, reversals, minimum/maximum extent, release, applicable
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

For a reference with unchanged logical extent and effective target scale, expected
physical extent is logical extent * E, accounting for lawful rasterization and
rounding. Report expected dimensions, observed minima/maxima, maximum absolute
deviation, temporal variation, anchor displacement, uncertainty, frequency and
duration beyond tolerance and cumulative duration of visible deformation for each
fixed reference and observed sequence. Use one physical pixel tolerance for fixed
dimensions and anchored positions where observation precision permits. Distinguish
amplitude, frequency and duration; a smaller maximum alone is insufficient. For
movement, separately measure native position tracking error against qualified pointer
displacement, visible positional error/jitter, stalls and final position; do not call
motion or legitimate layout change deformation. Use time-weighted duration and
matched trajectory ranges when sample rates vary. An observation unable to resolve
the required tolerance or actual displayed quantity is inconclusive, not a pass.
Native window capture or internal GPU output must not be substituted for an
observation of displayed deformation if it excludes the relevant compositor
transformation.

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

Qualify each applicable capability in §6, with the following owner-specific
acceptance scenarios. Evidence from a single capability is not evidence for
another.

- An actual native window displays ordinary retained custom chrome and content
  with correct allocation, stable unaffected chrome across Screen navigation,
  current domain appearance, exclusive region arbitration and modal shielding.
  Supported window commands use their existing owners. Native-default
  applications and ordinary lifecycle/failed admission behavior remain
  unchanged (INV-424-CHROME-EXPLICIT, INV-424-CHROME-RETAINED,
  INV-424-CHROME-ATTACHMENT, INV-424-CHROME-LAYOUT,
  INV-424-WINDOW-COMMAND-OWNER, INV-424-REGION-EXCLUSIVE).
- Actual managed movement and supported edge/corner resizing follow qualified
  input with stable pointer basis, opposite-edge anchoring and correct
  minimum/maximum constraints. Requested and observed geometry remain
  distinct. Bounded progression preserves final qualified intent, handles
  unreliable settlement without blocking, and prevents prior requests from
  overwriting successor operations. Include real no-op/refused/constrained
  requests and delayed prior observations, with an attempted conflicting
  successor (INV-424-GEOMETRY-OWNER, INV-424-STABLE-POINTER-BASIS,
  INV-424-NORMALIZED-NATIVE-GEOMETRY, INV-424-RESIZE-ANCHOR,
  INV-424-OBSERVED-GEOMETRY, INV-424-BOUNDED-PROGRESSION).
  Qualify native delegation separately, including actual handoff and
  terminal retirement (INV-424-DELEGATION-HANDOFF). Exercise a tentative region
  invalidated before commitment (INV-424-PRECOMMIT-REGION).
- Release and forced termination preserve applied geometry without rollback;
  capture and unsent intent retire as specified. Escape has no special
  cancellation semantics in the reconciled direct profile. Closing and late observations
  preserve lifetime boundaries (INV-424-DIRECT-GEOMETRY-TERMINAL,
  INV-424-RETIREMENT). Exercise incompatible display basis and ordinary scale
  admission without contaminating desktop displacement
  (INV-424-GEOMETRY-DEPENDENCY).
- Fresh output uses a compatible admitted target basis and ordinary input uses
  current published geometry. Unrelated windows retain their ownership and
  state. Exercise primary and retained-secondary resize/scale admission,
  late observation at cutoff, deferred terminal input and unavailable target
  recovery (INV-424-GEOMETRY-REVISION, INV-424-FRESH-OUTPUT,
  INV-424-INPUT-COHERENCE, INV-424-MULTIWINDOW). Existing frame and HAL-030A
  presentation policies remain intact (INV-424-ORDINARY-FRAME,
  INV-424-PRESENTATION-POLICY). Establish the actual geometry-output coordination mechanism and limitations
  (REQ-424-GEOMETRY-PRESENTATION-COORDINATION), not only completed frames.

### Comparative acceptance

**REQ-424-COMPARATIVE.** Before collecting acceptance evidence, declare numerical bounds for
deformation frequency, amplitude and duration, pointer-to-geometry and
pointer-to-visible-output latency, stalls, terminal settlement and
steady-state cadence regression, and movement tracking error/jitter. Define the
material improvement criterion and uncertainty treatment before the comparison.
Justify them against actual display
conditions, measurement precision and responsiveness objective; do not choose
them retrospectively.

Recommend managed resizing for production only if C materially improves
displayed stability over A and has an independently measurable advantage over
B under those bounds. Require coherent fresh output, correct final settlement,
acceptable responsiveness, preserved interaction/lifecycle/layout/presentation
invariants and no material steady-state regression. Improvement from chrome
alone does not qualify managed progression. Exceeding latency, stall or
regression bounds fails comparative acceptance. Do not weaken the criteria to
conceal a negative result. Report movement independently under the corresponding
matched configurations, tracking, responsiveness and settlement bounds. A
movement improvement claim requires its own measurable advantage; a resize
improvement cannot prove it. If B or necessary displayed measurements are
unavailable, record the affected comparative conclusion as inconclusive, not
accepted.

Architectural validity, implementation, platform support, displayed
improvement and suitability for production are separate conclusions. Establish
exact additive APIs against current native creation, attachment, interaction
and admission seams before adoption. Any required binding owner-contract
change must be explicitly reconciled before dependent execution or adoption,
not deferred to implementation. In particular REQ-424-HAL128-AMENDMENT and
any independently established delegation or HAL-030/030A coordination change
are prerequisites to their affected profiles. No constitutional amendment is
proposed here.

Docking, cross-window widget migration or drag-and-drop, placement
persistence, a new application state framework, mandatory custom chrome,
universal platform parity and guaranteed physical scanout synchronization
remain outside this draft. These exclusions do not weaken the stated consumer
outcome or its acceptance criteria. No existing functionality is retired or replaced.
