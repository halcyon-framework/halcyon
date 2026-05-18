# PE Rewrite — Step 1: Behavior Matrix (v2)

**Revisions over v1.** Two corrections per JC review:
- Q1: `release` vs commit/cancel disposition were conflated in
  §10.1 state diagram. Split into independent axes (§10.1 redraw,
  §10.2 / §10.3 already correct in prose).
- Q2: Foundational seam reserved for future access policy port
  (§2.6, §12 FORBID-PE-PERMISSION-BYPASS, §13 U15). No full
  permission model in this rewrite — port from JC's Go
  implementation lands separately.

**Purpose.** Exhaustive truth table mapping every legal
(cell archetype × state × input event) tuple to its observable
outcome. Records semantics, not mechanism. Mechanism is Step 2.

**Scope.** Reference document. No code. No SPEC changes.
Inputs to Step 2 (Design Document) and Step 3 (SPEC-HAL-260 v2).

**Source.** Step 0 §10 cell-mode delta D1–D8;
handoff §4 (JC's authoritative answers); handoff §5 (input event
surface enumeration); SPEC-HAL-328 §11 widget categories.

---

## 1. Conventions

- **Intent names** in this document name canonical outcomes. They
  match existing widget-layer intent enums where applicable
  (`EditIntent`, `FocusIntent`, `ActivationIntent`,
  `OrderedSelectionAction`). Whether PE imports those types or
  defines local equivalents is a Step 2 decision; this matrix is
  vocabulary-stable across that choice.
- **Default behavior recorded.** Where handoff §4 fixes a default
  with policy-driven alternates, this matrix records the default.
  Alternates appear only in §13 "Underdetermined Cells".
- **Section rows.** "Cursor lands on first NonData column" per
  handoff §4.2 — fixed default, recorded throughout.
- **Outcome cell = `—`** means no-op / event ignored / `false`
  returned to framework.
- **Release vs disposition (v2 clarification).** "Release" is the
  framework-level Capture → Navigation transition mandated by
  SPEC-HAL-328. "Disposition" is what happens to the editor's
  pending value (commit / cancel). The axes are independent.
  See §10.

---

## 2. Intent Vocabulary (Closed Set)

Names + payload shapes. PE matrix emits exactly this set.

### 2.1 Row-axis state (existing reducer; reused verbatim)

`OrderedSelectionAction<u64>` from `core/ordered_selection/mod.rs:548-627`.
Subset PE uses in the matrix:

| Intent | Effect |
|---|---|
| `FocusTo { key: node_id }` | Set focus to row; no selection change. |
| `FocusPrevious` / `FocusNext` | Adjacent-row focus move. |
| `FocusFirst` / `FocusLast` | Bound-row focus move. |
| `FocusPage { delta: ±n }` | Page-row focus move. |
| `Select { key }` | Replace selection with row. |
| `Toggle { key }` | Toggle row in selection set. |
| `ExtendTo { key }` | Extend selection anchor → row. |
| `DragSelect { anchor, current }` | Drag-extend session step. |
| `DragEnd` | Finalize drag session. |
| `ToggleFocused` | Toggle focused row in selection. |
| `ClearSelection` | Clear all selection. |
| `SelectAll` | Select every row in oracle. |

Shift / Ctrl variants (`Extend*`, `MoveFocus*`) emit the same row-axis
moves with selection-extend or focus-only semantics; matrix tables
cite the base form, modifier-driven variant is implicit.

### 2.2 Column-axis state (PE-local, new)

No existing reducer covers cell-mode column movement. PE-local
state mutation on `core.focused_column: Option<ColumnId>`.

| Intent | Effect |
|---|---|
| `FocusColumnPrevious` | Move cursor to previous column in current row's column order. |
| `FocusColumnNext` | Move cursor to next column. |
| `FocusColumnFirst` | First navigable column for the current row's kind. |
| `FocusColumnLast` | Last navigable column. |
| `FocusColumnTo { column_id }` | Direct set. |

"Navigable column for row kind": for Section rows, only the first
NonData column is navigable; the cursor never lands on a Data
column on a Section row. For Data rows, all columns are navigable.

### 2.3 Edit-axis state (PE-local, new)

| Intent | Effect |
|---|---|
| `RequestBeginEdit { row_id, column_id }` | Mount editor widget for cell, request keyboard capture on it. |
| `RequestCommitEdit { row_id, column_id, payload }` | Editor consumed value; PE forwards to `PropertyDataSource::commit_cell(row_id, column_index, value)`. Unmount editor. Capture released by editor's `on_capture_leave`. |
| `RequestCancelEdit { row_id, column_id }` | Editor discarded value. Unmount editor. Capture released. |

Payload type for `RequestCommitEdit` carries the typed value
(`PropertyValue`). Editor-internal types (e.g., TextField's
`String`) are converted at the edit-end boundary, not propagated.

### 2.4 Tree-axis state (existing HTS API; reused verbatim)

HTS surface from `engines/hierarchical/mod.rs:210-296`:

| Intent | Effect |
|---|---|
| `expand_by_id(node_id)` | Make children visible. |
| `collapse_by_id(node_id)` | Hide children. |
| `toggle_by_id(node_id)` | Flip. |
| `expand_subtree_by_id(node_id)` | Recursive expand. |
| `collapse_subtree_by_id(node_id)` | Recursive collapse. |

### 2.5 Activation (existing widget-layer convention)

| Intent | Effect |
|---|---|
| `ActivationIntent::Activate { row_id }` | Fire the row's primary action. For Section rows: toggle expand/collapse. For Bool cells via Space: toggle the checkbox. For other editable cells via Space: per SPEC-HAL-328 §3.3 — fire `activate` on the focused widget, no mode change. |

### 2.6 Permission gate (foundational seam — Q2)

**Reserved abstraction.** Every intent in §2.1–§2.5 passes through
a permission gate before emission. This rewrite reserves the
integration point only; the full access policy lands separately
via JC's Go-implementation port.

Default implementation: **always-permit**. With this default, every
matrix outcome in §6–§9 fires as recorded. When the access policy
port lands, denied actions become no-ops at the gate; downstream
visual feedback (greyed cells, lock decoration) is part of the
port's scope, not this rewrite's.

**Seam shape.** Single queryable surface — extension method on
`PropertyDataSource` or a separate `PermissionPolicy` trait.
Concrete types deferred:

```rust
trait PropertyDataSource {
    // ... existing methods ...

    /// Foundational seam for future access policy port.
    /// Default: always-permit.
    /// Concrete PermissionQuery / PermissionResult types supplied
    /// by the port.
    fn permission_check(&self, _query: PermissionQuery) -> PermissionResult {
        PermissionResult::Permit
    }
}

// Opaque placeholder types — port supplies real shape.
pub struct PermissionQuery { /* port-defined */ }
pub enum PermissionResult { Permit, Deny }
```

**Matrix integration.** Each intent emission in §6–§9 is
implicitly:

```text
if gate(intent_metadata) == Permit { emit(intent) } else { no-op }
```

The matrix records the `Permit` branch outcomes. The matrix does
NOT enumerate per-cell permission decisions — that's the port's
domain. Step 2 fixes the precise integration point in code
(e.g., a single function PE Core funnels all intent emission
through).

**Caching.** PE Core may cache per-frame `permission_check` results
for visible cells. Cache shape and invalidation = Step 2 / port
scope; not specified here.

---

## 3. Cell Archetypes (After Pruning)

The full Cartesian (9 PropertyValue × 2 ColumnKind × 2 Editable ×
3 Cursor × 3 Edit) is mostly degenerate. Effective archetypes after
pruning illegal combinations:

| Code | Column kind | Value type / row context | Editable | Editor on edit | Cursor target |
|---|---|---|---|---|---|
| **A** | NonData | Section row label cell | No | — (disclosure child only) | Yes |
| **B** | NonData | Data row name cell | No | — | Yes |
| **C** | Data | Section row (any data column) | — | — | **No** (cursor never lands here) |
| **D** | Data | ReadOnly variant, OR any variant with `editable=false`, OR any variant in column with `column.readonly=true` | No | — (display label only) | Yes |
| **E** | Data | String / Integer / Float | Yes | TextField (String); SpinBox (Integer, Float) | Yes |
| **F** | Data | Bool | Yes | Checkbox (always-mounted; no view/edit distinction) | Yes |
| **G** | Data | Choice | Yes | ComboBox (popup-based, Category E) | Yes |
| **H** | Data | Color | Yes | ColorPickerField (popup-based, Category E) | Yes |
| **I** | Data | KeyBinding | Yes | Capture-mode key listener — concrete widget per OQ6 (deferred to Step 2/JC) | Yes |

**Derived predicate.** "Effectively editable" =
`node.editable && !column.readonly && variant ∈ {String, Integer,
Float, Bool, Choice, Color, KeyBinding}`. Archetypes E–I are
effectively editable. A, B, C, D are not.

**Pruning rationale.**

- **C eliminated as cursor target.** Per handoff §4.2: cursor on
  Section rows lands on first NonData column. Therefore Data
  columns on Section rows are non-targets and have no per-event
  behavior to record beyond "ignore" / "no-op".
- **Editable × non-editable collapse.** Once "effectively editable"
  is false, all non-editable variants behave identically for
  cursor + activation: D archetype absorbs them. PE Core
  distinguishes them only for paint (display formatting).

---

## 4. State Variables

The matrix state space is:

| Variable | Domain | Source |
|---|---|---|
| `cursor.row_key` | `Option<u64>` (node_id) | `core.selection.focus_key` (reducer-managed). |
| `cursor.column_id` | `Option<ColumnId>` | `core.focused_column` (PE-local). |
| `edit.session` | `Option<{ row_id, column_id, child_widget_id }>` | PE-local single-edit invariant: at most one active edit. |
| `keyboard_mode` | `Navigation \| Capture` | Framework (`cx.keyboard_mode`), per SPEC-HAL-328 §2. |
| `captured_widget` | `Option<WidgetId>` | Framework. Implied identity = `edit.session.child_widget_id` when edit active and Capture mode. |
| `drag.anchor` | `Option<u64>` | `core.selection_drag_anchor`. |
| `drag.active` | `bool` | `core.selection_drag_active`. |
| `policy.*` | static config | `PropertyEditorPolicy`. Matrix records defaults. |

**Single-edit invariant.** At most one `edit.session` is active at
any moment. Pointer or keyboard events that would begin an edit on
a different cell while one is active first commit-or-cancel the
active edit (per policy default: commit). This is recorded in §10
Edit Lifecycle and reflected in pointer-handler outcome tables.

---

## 5. Input Event Surface (Re-Indexed)

Re-indexing handoff §5 with deduplicated identifiers. Pointer P*,
Keyboard K* (Navigation), Capture-mode key C*, focus-lifecycle F*.

### 5.1 Pointer

| ID | Event | Phase | Modifiers care? |
|---|---|---|---|
| P1 | Down primary on cell content | Target (Bubble for separator) | Shift, Ctrl/Meta |
| P2 | Down primary on cell rect but outside content (margin / padding) | Target | Shift, Ctrl/Meta |
| P3 | Down primary on column separator hit-band | Target/Bubble | — |
| P4 | Down primary on header row | Target | — |
| P5 | Down primary below last row (empty body area) | Target | — |
| P6 | Down non-primary | Target | — |
| P7 | DoubleClick primary on cell | Target | — |
| P8 | DoubleClick primary on column separator | Target/Bubble | — |
| P9 | DoubleClick primary on header | Target | — |
| P10 | Up primary | varies | — |
| P11 | Move (no buttons) — hover | Target/Bubble | — |
| P12 | Move during separator drag | Capture | — |
| P13 | Wheel | Target | Ctrl/Meta (zoom — out of scope) |

### 5.2 Keyboard — Navigation mode

| ID | Key | Modifier variants | Notes |
|---|---|---|---|
| K1a / K1b | Left / `h` | Shift, Ctrl, Cmd | hjkl mirror arrows per SPEC-HAL-328 §2.1. |
| K2a / K2b | Right / `l` | Shift, Ctrl, Cmd |  |
| K3a / K3b | Down / `j` | Shift, Ctrl, Cmd |  |
| K4a / K4b | Up / `k` | Shift, Ctrl, Cmd |  |
| K5 | Tab | — | Per SPEC-HAL-328 INV-F8 trapped in scope; PE handles. |
| K6 | Shift+Tab | — |  |
| K7a / K7b | `i` / Enter | — | Equivalent per SPEC-HAL-328 §3.1. |
| K8 | Space | — | Activation per SPEC-HAL-328 §3.3. |
| K9 | Escape | — | Pop scope or no-op per SPEC-HAL-328 §6. |
| K10 | Home / End | Shift, Ctrl, Cmd |  |
| K11 | PageUp / PageDown | Shift |  |
| K12 | Other printable | — | INV-KBD-MODE-3: no state mutation. |
| K13 | Ctrl/Cmd + a | — | SelectAll. |

### 5.3 Keyboard — Capture mode

Per SPEC-HAL-328 §2.3 + §3.7:

| ID | Key | Disposition |
|---|---|---|
| C1 | Escape | Framework releases capture unconditionally. PE's edit session ends via editor's `on_capture_leave`. |
| C2 | Tab | Widget-first; on `false` return → release + focus_next + auto-capture chain. |
| C3 | Shift+Tab | Widget-first; on `false` return → release + focus_prev + auto-capture chain. |
| C4 | Ctrl/Cmd + key | Widget-first; on `false` return → binding registry at App scope. |
| C5 | All other keys | Routed to captured editor widget. Drop silently if widget returns `false`. |

### 5.4 Focus lifecycle

| ID | Event | Source |
|---|---|---|
| F1 | `on_focus` on PE | Framework. Set `core.focused = true`. |
| F2 | `on_blur` on PE | Framework. Set `core.focused = false`; if edit active per policy: commit OR cancel (Step 2 decision; default commit). |
| F3 | `on_capture_enter` on editor child | Framework, via §3.1 enter_widget action. Per editor category convention. |
| F4 | `on_capture_leave` on editor child | Framework, via §3.2 release_capture OR §3.5 click-elsewhere OR §3.7 Tab chain. PE observes via editor callback → schedule unmount. |

---

## 6. Pointer Behavior Matrix

**Columns = archetypes A–I** (§3). **Rows = events** (§5.1).
Outcome describes intent emission + state change. Modifier
variations split where they differ.

### 6.1 P1 — Down primary on cell content

Per archetype, in `edit.session = None`, `drag.active = false`:

| Mod | A (Name-Section) | B (Name-Node) | C (Section-extra) | D (ReadOnly) | E (Text-edit) | F (Bool) | G/H/I (Popup edit) |
|---|---|---|---|---|---|---|---|
| None | `FocusTo {row}` + `FocusColumnTo {first NonData}` | `FocusTo {row}` + `FocusColumnTo {this}` | — (Section row body: route to A's outcome — cursor lands on first NonData column regardless of where in Section row body click landed) | `FocusTo {row}` + `FocusColumnTo {this}` | `FocusTo` + `FocusColumnTo` | **Forwarded to Checkbox child widget; PE returns `false`.** Checkbox is always-mounted; framework hits its rect first. | `FocusTo` + `FocusColumnTo` |
| Shift | Arm drag session: set `drag.anchor = row`, `drag.active = true`. **No reducer call yet.** Capture pointer. | same | same as A | same as B | same as B | (forwarded — same) | same as B |
| Ctrl/Meta | `Toggle {row}` (selection toggle); `FocusColumnTo` to clicked column or first NonData if Section/no-target column | same | same as A | same as B | same as B | (forwarded — same) | same as B |

When `edit.session = Some(other_cell)`:
- All archetypes: PE first dispatches `RequestCommitEdit` (default
  per policy) on `edit.session`. Framework also handles capture
  transfer per SPEC-HAL-328 §3.5. Then proceeds with the row above.
- This is the **single-edit invariant enforcement** at pointer
  level. Editor commit-vs-cancel on click-elsewhere is policy
  (Step 2; default commit).

When `edit.session = Some(this_cell)`:
- E/G/H/I: pointer is inside currently-edited cell. Forwarded to
  editor child widget; PE returns `false`. Click does not re-mount.
- F: always-mounted, so click is on Checkbox child as above; PE
  returns `false`.

When `drag.active = true`:
- Pointer is captured by PE. P1 means a fresh Down — drag session
  is **not** terminated by P1 (only P10 ends it). The new P1 begins
  a new gesture; old drag state cleared first.
- For matrix correctness: pre-clear `drag.*` state, then handle P1
  as if `drag.active = false`.

### 6.2 P2 — Down primary on cell rect, outside content

(Pointer in cell rect but not on rendered content — e.g., padding
area between separator and label text.)

Per archetype: identical to P1 (same archetype's none/Shift/Ctrl
column). The "outside content" distinction does not produce
different outcomes — pointer maps to cell by rect, not content.

### 6.3 P3 — Down primary on column separator (resize hit-band)

Body returns `false` (`body.rs:765-767` pattern). Outer's resize
arming code handles it: `ResizeState::Armed`, set
`active_resize_separator`, no row/column focus change.

No archetype dependence.

### 6.4 P4 — Down primary on header row

Per handoff §4.8: "Must comply with how ListView and TreeView is
working, look at how it handles it." TreeView outer header paint
exists (`tree_view.rs:828-936`), but no header-click handler
(header is in outer's rect; primary action is resize arming on
separators — §6.3 — and no other interaction). PE inherits same:
no header-click action. Future sort-on-header-click left as
underdetermined (§13).

Outcome: — (no-op, but separator hit-test still applies and
routes to §6.3 if hit-band fired instead).

### 6.5 P5 — Down primary below last row (empty body area)

Per handoff §4.9: "Focus PE."

- Modifier none: PE acquires focus (framework call from click on
  focusable widget — `on_focus` fires).
- `cursor` state: no change to `cursor.row_key` or `cursor.column_id`.
- `edit.session = Some(...)`: dispatched `RequestCommitEdit` first
  per single-edit invariant.

No archetype dependence (event is below cells).

### 6.6 P6 — Down non-primary

Per handoff §4.7: "Deferred" (context menu). Outcome: — (no-op).
PE returns `false`; event may bubble to ancestor handler if any.

No archetype dependence.

### 6.7 P7 — DoubleClick primary on cell

| Mod | A | B | C | D | E | F | G/H/I |
|---|---|---|---|---|---|---|---|
| None | HTS `toggle_by_id(node_id)` (Section disclosure toggle) + `ensure_focus_visible` | HTS `toggle_by_id(node_id)` if `has_children` else `RequestBeginEdit` route — but B is name column, not editable → `toggle_by_id` if has children, else — | — (Section-extra, no cursor) | — (not editable) | `FocusTo` + `FocusColumnTo {this}` + `RequestBeginEdit {row, col}` | **Forwarded to Checkbox** (DoubleClick = treated as Down → Up → Click → toggle). PE returns `false`. | `FocusTo` + `FocusColumnTo` + `RequestBeginEdit` |

`RequestBeginEdit` semantics: mount editor widget for cell, request
keyboard capture on it. Framework transitions to Capture mode.

If `edit.session = Some(other_cell)`: first commit other_cell per
single-edit invariant, then begin edit here.

If `edit.session = Some(this_cell)` for E/G/H/I: DoubleClick is
inside the editor widget's rect; forwarded to editor; PE returns
`false`. Editor decides (TextField: select word; SpinBox: select
all; etc.).

### 6.8 P8 — DoubleClick primary on column separator

Outer handles: `compute_auto_size_width` + `apply_column_width`
(`tree_view.rs:1144-1188` pattern). No archetype dependence.

### 6.9 P9 — DoubleClick primary on header

Outcome: — (no-op, no sort feature in PE — same as P4).

### 6.10 P10 — Up primary

Drag session active (`drag.active = true`):
- `did_extend = true`: `DragEnd` reducer + clear drag state +
  release pointer.
- `did_extend = false` (shift-click without movement):
  `ExtendTo { key: drag.anchor }` reducer + clear drag state +
  release pointer.

Resize active (`ResizeState::Dragging` or `Armed`):
- Outer's `finalize_resize` handles. No archetype dependence.

Otherwise: — (no-op).

### 6.11 P11 — Move (no buttons) — hover

- Over separator hit-band: outer sets `core.hovered_separator`,
  request `CursorIcon::ColResize`.
- Over cell content: per handoff §4.6: "Highlight only. No
  interaction." PE Core may track `hovered_cell: Option<(u64, ColumnId)>`
  for paint feedback. No intent emission.
- Body returns `false` to allow event to bubble (no consumption).

No archetype dependence beyond paint cosmetics.

### 6.12 P12 — Move during separator drag

Outer's Dragging arm: apply width via HTS, invalidate body layout,
request continuous frames. No archetype dependence.

### 6.13 P13 — Wheel

Forwarded to ScrollArea ancestor (PE does not consume). No
archetype dependence.

---

## 7. Navigation-Mode Keyboard Behavior Matrix

**Pre-conditions for all rows:** `keyboard_mode = Navigation`,
`captured_widget = None`. PE has keyboard focus (`core.focused = true`).

**Cursor state:** `cursor.row_key = Some(rk)`,
`cursor.column_id = Some(cc)` — i.e., a cell has the cursor.
"No cursor" sub-table follows after the main matrix.

### 7.1 Vertical row-axis (K3, K4, K11, K10 row-axis)

| Event | Modifier | Outcome |
|---|---|---|
| K3 Down / `j` | none | `FocusNext`. Wrap behavior on last row: `policy.wrap.row_axis = NoWrap` (default) → no-op. Preserves `cursor.column_id`. If next row is Section and `cursor.column_id` is Data: `cursor.column_id` clamps to first NonData. |
| K3 Down | Shift | `ExtendNext`. Same row-end semantics. |
| K3 Down | Ctrl/Cmd | `MoveFocusNext`. Same row-end semantics. |
| K4 Up / `k` | none / Shift / Ctrl | symmetric — `FocusPrevious` / `ExtendPrevious` / `MoveFocusPrevious`. |
| K10 Home | none / Shift / Ctrl | `FocusFirst` / `ExtendFirst` / `MoveFocusFirst`. |
| K10 End | none / Shift / Ctrl | `FocusLast` / `ExtendLast` / `MoveFocusLast`. |
| K11 PageUp | none / Shift | `FocusPage { delta: -page }` / `ExtendPage`. |
| K11 PageDown | none / Shift | `FocusPage { delta: +page }` / `ExtendPage`. |

All emit `cx.invalidate_layout()` + `request_scroll_to_focus`
afterwards (Step 0 §3.5 side-effect pattern).

### 7.2 Horizontal column-axis (K1, K2)

Depends on archetype-at-cursor + tree-state. The handoff §4.4
indicated tree expand/collapse semantics apply on the tree column.

| Event | At archetype | Tree state at cursor | Outcome |
|---|---|---|---|
| K2 Right / `l` | A (Name-Section) | collapsed (Section row, has children, not expanded) | HTS `expand_by_id`. `cursor.column_id` unchanged. |
| K2 Right | A | expanded | Per policy `tree_col_right_when_expanded`. Default per Step 0 D2: **descend** to first child row (preserving `cursor.column_id = first NonData`). |
| K2 Right | B (Name-Node) | has children, collapsed | HTS `expand_by_id`. |
| K2 Right | B | has children, expanded | Descend to first child (preserves column). |
| K2 Right | B | no children (leaf) | `FocusColumnNext`. Wrap: `policy.wrap.column_axis = NoWrap` → no-op at last column. |
| K2 Right | C — (cursor never here, Section Data column) | — | — |
| K2 Right | D, E, F, G, H, I | (irrelevant — not tree column) | `FocusColumnNext`. NoWrap default at last column. |
| K1 Left / `h` | A | expanded | HTS `collapse_by_id`. |
| K1 Left | A | collapsed (Section, has children) | Per policy `tree_col_left_when_collapsed`. Default per Step 0 D2: — (no-op — stays on Section). |
| K1 Left | B | expanded | HTS `collapse_by_id`. |
| K1 Left | B | collapsed, depth > 0 | Ascend to parent (preserves `cursor.column_id`). |
| K1 Left | B | collapsed, depth = 0 | — (NoWrap). |
| K1 Left | B | leaf, depth > 0 | Ascend to parent. |
| K1 Left | B | leaf, depth = 0 | — (NoWrap). |
| K1 Left | D, E, F, G, H, I | (any) | `FocusColumnPrevious`. NoWrap at first column → at first column, fall through to B / A behavior? **Underdetermined — §13.** Default candidate: NoWrap = literal no-op; cursor does not leave column 0 onto tree column without an explicit move. |

Shift, Ctrl/Cmd variants of K1/K2:
- Shift: combines with the column-axis move (ExtendTo at new cell)
  OR with the tree expand/collapse subtree (Ctrl/Cmd). Per
  `tree_view.rs:562-583, 628-649`: Ctrl+Right = subtree expand;
  Ctrl+Left = subtree collapse. PE inherits these on tree column
  archetypes (A, B). On non-tree archetypes (D–I), Ctrl+Right /
  Ctrl+Left have no defined extra semantic — Step 2.

### 7.3 Cell-mode Tab (K5, K6)

Per handoff §4.4 default, SPEC-HAL-328 INV-F8 trapped in scope:

| Event | At archetype | At position | Outcome |
|---|---|---|---|
| K5 Tab | any | not last navigable column | `FocusColumnNext`. |
| K5 Tab | any | last navigable column, not last row | `FocusNext` + `FocusColumnFirst`. **Default per handoff §4.4: wrap to next row.** |
| K5 Tab | any | last navigable column, last row | Per policy `tab_at_last`. Default: — (no-op; INV-F8 trapped in PE scope, no escape). |
| K6 Shift+Tab | any | not first navigable column | `FocusColumnPrevious`. |
| K6 Shift+Tab | any | first navigable column, not first row | `FocusPrevious` + `FocusColumnLast`. |
| K6 Shift+Tab | any | first navigable column, first row | Per policy `tab_at_first`. Default: — (no-op). |

"Navigable column for row kind": for Section rows, only the first
NonData column (1 column). Tab on Section row first column → wrap
to next row immediately (it is both first and last navigable for
that row).

### 7.4 Activation (K7, K8)

| Event | At archetype | Outcome |
|---|---|---|
| K7 `i` / Enter | A | `ActivationIntent::Activate` → HTS `toggle_by_id` (Section expand/collapse). |
| K7 `i` / Enter | B with children | HTS `toggle_by_id`. |
| K7 `i` / Enter | B leaf | — (nothing to activate). |
| K7 `i` / Enter | C | — (cursor cannot be here). |
| K7 `i` / Enter | D | — (not editable; not activatable). |
| K7 `i` / Enter | E | `RequestBeginEdit {row, col}` (mount editor + capture). Per SPEC-HAL-328 §3.1, framework also handles the Navigation→Capture transition. |
| K7 `i` / Enter | F | `ActivationIntent::Activate` → Checkbox child's `on_keyboard_activate` toggles state. Mode stays Navigation per SPEC-HAL-328 §3.3 (Category A activation). |
| K7 `i` / Enter | G | `RequestBeginEdit` (ComboBox: popup opens via Category E convention on capture-enter). |
| K7 `i` / Enter | H | `RequestBeginEdit` (ColorPickerField popup). |
| K7 `i` / Enter | I | `RequestBeginEdit` (KeyBinding capture — exact widget per OQ6). |
| K8 Space | A | `ActivationIntent::Activate` → HTS `toggle_by_id`. |
| K8 Space | B with children | HTS `toggle_by_id`. |
| K8 Space | F | Checkbox `on_keyboard_activate` toggles. Mode stays Navigation. |
| K8 Space | all others | Per SPEC-HAL-328 §3.3: "Fire the widget's primary action; do NOT change authority mode." For editable cells E, G, H, I, primary action via Space = same as `i`/Enter? Or different? **Underdetermined — §13.** Default candidate: Space = `ToggleFocused` selection action on the row (matches TreeView's Space binding at `tree_view.rs:745`). |

### 7.5 Escape (K9)

Per SPEC-HAL-328 §6 + INV-KBD-MODE-5:

| Pre-state | Outcome |
|---|---|
| `edit.session = Some(...)` | Cannot happen — edit ⇒ Capture mode, and K9 is the Navigation-mode key list. Captured Escape is §8 (C1). |
| Navigation mode, in PE scope (cursor on a cell) | Pop scope: focus returns to PE's parent. PE clears cursor cell state on scope-pop (Step 2: confirm whether cursor state persists for scope re-entry; SPEC-HAL-089 §9 says scope-pop restores parent's remembered position — PE's own cursor state is preserved when re-entering, that's PE-internal memory not framework focus memory). |
| Navigation mode, root scope (PE not in a parent scope) | — (no-op). |

### 7.6 Other navigation events

| Event | Outcome |
|---|---|
| K12 Other printable | — (INV-KBD-MODE-3: no widget-state mutation in Navigation mode). |
| K13 Ctrl/Cmd+a | `SelectAll`. |

### 7.7 No-cursor pre-state

If `cursor.row_key = None` and PE receives a keyboard event in
Navigation mode (e.g., user just clicked PE empty area to focus
it):

Per SPEC-HAL-328 §8.5: first focusable in scope. For PE: focus
first navigable cell on first visible row. Concrete:
- `cursor.row_key = visible_rows[0].node_id`,
- `cursor.column_id = first navigable column for that row's kind`.

Applies to K1–K11, K13. K12 still INV-KBD-MODE-3 no-op. K9 Escape
pops scope or no-op.

---

## 8. Capture-Mode Keyboard Behavior Matrix

**Pre-conditions:** `keyboard_mode = Capture`,
`captured_widget = edit.session.child_widget_id`, an editor widget
holds keyboard authority. PE itself does not handle these — the
editor does — but the matrix records the consequence at PE level.

| Event | Editor disposition (per SPEC-HAL-328 §2.3, §3.7) | PE-level outcome |
|---|---|---|
| C1 Escape | Framework releases unconditional. Editor's `on_capture_leave` per category. Per SPEC-HAL-328 §3.2: "no widget-specific Escape behavior" → editor does not emit `RequestCommitEdit`. | **release + cancel**: `edit.session = None`; unmount editor (next layout pass); cursor remains on same cell; mode → Navigation. Pre-edit value preserved (consumer was never mutated). |
| C2 Tab | Widget-first: TextField/SpinBox commit on Tab and return `false`. Framework: release, focus_next, auto-capture-if-eligible. | **release + commit**: editor emits `RequestCommitEdit` (→ `consumer.commit_cell`). `edit.session = None` on current cell. Framework focus_next + auto-capture chain governs next state. See §10.4. |
| C3 Shift+Tab | symmetric to C2 | symmetric (release + commit + chain). |
| C4 Ctrl/Cmd + key | Widget-first; if widget returns `false`, falls through to App scope binding registry. | No PE-level outcome unless the binding maps to a PE action. |
| C5 Other keys | Routed to editor. Editor handles per category (TextField types into buffer; SpinBox digit replaces value text; etc.). | No PE-level state change until editor itself emits commit/cancel. |

### 8.1 Per-category editor commit triggers

Per SPEC-HAL-328 §11.3 (C), §11.4 (D), §11.5 (E):

| Archetype | Editor | Enter in Capture | On commit |
|---|---|---|---|
| E String | TextField | commit content, release capture | TextField returns `RequestCommitEdit {String}` payload. |
| E Integer | SpinBox | commit parsed value, release capture | `RequestCommitEdit {Integer}`. |
| E Float | SpinBox | commit, release capture | `RequestCommitEdit {Float}`. |
| F Bool | Checkbox | (Bool is not capture-eligible; activation only — never enters this matrix) | n/a |
| G Choice | ComboBox | commit highlighted, close popup, release capture | `RequestCommitEdit {Choice}`. |
| H Color | ColorPickerField | commit selected, close popup, release capture | `RequestCommitEdit {Color}`. |
| I KeyBinding | (OQ6 — Step 2) | TBD per chosen widget | `RequestCommitEdit {KeyBinding}`. |

### 8.2 Capture-mode pointer events

Per SPEC-HAL-328 §3.5: click on a different widget in Capture mode
releases capture, focus moves, mode returns to Navigation.

For PE: click on a different cell while editing cell X →
- Framework release on editor X's widget. Editor X's `on_capture_leave`
  fires.
- **Disposition: commit** (default per editor category convention —
  see §10.1 release-trigger table).
- PE's edit session ends. Focus moves to clicked widget (PE itself
  — no per-cell focusable child). PE pointer handler processes the
  click per §6.

Click on cell X (same cell) while editing cell X: pointer event
goes to editor child first (it has the rect). Editor handles
locally; PE does not see it.

---

## 9. Drag-Select Sub-Matrix

Inherited from TreeView verbatim. Per Step 0 §5.2:

| Event | `drag.active=false` | `drag.active=true`, did_extend=false | `drag.active=true`, did_extend=true |
|---|---|---|---|
| P1 Shift + Down | Arm: `drag.anchor = row`; `drag.active = true`; capture pointer. | (cannot occur — pointer captured) | (cannot occur) |
| P11 Move (no buttons) | normal hover | (cannot occur — drag implies button held) | (cannot occur) |
| Move (Primary held) → row ≠ anchor | (cannot occur — no anchor) | `DragSelect { anchor, current }`; `did_extend = true`. | `DragSelect { anchor, current }`. |
| P10 Up | (n/a — no drag) | `ExtendTo { anchor }`; clear drag state. | `DragEnd`; clear drag state. |

Drag-select is row-axis only; `cursor.column_id` is preserved.

---

## 10. Edit Lifecycle State Transitions

### 10.1 State diagram

Two independent axes:

- **Release** = framework-level Capture → Navigation transition.
  Mandated by SPEC-HAL-328. Always happens on any exit.
- **Disposition** = what happens to the editor's pending value.
  Commit, cancel, or n/a. Independent of release mechanism.

```
Idle (no editor mounted, cell shows display label)
  │
  ├─ P7 DoubleClick on editable cell ─────────┐
  ├─ K7 i/Enter on focused editable cell ─────┤
  ├─ K5 Tab from prior cell (§3.7 auto-capture lands here, eligible) ─┤
  │                                            ▼
  │                                  Mounted + Captured
  │                                  (editor mounted in cell rect,
  │                                   framework Capture mode,
  │                                   editor holds keyboard)
  │                                            │
  │            ┌─ Enter in editor ─────────────► release + commit ─┐
  │            ├─ Tab / Shift+Tab in editor ───► release + commit + chain (§3.7) ─┤
  │            ├─ Click elsewhere (§3.5) ──────► release + commit (default policy) ─┤
  │            ├─ PE on_blur (F2) ─────────────► release + commit (default policy) ─┤
  │            ├─ Escape (C1, §3.2) ───────────► release + cancel ─────────────────┤
  │            ├─ Programmatic focus change (§3.9) ─► release + cancel ────────────┤
  │            └─ Editor destroyed (§3.6) ─────► release + cancel ─────────────────┤
  │                                                                                ▼
  └────────────────────────────────────────────────────────────────────►    Unmount + Idle
                                                                          (next layout pass)
```

**Release-trigger → disposition table:**

| Trigger | Release mechanism | Disposition | Source |
|---|---|---|---|
| Enter in editor | Widget-initiated (SPEC-HAL-328 §3.8) | **Commit** | Editor convention (Category C/D/E §11). Editor emits `RequestCommitEdit` then calls `release_keyboard_capture`. |
| Tab / Shift+Tab in editor (C2/C3) | Widget commits, returns `false`; framework releases for chain | **Commit** | Editor convention + §3.7 auto-capture chain. |
| Escape (C1) | Framework, unconditional (§3.2) | **Cancel** | SPEC-HAL-328 §3.2: no widget-specific Escape behavior; editor emits nothing; consumer never mutated. |
| Click elsewhere (§3.5) | Framework on capture transfer | **Commit** (default) | Not fixed by SPEC. Default per Category D/C/E editor convention; alternate via policy. |
| PE `on_blur` (F2) | Framework | **Commit** (default) | PE-local policy. Alternate: cancel. U14 in §13. |
| Programmatic focus change (§3.9) | Framework | **Cancel** | User did not initiate; no value to commit. |
| Editor destroyed (§3.6) | Automatic | **Cancel** (no widget exists to commit) | Editor cannot emit commit after destruction. |

### 10.2 Escape semantics in edit

Per SPEC-HAL-328 §3.2 + §6:

- C1 Escape in Capture: framework releases unconditional. **No
  rollback, no cancel, no state reset.**
- That phrasing refers to the editor's own visual state — caret
  position, popup state — which the framework does not reset; but
  the editor was never the source of truth for the value;
  PropertyDataSource is. The editor's internal buffer is discarded
  on unmount; consumer value preserved.
- **PE matrix outcome: Escape in edit = cancel.** Framework
  releases capture; editor's `on_capture_leave` does not emit
  `RequestCommitEdit`; PE unmounts editor with no
  `consumer.commit_cell` call.

### 10.3 Cross-cell pointer transition while editing

Already encoded in §10.1 row "Click elsewhere (§3.5)" — release +
commit (default). Sequence:

1. Click on cell B while editing cell A.
2. Framework release on editor A (per SPEC-HAL-328 §3.5).
3. Editor A's `on_capture_leave` fires.
4. Per editor category default: TextField commits content
   (Category D §11.4 → emit `RequestCommitEdit`); ComboBox commits
   highlighted option; ColorPickerField commits selected color;
   SpinBox commits parsed value.
5. PE schedules unmount of editor A.
6. Focus moves to PE (framework).
7. PE pointer handler runs §6.1 logic for cell B: cursor moves;
   single click does NOT begin edit on B (policy default).

Step 2 design item: define per-editor whether `on_capture_leave`
emits commit (default) or cancel.

### 10.4 Cross-cell keyboard transition while editing

C2 Tab during edit (covered in §8):
- Editor commits (emits `RequestCommitEdit`), returns `false`.
- Framework focus_next, auto-capture-if-eligible.

For PE this requires that **the next cell's editor be auto-mounted
on focus arrival with capture-eligible = true**, OR the framework
focus_next lands on the next cell-as-focus-target, PE intercepts
the focus change, mounts the editor, and the editor declares
capture-eligible = true for the auto-capture chain to fire on it.

This is the Step 0 §10 D3 architectural decision. Step 2.

### 10.5 Idempotent unmount

If `edit.session = Some(cell)` and PE observes via F4 that the
editor's capture was released by any path: PE unmounts on next
layout pass. Multiple release notifications (e.g., Tab chain
hitting capture-release then capture-enter on next) must not
double-unmount. Mechanism: `edit.session = None` is the unmount
trigger; setting it idempotent.

---

## 11. Body↔Outer Signaling (Inherited)

Identical to TreeView Step 0 §5.3 — no PE-specific changes:

- `core.body_widget_id` set by body on first event.
- Outer invalidates body via `invalidate_layout_by_id` after column
  width changes.
- Outer sets `core.requested_scroll_y`; body drains via
  `take_requested_scroll_y`.
- `core.focused` set by outer `on_focus`/`on_blur`; body reads for
  active/inactive selection paint.
- `core.hovered_separator` / `core.active_resize_separator` —
  outer-writer, body-paint-reader.

Plus PE-specific additions:

- `core.focused_column: Option<ColumnId>` — outer/keyboard writes;
  body paint reads (cell focus border distinct from row focus).
- `core.edit_session: Option<EditSession>` — body layout writes
  during mount; outer keyboard reads for guard checks; both clear
  on commit/cancel.
- `core.hovered_cell: Option<(u64, ColumnId)>` — body writes from
  P11; body paint reads.

Step 2 enumerates exact field set + ownership.

---

## 12. FORBID List (Prohibitions Across the Matrix)

Cross-cutting "must not happen" entries. Violation = bug.

- **FORBID-PE-EDIT-WITHOUT-CAPTURE.** PE must not enter edit state
  without the framework also being in Capture mode on the editor
  child. Edit and Capture are linked atomic.
- **FORBID-PE-MULTI-EDIT.** No more than one `edit.session` active
  at a time. Click-elsewhere or Tab in edit commits/cancels current
  before opening next.
- **FORBID-PE-NAVIGATION-MUTATION.** INV-KBD-MODE-3
  (SPEC-HAL-328): Navigation-mode keystrokes must not mutate any
  property value, editor state, or PropertyDataSource. They may
  only move cursor, focus, selection, and tree-expansion state.
- **FORBID-PE-ESCAPE-COMMITS.** Escape in Capture must not commit
  the pending value (SPEC-HAL-328 §3.2 + §10.2).
- **FORBID-PE-SECTION-DATA-CURSOR.** Cursor must not land on a Data
  column on a Section row. Section rows have one navigable cell
  (first NonData column).
- **FORBID-PE-CURSOR-ON-NON-VISIBLE.** Cursor must not point at a
  collapsed-and-hidden row. After topology mutations,
  `ensure_focus_visible` re-anchors cursor (and `focused_column`
  must follow to a valid column for the new row's kind).
- **FORBID-PE-WIDGET-STATE-DIVERGE-FROM-CORE.** Editor widgets must
  not maintain shadow value state. Source of truth on display =
  PropertyDataSource via `cell_value(row, column)`. Source of
  truth during edit = editor's internal buffer until commit;
  immediately after commit, source returns to PropertyDataSource.
- **FORBID-PE-TAB-ESCAPE-SCOPE.** Tab and Shift+Tab in Navigation
  mode must not move focus out of PE (INV-F8 trapped in scope).
  Step 2: confirm enforcement mechanism (PE consumes Tab and
  returns `true` from handle_event).
- **FORBID-PE-DOUBLE-DISPATCH.** Body must not handle `Event::Text`
  (per `tree_view.rs:947-966` pattern). Outer handles Key in
  Target phase; Text events are dropped at the body to prevent
  the documented paired-event double-dispatch regression.
- **FORBID-PE-MOUNT-WITHOUT-VISIBLE.** Editor widgets must not be
  mounted for cells in non-visible rows. Edit-on-keyboard-arrival
  must happen after `ensure_focus_visible` + scroll-to-focus.
- **FORBID-PE-PERMISSION-BYPASS** (Q2 — foundational seam).
  No intent emission path in §6–§9 may skip the permission gate
  (§2.6). With the default always-permit gate this is trivially
  satisfied; the rule prevents future code from adding direct
  intent emission that bypasses the seam when the access policy
  port lands.

---

## 13. Underdetermined Cells

Behavior axes the matrix records the candidate default for but
where Step 2 / Step 3 must fix the final answer or where a JC
decision is required.

| ID | Axis | Default candidate | Source of uncertainty |
|---|---|---|---|
| **U1** | `tree_col_right_when_expanded` (K2 on expanded tree row) | Descend to first child | TreeView reference (`tree_view.rs:608-625`); cell-mode adds preservation of `cursor.column_id` — Step 2 to confirm column preserved across descent. |
| **U2** | `tree_col_left_when_collapsed_section_root` (K1 on collapsed Section at depth 0) | — (no-op) | Step 2 default; alternate: do nothing different from non-Section. |
| **U3** | First-column Left wrap (K1 on data column 0) | — (no-op, NoWrap default) | Per handoff §4.3 wrap default; alternate: collapse current row's parent if any (TreeView-style ascend) — Step 2. |
| **U4** | Last-column Right on leaf (K2 on data last column, leaf row) | — (NoWrap) | Same. |
| **U5** | K8 Space on E/G/H/I cells | `ToggleFocused` selection (TreeView parity) | Alternate per SPEC-HAL-328 §3.3 reading: Space = activate the focused thing without mode change → could mean "begin edit on Space" (rejected: contradicts §3.3 "no mode change"); or "no-op" — Step 2. |
| **U6** | Header click (P4) | — (no-op) | Handoff §4.8: mirror ListView/TreeView; both have no header click action beyond separator hit-band. Sort-on-header is a future feature. Step 2 confirms no-op for v2. |
| **U7** | KeyBinding editor widget (archetype I) | Per OQ6 — JC decision pending | Open question. |
| **U8** | Filter feature carry-over | Per OQ8 — JC decision pending | Open question. |
| **U9** | Tab/Shift+Tab cell traversal mechanism | (a) per-cell focusable children with structural Tab order driving framework focus_next + auto-capture, OR (b) PE intercepts editor return-false and runs own cell-advance. | Step 0 §10 D3; Step 2 architectural decision. (a) preferred. |
| **U10** | Click-elsewhere disposition (§3.5) for editors that lose capture | Commit (default per category) | Per editor category convention; Step 2 confirms for each editor type. |
| **U11** | Cursor column preservation across row jump if target row's column kind set differs (e.g., Data → Section) | Clamp to first NonData column on Section; restore to last-known-Data column when returning to a Data row | Step 2 enumerates the rule precisely; alternate: forget last-Data column. |
| **U12** | Pointer Down on archetype C (Section row Data column) | Route to A's outcome (cursor moves to first NonData column) | Step 2: confirm or alternative no-op behavior. |
| **U13** | Pointer outside any cell (rare — body extent beyond last row) | P5 (focus PE) | Already recorded; flag for confirmation. |
| **U14** | PE blur disposition (F2) | Commit pending edit | Step 2 confirms; alternate: cancel. |
| **U15** | Access policy port (full surface — query types, action enums, masking, mid-edit revocation, visual feedback) | Default always-permit gate; full port deferred to separate effort | JC: foundational seam reserved in this rewrite (§2.6, FORBID-PE-PERMISSION-BYPASS). Full port comes from JC's Go implementation later. Not priority for this rewrite. |

---

## 14. Inputs Carried to Step 2

- §2 intent vocabulary (closed set, mechanism-agnostic),
  including §2.6 permission gate seam.
- §3 cell archetypes A–I (matrix column dimension).
- §4 state variables — Core field shape contract.
- §6–8 outcome tables — design must produce code that conforms.
- §10 edit lifecycle — release/disposition split (§10.1
  release-trigger table); mount/unmount + capture entry/exit
  ordering.
- §11 Body↔Outer signaling list — Core field set delta vs TreeView.
- §12 FORBID list — invariants for SPEC-HAL-260 v2 §Invariants,
  including FORBID-PE-PERMISSION-BYPASS.
- §13 Underdetermined cells — Step 2 must close each (or surface
  to JC), except U15 which is deferred to access policy port.

---

**End of Step 1 (v2).**
