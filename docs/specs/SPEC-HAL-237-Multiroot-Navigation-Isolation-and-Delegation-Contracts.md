# SPEC-HAL-237: Multiroot Navigation Isolation and Delegation Contracts

**Status:** Draft (Binding upon adoption)
**Layer:** Navigation Authority / Application Orchestration
**Owner:** Core Architecture
**Depends On:** SPEC-HAL-002, SPEC-HAL-151, SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-231, SPEC-HAL-232, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-247
**Applies To:** Multi-pane applications, split views, embedded workflows, inspectors, tool panels, nested navigation contexts

---

## 1. Purpose

This SPEC defines multiroot navigation isolation and delegation in Halcyon.

It formalizes how multiple navigation roots can coexist within a single application, how they are isolated from one another, and how (and when) navigation authority may be delegated across roots.

The objective is to prevent:
- accidental cross-root navigation
- implicit coupling between unrelated UI regions
- global back-stack corruption

---

## 2. Scope

This SPEC governs:
- definition of navigation roots
- isolation guarantees between roots
- explicit delegation contracts
- interaction between roots and focus / overlays

This SPEC does not define:
- surface rendering
- layout composition
- widget-level navigation triggers

---

## 3. Definitions

### Navigation Root

An independent navigation context managing its own NavigationHost, committed navigation state, history entries/cursor, guard configuration, root-local overlay owner, and lifecycle. `Navigation root` and `navigation context` name the same authority boundary.

### Root Domain

The scope within which a navigation root is authoritative.

### Delegation

An explicit handoff of navigation authority from one root to another within the same interaction domain.

### Interaction Domain

The existing per-window `InteractionDomainId` authority defined by SPEC-HAL-151, within which focus, capture, and intent routing are isolated. This SPEC does not introduce a second navigation-channel identity.

A modal surface or nested navigation context remains inside its window's interaction domain and may participate in that domain's delegation stack. It may establish a distinct focus domain under SPEC-HAL-235; a focus domain is not an `InteractionDomainId`. Separate windows have separate interaction domains, and navigation delegation never crosses them.

### NavigationDomainRouter

The application-owned, optional multiroot routing authority instantiated alongside `NavigationRootRegistry`. It owns a map keyed by the existing `InteractionDomainId`; each value contains the root identities associated with that domain, zero or one primed root, and an ordered delegation stack. It is not part of engine-owned `InteractionDomainState` and is not owned by NavigationRootRegistry.

Conceptual shape:

```text
NavigationDomainRouter {
    domains: HashMap<InteractionDomainId, InteractionDomainNavigationState>,
}

InteractionDomainNavigationState {
    roots: HashMap<NavigationRootId, NavigationRootBinding>,
    primed_root: Option<NavigationRootId>,
    delegation_stack: Vec<DelegationFrame>,
}

NavigationRootBinding {
    overlay_owner_id: OverlayOwnerId,
}
```

The application explicitly registers and unregisters each router record in synchronization with `InteractionDomains` and the separate `OverlayDomainCoordinator` record required by SPEC-HAL-236. The router record survives focus changes, screen-to-screen navigation, and ordinary root-local navigation while its interaction domain/window lives. It is destroyed with that domain and is not cross-restart persistence.

### Primed Root

The resident root selected within one interaction domain to receive unscoped navigation commands when no delegated override exists.

### Delegation Stack

An ordered stack, local to one interaction domain, of explicit source-to-target delegation frames. Its top target temporarily supersedes the primed root as the effective recipient of unscoped navigation commands. Delegation does not merge histories or navigation state.

---

## 4. Root Isolation Model

### 4.1 Independent State

Each navigation root owns:
- its own NavigationHost
- its own navigation path
- its own navigation history entries and cursor
- its own guard configuration

### INV-237-A1

Navigation state must not be shared across roots.

---

### 4.2 No Implicit Cross-Root Effects

Navigation events in one root must not:
- modify another root's state
- trigger surface changes in another root
- affect another root's history

### INV-237-A2

A context-local `NavigationIntent` never crosses a root boundary. Changing which root holds effective command authority requires explicit delegation, and delegation never transfers or traverses navigation state/history between roots.

---

## 5. Root Identification

Each navigation root must have:
- a stable root identifier
- a stable `InteractionDomainId`
- a stable `OverlayOwnerId` for its root-local overlay stack
- a well-defined ownership boundary

Root identity, interaction-domain membership, and root-to-overlay-owner binding must be explicitly registered and durable for the lifetime of the root. `NavigationDomainRouter` stores the `OverlayOwnerId` as routing metadata only; ownership of the overlay stack and its lifecycle port remains root-local under SPEC-HAL-236. A live root belongs to exactly one per-window interaction domain. Moving a context to another window/domain creates a new root registration; live roots are not silently rehomed. Sharing semantic application data across roots does not make those roots one navigation authority.

In a multiroot composition, application lifecycle orchestration treats registry creation and router association as one root-admission transaction:

1. call `OverlayDomainCoordinator::begin_domain_transition(interaction_domain_id)` exactly once; failure returns without mutation,
2. under that token validate that `InteractionDomains` and the coordinator record are live and that the root ID is absent from both `NavigationDomainRouter` and `NavigationRootRegistry`, then call a fallible `NavigationRootRegistry::create_root` that rejects duplicate IDs before z-band allocation or surface creation and exposes the created root's stable `OverlayOwnerId` plus `OverlayOwnerLifecyclePort`,
3. call `register_owner_guarded(token, owner_id, lifecycle_port)` for the validated domain,
4. associate the created root and its stable `OverlayOwnerId` with the same domain in `NavigationDomainRouter`,
5. if validation, root creation, owner registration, or router association fails, call `unregister_owner_guarded` for any coordinator owner registration already made, destroy any newly created registry root, and release the token before returning failure; otherwise publish the resident/routable root and then release the token.

No public creation path may silently replace an existing root. The root becomes resident/routable only after registry creation, coordinator owner registration, and router association all succeed. Removal follows the single termination transaction in Section 11; no earlier rule may detach routing references before overlay deactivation succeeds. No command may observe a half-registered or half-removed root.

Multiple roots may be resident and rendered in the same window or screen. Visual containment, overlap, z-order, or layout nesting does not establish navigation ancestry or delegation.

Simultaneous projection testimony is governed by the ScreenHost's explicit record in `FrameProjectionBindingRegistry` under SPEC-HAL-248. That binding names every represented root and its testimony order; runtime glue pulls each named root independently and publishes one atomic `NavigationFrameProjection`. It does not control actual surface visibility or z-order, which remain `SurfaceStack` authority. NavigationRootRegistry does not choose the projection set/order, and repeated per-root writes to ScreenHost are forbidden.

---

## 6. Interaction-Domain Priming and Effective Command Target

### INV-237-P1: NavigationDomainRouter Owns Explicit Navigation Routing State

For multiroot navigation, the application-owned `NavigationDomainRouter` owns exactly one navigation routing record per registered `InteractionDomainId`. The record owns:

- the map of root identities explicitly associated with that domain to their stable root-local `OverlayOwnerId` values,
- zero or one `primed_root`,
- an ordered delegation stack.

This state survives ordinary focus changes, screen navigation, and context-neutral chrome interaction. It is destroyed only with its interaction domain. It must not be inferred from focus, widget ancestry, visibility, hover, z-order, or compositor state, and it must not be inserted into the closed engine-owned `InteractionDomainState` structure.

Application-global commands first resolve to an existing `InteractionDomainId` through SPEC-HAL-151 `InteractionDomains` window/interaction authority. `NavigationDomainRouter` then resolves the root. Commands without a valid domain are rejected before navigation routing.

### INV-237-P2: Many Roots May Be Live; One Receives an Unscoped Command

Many peer roots may be resident, visible, and able to receive explicitly scoped commands simultaneously. At most one root per interaction domain is the effective target of an unscoped Back/Forward/navigation command:

1. the top delegated target, when a delegation frame exists;
2. otherwise the primed root;
3. otherwise no root, producing an explicit routing-unavailable result without calling NavigationRootRegistry.

No unscoped command may be broadcast or applied to more than one root.

### INV-237-P3: Priming Is an Explicit Application Action

Application composition or a context-owned interaction boundary may issue `PrimeNavigationRoot(interaction_domain_id, root_id)`. `NavigationDomainRouter` validates that the root is registered, resident, and associated with that same domain before mutation. Failure is explicit and leaves routing state unchanged.

While a delegated override exists, the domain's base primed root is retained and cannot be changed. The override remains the effective target until explicitly returned. Explicitly scoped commands may still reach non-suspended peer roots, but do not change domain priming while the delegation stack is non-empty.

### INV-237-P4: Routing Produces an Explicit Registry Target

Every application navigation command in a multiroot composition passes through interaction-domain routing validation:

- a scoped command supplies `(interaction_domain_id, root_id, intent)`,
- an unscoped command supplies `(interaction_domain_id, intent)` and resolves through the effective-root rule,
- invalid domain membership and suspended roots are rejected before execution.

Successful `NavigationDomainRouter` routing produces one explicit `root_id`. NavigationRootRegistry receives only that explicit target and remains an isolation/dispatch authority under SPEC-HAL-247. It does not own priming/delegation state and does not select a target for an unscoped command.

---

## 7. Delegation Contracts

### 7.1 Explicit Delegation Only

Delegation must be:
- explicitly declared
- unidirectional
- bounded in scope

### INV-237-D1

Implicit delegation is forbidden.

---

### 7.2 Delegation Trigger

Delegation may occur only through an explicit `NavigationDomainRouter` operation. Context-local `NavigationIntent`, NavigationHost guards, and NavigationRootRegistry cannot create, pop, or alter delegation frames.

Widgets must not directly delegate navigation authority.

---

### 7.3 Delegation Semantics

Before any overlay mutation, the explicit `NavigationDomainRouter` delegation operation validates the interaction domain, source, target, residency, suspension, and active-chain constraints listed below. It then resolves the source and target roots' registered `OverlayOwnerId` values and coordinates through `OverlayDomainCoordinator::active(interaction_domain_id)` under SPEC-HAL-236:

- no active binding satisfies the precondition,
- a source-owned active binding must be deactivated through `OverlayDomainCoordinator::deactivate` with an explicit `Suspend` or `Dismiss` disposition; the operation must confirm that the source stack is inactive,
- a target-owned active binding may remain active because the target is about to become the effective navigation context,
- a binding owned by any other root rejects delegation.

Validation or coordinator failure leaves the coordinator binding, delegation stack, and both roots' navigation state unchanged. A coordinator deactivation may dismiss or suspend root-local stack contents, but it never transfers them to the target. After a required deactivation succeeds, pushing the already-validated frame is the non-fallible final step of the delegation operation.

Only after that overlay precondition succeeds, `NavigationDomainRouter` commits the already-validated delegation:
- an explicit `(source_root, target_root)` frame is pushed in one interaction domain
- `source_root` is the domain's current effective root
- `target_root` is a registered resident root in the same domain and is neither `source_root` nor any root already present in that domain's active delegation chain
- the source root is suspended from navigation execution for the lifetime of that frame
- the target root becomes the effective recipient of unscoped commands
- no state merging occurs

Delegation is not inheritance.

Nested delegation is represented by additional frames, not by merging hosts or constructing an implicit navigation tree. Returning first validates that a top frame exists and resolves its registered source/target owner bindings before any overlay mutation, then queries `OverlayDomainCoordinator::active(interaction_domain_id)`. No binding satisfies the return precondition; a target-owned binding must be successfully deactivated with an explicit `Suspend` or `Dismiss` disposition; and a binding owned by any other root rejects the return. Only after that precondition succeeds does `NavigationDomainRouter` perform the non-fallible final step of popping exactly one validated frame and restoring its source as the effective context. The domain's base primed root is retained beneath the stack. Any source overlay restoration is a separate explicit `OverlayDomainCoordinator::activate` operation after the pop and is never implied by delegation return.

### INV-237-D2: Return From Context Is Explicit

Leaving a delegated context occurs through an explicit `ReturnFromContext`/delegation-return operation. It is not represented by `HistoryBack`, `HistoryForward`, `NavigateUp`, overlay dismissal, or history-boundary fallthrough.

### INV-237-D3: Scoped Peer Dispatch and Suspended Sources Differ

An unprimed peer root may receive a command explicitly scoped to its root identity. `NavigationDomainRouter` rejects execution targeting a source root suspended by an active delegation frame until that frame is returned. Priming alone does not suspend peers; delegation does.

---

## 8. Structural and History Navigation Rules

`NavigateUp`, `HistoryBack`, and `HistoryForward` are root-local.

### INV-237-B1

A scoped action affects only its explicitly identified non-suspended root. An unscoped action affects only the effective root selected by the delegation stack/primed-root rule.

Cross-root history traversal is forbidden. Delegation changes which independent root receives later commands; it never makes one root's Back/Forward traverse another root's history.

### INV-237-B2: No Boundary Fallthrough

When the effective root cannot move farther backward/forward or upward, the action is unavailable and causes no mutation. It must not automatically:

- dispatch to a parent/source/previously primed root,
- close or dismiss the current context,
- pop a delegation frame,
- search another visible context for available history.

Returning from a delegated context is a separate explicit operation.

---

## 9. Focus and Input Interaction

Navigation routing constrains focus; it does not own focus. Every projected navigation context must have an explicit application binding from its current navigation surface to the corresponding focus domain. Focus, visibility, or widget ancestry must never be used to discover the primed/effective root.

When delegation occurs:

1. `NavigationDomainRouter` validates the interaction domain, source, target, residency, suspension, active chain, and both registered overlay-owner bindings without mutation,
2. application orchestration satisfies the already-validated overlay precondition through the atomic `OverlayDomainCoordinator` protocol in SPEC-HAL-236,
3. `NavigationDomainRouter` performs the non-fallible final push of that already-validated delegation frame,
4. application orchestration submits an explicit activation request naming the target root's bound focus domain to the central focus resolver,
5. the focus resolver remains the sole authority that selects a focus target or none under SPEC-HAL-235.

If focus resolution fails, no focus is assigned. The delegation remains committed, the source remains suspended, and there is no fallback to source focus or another root. Returning from delegation submits the equivalent explicit activation request for the restored source; failure again yields no focus rather than routing leakage.

Peer roots may remain visible with retained declarative focus structure, but only the focus domain selected by the focus resolver receives routed keyboard input. Context-local pointer actions still carry explicit root identity and, when the interaction domain has no delegated override, may explicitly prime a peer before routing subsequent unscoped navigation commands.

This must align with SPEC-HAL-235.

---

## 10. Overlay Interaction

Overlays are scoped to their owning root-local `OverlayOwnerId`, while the application-owned `OverlayDomainCoordinator` under SPEC-HAL-236 publishes at most one active overlay-stack binding across the entire `InteractionDomainId`.

### INV-237-O1

An overlay must not outlive its navigation root. Root-local ownership does not permit peer roots in one interaction domain to expose active overlay stacks concurrently.

Delegation never rebinds an overlay across roots. Source-root overlays remain source-owned and must be explicitly dismissed or suspended through `OverlayDomainCoordinator::deactivate` before the source is suspended. Target-root overlays remain target-owned and may become active only after the source stack is inactive and `OverlayDomainCoordinator::activate` admits them. Retained inactive overlay state receives no hit-tests or focus. Returning from delegation first deactivates a target-owned active binding and does not implicitly recreate or reactivate a dismissed source overlay.

---

## 11. Lifecycle and Termination

When a navigation root is terminated:
- all associated navigation state is discarded
- all associated history entries/cursor are discarded
- all associated overlays are invalidated
- no delegation may occur afterward

Root termination is final.

Root termination is one application lifecycle transaction with this exact order:

1. acquire exactly one `DomainTransitionGuardToken` from `OverlayDomainCoordinator`; acquisition failure returns without mutation,
2. under that token validate and reserve the root's registry residency, router association, owner-port registration, every reverse reference returned by SPEC-HAL-248 `FrameProjectionBindingRegistry::root_consumers`, priming replacement if required, and every delegation-frame unwind required by this section without mutating any of them; validation failure releases the token and leaves the root unchanged,
3. if that root owns the admitted binding, call `deactivate_guarded(token, owner_id, Dismiss)`; preparation failure releases the token and leaves the root resident, routable, fully associated, and non-terminated,
4. after overlay deactivation succeeds, atomically remove/replace every registry-reported frame-projection reference (which advances affected epochs and clears affected ScreenHost views), mark the root non-routable, remove or replace its priming/delegation references, call `unregister_owner_guarded(token, owner_id)`, destroy root-local overlay storage and the registry root, and remove its router association as reserved non-fallible finalization steps,
5. publish termination only after every finalization step completes, then release the one token.

No command may enter after the token is acquired and before step 5. Implementations must validate and reserve every resource needed for non-fallible finalization in step 2; they must not expose a resident-but-detached failure state or reacquire the domain guard inside a coordinator operation.

Destroying an interaction domain requires one explicit application lifecycle operation. It first calls `OverlayDomainCoordinator::begin_domain_transition` exactly once; acquisition failure returns without mutation. Under that token it validates and reserves the complete unwind without mutation, including every binding returned by `FrameProjectionBindingRegistry::domain_consumers`; validation failure releases the token and leaves the domain routable and unchanged. It then deactivates the admitted overlay stack with `deactivate_guarded(token, owner_id, Dismiss)`; preparation failure likewise releases the token and leaves the domain unchanged. After successful deactivation it marks the router record non-routable, unwinds the delegation stack in top-down order, removes/replaces all domain projection bindings and clears their ScreenHost views, destroys every associated root through the guarded non-fallible finalization portion of the transaction above (including each `unregister_owner_guarded`), verifies that no coordinator owner registration remains, removes the router record, enters `InteractionDomains` teardown, and calls the prevalidated `unregister_domain_guarded(token)` to consume the token and coordinator record before finally unregistering the domain from `InteractionDomains`. No coordinator operation in this sequence reacquires the guard. No command may enter after the token is acquired, and no root association, priming identity, delegation frame, frame-projection reference, owner port, or active overlay binding may survive successful teardown.

Destroying a domain's primed root clears priming unless the same application operation explicitly names a replacement. After the overlay preparation required by Section 7.3 succeeds, returning from the top delegated target pops its explicit delegation frame and restores that frame's source. Destroying a delegated target is valid only as an explicit compound lifecycle operation that first performs that overlay preparation and unwinds the affected top frame; termination alone must not silently pop delegation. A root that is a non-top member of an active delegation chain must not be destroyed without explicitly unwinding the dependent frames.

---

## 12. Failure Handling

If a navigation command carries an unknown `InteractionDomainId`, associates a root with the wrong domain, or targets an unregistered, suspended, or terminated root:
- the intent must be rejected
- no fallback root may be chosen
- NavigationRootRegistry must not be invoked

### INV-237-F1

Navigation failure must be explicit.

---

## 13. Forbidden Patterns

### INV-237-F2

No global navigation stack.

### INV-237-F3

No shared guards across roots.

### INV-237-F4

No widget-driven root switching.

### INV-237-F5

No implicit root activation.

### INV-237-F6

No focus-, visibility-, z-order-, hover-, or ancestry-inferred priming.

### INV-237-F7

No unscoped navigation broadcast and no history-boundary fallthrough to another root.

### INV-237-F8

No NavigationRootRegistry-owned priming, delegation, effective-root selection, or unscoped dispatch. The registry receives an explicit root identity only.

### INV-237-F9

No duplicate root-ID replacement, half-admitted root, or routing record without a live `InteractionDomainId`.

---

## 14. Runtime Migration Note (0.160.0-beta)

The live `InteractionDomainId` and `InteractionDomains` authority already provide per-window/domain identity and lifecycle. The target does not add navigation members to the closed engine-owned `InteractionDomainState`; the application-owned `NavigationDomainRouter` defined here does not yet exist. Application-global navigation commands are not yet lowered through its per-domain routing records.

The live `NavigationRootRegistry` already dispatches only to an explicit root ID, but its admission path is not sufficient: `create_root` returns `()` and inserts into a `HashMap` in a way that silently replaces a duplicate root ID without first tearing down the displaced orchestrator. The target API must be fallible and reject duplicates before any allocation or surface mutation. Current applications may use root-scoped dispatch, but must not claim atomic root admission, priming, nested delegation, suspended-source rejection, or unscoped interaction-domain Back/Forward routing until the router contract is implemented and proven.

The live `NavigationSurfaceOrchestrator` also stores `focused_surface` and derives it from active/overlay surface state in `src/core/navigation_orchestrator.rs`. That is not the target focus authority: focus-domain and target selection must migrate to the central resolver under SPEC-HAL-235.

Each live `NavigationSurfaceOrchestrator` owns an independent root-local `overlay_stack`, and `NavigationRootRegistry::root_mut` can expose multiple such stacks in one interaction domain. No live `OverlayDomainCoordinator` currently arbitrates which root-local stack is active across that domain. Until that authority and its root-to-`OverlayOwnerId` bindings exist, multiroot applications must not claim domain-wide overlay exclusivity, overlay-safe delegation, or overlay-safe root teardown.

---

## 15. Non-Goals

This SPEC does not address:
- window management
- cross-process navigation
- persistence or restoration of roots

---

## 16. Summary (Normative)

- Navigation roots are isolated
- Multiple peer roots may be resident and visible in one interaction domain, and multiple domains may each have an effective root
- SPEC-HAL-248 frame bindings explicitly compose all simultaneously projected roots into one ScreenHost view
- Authority does not bleed across roots
- The application-owned NavigationDomainRouter owns priming and delegation routing state keyed by live interaction domains
- NavigationRootRegistry receives explicit root identities only
- Root admission is duplicate-safe and atomic across registry creation and router association
- Priming explicitly selects the base target of unscoped commands
- Delegation is explicit and constrained
- A delegation stack temporarily overrides and later restores priming
- OverlayDomainCoordinator establishes domain-wide overlay exclusivity before delegation or return commits
- The central focus resolver, not navigation routing or surface orchestration, owns focus selection
- Structural/history navigation is root-local and never falls through across roots
- Leaving a delegated context is separate from navigation-history traversal
- Lifecycle boundaries are strict
- Root/domain teardown deactivates overlays before atomically removing projection/routing references and entering non-fallible finalization
