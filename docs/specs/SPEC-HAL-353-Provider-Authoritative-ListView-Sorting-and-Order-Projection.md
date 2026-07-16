# SPEC-HAL-353: Provider-Authoritative ListView Sorting and Order Projection

## Pre-Flight

- SPEC: SPEC-HAL-353, read before writing this task: YES
- Policy: Interactive
- Interaction added: YES — header gestures and commands emit sort requests; only the data layer may decide and publish row order
- Forbidden behaviors checked: FORBID-353-LOCAL-ORDER, FORBID-353-DUAL-AUTHORITY, FORBID-353-INDEX-ORDER, FORBID-353-FULL-MATERIALIZATION, FORBID-353-OPTIMISTIC-TRUTH, FORBID-353-PERSISTED-TRUTH, FORBID-353-MANUAL-AS-SORT
- Existing infrastructure: SPEC-HAL-171 sort intents and header projection, SPEC-HAL-187 base-order epoch law, SPEC-HAL-188 DataSource/DataAdapter boundary and invalidation path, SPEC-HAL-261-A1 RowTopologyEngine freeze, ListViewCore base-order replacement, ViewConfigStore, ColumnConfigurationState, AppState/WidgetState doctrine, NavigationHost surface scope
- Reinvention risk: Extends the existing adapter and invalidation boundary; it does not create a second row-order owner, local comparator path, navigation store, or persistence backend

**Status:** Binding
**Layer:** ListView interaction / data-query authority / ordered row projection
**Scope:** ListView and every SPEC-HAL-188-backed tabular consumer that exposes column sorting
**Extends:** SPEC-HAL-164, SPEC-HAL-171, SPEC-HAL-179, SPEC-HAL-185, SPEC-HAL-187, SPEC-HAL-188
**Supersedes:** SPEC-HAL-179A §4.2 comparator-driven fulfillment, SPEC-HAL-261 §§2/4–6, and SPEC-HAL-261-A1 §§2–5 local sort/index-topology requirements for ListView and other SPEC-HAL-188-backed consumers; SPEC-HAL-185 single-key and sort-mode persistence clauses
**Integrates with:** SPEC-HAL-007, SPEC-HAL-174A, SPEC-HAL-188A, SPEC-HAL-196, SPEC-HAL-229, SPEC-HAL-261-A1
**Non-Goals:** Filtering semantics, storage backend implementation, sort-indicator styling, manual row-reorder implementation, tree sibling-order rules, migration compatibility for the current full-RowId-slice DataSource API

---

## 1. Authority Decision

Sorting in a data-backed ListView is a data-layer query operation. It is not a local permutation of rows already held by
the widget or substrate.

The authority chain is:

```text
raw input
    -> ListView semantic sort operation
    -> DataAdapter request boundary
    -> data-layer decision and execution
    -> confirmed applied sort snapshot + order revision
    -> bounded RowId projection windows
    -> substrate navigation/selection over that confirmed projection
    -> ListView header/body presentation
```

- The **data layer** owns baseline order, sort-key meaning, request acceptance, execution, the confirmed applied
  `SortSpec`, and the resulting order revision.
- The **DataAdapter** is the only data-contract client. It forwards requests and translates confirmed provider changes
  into substrate invalidation.
- The **substrate** owns navigation, focus, selection, and virtualization mechanics over the current confirmed RowId
  projection. It does not compute sorted order for a SPEC-HAL-188-backed consumer.
- **ListView** maps raw gestures and commands to semantic sort operations and renders confirmed/pending presentation
  state. It owns no row-order semantics.
- The **header** is an intent and projection surface only.

**INV-353-AUTH-1:** A SPEC-HAL-188-backed ListView has exactly one row-order authority: its data layer.

**INV-353-AUTH-2:** `RowComparator`, locally sorted indices, and substrate-computed row permutations are non-conforming
fulfillment paths for ListView.

**INV-353-AUTH-3:** Provider-driven sorting is required even when the provider happens to be synchronous and in memory.
An in-memory provider may implement the request locally; the widget still must not acquire order authority.

---

## 2. Definitions

### 2.1 Provider baseline

A **provider baseline** is a provider-owned deterministic order identified by a stable `BaselineOrderId`.

Examples include:

- domain default order;
- server query default order;
- user-managed manual rank;
- creation sequence;
- another explicitly named provider order.

The baseline is not a RowId vector captured when ListView starts. It may evolve as rows are added, removed, or manually
ranked by domain operations.

### 2.2 Sort key

A sort term addresses one stable provider-recognized key:

```text
SortKey = Column(ColumnId) | Custom(SortKeyId)
```

- `Column(ColumnId)` requests the provider's declared sort semantics for that column.
- `Custom(SortKeyId)` requests a provider-owned domain strategy that is not represented by direct display-value
  comparison.

### 2.3 Sort term and SortSpec

```text
SortTerm {
    key: SortKey,
    direction: Ascending | Descending,
    parameters: serializable provider-defined values
}

SortSpec {
    baseline: BaselineOrderId,
    terms: ordered list of SortTerm
}
```

The first term has priority 1. Terms that follow are deterministic tie-breakers in list order. A key may appear at most
once.

An empty `terms` list means "use the named provider baseline." It does not mean "restore a cached startup sequence" or
"accept unspecified backend order."

When all explicit terms compare equal, the named baseline is the final stable tie-breaker.

### 2.4 Applied sort snapshot

An **applied sort snapshot** is provider testimony, not widget state inferred from a request:

```text
AppliedSortSnapshot {
    spec: SortSpec,
    exactness: Exact | provider-described Approximate,
    order_revision: OrderRevision
}
```

If the provider normalizes, rejects part of, or approximates a request, the snapshot must describe what is actually
applied. Requested state must never be presented as applied state.

### 2.5 Order revision and order window

An `OrderRevision` identifies one provider-confirmed ordered RowId projection.

An **order window** is a bounded sequence of RowIds for an ordinal range within one explicit revision. Its ordinal range
is a virtualization transport coordinate, not row identity and not a stable public API.

```text
OrderWindowRequest {
    revision: OrderRevision,
    start: ephemeral ordinal,
    length: bounded length
}

OrderWindow {
    revision: OrderRevision,
    start: ephemeral ordinal,
    row_ids: bounded RowId sequence
}

order_window(OrderWindowRequest) -> ValueState<OrderWindow>
locate_row(revision, RowId) -> ValueState<optional ephemeral ordinal>
```

Windows from different revisions must never be merged. A stale-window response is discarded.
`Ready(OrderWindow)` may be shorter than requested or empty at a confirmed finite end. `Pending`, `Denied`, `Error`,
and `Missing` do not testify to an empty order and never authorize retention of rows from another revision.
`LocateRow` exists so identity-sticky focus, reveal, and range mechanics can find the current provider position without a
complete RowId map.

---

## 3. Sort Request Contract

### 3.1 Semantic operations

ListView emits semantic operations rather than a locally assembled authoritative order:

```text
CycleReplace(SortKey)
CycleAdditive(SortKey)
SetDirection(SortKey, direction, Replace | Additive)
RemoveTerm(SortKey)
ClearToBaseline(BaselineOrderId)
ApplySpec(SortSpec)
CancelPending(SortRequestId)
```

The data layer resolves each operation against its latest confirmed applied snapshot.

`ApplySpec` exists for restored preferences, host commands, and programmatic query construction. It does not authorize
ListView to declare the spec applied.

### 3.2 Outcomes

Every request has a stable `SortRequestId` and yields one of:

```text
Applied { request_id, snapshot }
Pending { request_id, current_snapshot }
Rejected { request_id, reason, current_snapshot }
Unsupported { request_id, current_snapshot }
```

- `Applied` publishes the confirmed snapshot and its order revision.
- `Pending` leaves the last confirmed snapshot authoritative.
- `Rejected` and `Unsupported` leave the last confirmed snapshot authoritative.
- A pending request may later resolve through an applied/rejected outcome and provider invalidation.
- Outcomes that reference an older request or order revision must not overwrite newer confirmed testimony.

**INV-353-REQUEST-1:** A request is not proof of application.

**INV-353-REQUEST-2:** ListView may display pending feedback, but its direction arrows and priority badges must continue
to represent the confirmed applied snapshot.

**INV-353-REQUEST-3:** A later request may supersede an earlier pending request only through provider-defined request
sequencing or cancellation. ListView must not fabricate cancellation by rolling back local state.

### 3.3 Cancellation

Cancellation applies only to a pending `SortRequestId`.

- If cancellation succeeds, the last confirmed applied snapshot remains active.
- If the request has already applied, cancellation fails or is a no-op.
- Returning to a prior applied order requires a new sort request.
- Providers that cannot cancel must report that fact; cancellation is not assumed.

### 3.4 Clear and reset

These operations are distinct:

- **Clear sorting** submits `ClearToBaseline` and waits for provider confirmation.
- **Cancel pending** targets one in-flight request and does not change confirmed sorting.
- **Reset persisted preference** removes the saved requested `SortSpec`, then submits `ClearToBaseline`.
- **Reset all ListView presentation preferences** may additionally reset column presentation state under
  SPEC-HAL-185, but it must not bypass the data-layer sort request.

No operation restores a ListView-cached "original order."

---

## 4. Canonical Multi-Column Interaction

### 4.1 Plain activation

Pointer click, tap, and unmodified keyboard activation map to `CycleReplace(key)`.

Against the provider's confirmed applied snapshot:

1. If the key is absent, request a one-term ascending chain.
2. If the key is ascending, request a one-term descending chain.
3. If the key is descending, request the named baseline with no explicit terms.

Any other active terms are removed by this replace operation.

### 4.2 Additive activation

Shift-modified pointer or keyboard activation maps to `CycleAdditive(key)`:

1. If the key is absent, append it ascending at the lowest priority.
2. If the key is ascending, retain its priority and request descending.
3. If the key is descending, remove it.
4. Removing a term closes the priority gap without changing the relative order of surviving terms.
5. Removing the last term requests the provider baseline.

The host may expose explicit menu commands for ascending, descending, removing one key, and clearing all keys. Those
commands map to the same semantic request boundary.

### 4.3 Priority presentation

- The header may display direction and 1-based priority for every visible active sort key.
- The header must not maintain a private sort chain.
- A hidden active sort key remains in the chain. It has no header indicator while hidden; its indicator returns if the
  column becomes visible again.
- Hiding a column must not emit a sort request.

**INV-353-MULTI-1:** Multi-column priority is the ordered `SortSpec`, not header-local state.

**INV-353-MULTI-2:** The same semantic operations must be available to pointer and keyboard users.

---

## 5. Capability and Policy Contract

### 5.1 Effective sortability

A column is user-sortable only when both conditions hold:

1. the view/host exposes sorting for that column; and
2. the data layer currently advertises a permitted sort capability for its key.

The view flag controls affordance exposure. The provider capability controls semantic support and policy. Neither may
substitute for the other.

### 5.2 Provider capability testimony

For every exposed key, provider capability must declare enough information to determine:

- supported directions;
- exact or approximate execution;
- supported custom strategy ID and parameter shape, when applicable;
- ordering of null, missing, denied, error, and NaN values where those states are possible;
- collation, case, locale, natural-number, and timezone behavior where relevant;
- whether the capability is currently allowed for the active principal/query;
- whether sorting remains meaningful for live or streaming data.

Capabilities may change. A capability invalidation requires re-querying capability testimony and revalidating future
requests. It does not silently rewrite the confirmed applied spec; any forced provider fallback must arrive as a new
confirmed snapshot/order revision.

### 5.3 Sensitive and display-only values

- A denied or redacted value is not sortable by default. The provider may expose a non-leaking sort capability only
  when application policy explicitly permits the resulting ordering disclosure.
- A computed or display-only column is sortable only if the provider exposes a real `Column` or `Custom` sort key for
  it.
- ListView must never read visible cell text and compare it as a substitute for missing provider capability.

### 5.4 Approximate sorting

A provider may apply approximate sorting for streaming, distributed, or bounded-window data only when:

- the capability declares that exact sorting is unavailable or optional;
- the applied snapshot reports `Approximate` and identifies the guarantee in provider-defined serializable testimony;
- ListView can distinguish approximate from exact applied state without inferring it from data.

Silently presenting approximate order as exact is forbidden.

---

## 6. Custom Sorting

Custom sorting is provider-owned strategy selection, not a callback into ListView or the substrate.

- `SortKeyId` must be stable within the persistence scope in which it is saved.
- Parameters must be serializable and provider-validated.
- The provider maps the ID and parameters to server queries, database collation, domain ranking, or another
  owner-correct implementation.
- Unsupported IDs or parameters reject the whole requested `SortSpec`; the UI must not partially reconstruct an
  alternative chain.
- Closures, function pointers, trait objects, and process-local comparator identities must not be persisted.

**INV-353-CUSTOM-1:** A custom sort has the same request/outcome/order-revision contract as a column sort.

**INV-353-CUSTOM-2:** A custom strategy may not inspect widget geometry, viewport, realization, focus, or selection.

---

## 7. Order Projection and Large-Data Law

Provider-side execution alone is insufficient if every order change requires full RowId materialization.

### 7.1 Revision replacement

When accepted sorting changes the provider-confirmed order:

1. the provider publishes a new `OrderRevision` and applied sort snapshot;
2. the adapter invalidates all cached windows from the prior revision;
3. the substrate bumps `base_row_order_epoch` exactly once for the new revision;
4. virtualization requests only the bounded RowId windows it needs;
5. focus and selection remain identity-based and are reconciled by `RowId`.

`BaseOrderReplaced` remains the compatibility meaning for "the provider order revision changed." It does not authorize
or require a full replacement vector at the widget boundary.

### 7.2 Window constraints

- Window size must be bounded independently of total extent.
- Exact extent does not imply full materialization.
- Unknown and streaming extents remain lawful.
- An ordinal is usable only as bounded window address/cache metadata under one explicit revision; it is never semantic
  row state.
- Cell reads and mutations continue to use `RowId`; an ordinal must never reach those contracts.
- Identity-based navigation/selection may resolve a RowId to an ordinal through `LocateRow`, then enumerate only the
  bounded neighboring/range windows it needs.
- Adapters may cache bounded windows by revision and range. They must not accumulate an unbounded complete order as the
  default mechanism.

### 7.3 Current incompatible path

The current `DataSource::row_ids() -> &[RowId]`, adapter-owned complete `Vec<RowId>`, ListView-owned complete
`Vec<RowId>`, and whole-topology rebuild path are not conforming implementations of this section for a large, remote,
unknown, or streaming universe. Implementation work governed by this SPEC must replace that path with revision-scoped
bounded order access; it must not preserve full materialization as the canonical API for compatibility convenience.

**INV-353-SCALE-1:** Sort memory and invalidation cost at the presentation boundary must be bounded by active cached
windows and realized state, not total row count.

**INV-353-SCALE-2:** A million-row provider must not require a million-RowId widget snapshot to apply or display a
sort.

---

## 8. Editing, Selection, Focus, and Live Changes

### 8.1 Active editing

User-originated sort requests must not begin while inline editing is active. The interaction may be unavailable or
explicitly rejected until the edit commits or cancels; ListView must not maintain a hidden deferred-sort queue.

Provider order changes caused externally remain data invalidations and are reconciled by `RowId`. They must not commit,
cancel, or retarget an edit by index. Existing edit-session authority decides whether an externally removed or denied
cell cancels the edit.

### 8.2 Selection and focus

- Sorting must not clear selection implicitly.
- Focus and selection membership remain attached to surviving RowIds.
- No cached index, anchor ordinal, or realized slot may survive an order revision as semantic state.
- If a focused/selected RowId is no longer in the provider universe, existing removal reconciliation applies.
- If `LocateRow` or a required order window is pending, a navigation or range-selection intent is not accepted yet:
  focus/selection and their versions remain unchanged, and the intent may be retried after provider invalidation.

### 8.3 Live providers

A live provider may publish later revisions because values, capabilities, membership, or baseline rank changed. Every
revision follows the same invalidation and window-requery law. ListView must not patch local indices to imitate the
provider's new order.

---

## 9. Session State and Persistence

### 9.1 Ownership split

Sorting has three distinct state forms:

1. **Confirmed runtime state** — the data layer's `AppliedSortSnapshot`; authoritative.
2. **Session preference** — an app-owned requested `SortSpec` keyed to a stable view/data scope; survives screen
   destruction and recreation while the app session lives.
3. **Durable preference** — the same serializable requested `SortSpec` stored through an app-provided durable backend;
   may survive process restart.

Only the second and third forms are persistence inputs. Neither becomes applied truth until accepted by the data layer.

### 9.2 Existing state mechanisms

- Retained `WidgetState` survives rebuilds only while widget identity remains alive. It is not the cross-screen or
  restart owner for sorting.
- `NavigationHost` owns navigation state for one surface. It must not be used as a general view-state registry.
- App-owned session/view-model state is the correct owner for preferences that must survive navigation across destroyed
  screens.
- `ViewConfigStore` may be used as the storage seam for a serializable sort preference when the host supplies a stable
  key and backend. The trait itself does not guarantee durable storage.

### 9.3 Restore timing and validation

- A restored `SortSpec` must be supplied to the query/data-layer controller before ListView consumes its initial ordered
  projection.
- If the request is pending, the consumer may show a pending/empty projection or the last confirmed provider snapshot,
  but it must not label requested sorting as applied.
- The provider validates the entire baseline, key chain, directions, custom IDs, parameters, and current policy.
- If any part is invalid or unsupported, the restored spec is rejected as a unit and the provider baseline remains
  authoritative.
- A later provider response changes order only through the normal confirmed revision path; persistence code must not
  mutate live row order directly.

### 9.4 Persistence key

The host-supplied key must identify the application namespace, widget/view identity, and data/query scope strongly enough
that an unrelated data universe cannot accidentally consume the preference. The `BaselineOrderId` and stable sort keys
inside the payload provide additional validation but do not repair an incorrectly scoped key.

### 9.5 Forbidden persisted state

The following must not be persisted as sorting truth:

- applied `OrderRevision`;
- pending `SortRequestId`;
- RowId order or order windows;
- indices or priority derived from header widgets;
- provider acceptance/rejection outcomes;
- process-local comparator/callback identity.

Resetting durable preference must not reset provider domain data or a user-managed manual baseline.

---

## 10. Manual Row Reordering Boundary

Drag-and-drop row reordering is explicitly deferred and is not a sorting operation.

A future manual-order contract must satisfy all of:

- provider-advertised mutation capability;
- identity-based requests such as moving RowIds before or after another RowId;
- no swap-by-index API;
- operation only against a provider baseline that declares itself manually reorderable;
- no ambiguous mutation while explicit computed sort terms are active;
- provider acceptance/rejection and a resulting order revision;
- defined behavior for filtering, paging, concurrent mutation, and rank allocation.

This SPEC reserves no drag gesture and introduces no row-reorder mutation API. Sorting implementation must not encode
assumptions that prevent a later manual baseline, but it must not implement manual ordering indirectly.

---

## 11. Forbidden Behaviors

### FORBID-353-LOCAL-ORDER

ListView, header, adapter, or substrate sorting/copying a provider row set into a new semantic order.

### FORBID-353-DUAL-AUTHORITY

Keeping both provider-applied order and local comparator order as selectable fulfillment modes in one data-backed
ListView architecture.

### FORBID-353-INDEX-ORDER

Using, storing, persisting, or mutating row indices as identity or order authority. Revision-scoped order-window
ordinals are transport coordinates only.

### FORBID-353-FULL-MATERIALIZATION

Requiring the complete ordered RowId universe at the presentation boundary for sorting, invalidation, navigation, or
virtualization.

### FORBID-353-OPTIMISTIC-TRUTH

Displaying requested direction, priority, baseline, or exactness as applied before provider confirmation.

### FORBID-353-PERSISTED-TRUTH

Restoring a saved `SortSpec`, RowId order, or order revision directly into live applied state without a data-layer
request and validation.

### FORBID-353-MANUAL-AS-SORT

Implementing manual drag ordering as a comparator, special sort key, index swap, or ListView-owned row permutation.

---

## 12. Verification Requirements

Implementation governed by this SPEC must verify at least:

1. Plain activation produces the canonical replace cycle.
2. Shift activation appends, toggles, and removes terms without corrupting priority.
3. Clear requests the named baseline and does not restore a cached startup vector.
4. Pending, rejected, unsupported, stale, cancelled, and applied outcomes preserve confirmed-state truth.
5. Hidden active sort keys remain active and recover their indicators when shown.
6. Provider and view capability intersection suppresses unsupported/denied affordances.
7. Custom sort IDs and parameters are provider-validated and serializable.
8. Sorting does not clear RowId-based selection or retarget focus by index.
9. Every new order revision causes exactly one base-order epoch transition.
10. Stale windows are discarded and windows from different revisions are never merged.
11. Identity-to-ordinal lookup supports focus/navigation after sorting without a complete RowId map.
12. A large synthetic provider can sort and navigate without a complete RowId snapshot in adapter, substrate, or
    ListView memory.
13. Session restoration resubmits the requested spec after screen recreation.
14. Durable restoration resubmits and validates the requested spec after process restart.
15. Invalid persisted specs fail as a unit and leave the provider baseline authoritative.
16. Active editing blocks user-originated sort requests without a local deferred-sort queue.
17. No ListView path installs or invokes `RowComparator` to fulfill a data-layer sort request.

---

## 13. Acceptance Criteria

This SPEC is implemented only when:

- the data contract exposes baseline identity, sort capabilities, semantic requests/outcomes, confirmed applied state,
  order revision, bounded RowId windows, and identity-to-ordinal lookup;
- ListView routes pointer, keyboard, menu, clear, cancel, and restored-preference operations through the adapter;
- headers project confirmed multi-column state and distinct pending feedback;
- provider order replacement invalidates bounded windows and bumps substrate epoch exactly once;
- the full-RowId-slice/ListView-complete-vector path is no longer the canonical or required implementation;
- comparator-driven ListView fulfillment is removed;
- session and durable preference ownership follow §9;
- all verification requirements in §12 pass.

Documentation, intent emission alone, or a header arrow without data-layer execution does not satisfy this SPEC.
