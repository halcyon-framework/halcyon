# SPEC-HAL-260: PropertyEditor & Grid Specialization Model

**Status:** Draft (Binding upon adoption)
**Layer:** Substrate Specialization
**Depends On:**
- SPEC-HAL-255 (Column Geometry Engine Extraction)
- SPEC-HAL-256 (Row Topology Engine Architecture)
- SPEC-HAL-257 (Virtualization Strategy Layer)
- SPEC-HAL-258 (Engine Invalidation Graph & Data Flow Law)
- SPEC-HAL-259 (HierarchicalTabularSubstrate Architecture)

---

## 1. Purpose

Define how:
- PropertyEditor
- Grid

are built as specializations of extracted structural engines, not as forks of ListView or ad-hoc widget branches.

This SPEC formalizes:
- Engine composition
- Topology specialization
- Navigation specialization
- Virtualization specialization
- Editing integration boundaries

This is a structural model, not a UI design.

---

## 2. Core Principle

There is no "ListView reuse" for these systems.

There is:
- Shared engines
- Specialized topology
- Specialized navigation
- Specialized editing behavior

No substrate may depend on ListView internals.

---

## 3. Shared Engine Baseline

All specializations share:
- ColumnGeometryEngine (SPEC-255)
- SelectionEngine
- ScrollState
- InvalidationGraph (SPEC-258)

They diverge only at:
- RowTopologyEngine
- VirtualizationStrategy
- NavigationEngine (optional layer)
- EditingEngine (if required)

---

## PART I — PropertyEditor

---

## 4. PropertyEditor Structural Shape

PropertyEditor is:
- Hierarchical
- Often multi-column
- Type-aware
- Inline-editable
- Row-driven (primary axis is vertical)

It uses:
- HierarchicalRowTopology
- ColumnGeometryEngine
- HierarchicalBlockVirtualization
- SelectionEngine
- EditingEngine

It does NOT use ListView.

---

## 5. PropertyRowTopology

PropertyRowTopology extends HierarchicalRowTopology with:
- Type metadata per node
- Optional grouping nodes
- Optional virtual nodes (computed categories)
- Stable identity per property path

Required capabilities:
- Parent/child relationships
- Expand/collapse
- Depth calculation
- Deterministic projection
- O(1) row_index lookup

Forbidden:
- No column knowledge
- No editing logic
- No rendering semantics

---

## 6. Property Editing Layer

PropertyEditor introduces EditingEngine:

Responsibilities:
- Cell activation
- Editor lifecycle
- Commit / cancel
- Type-based editor selection
- Validation

EditingEngine must:
- Operate only on row_id + column_id
- Not mutate topology
- Not mutate geometry
- Not trigger virtualization rebuild

Editing is a local concern.

---

## 7. PropertyEditor Invariants

**INV-PE-001 — Topology Isolation**

Editing must not trigger topology rebuild unless adapter revision changes.

---

**INV-PE-002 — Column Geometry Stability**

Type changes must not mutate column widths.

---

**INV-PE-003 — Deterministic Projection**

Projection must depend only on:
- Adapter revision
- Expansion state

Editing state must not affect projection order.

---

**INV-PE-004 — Virtualization Independence**

Collapsed subtree remains single virtualization block.

Inline editing must not expand or shrink virtualization window unpredictably.

---

## 8. PropertyEditor Composition

```
PropertyEditorSubstrate
  ├─ ColumnGeometryEngine
  ├─ PropertyRowTopology
  ├─ HierarchicalBlockVirtualization
  ├─ SelectionEngine
  ├─ EditingEngine
  └─ ScrollState
```

---

## PART II — Grid

---

## 9. Grid Structural Shape

Grid is:
- Flat row topology
- Two-dimensional navigation
- Potential row + column virtualization
- Cell-level selection
- Cell-level editing

It uses:
- FlatRowTopology
- ColumnGeometryEngine
- GridVirtualizationStrategy
- CellNavigationEngine
- SelectionEngine
- EditingEngine

Grid is not a ListView.

---

## 10. GridRowTopology

GridRowTopology is:
- Flat
- Identity-based
- Deterministic row order

No hierarchy.

No expansion state.

No depth semantics.

---

## 11. Grid Virtualization

Grid may require:
- Row virtualization
- Column virtualization
- Cell windowing

GridVirtualizationStrategy must:
- Compute visible rows
- Compute visible columns
- Produce visible cell window

Forbidden:
- No topology mutation
- No geometry mutation
- No selection mutation

---

## 12. CellNavigationEngine

Grid requires explicit 2D navigation:
- Up/Down = row movement
- Left/Right = column movement
- Tab traversal
- Range selection via shift

This engine operates on:
- (row_index, column_index)
- Visible window mapping

It must not:
- Mutate topology
- Mutate geometry

---

## 13. Grid Invariants

**INV-GRID-001 — Row/Column Separation**

Row topology must not depend on column geometry.

Column geometry must not depend on row topology.

---

**INV-GRID-002 — Cell Window Determinism**

Given:
- Row window
- Column window

Visible cell matrix must be deterministic.

---

**INV-GRID-003 — Virtualization Non-Feedback**

Scrolling must not mutate:
- Topology
- Selection
- Geometry

---

## 14. PropertyEditor vs Grid — Structural Contrast

| Aspect | PropertyEditor | Grid |
|---|---|---|
| Topology | Hierarchical | Flat |
| Columns | Often 2-3 | Many |
| Navigation | Vertical-first | 2D |
| Virtualization | Hierarchical block | Row + column |
| Editing | Per-row property | Per-cell |
| Depth | Yes | No |

They share geometry and selection, not topology.

---

## 15. Performance Model

PropertyEditor:
- O(1) row_index
- O(k) visible slice
- Collapsed subtree avoids projection cost

Grid:
- O(1) row lookup
- O(1) column lookup
- O(vr x vc) cell window where vr, vc are visible counts

No full-table scan allowed per frame.

---

## 16. Anti-Patterns Explicitly Forbidden

- Copying ListView and renaming it
- Embedding hierarchy logic inside TabularSubstrate
- Mixing editing state into topology engine
- Allowing geometry change to trigger topology rebuild
- Allowing selection to rebuild projection

---

## 17. Migration Path

1. Extract ColumnGeometryEngine (SPEC-255)
2. Introduce RowTopology abstraction (SPEC-256)
3. Introduce VirtualizationStrategy abstraction (SPEC-257)
4. Refactor TabularSubstrate to FlatRowTopology
5. Implement HierarchicalTabularSubstrate
6. Implement PropertyEditorSubstrate
7. Implement GridSubstrate

Each step must preserve invariants.

---

## 18. Architectural Commitment

This SPEC establishes:
- PropertyEditor is not a specialized ListView.
- Grid is not a more advanced ListView.
- Both are engine compositions with specialized topology.

If this separation is violated, the framework will collapse under combinatorial special cases.

This SPEC formalizes the specialization path for future complex components.

---

End of SPEC-HAL-260
