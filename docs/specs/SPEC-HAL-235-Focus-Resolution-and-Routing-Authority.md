# SPEC-HAL-235: Focus Resolution and Routing Authority

**Status:** Draft (Binding upon adoption)
**Layer:** Input / Focus Authority / Navigation Coordination
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-002, SPEC-HAL-038, SPEC-HAL-150, SPEC-HAL-151, SPEC-HAL-228, SPEC-HAL-231, SPEC-HAL-232
**Applies To:** Keyboard focus, pointer focus, focus traversal, routed input, surface-local focus domains

---

## 1. Purpose

This SPEC defines focus resolution and routing authority within Halcyon.

It establishes:
- who decides where focus goes,
- how focus is scoped,
- how focus moves across surfaces and navigation boundaries,
- and how input is routed once focus is resolved.

The primary goal is to eliminate implicit, widget-driven, or compositor-driven focus behavior and replace it with explicit, authority-based focus resolution.

---

## 2. Scope

This SPEC governs:
- focus ownership
- focus routing
- cross-surface focus transitions
- focus invalidation on navigation or surface termination

This SPEC does not define:
- visual focus indicators
- accessibility semantics
- IME behavior
- text editing rules

---

## 3. Definitions

### Focus Target

A logical endpoint eligible to receive input.

### Focus Domain

A bounded scope, identified by a stable `FocusDomainId`, within which focus may move freely. Every focus domain belongs to exactly one live `InteractionDomainId`.

### Focus Resolver

The authority responsible for selecting the active focus target.

### Focus Route

The path keyboard, text, and explicit focus-directed actions follow after focus resolution. Pointer and touch routing are governed by capture and hit testing, not by the focus route.

---

## 4. Authority Model

### 4.1 Singular Focus Authority

### INV-235-A1

At any moment, there is at most one authoritative focus target per interaction domain. Zero targets is lawful when the domain has no eligible target, loses window focus, or resolution fails.

There is no distributed or shared focus state.

The central Focus Resolver is the authority over the existing `FocusManager` stored in each live `InteractionDomainState`; it must not create a second target store beside that manager. The target `FocusManager` extends its existing focused-target/traversal state with exactly these authority records:

```text
FocusManager {
    focused: Option<TreeWidgetId>,
    focus_domains: HashMap<FocusDomainId, FocusDomainRecord>,
    active_focus_domain: Option<FocusDomainId>,
    restoration_stack: Vec<FocusRestorationFrame>,
    next_restoration_generation: u64,
    ... existing focus-chain, scope, and lifecycle fields
}

FocusDomainRecord {
    interaction_domain_id: InteractionDomainId,
    parent: Option<FocusDomainId>,
    targets: HashMap<TreeWidgetId, FocusTargetRecord>,
}

FocusTargetRecord {
    surface_id: Option<SurfaceId>,
    eligible: bool,
}

FocusRestorationFrame {
    generation: u64,
    activated_domain: FocusDomainId,
    superseded_domain: Option<FocusDomainId>,
}

FocusRestorationToken {
    interaction_domain_id: InteractionDomainId,
    generation: u64,
    activated_domain: FocusDomainId,
    superseded_domain: Option<FocusDomainId>,
}
```

These are fields of the existing per-interaction-domain `FocusManager`, not a
resolver-global or application-owned store. Registration validates that every
record names that manager's `InteractionDomainId`. One `TreeWidgetId` may be
registered in at most one focus domain in that manager at a time, and the
selected target must be an eligible member of `active_focus_domain`. The selected target, active
focus domain, restoration frames, and surface projected from the selected
target therefore come from one authoritative per-domain state.

The resolver exposes one read-only frame projection seam:

```text
focus_projection(interaction_domain_id) -> Result<FocusProjection, UnknownInteractionDomain>

FocusProjection {
    focused_surface: Option<SurfaceId>,
}
```

Every focus target eligible for a projected UI frame must register its owning
surface. `focused_surface` is `Some` only when the authoritative selected target
is live and surface-backed; zero selected targets yields `None`. The read never
selects, repairs, or falls back to another target and cannot mutate focus state.

---

### 4.2 Resolution Authority

Focus resolution is owned by a central focus resolver, not by widgets.

Widgets may:
- declare focus eligibility
- declare traversal relationships

Widgets must not:
- assign focus
- steal focus
- persist focus state independently

### INV-235-A2

Widgets are declarative participants, not focus authorities.

---

### 4.3 Navigation Interaction

Navigation events may:
- invalidate focus
- relocate focus
- restrict focus scope

Focus resolution must occur after navigation decisions, never before.

### INV-235-A3

Navigation state constrains focus, not the other way around.

---

## 5. Focus Domains

### 5.1 Domain Definition

A focus domain is typically associated with:
- a navigation surface
- an overlay
- a modal context

Domains are hierarchical but non-overlapping.

---

### 5.2 Domain Isolation

Focus must not cross domain boundaries implicitly.

### INV-235-D1

Cross-domain focus transitions require explicit authorization.

---

### 5.3 Active Domain

Only one focus domain is active at a time per `InteractionDomainId`. `Interaction channel` is not a second identity or storage scope.

Inactive domains:
- retain declarative structure
- do not receive routed input

---

## 6. Focus Resolution Process

Focus resolution occurs in phases:
1. Determine active focus domain
2. Enumerate eligible focus targets
3. Apply resolution rules (order, priority, constraints)
4. Select one focus target or none
5. Route focus-directed input only when a target was selected

This process is deterministic.

### INV-235-R1

Given identical state, focus resolution must yield identical results.

---

## 7. Input Routing

Once focus is resolved:
- keyboard, text, IME-adjacent commands within this SPEC's scope, and explicit focus-directed actions are routed exclusively to the active focus target,
- bubbling of those events must remain within the selected focus domain and its owning `InteractionDomainId`,
- pointer and touch events first follow SPEC-HAL-151 pointer capture and otherwise SPEC-HAL-236 centralized hit-test resolution; focus must not redirect the event to a different target,
- a pointer/touch target may submit a subsequent explicit focus request, but that request affects later focus-directed input only.

There is no "broadcast" input.

### INV-235-R2

Focus-directed input routing follows focus resolution strictly. Pointer/touch routing follows capture or hit-test authority strictly.

---

## 8. Surface Interaction

### 8.1 Surface Activation

When a surface becomes active:
- its focus domain may become active
- previous domain may be suspended

Focus transfer must be explicit.

---

### 8.2 Surface Termination

When a surface is destroyed:
- any focus target within it is invalidated
- resolver must select a new valid target or none

### INV-235-S1

No focus target may survive surface termination.

---

## 9. Overlay Interaction

Overlays (menus, dialogs, popups):
- establish their own focus domains
- may temporarily supersede underlying domains

Activating an overlay focus domain allocates the next non-reused generation,
pushes one `FocusRestorationFrame`, makes that frame's `activated_domain`
active, and returns the matching opaque `FocusRestorationToken`. Nested overlay
activation pushes another frame; it does not rewrite or invalidate any older
frame. Generation allocation is checked; exhaustion rejects activation without
mutation rather than wrapping or reusing a generation.

A restoration token is current only when it exactly matches the top frame and
that frame's `activated_domain` is still the active focus domain. Dismissing the
top overlay consumes that token once, pops exactly one frame, and restores its
`superseded_domain` only if that domain still exists in the same interaction
domain and has at least one lawful target. After an inner frame is popped, the
unchanged outer frame becomes top/current again, so nested dismissal cannot
invalidate the outer token. An out-of-order, replayed, wrong-domain, or
generation-mismatched token performs no restoration. The resolver then selects
another explicitly authorized target or none only according to the current
domain constraints; it never treats the rejected token as fallback authority.

Destroying a focus domain invalidates its targets and every restoration frame
whose activated or superseded domain names it. If removal affects the active or
top frame, the resolver performs one deterministic constrained resolution
before further focus-directed input. Generations are never reused during the
lifetime of the owning `InteractionDomainState`.

Implicit focus leakage is forbidden.

---

## 10. Failure and Denial

If focus resolution fails:
- no focus is assigned
- focus-directed input is ignored or deferred

Silent fallback to arbitrary targets is forbidden.

### INV-235-F1

Focus failure must be explicit, not masked.

---

## 11. Forbidden Patterns

### INV-235-F2

No widget-driven focus stealing.

### INV-235-F3

No compositor-driven focus heuristics.

### INV-235-F4

No implicit focus inheritance across navigation.

### INV-235-F5

No persistent focus IDs across destroyed surfaces.

---

## 12. Non-Goals

This SPEC does not cover:
- accessibility APIs
- screen readers
- focus visuals
- platform-specific shortcuts

---

## 13. Summary (Normative)

- Focus is centralized
- Resolver state, target-to-surface metadata, active-domain selection, and the LIFO restoration stack are fields of the live interaction domain's existing `FocusManager`
- Resolution is deterministic
- Domains are explicit
- Navigation constrains focus
- Keyboard/text input follows focus; pointer/touch follows capture or hit testing
- Overlay restoration tokens are validated and may resolve to no target
- Widgets declare, never decide
