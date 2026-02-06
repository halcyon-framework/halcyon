# Audit Report: List v1 vs List2 Semantic Comparison (Historical)

**Date:** 2026-01-27
**Scope:** Fact-based audit of List v1 and List2 semantic behavior
**Status:** HISTORICAL — List v1 deleted, List2 renamed to List (2026-02-06)
**Authority:** RFC-HAL-001, RFC-HAL-002, RFC-HAL-118/118A, RFC-HAL-131/131A/131B/131C/131D, RFC-HAL-135/135A/135B, RFC-HAL-136, RFC-HAL-164-178

---

## Axis A: Virtualization & Scrolling

### List v1 — Observed Behavior

**Code location:** `src/widgets/list.rs:165-316`, `src/widgets/list.rs:1268-1320`

1. **Visible range computation:**
   - Fixed-height mode: `compute_visible_range_fixed_height()` uses `scroll_y / item_height` (line 165-182)
   - Variable-height mode: `compute_visible_range_variable_height()` uses binary search on `cumulative_y` (line 184-261)

2. **Realized range computation:**
   - `compute_realized_range_from_visible()` applies symmetric prefetch (`PREFETCH_ITEMS = 2`) to visible_range (line 378-425)
   - Prefetch clamped to `[0, item_count]`

3. **Scroll position authority:**
   - `scroll_y` stored in List widget (line 656)
   - Updated via `update_visible_range_from_scroll()` (line 1268-1320)
   - Phase guard: only callable during `ListPhase::ScrollCompute`

4. **Content size:**
   - Fixed-height: `item_count * item_height`
   - Variable-height: `cumulative_y[item_count]` (total measured height)

5. **Viewport relationship:**
   - `cached_viewport_height` from `constraints.max_height` during layout
   - `layout_bounds.height = min(content_height, viewport_height)`

### List2 — Observed Behavior

**Code location:** `src/widgets/list2.rs:247-269`, `src/widgets/list2.rs:1036-1071`

1. **Visible range computation:**
   - NOT computed internally — List2 stores `visible_range` but it defaults to `0..item_count` (line 65, 172)
   - Delegates realization to TabularSubstrate's body domain via `prepare_frame()` (line 1066)

2. **Realized range computation:**
   - No direct prefetch logic
   - TabularSubstrate's `BodyDomain.realize_viewport_sorted()` handles row realization

3. **Scroll position authority:**
   - `scroll_y` stored in both List2 (line 74) AND TabularSubstrate (via `set_scroll_y`)
   - `set_scroll_y()` forwards to TabularSubstrate (line 249-253)
   - `scroll_y()` returns TabularSubstrate's value as authoritative (line 256-259)

4. **Content size:**
   - `content_height = item_count * item_height` (line 1049)
   - Reports via `LayoutResult::new(layout_bounds, content_size)` (line 1070)

5. **Viewport relationship:**
   - `viewport_height` cached from `constraints.max_height` (line 1044-1046)
   - `layout_bounds.height = min(content_height, constraints.max_height)` (line 1054-1055)
   - **INV-LIST2-VIEWPORT-SIZED-WIDGET**: Layout bounds are viewport-clamped, not content-sized

### Delta

| Aspect | List v1 | List2 |
|--------|---------|-------|
| Visible range source | Computed from `scroll_y + viewport_height` | Stored, defaults to `0..item_count` |
| Prefetch policy | Symmetric ±2 items via pure helper | None (delegates to TabularSubstrate) |
| Scroll authority | Single authority (List-owned) | Dual storage (List2 + TabularSubstrate forwarding) |
| Realization trigger | Layout computes `realized_range` from `visible_range` | `prepare_frame()` delegates to TabularSubstrate |
| Phase guards | Explicit `ListPhase` enum (ScrollCompute/LayoutApply) | None |

### RFC Alignment

- **RFC-HAL-131A (Scroll Substrate):** List v1 compliant. List2 partially compliant — scroll forwarding is correct but `visible_range` is not dynamically computed.
- **RFC-HAL-131B (Realization):** List v1 has explicit prefetch per RFC. List2 delegates to TabularSubstrate which has its own realization model (RFC-HAL-167).

### Classification

**Regression vs List v1** — List2 does not compute `visible_range` from scroll offset. The `visible_range` field exists but defaults to full range, which could affect virtualization effectiveness when external scroll sync is used.

---

## Axis B: Coordinate & Hit-Test Semantics

### List v1 — Observed Behavior

**Code location:** `src/widgets/list.rs:1196-1241`, `src/widgets/list.rs:2792`

1. **Hit-test computation:**
   ```rust
   fn hit_test_item(&self, local_y: f32) -> Option<usize> {
       // Bounds check: local_y must be within viewport
       if local_y < 0.0 || local_y >= self.layout_bounds.height || self.item_count == 0 {
           return None;
       }
       // Convert viewport-relative to content-relative coordinate
       let content_y = self.scroll_y + local_y;
       // Fixed-height mode: simple division
       let index = (content_y / self.item_height).floor() as usize;
   }
   ```

2. **Coordinate source:**
   - `local_y = pe.global_pos.1 - rect.y` (line 2792)
   - `rect` obtained from `cx.widget_global_rect()` — authoritative widget bounds

3. **Scroll compensation:**
   - Applied inside `hit_test_item()`: `content_y = scroll_y + local_y`

### List2 — Observed Behavior

**Code location:** `src/widgets/list2.rs:754-771`, `src/widgets/list2.rs:1159-1160`

1. **Hit-test computation:**
   ```rust
   fn hit_test_item(&self, viewport_y: f32) -> Option<usize> {
       // INV-ROW-GEOM-SINGLE-SOURCE: Delegate to TabularSubstrate.
       // TabularSubstrate.hit_test_row_id_viewport_y adds scroll_y to convert to content space.
       let row_id = self.tabular.hit_test_row_id_viewport_y(viewport_y)?;
       // Convert RowId back to index via our row_ids mapping
       self.row_id_to_index(row_id)
   }
   ```

2. **Coordinate source:**
   - `viewport_local_y = pe.global_pos.1 - rect.y` (line 1160)
   - Same authoritative source as List v1

3. **Scroll compensation:**
   - Delegated to TabularSubstrate's `hit_test_row_id_viewport_y()` — scroll added internally

### Delta

| Aspect | List v1 | List2 |
|--------|---------|-------|
| Hit-test implementation | Direct calculation in List | Delegation to TabularSubstrate |
| Scroll compensation | List adds `scroll_y + local_y` | TabularSubstrate adds scroll internally |
| Return type | `Option<usize>` (index) | `Option<usize>` (via RowId→index lookup) |
| Identity mapping | Index-based | RowId-based with index lookup |

### RFC Alignment

- **RFC-HAL-131C (Input Projection):** Both implementations provide `InputProjectionProvider`. List v1 uses index-based bounds, List2 uses RowId with index conversion.
- **RFC-HAL-164 (TabularSubstrate):** List2 correctly delegates to TabularSubstrate per INVARIANT-3 (no geometry mutation during input).

### Classification

**RFC-Compliant Difference** — Both achieve the same semantic result (viewport Y → logical index) but List2 correctly uses TabularSubstrate as the geometry authority per RFC-HAL-164/167.

---

## Axis C: Selection Semantics

### List v1 — Observed Behavior

**Code location:** `src/widgets/list.rs:1784-1815` (apply_selection), `src/widgets/list.rs:1817-1891` (dispatch), `src/widgets/list.rs:2033-2045` (handle_item_click)

1. **Plain Click (D.1):**
   - Routes through `apply_selection(index, SelectionIntent::Replace)`
   - In immediate mode: `ListAction::Click { index }` → `reduce_list()` clears selection, selects clicked, sets anchor
   - In transactional mode: `ListAction::FocusTo { index }` only (INV-SEL-TXN-POINTER-1)

2. **Ctrl/Cmd Click (D.2):**
   - Direct dispatch: `ListAction::CtrlClick { index }`
   - Toggles selection, anchor unchanged
   - `ctrl_click_handled_index` prevents double dispatch

3. **Shift+Click (D.3):**
   - Direct dispatch: `ListAction::ShiftClick { index }`
   - Uses persistent anchor from `ListState.anchor_id`
   - Range computed via `state.compute_range_selection()`

4. **Shift+Drag (D.4-D.6):**
   - `drag_active`, `drag_anchor`, `drag_last_index`, `drag_did_extend` in List widget
   - Drag start: sets transient `drag_anchor`, no selection
   - Drag move: `ListAction::DragSelect { anchor, index }` uses drag_anchor
   - Drag end: `ListAction::DragEnd` clears range session

5. **Anchor semantics:**
   - Persistent anchor: `ListState.anchor_id: Option<LogicalItemId>`
   - Drag anchor: `List.drag_anchor: Option<usize>` (transient)
   - INV-LIST-SEL-NO-ANCHOR-MUTATION: Persistent anchor unchanged during drag

### List2 — Observed Behavior

**Code location:** `src/widgets/list2.rs:502-628` (action methods), `src/widgets/list2.rs:1146-1276` (handle_event)

1. **Plain Click (D.1):**
   - `action_click(index)` → ends range session, dispatches `SelectionIntent::SelectRow { row_id }`
   - Sets focus via `FocusIntent::RequestFocus`
   - In transactional mode: `action_focus_to(index)` only

2. **Ctrl/Cmd Click (D.2):**
   - `action_ctrl_click(index)` → ends range session, dispatches `SelectionIntent::ToggleRow { row_id }`
   - Sets focus

3. **Shift+Click (D.3):**
   - `action_shift_click(index)` → computes anchor from persistent or focused or first selected
   - Begins range session, applies via `SetSelection` intent

4. **Shift+Drag (D.4-D.6):**
   - `drag_active`, `drag_anchor`, `drag_last_index`, `drag_did_extend` in List2
   - `action_drag_select(anchor, index)` → begins/updates range session
   - `action_drag_end()` → ends range session

5. **Anchor semantics:**
   - Persistent anchor: `TabularSubstrate.SelectionState.anchor: Option<RowId>`
   - Range anchor: `List2.range_anchor: Option<RowId>` (for range session)
   - Drag anchor: `List2.drag_anchor: Option<usize>` (transient index)

### Delta

| Aspect | List v1 | List2 |
|--------|---------|-------|
| Selection dispatch | `ListAction` enum → `reduce_list()` | `TabularIntent` → `TabularSubstrate.handle_intent()` |
| Identity type | `LogicalItemId` (u64) | `RowId` (custom struct) |
| Range computation | `ListState.compute_range_selection()` | `List2.apply_range_session()` with base ∪ range union |
| Anchor fallback chain | anchor → focused → first selected | anchor → focused → first selected (same) |
| Double-dispatch guard | `ctrl_click_handled_index` | None observed |

### RFC Alignment

- **RFC-HAL-135 (Selection Gestures):** Both implement D.1-D.6 with correct anchor separation.
- **RFC-HAL-135A (Selection Policy):** Both implement correct anchor stability rules.
- **RFC-HAL-178 (TabularSubstrate Selection):** List2 correctly uses `SelectionIntent` intents per RFC.

### Classification

**RFC-Compliant Difference** — Both implement the same selection semantics but via different dispatch mechanisms. The key difference is List2 uses TabularSubstrate's identity-sticky selection (RFC-HAL-178) while List v1 uses index-based LogicalItemId.

---

## Axis D: Focus Semantics

### List v1 — Observed Behavior

**Code location:** `src/widgets/list.rs:1401-1408` (focused_index), `src/widgets/list.rs:1886-1890` (scroll intent)

1. **Focus storage:**
   - `ListState.focused_id: Option<LogicalItemId>`
   - Single focus (row-level), no cell concept

2. **Focus on click:**
   - `ListAction::Click` sets focus to clicked item
   - `ListAction::FocusTo` sets focus without selection change

3. **Keyboard navigation:**
   - Arrow keys: `ListAction::FocusUp/Down/Home/End/PageUp/PageDown`
   - In immediate mode: navigation also selects
   - In transactional mode: `MoveFocus*` actions (focus only)

4. **Focus scroll:**
   - `pending_scroll_intent` set on focus change
   - Only for keyboard navigation, NOT for click (INV-CLICK-NO-FOCUS-REPOSITION)

5. **Focus survival:**
   - Survives realization churn (RFC-HAL-131D)
   - Based on `LogicalItemId`, not widget reference

### List2 — Observed Behavior

**Code location:** `src/widgets/list2.rs:392-411` (focus accessors), `src/widgets/list2.rs:638-646` (set_focus)

1. **Focus storage:**
   - `TabularSubstrate.FocusState.focused: Option<CellId>`
   - `CellId = { row_id: RowId, column_id: ColumnId }` (cell-level)
   - List2 uses single column, so effectively row-level

2. **Focus on click:**
   - `action_click()` calls `set_focus(index)` → `FocusIntent::RequestFocus`

3. **Keyboard navigation:**
   - Mirror of List v1 structure via `handle_nav_*` methods
   - Routes to `handle_focus_direction()`, `handle_extend_direction()`, etc.

4. **Focus scroll:**
   - No `pending_scroll_intent` observed in List2
   - Unclear if auto-scroll on focus change is implemented

5. **Focus survival:**
   - CellId is identity-sticky (RFC-HAL-175)
   - Survives sort/tree/scroll per RFC-HAL-175 INV-175-5

### Delta

| Aspect | List v1 | List2 |
|--------|---------|-------|
| Focus unit | Row (`LogicalItemId`) | Cell (`CellId` = RowId + ColumnId) |
| Focus dispatch | `ListAction::FocusTo` | `FocusIntent::RequestFocus` |
| Auto-scroll on nav | Yes (`pending_scroll_intent`) | Not observed |
| Focus clearing on range | Per RFC-HAL-135 D.6 | Per `finalize_range_selection()` |

### RFC Alignment

- **RFC-HAL-131D (Selection/Focus Projection):** List v1 compliant with LogicalItemId. List2 uses RFC-HAL-175 cell focus model.
- **RFC-HAL-175 (TabularSubstrate Focus):** List2 correctly uses CellId for focus.

### Classification

**RFC-Compliant Difference** — List2 uses TabularSubstrate's cell-level focus model (RFC-HAL-175), while List v1 uses row-level focus (RFC-HAL-131D). Both are RFC-compliant within their respective architectures.

**Potential Regression** — List2 does not appear to implement auto-scroll on keyboard navigation (`pending_scroll_intent` missing). This may be a functional gap.

---

## Axis E: Activation Semantics

### List v1 — Observed Behavior

**Code location:** `src/widgets/list.rs:1830-1835` (activation callback), `src/widgets/list.rs:2963`

1. **Activation triggers:**
   - `ListAction::Activate` triggered by Enter key or double-click
   - Fires `on_activate` callback with focused index

2. **Activation suppression:**
   - After drag extension: `drag_did_extend == true` → no activation (line 2963)
   - Shift gestures: INV-LIST-ACTIVATE-2 — never activate
   - Handled via explicit check in PointerUp handler

3. **Transactional mode:**
   - Enter does NOT commit transaction (INV-SEL-TXN-KBD-5)
   - Activation separate from commit

### List2 — Observed Behavior

**Code location:** `src/widgets/list2.rs:613-619` (action_activate), `src/widgets/list2.rs:1253-1254`

1. **Activation triggers:**
   - `action_activate()` called by Enter key or `on_keyboard_activate()`
   - Fires `on_activate` callback with focused index

2. **Activation suppression:**
   - After drag extension: checks `drag_did_extend` before allowing activation (line 1244)
   - Shift gestures: `return true` after drag handling prevents activation (line 1254)

3. **Transactional mode:**
   - Enter triggers `action_activate()` which does NOT commit transaction
   - Same as List v1

### Delta

| Aspect | List v1 | List2 |
|--------|---------|-------|
| Activation dispatch | `ListAction::Activate` | `action_activate()` direct call |
| Drag suppression | `drag_did_extend` check | `drag_did_extend` check (same) |
| Shift suppression | Early return after drag handling | Early return after drag handling (same) |

### RFC Alignment

- **RFC-HAL-135 Section F (Activation):** Both compliant with INV-LIST-ACTIVATE-1/2.
- **RFC-HAL-136 Section F (Commit):** Both correctly separate activation from commit.

### Classification

**RFC-Compliant Equivalence** — Both implementations have equivalent activation semantics.

---

## Axis F: Realization vs State Authority

### List v1 — Observed Behavior

**Code location:** `src/widgets/list.rs:820-835` (sync_visual_snapshot), RFC-HAL-131D

1. **State authority:**
   - `ListState` is authoritative for selection, focus, anchor
   - `ListVisualSnapshot` is derived read-only copy for rendering

2. **Widget storage:**
   - ListItem widgets do NOT store selection/focus (INV-REALIZATION-VIEW-1)
   - Visual state derived via `item_visual_state(index)` callback

3. **Unrealized item state:**
   - Selection/focus survives unrealization (RFC-HAL-131D)
   - Based on LogicalItemId, not widget reference

4. **Implicit realization:**
   - INV-NO-IMPLICIT-REALIZE-1: State changes do NOT trigger realization
   - Selection changes do not force layout

### List2 — Observed Behavior

**Code location:** `src/widgets/list2.rs:354-377` (selection accessors)

1. **State authority:**
   - `TabularSubstrate.SelectionState` is authoritative (RFC-HAL-178)
   - `TabularSubstrate.FocusState` is authoritative (RFC-HAL-175)

2. **Widget storage:**
   - List2 does NOT compose child widgets (no ListItem)
   - Paints rows directly from `tabular.body().realized_rows()`
   - State derived from TabularSubstrate at paint time

3. **Unrealized item state:**
   - Selection is identity-sticky (INV-178-3)
   - Focus survives virtualization (INV-175-5)

4. **Implicit realization:**
   - No observed implicit realization from state changes
   - `prepare_frame()` realizes based on viewport, not selection

### Delta

| Aspect | List v1 | List2 |
|--------|---------|-------|
| Selection owner | ListState | TabularSubstrate.SelectionState |
| Focus owner | ListState | TabularSubstrate.FocusState |
| Child widgets | ListItem (via slot factory) | None (direct painting) |
| Visual derivation | Callback to ListVisualSnapshot | Direct query to TabularSubstrate state |
| Realization model | visible_range → realized_range → slots | TabularSubstrate.body().realize_viewport_sorted() |

### RFC Alignment

- **RFC-HAL-131D (State Projection):** List v1 uses LogicalItemId per RFC. List2 uses TabularSubstrate's RowId/CellId model.
- **RFC-HAL-178 (TabularSubstrate Selection):** List2 correctly delegates selection authority to TabularSubstrate.

### Classification

**RFC-Compliant Difference** — Different state ownership models, both RFC-compliant within their respective architectures. List2's approach aligns with RFC-HAL-164's intent that TabularSubstrate is a "structural coordinator" owning state.

---

## Summary of Findings

### RFC-Compliant Differences

1. **State authority model:** List v1 owns state in ListState; List2 delegates to TabularSubstrate. Both comply with their governing RFCs.
2. **Hit-test delegation:** List2 correctly delegates to TabularSubstrate per RFC-HAL-164.
3. **Focus granularity:** List2 uses cell-level focus (RFC-HAL-175); List v1 uses row-level focus (RFC-HAL-131D).
4. **Intent dispatch:** List2 uses TabularIntent system (RFC-HAL-177); List v1 uses ListAction reducer pattern.

### Potential Regressions

1. **Visible range computation:** List2 does not compute `visible_range` from scroll offset. The `visible_range` field defaults to `0..item_count` and is not updated by scroll changes (unlike List v1's `update_visible_range_from_scroll()`). This could affect virtualization efficiency.

2. **Auto-scroll on keyboard navigation:** List2 does not appear to implement `pending_scroll_intent` for focus-based scrolling. Keyboard navigation may not auto-scroll to reveal the focused item.

3. **Ctrl+Click double-dispatch guard:** List v1 has `ctrl_click_handled_index` to prevent double dispatch through capture phase and projected routing. List2 does not appear to have an equivalent guard.

### Unspecified by RFC

1. **Prefetch policy:** List2's prefetch behavior is delegated to TabularSubstrate's realization pipeline, which is not explicitly specified in RFC-HAL-167. The prefetch quantum may differ from List v1's fixed ±2 items.

2. **Phase guards:** List v1 has explicit `ListPhase` enum (ScrollCompute/LayoutApply) with invariant checks. List2 has no equivalent phase separation. This is not prohibited by RFC but reduces invariant enforcement.

### No Semantic Divergence

1. **Selection gesture semantics (D.1-D.6):** Both implement RFC-HAL-135 correctly.
2. **Anchor stability:** Both correctly separate persistent anchor from drag anchor.
3. **Activation suppression:** Both suppress activation after drag and for shift gestures.
4. **Transactional mode:** Both implement RFC-HAL-136 correctly.

---

## Conclusion

List2 is a structurally different implementation that delegates to TabularSubstrate for state authority and geometry. The semantic behaviors for selection, activation, and focus are functionally equivalent to List v1 when operating through the TabularSubstrate intent system.

The primary areas of concern are:
1. Visible range computation (potential virtualization regression)
2. Auto-scroll on keyboard navigation (potential functional gap)
3. Phase separation (reduced invariant enforcement)

These differences require investigation to determine if they are intentional architectural changes or implementation gaps.

---

## Regression Resolution

### P1 — Visible Range Computation

**Classification: C (Intentional Architectural Change)**

**Justification:**

1. **Is `visible_range` in List2 semantically meaningful?**
   - The `visible_range` field in List2 (line 65) defaults to `0..item_count` and is only used for `InputProjectionProvider::realized_range()` (line 1422-1425).
   - This field is **vestigial** — it does not drive realization and is not updated by scroll changes.

2. **Does TabularSubstrate's realization pipeline fully subsume List v1's contract?**
   - **Yes.** TabularSubstrate.BodyDomain has:
     - `compute_visible_range()` (body.rs:173-211) — computes visible range from scroll_y and viewport height
     - `update_visible_range_from_scroll()` (body.rs:157-171) — updates cached visible range and returns true if changed
     - `realize_viewport_sorted()` (body.rs:261-347) — realizes only rows within [viewport_top, viewport_bottom]
   - List2's `update_visible_range_from_scroll()` (list2.rs:267-270) correctly forwards to TabularSubstrate.
   - The realization pipeline computes visibility from scroll offset identically to List v1 (body.rs:287-308).

3. **Observable scenario where List2 realizes differently?**
   - **None.** The realization decision is made in `realize_viewport_sorted()` using the same scroll_y + viewport_height logic as List v1.
   - TabularSubstrate does not realize rows outside the visible viewport (plus no prefetch — see U1).

**Evidence:**
- TabularSubstrate.BodyDomain.compute_visible_range() at body.rs:173-211 matches List v1's scroll→visible computation.
- TabularSubstrate.prepare_frame() at mod.rs:550-563 triggers realization with natural order.
- Realization bounds check at body.rs:287-314 uses `scroll_y` and `viewport.height`.

---

### P2 — Keyboard Focus Auto-Scroll

**Classification: B (Behavioral Regression vs List v1)**

**Justification:**

1. **When keyboard focus moves outside viewport in List2:**
   - TabularSubstrate does **not** scroll automatically.
   - List2 does **not** have `pending_scroll_intent` or equivalent.
   - Focus changes via `FocusIntent::RequestFocus` do not trigger scroll.

2. **Where is scroll authority?**
   - List v1: List widget sets `pending_scroll_intent` (list.rs:674), consumed by scroll sync.
   - List2/TabularSubstrate: No equivalent mechanism exists. TabularSubstrate's `set_scroll_y()` is passive.

3. **RFC coverage:**
   - RFC-HAL-131D specifies focus survival across realization but does not mandate auto-scroll.
   - However, List v1's `pending_scroll_intent` is a standard UX pattern (focused item should remain visible during keyboard navigation).

**Evidence:**
- List v1 sets `pending_scroll_intent` at list.rs:1884 for keyboard nav actions only (INV-CLICK-NO-FOCUS-REPOSITION).
- List2 has no `pending_scroll_intent` field or equivalent.
- TabularSubstrate has no `scroll_to_reveal` or focus-based scroll mechanism.

**Observable Impact:**
- User presses Down arrow repeatedly → focus moves beyond viewport → list does not scroll → focused item invisible.

---

### P3 — Ctrl+Click Double-Dispatch Guard

**Classification: D (Benign Difference — No Difference)**

**Justification:**

**The audit finding was incorrect.** List2 **does** have `ctrl_click_handled_index`:

1. **Field declaration:** list2.rs:107
   ```rust
   ctrl_click_handled_index: Option<usize>,
   ```

2. **Set in capture phase:** list2.rs:1204-1205
   ```rust
   self.action_ctrl_click(idx);
   self.ctrl_click_handled_index = Some(idx);
   ```

3. **Checked in projected routing:** list2.rs:1317-1322
   ```rust
   if ctrl_or_cmd {
       if self.ctrl_click_handled_index == Some(logical_index) {
           self.ctrl_click_handled_index = None;
       } else {
           self.action_ctrl_click(logical_index);
       }
   }
   ```

**Evidence:**
- The guard mechanism is identical to List v1 (list.rs:732, 2883, 3048-3053).
- No duplicate Ctrl+Click intents are dispatched.
- Selection toggle occurs exactly once per pointer interaction.

**Correction:** The audit table row "Double-dispatch guard | `ctrl_click_handled_index` | None observed" was **wrong**. List2 has the guard.

---

### U1 — Prefetch Policy Delegation

**Classification: D (Benign Difference)**

**Justification:**

1. **Is prefetch observable at the semantic layer?**
   - **No.** Prefetch affects only when widgets are instantiated/recycled during scroll.
   - Selection (RFC-HAL-178) and focus (RFC-HAL-175) are identity-sticky — they survive unrealization.
   - User never observes selection/focus loss due to prefetch policy.

2. **Does any RFC require symmetric prefetch?**
   - **No.** RFC-HAL-131B Section F describes prefetch as an implementation detail.
   - Prefetch quantum is not specified — implementations may vary.

3. **Does TabularSubstrate violate realization invariants under fast scroll?**
   - **No.** TabularSubstrate.BodyDomain.realize_viewport_sorted() correctly realizes rows within viewport bounds.
   - Selection/focus remain stable per RFC-HAL-178 INV-178-3 and RFC-HAL-175 INV-175-5.

**Evidence:**
- List v1: `PREFETCH_ITEMS = 2` (list.rs:156), applied in `compute_realized_range_from_visible()` (list.rs:378-425).
- TabularSubstrate: No prefetch — realizes exactly [viewport_top, viewport_bottom] (body.rs:287-314).
- Selection state is identity-based (RowId), not index-based — survives realization churn.

**Performance Note:** Lack of prefetch may cause visual "pop-in" during fast scroll, but this is UX polish, not semantic regression.

---

### U2 — Phase Guards Removal

**Classification: C (Intentional Architectural Change)**

**Justification:**

1. **Were List v1's phase guards enforcing semantic correctness or debug safety?**
   - List v1's `ListPhase` (ScrollCompute/LayoutApply) primarily enforced **debug safety** — preventing cross-phase mutation that could cause stale data.
   - Semantic correctness (selection, focus, realization) is enforced by other mechanisms.

2. **Are RFC-HAL-002 or RFC-HAL-131 invariants now unenforced?**
   - **No.** TabularSubstrate has its own guard system (mod.rs:296-305):
     - `FramePhaseGuard` — enforces geometry resolution timing (RFC-HAL-168)
     - `ColumnModelGuard` — prevents column mutation during input (RFC-HAL-164 INVARIANT-3)
     - `RowModelGuard` — prevents row mutation during sort (RFC-HAL-171 INVARIANT-SORT-4)
     - `SortProcessingGuard` — prevents identity instability during sort
   - These guards are more granular and specific to TabularSubstrate's invariants.

3. **Evidence of misuse?**
   - **None observed.** TabularSubstrate's guards enforce the relevant constraints.
   - Layout-time mutation: prevented by `ColumnModelGuard` and `RowModelGuard`.
   - Scroll-time realization: handled by `prepare_frame()` sequencing.
   - `prepare_frame()` guards geometry resolution (mod.rs:552) before realization (mod.rs:557-562).

**Evidence:**
- TabularSubstrate guards declared at mod.rs:296-305.
- `ColumnModelGuard.assert_mutation_allowed()` called in `add_column()`, `set_column_visible()`, etc.
- `SortProcessingGuard.assert_row_mutation_allowed()` called in `add_row()`, `clear_rows()`, tree operations.

---

## Summary

| Item | Classification | Justification |
|------|---------------|---------------|
| P1 — Visible Range | C (Intentional) | TabularSubstrate's realization pipeline subsumes List v1's scroll→visible→realized contract |
| P2 — Keyboard Auto-Scroll | **B (Regression)** | List2/TabularSubstrate lacks `pending_scroll_intent` — keyboard nav may leave focus outside viewport |
| P3 — Ctrl+Click Guard | D (No Difference) | **Audit error** — List2 has `ctrl_click_handled_index` identical to List v1 |
| U1 — Prefetch Policy | D (Benign) | Prefetch is performance-only; selection/focus are identity-sticky and survive |
| U2 — Phase Guards | C (Intentional) | TabularSubstrate has equivalent guards (FramePhaseGuard, ColumnModelGuard, RowModelGuard, SortProcessingGuard) |

**Actionable Finding:**
- **P2 is a behavioral regression** requiring implementation work.
- P1, U1, U2 are intentional architectural changes — no action needed.
- P3 was an audit error — no difference exists.

---

**END OF AUDIT**
