# RFC-HAL-134: Variable Item Height Virtualization Invariants

Status: Design / Binding
Layer: Virtualization Core
Applies to: List, VirtualList, any widget using heterogeneous item heights
Depends on: RFC-HAL-131B
Supersedes: None
Closure Level: Hard (engine-grade)

---

## 1. Scope

This RFC defines engine-grade invariants for virtualization when item heights are non-uniform and only partially known.

It formalizes:

* how item heights are measured, cached, and accumulated
* how scroll_offset → visible_range is derived with heterogeneous heights
* how realization behaves when measurements are incomplete
* determinism, purity, monotonicity, and idempotence guarantees

Correctness dominates performance.
Prediction, speculation, and heuristic guessing are forbidden.

---

## 2. Definitions

* **Measured height** — actual height obtained from a completed layout pass
* **Unknown height** — item whose height has not yet been measured
* **Height table** — indexed storage of measured heights
* **Cumulative height table** — prefix sum over heights (measured + defaults)
* **Visible range** — logical item indices intersecting the viewport
* **Realized range** — logical indices instantiated (per RFC-HAL-131B)

---

## 3. Core Principles

* Variable height virtualization is **data-driven**, not predictive
* Scroll math must remain **pure and deterministic**
* Unknown heights must not destabilize visible_range
* Measurement may refine state, but never retroactively rewrite history

---

## 4. Height Measurement Invariants

INV-VIRT-HGT-1
An item’s height may transition only once from unknown → measured.
Once measured, height is immutable until item identity changes.

INV-VIRT-HGT-2
Measured heights MUST be cached by logical index.
They MUST NOT depend on realization order, slot reuse, or frame timing.

INV-VIRT-HGT-3
Height measurement MUST occur only during layout.
No measurement during input, scroll, hit-testing, or event routing.

---

## 5. Unknown Height Policy

INV-VIRT-HGT-4
Unknown heights MUST be represented by a deterministic fallback height.
The fallback MUST be constant for the lifetime of the list instance.

INV-VIRT-HGT-5
Fallback height MUST be used consistently in all computations:

* scroll_offset → visible_range
* cumulative height table
* realized_range derivation

INV-VIRT-HGT-6
Changing fallback height after first layout is forbidden.

---

## 6. Cumulative Height Table Invariants

INV-VIRT-HGT-7
Cumulative height table MUST be a pure prefix sum of:

* measured heights where available
* fallback height where unknown

INV-VIRT-HGT-8
Cumulative height table MUST be monotonically increasing.

INV-VIRT-HGT-9
Updates to the cumulative table MAY only occur when:

* a new height is measured
* item count changes

---

## 7. Scroll → Visible Range Mapping

INV-VIRT-HGT-10
visible_range MUST be computed exclusively from:

* scroll_offset
* viewport height
* cumulative height table

INV-VIRT-HGT-11
visible_range computation MUST be deterministic for identical inputs.

INV-VIRT-HGT-12
visible_range.start MUST be monotonic with scroll direction:

* scrolling down → start non-decreasing
* scrolling up → start non-increasing

INV-VIRT-HGT-13
Measuring a previously unknown item MUST NOT retroactively change
visible_range for the current scroll_offset.

---

## 8. Realization Invariants (Variable Height)

INV-VIRT-HGT-14
realized_range MUST depend ONLY on:

* visible_range
* prefetch policy
* height table (measured + fallback)

INV-VIRT-HGT-15
realized_range MUST NOT depend on:

* raw scroll offset
* scroll velocity or deltas
* input events
* layout pass count

INV-VIRT-HGT-16
Re-running layout with identical inputs MUST NOT change:

* visible_range
* realized_range
* widget identity ordering

---

## 9. Measurement Refinement Rules

INV-VIRT-HGT-17
When an item transitions from fallback → measured height:

* cumulative height table may be updated
* future visible_range computations may differ
* current frame visible_range MUST remain stable

INV-VIRT-HGT-18
No “scroll correction”, snap, or compensation is permitted when
measurements arrive.

---

## 10. Forbidden Behaviors

The following are explicitly forbidden:

* Predicting heights from neighbors
* Averaging previously measured items
* Retroactive scroll offset adjustment
* Re-centering viewport after measurement
* Coupling realization to measurement order
* Measuring outside layout

Violations require a new RFC.

---

## 11. Closure Condition

INV-VIRT-HGT-COMPLETE-1
Variable height virtualization is considered complete iff:

* visible_range depends only on scroll_offset + cumulative height table
* realized_range depends only on visible_range + prefetch
* measurement refines future state only
* repeated layout with identical inputs is idempotent
* no scroll, input, or layout side effects leak across layers

Any change violating this invariant requires an explicit RFC amendment.

---

## 12. Relationship to Other RFCs

* RFC-HAL-131B defines base virtualization and realization purity
* RFC-HAL-134 extends it to heterogeneous geometry
* Future RFCs may layer optimizations but MUST preserve these invariants

---

End of RFC-HAL-134
