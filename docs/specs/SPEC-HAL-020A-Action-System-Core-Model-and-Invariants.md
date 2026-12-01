# SPEC-HAL-020A: Action System Core Model and Invariants

**Status:** Design / Binding
**Layer:** Core interaction model (engine + widgets)
**Scope:** Action identity, definition, exposure, core state, invariants (NO dispatch, NO bindings, NO OS)
**Depends on:** SPEC-HAL-038 (focus/input routing baseline), SPEC-HAL-127/137 (overlay boundaries, where relevant)
**Constrains:** `src/core/*` action registry/resolution types, widget action exposure API surface

---

## SECTION A — Problem Statement

Halcyon needs a single, uniform “action” abstraction to represent intent that can be:

* exposed by any widget/screen/app
* queried without side effects
* resolved and executed by higher layers
* bound to inputs later (keyboard/mouse/etc.)
* used by command palette / menus / contextual hotkeys / accessibility tooling

This SPEC defines what an action *is*, how it is identified, and what invariants the entire system must obey.

This SPEC does **not** define:

* contextual resolution order
* dispatch routing
* key bindings / input mapping
* execution lifecycle / async / cancellation
* OS integration

Those belong to SPEC-HAL-020B/C/D.

---

## SECTION B — Definitions

### B.1 Action

An **Action** is a named intent with stable identity and optional parameters, exposed by a scope, resolvable to a concrete target, and executable under explicit rules.

### B.2 ActionId

A stable identifier for an action definition.

### B.3 ActionInstance

A concrete “invocation form” of an action with parameters (if any).

### B.4 ActionScope

A node in the exposure graph that can expose actions (Widget, Overlay, Screen, App).

### B.5 ActionProvider

A source that can enumerate actions for a scope without performing work.

### B.6 ActionState

A pure classification of whether an action is currently available (enabled/disabled/hidden) and why.

---

## SECTION C — Core Data Model

### C.1 Action Identity

**INV-ACT-ID-1**
Every action MUST have a stable `ActionId` that does not depend on runtime allocation, widget instance addresses, or ephemeral widget tree NodeIds.

**INV-ACT-ID-2**
`ActionId` MUST be stable across frames.

**INV-ACT-ID-3**
Two different semantic actions MUST NOT share the same `ActionId`.

**INV-ACT-ID-4**
The same semantic action exposed by multiple scopes MUST still use the same `ActionId` (identity is semantic, not per-instance).

The canonical representation is the existing `ActionId(pub u64)`.
Explicit stable allocation, typed request signatures and collision
admission follow the dated completion clauses below.

### C.2 Action Definition

A definition is static metadata:

* canonical name (string)
* optional human label (string)
* optional group/category (string)
* parameter schema (optional)
* optional default chord suggestions (non-binding hint only)

**INV-ACT-DEF-1**
Action definitions MUST be side-effect free and cheap to copy/clone.

**INV-ACT-DEF-2**
Action definitions MUST NOT capture closures to arbitrary runtime objects (no hidden allocations).

### C.3 ActionInstance (Parameterization)

**INV-ACT-PARAM-1**
If an action supports parameters, the parameter payload MUST be explicitly represented and serializable (no hidden closure capture).

**INV-ACT-PARAM-2**
Equal checked arguments and ActionId identify the same request form,
not necessarily the same provider-qualified invocation or subject.

### C.4 Action State

Action state is pure availability:

```rust
pub enum ActionAvailability {
    Enabled,
    Disabled { reason: Option<String> },
    Hidden,
}
```

**INV-ACT-STATE-1**
Action availability MUST be computable without triggering UI tree rebuild, layout, paint, or side effects.

**INV-ACT-STATE-2**
If an action is `Hidden`, it MUST behave as nonexistent for discovery surfaces (palette/menus), unless a debugging surface explicitly requests hidden actions.

**INV-ACT-STATE-3**
If an action is `Disabled`, it MAY be listed, but execution MUST be rejected.

---

## SECTION D — Action Exposure Model

### D.1 Exposure Surfaces

Supported scopes (core model only; resolution rules in 020B):

* Widget scope (a widget instance)
* Overlay scope (top overlay or overlay stack root)
* Screen scope (current screen)
* App scope (global)

**INV-ACT-EXP-1**
Any scope MAY expose actions.

**INV-ACT-EXP-2**
Exposing actions MUST be observational only: enumeration MUST NOT mutate state.

**INV-ACT-EXP-3**
Action exposure MUST be incremental and cheap (no scanning entire widget tree unless explicitly requested by a higher layer).

### D.2 Provider Interface

**INV-ACT-PROV-1**
Providers MUST support enumerating action definitions and querying availability separately from execution.

**INV-ACT-PROV-2**
Providers MUST be usable without heap allocations in the hot path (zero-cost goal). SmallVec/stack buffers allowed; avoid `Vec` churn.

---

## SECTION E — Execution Separation

Execution exists, but is not defined here; only separation invariants are.

**INV-ACT-SEP-1**
Action enumeration MUST NOT execute actions.

**INV-ACT-SEP-2**
Action availability queries MUST NOT execute actions.

**INV-ACT-SEP-3**
Execution MUST be an explicit operation initiated by a dispatcher (defined in 020B/020D).

---

## SECTION F — Zero-Cost / Performance Invariants

**INV-ACT-PERF-1**
Enumerating actions for the currently focused scope MUST be O(k) where k is number of actions exposed by that scope, not the number of widgets in the tree.

**INV-ACT-PERF-2**
Action availability checks for focused scope MUST NOT trigger layout, paint, or widget tree rebuild.

**INV-ACT-PERF-3**
No allocation per keypress is allowed in the steady-state path of “resolve action availability” for the focused scope (small fixed scratch buffers allowed).

---

## SECTION G — Forbidden Behaviors

**FORBID-ACT-CAPTURE-CLOSURE**
Actions MUST NOT be represented as arbitrary closures capturing widget internals.

**FORBID-ACT-IMPLICIT-EXEC**
No action may execute as a side effect of enumeration or availability queries.

**FORBID-ACT-EPHEMERAL-ID**
Action identity MUST NOT be derived from pointer addresses, NodeIds, or frame-local counters.

---

## SECTION H — Minimal API Surface

The dated semantic completion clauses below define the required typed
definition, request, provider and projection surface. The original Any
payload sketch is retired; it is not an alternative public API.

**INV-ACT-API-1**
A widget MUST be able to expose its actions without requiring global registries.

**INV-ACT-API-2**
Global registries MAY exist for indexing/search, but MUST NOT be required for correctness of local behavior.

---

## SECTION I — Acceptance Criteria

SPEC-HAL-020A is satisfied when:

* [ ] Action identity is stable, semantic, and non-ephemeral.
* [ ] Action enumeration and availability are observational and side-effect free.
* [ ] Execution is cleanly separated (no accidental run during query).
* [ ] The model supports exposure from widget/overlay/screen/app scopes.
* [ ] Performance invariants are enforceable in hot paths.

---

## SECTION J — Out of Scope

Explicitly out of scope for 020A:

* contextual resolution ordering and priority (020B)
* key/chord mapping and binding tables (020C)
* execution, lifecycle, async, cancellations, scope teardown (020D)
* OS accelerator integration, windowing hooks (later SPEC)


## Semantic completion: definition, provider and projection — 2026-12-01

**Status: Adopted / Binding design; implementation open.**

### 1. Definition and identity

Keep ActionId(pub u64) and established assigned values. IDs are explicitly
allocated semantic keys, not computed from labels, runtime pointers, NodeIds,
hashes or current subjects. The older hash recommendation in C.1 and the
illustrative identity in HAL-020 are superseded.

A definition declares a canonical name, ordinary label, description,
category, optional icon, and an immutable request signature. A signature
declares one parameter type and, for a non-unit type, an explicit stable
schema identity/version. The definition contains no live enabled, checked,
selected, focused, current-target or model state. Availability is never
stored as an authoritative flag keyed solely by ActionId.

ActionRegistry remains the application's definition index and owner of its
existing BindingRegistry. A local provider may supply its typed definition
without requiring a second manually registered app handler. Index the same
definition through the existing registry when needed for binding/discovery.
Repeated compatible registration is idempotent. Reject incompatible
definitions and collisions with actual reserved owners before mutation.
Stable registration/search order has no duplicate identity entries.

Retain the public Action struct-literal construction and ordinary
registration of existing app handlers. Normalize genuine legacy Global
actions as unit-parameter app-owned definitions. The old ActionScope
classification is not a live scope identity. A legacy Screen/Widget record
is not an app executor merely because it has a handler field. Metadata-only
entries must not be presented as working commands. Preserve real local
component execution while enrolling the actual provider.

Keep existing registration and lookup capabilities. Use one canonical
definition/index authority for legacy and managed entries. Existing raw
writable actions/list/shortcut_map fields cannot be independent admission
or mutation authorities; encapsulate those fields as necessary and migrate
actual direct readers to checked registration/query methods. Legacy
enumeration and search of genuine legacy definitions remain available.
Document any source-level collection-access migration explicitly. Do not
manufacture a no-op handler or a second registry for a managed definition.

### 2. Request typing

An action key binds its stable ActionId to one concrete Rust parameter type.
Use a typed key and typed construction/registration/exposure adapters, with
unit () for parameterless actions. A parameterized request owns its immutable
typed data; it is not an arbitrary captured closure, dynamically interpreted
string, or reference into a widget or model. Non-unit parameters support
serialization and checked deserialization under their declared schema,
using the existing serde dependency. Erasure at a heterogeneous framework
boundary is private and checked against the registered type and schema.
A mismatched or malformed payload is rejected before resolution/execution.
The public typed route must not require consumer downcasts or JSON
construction for ordinary calls. No serialization or heap allocation is
required for the ordinary unit request path.

Keep the request arguments distinct from the invocation subject. A provider
may offer a deterministic default request instance for ID-only exposure
(e.g. shortcut or palette) in its qualified context. The default must be
explicitly defined by the operation contract. Absence of such a default
makes that ID-only exposure unavailable; never fabricate parameters.
An explicit typed request is not replaced by a newly computed default.
Equality of ActionId and arguments does not imply equality of invocation
when subjects or providers differ; this qualifies INV-ACT-PARAM-2.
Runtime owner, mount and context qualifications are not serialized into
portable action arguments or accepted back as live credentials.

### 3. Provider interface and state

The provider belongs to the actual existing operation owner: app, screen,
overlay or concrete mounted widget/component. Local providers expose their
definitions and evaluate qualified requests observationally. Default
provider hooks expose nothing; existing widgets/screens need not implement
actions to retain their behavior. Providers do not transfer their mutable
object, tree borrow or business state to a presentation.

For a qualified request, evaluation yields either Absent, or a present
operation with the following independent facts:

- Availability: Enabled, Disabled with an optional owned reason, or Hidden.
- Mark: None (not checkable), Off, On, or Mixed. Mark is a truthful
  projection of the owner's existing toggle/mode/selection state, not an
  execution toggle. A radio/check visual or group does not define meaning.
- Effective descriptive metadata: definition defaults with explicit
  owner-supplied contextual label/description/icon overrides where needed.
- The owner-qualified subject and immutable request instance resolved under
  HAL-020B.

Disabled and Hidden are refusals of an exposed operation, not Absent.
Hidden is omitted from ordinary discovery and cannot be invoked through
a cached presentation. Disabled remains non-executable even when shown.
An enabled checkable action does not imply On; a marked action does not
imply enabled. No host may infer operation success from mark, hover, press,
focus, capture, or the absence of an error.

Subject data belongs to the provider. It may be a typed domain object key,
an ordered/immutable set of such keys, or the provider's own concrete
component identity. The type and qualification belong to the operation
contract. A numeric row position or label is not a domain identity.
Keep the actual owner-defined target-set semantics; do not reduce a set
to the first item, current visible subset or newly focused item.

### 4. Enrolled exposure and publication

An exposure is an explicit application/engine-owned relation between a
presentation instance and an action request/target-selection policy.
Use external enrollment keyed by the actual concrete mount for widgets,
or by the existing host/model item identity and its lifetime for menus.
Widgets receive presentation values and emit ordinary activation intents;
they do not store application references, arbitrary model-access closures
or mutable action definitions. Use HAL-207's scoped companion amendment.

The existing AppRoot owns admission and the derived exposure index, in
the same domain/lifetime boundary as its consumers. This is projection
bookkeeping, not an alternative store of action or model state. Index
only enrolled exposures and currently relevant providers; no whole-tree
action scan. Provider discovery traverses the actual eligible scope path
or explicitly enrolled provider identity. Registration/unregistration
and subscription retirement occur through existing owner lifecycle.

An owner whose command facts change publishes one explicit action
invalidation for its affected owner scope (or narrower action IDs) at the
existing mutation/settlement boundary. Framework-managed provider
availability, focus/capture, domain, overlay, registration, binding and
lifetime changes invalidate the affected projections from their actual
owners. An application does not send one enabled update per bound widget.
All affected exposures are evaluated before the next admitted input
using them and before the next frame projection. Within that publication
boundary, exposures with the same qualified provider, subject, arguments
and dependencies share one evaluation and coherent immutable semantic
facts. Per-presentation geometry, labels and local gates may differ.

Keep explicit owner invalidation coarse enough to publish once for a
coherent model mutation, fine enough to avoid unrelated scanning. Derived
snapshots are valid only until a relevant owner/context/binding revision
changes. Cached facts never authorize execution; HAL-020D requires a fresh
evaluation. Do not poll all definitions/providers every frame or use
paint/layout to query or mutate a model. Do not introduce global FRP,
worker, timer, always-dirty action loop or another scheduler. Apply actual
changed projections through existing availability and dirty/host paths;
equal projection produces no dirty work. Initial enrollment and changed
structure/metrics may allocate; the settled idle path produces no action
wake, layout, paint or rebuilding demand.

A presentation's effective enabled value is the conjunction of Enabled
operation availability and the current lawful local interaction gate.
A presentation may further restrict availability but may never override
owner refusal. A bound control does not receive a second independently
writable semantic enabled or checked authority. Its concrete effective
availability is published through the existing atomic availability owner,
including cancellation before state change. A change to a local gate,
provider, subject, arguments, or enabled eligibility retires a pending
activation when required by HAL-020B; later re-enable does not revive it.
Cosmetic metadata changes alone do not retire a still-qualified gesture.
Presentation subscriptions disappear with their actual concrete mount or
host item/session; replacing a widget in the same NodeId does not keep
an old subscription or activation alive.

These clauses extend C.2/C.4/D and replace the illustrative Any payload
in H. HAL-020B owns target resolution and HAL-020D owns execution; this
document grants neither a mutation callback nor new input authority.

### 5. Publication ordering and consistency

Definition registration/index mutation belongs to the existing legal
owner lifecycle, before discovery. Observational enumeration cannot
lazily register definitions. Shared evaluation requires the same
concrete provider, qualified subject, checked argument instance and
relevant dependency revisions. Equality is defined by the declared
request type; a hash alone is not authority. Distinguish shared
semantic facts from presentation-local gates.

Settle owner invalidations before subsequent dependent input and frame
projection through the existing mutation/settlement boundary. Earlier
operations in one batch can affect later requests. Coalescing identical
final presentation values must not erase a real intervening eligibility
retirement: disabled-then-enabled or retargeted-then-restored armed
interactions remain retired. Retain the actual qualified activation
identity, not a second model history. No additional frame phase.
