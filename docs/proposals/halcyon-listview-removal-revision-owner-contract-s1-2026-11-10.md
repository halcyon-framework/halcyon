# ListView removal evidence at the adopted order revision

- **Status** PROPOSED / INACTIVE / NON-BINDING
- **Task** HAL-LISTVIEW-REMOVAL-REVISION-OWNER-CONTRACT-S1-08
- **Date** 2026-11-10

This candidate supplies exact provider membership evidence to the existing
ListView adapter. Adoption requires a separate decision. This document
authorizes no Rust, test, provider, or consumer change.

## 1. Verified failure

On Halcyon 0.232.0-beta at `fc5593942525026c71fe73010b0f1082ae3f7e43`,
the HAL-LISTVIEW-REMOVED-ROW-FOCUS-07 headless probe selected and focused
`RowId(1001)`. Both explicit `RowsRemoved` at revision 2 and a separate
`BaseOrderReplaced` path with `Pending` at revision 2 followed by
`Ready(None)` at revision 3 reproduced the divergence. The highlight
disappeared, but the focus query and selection still held 1001 and the
observer still contained only its initial `Some(1001)`. The survival
control retained the same row and widget focus across 24 revisions and
routed Down to the current provider neighbor, 1002. The separate reported
Babylon shift did not reproduce with a surviving identity.

| Live source | Missing evidence or behavior |
| --- | --- |
| [`OrderRevision`](../../src/widgets/tabular_view/data_adapter.rs#L216-L218) and [`DataInvalidationEvent`](../../src/widgets/tabular_view/data_adapter.rs#L387-L398) | The revision contains a single `u64`. `RowsRemoved` supplies only IDs and `BaseOrderReplaced` is a unit variant. |
| [`DataSource::locate_row`](../../src/widgets/tabular_view/data_adapter.rs#L460-L509), [trait end](../../src/widgets/tabular_view/data_adapter.rs#L534-L558), and [`DataAdapter::locate_row`](../../src/widgets/tabular_view/data_adapter.rs#L722-L725) | A lookup takes a revision but returns a bare `ValueState`. The trait supplies no `removal_neighbor`. |
| [`DataAdapter::process_invalidation`](../../src/widgets/tabular_view/data_adapter.rs#L807-L843) | The drain reads the ambient source revision after emission. That cannot distinguish queued publications or establish a retired binding. |
| [`ListViewCore::sync_data_source`](../../src/widgets/list_view/core.rs#L1160-L1196), [body layout](../../src/widgets/list_view/body.rs#L305-L317), and [intent dispatch](../../src/widgets/list_view/core.rs#L1069-L1117) | The invalidation path updates order and geometry without reconciling row-axis focus or selection. Existing routed intent dispatch observes committed focus changes. |
| [`ListView::focused_row` and `set_focused_row_callback`](../../src/widgets/list_view/list_view.rs#L429-L446) | These remain the read-only row-axis identity query and the single observer. |

## 2. Authority and compatibility

- [HAL-002](../specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md)
  and [HAL-002A](../specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md)
  retain phase and authority separation. The provider attests membership and
  order, the bound adapter validates the evidence, and the existing
  selection and focus owner commits the result. Paint consumes that state.
- [HAL-188](../specs/SPEC-HAL-188-Data-Source-and-Mutation-Contracts.md) has Draft frontmatter.
  Binding [HAL-353 §§2.5, 7.1 and 8.2](../specs/SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md)
  governs the incorporated revision, domain, and removal rules in this scope.
  The proposed text adds exact evidence to those rules and preserves the
  current obligation to clear a confirmed missing identity first.
- [HAL-192 §§2–3](../specs/SPEC-HAL-192-ListView-Closed-Composite-Lock.md)
  and [HAL-193 §§1–5](../specs/SPEC-HAL-193-ListView-Public-Extension-Point-Lock.md)
  lock ListView's composite, renderer, intent and extension boundaries.
  The candidate operates through the existing provider input and
  `DataAdapter`. It adds no ListView trait, hook, factory, or consumer
  entry point. [HAL-347 §§3–4 and 6](../specs/SPEC-HAL-347-ListView-Focused-Row-Observation.md)
  already admits the observer for committed changes to row-axis focus.
  Its per-routed-event limit and after-borrow callback restriction apply.
- [HAL-189 §3.3](../specs/SPEC-HAL-189-Row-and-Cell-Reuse-and-Dirty-Flag-Law.md)
  recognizes provider-confirmed identity death and retains surviving
  resident identities. The candidate keeps the existing `RowsRemoved`
  universe field and ties it to the exact revision. [PM-001 §6](../specs/SPEC-PM-001-Virtualization-Identity-and-Invisible-Selection-Failure.md)
  protects selection from visibility and realization changes. The existing
  membership-retirement rule applies only on qualified absence.
  [PM-018 §4](../specs/SPEC-PM-018-Semantic-Mutation-Without-Retained-Paint-Invalidation.md)
  and [HAL-354 §2.1](../specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md)
  govern the resulting paint invalidation.

These clauses are compatible at the provider and adapter boundary. The
literal patch below uses the existing normative `RowUniverse`,
`RowUniverseIdentity`, `RowIdentityDomainId`, `OrderUniverseId`,
`OrderRevision`, and `InvalidationEvent` names. The order universe embedded
in the revision names the bound domain and its serialized request lane.
`RevisionQualified<T>` names the proposed response shape for
`locate_row` and `removal_neighbor`. The existing bounded
`order_window` contract and the revision-bearing replacement event shape
continue to apply.

The affected live migration seam is `DataSource`,
`DataInvalidationEvent`, `OrderRevision`, and `DataAdapter`. The
[existing Rust API freeze](../../src/widgets/tabular_view/data_adapter.rs#L387-L450)
preserves the published signatures and variants in this candidate. The
normative declarations below describe the qualified contract. They do not
rename or change a live Rust type. A separate implementation authorization
must specify the compatible public mapping and prove the existing finite
`LegacySnapshot` behavior. A provider's use of the legacy lane confers no
qualified streaming guarantee.

## 3. Literal proposed amendments

The removals below are literal current beforeimages. The additions are the
proposed afterimages. The zero-context hunk coordinates are relative to the
pinned beforeimages. Only the displayed clauses are proposed for amendment.

### 3.1 HAL-188 provider evidence and reconciliation

[HAL-188 beforeimage](../specs/SPEC-HAL-188-Data-Source-and-Mutation-Contracts.md)
SHA-256 `087d71b30c4839de65558aefa1cb2cba0a6177e17b62470018ca7b061633a4ed`.

```diff
--- a/docs/specs/SPEC-HAL-188-Data-Source-and-Mutation-Contracts.md
+++ b/docs/specs/SPEC-HAL-188-Data-Source-and-Mutation-Contracts.md
@@ -73,1 +73,1 @@
-All fallible provider reads, including cell reads and bounded order-window reads, return a `ValueState`, not a raw value.
+All fallible provider reads, including cell reads and bounded order-window reads, report a `ValueState` directly or within the revision-qualified result required by §5.
@@ -98,1 +98,1 @@
-- `Missing` is distinct from `Ready(None)`: missing means no cell, not null value.
+- `Missing` is distinct from `Ready(None)`. For cells it means there is no cell value. For row membership, only the qualified testimony defined in §5.1 can establish absence.
@@ -117,6 +117,6 @@
-    fn locate_row(&self, revision: OrderRevision, row: RowId) -> ValueState<Option<usize>>;
-    fn removal_neighbor(
-        &self,
-        revision: OrderRevision,
-        removed_row: RowId,
-    ) -> ValueState<Option<RowId>>;
+    fn locate_row(&self, revision: OrderRevision, row: RowId) -> RevisionQualified<Option<usize>>;
+    fn removal_neighbor(
+        &self,
+        revision: OrderRevision,
+        removed_row: RowId,
+    ) -> RevisionQualified<Option<RowId>>;
@@ -126,1 +126,6 @@
-
+
+struct RevisionQualified<T> {
+    revision: OrderRevision,
+    value: ValueState<T>,
+}
+
@@ -156,3 +161,6 @@
-- `OrderRevision` contains the current `OrderUniverseId`; all window, locate, and
-  removal-neighbor responses are therefore lifetime-scoped without a separate
-  ambient provider-generation check.
+- `OrderRevision` contains the complete `OrderUniverseId`, including its
+  `RowIdentityDomainId`. The provider attests those identities. The adapter
+  and substrate own the live source binding at the identity-domain lifetime.
+  The bound provider lane and that full revision qualify each membership
+  notification and response for its binding. ListView must not derive a binding
+  from raw RowId equality, an ordinal, a timestamp, or a later ambient read.
@@ -176,13 +184,26 @@
-- `locate_row` resolves stable identity to an ephemeral ordinal in one revision without requiring full order
-  materialization; `Pending` is lawful.
-- `removal_neighbor` is the sole provider-authoritative focus-recovery seam after
-  absence of `removed_row` has been confirmed. Against the supplied current
-  revision, it returns the surviving row nearest the removed row's former
-  provider position, choosing the successor before the predecessor when both
-  are equally near. The provider may retain an internal tombstone/rank to answer;
-  no former or current ordinal escapes this operation. `Ready(None)` means no
-  survivor exists. `Pending`, `Denied`, `Error`, and `Missing` authorize no local
-  fallback.
-- A response whose complete revision, including `OrderUniverseId`, no longer
-  matches the provider's confirmed revision is stale and MUST be discarded.
-  Equal numeric revision sequences in different universes never compare equal.
+- `locate_row` resolves one RowId to an ephemeral ordinal in one exact
+  revision without requiring full order materialization. For this qualified
+  lookup, `Ready(None)` confirms that the requested RowId is absent from
+  membership in the bound domain at the named revision. Lack of a position
+  due to filtering or lack of realization is insufficient. `Pending`,
+  `Denied`, `Error`, and `Missing` supply no confirmation of absence.
+- `removal_neighbor` is the sole provider-authoritative focus-recovery seam
+  after confirmed absence. Against the supplied current revision, it returns
+  the surviving row nearest the removed row's former provider position,
+  choosing the successor before the predecessor when both are equally near.
+  The provider may retain its own tombstone or rank. No former or current
+  ordinal escapes this operation. `Ready(None)` means no survivor exists.
+  `Pending`, `Denied`, `Error`, and `Missing` authorize no local fallback.
+- Every `RevisionQualified` result carries the exact revision to which the
+  provider's result applies, including a result that supplies no membership
+  testimony. Each result stays associated with its original bound request
+  and requested RowId. A result is eligible only if that source binding is
+  still live and its full response, request, and adopted revisions match.
+  Validate again at commit after any reentrant provider or observer call.
+  If a superseding publication has already reached the serialized lane,
+  resolve it before accepting the earlier result. Discard stale, unscoped,
+  or mismatched results. Equal numeric sequences across order universes
+  confer no equivalence. A later ambient read cannot qualify an old reply.
+  These reads must never wait synchronously for provider work. An outstanding
+  read may report qualified `Pending`. Reconciliation requires no order
+  enumeration or retained history of past removal attempts.
@@ -422,1 +443,1 @@
-    RowsRemoved { universe: OrderUniverseId, rows: Vec<RowId> },
+    RowsRemoved { universe: OrderUniverseId, revision: OrderRevision, rows: Vec<RowId> },
@@ -462,2 +483,4 @@
-- `RowsRemoved { universe, .. }` — Rows no longer exist in the named universe. Optional membership detail; if confirmed order changes, an order-replacement
-  event is still required.
+- `RowsRemoved { universe, revision, rows }` — The provider confirms the listed
+  RowIds absent at the exact immutable `revision` at which membership was decided.
+  The event is optional membership detail. If confirmed order changes, the
+  provider must still send the matching order-replacement event.
@@ -471,11 +494,22 @@
-- Consumers MUST treat invalidation as advisory.
-- Every invalidation is lifetime-scoped at emission. Order-replacement variants
-  carry an `OrderRevision`, the exact `AppliedSortSnapshot` for that revision,
-  and whether the transition came from provider activity or one named
-  `SortRequestId`; every other variant carries its exact
-  `OrderUniverseId`. The adapter compares that full universe identity before
-  dirtying, re-reading, clearing, removing, or otherwise reconciling state. An
-  event from a retired universe is discarded completely, even when its numeric
-  sequence or raw RowIds equal current values. Ambient `identity()` or
-  `order_revision()` re-query must not be used to retrofit an untagged event.
-- Consumers MUST re-resolve by RowId after any invalidation.
+- Consumers MUST treat invalidation as advisory. For removal reconciliation,
+  the provider testimony carried by qualified `RowsRemoved` establishes
+  absence only for its listed RowIds in the exact adopted revision.
+- Every invalidation is scoped at emission through the existing bound provider
+  lane. Order-replacement variants carry the immutable full `OrderRevision`,
+  its exact `AppliedSortSnapshot`, and its provider or named `SortRequestId`
+  origin. `RowsRemoved` carries the immutable full `OrderRevision` and its
+  existing `OrderUniverseId`, which must equal the universe embedded in that
+  revision. Other variants carry their exact `OrderUniverseId`.
+- The adapter must authenticate the live source binding and compare the full
+  event scope before dirtying, re-reading, clearing, or reconciling state.
+  Order replacement can adopt a new binding only through the existing matched
+  transition in SPEC-HAL-353 §7.1. `RowsRemoved` can authorize removal only in
+  the exact adopted revision.
+  Receipt before adoption confers no authority to adopt that order or clear
+  identities. Discard retired-universe, stale-revision, and mismatched
+  testimony. A later `identity()` or `order_revision()` read cannot supply
+  missing event scope.
+- Consumers MUST re-resolve affected state by RowId after invalidation. A
+  qualified `RowsRemoved` supplies the membership determination for its
+  listed identities. A same-domain replacement event alone supplies no
+  confirmation of removal.
@@ -511,2 +545,3 @@
-- Current-universe `RowsAdded` / `RowsRemoved` may accompany, but never replace, the one required order-replacement event when membership
-  changes the confirmed ordered projection.
+- Current-universe `RowsAdded` and exact-revision `RowsRemoved` detail may
+  accompany the required order-replacement event when membership changes the
+  confirmed ordered projection. Neither can replace that event.
@@ -671,12 +706,22 @@
-When any row is confirmed removed:
-
-- An edit session on that row is implicitly cancelled; unrelated edit sessions are unchanged.
-- Selection removes the disappeared RowId immediately.
-- If it was focused, focus is first cleared, then the consumer calls
-  `removal_neighbor(current_revision, removed_row)`. Only
-  `Ready(Some(surviving_row_id))` may establish replacement focus, after that
-  identity is revalidated against the still-current revision.
-- `Ready(None)`, `Pending`, `Denied`, `Error`, `Missing`, or a stale-revision
-  response leaves focus empty. Pending recovery may be retried after provider
-  invalidation; it must not retain the removed focus target meanwhile.
-- UI MUST NOT crash or enter undefined state.
+When qualified `RowsRemoved` or qualified `locate_row` testimony confirms
+absence of a RowId in the adopted live revision:
+
+- An edit session on that row is implicitly cancelled. Unrelated edit sessions
+  are unchanged.
+- The selection owner immediately drops the confirmed absent RowId.
+- If it was focused, commit empty row-axis focus first. An observing consumer
+  publishes that committed clear at its existing lawful observation boundary
+  before requesting replacement focus.
+- While the cleared focus is still eligible for this removal in the same live
+  binding and adopted revision, request `removal_neighbor(revision, removed_row)`.
+  Only a qualified `Ready(Some(surviving_row_id))` can authorize replacement.
+  Confirm that survivor with a qualified `locate_row` returning
+  `Ready(Some(ordinal))` for the same still-adopted revision. The ordinal is
+  transport only. Replacement focus does not transfer selection.
+- `Ready(None)`, `Pending`, `Denied`, `Error`, `Missing`, or stale or
+  unqualified neighbor testimony leaves the cleared focus empty. A pending
+  recovery may be retried after an applicable provider invalidation only while
+  its removal remains eligible. Supersession of its binding or revision, or
+  a newer accepted focus decision, retires the old recovery. No completion
+  can restore the removed focus or bypass current-revision validation.
+- UI MUST NOT crash or enter undefined state.
```

### 3.2 HAL-353 adoption, compatibility, and observation

[HAL-353 beforeimage](../specs/SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md)
SHA-256 `2ac1c9a82e740784544d917de54fa8d16b8630fbef20c6ed031df0d94c5dabf5`.

```diff
--- a/docs/specs/SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md
+++ b/docs/specs/SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md
@@ -179,2 +179,2 @@
-locate_row(revision, RowId) -> ValueState<optional ephemeral ordinal>
-removal_neighbor(revision, removed RowId) -> ValueState<optional surviving RowId>
+locate_row(revision, RowId) -> RevisionQualified<optional ephemeral ordinal>
+removal_neighbor(revision, removed RowId) -> RevisionQualified<optional surviving RowId>
@@ -183,4 +183,5 @@
-Windows from different revisions or order universes must never be merged. A
-response whose complete `OrderRevision` does not match the consumer's current
-revision is stale and is discarded. A numerically equal sequence from another
-`OrderUniverseId` is not equal testimony.
+Windows from different revisions or order universes must never be merged.
+`RevisionQualified` and the binding, request, and commit checks for membership
+and removal recovery follow SPEC-HAL-188 §5.1. Discard a window or response
+that does not match the exact live binding and adopted revision. A numerically
+equal sequence from another `OrderUniverseId` is not equal testimony.
@@ -509,2 +510,3 @@
-5. within an unchanged `RowIdentityDomainId`, focus and selection remain
-   identity-based and are reconciled by `RowId`.
+5. within an unchanged `RowIdentityDomainId`, focus and selection remain
+   identity-based and are reconciled by RowId under §8.2. Replacement alone
+   supplies no confirmation that an identity was removed.
@@ -523,11 +525,13 @@
-`RowIdentityDomainId` is the adapter/substrate container lifetime; it is not
-duplicated into every focus or selection entry. If an order replacement changes
-that domain, every RowId-keyed focus, selection, edit, cache, binding, and
-realized-widget state from the retired domain is cleared before the replacement
-domain becomes consumable. Equal raw RowId values across domains do not survive
-that boundary.
-
-`BaseOrderReplaced { revision, .. }` remains the revision-bearing compatibility
-meaning for "the provider order revision changed." It does not authorize or
-require a full replacement vector at the widget boundary, and a revisionless
-compatibility event is not lawful for this contract.
+`RowIdentityDomainId` is the adapter/substrate container lifetime. It is
+not duplicated into every focus or selection entry. If replacement changes the
+domain, clear every old RowId-keyed focus, selection, anchor, edit, window,
+ordinal, cache, binding, and realized-widget state and retire old requests
+before the replacement domain becomes consumable. This is one domain reset.
+It performs no per-row removal recovery. Equal raw RowId values across
+domains do not survive. A new order universe within the same domain retires
+the previous request lane and leaves surviving RowId state eligible to persist.
+
+`BaseOrderReplaced { revision, .. }` remains the revision-bearing compatibility
+meaning for a provider order replacement and does not require a full vector.
+Qualified `RowsRemoved` detail never advances the adopted revision. The adapter
+may reconcile it only in the exact adopted revision and live binding.
@@ -553,3 +557,12 @@
-bounded order access; it must not preserve full materialization as the canonical API for compatibility convenience. The
-live revisionless `BaseOrderReplaced` unit event is likewise compatibility testimony only and must migrate to one of the
-revision-bearing replacement variants in SPEC-HAL-188 before claiming exact per-revision invalidation.
+bounded order access. Full materialization is forbidden as a compatibility bridge.
+A provider-authoritative windowed or streaming consumer MUST reject a
+revisionless `BaseOrderReplaced` or unqualified `RowsRemoved` as transition
+or membership testimony. It must neither retrofit a scope from an ambient
+revision read nor fall back to a full RowId snapshot.
+Existing finite local sources using `OrderAccess::LegacySnapshot` may retain
+their existing lawful snapshot behavior and revisionless notifications as
+compatibility only. The compatibility path has no qualified streaming or
+asynchronous recovery guarantee. Migration to the qualified path requires
+source-emitted full revisions and a live binding, exact lookup replies, and
+provider-owned removal recovery. The compatibility boundary adds no local
+neighbor fallback.
@@ -590,6 +603,23 @@
-- If a focused/selected RowId is no longer in the provider universe, existing removal reconciliation applies.
-- Removal reconciliation is provider-authoritative under SPEC-HAL-188:
-  selection drops the confirmed-missing identity immediately; focus clears the
-  missing identity and may move only to a `Ready(Some(RowId))` result from
-  `removal_neighbor` for the still-current revision. No cached ordinal or local
-  neighbor scan is a fallback.
+- Reconcile only RowIds held by existing semantic state or named by eligible
+  provider testimony. A same-domain replacement with no confirmed absence
+  keeps surviving RowId state. Neither a missing window nor an unresolved
+  lookup clears focus or selection.
+- Apply SPEC-HAL-188 §11.3 when an eligible `RowsRemoved` event or an exact
+  `locate_row` result confirms absence. Clear missing selection and row-axis
+  focus in that reconciliation before the next projection. Local ordinals,
+  scans of realized rows, and cached positions supply no recovery authority.
+- On a committed removal clear, an installed and still-live ListView
+  focused-row observer receives exactly one `None` after internal borrows
+  are released at the lawful owner boundary. That clear must be observable
+  before any recovery request. If qualified recovery later commits focus,
+  the still-live observer receives one `Some(RowId)` for that separate
+  transition. A duplicate event or reply without a new focus transition
+  emits nothing. These are provider reconciliation changes. SPEC-HAL-347's
+  routed-event and callback rules
+  still apply, including no selection notification or activation through
+  this observer.
+- A domain reset that clears row-axis focus publishes the committed clear
+  through the same observer boundary. It cannot revive any retired recovery.
+  Invalidate the exact retained body dependency for each changed focus or
+  selection projection before its reuse, using existing invalidation law.
+  Paint-only changes do not authorize a layout invalidation.
```

## 4. Finite RED and GREEN obligations

| Case | Observed RED or control | Required future result |
| --- | --- | --- |
| Qualified explicit removal | The legacy removal event left focus and selection at 1001 and emitted no clear. | With the exact replacement revision adopted, listed absence drops 1001 from selection and makes `focused_row()` return `None`. The observer receives exactly one clear and the retained paint cannot name the removed selection. A duplicate event has no effect. |
| Same-domain replacement, then exact absence | Revision 2 was `Pending`. The separate revision 3 lookup returned `Ready(None)`; focus and selection remained stale. | Replacement and unresolved lookup alone preserve identity. A matching revision 3 absence clears it once. A row omitted from a window or hidden by filtering is preserved without confirmed removal. |
| Surviving selection and navigation | Across 24 revisions, 1001 stayed selected and focused; Down reached 1002 at its true current provider position. | Retain selection, row focus and widget focus across all 24 revisions without additional focus notifications. After Down, the committed observer identity and retained paint agree on 1002. |
| Provider returns a survivor | The live trait cannot express this result. | Observe `None` before any recovery request. A qualified `Ready(Some)` followed by matching successful locate can publish one later `Some`. Selection is not transferred. A candidate with unconfirmed membership cannot be focused. |
| Unresolved or refused evidence | The live API cannot establish the qualified result boundary. | For lookup, exercise `Pending`, `Denied`, `Error`, and `Missing` without clearing a survivor. For recovery after the clear, those outcomes and `Ready(None)` leave focus empty. Retry a current pending answer only after applicable invalidation. |
| Delay, duplicate and reentry | Unscoped transport cannot distinguish these cases. | Exercise removal before revision adoption, stale removal after a newer adoption, an equal numeric sequence on a retired lane, and newer publication during lookup or after the clear callback. No stale result clears a survivor or installs a neighbor. A newer accepted focus decision wins. A staged matching replacement adopts once. |
| Identity-domain replacement | No live qualified domain field exists. | Replace the domain with the same raw 1001. Retire the old keyed state and pending replies before consuming the new row. Observe one committed clear if the previous focus was set and the observer remains live. Do not inherit focus, selection, edit, or realization by raw equality. |
| Compatibility and bounded access | Finite legacy providers use `row_ids()`; the prior probe exercised actual ListView owner paths. | Keep existing finite local behavior. In qualified windowed or streaming mode reject revisionless replacement, unqualified removal, and inconsistent universe/revision tags. Assert zero full `row_ids()` calls on a bounded provider. Gate its completion externally and prove reconciliation returns with qualified `Pending` before the gate opens. Reconciliation uses held identities and qualified calls only. |

Future tests belong to the existing
[ListView dynamic invalidation](../../src/tests/listview_dynamic_invalidation.rs),
[provider sorting](../../src/tests/listview_provider_sorting.rs), and
[interaction callback](../../src/tests/listview_interaction_callbacks.rs)
owners. Include the retained body check without unrelated input and prove
callback dispatch outside the internal borrow. The historical RED used
headless execution. This proposal runs no tests or builds and records no
GREEN or native result.
