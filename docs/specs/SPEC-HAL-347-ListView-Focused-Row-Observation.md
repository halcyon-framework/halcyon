# SPEC-HAL-347: ListView Focused-Row Observation

**Status:** Active / Binding
**Layer:** ListView Consumer API / Interaction Observation
**Scope:** ListView intent configuration, row-axis focus observation, activation delivery
**Depends on:** SPEC-HAL-002, SPEC-HAL-175, SPEC-HAL-178, SPEC-HAL-179, SPEC-HAL-187, SPEC-HAL-192, SPEC-HAL-193, SPEC-HAL-200, SPEC-HAL-262, SPEC-HAL-313
**Narrowly amends:** SPEC-HAL-178 selection-storage wording for current ListView; SPEC-HAL-187 selection/focus delegation wording; SPEC-HAL-193 §2–§3 public-surface lock; SPEC-HAL-200 pre-interaction configuration and multi-range-drag preset; SPEC-HAL-262 §14 ListView configuration statement

---

## 1. Purpose

ListView owns no business meaning, but a consumer must be able to observe the committed `RowId` that currently carries ListView row-axis focus. This is required for identity-following inspector surfaces and other read-only projections that must follow pointer and keyboard navigation without treating activation as selection.

This SPEC admits the smallest public surface required for that integration while preserving ListView's closed-composite architecture and TabularSubstrate authority.

---

## 2. Existing Authority and Semantic Separation

- **Selection semantics** are owned by the existing `OrderedSelectionState` engine and its reducer.
- **ListViewCore** is the storage host for exactly one `OrderedSelectionState<RowId>`, as already recorded by SPEC-HAL-262. Storage in the composite is not widget-local semantic reinvention.
- **Row order** remains data-authoritative. ListView's reducer oracle reads the current `DataSource`-projected `RowId` order; the callback layer owns no order or identity map.
- **Row-axis focus** is the single `OrderedSelectionState::focus_key` navigation cursor.
- **Cell focus** is the `FocusState` concept governed by SPEC-HAL-175. Row-axis focus does not replace or mutate cell focus.
- **Widget focus** remains framework-owned. A focused `RowId` is not a focused widget.
- **Activation** is an explicit open, run, invoke, or command semantic represented by `ActivationIntent`.

The focused-row callback observes row-axis focus only. It is not a selection callback and must never emit activation. The activation callback remains independent and fires only for `ActivationIntent::Activate`.

---

## 3. Admitted Public API

ListView may expose exactly these additional consumer APIs:

```rust
pub fn set_intent_policy(&mut self, policy: TabularIntentPolicy) -> bool;
pub fn intent_policy(&self) -> TabularIntentPolicy;
pub fn focused_row(&self) -> Option<RowId>;
pub fn set_focused_row_callback<F>(&mut self, callback: F)
where
    F: Fn(Option<RowId>) + 'static;
```

`set_intent_policy` configures the one existing `TabularIntentPolicy` instance owned by ListView and synchronizes its selection mode and interaction model into the existing ordered-selection state. It does not create a widget-local shadow policy. Configuration is accepted only before the first routed row interaction locks the ordered-selection interaction model. The method returns `false` when a different policy is requested after that lock; it must not partially apply the request.

`focused_row` is a read-only identity query. It exposes no mutable authority and no index.

`set_focused_row_callback` installs one consumer callback. This is not a general listener registry, event source, intent interceptor, or observer graph.

All other callback, listener, extension, and intent-interception prohibitions in SPEC-HAL-193 remain binding.

---

## 4. Notification Contract

The focused-row callback:

1. receives `Option<RowId>` only;
2. fires after a committed ListView event changes row-axis focus;
3. covers pointer row interaction and ListView-owned keyboard navigation;
4. fires at most once for one routed event;
5. does not fire when the focused `RowId` is unchanged;
6. runs only after every internal `RefCell` borrow used for dispatch has been released;
7. may enqueue the identity into a consumer-owned pending action/event buffer that is drained through the lawful application update path.

The callback must not directly mutate Halcyon `AppState`, `WidgetTree`, other widgets, layout state, navigation, or focus during event routing. It must not expose row indices, geometry, realization slots, widget references, mutable substrate access, or event reconstruction data.

---

## 5. Intent Policy and Activation

`TabularIntentPolicy::single()` remains the canonical single-selection/click-activation preset from SPEC-HAL-200.

`TabularIntentPolicy::multi()` preserves ListView's established Shift-range drag behavior by using `DragPolicy::RangeOnDrag`. Every drag move is interpreted through `IntentInput::DragMove`; widget handlers must not construct `SelectionIntent` directly.

When pointer interpretation produces `ActivationIntent::Activate` under `ActivationMode::OnClick`, ListView must invoke the existing activation callback after internal borrows are released. Enter and `OnDoubleClick` activation behavior must remain unchanged.

Focused-row notification and activation may both result from the same pointer event, but they remain separate callbacks with separate meanings.

---

## 6. Invariants

- **INV-347-IDENTITY-1:** Every focused-row notification is `Option<RowId>`. No index or coordinate API is admitted.
- **INV-347-AUTHORITY-1:** The callback observes the existing reducer-owned row-axis focus stored once in `ListViewCore`. The callback layer stores no duplicate focus or selection state.
- **INV-347-BORROW-1:** Consumer callbacks run only after ListView's internal `RefCell` borrows are released.
- **INV-347-DISTINCTION-1:** Focused-row observation never implies activation, and activation never substitutes for focused-row observation.
- **INV-347-POLICY-1:** ListView owns exactly one `TabularIntentPolicy`; public configuration replaces that value and synchronizes the existing ordered-selection configuration.
- **INV-347-POLICY-LOCK-1:** The first routed row interaction locks policy-backed selection configuration. Later different-policy requests fail atomically.
- **INV-347-DRAG-1:** Range drag routes through `IntentInput::DragMove` and `TabularIntentPolicy::interpret()` before reducer dispatch.
- **INV-347-PRESENTATION-1:** A routed selection or focused-row change invalidates the exact retained `ListViewBody` paint fragment in the same event boundary. Callback-observed identity and the visible selection/focus projection must not diverge; unchanged geometry does not authorize ListView layout invalidation.
- **INV-347-CLOSED-1:** ListView remains a closed composite under SPEC-HAL-192. No child extension point, pub/sub system, or authority projection is introduced.

---

## 7. Forbidden Behaviors

- Geometry or coordinate hit-testing outside ListView's existing owner event path.
- Visible-index inference or persisted row-index identity.
- Consumer reconstruction of pointer or keyboard events.
- Direct construction of selection or activation intents in ListView event handlers, except the exact contextual SelectRow dispatch adopted by section 10 and HAL-200 section 16.
- A duplicate selection, focus, or activation state owned by the callback layer.
- Callback invocation while `ListViewCore` is mutably or immutably borrowed.
- Reusing the activation callback as the focused-row observer.
- Generic listener lists, intent interception, or consumer mutation of ListView authority.

---

## 8. Verification

Mechanical tests must prove:

1. one primary click under `TabularIntentPolicy::single()` selects/focuses the identity and immediately emits the focused `RowId`;
2. the same click delivers `OnClick` activation through the existing activation callback;
3. Up, Down, Home, End, PageUp, PageDown, and admitted capture-mode j/k navigation emit the resulting focused `RowId` without Enter;
4. a focused-row callback can re-enter ListView core reads without a borrow panic;
5. Enter and double-click activation behavior remains intact;
6. no callback is emitted for an unchanged focused `RowId`.
7. range drag is policy-interpreted and emits focused `RowId` changes without direct intent construction;
8. policy configuration succeeds before interaction and a different policy fails atomically after the first routed interaction;
9. pointer and keyboard selection changes repaint the retained body without layout, preserve every projected row, and leave an unchanged re-selection paint-clean.

## 9. Read-only selected-row cardinality — 2026-11-29

The TODO reference example must demonstrate actual multi-row selection while retaining an independent single-task inspector; section 12 governs its explicit opening and target. Admit one additional read-only consumer query, `pub fn selection_count(&self) -> usize`, delegating directly to the existing `ListViewCore.selection.selection_count()`. It reports the cardinality of the current reducer-owned selected-key set (the working set when transactional selection is in effect), not the focused row, realized rows, provider extent, or inferred pointer history. No allocation, selection mutation, new stored state, callback, or mutable exposure of the core is admitted. This narrowly extends the closed public surface in section 3 and HAL-193; all other section 2/4/6/7 distinctions remain binding. Test real Multi-policy click, Ctrl/Cmd toggle, Shift range, range drag and residual Escape using the existing actual input path, with correct count including unchanged focus/changed selection and preservation of existing single-policy behavior. No change to reducer, row-order, activation or capture semantics.

## 10. Adopted: contextual row invocation (2026-11-30)

**Binding, scoped additive API; contextual-selection amendment.** The maintainer's explicit contextual-selection direction supersedes the earlier independent single-target prohibition in sections 10-11. A secondary invocation on a member of the current selection targets that entire selection. An invocation on an unselected row first transfers selection to that row and targets the resulting singleton. The existing ListViewBody remains the sole hit-test owner; no Screen hit route, consumer geometry reconstruction, second selection owner or primary activation is admitted.

Admit exactly one additional public setter:

```rust
pub fn set_row_context_callback<F>(&mut self, callback: F)
where
    F: Fn(RowId, crate::core::math::Point, &[RowId]) + 'static;
```

The arguments are the invocation row, the original canonical global logical point, and the immutable invocation target set. The point serves only as the explicit HAL-217 menu anchor. ListViewCore may hold one optional callback; ordinary replacement is configuration, and absence preserves existing input behavior. No generic listener or intent interception mechanism is admitted.

Admit only an ordinary routed secondary PointerDown in the live ListViewBody: Target on the body or Bubble from a descendant that did not consume the event. Resolve and validate the exact RowId through the existing realized row projection and canonical scroll-adjusted hit-test. Never invoke in Capture phase, from an unrelated captured pointer route, descendant popup/overlay, separator, expansion content, active resize/reorder/range drag, outside the body viewport, empty/header area, or an invalid/unrealized provider row. A descendant editor's handled contextual input has priority. Consume an admitted event once; no invocation on Up, move, hover or a second dispatch phase.

Within that owner, inspect the existing reducer-owned selection. If the hit RowId is already selected, preserve the complete selection, row focus and anchor; do not move focus to the invocation row. Otherwise dispatch exactly one existing `TabularIntent::Selection(SelectionIntent::SelectRow { row_id })` through the existing ListViewCore intent dispatcher and ordered-selection reducer, without a separate forced-focus argument. The reducer owns the resulting singleton selection, focus and anchor. Do not write selection fields directly, synthesize a primary click, interpret contextual modifier keys as toggle/range gestures, or emit an ActivationIntent. Section 16 of HAL-200 admits only this fixed contextual mapping as the scoped exception to its ordinary policy chain and to section 7's direct-intent prohibition. All ordinary primary, keyboard and range-drag policy interpretation and the existing interaction-policy lock remain unchanged.

Capture the target identities at that invocation boundary, before releasing the event to later input or delivering callbacks. For an already-selected hit, the snapshot contains every identity in the reducer-owned selected-key set, including selected rows outside the viewport or excluded from the current visible projection. For an unselected hit, it contains exactly the newly selected RowId. The set is nonempty, unique, includes the invocation row, and is delivered in ascending `RowId::raw()` order. Stable identity determines this serialization order; current row indices and provider order do not. This is an immutable event snapshot, not another live selection owner.

Release all core borrows before callback delivery. Deliver the existing ordinary selection/focused-row notifications first, at most once for an actual change, then deliver the contextual callback once with the captured snapshot. Invalidate the actual body paint when ordinary selection/focus presentation changes; unchanged presentation does not create layout work. The borrowed target slice is valid only for the callback. A consumer that queues application work must copy its identities into an owned immutable snapshot during that callback. Neither callback opens a modal, mutates domain data or performs primary activation during routing.

At the existing application-owned post-route settlement boundary, validate the entire captured set before opening a fresh HAL-217 ContextMenu. The application owns its command facts and may not replace the target set with later selection, focus, an index lookup, the decorative context row, or the currently visible subset. Validate all identities before command effects and again before confirmed deletion. If any target no longer exists or fails the actual domain admission contract, refuse the entire operation; never silently drop that member, retarget, or partially execute. Viewport visibility, filtering, sorting and realization alone do not retire a still-existing selected identity (PM-001). Dismiss stale sessions through the existing menu lifecycle. Closing or declining the menu does not roll back the already completed contextual selection transfer.

**Canonical TODO consumer.** Context-menu captions are exactly `Duplicate`, `Mark completed` or `Reopen`, and `Delete`, with no appended task title. Capture completion facts for the whole immutable TaskId set. Show `Reopen` only when every captured task is completed; otherwise show `Mark completed`. The chosen completion command carries one explicit resulting boolean for every target, not a per-task toggle. Changed command-defining facts retire the stale menu instead of recomputing its command or targets. Use one shared target-set command reducer for contextual commands and the existing focused-task Actions commands. Duplicate invokes the existing domain duplicate operation once per captured identity; delete uses one confirmation retaining the exact set and revalidates the whole set before effects. Preserve existing per-task model and draft semantics. The ordinary Actions dropdown remains focused-task-only and retains its existing labels, including its already authorized focused-title disambiguation during multiselection.

HAL-193's external lock is overturned only for the exact callback above. Verify actual routed selected-member and unselected-row invocation, preserved versus changed focus, immutable full-set capture, callback order/reentrancy, scroll/provider reorder, descendant editor/overlay priority and excluded hit regions. Prove no primary activation even under OnClick, no duplicate invocation, unchanged ordinary input, whole-set command admission including hidden selected identities, one delete confirmation, and ordinary native/WASM operation. Earlier independent single-target context evidence is superseded for the changed semantics; unchanged owner and rendering evidence may be reused with its original source identity.

## 11. Adopted: contextual row presentation (2026-11-30)

**Binding presentation of section 10's invocation anchor.** Keep the actual right-clicked row visually identifiable while its context menu is open. The tint identifies where the menu was invoked; the immutable target set in section 10 alone defines command scope. Existing selection paint continues to show the selected group. This section does not prohibit the explicit selection transfer required by section 10.

Admit `pub fn set_context_row(&mut self, row: Option<RowId>) -> bool` as one additional presentation-only setter. The application owns the menu session; ListViewCore retains at most one optional invocation RowId as its decorative projection, not a second selection or command authority. Return whether this projection actually changed. The application calls the setter at its ordinary post-route settlement boundary and marks the actual mounted ListViewBody paint dirty on change. Equal projection causes no invalidation. The setter does not query or mutate selection, focus, layout, provider data or child identity, and emits no callback. Only current admitted realized row geometry displays the cue; no index, screen-coordinate state, or hover/capture dependence is admitted.

At the existing ListViewBody row fill and row-state overlay passes, the invocation anchor takes fill precedence over selected/hovered/ordinary row colors. Use the existing active row_selected theme color blended toward theme.colors.accents.primary by 0.20 through the existing Color::lerp; other rows keep their existing active/inactive selection and hover semantics. The cue remains visible when the menu owns focus and the pointer moves into the menu. Preserve actual row cursor, text and cell content, HAL-391 shared-edge priority, full-surface Bool face exclusions, clip/scroll and all existing hit geometry. No new border layer, overlay widget, cell-specific exception or global theme change.

Publish the cue only for an admitted menu. Clear it on menu command selection, outside dismissal, Escape, stale/retired target set, modal abandonment, remount or screen leave through existing session settlement. A new menu cannot inherit an old cue. Clearing the cue never restores previous selection or focus: a selected-member invocation retains the existing group/focus, and an unselected-row invocation retains its new singleton/focus after dismissal. Preserve inspector drafts in both cases. Verify both transitions, an invocation row distinct from the focused row, the cue while the pointer is over the menu, actual group command execution and every exit in Light/Dark. HAL-193 admits only this presentation setter; all unrelated HAL-391 rules remain binding.

## 12. Adopted: explicit TODO inspector activation (2026-12-01)

**Binding for the TODO consumer.** The maintainer directs row double-click to open the inspector because selection and Shift-range drag must not reveal the panel and move task-cell editors under the pointer. This replaces only the earlier focus-following inspector integration in section 9. Framework selection, row focus, callback contracts, inline editing and sections 10-11 remain unchanged.

Configure the existing task ListView once with the canonical multi-selection policy and its existing `ActivationMode::OnDoubleClick`. A nonempty focused-row notification updates the existing focused-task application projection and Actions availability only; the existing empty-focus dismissal is retained below. The independent activation callback queues an explicit inspect TaskId through the existing application action buffer. Consume it after routing and internal borrows have ended. The existing Enter activation remains the keyboard path. Do not reconstruct double-clicks, add timers, intercept Screen input, introduce a hit route or modify the shared policy/reducer.

The application owns one explicit optional inspected TaskId, initially absent, distinct from reducer-owned selection and the focused-task projection. An admitted activation opens or retargets the existing TaskForm to that exact live, currently visible task. Repeated activation of the same target preserves its retained form and draft. Single click, Ctrl/Cmd toggle, Shift range, range drag, ordinary row navigation and secondary contextual selection do not open or retarget the inspector. An already opened form remains associated with its inspected task while selection and focus move. Actions remains scoped to the focused task; context commands retain their immutable invocation set. Neither command scope follows the inspected task.

Keep all drafts in the existing Planner per-task store. Capture edits for the old form owner before explicit retargeting. Apply, Cancel, completion and field callbacks address the inspected TaskId that owns those controls, never a later focused task. Projection must recognize a changed inspected identity even when the Planner editor revision is equal; identity and revision are separate inputs. No artificial domain revision, second draft store, widget replacement on every focus change or selection reset is admitted.

Retain existing dismissal and availability behavior: the ordinary empty focused-row notification, including row Escape after popup/editor precedence, dismisses the inspector through the existing queued ClearCurrent settlement while retaining all per-task drafts. A later selection alone does not reopen it. If the inspected task ceases to exist or leaves the current filtered task projection, retire that displayed inspector target at the normal application settlement/projection boundary. Do not silently substitute the new focus or automatically reopen when the task becomes visible again. Preserve retained task-list, body, scrolling and selection identities when the panel opens or retires; use the existing split/form composition. Existing editor and popup routing retains priority, and ordinary selection cannot create a layout transition merely to expose the inspector.

Update the application instruction and tour step 4 to state double-click opening while preserving the existing explicit tour action signals and inspector/list fallback anchor. Qualify through actual routed input: hidden inspector during single selection, multi-selection and Shift-range drag with unchanged task/editor geometry; double-click and Enter opening; a dirty opened task retained while another row/group gains focus; explicit retarget with correct per-task Apply/Cancel; retirement on filter/delete; and continued inline Choice/DateTimePicker, contextual selection and focused Actions behavior. Include representative native product-window evidence and the ordinary WASM source check. This amendment introduces no new public API or framework behavior.

## 13. Application subject cue in a closed ListView (2026-12-30)

**Status.** Binding additive scope. The current domain subject of another view may outlive keyboard focus and the list's current selection. The two can differ, for example when a detail form still describes one object while an operator visits a cell elsewhere. That association is owned by the application. The table must neither derive it from a check mark nor treat it as command authorization.

Expose a changed-only setter on the existing ListView for a single optional subject RowId. Store at most one full identity as presentation. No additional collection, provider traversal, child item, order, coordinate, availability rule or user notification. Do not query or change the selection, anchor, active column, key focus, Capture, editor lifetime, activation, context invocation or reveal. No setter call selects a row or synthesizes user input. An equal input has no effect. A change requires local body paint only. The caller projects the current subject at ordinary settlement and clears it when the application association ends. A row outside the currently realized projection produces no mark. Missing data cannot reveal an older subject's text or glyph. Never match by ordinal. Keep §11's context row independent.

Resolve a subtle subject band once at the existing full-row background owner. Existing context invocation, selection and hover have their existing precedence. Keep ordinary selected and inactive ink distinct, giving a subject with no competing row state the stock inactive selection material. Draw a thin neutral inset of three logical pixels at the visible start of that row, independent of horizontal scroll and with existing cell and row clips. Preserve the focus cursor, ordinary selection indication, validation and pending cues, cell seams, pinned edges and resident affordances. Do not tint unrelated grid rows or cover the content of a resident editor. This opt-in cue uses identical geometry in Light and Dark. Absence preserves all existing output. No second background painted from individual cells.

Verify changed and equal updates, absence, off-window subjects, surviving and removed identities across reorder and filter, both palettes, pinned and horizontally scrolled content, a distinct focused row, selection, context invocation and checkbox control. Verify that setting or clearing the subject never requests layout, alters interaction, emits input or changes command targets. Respect the HAL-192 and HAL-193 closed composite.
