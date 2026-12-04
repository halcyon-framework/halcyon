# SPEC-HAL-178A: Provider-Confirmed Selection Retirement

**Status:** Active / Binding

**Adopted:** 2026-12-04

**Owner:** Core Architecture / Primary

**Scope:** Shared ordered-selection lifecycle and the existing ListView data-invalidation boundary

**Amends:** SPEC-HAL-178 INV-178-4, INV-178-9, sections 5.2 and 11 only for provider-confirmed identity death; SPEC-HAL-136 INV-SEL-TXN-STATE-2, INV-SEL-TXN-STATE-4 and section G for retirement within the internally stored committed snapshot; SPEC-HAL-347 section 2 for that same internal reconciliation path

**Integrates with:** SPEC-HAL-188 sections 5.1 and 11.3; SPEC-HAL-353 section 8.2; SPEC-PM-001

**Non-goals:** New selection gestures, a public selection setter, callback expansion, provider sorting/lifetime migration, TreeView or Temporal behavior changes

## 1. Required result and authority

A selected row that the data owner has actually deleted must cease to be selected.
A live row hidden by filtering, scrolling, sorting, collapse or unrealized windows
must retain its selection. The two cases have different evidence.

HAL-188 and HAL-353 already require immediate retirement of a confirmed-missing
identity. This amendment supplies the shared selection-state transition that the
frozen HAL-178 user-intent path does not define: private transaction/range
snapshots and dead anchors must not later restore the deleted identity.

The single selection authority remains `OrderedSelectionState<RowId>`, stored
once in ListViewCore. DataAdapter remains the sole data-contract client.
A footer, application command handler, widget callback or realized row may not
manufacture a corrected selection count or replace that authority.

## 2. Admitted evidence and settlement

Reconcile a finite set of explicitly confirmed-dead keys delivered by the
current provider through the existing admitted `RowsRemoved` invalidation lane.
Deduplicate repeated keys. The adapter's existing identity-domain and revision
admission rules remain applicable; retired-provider testimony is not current.

An order replacement, a missing realized cell, an empty viewport, a filtered
order, a failed read, or `locate_row == Ready(None)` in a filtered projection is
not by itself evidence that a semantic identity has died. Do not intersect
selection with the current order or ask an ordering oracle to decide existence.

ListViewCore performs retirement during its existing data synchronization,
before exposing the synchronized selection/focus to subsequent consumer reads.
Order epochs, extent, topology, editor residency and edit cancellation keep their
existing owners. This amendment neither replaces their transitions nor turns a
compatibility invalidation transport into a claim of full HAL-353 conformance.

## 3. Shared selection-owner transition

Admit a crate-internal pure reconciliation operation in the existing ordered
selection core. It takes the authoritative state and the explicit dead-key set;
it needs no order/viewport oracle. It may use the existing `ReduceResult` to
report changed working membership and row-axis focus. No new public mutable
accessor, input action, widget-specific reducer or second state is admitted.

For confirmed-dead set D, the shared owner must:

1. Remove D from the current selected/working set.
2. Remove D from the committed transaction snapshot and the range-session base
   snapshot. A later transaction Cancel, Commit or range update must not revive D.
3. Clear row-axis focus only if its identity belongs to D.
4. Clear the persistent anchor only if its identity belongs to D.
5. If the range anchor belongs to D, end that range session and discard its
   private range bookkeeping while preserving the surviving working selection.
   Otherwise preserve the live range anchor/session and its surviving base set.
6. On nonempty confirmed-death reconciliation, discard the shared state's
   cached range-ordinal span. This is bookkeeping only; those ordinals never
   establish identity, a replacement anchor or a semantic change result.

Surviving keys remain unchanged in the working and committed sets and in the
base of a continuing range session, including keys outside the current projection.
An ended range session discards its private base snapshot as specified above.
Retirement does not begin, commit or cancel the overall
selection transaction, change selection mode, unlock interaction policy or
silently choose a replacement anchor. It applies even when user interaction is
disabled or the current order is empty: identity death is not a user gesture.

Only actual working membership or focus changes produce the corresponding
change result. Duplicate delivery or unrelated dead keys must not fabricate a
selection change, notification, activation or semantic version increment.
Bookkeeping invalidation alone is not a user selection change.

For this confirmed-death boundary only, supersede HAL-136's committed-snapshot
immutability during an active transaction: remove D from the internally stored
committed snapshot while preserving every surviving member. Subsequent Cancel
restores exactly that reconciled committed set. No implicit commit, cancellation
or commit notification occurs, and the active transaction remains active.

Previously emitted immutable command/commit snapshots remain unchanged. Their
owners revalidate captured identities before effects under their existing
contracts; selection retirement does not rewrite an in-flight command's scope.

This is the narrowly authorized data-reconciliation exception to HAL-178's
user-intent-only mutation path and stale-key tolerance. Ordinary Select, Toggle,
Clear, range, focus-navigation and transaction semantics remain unchanged.
All retirement writes, including private snapshots, belong to the shared owner;
ListView must not reproduce them with direct field mutations.

## 4. Row-focus recovery remains provider-owned

After clearing a dead focused identity, ListView asks DataAdapter for the
HAL-188 removal-neighbor testimony against the adopted current revision.

Admit the following defaulted addition to the existing DataSource trait:

```rust
fn removal_neighbor(
    &self,
    revision: OrderRevision,
    removed_row: RowId,
) -> ValueState<Option<RowId>> {
    ValueState::Missing
}
```

The default truthfully means that the provider supplies no former-position
testimony. It is not `Ready(None)`, an empty universe, or permission to infer a
neighbor. Existing providers retain source compatibility. A provider with actual
former-position testimony may implement the existing HAL-188 successor-before-
predecessor rule; the consumer never reconstructs that position.

DataAdapter alone calls this method. It checks that its adopted revision still
matches the source before and after the query. A `Ready(Some(candidate))` result
must be revalidated as a surviving identity in that still-current projection;
a key in the same confirmed-dead set or a changed revision is refused. Pending,
Denied, Error, Missing, Ready(None), a failed candidate revalidation or stale
testimony leaves row focus empty. No local neighbor scan, cached ordinal or
retry loop is admitted. Later provider invalidation may supply a new lawful
recovery opportunity under HAL-188; this unit requires no new retry scheduler.

A narrowly scoped crate-internal shared-owner focus restoration operation may
install that validated identity after retirement. It changes row-axis focus
only: it neither selects the candidate nor rewrites surviving anchors, snapshots,
transaction state, cell focus or widget focus. Do not synthesize FocusTo or a
selection gesture whose additional semantics would change those states.

## 5. Observation and invalidation boundary

Public `selection_count()` and `focused_row()` read the synchronized authority.
The existing HAL-347 callback contract remains limited to its admitted routed
event boundary. This amendment adds no callback delivery during data refresh,
layout or provider queries and creates no listener queue or observer registry.

Retirement does not create an activation or application command. Existing data
invalidation and actual body-paint owners project the resulting state. Do not
force a frame, add polling, create layout work for unchanged geometry or reset
the entire selection to make a label update.

A consumer that changes its domain data and then projects counts/focus must
settle the existing ListView data refresh before reading those values. In TODO,
the footer continues to display the actual ListView selection cardinality.
It must not subtract a deletion count, filter selected IDs against Planner or
retain a second selected-key set.

## 6. Canonical TODO provider integration

TaskSource already retains last-known task facts across filtering and can ask
Planner whether a known TaskId still exists. At its existing projection boundary,
publish explicit `RowsRemoved` testimony when that domain lookup confirms
deletion, including deletion of a previously known task currently hidden by a
filter. Filtering, sorting, completion-policy changes and canceled deletion do
not emit identity death.

Use the existing provider invalidation lane and retain the ordinary required
order-replacement event when the confirmed order changes. Do not move deletion
semantics into the footer, host Screen, renderer or selection engine. No new
domain deletion store, callback-global selection owner or duplicate model is
required.

## 7. Qualification

Qualify the changed owners with distinguishing observations:

- Shared owner: remove only dead keys from working, committed and range-base
  sets; preserve live hidden keys and transaction state; subsequent Cancel and
  range update cannot revive the dead key. A dead range anchor ends its range
  session; a live range anchor survives even if the distinct persistent anchor dies.
  Disabled and empty-order cases still
  retire confirmed death; duplicate delivery is a semantic no-op.
- ListView/adapter: ordinary order/filter replacement preserves selection;
  explicit RowsRemoved retires only named identities. Clear dead focus before
  provider recovery; accept only a current, revalidated Ready survivor and keep
  all unavailable/stale cases empty. Recovery never selects the neighbor.
- TODO provider: distinguish filtering from actual deletion, including deletion
  after filtering the known target out.
- Consumer: select a real task, hide it by Search and observe selection retained;
  restore it, cancel Delete and retain it; confirm Delete and observe its actual
  row absent, matching zero, selection zero and total reduced by exactly one.
  Counts must come from the already-synchronized owner in the same projection.
- Preserve current native/Web editing, modal confirmation and mounted component
  behavior. Use existing owner tests and actual platform ingress; no mock count
  or direct model mutation substitutes for the consumer witness.

The scoped acceptance claim is confirmed-death retirement with preserved live
selection. It is not completion of the full provider protocol, all collection
consumers, arbitrary application composition or the entire DX program.
