# SPEC-HAL-185: ListView Persistence Scope Law

**Status:** Draft (Binding upon adoption)
**Layer:** State / Temporal Consistency Law
**Scope:** ListView, TreeView projection, any TabularView-backed row-centric component
**Depends on:** SPEC-HAL-179, SPEC-HAL-180, SPEC-HAL-181, SPEC-HAL-182, SPEC-HAL-183, SPEC-HAL-184, SPEC-HAL-158
**Non-Goals:** Storage backend, serialization format, user profiles, sync, migration

---

## 1. Purpose

This SPEC defines what ListView is allowed to persist, when persistence may be applied, and what persistence MUST NOT affect.

Persistence is a temporal authority.
If unconstrained, it breaks invariants by mutating structure at illegal phases or restoring state that violates current configuration.

This SPEC exists to prevent:

* startup geometry jumps,
* focus/selection corruption,
* stale state overriding live configuration,
* time-of-application bugs.

---

## 2. Definition

Persistence is the act of restoring prior user state across lifetimes.

Persistence is:

* input to structural systems,
* never an override of authoritative resolution,
* never applied mid-interaction.

---

## 3. Persistence Authority

**INV-PERSIST-AUTH-1 — ListView Boundary Ownership**

Persistence MAY be owned by ListView at the component boundary.

* TabularSubstrate MUST NOT persist user state.
* Persistence is externalized or injected into ListView as configuration input.

Persistence is policy, not substrate mechanics.

---

## 4. Lawful Persisted State

**INV-PERSIST-ALLOW-1 — Allowed Persistence Set**

ListView MAY persist only:

* column order (by ColumnId)
* preferred column widths (not resolved widths)
* column visibility
* sort mode selection (provider-driven vs comparator-driven)
* active sort key (by ColumnId)

All persisted values MUST be identity-based.

---

**INV-PERSIST-ALLOW-2 — Explicitly Forbidden Persistence**

ListView MUST NOT persist:

* resolved column geometry (x offsets, computed widths)
* row order (unless provider-owned and explicitly external)
* selection state
* focus state
* scroll position
* inline edit state
* widget identity
* virtualization realization state

These states are ephemeral or substrate-governed.

---

## 5. Time-of-Application Law

**INV-PERSIST-TIME-1 — Pre-Layout Application Only**

Persistence MAY be applied only:

* before the first layout pass, or
* during a full structural reconfiguration while no interaction is active

Persistence MUST NOT be applied:

* during pointer capture
* during resize or reorder
* during inline editing
* during scroll dispatch
* mid-frame

---

**INV-PERSIST-TIME-2 — Persistence Is Input, Not Mutation**

Persisted values MUST be applied as configuration inputs, not as direct mutation of live state.

Examples:

* preferred widths → input to column model
* column order → input permutation before resolution

Direct writes to resolved geometry are forbidden.

---

## 6. Constraint Enforcement

**INV-PERSIST-CONSTR-1 — Persistence Must Respect Invariants**

Persisted values MUST be clamped or rejected if they violate:

* minimum column width invariants (SPEC-HAL-180)
* fixed row height model (SPEC-HAL-183)
* column count or identity changes
* forbidden reorder modes

Invalid persisted state MUST be ignored, not "best-effort applied".

---

## 7. Interaction with Layout and Geometry

**INV-PERSIST-GEOM-1 — No Geometry Side Effects**

Persistence MUST NOT:

* trigger additional layout passes beyond the initial resolution
* cause visible geometry jumps after first paint
* override geometry computed by SPEC-HAL-168

If persistence causes visible movement post-layout, the implementation is wrong.

---

## 8. Interaction with Focus and Selection

**INV-PERSIST-FOCUS-1 — Focus Is Not Restored**

Focus MUST NOT be restored from persistence.

* Focus enters via explicit interaction only (SPEC-HAL-184).
* Persisted focus creates invisible, invalid anchors.

**INV-PERSIST-SEL-1 — Selection Is Not Restored**

Selection MUST NOT be restored automatically.

* Selection is contextual and data-dependent.
* Persisting selection violates SPEC-HAL-178 and PM-001.

---

## 9. Failure Isolation

**INV-PERSIST-FAIL-1 — Persistence Is Optional and Failable**

Failure to load or apply persistence MUST:

* NOT block ListView initialization
* NOT corrupt structural state
* NOT partially apply illegal values

Persistence is advisory input, not a dependency.

---

## 10. Forbidden Patterns (Hard Law)

The following are architecturally illegal:

* restoring scroll position
* restoring focus or selection
* writing persisted values into resolved geometry
* applying persistence mid-interaction
* persisting by index instead of identity
* silently coercing illegal persisted values

Any occurrence is an SPEC violation.

---

## 11. Acceptance Criteria

SPEC-HAL-185 is satisfied when:

* only the allowed state set is persisted
* persistence is applied before first layout only
* geometry resolution remains authoritative
* focus/selection are never restored
* invalid persisted data is safely ignored

---

## 12. Strategic Note (Non-Normative)

Persistence is memory.
Memory must not overrule law.
