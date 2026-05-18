# PE Rewrite — Step 4: Task Plan

**Purpose.** Ordered CC task sequence implementing SPEC-HAL-260A
(PropertyEditor) and its prerequisites: SPEC-HAL-329 (KeybindEditor)
and the SPEC-HAL-328 §11.K amendment. Each task is bounded, has one
root cause and one fix, and ships with a Pre-Flight header per
`docs/PRE-FLIGHT.md`.

**Scope.** Planning document. Each entry below names a task. The
CC task artifact itself (with exact edits, line refs, verification
steps) is authored in Step 5 — one task at a time, in this order,
each after the prior task lands and Daedalus has verified it.

**Inputs.**
- Step 0 — TreeView pattern extraction.
- Step 1 v2 — Behavior matrix.
- Step 2 v3 — Design document.
- **SPEC-HAL-260A** — PropertyEditor (binding).
- **SPEC-HAL-329** — KeybindEditor (binding).

**Conventions.**
- **Size:** S (≤100 lines), M (100–300 lines), L (300–500 lines).
- **Governs:** SPEC sections that bind the task. The task's
  Pre-Flight Section A header cites these.
- **Files:** new (N) or modified (M).
- **Depends on:** task IDs that must land before this one.

---

## 0. Task Index

```
Phase P — Prerequisites (HAL-328 amendment + KeybindEditor)
  P1  HAL-328 §11.K amendment             [doc edit]        S
  P2  KeybindEditor types + state machine  [src + tests]    L
  P3  KeybindEditor demo                   [example]        S

Phase T — PE types and supporting modules
  T1  property_editor_v2 module scaffold   [N module]       S
  T2  types.rs                             [N file]         M
  T3  policy.rs                            [N file]         S
  T4  core.rs skeleton + dispatch_intent   [N file]         M
  T5  editor_registry.rs                   [N file]         M

Phase B — Body widget
  B1  body.rs skeleton (Widget impl + struct)               M
  B2  body.rs layout (HTS sync, viewport, visible rows)     M
  B3  body.rs paint (rows, cells, selection, focus)         M
  B4  body.rs disclosure-toggle reconciliation               S
  B5  body.rs always-mounted editor reconciliation (Bool)    M
  B6  body.rs edit_session reconciliation (mount-on-demand)  M
  B7  body.rs pointer event handling                         M

Phase O — Outer widget
  O1  property_editor.rs skeleton + composition              M
  O2  property_editor.rs layout + paint (header)             M
  O3  property_editor.rs keyboard handling (Nav-mode bindings) L
  O4  property_editor.rs column resize                       S

Phase I — Integration
  I1  Footer (footer.rs)                                     S
  I2  Permission gate full wiring (dispatch_intent callsites) M
  I3  Demo: multi-column PE showcase                         M

Phase F — Finalization
  F1  Swap imports (src/widgets/mod.rs)                      S
  F2  Delete old src/widgets/property_editor/                S
  F3  Mark SPEC-HAL-260 superseded (header in old SPEC)      S

Total: 25 tasks.
```

---

## 1. Phase P — Prerequisites

### P1 — SPEC-HAL-328 §11.K amendment

**Goal.** Append §11.K Single-Stroke Capture to SPEC-HAL-328 §11
so SPEC-HAL-329 can reference Category K against the central
keyboard authority catalog.

**Files:** `docs/specs/SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md` (M).

**Edit:** Insert §11.K verbatim from SPEC-HAL-329 §11 immediately
after §11.6 Category F.

**Governs:** SPEC-HAL-329 §11.

**Verification:** grip:read_file confirms insertion at correct
section boundary; no surrounding text modified.

**Depends on:** none. Can land first.

**Size:** S.

---

### P2 — KeybindEditor widget implementation + unit tests

**Goal.** Implement the `KeybindEditor` widget at
`src/widgets/keybind_editor.rs` per SPEC-HAL-329. Includes the
one-shot capture state machine, modifier tracking, display, optional
conflict-check callback hook, and `Widget` trait impl.

**Files:**
- `src/widgets/keybind_editor.rs` (N, ~300 lines).
- `src/widgets/mod.rs` (M, add `pub mod keybind_editor;` +
  re-exports).
- `tests/keybind_editor_tests.rs` (N, ~150 lines covering: one-shot
  commit, modifier tracking, Escape cancels, Tab cancels,
  framework-reserved keys, programmatic `set_value` does not fire
  `on_change`, programmatic `cancel`).

**Governs:** SPEC-HAL-329 §3–§10; SPEC-HAL-328 §11.K (P1);
SPEC-HAL-002 §3.11, §4.11; SPEC-HAL-001 §2.5.

**Invariants enforced by tests:**
INV-KBE-ONE-SHOT, INV-KBE-NO-OVERRIDE-ESCAPE, INV-KBE-NO-OVERRIDE-TAB,
INV-KBE-VERBATIM-COMMIT, INV-KBE-EXPLICIT-COMMIT, INV-KBE-NO-REGISTRY,
INV-KBE-DISPLAY-CANONICAL.

**Verification:** grip:cargo_run command="test
--test keybind_editor_tests" → all pass. grip:check_health →
zero errors / warnings. Manual: P3 demo exercises capture.

**Depends on:** P1.

**Size:** L.

---

### P3 — KeybindEditor demo

**Goal.** Add a small standalone example exercising
`KeybindEditor`: one widget showing a value, allowing the user to
re-bind via capture, displaying conflict info from a synthetic
callback.

**Files:** `examples/keybind_editor.rs` (N, ~80 lines).

**Governs:** SPEC-HAL-329; demo law (DAEDALUS.md §4 Hard Law 12 —
no `request_exit()` on ESC; `handle_input` never consumes Escape).

**Verification:** `cargo run --example keybind_editor` launches;
manual: press a key combo in capture, see commit; press Escape,
see cancel; press Tab in capture, see focus move (no commit).

**Depends on:** P2.

**Size:** S.

---

## 2. Phase T — PE types and supporting modules

### T1 — `property_editor_v2` module scaffold

**Goal.** Create empty new-module directory and register it in
`src/widgets/mod.rs` alongside the existing `property_editor`. The
new module compiles as empty.

**Files:**
- `src/widgets/property_editor_v2/mod.rs` (N, module banner +
  SPEC citation, no re-exports yet).
- `src/widgets/mod.rs` (M, add `pub mod property_editor_v2;` —
  separate from `pub mod property_editor;`; both coexist during
  migration).

**Governs:** SPEC-HAL-260A §4.2.

**Verification:** grip:check_health → zero errors. Existing
`property_editor` module still compiles and the old PE demos still
build.

**Depends on:** none (independent of Phase P).

**Size:** S.

---

### T2 — `types.rs`

**Goal.** Carry over `PropertyValue`, `PropertyNode`,
`PropertyDataSource` from the existing `property_editor/types.rs`
verbatim, plus add the new types from SPEC-HAL-260A §5:
`ColumnKind`, `EditExitReason`, `AdvanceDirection`,
`PermissionQuery`, `PermissionAction`, `PermissionResult`.

**Files:** `src/widgets/property_editor_v2/types.rs` (N, ~250 lines).
`mod.rs` (M, add `pub mod types;` + re-exports).

**Notes:**
- `ColumnKind` and `PermissionAction` are `#[non_exhaustive]` per
  SPEC-HAL-260A §5.4 / §5.6.
- `PropertyValue::KeyBinding` carries `Shortcut` (canonical type
  from `src/runtime/actions.rs`), NOT `String`. Update the variant
  signature accordingly. Any internal helper that formats
  `KeyBinding` for display uses `Shortcut::to_display_string()`.

**Governs:** SPEC-HAL-260A §5.

**Verification:** grip:check_health → zero errors. Existing
`property_editor` module unaffected.

**Depends on:** T1.

**Size:** M.

---

### T3 — `policy.rs`

**Goal.** Define `PropertyEditorPolicy` and all sub-enums per
SPEC-HAL-260A §11, with the default impl matching §11.1.

**Files:** `src/widgets/property_editor_v2/policy.rs` (N, ~80 lines).
`mod.rs` (M, add `pub mod policy;` + re-exports).

**Governs:** SPEC-HAL-260A §11.

**Verification:** grip:check_health → zero errors. Default impl
matches the table in §11.1 exactly.

**Depends on:** T1.

**Size:** S.

---

### T4 — `core.rs` skeleton + `dispatch_intent`

**Goal.** Define `PropertyEditorCore` (22 fields per SPEC-HAL-260A
§8.1), `EditSession`, `PEIntent` and sub-enums (`ColumnIntent`,
`EditIntent`, `TreeIntent`, `DataLayerIntent`), and the
`dispatch_intent` funnel per §12. Includes the permission gate
location (§13). `apply_*_intent` helpers are stub bodies that
will be fleshed out in B-phase / O-phase as their call sites land.

**Files:** `src/widgets/property_editor_v2/core.rs` (N, ~250 lines).
`mod.rs` (M, add `pub(crate) mod core;`).

**Governs:** SPEC-HAL-260A §8, §12, §13. Invariants:
INV-DLS-1, INV-PE-INTENT-FUNNEL, INV-PE-COMMIT-EXPLICIT (declared in
the module banner; enforced as call sites land).

**Verification:** grip:check_health → zero errors. The struct
field set matches §8.1 exactly (22 fields).

**Depends on:** T2, T3.

**Size:** M.

---

### T5 — `editor_registry.rs`

**Goal.** Implement `create_edit_widget` factory per SPEC-HAL-260A
§6.3. Each variant constructs the corresponding editor widget and
wires the `on_exit` closure into PE's commit funnel:
- TextField for `String`
- SpinBox int / float for `Integer` / `Float`
- ComboBox for `Choice`
- ColorPickerField for `Color`
- **KeybindEditor for `KeyBinding`** (consumes P2).
- `Bool` panics (always-mounted; not produced by the factory).
- `ReadOnly`, `Section` panic (non-editable).

**Files:** `src/widgets/property_editor_v2/editor_registry.rs` (N,
~200 lines). `mod.rs` (M, add `pub(crate) mod editor_registry;`).

**Governs:** SPEC-HAL-260A §6. INV-PE-SINGLE-EDIT (single edit
session — enforced at call site, declared in module banner).
INV-PE-VERBATIM-COMMIT.

**Verification:** grip:check_health → zero errors. Manual: each
variant's constructor signature matches the underlying editor
widget's public API.

**Depends on:** T4, P2 (KeybindEditor must exist before this task
consumes it).

**Size:** M.

---

## 3. Phase B — Body widget

### B1 — `body.rs` skeleton

**Goal.** Define `PropertyEditorBody` struct (with shared
`Rc<RefCell<PropertyEditorCore>>` + child pool storage) and the
`Widget` trait impl with empty / minimal bodies. Includes:
- Struct definition with all fields per SPEC-HAL-260A §6.1
  (two pools: `disclosure_toggles`, `always_mounted_editors`, plus
  `current_edit_node: Option<NodeId>` for edit session reconciliation).
- `Widget::id`, `Widget::is_focus_scope`, `Widget::capture_eligible`
  trait method stubs returning appropriate values.
- Empty `layout`, `paint`, `handle_event` bodies that compile.

**Files:** `src/widgets/property_editor_v2/body.rs` (N, ~150 lines).
`mod.rs` (M, add `pub(crate) mod body;`).

**Governs:** SPEC-HAL-260A §4.1 (composition), §6.1 (two pools +
active edit session).

**Verification:** grip:check_health → zero errors.

**Depends on:** T4.

**Size:** M.

---

### B2 — `body.rs` layout (HTS sync, viewport, visible rows)

**Goal.** Implement `Widget::layout` per SPEC-HAL-260A §14.2
steps 1–3 and step 7–8: HTS viewport height set, visible-rows
enumeration, content height computation, `tree_col_clip` setup,
return `LayoutResult`. Child reconciliation (steps 4–6) is
deferred to B4 / B5 / B6.

**Files:** `src/widgets/property_editor_v2/body.rs` (M).

**Governs:** SPEC-HAL-260A §14.2.

**Verification:** grip:check_health → zero errors. Unit test
(if practical): layout returns sensible content_size given a mock
data source with N rows.

**Depends on:** B1.

**Size:** M.

---

### B3 — `body.rs` paint (rows, cells, selection, focus)

**Goal.** Implement `Widget::paint` per SPEC-HAL-260A §14.3
Z-order: row background, selection background, row focus border,
cell focus border, tree guide lines, cell content (name column +
data column display values + validation error), hovered cell
highlight, column separators. Child widgets paint at framework's
child paint pass.

**Files:** `src/widgets/property_editor_v2/body.rs` (M).

**Governs:** SPEC-HAL-260A §14.3.

**Verification:** grip:check_health → zero errors. Visual: I3
demo (later) renders without artifacts.

**Depends on:** B2.

**Size:** M.

---

### B4 — `body.rs` disclosure-toggle reconciliation

**Goal.** Reconcile the `disclosure_toggles` pool per
SPEC-HAL-260A §6.1: mount disclosure toggles for visible rows with
children; unmount when out of view or row no longer has children.
Identical pattern to TreeView body — direct port.

**Files:** `src/widgets/property_editor_v2/body.rs` (M, ~80 lines added).

**Governs:** SPEC-HAL-260A §6.1, §14.2 step 4.

**Verification:** grip:check_health → zero errors.

**Depends on:** B2.

**Size:** S.

---

### B5 — `body.rs` always-mounted Bool editor reconciliation

**Goal.** Reconcile the `always_mounted_editors` pool per
SPEC-HAL-260A §6.2: mount a Checkbox child for every visible Bool
cell where `permission_check(Edit)` permits; unmount otherwise.
Checkbox `on_change` calls `consumer.commit_cell` directly (no
edit-session round-trip). Key encoded per §7.3.

**Files:** `src/widgets/property_editor_v2/body.rs` (M, ~100 lines added).

**Governs:** SPEC-HAL-260A §6.2, §7.3, §14.2 step 5.

**Verification:** grip:check_health → zero errors. Unit test
(optional): mock data source with Bool cells; verify checkbox child
count matches visible Bool cells.

**Depends on:** B4.

**Size:** M.

---

### B6 — `body.rs` edit_session reconciliation (mount-on-demand)

**Goal.** Reconcile `core.edit_session` per SPEC-HAL-260A §14.2
step 6 + §6.3 + §6.5: when `edit_session.is_some()` and
`editor_node_id.is_none()`, mount editor via
`create_edit_widget`, layout child, request keyboard capture.
When `edit_session.is_none()` and `current_edit_node.is_some()`,
remove the editor child from the tree (deferred tree-structural
mutation per INV-PE-TREE-DEFERRED).

**Files:** `src/widgets/property_editor_v2/body.rs` (M, ~150 lines added).

**Governs:** SPEC-HAL-260A §6.3, §6.5, §14.2 step 6. Invariants:
INV-PE-SINGLE-EDIT, INV-PE-TREE-DEFERRED, FORBID-PE-CALLBACK-TREE-MUTATION.

**Verification:** grip:check_health → zero errors. Unit test:
synthesize a `dispatch_intent(EditIntent::BeginEdit)` call; verify
next layout pass mounts the editor; verify editor's on_exit clears
session; verify subsequent layout removes editor child.

**Depends on:** B5, T5.

**Size:** M.

---

### B7 — `body.rs` pointer event handling

**Goal.** Implement pointer event handling per SPEC-HAL-260A §11
(policy) + §10 (cell-mode): pointer Down moves cursor (via
`dispatch_intent` with `PEIntent::Column` / `PEIntent::Selection`);
double-click begins edit per `EditTrigger` policy; drag-select
extends selection (TreeView pattern); hover updates `hovered_cell`.
All mutations through `dispatch_intent`; no direct field writes.

**Files:** `src/widgets/property_editor_v2/body.rs` (M, ~200 lines added).

**Governs:** SPEC-HAL-260A §9 (INV-PE-INTENT-FUNNEL,
FORBID-PE-BYPASS-FUNNEL), §11, §12.

**Verification:** grip:check_health → zero errors. Unit test
(if practical): synthetic Down on a cell rect; verify cursor moves;
verify dispatch_intent was the path (no direct field writes).

**Depends on:** B6.

**Size:** M.

---

## 4. Phase O — Outer widget

### O1 — `property_editor.rs` skeleton + composition

**Goal.** Define `PropertyEditor` composite widget per
SPEC-HAL-260A §4.1: holds `Rc<RefCell<PropertyEditorCore>>`,
constructs Body inside ScrollArea + optional Footer. Builder API
stubs: `new`, `with_policy`, `add_name_column`, `add_value_column`,
`set_data_source`. Empty / minimal `Widget` impl bodies that compile.

**Files:** `src/widgets/property_editor_v2/property_editor.rs` (N,
~200 lines). `mod.rs` (M, add `pub mod property_editor;` + re-export
`pub use property_editor::PropertyEditor;`).

**Governs:** SPEC-HAL-260A §4.1, §7.2.

**Verification:** grip:check_health → zero errors.

**Depends on:** B1, T3, T4.

**Size:** M.

---

### O2 — `property_editor.rs` layout + paint (header)

**Goal.** Implement `Widget::layout` per SPEC-HAL-260A §14.1: cache
theme, resolve HTS column geometry, layout ScrollArea+Body and
Footer. Implement `Widget::paint` for the header row (column
titles, separators).

**Files:** `src/widgets/property_editor_v2/property_editor.rs` (M).

**Governs:** SPEC-HAL-260A §14.1.

**Verification:** grip:check_health → zero errors. I3 demo renders
header correctly.

**Depends on:** O1, B3.

**Size:** M.

---

### O3 — `property_editor.rs` keyboard handling

**Goal.** Implement `Widget::handle_event` keyboard branch per
SPEC-HAL-260A §10.5: hjkl/arrow navigation, Tab/Shift+Tab cell
traversal per §10.4 (PE-driven, NOT framework-driven), i/Enter
begin-edit / activate / toggle-expansion, Space toggle row
selection, Escape forwarded to framework. All state mutations
through `dispatch_intent`.

**Files:** `src/widgets/property_editor_v2/property_editor.rs` (M,
~300 lines added).

**Governs:** SPEC-HAL-260A §10 (cell-mode), §11 (policy), §12 (intent
funnel). Invariants: INV-CELL-1, INV-CELL-2, INV-PE-TAB-PE-DRIVEN,
INV-PE-INTENT-FUNNEL. SPEC-HAL-328 §3.2 (Escape unconditional release).

**Verification:** grip:check_health → zero errors. Unit test (if
practical): synthetic key events drive cursor movement; verify
INV-CELL-2 holds (cursor in navigable_columns after row change);
verify Tab at last cell respects `tab_at_last_cell` policy.

**Depends on:** O2, B7.

**Size:** L.

---

### O4 — `property_editor.rs` column resize

**Goal.** Implement column resize (drag separator) per TreeView's
ResizeState pattern. Hovered separator highlights; active drag
adjusts column width via HTS API; layout invalidates Body.

**Files:** `src/widgets/property_editor_v2/property_editor.rs` (M,
~100 lines added).

**Governs:** SPEC-HAL-260A §8.2 (`hovered_separator`,
`active_resize_separator` ownership).

**Verification:** grip:check_health → zero errors. Manual via I3
demo: drag separator; column resizes.

**Depends on:** O3.

**Size:** S.

---

## 5. Phase I — Integration

### I1 — `footer.rs`

**Goal.** Implement optional `PropertyEditorFooter` widget,
parallel to `tree_view/footer.rs`. Pure visual; reads
`core.selection` for "N selected" display.

**Files:** `src/widgets/property_editor_v2/footer.rs` (N, ~120 lines).
`mod.rs` (M).

**Governs:** SPEC-HAL-260A §4.1, §4.2.

**Verification:** grip:check_health → zero errors.

**Depends on:** O1.

**Size:** S.

---

### I2 — Permission gate full wiring

**Goal.** Audit all `dispatch_intent` call sites added in Phase B
and Phase O. Verify each constructs a `PermissionQuery` correctly
per SPEC-HAL-260A §13.2. No event handler bypasses the funnel.

**Files:** mostly review + grip:references on `dispatch_intent` and
direct-field writes on `selection`, `focused_column`, `edit_session`.
May touch `body.rs` and `property_editor.rs` for fixes.

**Governs:** SPEC-HAL-260A §9 (INV-PE-INTENT-FUNNEL,
FORBID-PE-BYPASS-FUNNEL, FORBID-PE-PERMISSION-BYPASS), §13.

**Verification:** grip:references on each forbidden field shows no
direct writes from event handlers. grip:check_health → zero errors.

**Depends on:** O4.

**Size:** M.

---

### I3 — Demo: multi-column PE showcase

**Goal.** Build a standalone example exercising every
`PropertyValue` archetype: String (TextField), Integer (SpinBox),
Float (SpinBox), Bool (always-mounted Checkbox), Choice (ComboBox),
Color (ColorPickerField), KeyBinding (KeybindEditor), ReadOnly
(display-only), Section (heading row). Three or four columns.
Mixed editable / non-editable. Drives a synthetic in-memory
`PropertyDataSource`.

**Files:** `examples/property_editor_v2.rs` (N, ~250 lines).

**Governs:** SPEC-HAL-260A overall. Demo law (HAL Hard Law 12).

**Verification:** `cargo run --example property_editor_v2`
launches; manual: every archetype is editable per its policy;
keyboard navigation (hjkl, Tab, i, Enter, Space, Escape) behaves
per §10.5; Escape never exits the demo.

**Depends on:** I2.

**Size:** M.

---

## 6. Phase F — Finalization

### F1 — Swap imports

**Goal.** Update `src/widgets/mod.rs` to re-export from
`property_editor_v2` under the canonical name `property_editor`.
Update any internal callers if they reference specific paths.

**Files:** `src/widgets/mod.rs` (M). Possibly demos that import
from `crate::widgets::property_editor` (no change if re-export is
correct).

**Governs:** SPEC-HAL-260A §4.2, §15.

**Verification:** grip:check_health → zero errors. The
`property_editor_v2` example I3 still builds. The OLD
`property_editor/` directory still compiles standalone but is no
longer publicly exposed.

**Depends on:** I3.

**Size:** S.

---

### F2 — Delete old `src/widgets/property_editor/`

**Goal.** Remove the old PE module entirely. Update any lingering
references. Move `property_editor_v2/` to `property_editor/` and
update internal `use` paths.

**Files:** delete `src/widgets/property_editor/` (entire directory).
Move/rename `src/widgets/property_editor_v2/` → `property_editor/`.
`src/widgets/mod.rs` (M).

**Governs:** SPEC-HAL-260A §4.2, §15.

**Verification:** grip:check_health → zero errors. Every test
and example that previously used PE compiles and runs.

**Depends on:** F1.

**Size:** S.

---

### F3 — Mark SPEC-HAL-260 superseded

**Goal.** Add a "Superseded by SPEC-HAL-260A" header at the top of
the original SPEC file, with a one-line pointer.

**Files:** `docs/specs/SPEC-HAL-260-PropertyEditor-and-Grid-Specialization-Model.md` (M).

**Governs:** SPEC-HAL-260A §1.3.

**Verification:** grip:read_file confirms header insertion at top;
no other content modified.

**Depends on:** F2.

**Size:** S.

---

## 7. Dependency Graph (summary)

```
P1 ──┐
     ├─→ P2 ──→ P3
     │           │
     │           └─→ (consumed by T5)
     │
T1 ──┼──→ T2 ──→ T3 ──→ T4 ──→ T5 ──→ B1 ──→ B2 ──→ B3
     │                                  │      │      │
     │                                  │      │      └─→ O2 ──→ O3 ──→ O4
     │                                  │      │             │      │      │
     │                                  │      │             │      └─────────────────┐
     │                                  │      │             ↑                          │
     │                                  │      └──→ B4 ──→ B5 ──→ B6 ──→ B7 ───────────┘
     │                                  ↓                                                │
     │                                  O1 ───────────────────────────────────────────→ I1
     │                                                                                   │
     │                                                                                   ↓
     │                                                                                  I2 ──→ I3 ──→ F1 ──→ F2 ──→ F3
```

P1 / T1 are root tasks (no dependencies). T1 is independent of
Phase P entirely — the new module scaffold can land before the
KeybindEditor work completes, since T5 is the first task that
depends on P2.

---

## 8. Task Authoring Discipline

Each task artifact (Step 5 deliverable):

- **Pre-Flight header** per `docs/PRE-FLIGHT.md` Section A —
  SPEC cited, policy named, interaction-added accounted for,
  forbidden behaviors listed, existing infrastructure named,
  reinvention risk evaluated.
- **Scope** — N edits, M files. Numbered.
- **Edits** — exact before / after snippets or precise `str_replace`
  instructions with line refs. No hedging. No options.
- **Verification** — `grip:apply_format`, `grip:check_health`,
  `grip:cargo_run command="test"`, manual user steps.
- **Out of Scope** — explicit "do not touch X, Y, Z."

Hard Law 4 (ONE PROBLEM AT A TIME) and Hard Law 9 (TASKS ARE
ORDERS) bind every Step 5 artifact. Tasks are not authored ahead;
each is authored after the prior one has landed and Daedalus has
reviewed CC's output.

---

## 9. Open Questions Carried Forward

None blocking. All Step 2 v3 open questions (U7, U8) were resolved
before Step 3. SPEC filename pattern resolved (NNNA suffix). No
ambiguity remaining for Phase P through Phase F.

A potential question that may surface during Phase B / O: framework
multi-clip child support. SPEC-HAL-260A §16 marks it explicitly out
of scope and §7.3 (in Step 2 v3) committed to relying on each
editor's own paint discipline. If clip artifacts appear during I3
demo, the response is bug analysis, not architecture pivot.

---

**End of Step 4.**
