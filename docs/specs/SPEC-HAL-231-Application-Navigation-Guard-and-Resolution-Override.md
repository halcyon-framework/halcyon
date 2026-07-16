# SPEC-HAL-231: Application Navigation Guard and Resolution Override

**Subtitle:** Pre-Execution Gate for Navigation Intents (Scenario-Owned Rules)
**Status:** Draft (Binding upon adoption)
**Layer:** Application Semantics / Navigation Policy Seam
**Audience:** NavigationHost, App layer, any navigation projection or command source
**Depends On:** SPEC-HAL-002, SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-220
**Explicit Non-Dependencies:** Hierarchy (SPEC-HAL-230), Selection models, Focus, Widgets, Rendering, Layout

---

## 0. Purpose

Define a single, explicit seam where the application may allow, deny, or override navigation execution, including structural and history-navigation restrictions, without contaminating NavigationHost with scenario rules.

This SPEC answers only:

"May this resolved navigation transition execute right now, under application rules?"

---

## 1. Binding Definitions (Frozen)

### NavigationIntent

An explicit request to navigate within one identified navigation context, including `NavigateTo`, validated complete-path `NavigatePath`, `NavigateUp`, `HistoryBack`, and `HistoryForward`. Produced by projections/commands; never inferred.

### Resolution

The deterministic candidate transition computed by NavigationHost from the current committed navigation state/history cursor + intent.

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
- **requested_intent:** the initiating NavigationIntent, invariant across the complete replacement chain
- **evaluated_intent:** the current NavigationIntent that produced `to`; initially equal to `requested_intent` and replaced after `ReplaceWith`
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

If the guard returns Deny, NavigationHost MUST NOT execute the transition and MUST NOT mutate committed navigation state, history entries, or the history cursor.

---

### INV-NG-231-05: Allow Does Not Bypass Determinism

Allow means "execute the already-resolved candidate." NavigationHost must execute exactly what it resolved.

---

### INV-NG-231-06: ReplaceWith Is Explicit and Re-enters Resolution

ReplaceWith MUST:
- substitute the intent explicitly,
- re-run NavigationHost resolution deterministically,
- return `Unavailable` or `NoOp` immediately if replacement resolution yields either non-executable outcome,
- otherwise re-invoke the guard with the invariant `requested_intent` and the replacement as `evaluated_intent`,
- terminate with Committed (marked redirected), Denied, Unavailable, or NoOp.

One apply operation permits at most eight total guard evaluations, matching the existing runtime safety cap. If the eighth evaluation returns `ReplaceWith`, the operation terminates as `Denied` with no committed-state, history-entry, or cursor mutation. This bound is recursion protection against a non-terminating guard, not application navigation policy.

History mutation follows only the final accepted replacement intent. Replaced intermediate candidates never enter history or move the cursor.

---

## 4. Invocation Rules

### INV-NG-231-07: Pre-Execution Mandatory

The guard MUST be consulted for every navigation execution, including:
- direct navigation intents,
- NavigateUp and HistoryBack/HistoryForward,
- programmatic navigation requests.

No execution path may bypass the guard.

---

### INV-NG-231-08: No Implicit Defaults

If no guard is installed, the system MUST behave as if the guard always returns Allow. (The absence of the seam must not silently block navigation.)

---

## 5. Structural and History Navigation Restriction Semantics

`NavigateUp`, `HistoryBack`, and `HistoryForward` restrictions are implemented only by returning Deny (or ReplaceWith) for the corresponding intent/candidate pair.

### INV-NG-231-09: No "Back Disabled" State in NavigationHost

NavigationHost MUST NOT store application-policy "back disabled" flags or counters. It owns ordinary root-local history entries/cursor and deterministically derives `can_history_back`, `can_history_forward`, and `can_navigate_up`; the guard may still deny an otherwise available candidate per scenario.

### INV-NG-231-11: Unavailable and NoOp Resolution Are Not Denials

When no adjacent history entry or structural ancestor exists, NavigationHost returns `Unavailable` without invoking the guard and without mutation. When deterministic resolution produces the already-current committed state, it returns `NoOp` under the same rules. Neither outcome has an executable candidate transition to authorize. Controls project derived availability but do not own it.

### INV-NG-231-12: Forward-Branch Mutation Occurs Only on Commit

An ordinary navigation candidate must not truncate the retained forward branch until the guard allows the final candidate. Denial, unavailable traversal, no-op resolution, or replacement-chain intermediates leave history entries and cursor unchanged.

### INV-NG-231-13: Guards Are Context-Local

A NavigationHost guard evaluates transitions only within its owning navigation context. `ReplaceWith` may replace the local navigation intent but must not activate, delegate to, dismiss, or mutate another navigation root. Cross-root priming/delegation belongs to explicit interaction-domain navigation routing under SPEC-HAL-237; NavigationRootRegistry receives only the final explicit root target.

---

## Runtime Migration Note (0.160.0-beta)

The live NavigationHost does not yet expose `Unavailable` or `NoOp`. It resolves a boundary-level legacy `NavigateBack` to unchanged state, invokes the guard, and reports through Allow/Deny/Redirect. Implementing INV-NG-231-11 requires pre-guard outcome classification and an explicit outcome type; it is not satisfied by the current runtime. The live guard also receives only the currently evaluated intent and does not separately expose the initiating `requested_intent` across redirects.

---

## 6. Failure Semantics

### INV-NG-231-10: Fail Closed vs Fail Open Is Not Engine-Owned

Engine behavior on guard execution failure (panic, returned integration error, or guard-service unavailability) MUST be explicitly defined by the application integration. This is distinct from the navigation outcome `Unavailable`. The engine MUST NOT invent fallback semantics beyond "no guard installed = Allow".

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
- The application owns scenario meaning and may deny NavigateUp, HistoryBack/HistoryForward, or any other available transition at execution time.
- History availability and forward-branch mutation remain deterministic NavigationHost mechanics, not application policy.
- Guards are context-local and cannot perform cross-root activation or delegation.
- The guard seam is mandatory for all navigation executions and cannot be bypassed.
- ReplaceWith enables explicit redirection without embedding rules into NavigationHost.
