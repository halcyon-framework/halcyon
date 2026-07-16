# SPEC-HAL-236: Overlay Layer Composition and Hit-Test Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Overlay Composition / Input Routing / Hit-Test Authority
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-002, SPEC-HAL-150, SPEC-HAL-151, SPEC-HAL-228, SPEC-HAL-231, SPEC-HAL-232, SPEC-HAL-235
**Applies To:** Menus, popups, context menus, dropdowns, tooltips, transient overlays, modal layers

---

## 1. Purpose

This SPEC defines overlay layer composition and hit-test authority in Halcyon.

It establishes:
- how overlays are composed relative to base surfaces,
- who owns hit-test decisions when overlays are present,
- how input routing is constrained by overlay presence,
- and how overlay lifetimes interact with navigation and focus.

The goal is to eliminate implicit z-order hacks, widget-local hit-test logic, and compositor-driven heuristics.

---

## 2. Scope

This SPEC governs:
- overlay stacking and ordering
- hit-test ownership and routing
- overlay activation and dismissal
- interaction between overlays and focus domains

This SPEC does not define:
- overlay visuals or animations
- rendering order within a surface
- gesture recognition semantics

---

## 3. Definitions

### Overlay

A transient UI layer rendered above a base surface.

### Overlay Layer

A logical grouping of overlays with a defined priority and scope.

### Hit-Test Authority

The component responsible for determining which entity receives input at a given point.

### Overlay Owner

The surface/context-local lifecycle owner of one overlay stack, identified by a stable `OverlayOwnerId`. It owns the actual overlay records and surfaces but has no authority to make its stack active across an interaction domain.

### OverlayDomainCoordinator

The application-owned domain-wide authority that admits, suspends, dismisses, and identifies the single active overlay stack for each live `InteractionDomainId`. It owns only active-stack bindings; it does not own overlay surfaces, navigation state, or focus targets.

Conceptual shape:

```text
OverlayDomainCoordinator {
    domains: HashMap<InteractionDomainId, OverlayDomainState>,
    owners: HashMap<OverlayOwnerId, RegisteredOverlayOwner>,
}

OverlayDomainState {
    active: Option<ActiveOverlayStackBinding>,
    transition_guard: DomainTransitionGuardState,
}

ActiveOverlayStackBinding {
    owner_id: OverlayOwnerId,
    stack_id: OverlayStackId,
}

RegisteredOverlayOwner {
    interaction_domain_id: InteractionDomainId,
    lifecycle_port: OverlayOwnerLifecyclePort,
}
```

`OverlayDomainCoordinator` owns exactly one transition guard per registered
interaction domain. The guard has one explicit capability form:

```text
begin_domain_transition(domain_id) -> Result<DomainTransitionGuardToken>

activate_guarded(token, owner_id, stack_id) -> Result<()>
deactivate_guarded(token, owner_id, Suspend | Dismiss) -> Result<()>
register_owner_guarded(token, owner_id, lifecycle_port) -> Result<()>
unregister_owner_guarded(token, owner_id) -> Result<()>
unregister_domain_guarded(token) -> Result<()> // consumes token and record
```

A token is single-owner, non-cloneable, and valid only for the domain and guard
generation that issued it. The guarded operations verify the token and never
acquire the guard again. `register_domain` is the bootstrap operation that
atomically creates the domain record and its initially unlocked guard before the
domain accepts overlay work. Ordinary standalone owner registration,
`activate`, `deactivate`, and unregister operations acquire one token internally, call the matching guarded
operation, and release it. Compound root/domain lifecycle transactions acquire
one token explicitly and retain it across every coordinator, router, registry,
focus, and projection-binding mutation in that transaction. There is no
re-entrant or second guard acquisition path.

The `Result` on a guarded operation represents validation/preparation before
externally observed mutation. A compound lifecycle operation validates and
reserves every later guarded unregister/finalization while it still can fail.
After owner preparation commits or another authority is marked non-routable,
the remaining prevalidated guarded operations are non-fallible; no error may be
introduced after the transaction's first irreversible mutation.

`OverlayOwnerLifecyclePort` is a coordinator-held command capability, not owner
storage. It exposes four lifecycle phases and two read operations:

```text
prepare_activate(stack_id) -> Result<PreparedActivation>
commit_activate(PreparedActivation) -> ()
prepare_deactivate(stack_id, Suspend | Dismiss) -> Result<PreparedDeactivation>
commit_deactivate(PreparedDeactivation) -> ()
lifecycle_state() -> Inactive | Prepared(OverlayStackId) | Active(OverlayStackId)
project_active(stack_id) -> OverlayProjection
```

Preparation is fallible and must leave externally observed owner state
unchanged on failure. A successful preparation returns an owner-issued,
single-use token for the exact stack and guarantees that its matching commit is
non-fallible. `OverlayProjection` is a read-only ordered `SurfaceId` projection
of that exact active stack. The port does not transfer ownership of stack
records or surfaces to the coordinator.

`PreparedDeactivation` also carries the opaque SPEC-HAL-235 focus-restoration
tokens owned by every active overlay frame in that stack, ordered top-first.
Preparation validates that the sequence is complete. Commit makes the whole
stack externally inactive; while retaining the same domain transition guard,
the coordinator then submits every carried focus token to `FocusResolver` in
order before publishing binding removal. Token submission is deterministic and
non-fallible: each token restores its lawful predecessor or resolves to no
target. Neither `Suspend` nor `Dismiss` may leave an inactive overlay frame's
focus token live. Reactivating suspended owner-local records allocates new focus
restoration frames/generations.

`Inactive` means externally inactive and may contain owner-local suspended
records; those records have no coordinator binding, projection, hit tests, or
focus. `project_active` is valid only for the exact stack reported as `Active`.

---

## 4. Authority Model

### 4.1 Centralized Hit-Test Authority

### INV-236-A1

Hit-testing is owned by a centralized authority, not by widgets or surfaces.

Widgets may declare:
- hit-test geometry
- interaction eligibility

Widgets must not:
- short-circuit hit-testing
- override routing decisions

---

### 4.2 Domain-Wide Overlay Lifecycle Authority

### INV-236-A3

Every interaction domain that can host overlays has exactly one `OverlayDomainCoordinator` record. A root-local overlay owner must obtain coordinator admission before exposing its first active overlay. Nested overlays owned by the already-admitted stack do not create another binding.

Coordinator operations are explicit and fallible. Deactivation carries one
declared disposition, `Suspend` or `Dismiss`:

- `register_domain(domain_id)` succeeds only for a live `InteractionDomainId` with no existing coordinator record,
- `register_owner(domain_id, owner_id, lifecycle_port)` succeeds only when the domain record is live, the owner ID is absent, and the port confirms no prepared or externally active stack,
- `activate(domain_id, owner_id, stack_id)` succeeds only when the owner is registered in that domain and no different stack is active; under its one acquired token it obtains `PreparedActivation`, stages the binding, commits owner activation, and publishes both atomically,
- `deactivate(domain_id, owner_id, disposition)` succeeds only for the admitted owner; under its one acquired token it obtains `PreparedDeactivation`, stages binding removal, commits the requested owner disposition, submits the prepared focus-restoration sequence top-first, and publishes the inactive owner/binding/focus result atomically,
- `active(domain_id)` returns the sole admitted binding or none for a registered domain and rejects an unknown domain,
- `active_projection(domain_id)` returns the admitted owner's non-fallible `project_active(stack_id)` result or an empty projection when no binding exists,
- `unregister_owner(domain_id, owner_id)` succeeds only when that owner has no admitted, prepared, or active stack,
- `unregister_domain(domain_id)` succeeds only after the admitted binding and registered-owner set are empty and the corresponding `InteractionDomains` domain has entered teardown.

Repeated activation of the already admitted `(owner_id, stack_id)` is an
idempotent success only while the registered owner port confirms the stack
active. All coordinator transitions execute under exactly one acquired domain
transition guard token; guarded operations must not reacquire it.
Hit-test, focus, and frame-projection readers observe either the complete old
state or the complete new state, never the staged midpoint. Preparation failure
leaves the previous binding and owner state authoritative. Once preparation
succeeds, both owner commit and in-memory publication are non-fallible. A
different owner must not activate until the prior owner is confirmed inactive.
Per-owner overlay storage remains local; the coordinator is the cross-owner
arbitration point consumed by hit-test, focus, and multiroot delegation
orchestration.

Prepared owner state is not externally active: it receives no hit-tests, focus,
or visible active-surface publication. It is reachable only through the
single-use token held by the coordinator operation. Activation and deactivation
are atomic to event routing and frame projection.

---

### 4.3 Overlay Supremacy

When an overlay is active, it has exclusive hit-test priority over underlying content within its bounds.

### INV-236-A2

Underlying surfaces must not receive hit-test queries through an active overlay.

There is no "click-through" unless explicitly declared.

---

## 5. Overlay Composition Model

### 5.1 Layer Ordering

Overlay layers are ordered strictly above base surfaces.

Within overlays:
- ordering is explicit
- no implicit z-index inference is allowed

### INV-236-C1

Overlay order must be deterministic and explicitly declared.

---

### 5.2 Single Active Overlay Stack

At any moment:
- there is at most one active overlay stack per interaction domain

Nested overlays are allowed but must belong to the same stack.

The active stack is exactly the binding published by `OverlayDomainCoordinator`; per-owner stack contents or z-order cannot independently declare activity.

---

## 6. Hit-Test Resolution Process

SPEC-HAL-151 pointer capture resolves before this process. Only an uncaptured
pointer/touch event enters centralized hit testing.

Hit-test resolution proceeds in this order:
1. The `OverlayDomainCoordinator`-admitted active stack (top-down)
2. Active surface (if no overlay consumes the event)
3. No target (event ignored)

### INV-236-H1

Hit-testing must stop at the first consuming overlay.

---

## 7. Overlay and Focus Interaction

Overlays establish their own focus domains.

When an overlay becomes active:
- the coordinator admits its stack before focus resolution,
- the central focus resolver receives an explicit request for the overlay focus domain and returns the restoration token owned by that overlay activation frame,
- underlying focus domains are suspended

When an overlay is dismissed:
- the coordinator clears the binding only after the stack is inactive,
- the prepared deactivation submits every dismissed frame's exact restoration token top-first according to SPEC-HAL-235 rules

Nested overlays remain one overlay stack but create nested focus-restoration
frames. Their tokens are consumed strictly top-first. Dismissing an inner frame
must not invalidate the still-live outer frame's token. Deactivating the whole
stack consumes the complete top-first token sequence before the guard is
released.

---

## 8. Input Routing Guarantees

Once hit-testing resolves a target:
- all input for that event is routed exclusively to that target
- no secondary routing or bubbling across layers

### INV-236-R1

Overlay hit-test resolution fully determines input routing.

---

## 9. Navigation Interaction

### 9.1 Overlay During Navigation

Navigation events may:
- request coordinator-owned overlay dismissal/suspension
- invalidate overlay targets
- reassign hit-test authority

Overlay survival across navigation must be explicit.

### INV-236-N1

Overlays must not implicitly persist across navigation transitions.

---

### 9.2 Back Navigation

Back navigation:
- may explicitly request dismissal of the coordinator-admitted active overlay stack before affecting navigation state

Ordering must be deterministic and declared.

---

## 10. Surface Interaction

Overlays are surface-scoped.

### INV-236-S1

An overlay must not receive hit-tests if its owning surface is inactive or terminated.

Surface destruction immediately invalidates all associated overlays.

---

## 11. Failure Handling

If hit-test resolution yields no valid target:
- the input event is ignored
- no fallback target is selected

Silent rerouting is forbidden.

### INV-236-F1

Hit-test failure must be explicit and terminal.

---

## 12. Forbidden Patterns

### INV-236-F2

No widget-local hit-test overrides.

### INV-236-F3

No compositor-driven hit-test heuristics.

### INV-236-F4

No implicit click-through overlays.

### INV-236-F5

No overlay persistence without declared ownership.

### INV-236-F6

No root-local owner may activate or publish an overlay stack without `OverlayDomainCoordinator` admission, and no coordinator may own the stack's surfaces or infer activity from z-order.

---

## 13. Non-Goals

This SPEC does not cover:
- accessibility hit-testing
- gesture arbitration
- pointer capture semantics
- drag-and-drop (see SPEC-HAL-241)

---

## 14. Summary (Normative)

- Overlays have explicit authority
- OverlayDomainCoordinator owns domain-wide active-stack admission
- One coordinator-owned domain transition guard token serializes standalone and compound lifecycle operations without re-acquisition
- Overlay owners retain root/surface-local stack lifecycle and storage
- Registered lifecycle ports provide prepared/non-fallible atomic activation and deactivation
- Hit-testing is centralized
- Overlays supersede surfaces
- Focus and input are strictly scoped
- Implicit behavior is forbidden
