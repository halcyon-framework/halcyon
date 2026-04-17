# SPEC-HAL-231: Application Navigation Guard and Resolution Override

**Subtitle:** Pre-Execution Gate for Navigation Intents (Scenario-Owned Rules)
**Status:** Draft (Binding upon adoption)
**Layer:** Application Semantics / Navigation Policy Seam
**Audience:** NavigationHost, App layer, any navigation projection or command source
**Depends On:** SPEC-HAL-002, SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-220
**Explicit Non-Dependencies:** Hierarchy (SPEC-HAL-230), Selection models, Focus, Widgets, Rendering, Layout

---

## 0. Purpose

Define a single, explicit seam where the application may allow, deny, or override navigation execution, including Back/Forward restrictions, without contaminating NavigationHost with scenario rules.

This SPEC answers only:

"May this resolved navigation transition execute right now, under application rules?"

---

## 1. Binding Definitions (Frozen)

### NavigationIntent

An explicit request to navigate (including Back/Forward). Produced by projections/commands; never inferred.

### Resolution

The deterministic candidate transition computed by NavigationHost from current navigation state + intent.

### Guard

An application-owned decision function consulted before executing a resolved transition.

---

## 2. Authority Boundaries

### INV-NG-231-01: NavigationHost Owns Mechanics, Not Permission

NavigationHost MUST:
- own navigation state and deterministic resolution,
- compute candidate transitions from intents,
- execute transitions only when allowed.

NavigationHost MUST NOT:
- decide allow/deny based on application semantics,
- embed scenario rules (wizard locks, irreversible steps, security boundaries, expiry),
- infer "back should be blocked" heuristically.

---

### INV-NG-231-02: Application Owns Scenario Rules

All restrictions like "Back is not allowed here" are application rules and MUST be decided by the application guard, not by NavigationHost.

---

### INV-NG-231-03: Guard Is Consultative, Not Executing

The guard MUST NOT execute navigation or mutate NavigationHost directly. It returns a decision; NavigationHost performs execution.

---

## 3. Guard Contract

The guard is invoked only with fully resolved candidate transitions.

### 3.1 Inputs

The guard MUST receive:
- **intent:** the original NavigationIntent (including Back/Forward)
- **from:** current resolved navigation state (opaque to guard except as data)
- **to:** the candidate resolved target state produced by NavigationHost

The guard MAY also receive an opaque context payload supplied by the application (domain state snapshot, flow state machine token, etc.). This payload is application-defined and outside engine semantics.

### 3.2 Outputs

The guard MUST return exactly one of:
- **Allow**
- **Deny**
- **ReplaceWith(new_intent)** (explicit override)

No other outcomes exist.

---

### INV-NG-231-04: Deny Stops Execution

If the guard returns Deny, NavigationHost MUST NOT execute the transition and MUST NOT mutate navigation state.

---

### INV-NG-231-05: Allow Does Not Bypass Determinism

Allow means "execute the already-resolved candidate." NavigationHost must execute exactly what it resolved.

---

### INV-NG-231-06: ReplaceWith Is Explicit and Re-enters Resolution

ReplaceWith MUST:
- substitute the intent explicitly,
- re-run NavigationHost resolution deterministically,
- re-invoke the guard on the new candidate (same rules),
- terminate with Allow or Deny (guard-controlled).

---

## 4. Invocation Rules

### INV-NG-231-07: Pre-Execution Mandatory

The guard MUST be consulted for every navigation execution, including:
- direct navigation intents,
- Back/Forward,
- programmatic navigation requests.

No execution path may bypass the guard.

---

### INV-NG-231-08: No Implicit Defaults

If no guard is installed, the system MUST behave as if the guard always returns Allow. (The absence of the seam must not silently block navigation.)

---

## 5. Back/Forward Restriction Semantics

Back/Forward restrictions are implemented only by returning Deny (or ReplaceWith) for the corresponding intent/candidate pair.

### INV-NG-231-09: No "Back Disabled" State in NavigationHost

NavigationHost MUST NOT store "back disabled" flags, counters, or special stacks. It exposes history and deterministically resolves Back; the guard may deny execution per scenario.

---

## 6. Failure Semantics

### INV-NG-231-10: Fail Closed vs Fail Open Is Not Engine-Owned

Engine behavior on guard failure (panic/error/unavailable) MUST be explicitly defined by the application integration. The engine MUST NOT invent fallback semantics beyond "no guard installed = Allow".

(If you want "deny on guard failure," that is an application wiring choice, not an engine default.)

---

## 7. Explicit Non-Goals

This SPEC does NOT define:
- permissions/roles/groups
- identity/auth
- UI affordances (disabled buttons)
- breadcrumbs (history projection already defined)
- hierarchy/taxonomy
- wizard frameworks
- auditing/logging

---

## 8. Summary (Binding)

- NavigationHost remains deterministic and policy-free.
- The application owns scenario meaning and may deny Back/Forward (or any transition) at execution time.
- The guard seam is mandatory for all navigation executions and cannot be bypassed.
- ReplaceWith enables explicit redirection without embedding rules into NavigationHost.
