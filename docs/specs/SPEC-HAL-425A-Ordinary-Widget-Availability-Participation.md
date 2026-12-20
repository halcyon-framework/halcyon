# SPEC-HAL-425A: Ordinary Widget Availability Participation

- **Author:** JC
- **Date:** 2026-12-20
- **Status:** Adopted / Binding - additive enabled-only contract; implementation and qualification pending.
- **Layer:** Ordinary retained widget participation in existing engine-owned availability settlement.
- **Depends on:** HAL-002, HAL-002A, HAL-108 §13.5–6, HAL-128, HAL-328, HAL-354, HAL-406, HAL-407, HAL-425.
- **Amends:** HAL-108 §13.5 participant admission as specified in §2 below. Qualifies existing HAL-128 gesture admission by effective availability; preserves static declarations and arbitration semantics.

## 1. Consumer workflow and inspected baseline

An independently authored drag control owns its local value, its tentative
gesture state and its presentation. It uses ordinary Widget, the actual
EventContext, static Drag declaration, engine gesture agreement and terminal
callbacks. Its host retains a WidgetHandle and must be able to disable its
specific mounted instance during a drag, then enable it again without restoring
the old interaction.

At master e66e9ea26ab5cc5f02c303a3fe04fed48b27fe58, the public checked
WidgetTree request and self-only EventContext request already feed the
HAL-108 §13.5 engine executor. The executor qualifies the concrete mount,
coalesces requests, retires actual interaction state, publishes the effective
value and invalidates paint. No new executor is needed.

In src/core/widget_availability.rs, effective and publish currently admit
only specific concrete built-in controls. WidgetTree's availability_targets
indexes those admitted mounts at installation/replacement. A custom Widget
cannot enroll, even if it has exactly the necessary local enabled state.
This is the public admission gap.

In src/core/event_router.rs, register_candidates_from_declarations currently
does not qualify effective availability before enrollment. A disabled Track
Slider retains its static Drag declaration and hit allocation. This allows
enrollment of a disabled candidate on an original Down. Later winner or
touch-motion availability checks are not equivalent to excluding that
candidate from the original arbitration set. The separate first-contact
touch-scroll enrollment similarly needs the existing availability
qualification. These are common owner defects, not a reason for a widget to
vary its declaration or operate its own GestureRegistry.

## 2. Scope and authority amendment

The HAL-108 §13.5 first paragraph's participant admission is extended by the
following binding provision:

> The §13.5 enabled-only operation also admits an ordinary Widget that
> opts in through the public widget-local enabled state defined in
> HAL-425A. The same executor, request lane, concrete-mount qualification,
> interaction retirement and focus/invalidation rules govern this participant.
> All existing special-purpose and read-only admissions retain their existing
> contracts. HAL-425A introduces no new read-only or protected structural role.

This is an additive change to the set of enabled-only participants; it does not
replace the HAL-108 owner, relax any policy gate or open the closed composite
editor/semantic-presentation roles. HAL-108 §13.6's existing built-in adapter
cases and their local policies remain. HAL-128 static gesture declarations,
gesture arbitration and original press qualification remain controlling, with
§5's effective-eligibility condition. HAL-328's two application interaction
policies remain unchanged.

This contract covers an ordinary custom Widget whose local input and
presentation policies can consume a single effective enabled value and the
existing lifecycle callbacks. Additional specialized owner-role retirement,
read-only editing, discrete activation enrollment, public semantic action
presentation and generic appearance resolution are not adopted by this unit.

## 3. Public contract

The following declarations are exact API design requirements for implementation,
not runnable baseline examples. The type is publicly importable from
halcyon::core::widget alongside Widget and its contexts. It may be defined
inside the existing private widget_availability owner and re-exported.

```rust
pub struct WidgetEnabledState {
    // Private storage.
}

impl WidgetEnabledState {
    pub fn new(enabled: bool) -> Self;
    pub fn is_enabled(&self) -> bool;
}

// Additive, object-safe method on the existing Widget trait:
fn enabled_state(&self) -> Option<&WidgetEnabledState> {
    None
}
```

**INV-425A-STATE.** The state contains one widget-local effective bool, not an
identity, request, token or independent source of truth. No public setter or
mutable storage accessor, Clone, Copy, shared-state constructor or Default is
introduced. Use owned construction and a private Cell<bool> inside the state,
with no public access to the Cell. This allows the existing immutable
availability query to return one scoped state and the existing publication
operation to set that same value without a second public mutable hook or
consumer callback. Only widget_availability's existing publish operation,
which receives the engine's exclusive mutable Widget access, may change that
Cell in mounted use. This is not permission for mutation during Layout,
Paint or any other observation. The Cell is never registered, aliased or
transported independently of the widget. No new synchronization,
reference-counted object or policy cache is introduced.

An implementing Widget stores the state by value, initializes it in
construction and returns a reference to that same field. Some is static
participation for the exact concrete mount; its bool may vary only through
settlement. None opts out. Do not retain a reference, share the field with
another widget, dynamically withdraw Some, replace or reinitialize this field
during mounted use, or mirror enabledness in another effective value. As with
other Widget declarations, an implementation that lies about its local state
violates its contract. The API does not purport to prevent arbitrary custom
Rust code from replacing its own private fields.

Opt-in is independent of gesture declarations, widget type name, focusability,
and appearance. Existing Widget implementors need not opt in or add methods.
The type is ordinary safe Rust storage, not a public capability constructor
for engine authority.

## 4. Owner integration and local obligations

**INV-425A-ENROLL.** Extend the existing effective/publish adapter, preserving
its exact special-purpose built-in cases, including passive Slider
nonadmission and the existing composite/read-only forwarding. An ordinary
opt-in returns effective enabled and no read-only support. Do not add a
consumer-type whitelist. The existing installation, replacement and removal
paths and availability_targets index establish and retire participation as
they do for existing admitted widgets. No second registration, new scan,
public administrative lane or dynamic opt-in is introduced.

Use the existing WidgetTree::request_widget_enabled_handle,
WidgetTree::request_widget_enabled and EventContext::request_enabled (plus
their existing Screen integrations). The existing errors remain controlling.
A request_read_only for an enabled-only participant returns the existing
ReadOnlyUnsupported, with no change. An unadmitted widget remains
UnsupportedWidget. Initial true or false is effective from first mount.
All queueing, equality, scope, validity and selector distinctions remain
exactly HAL-108 §13.5 and HAL-407.

**INV-425A-SETTLE.** A changed request passes through the one existing
HAL-108 §13.5 executor. The old enabled value remains effective throughout
the old-role cancellation callbacks, until the engine revalidates the exact
mount and publishes. Use the existing widget-local state and paint
invalidation; no new callback, Update, scan, replacement, layout effect or
consumer cancellation routine is needed to change the bool. Preserve
ordinary next/None focus recovery, root domain isolation, queue handling,
relative ingress and independent peers. Equivalent and refused requests
remain no-ops under the existing contract.

**INV-425A-LOCAL.** The participant uses is_enabled for its actual local
eligibility, ordinary event effects, and paint-consumed enabled facts.
Disabled ordinary semantic input must not produce a value edit, activation,
new capture or gesture request. Return the ordinary unhandled disposition
where appropriate; the engine's hit testing and propagation are unchanged.
Focusability and keyboard-Capture eligibility reflect the effective value
where the widget supports those capabilities. Static declarations and hit
allocation are not rewritten to implement disable.

The participant consumes ordinary lifecycle callbacks and clears its own
local candidate/interaction state idempotently under HAL-128, using the
appropriate rollback semantics. It must not recreate or manipulate the
engine cancellation, capture, focus, queue, gesture registry or scheduling
authority. Its meaningful domain-value policy and visual feedback remain
its own. If it owns animations, existing Update/Timeline rules govern their
cleanup. A late raw release can still follow ordinary hit routing: it
must not restore or complete retired local state. Re-enable restores
eligibility only, and the next valid interaction requires a fresh original
press. Any required local behavior beyond these existing callbacks must be
explicitly defined by its actual semantic owner, not manufactured by this
availability operation.

## 5. Original gesture admission

**INV-425A-GESTURE.** At every existing original gesture enrollment path,
including the legacy/shared declaration path, canonical declaration path and
first-contact touch-scroll path, an owner whose admitted effective availability
is disabled MUST be excluded before candidate registration, geometry watch
creation or other enrollment effects. Reuse the same living participation
and effective-availability predicate already used for gesture winner and
touch admission. Preserve existing static declarations, pointer-type
legality, geometry, scope and touch-role qualifications. No per-widget
disabled declaration, new arbitration pass or later-only refusal is a
substitute for the original admission check. The already qualified touch
tap/drag admissions retain their existing behavior.

Unadmitted widgets retain their current eligibility under existing owner
checks. If a widget is re-enabled while an original press that began
while disabled remains active, no candidate is enrolled retroactively.
If disabled after enrollment, the existing owner retirement path is used.
The rest of the original press, including other eligible candidates and
foreign committed capture, is preserved in accordance with HAL-128.
Do not globally end the physical press for a losing disabled candidate.

This restriction is on actual candidate admission, not ordinary event
delivery. The existing local semantic guards and owner-side winner,
capture, focus and hover qualifications remain in force. No blanket new
raw event filter, keyboard activation policy or capture manager is adopted.

## 6. Qualification

**REQ-425A-EXTERNAL.** Compile and use an ordinary application workflow with
public imports only, under REQ-425-EXTERNAL. Implement a small but genuine
non-Button absolute Drag widget, with owned enabled state, value, tentative
and committed local state, static Drag declaration, canonical layout/paint,
and existing context and gesture/capture terminal callbacks. It must mount
through the ordinary public recipe/Screen path, retain a checked handle,
use public handle and self requests, and project effective enabledness
without reproducing any framework interaction machinery.

The same public implementation must participate in the actual mounted
production owner workflow.
An ordinary application or Cargo example target compiled through the public
library contract suffices; use an existing independent consumer workspace
where it is useful. Internal mounted tests may exercise and observe the real
deferred executor and retained output using the same public consumer
implementation. Private test observation is not a consumer API and cannot
substitute for the public application path.
Establish normal consumer usage in the ordinary App, including display and
input when that is required for public runtime qualification; distinguish
deterministic routed-owner evidence from native physical input.

**REQ-425A-LIFETIME.** Exercise, proportionately through the existing
owner and representative independent instances:

- Initially enabled and initially disabled mounts, effective read before
  versus after queued settlement, handle and self requests, equal no-op,
  unsupported/read-only refusal.
- Active committed and tentative gesture disable through the real request
  and deferred cut; preservation of current-dispatch completion and the
  remaining original ordered input. Old-role terminal cleanup, focus and
  hover retirement, consistent first affected paint, unchanged ordinary
  layout and unrelated retained local fragments.
- Re-enable while an old press is held, stale raw release with no domain
  effect, and fresh valid press producing its ordinary result.
- Another actually eligible owner on the original path, including a real
  Track Slider or equivalent existing built-in witness: a disabled static
  declaration cannot enroll or block its peer's legitimate gesture.
  Test the shared disabled first-contact touch-scroll eligibility using
  the actual owner route with an admitted touch-scroll participant.
  Preserve independent capture and candidate-only cancellation where
  applicable.
- Actual stale/wrong-tree handle refusal, genuine replacement/removal and
  preservation of another live participant's state. Do not introduce a
  duplicate test of unaffected generic mount logic: exercise its changed
  public opt-in path and reuse existing applicable proof.

The relevant common owner, request cutoff, candidate admission and retained
invalidation must actually execute; compiling an isolated Widget or a local
bool reducer is not sufficient. Both existing UiInteractionPolicy values
remain supported. Compare the relevant effects and work with the existing
availability path, not dissimilar widget algorithms. No additional frame
scan, loop, layout or unrelated fragment rebuild may follow solely from
this admission. This unit claims parity for the specified availability and
gesture owner guarantees only, not for unrelated discrete activation or
specialized editor roles.

**REQ-425A-COMPAT.** Preserve existing builtin availability/read-only,
protected editor and render contracts, default Widget implementations and
trait-object usability. Run only the focused affected existing owner
guards and new actual consumer/mounted cases, plus relevant ordinary
build/compilation; retain already valid unaffected evidence. Document
construction, stable opt-in, request semantics, ownership and local
responsibilities. The public addition is ordinarily available, with no
feature flag selecting another policy.

## 7. Constitutional consistency

The state is owned by the ordinary WidgetTree-owned widget (A), observed
under existing contexts and changed only at existing deferred settlement
(B), qualified by the current concrete mount (C). Domain values and
requests remain distinct (D). Actual invalidation and immutable scene
production remain under their existing owners (E). Eligibility,
arbitration, cancellation, focus and capture remain engine-owned (F).
No constitutional amendment or new authority follows.
