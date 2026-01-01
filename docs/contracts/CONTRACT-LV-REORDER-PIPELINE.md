# CONTRACT-LV-REORDER-PIPELINE

## Status: ACTIVE

**Canonical Demo:** `examples/listview_column_reorder_minimal_demo.rs`

---

## What This Contract Proves

This contract locks the **full column reorder pipeline** for ListView:

```text
(pointer lifecycle) → resolve intent → reorder directive → structure directive → controller applies → set_columns()
```

The demo simulates a complete drag-drop reorder operation:

1. **Press** on column 1 header → `DragCandidate`
2. **Drag** over column 3 header → `Dragging`
3. **Active** (release) over column 3 header → `DropCandidate`
4. Map intent → `ColumnReorderDirective::WantsReorder`
5. Map directive → `ColumnStructureDirective::Move`
6. Controller applies mutation
7. External reinjection via `set_columns()`

**Expected transformation:** `[1, 2, 3]` → `[2, 3, 1]`

---

## Pipeline Stages Locked

| Stage | Function/Type | Locked Behavior |
|-------|---------------|-----------------|
| Intent Resolution | `resolve_column_reorder_intent()` | Press → DragCandidate, Drag → Dragging, Active → DropCandidate |
| Reorder Directive | `map_reorder_intent_to_directive()` | DropCandidate → WantsReorder |
| Structure Directive | `map_reorder_directive_to_structure_directive()` | WantsReorder → Move |
| Controller Mutation | `ColumnStructureController::apply_directive()` | Move(1, 0→2) yields [2, 3, 1] |
| Reinjection | `ListView::set_columns()` | Accepts updated column order |

---

## Locked Values (DO NOT MODIFY)

These values are part of the contract. Changing them invalidates the contract:

| Parameter | Value | Rationale |
|-----------|-------|-----------|
| `col1_point` | `Point::new(50.0, 20.0)` | Center of column 1 header cell zone |
| `col3_point` | `Point::new(250.0, 20.0)` | Center of column 3 header cell zone |
| Initial columns | `[1, 2, 3]` | Minimal set for reorder proof |
| Expected result | `[2, 3, 1]` | Column 1 moved from index 0 to index 2 |
| Header height | `40.0` | Standard test geometry |
| Column width | `100.0` | Standard test geometry |

---

## What Must NEVER Change Without a New RFC

1. **Pointer coordinates** — These are precisely chosen for the column geometry
2. **Interaction phases** — Press → Drag → Active sequence
3. **Expected output** — `[2, 3, 1]` is the only valid result
4. **Pipeline function signatures** — Breaking these breaks the demo
5. **Intent/Directive mappings** — The state transitions are locked

---

## Evolution Policy

**FORBIDDEN:**

- Modifying this demo to accommodate broken code
- Adjusting coordinates or expected output to "fix" failures
- Removing or skipping pipeline stages
- Adding "improvements" or "cleanups"

**PERMITTED:**

- Creating a **new** demo for **new** behavior (requires RFC)
- Adding additional contract demos that don't modify this one
- Fixing bugs in ListView/controller that caused the demo to fail

---

## CI / Assert Mode

Run silently and panic on deviation:

```bash
HALCYON_CONTRACT_ASSERT=1 cargo run --release --example listview_column_reorder_minimal_demo
```

Exit code 0 = contract satisfied.
Non-zero = pipeline regression.

---

## Lineage

- **RFC-HAL-118Q**: Column interaction semantic foundation
- **Stages 26–31**: Intent/Directive pipeline implementation
- **Stage 32**: Minimal reorder demo creation
- **Stage 33**: Contract promotion (this document)

---

## If This Demo Fails

1. **Do NOT modify the demo** — the demo is correct
2. Find the regression in:
   - `src/widgets/list_view.rs` (intent resolution, directive mapping)
   - `src/model/column_controller.rs` (structure mutation)
3. Fix the regression
4. Re-run the demo to confirm fix
5. Commit the fix with reference to this contract

---

## How to Run (CI Commands)

**Release contract verification (silent, panics on deviation):**

```bash
HALCYON_CONTRACT_ASSERT=1 cargo run --release --example listview_column_reorder_minimal_demo
```

**Debug tripwire tests (library tests only):**

```bash
cargo test --lib list_view_tests::test_stage34
```

**Full contract verification (both):**

```bash
cargo test --lib list_view_tests::test_stage34 && \
HALCYON_CONTRACT_ASSERT=1 cargo run --release --example listview_column_reorder_minimal_demo
```

Exit code 0 = all checks pass.
