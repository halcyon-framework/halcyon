# SPEC-HAL-331: Cell Interaction Policy

### *Per-Cell Mount-Strategy and Display-Mode Capability Knobs for PropertyEditor*

**Author:** Daedalus
**Status:** Draft
**Extends:** SPEC-HAL-260A §11 (PropertyEditorPolicy)
**Depends on:**

- SPEC-HAL-002 (Constitution & Architectural Invariants)
- SPEC-HAL-260A (PropertyEditor) — §6.3 editor lifecycle, §11 interaction policy, §14.2 layout/paint phase
- SPEC-HAL-315 (Read-Only Text Selection) — for `DisplaySelection::Selectable` substrate; Phase 3 Label integration is the working implementation
- SPEC-HAL-328 (Keyboard Authority, Focus, and Capture)

---

# 1. Purpose

SPEC-HAL-260A §11 defines PE's PE-instance-wide interaction policy: one `EditTrigger`, one `PointerDownAction`, one `EditDisposition` for blur/click-elsewhere. The policy is correct as a default-setter for an entire PE instance, but it does not address two kinds of per-cell variation:

**1. Mount strategy.** PE's current model mounts the editor on edit-begin and unmounts on commit/cancel — the *display-then-edit* pattern (SPEC-HAL-260A §6.3). Some cells should never have a display widget at all: the editor IS the cell at all times. Forms, configuration panels, transient parameter input — the user expects every interactive field to be live, not gated behind a double-click.

**2. Display-mode capability.** When a cell is in display mode (which display-then-edit requires), the display widget might be inert text (read-only label) or it might support text selection (so the user can copy the displayed value without entering edit mode). SPEC-HAL-315 provides the selection substrate (Label integration landed in `4d5a14fe`); this SPEC routes it as a per-cell policy knob.

SPEC-HAL-260A §11's `EditTrigger` addresses *how* edit-begin happens when an editor is going to mount. It does not address whether display-then-edit is the right model for that cell at all, nor what the display widget exposes between edits. This SPEC adds those two axes as per-cell policy that overrides the PE-instance default through a deterministic resolution chain.

# 2. Design Principles

**DP-1: Layered resolution.** Each cell resolves its `CellInteractionPolicy` through a deterministic chain: PE-instance default → column default → cell-specific override → ReadOnly forced override. First non-`None` value wins. ReadOnly is the only forced override; everything else is a precedence cascade.

**DP-2: Three mount strategies, two display capabilities — orthogonal.** Mount strategy (`DisplayOnly` / `DisplayEditable` / `AlwaysEditor`) is one axis. Display-widget selection capability (`Inert` / `Selectable`) is a separate axis. They compose freely. `AlwaysEditor` cells have no display widget, so their selection axis has no effect for them; `DisplayOnly` cells may be selectable for copy-without-edit; `DisplayEditable` cells can be either.

**DP-3: Extend, do not collide.** SPEC-HAL-260A §11's `PropertyEditorPolicy` stays as-is. The existing `edit_trigger` field becomes the PE-instance default for cells that resolve to `DisplayEditable` and don't supply their own trigger. The new `cell_policy_default` field is additive.

**DP-4: Reuse SPEC-HAL-315.** `DisplaySelection::Selectable` maps to `TextSelectionPolicy::OnCapture` on Label. PE Body constructs the display widget with the derived policy; SPEC-HAL-315's substrate (already in production) handles all gesture, highlight, and clipboard concerns.

**DP-5: AlwaysEditor cells are not edit sessions.** `AlwaysEditor` cells participate in the row's normal materialized structure — the editor is the cell's permanent child, not a transient overlay. SPEC-HAL-260A §6.3 (editor mount-on-demand) and §7 (`edit_session`) do not apply to them.

---

# 3. Scope

## 3.1 In Scope

- `CellInteractionPolicy` struct (cell-level policy carrier).
- `CellMountStrategy` enum: `DisplayOnly` / `DisplayEditable` / `AlwaysEditor`.
- `DisplaySelection` enum: `Inert` / `Selectable`.
- §5 resolution layering: PE-instance → column → cell → ReadOnly forced override.
- §6 integration with SPEC-HAL-260A §11's `EditTrigger`: `DisplayEditable` cells take their effective trigger from the PE-instance `edit_trigger` (no per-cell trigger override in this SPEC; reserved for future).
- §6 integration with SPEC-HAL-315: `DisplaySelection::Selectable` → `TextSelectionPolicy::OnCapture` at display-widget construction.
- §6 Body branches: cell-materialization branch on `mount_strategy`; pointer-Down dispatch branch on resolved policy.
- §6.3 `AlwaysEditor` Escape contract (separate from the Phase B `DisplayEditable` capture-leave observation).

## 3.2 Out of Scope

- Per-row policy. Policy attaches to (column, cell-kind), not to rows.
- Cross-cell selection (selecting text across multiple cells). Per SPEC-HAL-315 FORBID-315-4, selection is single-widget.
- Generalization to ListView / TreeView cells. Their cell models differ; this SPEC governs PE only. Future tabular-substrate-level SPEC may lift this pattern.
- Per-cell `EditTrigger` override (e.g., one cell uses SingleClick while siblings use DoubleClick). Reserved for future extension via a `Option<EditTrigger>` field on `CellInteractionPolicy`.
- `PropertyValue::ReadOnly` archetype redesign. This SPEC interacts with ReadOnly via the §5 forced override; it does not modify the archetype itself.

---

# 4. Types

## 4.1 CellInteractionPolicy

```rust
/// Per-cell interaction policy. Resolved at cell-render time from the
/// layering chain (§5). Carries the mount strategy and the display-mode
/// capability axis.
///
/// SPEC-HAL-331 §4.1
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CellInteractionPolicy {
    pub mount_strategy: CellMountStrategy,
    pub display_selection: DisplaySelection,
}

impl Default for CellInteractionPolicy {
    fn default() -> Self {
        Self {
            mount_strategy: CellMountStrategy::DisplayEditable,
            display_selection: DisplaySelection::Inert,
        }
    }
}
```

## 4.2 CellMountStrategy

```rust
/// How a cell transitions between display and edit states.
///
/// SPEC-HAL-331 §4.2
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CellMountStrategy {
    /// Cell shows display widget only. Edit-begin gestures are rejected.
    /// Functionally equivalent to ReadOnly for that cell.
    DisplayOnly,

    /// Cell shows display widget by default; user gesture (per the
    /// PE-instance `edit_trigger` resolved through §11) escalates to
    /// editor mount. On commit/cancel, the editor unmounts and the
    /// display widget returns. The current SPEC-HAL-260A §6.3 model.
    DisplayEditable,

    /// Cell IS the editor widget at all times. No display widget mounts.
    /// The editor child is part of the row's materialized structure for
    /// the cell's lifetime. `edit_session` (§7) is not involved.
    /// Used for forms / configuration panels where every cell is
    /// permanently interactive.
    AlwaysEditor,
}
```

## 4.3 DisplaySelection

```rust
/// What the display widget exposes when the cell is in display mode.
/// Independent of mount strategy: `AlwaysEditor` cells have no display
/// widget, so this axis has no effect for them.
///
/// SPEC-HAL-331 §4.3
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DisplaySelection {
    /// Display text is non-selectable. Pointer interaction routes
    /// directly to cell-mode gestures (focus, edit-begin per trigger).
    /// Default.
    Inert,

    /// Display text supports SPEC-HAL-315 read-only text selection:
    /// drag-to-select, double-click word, triple-click line,
    /// Ctrl/Cmd+C copy, Ctrl/Cmd+A select-all, Escape clear.
    /// PE Body materializes the display widget with
    /// `TextSelectionPolicy::OnCapture` so selection is gated on the
    /// user explicitly entering capture mode on the cell —
    /// accidental drags during navigation do not start selection.
    Selectable,
}
```

---

# 5. Resolution Layering

The cell's effective `CellInteractionPolicy` is resolved at cell-materialization time through the following chain. First non-`None` value wins. Resolution is deterministic and side-effect-free.

1. **ReadOnly forced override.** If `Cell.editable` (per `CellSource::cell(row_id, column_id)`) is `false`, force `mount_strategy = DisplayOnly`. The `display_selection` field retains the value resolved through layers 2–4. ReadOnly cells can be selectable for copy.

2. **Cell-specific override.** *Reserved.* Future extension: `CellSource::cell_policy(row_id, column_id) -> Option<CellInteractionPolicy>` trait method. Not added in this SPEC; the layer is reserved so the resolution chain remains forward-compatible.

3. **Column default.** PE's column model gains an optional per-column policy: `column_policy: Option<CellInteractionPolicy>`. Set at column construction (`add_value_column_with_policy(...)`) or via a setter on `PropertyEditorCore` (`set_column_policy(column_id, policy)`). When `None`, falls through to layer 4.

4. **PE-instance default.** `PropertyEditorPolicy::cell_policy_default: CellInteractionPolicy` (new field on §11). Defaults to `CellInteractionPolicy::default()` (DisplayEditable + Inert), preserving current PE behavior for instances that don't override.

Body computes the resolved policy at cell-materialization time and uses it to drive mount strategy + display-widget construction. The resolved value is not cached in PE state (FORBID-331-1).

---

# 6. Body Integration

## 6.1 Cell-materialization branch

PE Body's cell materialization step (SPEC-HAL-260A §14.2 step 5 / step 6) gains a branch on the resolved `mount_strategy`:

| `mount_strategy` | Body's materialization action |
|---|---|
| `DisplayOnly` | Materialize display widget (Label) configured per `display_selection`. No editor mount. Edit-trigger handling disabled. |
| `DisplayEditable` | Materialize display widget. Current SPEC-HAL-260A §6.3 lifecycle applies. On `EditIntent::Begin`, mount editor; on commit/cancel, unmount editor and restore display widget. |
| `AlwaysEditor` | Materialize editor widget directly as the cell child. No display widget ever mounts. The editor's `on_exit` callback commits to the data source via `CellSource::commit_cell`. Editor is NOT unmounted on commit/cancel — Commit writes through and stays mounted; Cancel reverts the editor's internal state to the cell's current value and stays mounted. |

## 6.2 Pointer-Down dispatch branch

Body's pointer-Down handler (currently dispatching Selection + Column intents per the recently-amended INV-CELL-2 pathway) gains an early branch on the resolved policy:

| Cell's resolved policy | Pointer-Down behavior |
|---|---|
| `mount_strategy = AlwaysEditor` | Down event passes through to the editor child. PE emits no Selection / Column intent on its own. Editor handles all gestures. |
| `mount_strategy = DisplayEditable`, `edit_trigger = SingleClick` | Emit Selection + Column intents (current behavior) AND emit `EditIntent::Begin` from the same gesture. |
| `mount_strategy = DisplayEditable`, `edit_trigger = DoubleClick` | Current behavior. Down emits Selection + Column. DoubleClick (separate event) emits `EditIntent::Begin`. |
| `mount_strategy = DisplayEditable`, `edit_trigger = EnterOrI` or `ManualOnly` | Down emits Selection + Column. No edit-begin from pointer. |
| `mount_strategy = DisplayOnly`, `display_selection = Selectable` | Down routes to the display widget's selection gesture handler (SPEC-HAL-315 Phase 3 — already implemented in Label). Selection takes precedence within the cell's bounds; PE Body does NOT emit Selection/Column intents from this Down. |
| `mount_strategy = DisplayOnly`, `display_selection = Inert` | Down emits Selection + Column intents (focus the cell). Never `EditIntent::Begin`. |

## 6.3 AlwaysEditor and Escape

`AlwaysEditor` cells are not edit sessions in PE's §7 sense — there is no `edit_session` to clear on Cancel. When the framework releases capture on Escape (per SPEC-HAL-328 Capture-mode Escape handling — the engine intercepts Escape and releases capture without delivering Escape to the captured widget), the AlwaysEditor cell's editor receives `on_capture_leave` and reverts its internal state to the cell's current value (per the editor's existing cancel-on-blur semantics — see SpinBox `on_capture_leave` at `spin_box.rs:1096-1101`). The editor stays mounted. No PE-state transition fires.

This contrasts with the Phase B Escape-doesn't-release work for `DisplayEditable` editors: that work is about PE Body observing capture-leave on the active edit child and emitting `EditIntent::Cancel` to clear `edit_session`. **The Phase B mechanism applies to `DisplayEditable` mode only.** `AlwaysEditor` cells handle capture-leave entirely within the editor's own contract; PE Body does nothing.

---

# 7. PE Policy Extension

`PropertyEditorPolicy` (SPEC-HAL-260A §11 / `src/widgets/property_editor_v2/policy.rs`) gains one new field:

```rust
pub struct PropertyEditorPolicy {
    // ... existing fields unchanged (wrap_row_axis, wrap_column_axis,
    //     tab_at_row_end, tab_at_last_cell, edit_trigger,
    //     pointer_down_on_cell, hover, blur_disposition,
    //     click_elsewhere_disposition, section_row_cursor_column,
    //     header_click, empty_area_click)

    /// SPEC-HAL-331: PE-instance default cell interaction policy.
    /// Per-column overrides (and future per-cell overrides) resolve
    /// through this as the floor of the §5 resolution chain.
    pub cell_policy_default: CellInteractionPolicy,
}
```

The default value is `CellInteractionPolicy::default()` — `DisplayEditable` + `Inert`, preserving current PE behavior for instances that don't override.

The existing `edit_trigger` field stays. For cells resolved to `DisplayEditable`, the effective trigger is the PE-instance `edit_trigger`. No per-cell trigger override in this SPEC.

---

# 8. Invariants

**INV-331-1 (Single resolved policy per cell per frame):** Every cell has exactly one resolved `CellInteractionPolicy` per render frame, deterministically computed via the §5 layering chain. The resolved policy is not stored in PE state; it is recomputed at cell-materialization time from the layered sources.

**INV-331-2 (DisplayOnly blocks edit-begin):** `CellMountStrategy::DisplayOnly` cells never produce `EditIntent::Begin`. PE Body's edit-trigger dispatch (pointer Down for `SingleClick`, DoubleClick event, `i`/Enter keyboard) is gated on `mount_strategy = DisplayEditable`.

**INV-331-3 (AlwaysEditor outside edit_session):** `CellMountStrategy::AlwaysEditor` cells have no `edit_session` entry. The editor child is part of the row's materialized structure for the cell's lifetime. PE's `edit_session: Option<EditSession>` field tracks `DisplayEditable` cells only.

**INV-331-4 (Selectable graceful degradation):** `DisplaySelection::Selectable` is only honored when the cell's display widget implements SPEC-HAL-315 (`Label` today). For display widgets that don't implement the contract, the resolution degrades silently to `Inert` (no panic, no fallback widget swap). PE Body's display-widget materialization is responsible for the degradation logic.

**INV-331-5 (Resolution side-effect-free):** Computing a cell's resolved policy does not mutate PE state, the data source, or the substrate. The §5 resolution chain is pure with respect to all parties.

**INV-331-6 (ReadOnly forced override):** `CellSource::cell(row_id, column_id).editable == false` forces `mount_strategy = DisplayOnly` regardless of the column or PE-instance default. The `display_selection` axis is independent — ReadOnly cells can still be `Selectable`.

---

# 9. Forbidden Behaviors

**FORBID-331-1:** PE Body must not store the resolved cell policy in PE state. The policy is computed per cell per frame from the layering chain. Caching is a future optimization, not part of this SPEC. (Rationale: prevents staleness when column or PE-instance defaults change at runtime; the cost is one struct copy per cell per frame, which is negligible vs. the cell's actual paint work.)

**FORBID-331-2:** PE Body must not promote a `DisplayOnly` cell to `DisplayEditable` based on transient user actions (focus, hover, click, key press). The resolved policy is the authority; user gestures are evaluated against it, not the reverse.

**FORBID-331-3:** `AlwaysEditor` cells must not participate in PE's `edit_session` machinery. PE's `apply_edit_intent` handler should guard against intents that name an `AlwaysEditor` cell (defensive — under correct dispatch, no such intent should reach this handler).

**FORBID-331-4:** `DisplaySelection::Selectable` must not silently change the selection policy of a display widget that the consumer constructed explicitly. If a future API path allows consumers to supply pre-built display widgets (not the case today; PE Body owns Label construction), the consumer's choice wins. This SPEC's `Selectable` resolution applies only to display widgets that PE Body itself constructs.

**FORBID-331-5:** No global / ambient / theme-level `CellInteractionPolicy`. The PE-instance default is the floor of the resolution chain; there is no per-application or per-theme default. Every PE instance carries its own.

**FORBID-331-6:** `AlwaysEditor` cells must not request framework keyboard capture at row-materialization time. Capture is requested by user gesture (click, `i`/Enter on cell) per SPEC-HAL-328 normal flow. Auto-capturing every AlwaysEditor cell as the row materializes would create capture thrashing across many cells per frame; capture is an explicit user-intent escalation, not a side-effect of materialization.

---

# 10. Implementation Phases

**Phase 1 — Types and resolution.**
Add `CellInteractionPolicy`, `CellMountStrategy`, `DisplaySelection` to `src/widgets/property_editor_v2/policy.rs`. Extend `PropertyEditorPolicy` with `cell_policy_default: CellInteractionPolicy`. Add resolution helper (`resolved_cell_policy(row_id, column_id) -> CellInteractionPolicy`) on `PropertyEditorCore`, reading from the layered sources (ReadOnly check via CellSource, column override via PE's column model, PE-instance default via policy). Per-column override storage: either extend the column model with an optional policy field, OR add `HashMap<ColumnId, CellInteractionPolicy>` to `PropertyEditorCore`. Pick the lighter touch (HashMap on core) for Phase 1; promote to column-model field in a later refactor if needed.

**Phase 2 — Body branch on `mount_strategy`.**
PE Body's cell materialization branches on the resolved `mount_strategy`. `DisplayEditable` keeps the current path. `DisplayOnly` skips edit-trigger dispatch but materializes the display widget normally. `AlwaysEditor` materializes the editor as the cell's permanent child (the editor_registry factory is reused; `on_exit` callback wires directly into commit_cell).

**Phase 3 — `DisplaySelection::Selectable` integration.**
PE Body's display-widget materialization (Label construction for non-edit-mode cells) passes the `TextSelectionPolicy` derived from the resolved `display_selection`. `Inert → TextSelectionPolicy::Disabled` (or the construction simply doesn't enable selection); `Selectable → TextSelectionPolicy::OnCapture`. Label's existing SPEC-HAL-315 Phase 3 integration handles all selection mechanics, paint, gesture, and clipboard.

**Phase 4 — `AlwaysEditor` Escape contract verification.**
Author a test demo (or extend `examples/property_editor_v2.rs`) with at least one column configured as `AlwaysEditor`. Verify that Escape on an AlwaysEditor cell does NOT end the cell's mount, only releases capture and reverts the editor's internal state. Verify this contract is independent of the Phase B `DisplayEditable` capture-leave Cancel observation work.

**Phase 5 — `EditTrigger::SingleClick` end-to-end wiring.**
Verify (or add) that PE Body's pointer-Down dispatch honors `EditTrigger::SingleClick` for `DisplayEditable` cells. The `EditTrigger` enum already includes the variant; the dispatch wiring may be partial. Phase 5 closes any gap so JC's stated requirement ("single-click to convert from display to edit mode") works under policy control.

**Phase 6 — Pointer routing for `Selectable` display cells.**
PE Body's pointer-Down dispatch needs the §6.2 `DisplayOnly` × `Selectable` branch: when the cell's display widget is `Selectable`, Down routes to the display widget's selection gesture handler rather than emitting Selection/Column intents. Verify this against Label's `hit_testable() = is_selectable()` behavior (label.rs:339-341) — Label already opts out of hit-testing when non-selectable, so the routing may "just work" via natural event bubbling. Phase 6 confirms or adds the explicit branch.

**Phase 7 — Demo additions.**
Extend `examples/property_editor_v2.rs` (or add a sibling demo) to exercise each `mount_strategy × display_selection` combination on representative cells, validating end-to-end behavior:
- A `DisplayOnly { Inert }` ReadOnly cell.
- A `DisplayOnly { Selectable }` cell (e.g., a computed "Save Interval" value the user can copy without editing).
- A `DisplayEditable { SingleClick, Inert }` configuration field.
- A `DisplayEditable { DoubleClick, Inert }` standard property (the existing default).
- A `DisplayEditable { DoubleClick, Selectable }` cell where the user can either copy or edit.
- An `AlwaysEditor` cell (e.g., a permanently-live SpinBox in a configuration row).

---

# 11. Migration Path

Existing PE consumers see no behavioral change. `PropertyEditorPolicy::cell_policy_default` defaults to `CellInteractionPolicy::default()` (DisplayEditable + Inert). Existing column construction does not set a column policy. Existing cells with `Cell.editable = false` continue to render as read-only (now via the §5 forced override; behavior is identical from the user's perspective).

New behavior is opt-in:
- Consumer sets `policy.cell_policy_default.mount_strategy = AlwaysEditor` to flip every cell into permanent-editor mode (forms pattern).
- Consumer sets a per-column policy to flip just one column (e.g., the "Value" column always live; the "Name" column display-only-selectable).
- Consumer sets `policy.cell_policy_default.display_selection = Selectable` to make every display widget selectable for copy.

---

# 12. Conclusion

This SPEC closes the gap between PE's current single-model cell behavior and the broader set of interaction models real applications need. The architecture is two orthogonal axes — mount strategy and display capability — resolved through a deterministic layering chain that preserves the existing PE-instance policy as the floor. Existing PE consumers see no behavioral change; new behavior is opt-in via the new `cell_policy_default` field and per-column overrides. `AlwaysEditor` cells are first-class citizens, not edit sessions; `Selectable` display cells reuse SPEC-HAL-315's already-landed Label integration. The cell is configurable as "always the widget," "display with selectable text," or "display with edit-on-trigger" — by policy, not by hardcoding.
