---
doc-id: halcyon-generated-authority-conformance-ledger
class: generated
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-25
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-309
---

# Authority / Conformance Ledger (Generated)

**Generated mechanically** by
`scratchpad/gen_authority_ledger.sh` (bash + grep -E + awk, `LC_ALL=C`,
files processed in sorted order) at working-tree HEAD
`fa9fd4511b687a86e1738b95261a9f3955404135`. Content authority is the
pin `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`: every commit between
pin and HEAD is documentation-only (`git diff --name-only
b3be05fc..fa9fd451 -- ':(exclude)docs/guide/**'` is empty), so
`docs/specs/` and `src/` are byte-identical to the pin; none of the
four dirty working-tree files is under `docs/specs/`.

Extraction rules (verbatim, no reinterpretation):
- SPEC identity = filename stem; authority family = second filename
  segment (census at this revision: HAL 413, R 20, PM 18, MC 1 = 452);
  title = first `#`/`##` heading line.
- Status = first line matching `^\**Status:?\**`, quoted verbatim;
  absence recorded as a finding.
- Header fields = lines 1-30 matching
  `^\**(Layer|Scope|Depends|Supersedes|Superseded|Amends|Amended|Narrowly amends|Extends|Extended|Enforced|Relation|Constitution)…:`, verbatim.
- Named identifiers = distinct regex matches
  `INV-[A-Z0-9]+(-[A-Z0-9]+)*` / `FORBID-[A-Z0-9]+(-[A-Z0-9]+)*`
  per file (mentions; a spec citing another spec's identifier lists it
  too — the cross-citation index below disambiguates).
- Unnamed binding contracts = line numbers containing uppercase
  `MUST`/`SHALL`/`REQUIRED` (word-bounded); locations are their
  identity. Reproduce any line list with:
  `grep -nE '\b(MUST|SHALL|REQUIRED)\b' docs/specs/<file>`.
- Draft authority is never upgraded: the ledger repeats status strings
  verbatim and classifies nothing as binding that does not declare it.

## 1. Union and Reconciliation Proofs

| Quantity | Value | Proof rule |
|---|---|---|
| SPEC files on disk | 452 | `find docs/specs -name '*.md' \| wc -l` |
| Per-SPEC blocks below | 452 | `grep -c '^### SPEC-'` on this file — MUST equal files on disk |
| Distinct INV identifiers (specs) | 3272 | `grep -rEoh 'INV-[A-Z0-9]+(-[A-Z0-9]+)*' docs/specs --include='*.md' \| sort -u \| wc -l` |
| Distinct FORBID identifiers (specs) | 362 | same pattern for FORBID |
| INV index rows below | 3272 | one row per distinct token — MUST equal distinct INV |
| FORBID index rows below | 362 | MUST equal distinct FORBID |
| (token,file) INV citation pairs | 4062 | sum of per-file distinct lists |
| (token,file) FORBID citation pairs | 383 | sum of per-file distinct lists |
| INV tokens cited by exactly one spec | 2994 | trivially owned |
| INV tokens cited by >1 spec | 278 | cross-citation index §3 |
| FORBID tokens cited by exactly one spec | 345 | trivially owned |
| FORBID tokens cited by >1 spec | 17 | cross-citation index §3 |
| Uppercase MUST/SHALL/REQUIRED lines (total) | 2131 | `grep -rEc` sum |

No pagination or truncation exists in this generation path: every
file is read whole by `grep`/`rg`; the block count equals the file
count; the index row counts equal the distinct-token counts.

## 2. Declared-Status Census (verbatim strings)

```text
  88 **Status:** Draft
  68 **Status:** Binding
  53 **Status:** Draft (Binding upon adoption)
  22 **Status:** Implemented
  19 **Status:** Deprecated
  15 **Status:** Implemented / Closed
  15 **Status:** Active
  14 **Status:** Design — Approved
  13 **Status:** Design / Binding
  12 **Status:** PROPOSED
  10 Status: Draft
   8 (NO STATUS LINE FOUND)
   7 **Status:** Design – Not Implemented
   6 Status: Implemented
   5 **Status:** Proposed
   5 **Status:** Implemented / Binding
   4 **Status:** Design
   4 **Status:** Active / Binding
   3 **Status:** Post-Mortem + Permanent Rule
   3 **Status:** Draft (Foundational)
   3 **Status:** Design — Binding upon adoption (implementation gated on task authorization; no code authorized by this document)
   2 Status: Design – Not Implemented
   2 Status: Binding / Locked
   2 **Status:** Satisfied by Enforcement
   2 **Status:** PROPOSED (Amended)
   2 **Status:** Draft / Binding
   2 **Status:** Deferred — After gradient pipeline (R-012-v2)
   2 **Status:** Complete
   2 **Status:** CLOSED (Fully Implemented)
   1 Status: Superseded (split into SPEC-HAL-131A and SPEC-HAL-131B)
   1 Status: Phase 1 + Phase 2 Implemented / Binding
   1 Status: Design
   1 Status Note:
   1 **Status:** Verified
   1 **Status:** Superseded — never implemented. Superseded by SPEC-HAL-334 (Time Model), SPEC-HAL-335 (TemporalSubstrate Architecture), and SPEC-HAL-336 (TimelineHeader and TimelineCanvas).
   1 **Status:** Superseded — by SPEC-HAL-260A (PropertyEditor).
   1 **Status:** Stage-4 Implemented (Proper Frame Timing + Vertical Alignment)
   1 **Status:** Stage 2A Implemented
   1 **Status:** Stable
   1 **Status:** Ruled — fork (b), SpanTree-first, adopted (§6). §7 answered by SPEC-HAL-340 (Q1) and SPEC-HAL-341 (Q2–Q8). No code is authorized by this document; implementation is gated by SPEC-HAL-341 tasks.
   1 **Status:** Retired — Superseded by SPEC-R-020 (GPU Scissoring & Stencilless Clip Regions)
   1 **Status:** Retired — Stroke rendering handled by SPEC-R-004 path pipeline tessellation. Dedicated stroke engine deferred indefinitely.
   1 **Status:** Retired — SDF functions inlined in shadow/gradient shaders per SPEC-R-013-v2. Full SDF pipeline deferred indefinitely.
   1 **Status:** Retired — Premultiplied alpha blending sufficient for current needs. Advanced blend modes deferred indefinitely.
   1 **Status:** Retired — No current consumer. Deferred indefinitely.
   1 **Status:** Retired — No current consumer. Composition handled by existing scene graph and batcher.
   1 **Status:** Retired — Depends on R-007 which is retired. Advanced blend modes deferred indefinitely.
   1 **Status:** Permanent Process Document (Binding)
   1 **Status:** Permanent Appendix to SPEC-HAL-002
   1 **Status:** Partially Implemented
   1 **Status:** PROPOSED (§1–10 active; §11–12 superseded by SPEC-HAL-264 + SPEC-HAL-265)
   1 **Status:** Implemented / Locked
   1 **Status:** Implemented (Stages 1-4 Complete)
   1 **Status:** Implemented (Stage 20 Complete)
   1 **Status:** Implemented (Revision 4 — Final)
   1 **Status:** IMPLEMENTED (engine-level)
   1 **Status:** Foundational / Binding
   1 **Status:** Foundational (Immutable except for explicit amendments)
   1 **Status:** Foundational
   1 **Status:** Final
   1 **Status:** Draft Amendment to SPEC-HAL-226
   1 **Status:** Draft / Binding Amendment
   1 **Status:** Draft (v3)
   1 **Status:** Draft (v2)
   1 **Status:** Draft (Proposed)
   1 **Status:** Draft (Proposed rewrite)
   1 **Status:** Draft (Exploratory / Future)
   1 **Status:** Draft (Binding upon acceptance)
   1 **Status:** Draft (Amendment)
   1 **Status:** Design — Partially Implemented
   1 **Status:** Design — In Progress
   1 **Status:** Design Note
   1 **Status:** Deferred — After theming system
   1 **Status:** Deferred — After core visual polish (R-013-v2, R-012-v2, R-015-v2)
   1 **Status:** DEPRECATED — Historical Reference Only
   1 **Status:** Compositor-Complete (upstream routing pending)
   1 **Status:** Closed / Complete
   1 **Status:** CLOSED / Binding
   1 **Status:** Binding — Phase Boundary Enforcement: COMPLETE
   1 **Status:** Binding Addendum
   1 **Status:** Binding / Enforcement
   1 **Status:** Binding (Tests/Process)
   1 **Status:** Binding (Amendment)
   1 **Status:** Adopted
   1 **Status:** Active / Foundational
   1 **Status:** Active (root cause unresolved)
   1 **Status:** Active (Binding)
   1 **Status: Historical. Superseded by SPEC-HAL-085A. Not binding.**
```

## 3. Identifier Cross-Citation Index (tokens cited by more than one spec)

One row per token cited in multiple spec files; single-file tokens
are owned by their sole citing spec (listed in its §4 block).

```text
INV-1  (5): SPEC-HAL-021-Animations.md,SPEC-HAL-021A-Pressed-Visual-Phase.md,SPEC-HAL-078-Layout-Transitions-v1.md,SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md,SPEC-HAL-261-Engine-Boundary-and-Ownership-Law.md
INV-10  (2): SPEC-HAL-021-Animations.md,SPEC-HAL-078-Layout-Transitions-v1.md
INV-164-2  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md
INV-174-1  (2): SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-174-2  (2): SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-174-3  (2): SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-174-5  (2): SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-174-7  (2): SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-2  (5): SPEC-HAL-021-Animations.md,SPEC-HAL-021A-Pressed-Visual-Phase.md,SPEC-HAL-078-Layout-Transitions-v1.md,SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md,SPEC-HAL-261-Engine-Boundary-and-Ownership-Law.md
INV-226-B1  (2): SPEC-HAL-226-Tooltip-Hint-Help-Surfaces.md,SPEC-HAL-226A-Tooltip-Wrapper-Consumer-API-Contract.md
INV-228-D1  (2): SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-228-NavigationHost-Navigation-State-Authority-and-Resolution.md
INV-246-06  (2): SPEC-HAL-246-SurfaceStack-Navigation-Projection-Contract.md,SPEC-HAL-248-Runtime-Navigation-Projection-Pull.md
INV-284-C5  (2): SPEC-HAL-284-Infinite-Canvas.md,SPEC-HAL-335-TemporalSubstrate-Architecture.md
INV-287-CR1  (2): SPEC-HAL-287-Port-Model.md,SPEC-HAL-289-Connection-Interaction.md
INV-287-CR2  (2): SPEC-HAL-287-Port-Model.md,SPEC-HAL-289-Connection-Interaction.md
INV-287-CR4  (2): SPEC-HAL-287-Port-Model.md,SPEC-HAL-289-Connection-Interaction.md
INV-287-CR5  (2): SPEC-HAL-287-Port-Model.md,SPEC-HAL-289-Connection-Interaction.md
INV-287-R3  (2): SPEC-HAL-287-Port-Model.md,SPEC-HAL-289-Connection-Interaction.md
INV-288-G1  (2): SPEC-HAL-288-Wire-Rendering.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-288-G2  (2): SPEC-HAL-288-Wire-Rendering.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-288-H2  (2): SPEC-HAL-288-Wire-Rendering.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-288-R1  (2): SPEC-HAL-288-Wire-Rendering.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-296-5  (2): SPEC-HAL-296-Plot.md,SPEC-HAL-296A-ScatterSeries.md
INV-296-GPU1  (2): SPEC-HAL-296-Plot.md,SPEC-HAL-296A-ScatterSeries.md
INV-3  (5): SPEC-HAL-021-Animations.md,SPEC-HAL-021A-Pressed-Visual-Phase.md,SPEC-HAL-078-Layout-Transitions-v1.md,SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md,SPEC-HAL-261-Engine-Boundary-and-Ownership-Law.md
INV-334-3  (3): SPEC-HAL-334-Time-Model.md,SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-340-Temporal-Containment.md
INV-335-D1  (3): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-338-Connector-Route-Geometry.md,SPEC-HAL-340-Temporal-Containment.md
INV-335-D2  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-340-Temporal-Containment.md
INV-335-D3  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-342-Temporal-Emphasis.md
INV-335-D4  (3): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-335-G3  (4): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-339-Temporal-Containment-and-the-SpanTree-Projection.md,SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md
INV-335-G4  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md
INV-335-G5  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md
INV-335-I1  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md
INV-335-ID1  (4): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-340-Temporal-Containment.md,SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md,SPEC-HAL-342-Temporal-Emphasis.md
INV-335-R2  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md
INV-335-S1  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-342-Temporal-Emphasis.md
INV-335-S2  (3): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md,SPEC-HAL-342-Temporal-Emphasis.md
INV-336-1  (2): SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-339-Temporal-Containment-and-the-SpanTree-Projection.md
INV-336-R8  (2): SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-337-A1  (2): SPEC-HAL-259-HierarchicalTabularSubstrate-Architecture.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-337-M1  (2): SPEC-HAL-259-HierarchicalTabularSubstrate-Architecture.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-337-M2  (2): SPEC-HAL-259-HierarchicalTabularSubstrate-Architecture.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-337-O1  (3): SPEC-HAL-259-HierarchicalTabularSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-337-O2  (2): SPEC-HAL-259-HierarchicalTabularSubstrate-Architecture.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-337-R1  (2): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-337-S1  (2): SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-338-G1  (2): SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-338-P3  (2): SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-338-Connector-Route-Geometry.md
INV-340-C1  (3): SPEC-HAL-340-Temporal-Containment.md,SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md,SPEC-HAL-342-Temporal-Emphasis.md
INV-340-C2  (2): SPEC-HAL-340-Temporal-Containment.md,SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md
INV-340-C4  (2): SPEC-HAL-340-Temporal-Containment.md,SPEC-HAL-342-Temporal-Emphasis.md
INV-341-V2  (2): SPEC-HAL-340-Temporal-Containment.md,SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md
INV-341-V7  (2): SPEC-HAL-340-Temporal-Containment.md,SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md
INV-4  (4): SPEC-HAL-021-Animations.md,SPEC-HAL-021A-Pressed-Visual-Phase.md,SPEC-HAL-078-Layout-Transitions-v1.md,SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md
INV-5  (4): SPEC-HAL-021-Animations.md,SPEC-HAL-021A-Pressed-Visual-Phase.md,SPEC-HAL-078-Layout-Transitions-v1.md,SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md
INV-6  (3): SPEC-HAL-021-Animations.md,SPEC-HAL-078-Layout-Transitions-v1.md,SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md
INV-7  (3): SPEC-HAL-021-Animations.md,SPEC-HAL-078-Layout-Transitions-v1.md,SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md
INV-8  (2): SPEC-HAL-021-Animations.md,SPEC-HAL-078-Layout-Transitions-v1.md
INV-9  (2): SPEC-HAL-021-Animations.md,SPEC-HAL-078-Layout-Transitions-v1.md
INV-A1  (28): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-202-ComboBox-Composition-Audit.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-A11Y-1  (2): SPEC-HAL-125-Accessibility-State-Projection-Layer.md,SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md
INV-A11Y-2  (2): SPEC-HAL-125-Accessibility-State-Projection-Layer.md,SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md
INV-A11Y-3  (2): SPEC-HAL-125-Accessibility-State-Projection-Layer.md,SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md
INV-A2  (24): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-A3  (12): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-A4  (3): SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-ACT-ID-1  (3): SPEC-HAL-020-Action-System.md,SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md,SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md
INV-ACT-ID-2  (2): SPEC-HAL-020-Action-System.md,SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md
INV-ACT-ID-3  (2): SPEC-HAL-020-Action-System.md,SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md
INV-ACT-PERF-1  (2): SPEC-HAL-020-Action-System.md,SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md
INV-ACT-PERF-2  (2): SPEC-HAL-020-Action-System.md,SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md
INV-B1  (20): SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-B2  (19): SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-B3  (13): SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-B4  (4): SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-BG-FILL  (2): SPEC-HAL-238-Date-and-Time-Picker-Primitive-Invariants.md,SPEC-HAL-269-Toast-Notification-System.md
INV-C1  (24): SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-C2  (21): SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-C3  (19): SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-C4  (2): SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-CAPTURE-DOMAINED  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-CAPTURE-EXCLUSIVE  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-CAPTURE-EXPLICIT-ONLY  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-CB-FOCUS-1  (2): SPEC-HAL-199-Popup-ComboBox-and-Anchored-Selection-Controls.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-COL-ALIGN-1  (2): SPEC-HAL-118G-ListView-Column-Reflow-Rules.md,SPEC-HAL-118I-ListView-Column-Alignment-Contract.md
INV-COL-ORDER-1  (4): SPEC-HAL-118C-ListView-Column-Presentation.md,SPEC-HAL-118G-ListView-Column-Reflow-Rules.md,SPEC-HAL-180-Column-System.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-ORDER-2  (2): SPEC-HAL-180-Column-System.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-PIN-1  (2): SPEC-HAL-118K-ListView-Column-Pinning-Preparation.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-PIN-2  (2): SPEC-HAL-118K-ListView-Column-Pinning-Preparation.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-PIN-3  (2): SPEC-HAL-118K-ListView-Column-Pinning-Preparation.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-RESIZE-1  (2): SPEC-HAL-118F-ListView-Column-Resize-Contract.md,SPEC-HAL-180-Column-System.md
INV-COL-RESIZE-2  (2): SPEC-HAL-118F-ListView-Column-Resize-Contract.md,SPEC-HAL-180-Column-System.md
INV-COL-SEP-1  (2): SPEC-HAL-118C-ListView-Column-Presentation.md,SPEC-HAL-118J-ListView-Column-Separator-Model.md
INV-COL-VIS-1  (2): SPEC-HAL-118O-ListView-Column-Visibility-Contract.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-VIS-2  (2): SPEC-HAL-118O-ListView-Column-Visibility-Contract.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-WIDTH-1  (4): SPEC-HAL-118C-ListView-Column-Presentation.md,SPEC-HAL-118F-ListView-Column-Resize-Contract.md,SPEC-HAL-180-Column-System.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COL-WIDTH-2  (2): SPEC-HAL-180-Column-System.md,SPEC-HAL-195-Foundational-Column-Mechanics.md
INV-COMP-N01  (2): SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md,SPEC-HAL-081B-Multi-Surface-Compositor.md
INV-COMP-N05  (2): SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md,SPEC-HAL-081B-Multi-Surface-Compositor.md
INV-COMP-N11  (2): SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md,SPEC-HAL-081B-Multi-Surface-Compositor.md
INV-COMP-NO-LIES  (2): SPEC-HAL-084-RenderGraph-v2.md,SPEC-HAL-150-Compositor-Authority-and-Limits.md
INV-COMP-P01  (2): SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md,SPEC-HAL-081B-Multi-Surface-Compositor.md
INV-COMP-P03  (3): SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md,SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-COMP-P04  (2): SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md,SPEC-HAL-081B-Multi-Surface-Compositor.md
INV-CONTENT-HEIGHT-EXACT  (2): SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
INV-D1  (29): SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-113-Toggle-and-Switch-Behavior.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-D2  (21): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-D3  (13): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-D4  (4): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-DIRTY-1  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-DIRTY-2  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-DIRTY-3  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-DIRTY-4  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-DIRTY-5  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-E1  (29): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md,SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md,SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-E2  (24): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
INV-E3  (10): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-213-Divider-Primitive-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-E4  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-130-Radio-Group-State-Model.md
INV-ESCAPE-RELEASES-CAPTURE  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-EXTENT-1  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
INV-F0  (3): SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-F1  (26): SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md,SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-F10  (2): SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-F12  (2): SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-F2  (24): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md,SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-F3  (12): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-214-SectionHeader-Primitive-Invariants.md,SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md,SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-F4  (2): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md
INV-F5  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-F6  (2): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md
INV-F7  (2): SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-F8  (4): SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-260A-PropertyEditor.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-F9  (3): SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md,SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-FOCUS-ENTRY-SCROLL-NEUTRALITY  (2): SPEC-HAL-038-Focus-Model-Input-Routing.md,SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md
INV-FOCUS-EXIT-1  (2): SPEC-HAL-184-ListView-Focus-Entry-and-Exit-Rules.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-FOCUS-LV-1  (2): SPEC-HAL-184-ListView-Focus-Entry-and-Exit-Rules.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-FOCUS-NO-AUTHORITY  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-FOCUS-STABILITY  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-FOCUS-VISIBILITY-ONLY  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-G1  (19): SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-271-MenuSurfaceOverlay-Hover-Animation.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-G2  (18): SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract.md,SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md,SPEC-HAL-271-MenuSurfaceOverlay-Hover-Animation.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-G3  (9): SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-209-Switch-Toggle-Control-Invariants.md,SPEC-HAL-218-DropdownMenu-Control-Invariants.md,SPEC-HAL-219-TabBar-Control-Invariants.md,SPEC-HAL-222-MenuItem-Primitive-Invariants.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-G4  (2): SPEC-HAL-130-Radio-Group-State-Model.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-GEOM-CTRL-TEXT-1  (2): SPEC-HAL-094-Component-Geometry-and-Layout-Rules.md,SPEC-HAL-104-Pixel-Stable-Text-Metrics-and-Glyph-Quad-Normalization.md
INV-GEOM-PARITY  (2): SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-PM-009-Dual-Source-Geometry-Drift.md
INV-H1  (17): SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md
INV-H2  (16): SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md
INV-H3  (12): SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-206-ComboBox-Binding-Invariants.md,SPEC-HAL-208A-Configurable-Label-Side.md,SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md,SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md,SPEC-HAL-212-SpinBox-Control-Invariants.md,SPEC-HAL-216-PopupMenu-Control-Invariants.md,SPEC-HAL-217-ContextMenu-Control-Invariants.md,SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md,SPEC-HAL-223-MenuSurface-Contract-Invariants.md
INV-H4  (4): SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-208A-Configurable-Label-Side.md
INV-H5  (2): SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-208A-Configurable-Label-Side.md
INV-HOVER-NO-AUTHORITY  (2): SPEC-HAL-142-Visual-vs-Interaction-State-Separation.md,SPEC-HAL-142A-Visual-vs-Interaction-State-Enforcement.md
INV-HX-CLIP-1  (2): SPEC-HAL-118D-ListView-Horizontal-Extent-Model.md,SPEC-HAL-118E-ListView-Horizontal-Scroll-Integration.md
INV-IMG-002  (2): SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md,SPEC-HAL-265-Iconography-System-and-Vector-Symbol-Architecture.md
INV-IMG-007  (2): SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md,SPEC-HAL-265-Iconography-System-and-Vector-Symbol-Architecture.md
INV-INPUT-PROJ-1  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-INPUT-PROJ-2  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-INPUT-PROJ-3  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-INPUT-PROJ-4  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-INPUT-PROJ-5  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-K1  (7): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md
INV-K2  (8): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-113-Toggle-and-Switch-Behavior.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md
INV-K3  (6): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md
INV-K4  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md
INV-K5  (2): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md
INV-KBD-MODE-1  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-10  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-2  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-3  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-4  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-5  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-6  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-7  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-8  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KBD-MODE-9  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-KEYBOARD-NO-AUTO-CAPTURE  (2): SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-L1  (2): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md
INV-LAYOUT-AUTHORITY-1  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-PM-005-ScrollArea-Flex-Constraint-Feedback-Oscillation.md
INV-LIFE  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-LIFE-07  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-LIFECYCLE-1  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md
INV-LIFECYCLE-2  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md
INV-LIFECYCLE-3  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md
INV-OVERLAY  (2): SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md,SPEC-HAL-081B-Multi-Surface-Compositor.md
INV-OVL-FOCUS-RESTORE-1  (2): SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract.md,SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement.md
INV-OVL-FOCUS-RESTORE-2  (2): SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract.md,SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement.md
INV-P1  (5): SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-P2  (6): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-P3  (4): SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md
INV-P4  (2): SPEC-HAL-108-Text-Editing-Policy.md,SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md
INV-PAINT-REQUIRES-LAYOUT-EPOCH  (2): SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-PE-INTENT-FUNNEL  (2): SPEC-HAL-260A-PropertyEditor.md,SPEC-HAL-337-Shared-Topology-Substrate.md
INV-PHASE-1  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-PHASE-2  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-PHASE-3  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-PHASE-4  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-PIPELINE-ORDER  (2): SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md,SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md
INV-PIPELINE-POST-SYNC  (2): SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md,SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md
INV-PIPELINE-PRE-SYNC  (2): SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md,SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md
INV-PREFETCH-1  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-PREFETCH-2  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-PREFETCH-3  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-PREFETCH-4  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-PREFETCH-5  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-PROG1  (6): SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md,SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-PROG2  (2): SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md
INV-PROJECTION-SNAPSHOT-1  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-131C-Input-Projection-Contract.md
INV-PROV  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-R1  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-R2  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-R3  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-RANGE-FINALIZE-1  (3): SPEC-HAL-135-List-Selection-Range-and-Drag-Semantics.md,SPEC-HAL-135B-List-Keyboard-Selection-Semantics.md,SPEC-HAL-136-Transactional-Selection-and-Commit.md
INV-RENDER-SHARED-ATTACHMENT  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-R-020-GPU-Scissoring-Layered-Rect-Clips-and-Stencilless-Clip-Regions.md
INV-RG-001  (2): SPEC-HAL-084-RenderGraph-v2.md,SPEC-HAL-295-Custom-Render-Pass.md
INV-RG-002  (3): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-084-RenderGraph-v2.md,SPEC-HAL-295-Custom-Render-Pass.md
INV-RG-015  (2): SPEC-HAL-084-RenderGraph-v2.md,SPEC-HAL-295-Custom-Render-Pass.md
INV-ROUTE  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-ROW-BASE-REPLACE  (3): SPEC-HAL-187-Pre-ListView-Lock-In-Laws.md,SPEC-HAL-188-Data-Source-and-Mutation-Contracts.md,SPEC-HAL-202-ComboBox-Composition-Audit.md
INV-ROW-INDEX-EPHEMERAL  (3): SPEC-HAL-187-Pre-ListView-Lock-In-Laws.md,SPEC-HAL-202-ComboBox-Composition-Audit.md,SPEC-HAL-335-TemporalSubstrate-Architecture.md
INV-S1  (7): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-S2  (6): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-S3  (6): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
INV-S4  (2): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md
INV-SA-GEOM-1  (2): SPEC-HAL-024-Coordinate-Model.md,SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md
INV-SCISSOR-001  (2): SPEC-HAL-266-Device-Pixel-Ratio-Scene-Propagation.md,SPEC-R-020-GPU-Scissoring-Layered-Rect-Clips-and-Stencilless-Clip-Regions.md
INV-SCROLL-SYNC-SCOPE-1  (3): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-131C-Input-Projection-Contract.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SEL-1  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-178-TabularSubstrate-Selection-Semantics.md
INV-SEL-4  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-178-TabularSubstrate-Selection-Semantics.md
INV-SEL-EXTERN-1  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SEL-EXTERN-2  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SEL-EXTERN-3  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SEL1  (2): SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-SEL2  (2): SPEC-HAL-114-List-and-ListItem-Selection-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md
INV-SHADER-ALPHA-1  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-BIND-0  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-BIND-1  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-COORD-2  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-ENTRY-1  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-ENTRY-2  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-UBO-1  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-VERT-1  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SHADER-VERT-2  (2): SPEC-HAL-085-Audit-2026-01.md,SPEC-HAL-085-Halcyon-Shader-Suite-v1.md
INV-SLOT-1  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SLOT-2  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SLOT-3  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SLOT-4  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SLOT-5  (2): SPEC-HAL-131B-Realization-and-Virtualization.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SORT-1  (2): SPEC-HAL-118H-ListView-Sort-Affordance-Contract.md,SPEC-HAL-131B-Realization-and-Virtualization.md
INV-SORT-2  (2): SPEC-HAL-118H-ListView-Sort-Affordance-Contract.md,SPEC-HAL-131B-Realization-and-Virtualization.md
INV-SPATIAL-2  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-SPATIAL-3  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
INV-STATE-IDENTITY-1  (2): SPEC-HAL-131D-Selection-Focus-Projection.md,SPEC-HAL-134-Variable-Item-Height-Virtualization.md
INV-SURF-ROLE  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-T1  (5): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md,SPEC-HAL-130-Radio-Group-State-Model.md
INV-T2  (4): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-130-Radio-Group-State-Model.md
INV-T3  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-130-Radio-Group-State-Model.md
INV-T4  (3): SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md,SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-130-Radio-Group-State-Model.md
INV-T5  (2): SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-130-Radio-Group-State-Model.md
INV-TEXT-1  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-TEXT-2  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-TEXT-3  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-TEXT-4  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-TREE-1  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-TREE-2  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-TREE-3  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-TREE-4  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-V1  (2): SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md,SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md
INV-VIS1  (2): SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md
INV-VIS2  (2): SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md
INV-VIS3  (2): SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md,SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md
INV-VMP-003  (2): SPEC-HAL-264-Vector-Mesh-Pipeline-and-Cache-Architecture.md,SPEC-HAL-265-Iconography-System-and-Vector-Symbol-Architecture.md
INV-VMP-004  (2): SPEC-HAL-264-Vector-Mesh-Pipeline-and-Cache-Architecture.md,SPEC-HAL-265-Iconography-System-and-Vector-Symbol-Architecture.md
INV-WIDGET  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-ZERO-1  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-ZERO-2  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-ZERO-3  (2): SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md,SPEC-HAL-158A-Layout-Law-Violation-Matrix.md
INV-ZORD  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-ZORD-01  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
INV-ZORD-02  (2): SPEC-HAL-081B-Multi-Surface-Compositor.md,SPEC-HAL-081C-Overlay-Surface-Integration.md
FORBID-315-4  (2): SPEC-HAL-315-Read-Only-Text-Selection.md,SPEC-HAL-331-Cell-Interaction-Policy.md
FORBID-318-1  (2): SPEC-HAL-318-Tower.md,SPEC-HAL-319-Runtime-UI-Composition.md
FORBID-337-2  (4): SPEC-HAL-335-TemporalSubstrate-Architecture.md,SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-337-Shared-Topology-Substrate.md,SPEC-PM-017-Content-Space-F32-Mantissa-Exhaustion.md
FORBID-337-4  (2): SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md,SPEC-HAL-337-Shared-Topology-Substrate.md
FORBID-340-1  (2): SPEC-HAL-340-Temporal-Containment.md,SPEC-HAL-342-Temporal-Emphasis.md
FORBID-KBD-ESCAPE-SEMANTICS  (4): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-260A-PropertyEditor.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md,SPEC-HAL-328A-Category-K-Amendment.md
FORBID-KBD-HEURISTIC-ROUTING  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
FORBID-KBD-IMPLICIT-CAPTURE  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
FORBID-KBD-MODE-BYPASS  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
FORBID-KBD-NAV-MUTATION  (2): SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md,SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
FORBID-OVL-FOCUS-LEAK  (2): SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract.md,SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement.md
FORBID-SCROLL-1  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
FORBID-SCROLL-6  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
FORBID-SCROLL-LATE-RESOLVE  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
FORBID-SCROLL-QUERY  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
FORBID-SCROLL-REALIZATION  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
FORBID-TIMING-HACKS  (2): SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md,SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
```

## 3a. Malformed / Near-Miss Identifier Findings

Paths are relative to the Halcyon repository. Findings retain their original
generation revision; path normalization is not a new conformance run.

```text
docs/specs/SPEC-HAL-081B-Multi-Surface-Compositor.md:41:INV-RT-00x
docs/specs/SPEC-HAL-114-List-and-ListItem-Selection-Model.md:219:INV-K1a
docs/specs/SPEC-HAL-114-List-and-ListItem-Selection-Model.md:228:INV-K1b
docs/specs/SPEC-HAL-114-List-and-ListItem-Selection-Model.md:243:INV-K1c
docs/specs/SPEC-HAL-114-List-and-ListItem-Selection-Model.md:264:INV-K2a
docs/specs/SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md:278:INV-S3a
docs/specs/SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md:171:INV-H3a
```

## 3b. Files Missing a Status Line / Title

Missing status:
- SPEC-HAL-025-Multi-line-Text-Layout.md
- SPEC-HAL-083A-SceneCache-Dispatch-Mandatory-Wiring.md
- SPEC-HAL-085-Audit-2026-01.md
- SPEC-HAL-087-Widget-Identity-Model.md
- SPEC-HAL-193-ListView-Public-Extension-Point-Lock.md
- SPEC-HAL-194-ListView-Spatial-Delegation-Invariant.md
- SPEC-HAL-326-Tree-Structured-Focus-Navigation.md
- SPEC-HAL-327-Deferred-Popup-Paint.md
Missing title:
- SPEC-HAL-131-Virtualization-Projection-and-Scroll-Contract.md
- SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md
- SPEC-HAL-131B-Realization-and-Virtualization.md

## 3c. Phase-2 Mechanical Join Seed — identifiers mentioned in src/

Distinct INV tokens mentioned anywhere in `src/`: 908;
distinct FORBID tokens: 52. The conformance sections
classify these against the spec universe. Reproduce:
`grep -rEoh 'INV-[A-Z0-9]+(-[A-Z0-9]+)*' src | sort -u`.

## 4. Binding Set (Phase 2 — mechanical rule, no Draft upgrade)

Membership rule, applied to the verbatim status string: include iff
it contains any of `Binding|Adopted|Foundational|Final|Stable|
Implemented|Closed|Active|Approved|Complete|Satisfied` AND none of
`upon adoption|Draft|PROPOSED|Deprecated|Historical|Superseded|
Not Implemented|Not binding|unresolved`. Inclusion tokens match
case-sensitively; exclusion tokens match case-insensitively (so
all-caps IMPLEMENTED or lowercase adopted do not admit membership).
The rule is a set constructor, not a reinterpretation:
every status string remains verbatim in §2 and in each §6 block.

- Binding-set members: 196
- Outside the binding set (Draft/Proposed/Deprecated/…): 256
- Membership reproduce: apply the rule above to each §6 status line.

```text
binding: SPEC-HAL-001-Core-Architecture.md
binding: SPEC-HAL-002-Constitution-and-Architectural-Invariants.md
binding: SPEC-HAL-003-Project-Structure.md
binding: SPEC-HAL-011-Tier1-Widgets.md
binding: SPEC-HAL-020-Action-System.md
binding: SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md
binding: SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract.md
binding: SPEC-HAL-020C-Action-Binding-and-Input-Mapping.md
binding: SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md
binding: SPEC-HAL-024-Coordinate-Model.md
binding: SPEC-HAL-026-Dirty-Flag-Layout-Invalidation.md
binding: SPEC-HAL-027-SceneGraph-Batching.md
binding: SPEC-HAL-029-Glyph-Atlas-Cache.md
binding: SPEC-HAL-030-Presentation-Policy-and-Swapchain-Semantics.md
binding: SPEC-HAL-038-Focus-Model-Input-Routing.md
binding: SPEC-HAL-040-GPU-Resource-Lifetime-Management.md
binding: SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md
binding: SPEC-HAL-046-High-Frequency-Scheduler.md
binding: SPEC-HAL-048-Text-Layout-Engine.md
binding: SPEC-HAL-049-Font-Collections-and-Fallback.md
binding: SPEC-HAL-050-HarfBuzz-Shaping-Integration.md
binding: SPEC-HAL-051-Font-Loading-and-Asset-Management.md
binding: SPEC-HAL-052-Interactive-Text-Editing-Model.md
binding: SPEC-HAL-066-Unified-Glyph-Raster-Pipeline.md
binding: SPEC-HAL-078-Layout-Transitions-v1.md
binding: SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md
binding: SPEC-HAL-078B-Layout-Transition-Authorization-and-Conflict-Law.md
binding: SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md
binding: SPEC-HAL-081B-Multi-Surface-Compositor.md
binding: SPEC-HAL-081C-Overlay-Surface-Integration.md
binding: SPEC-HAL-082A-Multi-Window-Architecture-Amendment.md
binding: SPEC-HAL-083-Unified-SceneGraph-Diff-Engine-v2.md
binding: SPEC-HAL-084-RenderGraph-v2.md
binding: SPEC-HAL-085A-Shader-Suite-v2-Binding.md
binding: SPEC-HAL-086-Scroll-and-Viewport-System.md
binding: SPEC-HAL-088-Unified-Viewport-and-Overflow-Model.md
binding: SPEC-HAL-089-Focus-Memory-Policy.md
binding: SPEC-HAL-092A-Optical-Baseline-Adjustment-Contract.md
binding: SPEC-HAL-101-TextField-Widget.md
binding: SPEC-HAL-107-TextField-Editing-Substrate-Wiring-Invariants.md
binding: SPEC-HAL-108-Text-Editing-Policy.md
binding: SPEC-HAL-109-TextArea-Viewport-and-Editing-Wiring-Invariants.md
binding: SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md
binding: SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md
binding: SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md
binding: SPEC-HAL-113-Toggle-and-Switch-Behavior.md
binding: SPEC-HAL-114-List-and-ListItem-Selection-Model.md
binding: SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md
binding: SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md
binding: SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md
binding: SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md
binding: SPEC-HAL-121-Tree-Drag-and-Drop-Reordering-Contract.md
binding: SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md
binding: SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract.md
binding: SPEC-HAL-124-Keyboard-Type-Ahead-Search-Contract.md
binding: SPEC-HAL-125-Accessibility-State-Projection-Layer.md
binding: SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md
binding: SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract.md
binding: SPEC-HAL-128-Pointer-Capture-and-Gesture-Arbitration.md
binding: SPEC-HAL-129-No-Stub-Test-Policy-and-RFC-107V-Reconciliation-Gate.md
binding: SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md
binding: SPEC-HAL-131B-Realization-and-Virtualization.md
binding: SPEC-HAL-131C-Input-Projection-Contract.md
binding: SPEC-HAL-131D-Selection-Focus-Projection.md
binding: SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md
binding: SPEC-HAL-133-Linked-and-Synchronized-Scrolling.md
binding: SPEC-HAL-134-Variable-Item-Height-Virtualization.md
binding: SPEC-HAL-135-List-Selection-Range-and-Drag-Semantics.md
binding: SPEC-HAL-136-Transactional-Selection-and-Commit.md
binding: SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract.md
binding: SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement.md
binding: SPEC-HAL-138-Confirmation-and-Validation-Pipeline.md
binding: SPEC-HAL-139-Host-OS-Integration-Surface.md
binding: SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md
binding: SPEC-HAL-141-Rect-Mutation-Authority.md
binding: SPEC-HAL-142-Visual-vs-Interaction-State-Separation.md
binding: SPEC-HAL-142A-Visual-vs-Interaction-State-Enforcement.md
binding: SPEC-HAL-143-Navigation-Cursor-Semantics.md
binding: SPEC-HAL-144-Intent-Routing-and-Provenance.md
binding: SPEC-HAL-145-Layout-Transitions-and-Reflow-Authority.md
binding: SPEC-HAL-146-Temporal-Ownership-of-Geometry.md
binding: SPEC-HAL-147-Animation-as-Authorized-State-Interpolation.md
binding: SPEC-HAL-148-Stable-Widget-Identity.md
binding: SPEC-HAL-149-Virtualized-Structures-with-Persistent-State.md
binding: SPEC-HAL-150-Compositor-Authority-and-Limits.md
binding: SPEC-HAL-152-OS-Event-Ingress-and-Sanitization.md
binding: SPEC-HAL-154-Sealed-After-Layout-Deferred-Wiring-Contract.md
binding: SPEC-HAL-157-PointerDown-Capture-First-Routing-Authority-Contract.md
binding: SPEC-HAL-158B-Dirty-Authority-Contract.md
binding: SPEC-HAL-161-Cross-Window-Communication-and-Signals.md
binding: SPEC-HAL-162-Window-and-Domain-Lifecycle-and-Signal-Teardown.md
binding: SPEC-HAL-163-Surface-Scoped-Scene-Partitioning.md
binding: SPEC-HAL-164-TabularSubstrate-Root-Abstraction-and-Invariants.md
binding: SPEC-HAL-165-TabularSubstrate-Column-Model.md
binding: SPEC-HAL-166-TabularSubstrate-Header-Domain.md
binding: SPEC-HAL-167-TabularSubstrate-Body-and-Row-Projection.md
binding: SPEC-HAL-168-TabularSubstrate-Horizontal-Geometry-Resolution.md
binding: SPEC-HAL-169-TabularSubstrate-Column-Resize-Interaction-Contract.md
binding: SPEC-HAL-170-TabularSubstrate-Column-Separators-and-Visual-Guides.md
binding: SPEC-HAL-171-TabularSubstrate-Sort-and-Header-Affordances.md
binding: SPEC-HAL-172-Tree-Projection-over-TabularSubstrate.md
binding: SPEC-HAL-173-TabularSubstrate-Cell-Content-Projection-Contract.md
binding: SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md
binding: SPEC-HAL-174A-Deferred-Comparator-Application-During-Edit.md
binding: SPEC-HAL-175-TabularSubstrate-Cell-Focus-and-Navigation-Semantics.md
binding: SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md
binding: SPEC-HAL-177-Deferred-Intent-Queue-Semantics.md
binding: SPEC-HAL-178-TabularSubstrate-Selection-Semantics.md
binding: SPEC-HAL-187-Pre-ListView-Lock-In-Laws.md
binding: SPEC-HAL-189-Row-and-Cell-Reuse-and-Dirty-Flag-Law.md
binding: SPEC-HAL-192-ListView-Closed-Composite-Lock.md
binding: SPEC-HAL-201-ComboBox-Widget-Resolver-Driven.md
binding: SPEC-HAL-202-ComboBox-Composition-Audit.md
binding: SPEC-HAL-206-ComboBox-Binding-Invariants.md
binding: SPEC-HAL-207-Application-Layer-Value-Binding-and-UI-Boundary-Law.md
binding: SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md
binding: SPEC-HAL-208A-Configurable-Label-Side.md
binding: SPEC-HAL-209-Switch-Toggle-Control-Invariants.md
binding: SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md
binding: SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md
binding: SPEC-HAL-212-SpinBox-Control-Invariants.md
binding: SPEC-HAL-213-Divider-Primitive-Invariants.md
binding: SPEC-HAL-214-SectionHeader-Primitive-Invariants.md
binding: SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md
binding: SPEC-HAL-216-PopupMenu-Control-Invariants.md
binding: SPEC-HAL-217-ContextMenu-Control-Invariants.md
binding: SPEC-HAL-218-DropdownMenu-Control-Invariants.md
binding: SPEC-HAL-219-TabBar-Control-Invariants.md
binding: SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md
binding: SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md
binding: SPEC-HAL-222-MenuItem-Primitive-Invariants.md
binding: SPEC-HAL-223-MenuSurface-Contract-Invariants.md
binding: SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md
binding: SPEC-HAL-232-Navigation-and-UI-Governance-Constitution.md
binding: SPEC-HAL-238-Date-and-Time-Picker-Primitive-Invariants.md
binding: SPEC-HAL-246-SurfaceStack-Navigation-Projection-Contract.md
binding: SPEC-HAL-247-Runtime-Authority-Map-Post-Navigation.md
binding: SPEC-HAL-248-Runtime-Navigation-Projection-Pull.md
binding: SPEC-HAL-260A-PropertyEditor.md
binding: SPEC-HAL-261-A1-Topology-Orchestration-Boundary-Freeze.md
binding: SPEC-HAL-261-Engine-Boundary-and-Ownership-Law.md
binding: SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md
binding: SPEC-HAL-266-Device-Pixel-Ratio-Scene-Propagation.md
binding: SPEC-HAL-268-Proximity-Scroll-Edge-Driven-Cursor-Scrolling.md
binding: SPEC-HAL-270-Notification-Log-System.md
binding: SPEC-HAL-271-MenuSurfaceOverlay-Hover-Animation.md
binding: SPEC-HAL-272-ColorPicker-Structural-Contract-and-Invariants.md
binding: SPEC-HAL-273-TimePicker-Structural-Contract-and-Invariants.md
binding: SPEC-HAL-276-MultiSelect-Structural-Contract-and-Invariants.md
binding: SPEC-HAL-278-Track-Widget-Display-Styles.md
binding: SPEC-HAL-284-Infinite-Canvas.md
binding: SPEC-HAL-285-Canvas-Item-Protocol.md
binding: SPEC-HAL-286-Node-Widget.md
binding: SPEC-HAL-287-Port-Model.md
binding: SPEC-HAL-288-Wire-Rendering.md
binding: SPEC-HAL-289-Connection-Interaction.md
binding: SPEC-HAL-290-Node-Selection-and-Multi-Select.md
binding: SPEC-HAL-291-Node-Search-Quick-Add.md
binding: SPEC-HAL-292-Frame-and-Comment-Group.md
binding: SPEC-HAL-293-Node-Graph-Model.md
binding: SPEC-HAL-294-Node-Flow-Editor.md
binding: SPEC-HAL-295-Custom-Render-Pass.md
binding: SPEC-HAL-299-Plot-Price-Levels.md
binding: SPEC-HAL-309-Documentation-System.md
binding: SPEC-HAL-313-Tabular-Row-Expansion.md
binding: SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md
binding: SPEC-HAL-328A-Category-K-Amendment.md
binding: SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md
binding: SPEC-HAL-345-ListView-TreeView-Performance-Diagnostic-and-Remediation.md
binding: SPEC-HAL-347-ListView-Focused-Row-Observation.md
binding: SPEC-HAL-348-Optional-Tabular-Header-Band.md
binding: SPEC-HAL-349-SectionHeader-Emphasis.md
binding: SPEC-HAL-350-Readout-Typography.md
binding: SPEC-HAL-351-Section-Surface-Family.md
binding: SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md
binding: SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md
binding: SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md
binding: SPEC-PM-000-Pathology-and-Mistake-Prevention-Series.md
binding: SPEC-PM-001-Virtualization-Identity-and-Invisible-Selection-Failure.md
binding: SPEC-PM-002-Coordinate-Space-Confusion-in-Scroll-Containers.md
binding: SPEC-PM-003-Post-Reconciliation-Behavioral-Test-Debt.md
binding: SPEC-PM-004-Geometry-Authoring-Space-Contract-Drift.md
binding: SPEC-PM-005-ScrollArea-Flex-Constraint-Feedback-Oscillation.md
binding: SPEC-PM-006-Rendering-Pre-Flight-Checklist.md
binding: SPEC-PM-009-Dual-Source-Geometry-Drift.md
binding: SPEC-PM-010-Incremental-Cache-Fragility.md
binding: SPEC-PM-011-Overlay-Text-Rendering-Pipeline-Mismatch.md
binding: SPEC-PM-013-TextLayoutCache-Default-Font-Size-Mismatch.md
binding: SPEC-PM-014-Composite-Widget-Embedded-Field-Management.md
binding: SPEC-PM-015-Hit-Area-Inflation-in-Stretched-Containers.md
binding: SPEC-PM-016-Paint-Phase-Cell-Content-Resolution.md
binding: SPEC-R-001-Clip-Stack-Rework.md
binding: SPEC-R-003-GPU-Path-Rendering-Primer.md
binding: SPEC-R-004-GPU-Path-Renderer.md
binding: SPEC-R-020-GPU-Scissoring-Layered-Rect-Clips-and-Stencilless-Clip-Regions.md
binding: SPEC-R-021-RoundedRect-Pipeline-Contract.md
```

## 5. Binding-SPEC × src Identifier Anchor Join (Phase 2 seed)

For every binding-set SPEC: its named identifiers joined against
identifier mentions in `src/`. The displayed anchor is the
lexicographically-first `path:line` under `LC_ALL=C` (NOT the
lowest line number, and possibly a `src/tests/` path);
prod/test-only classification is by EXISTENCE of any occurrence
outside `src/tests/`, independent of the displayed anchor. An
anchor locates an
enforcement/citation site; it is NOT an implementation claim —
implementation classification lives in
`audits/conformance-census.md` and only cites semantic or executed
evidence. Identifiers with no anchor remain `unknown` there.

| Totals | Value |
|---|---|
| Identifier instances across binding SPECs | 2698 |
| With a production anchor in src/ | 780 |
| With test-only anchors (src/tests/) | 10 |
| With no src anchor | 1908 |

Per-SPEC rows (spec · identifiers · prod-anchored · test-only · unanchored · anchors):

```text
SPEC-HAL-001-Core-Architecture.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-002-Constitution-and-Architectural-Invariants.md | 6 | 0 | 0 | 6 | -
SPEC-HAL-003-Project-Structure.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-011-Tier1-Widgets.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-020-Action-System.md | 22 | 0 | 0 | 22 | -
SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md | 27 | 0 | 0 | 27 | -
SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract.md | 27 | 0 | 0 | 27 | -
SPEC-HAL-020C-Action-Binding-and-Input-Mapping.md | 25 | 7 | 0 | 18 | FORBID-ACT-BIND-MULTI@src/runtime/binding_registry.rs:172 INV-ACT-BIND-CONF-1@src/runtime/binding_registry.rs:172 INV-ACT-BIND-PERF-1@src/runtime/binding_registry.rs:128 INV-ACT-BIND-PERF-2@src/runtime/binding_registry.rs:129 INV-ACT-BIND-PRI-1@src/runtime/binding_registry.rs:82 INV-ACT-BIND-PRI-2@src/runtime/binding_registry.rs:83 INV-ACT-BIND-TBL-1@src/runtime/binding_registry.rs:64
SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md | 31 | 0 | 0 | 31 | -
SPEC-HAL-024-Coordinate-Model.md | 4 | 1 | 0 | 3 | INV-SA-GEOM-1@src/widgets/scroll_area.rs:1730
SPEC-HAL-026-Dirty-Flag-Layout-Invalidation.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-027-SceneGraph-Batching.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-029-Glyph-Atlas-Cache.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-030-Presentation-Policy-and-Swapchain-Semantics.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-038-Focus-Model-Input-Routing.md | 16 | 4 | 0 | 12 | INV-FOCUS-COORDSPACE@src/core/event/mod.rs:810 INV-FOCUS-ENTRY-SCROLL-NEUTRALITY@src/core/event_router.rs:2124 INV-FOCUS-VIEWPORT-ENTRY@src/core/event/mod.rs:803 INV-INTERACTION-STATE-5@src/core/event_router.rs:1109
SPEC-HAL-040-GPU-Resource-Lifetime-Management.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md | 8 | 1 | 0 | 7 | INV-PAINT-REQUIRES-LAYOUT-EPOCH@src/core/app.rs:126
SPEC-HAL-046-High-Frequency-Scheduler.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-048-Text-Layout-Engine.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-049-Font-Collections-and-Fallback.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-050-HarfBuzz-Shaping-Integration.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-051-Font-Loading-and-Asset-Management.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-052-Interactive-Text-Editing-Model.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-066-Unified-Glyph-Raster-Pipeline.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-078-Layout-Transitions-v1.md | 13 | 11 | 0 | 2 | INV-1@src/core/animation.rs:9 INV-10@src/widgets/button.rs:758 INV-12@src/core/layout_transition.rs:20 INV-2@src/core/animation.rs:12 INV-3@src/core/animation.rs:15 INV-4@src/core/animation.rs:18 INV-5@src/core/animation.rs:21 INV-6@src/core/animation.rs:24 INV-7@src/core/animation.rs:27 INV-8@src/core/animation.rs:30 INV-9@src/core/animation.rs:319
SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md | 7 | 7 | 0 | 0 | INV-1@src/core/animation.rs:9 INV-2@src/core/animation.rs:12 INV-3@src/core/animation.rs:15 INV-4@src/core/animation.rs:18 INV-5@src/core/animation.rs:21 INV-6@src/core/animation.rs:24 INV-7@src/core/animation.rs:27
SPEC-HAL-078B-Layout-Transition-Authorization-and-Conflict-Law.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md | 36 | 15 | 0 | 21 | INV-COMP-N01@src/compositor/mod.rs:27 INV-COMP-N02@src/compositor/authority_firewall_guard.rs:20 INV-COMP-N03@src/compositor/authority_firewall_guard.rs:22 INV-COMP-N04@src/compositor/authority_firewall_guard.rs:18 INV-COMP-N05@src/compositor/mod.rs:170 INV-COMP-N06@src/compositor/mod.rs:32 INV-COMP-N11@src/compositor/authority_firewall_guard.rs:21 INV-COMP-N12@src/compositor/authority_firewall_guard.rs:19 INV-COMP-P01@src/compositor/mod.rs:35 INV-COMP-P02@src/compositor/mod.rs:36 INV-COMP-P03@src/compositor/mod.rs:375 INV-COMP-P04@src/compositor/mod.rs:38 INV-COMP-P05@src/compositor/mod.rs:39 INV-COMP-P06@src/compositor/mod.rs:40 INV-COMP-P07@src/compositor/mod.rs:41
SPEC-HAL-081B-Multi-Surface-Compositor.md | 32 | 14 | 0 | 18 | INV-COMP-N@src/compositor/contract.rs:166 INV-COMP-N01@src/compositor/mod.rs:27 INV-COMP-N05@src/compositor/mod.rs:170 INV-COMP-N11@src/compositor/authority_firewall_guard.rs:21 INV-COMP-P01@src/compositor/mod.rs:35 INV-COMP-P03@src/compositor/mod.rs:375 INV-COMP-P04@src/compositor/mod.rs:38 INV-PROV@src/compositor/surface_role.rs:106 INV-RG-002@src/renderer/draw_plan.rs:25 INV-RT-004@src/renderer/render_target.rs:11 INV-RT-005@src/renderer/render_target.rs:12 INV-SURF-ROLE@src/compositor/surface_role.rs:75 INV-ZORD@src/compositor/stack.rs:304 INV-ZORD-02@src/compositor/stack.rs:103
SPEC-HAL-081C-Overlay-Surface-Integration.md | 41 | 15 | 0 | 26 | INV-COMP-P03@src/compositor/mod.rs:375 INV-LIFE-04@src/compositor/stack.rs:120 INV-LIFE-05@src/compositor/stack.rs:120 INV-PROV@src/compositor/surface_role.rs:106 INV-PROV-01@src/compositor/stack.rs:785 INV-PROV-02@src/compositor/stack.rs:748 INV-PROV-03@src/compositor/surface_role.rs:110 INV-PROV-07@src/compositor/surface_role.rs:111 INV-SURF-ROLE@src/compositor/surface_role.rs:75 INV-SURF-ROLE-01@src/compositor/surface_role.rs:77 INV-SURF-ROLE-02@src/compositor/surface_role.rs:78 INV-SURF-ROLE-03@src/compositor/stack.rs:83 INV-SURF-ROLE-04@src/compositor/surface_role.rs:80 INV-ZORD@src/compositor/stack.rs:304 INV-ZORD-02@src/compositor/stack.rs:103
SPEC-HAL-082A-Multi-Window-Architecture-Amendment.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-083-Unified-SceneGraph-Diff-Engine-v2.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-084-RenderGraph-v2.md | 19 | 9 | 0 | 10 | INV-COMPILE-003@src/renderer/compiled_draw_plan.rs:22 INV-RG-001@src/renderer/draw_plan.rs:24 INV-RG-002@src/renderer/draw_plan.rs:25 INV-RG-003@src/renderer/render_graph/graph.rs:17 INV-RG-005@src/renderer/render_graph/mod.rs:29 INV-RG-007@src/renderer/draw_plan.rs:26 INV-RG-011@src/renderer/render_graph/mod.rs:31 INV-RG-013@src/core/app.rs:11377 INV-RG-015@src/renderer/render_graph/executor.rs:233
SPEC-HAL-085A-Shader-Suite-v2-Binding.md | 1 | 0 | 0 | 1 | -
SPEC-HAL-086-Scroll-and-Viewport-System.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-088-Unified-Viewport-and-Overflow-Model.md | 2 | 2 | 0 | 0 | INV-SCROLL-FINITE-MEASURE@src/widgets/scroll_area.rs:1578 INV-SCROLL-TIGHT-CONSTRAINTS@src/widgets/scroll_area.rs:1945
SPEC-HAL-089-Focus-Memory-Policy.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-092A-Optical-Baseline-Adjustment-Contract.md | 5 | 0 | 0 | 5 | -
SPEC-HAL-101-TextField-Widget.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-107-TextField-Editing-Substrate-Wiring-Invariants.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-108-Text-Editing-Policy.md | 9 | 3 | 0 | 6 | INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-109-TextArea-Viewport-and-Editing-Wiring-Invariants.md | 8 | 1 | 2 | 5 | INV-C@src/tests/tabular_substrate.rs:129(test-only) INV-D@src/tests/tabular_substrate.rs:281 INV-E@src/tests/tabular_substrate.rs:411(test-only)
SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md | 17 | 10 | 0 | 7 | INV-C1@src/model/menu_surface.rs:8 INV-D1@src/widgets/breadcrumbs.rs:13 INV-F1@src/model/menu_surface.rs:7 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-SCROLLBAR-CONTAINER-SPACE@src/widgets/scroll_area.rs:184 INV-SCROLLBAR-GUTTER@src/widgets/scroll_area.rs:2450 INV-VIEWPORT-CONTENT-ONLY@src/widgets/scroll_area.rs:2464
SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md | 39 | 15 | 0 | 24 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-D4@src/widgets/menu_bar.rs:10 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-L1@src/widgets/scrollbar.rs:19 INV-T2@src/widgets/radio_group.rs:77 INV-T4@src/widgets/radio_group.rs:77
SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md | 14 | 7 | 0 | 7 | INV-A1@src/model/menu_model.rs:2 INV-D1@src/widgets/breadcrumbs.rs:13 INV-E1@src/core/app.rs:5825 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24
SPEC-HAL-113-Toggle-and-Switch-Behavior.md | 12 | 1 | 0 | 11 | INV-D1@src/widgets/breadcrumbs.rs:13
SPEC-HAL-114-List-and-ListItem-Selection-Model.md | 24 | 8 | 0 | 16 | INV-A1@src/model/menu_model.rs:2 INV-D1@src/widgets/breadcrumbs.rs:13 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-L1@src/widgets/scrollbar.rs:19
SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md | 24 | 12 | 0 | 12 | INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-D4@src/widgets/menu_bar.rs:10 INV-E1@src/core/app.rs:5825 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24
SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md | 30 | 10 | 0 | 20 | INV-D1@src/widgets/breadcrumbs.rs:13 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25 INV-T2@src/widgets/radio_group.rs:77 INV-T4@src/widgets/radio_group.rs:77
SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md | 7 | 1 | 0 | 6 | INV-E1@src/core/app.rs:5825
SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md | 9 | 6 | 0 | 3 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-A4@src/model/menu_model.rs:37 INV-C1@src/model/menu_surface.rs:8 INV-E1@src/core/app.rs:5825
SPEC-HAL-121-Tree-Drag-and-Drop-Reordering-Contract.md | 12 | 0 | 0 | 12 | -
SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md | 12 | 7 | 0 | 5 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-D1@src/widgets/breadcrumbs.rs:13 INV-E1@src/core/app.rs:5825 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-H1@src/model/menu_surface.rs:11
SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract.md | 9 | 3 | 0 | 6 | INV-E1@src/core/app.rs:5825 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268
SPEC-HAL-124-Keyboard-Type-Ahead-Search-Contract.md | 14 | 0 | 0 | 14 | -
SPEC-HAL-125-Accessibility-State-Projection-Layer.md | 10 | 0 | 0 | 10 | -
SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md | 14 | 4 | 0 | 10 | INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-F8@src/widgets/property_editor/property_editor.rs:1285 INV-F9@src/core/event/mod.rs:11
SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract.md | 14 | 0 | 0 | 14 | -
SPEC-HAL-128-Pointer-Capture-and-Gesture-Arbitration.md | 29 | 24 | 0 | 5 | INV-GA1@src/core/event/mod.rs:1299 INV-GA2@src/core/event/mod.rs:1335 INV-GA3@src/core/event/mod.rs:1393 INV-GA4@src/core/event/mod.rs:1665 INV-GA5@src/core/event/mod.rs:1673 INV-GA6@src/core/event/mod.rs:1677 INV-GS1@src/core/event_router.rs:1568 INV-GS2@src/core/event_router.rs:1572 INV-GS3@src/core/event_router.rs:1573 INV-GS4@src/core/event_router.rs:1574 INV-GS7@src/core/widget/mod.rs:2583 INV-GS8@src/core/event_router.rs:1381 INV-GS9@src/core/event_router.rs:1382 INV-PC1@src/core/event/mod.rs:1033 INV-PC2@src/core/event/mod.rs:1034 INV-PC3@src/core/event/mod.rs:1086 INV-PC4@src/core/event/mod.rs:1618 INV-PC5@src/core/event/mod.rs:1618 INV-PC6@src/core/event/mod.rs:1004 INV-PC7@src/core/event/mod.rs:1618 INV-PT2@src/core/event/mod.rs:119 INV-PT3@src/core/event/mod.rs:1495 INV-PT4@src/core/event/mod.rs:1501 INV-PT5@src/core/event/mod.rs:129
SPEC-HAL-129-No-Stub-Test-Policy-and-RFC-107V-Reconciliation-Gate.md | 5 | 0 | 0 | 5 | -
SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md | 90 | 30 | 0 | 60 | FORBID-SCROLL-QUERY@src/core/scroll_state.rs:1140 INV-ANCHOR-1@src/core/scroll_state.rs:122 INV-ANCHOR-2@src/core/scroll_state.rs:1061 INV-ANCHOR-RESOLVE-1@src/core/app.rs:1698 INV-ANCHOR-RESOLVE-2@src/core/app.rs:1699 INV-CHAIN-2@src/core/scroll_state.rs:1069 INV-EXTENT-2@src/core/scroll_state.rs:197 INV-FOCUS-ENTRY-SCROLL-NEUTRALITY@src/core/event_router.rs:2124 INV-GESTURE-1@src/core/scroll_state.rs:1239 INV-GESTURE-2@src/core/scroll_state.rs:1259 INV-INPUT-PRIORITY-STRICT@src/core/scroll_state.rs:1240 INV-PRE-SYNC-1@src/core/app.rs:1118 INV-PRE-SYNC-2@src/core/app.rs:1119 INV-PRE-SYNC-3@src/core/app.rs:1120 INV-REALIZE-ORDER-1@src/core/app.rs:1018 INV-RESIZE-3@src/core/scroll_state.rs:248 INV-SA-GEOM-1@src/widgets/scroll_area.rs:1730 INV-SCROLL-BOUNDARY-STRICT@src/core/scroll_state.rs:1136 INV-SCROLL-CORE-6@src/core/scroll_state.rs:832 INV-SCROLL-DIRTY-3@src/core/app.rs:235 INV-SCROLL-INTENT-1@src/core/event/mod.rs:2379 INV-SCROLL-INTENT-2@src/core/event/mod.rs:2380 INV-SCROLL-INTENT-3@src/core/event/mod.rs:2381 INV-SCROLL-SYNC-5@src/core/app.rs:1186 INV-STATE-1@src/core/scroll_state.rs:182 INV-STATE-2@src/core/scroll_state.rs:177 INV-STATE-3@src/core/scroll_state.rs:196 INV-STATE-4@src/core/scroll_state.rs:202 INV-THUMB-1@src/core/scroll_state.rs:1098 INV-THUMB-2@src/core/scroll_state.rs:1117
SPEC-HAL-131B-Realization-and-Virtualization.md | 144 | 20 | 0 | 124 | FORBID-VIRT-1@src/core/scroll_state.rs:76 FORBID-VIRT-2@src/core/scroll_state.rs:77 FORBID-VIRT-3@src/core/scroll_state.rs:78 FORBID-VIRT-4@src/core/scroll_state.rs:79 FORBID-VIRT-5@src/core/scroll_state.rs:80 INV-INPUT-PROJ-1@src/core/event_router.rs:752 INV-INPUT-PROJ-2@src/core/event_router.rs:753 INV-INPUT-PROJ-3@src/core/event_router.rs:754 INV-LAYOUT-AUTHORITY-1@src/widgets/scroll_area.rs:1682 INV-LIST-VIEWPORT-1@src/widgets/list_view/list_view.rs:2418 INV-PROJECTION-SNAPSHOT-1@src/core/app.rs:1336 INV-SEL-1@src/core/ordered_selection/mod.rs:21 INV-SEL-2@src/core/ordered_selection/mod.rs:27 INV-SEL-3@src/core/ordered_selection/mod.rs:32 INV-SEL-4@src/core/ordered_selection/mod.rs:37 INV-VIRT-DECOUPLE-1@src/core/app.rs:1399 INV-VIRT-SCROLL-1@src/core/scroll_state.rs:50 INV-VIRT-SCROLL-2@src/core/scroll_state.rs:55 INV-VIRT-SCROLL-3@src/core/scroll_state.rs:60 INV-VIRT-SCROLL-4@src/core/scroll_state.rs:65
SPEC-HAL-131C-Input-Projection-Contract.md | 12 | 4 | 0 | 8 | INV-INPUT-IDENTITY-1@src/core/input_projection.rs:136 INV-INPUT-PROJECTION-1@src/core/app.rs:1337 INV-INPUT-PROJECTION-2@src/core/app.rs:1338 INV-PROJECTION-SNAPSHOT-1@src/core/app.rs:1336
SPEC-HAL-131D-Selection-Focus-Projection.md | 4 | 2 | 0 | 2 | INV-NO-IMPLICIT-REALIZE-1@src/core/event_router.rs:1911 INV-STATE-IDENTITY-1@src/core/event_router.rs:1912
SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md | 19 | 0 | 0 | 19 | -
SPEC-HAL-133-Linked-and-Synchronized-Scrolling.md | 18 | 10 | 0 | 8 | FORBID-LINK-SHARED-STATE@src/core/scroll_link.rs:131 FORBID-LINK-WIDGET-COORDINATION@src/core/scroll_link.rs:132 INV-LINK-LOOP-1@src/core/scroll_link.rs:10 INV-LINK-LOOP-2@src/core/scroll_link.rs:11 INV-LINK-MODE-ANCHOR-1@src/core/scroll_state.rs:888 INV-LINK-MODE-OFFSET-1@src/core/scroll_state.rs:887 INV-LINK-MODE-OFFSET-2@src/core/scroll_state.rs:94 INV-LINK-ORDER-1@src/core/app.rs:4103 INV-LINK-ORDER-2@src/core/app.rs:4104 INV-LINK-ORDER-3@src/core/app.rs:4105
SPEC-HAL-134-Variable-Item-Height-Virtualization.md | 59 | 5 | 0 | 54 | INV-INPUT-PROJ-1@src/core/event_router.rs:752 INV-INPUT-PROJ-2@src/core/event_router.rs:753 INV-INPUT-PROJ-3@src/core/event_router.rs:754 INV-PAINT-REQUIRES-LAYOUT-EPOCH@src/core/app.rs:126 INV-STATE-IDENTITY-1@src/core/event_router.rs:1912
SPEC-HAL-135-List-Selection-Range-and-Drag-Semantics.md | 17 | 0 | 0 | 17 | -
SPEC-HAL-136-Transactional-Selection-and-Commit.md | 37 | 0 | 0 | 37 | -
SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract.md | 34 | 1 | 0 | 33 | INV-OVL-INPUT-1@src/core/app.rs:5259
SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement.md | 15 | 1 | 0 | 14 | INV-OVL-FOCUS-TRAP-PARITY-1@src/core/event_router.rs:2377
SPEC-HAL-138-Confirmation-and-Validation-Pipeline.md | 15 | 0 | 0 | 15 | -
SPEC-HAL-139-Host-OS-Integration-Surface.md | 21 | 0 | 0 | 21 | -
SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md | 14 | 0 | 0 | 14 | -
SPEC-HAL-141-Rect-Mutation-Authority.md | 18 | 4 | 0 | 14 | INV-RECT-AUTH-ENFORCED@src/core/rect_authority.rs:215 INV-RECT-LAYOUT-EXCLUSIVE@src/core/rect_authority.rs:111 INV-RECT-LAYOUT-ONLY@src/core/rect_authority.rs:24 INV-RECT-O@src/core/rect_authority.rs:26
SPEC-HAL-142-Visual-vs-Interaction-State-Separation.md | 16 | 0 | 0 | 16 | -
SPEC-HAL-142A-Visual-vs-Interaction-State-Enforcement.md | 11 | 0 | 0 | 11 | -
SPEC-HAL-143-Navigation-Cursor-Semantics.md | 15 | 0 | 0 | 15 | -
SPEC-HAL-144-Intent-Routing-and-Provenance.md | 15 | 0 | 0 | 15 | -
SPEC-HAL-145-Layout-Transitions-and-Reflow-Authority.md | 14 | 0 | 0 | 14 | -
SPEC-HAL-146-Temporal-Ownership-of-Geometry.md | 12 | 0 | 0 | 12 | -
SPEC-HAL-147-Animation-as-Authorized-State-Interpolation.md | 8 | 0 | 0 | 8 | -
SPEC-HAL-148-Stable-Widget-Identity.md | 12 | 0 | 0 | 12 | -
SPEC-HAL-149-Virtualized-Structures-with-Persistent-State.md | 11 | 0 | 0 | 11 | -
SPEC-HAL-150-Compositor-Authority-and-Limits.md | 13 | 0 | 0 | 13 | -
SPEC-HAL-152-OS-Event-Ingress-and-Sanitization.md | 12 | 0 | 0 | 12 | -
SPEC-HAL-154-Sealed-After-Layout-Deferred-Wiring-Contract.md | 8 | 1 | 0 | 7 | FORBID-SEAL-1@src/core/deferred_wiring.rs:18
SPEC-HAL-157-PointerDown-Capture-First-Routing-Authority-Contract.md | 11 | 0 | 0 | 11 | -
SPEC-HAL-158B-Dirty-Authority-Contract.md | 3 | 2 | 0 | 1 | INV-DIRTY-SCROLL-1@src/widgets/scroll_area.rs:762 INV-DIRTY-TEXT-1@src/widgets/text_area.rs:417
SPEC-HAL-161-Cross-Window-Communication-and-Signals.md | 8 | 8 | 0 | 0 | INV-XWIN-001@src/core/signal_bus.rs:196 INV-XWIN-002@src/core/signal_bus.rs:197 INV-XWIN-003@src/core/app.rs:149 INV-XWIN-004@src/core/app.rs:2111 INV-XWIN-005@src/core/app.rs:2112 INV-XWIN-006@src/core/signal_bus.rs:646 INV-XWIN-007@src/core/signal_bus.rs:107 INV-XWIN-008@src/core/signal_bus.rs:200
SPEC-HAL-162-Window-and-Domain-Lifecycle-and-Signal-Teardown.md | 8 | 8 | 0 | 0 | INV-BG-PREPASS@src/renderer/render_graph/passes/background_prepass.rs:74 INV-LIFE-001@src/core/lifecycle.rs:120 INV-LIFE-002@src/core/app.rs:2113 INV-LIFE-003@src/core/app.rs:2114 INV-LIFE-004@src/core/app.rs:2115 INV-LIFE-005@src/core/lifecycle.rs:106 INV-LIFE-006@src/core/lifecycle.rs:20 INV-LIFE-007@src/core/lifecycle.rs:21
SPEC-HAL-163-Surface-Scoped-Scene-Partitioning.md | 6 | 5 | 0 | 1 | INV-BG-TEXT-COHERENCE@src/renderer/draw_plan.rs:176 INV-SCENE-001@src/core/app.rs:11245 INV-SCENE-002@src/renderer/compiled_draw_plan.rs:157 INV-SCENE-004@src/renderer/compiled_draw_plan.rs:200 INV-SCENE-005@src/core/app.rs:11251
SPEC-HAL-164-TabularSubstrate-Root-Abstraction-and-Invariants.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-165-TabularSubstrate-Column-Model.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-166-TabularSubstrate-Header-Domain.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-167-TabularSubstrate-Body-and-Row-Projection.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-168-TabularSubstrate-Horizontal-Geometry-Resolution.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-169-TabularSubstrate-Column-Resize-Interaction-Contract.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-170-TabularSubstrate-Column-Separators-and-Visual-Guides.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-171-TabularSubstrate-Sort-and-Header-Affordances.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-172-Tree-Projection-over-TabularSubstrate.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-173-TabularSubstrate-Cell-Content-Projection-Contract.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md | 7 | 5 | 0 | 2 | INV-174-1@src/widgets/tabular_view/mod.rs:107 INV-174-2@src/widgets/tabular_view/mod.rs:104 INV-174-3@src/widgets/tabular_view/mod.rs:108 INV-174-4@src/widgets/tabular_view/mod.rs:1641 INV-174-5@src/widgets/tabular_view/mod.rs:1086
SPEC-HAL-174A-Deferred-Comparator-Application-During-Edit.md | 3 | 0 | 0 | 3 | -
SPEC-HAL-175-TabularSubstrate-Cell-Focus-and-Navigation-Semantics.md | 9 | 0 | 0 | 9 | -
SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md | 25 | 5 | 0 | 20 | FORBID-KBD-ESCAPE-SEMANTICS@src/widgets/property_editor/property_editor.rs:1212 INV-F8@src/widgets/property_editor/property_editor.rs:1285 INV-F9@src/core/event/mod.rs:11 INV-KBD-MODE-4@src/core/app.rs:3506 INV-KBD-MODE-5@src/core/event_router.rs:2836
SPEC-HAL-177-Deferred-Intent-Queue-Semantics.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-178-TabularSubstrate-Selection-Semantics.md | 13 | 9 | 3 | 1 | INV-178-1@src/tests/tabular_view/selection.rs:56 INV-178-2@src/tests/tabular_view/selection.rs:117 INV-178-3@src/tests/tabular_view/selection.rs:10 INV-178-4@src/tests/tabular_view/selection.rs:11(test-only) INV-178-5@src/tests/tabular_view/selection.rs:12 INV-178-6@src/tests/tabular_view/selection.rs:13(test-only) INV-178-7@src/tests/tabular_view/selection.rs:14 INV-178-8@src/tests/tabular_view/selection.rs:15(test-only) INV-SEL-1@src/core/ordered_selection/mod.rs:21 INV-SEL-4@src/core/ordered_selection/mod.rs:37 INV-TAB-SEL-1@src/widgets/tabular_view/mod.rs:1406 INV-TAB-SEL-3@src/widgets/tabular_view/mod.rs:1418
SPEC-HAL-187-Pre-ListView-Lock-In-Laws.md | 2 | 2 | 0 | 0 | INV-ROW-BASE-REPLACE@src/oracles/baseline_data_oracle.rs:270 INV-ROW-INDEX-EPHEMERAL@src/tests/listview_smoke.rs:191
SPEC-HAL-189-Row-and-Cell-Reuse-and-Dirty-Flag-Law.md | 17 | 12 | 2 | 3 | INV-189-BASE-ORDER-REPLACED@src/tests/listview_data_contract.rs:305(test-only) INV-189-CELL-IDENTITY@src/widgets/tabular_view/cell_lifecycle.rs:13 INV-189-CELL-REUSE@src/tests/listview_dirty_enforcement.rs:236 INV-189-CELLHOST@src/tests/listview_dirty_enforcement.rs:551 INV-189-CELLS-INVALIDATED@src/tests/listview_dirty_enforcement.rs:241 INV-189-CLEAN-NOOP@src/tests/listview_dirty_enforcement.rs:484 INV-189-DIRTY-EXHAUSTIVE@src/tests/listview_dirty_enforcement.rs:441 INV-189-EXTENT-CHANGED@src/tests/listview_dirty_enforcement.rs:396(test-only) INV-189-FORBIDDEN@src/tests/listview_dirty_enforcement.rs:202 INV-189-POLICY-INVALIDATED@src/tests/listview_dirty_enforcement.rs:291 INV-189-RECREATION@src/tests/listview_dirty_enforcement.rs:333 INV-189-ROW-IDENTITY@src/widgets/list_view/row_host.rs:25 INV-189-ROW-REUSE@src/tests/listview_dirty_enforcement.rs:146 INV-189-ROWHOST@src/tests/listview_dirty_enforcement.rs:525
SPEC-HAL-192-ListView-Closed-Composite-Lock.md | 3 | 0 | 0 | 3 | -
SPEC-HAL-201-ComboBox-Widget-Resolver-Driven.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-202-ComboBox-Composition-Audit.md | 25 | 7 | 0 | 18 | INV-174-1@src/widgets/tabular_view/mod.rs:107 INV-174-2@src/widgets/tabular_view/mod.rs:104 INV-174-3@src/widgets/tabular_view/mod.rs:108 INV-174-5@src/widgets/tabular_view/mod.rs:1086 INV-A1@src/model/menu_model.rs:2 INV-ROW-BASE-REPLACE@src/oracles/baseline_data_oracle.rs:270 INV-ROW-INDEX-EPHEMERAL@src/tests/listview_smoke.rs:191
SPEC-HAL-206-ComboBox-Binding-Invariants.md | 26 | 24 | 0 | 2 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-A4@src/model/menu_model.rs:37 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-G3@src/core/app.rs:5821 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-207-Application-Layer-Value-Binding-and-UI-Boundary-Law.md | 12 | 0 | 0 | 12 | -
SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md | 20 | 19 | 0 | 1 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-G3@src/core/app.rs:5821
SPEC-HAL-208A-Configurable-Label-Side.md | 15 | 12 | 0 | 3 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-C1@src/model/menu_surface.rs:8 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D3@src/widgets/breadcrumbs.rs:15 INV-G1@src/core/app.rs:4367 INV-G3@src/core/app.rs:5821 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-209-Switch-Toggle-Control-Invariants.md | 18 | 18 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-G3@src/core/app.rs:5821
SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md | 22 | 21 | 0 | 1 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md | 21 | 21 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-212-SpinBox-Control-Invariants.md | 21 | 21 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-213-Divider-Primitive-Invariants.md | 12 | 12 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18
SPEC-HAL-214-SectionHeader-Primitive-Invariants.md | 17 | 16 | 0 | 1 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-D4@src/widgets/menu_bar.rs:10 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148
SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md | 15 | 14 | 0 | 1 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148
SPEC-HAL-216-PopupMenu-Control-Invariants.md | 18 | 18 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-217-ContextMenu-Control-Invariants.md | 19 | 19 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-218-DropdownMenu-Control-Invariants.md | 18 | 18 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-G3@src/core/app.rs:5821
SPEC-HAL-219-TabBar-Control-Invariants.md | 18 | 18 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-G3@src/core/app.rs:5821
SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md | 22 | 21 | 0 | 1 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md | 15 | 14 | 0 | 1 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148
SPEC-HAL-222-MenuItem-Primitive-Invariants.md | 16 | 16 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-G3@src/core/app.rs:5821
SPEC-HAL-223-MenuSurface-Contract-Invariants.md | 18 | 18 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-H1@src/model/menu_surface.rs:11 INV-H2@src/widgets/breadcrumbs.rs:24 INV-H3@src/widgets/breadcrumbs.rs:25
SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md | 12 | 12 | 0 | 0 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18
SPEC-HAL-232-Navigation-and-UI-Governance-Constitution.md | 7 | 0 | 0 | 7 | -
SPEC-HAL-238-Date-and-Time-Picker-Primitive-Invariants.md | 55 | 2 | 0 | 53 | INV-238-KBD-5@src/widgets/date_picker.rs:222 INV-BG-FILL@src/widgets/toast.rs:4
SPEC-HAL-246-SurfaceStack-Navigation-Projection-Contract.md | 7 | 0 | 0 | 7 | -
SPEC-HAL-247-Runtime-Authority-Map-Post-Navigation.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-248-Runtime-Navigation-Projection-Pull.md | 12 | 0 | 3 | 9 | INV-248-01@src/tests/navigation_projection_boundary_guard.rs:314(test-only) INV-248-04@src/tests/navigation_projection_boundary_guard.rs:101(test-only) INV-248-07@src/tests/navigation_projection_boundary_guard.rs:263(test-only)
SPEC-HAL-260A-PropertyEditor.md | 26 | 16 | 0 | 10 | FORBID-DLS-1@src/widgets/property_editor/core.rs:196 FORBID-KBD-ESCAPE-SEMANTICS@src/widgets/property_editor/property_editor.rs:1212 FORBID-PE-AUTO-MATCH-AT-COMMIT@src/widgets/cell_editor_factory.rs:262 FORBID-PE-COLUMN-ID-CARVE-OUT@src/widgets/property_editor/body.rs:705 INV-ARCHETYPE-HIERARCHY@src/widgets/property_editor/core.rs:820 INV-CELL-2@src/widgets/property_editor/body.rs:1094 INV-CELL-FOCUS-WELLFORMED@src/engines/cell_mechanics/mod.rs:79 INV-CELL-PAINT-UNIFORM@src/widgets/property_editor/body.rs:507 INV-DLS-1@src/widgets/property_editor/core.rs:764 INV-F8@src/widgets/property_editor/property_editor.rs:1285 INV-PE-CELL-FOCUS-ONLY@src/widgets/property_editor/body.rs:532 INV-PE-INTENT-FUNNEL@src/engines/cell_mechanics/mod.rs:221 INV-PE-SINGLE-EDIT@src/engines/cell_mechanics/mod.rs:1158 INV-PE-SOVEREIGNTY@src/widgets/property_editor/policy.rs:33 INV-PE-TAB-PE-DRIVEN@src/widgets/property_editor/property_editor.rs:1239 INV-PE-TREE-DEFERRED@src/engines/cell_mechanics/mod.rs:1202
SPEC-HAL-261-A1-Topology-Orchestration-Boundary-Freeze.md | 0 | 0 | 0 | 0 | -
SPEC-HAL-261-Engine-Boundary-and-Ownership-Law.md | 3 | 3 | 0 | 0 | INV-1@src/core/animation.rs:9 INV-2@src/core/animation.rs:12 INV-3@src/core/animation.rs:15
SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md | 8 | 3 | 0 | 5 | INV-IMG-001@src/renderer/render_graph/passes/pipeline_dispatch.rs:261 INV-IMG-002@src/renderer/wgpu_renderer.rs:4169 INV-IMG-005@src/renderer/render_graph/passes/pipeline_dispatch.rs:276
SPEC-HAL-266-Device-Pixel-Ratio-Scene-Propagation.md | 10 | 3 | 0 | 7 | INV-CM-004@src/renderer/wgpu_renderer.rs:5023 INV-DPR-002@src/core/scene/mod.rs:1260 INV-SCISSOR-001@src/renderer/render_target.rs:168
SPEC-HAL-268-Proximity-Scroll-Edge-Driven-Cursor-Scrolling.md | 5 | 0 | 0 | 5 | -
SPEC-HAL-270-Notification-Log-System.md | 7 | 0 | 0 | 7 | -
SPEC-HAL-271-MenuSurfaceOverlay-Hover-Animation.md | 9 | 2 | 0 | 7 | INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268
SPEC-HAL-272-ColorPicker-Structural-Contract-and-Invariants.md | 48 | 0 | 0 | 48 | -
SPEC-HAL-273-TimePicker-Structural-Contract-and-Invariants.md | 45 | 1 | 0 | 44 | INV-273-CAP3@src/widgets/time_picker.rs:1037
SPEC-HAL-276-MultiSelect-Structural-Contract-and-Invariants.md | 58 | 0 | 0 | 58 | -
SPEC-HAL-278-Track-Widget-Display-Styles.md | 4 | 0 | 0 | 4 | -
SPEC-HAL-284-Infinite-Canvas.md | 29 | 0 | 0 | 29 | -
SPEC-HAL-285-Canvas-Item-Protocol.md | 18 | 0 | 0 | 18 | -
SPEC-HAL-286-Node-Widget.md | 25 | 0 | 0 | 25 | -
SPEC-HAL-287-Port-Model.md | 18 | 0 | 0 | 18 | -
SPEC-HAL-288-Wire-Rendering.md | 18 | 0 | 0 | 18 | -
SPEC-HAL-289-Connection-Interaction.md | 20 | 0 | 0 | 20 | -
SPEC-HAL-290-Node-Selection-and-Multi-Select.md | 24 | 0 | 0 | 24 | -
SPEC-HAL-291-Node-Search-Quick-Add.md | 25 | 0 | 0 | 25 | -
SPEC-HAL-292-Frame-and-Comment-Group.md | 25 | 0 | 0 | 25 | -
SPEC-HAL-293-Node-Graph-Model.md | 25 | 0 | 0 | 25 | -
SPEC-HAL-294-Node-Flow-Editor.md | 15 | 0 | 0 | 15 | -
SPEC-HAL-295-Custom-Render-Pass.md | 17 | 4 | 0 | 13 | INV-295-6@src/renderer/custom_render_pass.rs:417 INV-RG-001@src/renderer/draw_plan.rs:24 INV-RG-002@src/renderer/draw_plan.rs:25 INV-RG-015@src/renderer/render_graph/executor.rs:233
SPEC-HAL-299-Plot-Price-Levels.md | 14 | 0 | 0 | 14 | -
SPEC-HAL-309-Documentation-System.md | 18 | 0 | 0 | 18 | -
SPEC-HAL-313-Tabular-Row-Expansion.md | 15 | 11 | 0 | 4 | FORBID-313-DIRECT-KEYCODE-1@src/widgets/list_view/list_view.rs:947 FORBID-313-SELECTION-OVERLAY-BLEED-1@src/widgets/list_view/body.rs:589 FORBID-313-WIDGET-FACTORY-IN-MODEL-1@src/model/tabular/row_expansion.rs:77 INV-313-CAP-WRAP-1@src/model/tabular/row_expansion.rs:57 INV-313-FACTORY-FN-1@src/widgets/list_view/list_view.rs:465 INV-313-FACTORY-PURE-1@src/widgets/list_view/list_view.rs:466 INV-313-FALLTHROUGH-1@src/widgets/list_view/list_view.rs:950 INV-313-FILTER-UNMOUNT-1@src/model/tabular/row_expansion.rs:258 INV-313-PHASE-SEP-1@src/model/tabular/row_expansion.rs:172 INV-313-SUBSTRATE-OWNS-1@src/engines/hierarchical/mod.rs:130 INV-313-VIRT-BOUND-1@src/widgets/tabular_view/expandable_row_host.rs:18
SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md | 58 | 16 | 0 | 42 | FORBID-FC-CAPTURE-COLOR@src/core/theme.rs:2125 FORBID-FC-INLINE-PAINT@src/core/widget/mod.rs:2399 FORBID-KBD-ESCAPE-SEMANTICS@src/widgets/property_editor/property_editor.rs:1212 INV-F1@src/model/menu_surface.rs:7 INV-F8@src/widgets/property_editor/property_editor.rs:1285 INV-F9@src/core/event/mod.rs:11 INV-FC-3@src/widgets/range_slider.rs:478 INV-FC-COLOR@src/core/widget/mod.rs:701 INV-FC-CONTROL-BORDER@src/core/theme.rs:2134 INV-FC-NO-NEW-GEOMETRY@src/widgets/slider.rs:882 INV-FC-NO-PARALLEL-STATE@src/core/widget/mod.rs:118 INV-FC-SINGLETON@src/core/widget/mod.rs:696 INV-FC-WIDGET-GEOMETRY@src/core/widget/mod.rs:2397 INV-FC-WIDTHS@src/core/widget/mod.rs:699 INV-KBD-MODE-4@src/core/app.rs:3506 INV-KBD-MODE-5@src/core/event_router.rs:2836
SPEC-HAL-328A-Category-K-Amendment.md | 17 | 16 | 0 | 1 | FORBID-KBD-ESCAPE-SEMANTICS@src/widgets/property_editor/property_editor.rs:1212 FORBID-KBE-ESCAPE-OVERRIDE@src/widgets/keybind_editor.rs:251 FORBID-KBE-MODIFIER-ONLY-COMMIT@src/widgets/keybind_editor.rs:260 FORBID-KBE-MULTI-COMMIT@src/widgets/keybind_editor.rs:278 FORBID-KBE-NORMALIZATION@src/widgets/keybind_editor.rs:848 FORBID-KBE-REGISTRY-ACCESS@src/widgets/keybind_editor.rs:327 FORBID-KBE-TAB-OVERRIDE@src/widgets/keybind_editor.rs:251 INV-KBE-BACKSPACE-CLEARS@src/widgets/cell_editor_factory.rs:352 INV-KBE-DISPLAY-CANONICAL@src/widgets/keybind_editor.rs:11 INV-KBE-EXPLICIT-COMMIT@src/widgets/keybind_editor.rs:186 INV-KBE-NO-OVERRIDE-ESCAPE@src/widgets/cell_editor_factory.rs:342 INV-KBE-NO-OVERRIDE-TAB@src/widgets/keybind_editor.rs:769 INV-KBE-NO-REGISTRY@src/widgets/keybind_editor.rs:10 INV-KBE-ONE-SHOT@src/widgets/keybind_editor.rs:338 INV-KBE-SOVEREIGNTY@src/widgets/keybind_editor.rs:12 INV-KBE-VERBATIM-COMMIT@src/widgets/keybind_editor.rs:315
SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md | 40 | 27 | 0 | 13 | INV-A1@src/model/menu_model.rs:2 INV-A2@src/model/menu_model.rs:7 INV-A3@src/widgets/busy_indicator.rs:7 INV-A4@src/model/menu_model.rs:37 INV-A5@src/core/app.rs:4527 INV-A6@src/model/menu_model.rs:11 INV-B1@src/widgets/breadcrumbs.rs:7 INV-B2@src/widgets/breadcrumbs.rs:8 INV-B3@src/core/widget_tree.rs:787 INV-B5@src/core/widget_tree.rs:782 INV-C1@src/model/menu_surface.rs:8 INV-C2@src/model/menu_surface.rs:58 INV-C3@src/model/menu_surface.rs:10 INV-D1@src/widgets/breadcrumbs.rs:13 INV-D2@src/widgets/breadcrumbs.rs:14 INV-D3@src/widgets/breadcrumbs.rs:15 INV-D4@src/widgets/menu_bar.rs:10 INV-D5@src/widgets/menu_bar.rs:11 INV-E1@src/core/app.rs:5825 INV-E2@src/widgets/breadcrumbs.rs:17 INV-E3@src/widgets/breadcrumbs.rs:18 INV-F1@src/model/menu_surface.rs:7 INV-F2@src/widgets/breadcrumbs.rs:148 INV-G1@src/core/app.rs:4367 INV-G2@src/core/app.rs:5268 INV-G3@src/core/app.rs:5821 INV-G4@src/widgets/radio_group.rs:28
SPEC-HAL-345-ListView-TreeView-Performance-Diagnostic-and-Remediation.md | 6 | 0 | 0 | 6 | -
SPEC-HAL-347-ListView-Focused-Row-Observation.md | 9 | 0 | 0 | 9 | -
SPEC-HAL-348-Optional-Tabular-Header-Band.md | 6 | 0 | 0 | 6 | -
SPEC-HAL-349-SectionHeader-Emphasis.md | 6 | 0 | 0 | 6 | -
SPEC-HAL-350-Readout-Typography.md | 6 | 0 | 0 | 6 | -
SPEC-HAL-351-Section-Surface-Family.md | 12 | 0 | 0 | 12 | -
SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md | 61 | 2 | 0 | 59 | FORBID-SCROLL-QUERY@src/core/scroll_state.rs:1140 INV-E2@src/widgets/breadcrumbs.rs:17
SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md | 20 | 0 | 0 | 20 | -
SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md | 25 | 0 | 0 | 25 | -
SPEC-PM-000-Pathology-and-Mistake-Prevention-Series.md | 0 | 0 | 0 | 0 | -
SPEC-PM-001-Virtualization-Identity-and-Invisible-Selection-Failure.md | 0 | 0 | 0 | 0 | -
SPEC-PM-002-Coordinate-Space-Confusion-in-Scroll-Containers.md | 3 | 0 | 0 | 3 | -
SPEC-PM-003-Post-Reconciliation-Behavioral-Test-Debt.md | 0 | 0 | 0 | 0 | -
SPEC-PM-004-Geometry-Authoring-Space-Contract-Drift.md | 3 | 0 | 0 | 3 | -
SPEC-PM-005-ScrollArea-Flex-Constraint-Feedback-Oscillation.md | 1 | 1 | 0 | 0 | INV-LAYOUT-AUTHORITY-1@src/widgets/scroll_area.rs:1682
SPEC-PM-006-Rendering-Pre-Flight-Checklist.md | 0 | 0 | 0 | 0 | -
SPEC-PM-009-Dual-Source-Geometry-Drift.md | 3 | 0 | 0 | 3 | -
SPEC-PM-010-Incremental-Cache-Fragility.md | 3 | 0 | 0 | 3 | -
SPEC-PM-011-Overlay-Text-Rendering-Pipeline-Mismatch.md | 2 | 0 | 0 | 2 | -
SPEC-PM-013-TextLayoutCache-Default-Font-Size-Mismatch.md | 2 | 0 | 0 | 2 | -
SPEC-PM-014-Composite-Widget-Embedded-Field-Management.md | 3 | 0 | 0 | 3 | -
SPEC-PM-015-Hit-Area-Inflation-in-Stretched-Containers.md | 1 | 0 | 0 | 1 | -
SPEC-PM-016-Paint-Phase-Cell-Content-Resolution.md | 4 | 0 | 0 | 4 | -
SPEC-R-001-Clip-Stack-Rework.md | 0 | 0 | 0 | 0 | -
SPEC-R-003-GPU-Path-Rendering-Primer.md | 0 | 0 | 0 | 0 | -
SPEC-R-004-GPU-Path-Renderer.md | 0 | 0 | 0 | 0 | -
SPEC-R-020-GPU-Scissoring-Layered-Rect-Clips-and-Stencilless-Clip-Regions.md | 4 | 2 | 0 | 2 | INV-01@src/renderer/shaders/rect.wgsl:109 INV-SCISSOR-001@src/renderer/render_target.rs:168
SPEC-R-021-RoundedRect-Pipeline-Contract.md | 0 | 0 | 0 | 0 | -
```

## 5a. Binding-SPEC Implementation Classification (196 rows)

One row per binding-set SPEC. `implemented`/`partial`/`absent`/
`contradictory` appear ONLY where the embedded evidence map points
at corpus-verified citations or tests executed at the pin (map
reproduced in `audits/conformance-census.md`); everything else is
`unknown` with its anchor profile. Anchors never imply
implementation. Row count MUST equal binding-set size (§4).

```text
SPEC-HAL-001-Core-Architecture.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-002-Constitution-and-Architectural-Invariants.md :: implemented (refined) — runtime guide §1-§8, phases traced app.rs:10580-11419; C3
SPEC-HAL-003-Project-Structure.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-011-Tier1-Widgets.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-020-Action-System.md :: unknown (no src identifier anchor; 22 identifiers)
SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md :: unknown (no src identifier anchor; 27 identifiers)
SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract.md :: unknown (no src identifier anchor; 27 identifiers)
SPEC-HAL-020C-Action-Binding-and-Input-Mapping.md :: unknown (anchored: 7/25 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md :: unknown (no src identifier anchor; 31 identifiers)
SPEC-HAL-024-Coordinate-Model.md :: implemented — layout guide §1; SPEC self-declares Status Stable / Implementation Complete (:3-4)
SPEC-HAL-026-Dirty-Flag-Layout-Invalidation.md :: implemented — layout guide; runtime guide §5 (finite constraints law)
SPEC-HAL-027-SceneGraph-Batching.md :: partial (per own status) — rendering guide §4; batching rules verified, image batching/instancing/layering absent per SPEC :13-22
SPEC-HAL-029-Glyph-Atlas-Cache.md :: implemented — text guide §1-§7 (shaping→atlas→GPU verified)
SPEC-HAL-030-Presentation-Policy-and-Swapchain-Semantics.md :: narrowed-binding + absent — own §10 :224-230; wgpu_renderer.rs:590 (C4)
SPEC-HAL-038-Focus-Model-Input-Routing.md :: unknown (anchored: 4/16 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-040-GPU-Resource-Lifetime-Management.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md :: unknown (anchored: 1/8 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-046-High-Frequency-Scheduler.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-048-Text-Layout-Engine.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-049-Font-Collections-and-Fallback.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-050-HarfBuzz-Shaping-Integration.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-051-Font-Loading-and-Asset-Management.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-052-Interactive-Text-Editing-Model.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-066-Unified-Glyph-Raster-Pipeline.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-078-Layout-Transitions-v1.md :: unknown (anchored: 11/13 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md :: unknown (anchored: 7/7 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-078B-Layout-Transition-Authorization-and-Conflict-Law.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md :: implemented — rendering §6; contract.rs:142-147 + release assert :211-219
SPEC-HAL-081B-Multi-Surface-Compositor.md :: implemented — runtime step 18 traced (compile_multi :11366, render_multi :11373); contract.rs:168-173
SPEC-HAL-081C-Overlay-Surface-Integration.md :: unknown (anchored: 15/41 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-082A-Multi-Window-Architecture-Amendment.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-083-Unified-SceneGraph-Diff-Engine-v2.md :: implemented — runtime step 18 (identity diff + dispatch_cache_operations :11200-11238)
SPEC-HAL-084-RenderGraph-v2.md :: implemented — runtime step 18 (:1982-2060 pattern; INV-RG-013 submission :11380)
SPEC-HAL-085A-Shader-Suite-v2-Binding.md :: unknown (no src identifier anchor; 1 identifiers)
SPEC-HAL-086-Scroll-and-Viewport-System.md :: implemented — full ScrollContainer struct verified (scroll_container.rs:28-120; stages 3/4/7/8/12)
SPEC-HAL-088-Unified-Viewport-and-Overflow-Model.md :: contradictory evidence — 4 SPEC088 clip tests FAIL at pin (INV-PAINT-REQUIRES-LAYOUT-EPOCH panic app.rs:3160); census §3 ledger
SPEC-HAL-089-Focus-Memory-Policy.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-092A-Optical-Baseline-Adjustment-Contract.md :: unknown (no src identifier anchor; 5 identifiers)
SPEC-HAL-101-TextField-Widget.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-107-TextField-Editing-Substrate-Wiring-Invariants.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-108-Text-Editing-Policy.md :: unknown (anchored: 3/9 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-109-TextArea-Viewport-and-Editing-Wiring-Invariants.md :: unknown (anchored: 1/8 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md :: unknown (anchored: 10/17 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md :: unknown (anchored: 15/39 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md :: unknown (anchored: 7/14 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-113-Toggle-and-Switch-Behavior.md :: unknown (anchored: 1/12 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-114-List-and-ListItem-Selection-Model.md :: unknown (anchored: 8/24 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md :: unknown (anchored: 12/24 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md :: unknown (anchored: 10/30 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md :: unknown (anchored: 1/7 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md :: unknown (anchored: 6/9 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-121-Tree-Drag-and-Drop-Reordering-Contract.md :: unknown (no src identifier anchor; 12 identifiers)
SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md :: unknown (anchored: 7/12 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract.md :: unknown (anchored: 3/9 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-124-Keyboard-Type-Ahead-Search-Contract.md :: unknown (no src identifier anchor; 14 identifiers)
SPEC-HAL-125-Accessibility-State-Projection-Layer.md :: unknown (no src identifier anchor; 10 identifiers)
SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md :: unknown (anchored: 4/14 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract.md :: unknown (no src identifier anchor; 14 identifiers)
SPEC-HAL-128-Pointer-Capture-and-Gesture-Arbitration.md :: unknown (anchored: 24/29 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-129-No-Stub-Test-Policy-and-RFC-107V-Reconciliation-Gate.md :: unknown (no src identifier anchor; 5 identifiers)
SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md :: unknown (anchored: 30/90 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-131B-Realization-and-Virtualization.md :: unknown (anchored: 20/144 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-131C-Input-Projection-Contract.md :: unknown (anchored: 4/12 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-131D-Selection-Focus-Projection.md :: unknown (anchored: 2/4 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md :: unknown (no src identifier anchor; 19 identifiers)
SPEC-HAL-133-Linked-and-Synchronized-Scrolling.md :: unknown (anchored: 10/18 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-134-Variable-Item-Height-Virtualization.md :: unknown (anchored: 5/59 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-135-List-Selection-Range-and-Drag-Semantics.md :: unknown (no src identifier anchor; 17 identifiers)
SPEC-HAL-136-Transactional-Selection-and-Commit.md :: unknown (no src identifier anchor; 37 identifiers)
SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract.md :: unknown (anchored: 1/34 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement.md :: unknown (anchored: 1/15 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-138-Confirmation-and-Validation-Pipeline.md :: unknown (no src identifier anchor; 15 identifiers)
SPEC-HAL-139-Host-OS-Integration-Surface.md :: unknown (no src identifier anchor; 21 identifiers)
SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md :: unknown (no src identifier anchor; 14 identifiers)
SPEC-HAL-141-Rect-Mutation-Authority.md :: unknown (anchored: 4/18 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-142-Visual-vs-Interaction-State-Separation.md :: unknown (no src identifier anchor; 16 identifiers)
SPEC-HAL-142A-Visual-vs-Interaction-State-Enforcement.md :: unknown (no src identifier anchor; 11 identifiers)
SPEC-HAL-143-Navigation-Cursor-Semantics.md :: unknown (no src identifier anchor; 15 identifiers)
SPEC-HAL-144-Intent-Routing-and-Provenance.md :: unknown (no src identifier anchor; 15 identifiers)
SPEC-HAL-145-Layout-Transitions-and-Reflow-Authority.md :: unknown (no src identifier anchor; 14 identifiers)
SPEC-HAL-146-Temporal-Ownership-of-Geometry.md :: implemented guard, violations recorded — panic site rect_authority.rs:703 fires; 2 listview tests fail against it at pin
SPEC-HAL-147-Animation-as-Authorized-State-Interpolation.md :: unknown (no src identifier anchor; 8 identifiers)
SPEC-HAL-148-Stable-Widget-Identity.md :: unknown (no src identifier anchor; 12 identifiers)
SPEC-HAL-149-Virtualized-Structures-with-Persistent-State.md :: unknown (no src identifier anchor; 11 identifiers)
SPEC-HAL-150-Compositor-Authority-and-Limits.md :: unknown (no src identifier anchor; 13 identifiers)
SPEC-HAL-152-OS-Event-Ingress-and-Sanitization.md :: unknown (no src identifier anchor; 12 identifiers)
SPEC-HAL-154-Sealed-After-Layout-Deferred-Wiring-Contract.md :: unknown (anchored: 1/8 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-157-PointerDown-Capture-First-Routing-Authority-Contract.md :: unknown (no src identifier anchor; 11 identifiers)
SPEC-HAL-158B-Dirty-Authority-Contract.md :: unknown (anchored: 2/3 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-161-Cross-Window-Communication-and-Signals.md :: implemented — signal delivery stage traced in production sequence (C3; app.rs:10580-11330)
SPEC-HAL-162-Window-and-Domain-Lifecycle-and-Signal-Teardown.md :: unknown (anchored: 8/8 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-163-Surface-Scoped-Scene-Partitioning.md :: unknown (anchored: 5/6 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-164-TabularSubstrate-Root-Abstraction-and-Invariants.md :: implemented — tabular guide §3; TabularSubstrate 151 members complete
SPEC-HAL-165-TabularSubstrate-Column-Model.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-166-TabularSubstrate-Header-Domain.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-167-TabularSubstrate-Body-and-Row-Projection.md :: implemented — realized-cell cache traced (core.rs:201, :961-996)
SPEC-HAL-168-TabularSubstrate-Horizontal-Geometry-Resolution.md :: implemented — column_geometry INVARIANT-1..7 (engines mod docs; tabular §2)
SPEC-HAL-169-TabularSubstrate-Column-Resize-Interaction-Contract.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-170-TabularSubstrate-Column-Separators-and-Visual-Guides.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-171-TabularSubstrate-Sort-and-Header-Affordances.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-172-Tree-Projection-over-TabularSubstrate.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-173-TabularSubstrate-Cell-Content-Projection-Contract.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md :: unknown (anchored: 5/7 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-174A-Deferred-Comparator-Application-During-Edit.md :: unknown (no src identifier anchor; 3 identifiers)
SPEC-HAL-175-TabularSubstrate-Cell-Focus-and-Navigation-Semantics.md :: unknown (no src identifier anchor; 9 identifiers)
SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md :: implemented — input guide (KeyboardAuthorityMode verified; EventRouter inventory)
SPEC-HAL-177-Deferred-Intent-Queue-Semantics.md :: implemented — tabular §6 deferred intent queue (take_intents/process_pending)
SPEC-HAL-178-TabularSubstrate-Selection-Semantics.md :: implemented — tabular §4 selection (amended by 347; OrderedSelectionState)
SPEC-HAL-187-Pre-ListView-Lock-In-Laws.md :: unknown (anchored: 2/2 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-189-Row-and-Cell-Reuse-and-Dirty-Flag-Law.md :: implemented — tabular §6 reuse law (Binding; SPEC :3-8 scope verified)
SPEC-HAL-192-ListView-Closed-Composite-Lock.md :: implemented — closed-composite law upheld in 347 context (INV-347-CLOSED-1)
SPEC-HAL-201-ComboBox-Widget-Resolver-Driven.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-202-ComboBox-Composition-Audit.md :: unknown (anchored: 7/25 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-206-ComboBox-Binding-Invariants.md :: unknown (anchored: 24/26 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-207-Application-Layer-Value-Binding-and-UI-Boundary-Law.md :: unknown (no src identifier anchor; 12 identifiers)
SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md :: unknown (anchored: 19/20 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-208A-Configurable-Label-Side.md :: unknown (anchored: 12/15 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-209-Switch-Toggle-Control-Invariants.md :: unknown (anchored: 18/18 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md :: unknown (anchored: 21/22 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md :: unknown (anchored: 21/21 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-212-SpinBox-Control-Invariants.md :: unknown (anchored: 21/21 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-213-Divider-Primitive-Invariants.md :: unknown (anchored: 12/12 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-214-SectionHeader-Primitive-Invariants.md :: unknown (anchored: 16/17 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md :: unknown (anchored: 14/15 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-216-PopupMenu-Control-Invariants.md :: unknown (anchored: 18/18 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-217-ContextMenu-Control-Invariants.md :: unknown (anchored: 19/19 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-218-DropdownMenu-Control-Invariants.md :: unknown (anchored: 18/18 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-219-TabBar-Control-Invariants.md :: unknown (anchored: 18/18 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md :: unknown (anchored: 21/22 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md :: unknown (anchored: 14/15 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-222-MenuItem-Primitive-Invariants.md :: unknown (anchored: 16/16 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-223-MenuSurface-Contract-Invariants.md :: unknown (anchored: 18/18 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md :: unknown (anchored: 12/12 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-232-Navigation-and-UI-Governance-Constitution.md :: unknown (no src identifier anchor; 7 identifiers)
SPEC-HAL-238-Date-and-Time-Picker-Primitive-Invariants.md :: unknown (anchored: 2/55 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-246-SurfaceStack-Navigation-Projection-Contract.md :: unknown (no src identifier anchor; 7 identifiers)
SPEC-HAL-247-Runtime-Authority-Map-Post-Navigation.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-248-Runtime-Navigation-Projection-Pull.md :: implemented — navigation projection stage in production sequence (C3)
SPEC-HAL-260A-PropertyEditor.md :: unknown (anchored: 16/26 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-261-A1-Topology-Orchestration-Boundary-Freeze.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-HAL-261-Engine-Boundary-and-Ownership-Law.md :: unknown (anchored: 3/3 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md :: implemented — image pipeline (registration drain traced :11334-11337; INV-IMG-005 example)
SPEC-HAL-266-Device-Pixel-Ratio-Scene-Propagation.md :: unknown (anchored: 3/10 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-268-Proximity-Scroll-Edge-Driven-Cursor-Scrolling.md :: implemented — proximity-scroll force_animate wiring: field scroll_container.rs:78 + set_force_animate(true) call sites scroll_area.rs:2107/:2128 with dead-zone logic
SPEC-HAL-270-Notification-Log-System.md :: unknown (no src identifier anchor; 7 identifiers)
SPEC-HAL-271-MenuSurfaceOverlay-Hover-Animation.md :: unknown (anchored: 2/9 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-272-ColorPicker-Structural-Contract-and-Invariants.md :: unknown (no src identifier anchor; 48 identifiers)
SPEC-HAL-273-TimePicker-Structural-Contract-and-Invariants.md :: unknown (anchored: 1/45 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-276-MultiSelect-Structural-Contract-and-Invariants.md :: unknown (no src identifier anchor; 58 identifiers)
SPEC-HAL-278-Track-Widget-Display-Styles.md :: unknown (no src identifier anchor; 4 identifiers)
SPEC-HAL-284-Infinite-Canvas.md :: unknown (no src identifier anchor; 29 identifiers)
SPEC-HAL-285-Canvas-Item-Protocol.md :: unknown (no src identifier anchor; 18 identifiers)
SPEC-HAL-286-Node-Widget.md :: unknown (no src identifier anchor; 25 identifiers)
SPEC-HAL-287-Port-Model.md :: unknown (no src identifier anchor; 18 identifiers)
SPEC-HAL-288-Wire-Rendering.md :: unknown (no src identifier anchor; 18 identifiers)
SPEC-HAL-289-Connection-Interaction.md :: unknown (no src identifier anchor; 20 identifiers)
SPEC-HAL-290-Node-Selection-and-Multi-Select.md :: unknown (no src identifier anchor; 24 identifiers)
SPEC-HAL-291-Node-Search-Quick-Add.md :: unknown (no src identifier anchor; 25 identifiers)
SPEC-HAL-292-Frame-and-Comment-Group.md :: unknown (no src identifier anchor; 25 identifiers)
SPEC-HAL-293-Node-Graph-Model.md :: unknown (no src identifier anchor; 25 identifiers)
SPEC-HAL-294-Node-Flow-Editor.md :: unknown (no src identifier anchor; 15 identifiers)
SPEC-HAL-295-Custom-Render-Pass.md :: implemented — deferred texture registrations drained pre-compile (:11334-11337)
SPEC-HAL-299-Plot-Price-Levels.md :: unknown (no src identifier anchor; 14 identifiers)
SPEC-HAL-309-Documentation-System.md :: implemented — the docs corpus itself (20 registered files; INV-309-0..8 held; audits)
SPEC-HAL-313-Tabular-Row-Expansion.md :: unknown (anchored: 11/15 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md :: unknown (anchored: 16/58 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-328A-Category-K-Amendment.md :: unknown (anchored: 16/17 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md :: unknown (anchored: 27/40 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-345-ListView-TreeView-Performance-Diagnostic-and-Remediation.md :: unknown (no src identifier anchor; 6 identifiers)
SPEC-HAL-347-ListView-Focused-Row-Observation.md :: implemented — tabular §4 INV-347-PRESENTATION-1 + proof test PASS at pin (listview_dynamic_invalidation.rs:809)
SPEC-HAL-348-Optional-Tabular-Header-Band.md :: unknown (no src identifier anchor; 6 identifiers)
SPEC-HAL-349-SectionHeader-Emphasis.md :: unknown (no src identifier anchor; 6 identifiers)
SPEC-HAL-350-Readout-Typography.md :: unknown (no src identifier anchor; 6 identifiers)
SPEC-HAL-351-Section-Surface-Family.md :: unknown (no src identifier anchor; 12 identifiers)
SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md :: unknown (anchored: 2/61 identifiers cited in production src; not semantically verified in this census)
SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md :: unknown (no src identifier anchor; 20 identifiers)
SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md :: implemented (scope per own §9) — runtime/data guides; 8/8 retained_value_updates PASS at pin
SPEC-PM-000-Pathology-and-Mistake-Prevention-Series.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-PM-001-Virtualization-Identity-and-Invisible-Selection-Failure.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-PM-002-Coordinate-Space-Confusion-in-Scroll-Containers.md :: unknown (no src identifier anchor; 3 identifiers)
SPEC-PM-003-Post-Reconciliation-Behavioral-Test-Debt.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-PM-004-Geometry-Authoring-Space-Contract-Drift.md :: unknown (no src identifier anchor; 3 identifiers)
SPEC-PM-005-ScrollArea-Flex-Constraint-Feedback-Oscillation.md :: unknown (anchored: 1/1 identifiers cited in production src; not semantically verified in this census)
SPEC-PM-006-Rendering-Pre-Flight-Checklist.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-PM-009-Dual-Source-Geometry-Drift.md :: unknown (no src identifier anchor; 3 identifiers)
SPEC-PM-010-Incremental-Cache-Fragility.md :: unknown (no src identifier anchor; 3 identifiers)
SPEC-PM-011-Overlay-Text-Rendering-Pipeline-Mismatch.md :: unknown (no src identifier anchor; 2 identifiers)
SPEC-PM-013-TextLayoutCache-Default-Font-Size-Mismatch.md :: unknown (no src identifier anchor; 2 identifiers)
SPEC-PM-014-Composite-Widget-Embedded-Field-Management.md :: unknown (no src identifier anchor; 3 identifiers)
SPEC-PM-015-Hit-Area-Inflation-in-Stretched-Containers.md :: unknown (no src identifier anchor; 1 identifiers)
SPEC-PM-016-Paint-Phase-Cell-Content-Resolution.md :: unknown (no src identifier anchor; 4 identifiers)
SPEC-R-001-Clip-Stack-Rework.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-R-003-GPU-Path-Rendering-Primer.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-R-004-GPU-Path-Renderer.md :: unknown (no src identifier anchor; 0 identifiers)
SPEC-R-020-GPU-Scissoring-Layered-Rect-Clips-and-Stencilless-Clip-Regions.md :: unknown (anchored: 2/4 identifiers cited in production src; not semantically verified in this census)
SPEC-R-021-RoundedRect-Pipeline-Contract.md :: unknown (no src identifier anchor; 0 identifiers)
```

## 6. Per-SPEC Inventory (452 blocks, filename-sorted)

### SPEC-HAL-000-Glossary-Naming-Principles

- path: `docs/specs/SPEC-HAL-000-Glossary-Naming-Principles.md`
- title: SPEC-HAL-000: Halcyon — Glossary, Naming Conventions & Design Principles
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Establish unified terminology, naming conventions, and core design principles for the entire Halcyon codebase.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-001-Core-Architecture

- path: `docs/specs/SPEC-HAL-001-Core-Architecture.md`
- title: SPEC-HAL-001: Core Architecture
- status (verbatim): `**Status:** Foundational`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 73

### SPEC-HAL-002-Constitution-and-Architectural-Invariants

- path: `docs/specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md`
- title: SPEC-HAL-002: Halcyon Constitution & Architectural Invariants
- status (verbatim): `**Status:** Foundational (Immutable except for explicit amendments)`
- header fields (verbatim):
    - `**Supersedes:** SPEC-HAL-002 (Trading Requirements)`
- named invariants (4): INV-SOV-ADVISORY-SIGNALS INV-SOV-NO-OS-FALLBACK INV-SOV-OS-TRANSPORT-ONLY INV-SOV-SEMANTIC-OWNERSHIP
- named forbidden behaviors (2): FORBID-SOV-AUTHORITY-BLEED FORBID-SOV-IMPLICIT-SEMANTICS
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 79,85,106,112,129,137,141,149,155,169,332,347,349,350,504,511

### SPEC-HAL-002A-Constitution-Amendment-Guidelines

- path: `docs/specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md`
- title: SPEC-HAL-002A: Constitution Amendment Guidelines
- status (verbatim): `**Status:** Permanent Appendix to SPEC-HAL-002`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution & Architectural Invariants)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-003-Project-Structure

- path: `docs/specs/SPEC-HAL-003-Project-Structure.md`
- title: 1. Repository Layout
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** Repo layout, core modules, and crate structure for Halcyon.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-004-WGPU-Winit-Integration

- path: `docs/specs/SPEC-HAL-004-WGPU-Winit-Integration.md`
- title: SPEC-HAL-004: Halcyon — WGPU & Winit Integration (Render Loop, Platform Layer, Frame Timing)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Platform layer, GPU setup, main UI loop, frame pacing, winit event translation, surface/adapter/device creation, and the pipeline by which Halcyon takes a `Scene` and pushes it to the GPU.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-005-Scene-Graph

- path: `docs/specs/SPEC-HAL-005-Scene-Graph.md`
- title: SPEC-HAL-005: Halcyon — Scene Graph 2.0 (Batching, Layers, Z-Order, Clipping, Render-Ready Nodes)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** The final, production-grade scene graph model that Halcyon widgets output before GPU rendering.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-006-Text-Font-System

- path: `docs/specs/SPEC-HAL-006-Text-Font-System.md`
- title: 1. Purpose
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-001/002/003/004/005`
    - `**Scope:** Fonts, text layout, text primitives, caching, and integration with Scene/Theme.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-007-State-Model

- path: `docs/specs/SPEC-HAL-007-State-Model.md`
- title: SPEC-HAL-007: Halcyon State Model, Data Wiring, and View-Model Discipline
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** State architecture, data flow, mutation rules, view building rules, widget state persistence, wiring patterns.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-008-Layout-Engine

- path: `docs/specs/SPEC-HAL-008-Layout-Engine.md`
- title: 1. Goals
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Layout model, layout pass, `Row` / `Column` containers, alignment/spacing, and performance constraints.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-009-Event-Routing-HitTesting

- path: `docs/specs/SPEC-HAL-009-Event-Routing-HitTesting.md`
- title: 1. Goals
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Event model, coordinate spaces, hit-testing, capture/target/bubble routing, focus, and trading-grade pointer handling.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-010-Widget-System

- path: `docs/specs/SPEC-HAL-010-Widget-System.md`
- title: 1. Purpose
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Widget identity, tree structure, composition patterns, lifecycle, and how all of this ties into layout, events, and scene building.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-011-Tier1-Widgets

- path: `docs/specs/SPEC-HAL-011-Tier1-Widgets.md`
- title: SPEC-HAL-011 — Tier-1 Widgets
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-012-Theming

- path: `docs/specs/SPEC-HAL-012-Theming.md`
- title: 1. Why Theming 2.0 is Critical
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** The full skinning system for Halcyon: themes, component styles, shadows, interaction states, animations, and runtime theme switching.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-013-TextField

- path: `docs/specs/SPEC-HAL-013-TextField.md`
- title: 1. Why TextField Is Hard
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** The *complete* design for Halcyon’s TextField — the most complex standard widget.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-014-Advanced-Input

- path: `docs/specs/SPEC-HAL-014-Advanced-Input.md`
- title: 1. Why This SPEC Exists
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Defines advanced input semantics required for trading-grade components: charts, DOM/ladder, blotters, selection tools, price-level interactions, rubber-band tools, and extremely high-frequency pointer events.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-015-Caching-Diffing

- path: `docs/specs/SPEC-HAL-015-Caching-Diffing.md`
- title: 1. Goal
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Scene graph diffing, dirty-region tracking, GPU resource reuse, partial repaints.`
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-016-Docking-System

- path: `docs/specs/SPEC-HAL-016-Docking-System.md`
- title: 1. Goal
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Floating windows, dock layout, splitters, tabs, persistence.`
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-017-Babylon-Integration

- path: `docs/specs/SPEC-HAL-017-Babylon-Integration.md`
- title: 1. Objective
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** How the existing Babylon charting engine plugs into Halcyon (widget, scene, GPU, input).`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-018-App-Framework

- path: `docs/specs/SPEC-HAL-018-App-Framework.md`
- title: 1. Purpose
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** High-level application structure for Halcyon: screen stack, routing, dialogs, global shortcuts, persistent context.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-019-Clipboard-DragDrop

- path: `docs/specs/SPEC-HAL-019-Clipboard-DragDrop.md`
- title: 1. Purpose
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** System clipboard, copy/paste, OS cursor control, drag & drop (internal + external), and integration with winit/OS.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-020-Action-System

- path: `docs/specs/SPEC-HAL-020-Action-System.md`
- title: SPEC-HAL-020: Action System and Contextual Command Routing
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Engine input & command routing`
    - `**Scope:** All widgets, screens, overlays, and applications`
    - `**Depends on:** SPEC-HAL-018, SPEC-HAL-127, SPEC-HAL-128, SPEC-HAL-135, SPEC-HAL-136`
- named invariants (19): INV-ACT-BIND-1 INV-ACT-BIND-2 INV-ACT-CTX-1 INV-ACT-CTX-2 INV-ACT-ESC-1 INV-ACT-ESC-2 INV-ACT-ESC-3 INV-ACT-ID-1 INV-ACT-ID-2 INV-ACT-ID-3 INV-ACT-OWN-1 INV-ACT-OWN-2 INV-ACT-PERF-1 INV-ACT-PERF-2 INV-ACT-ROUTE-1 INV-ACT-ROUTE-2 INV-ACT-ROUTE-3 INV-ACT-TXN-1 INV-ACT-TXN-2
- named forbidden behaviors (3): FORBID-ACT-DIRECT-KEY-HANDLING FORBID-ACT-GLOBAL-ESC FORBID-ACT-IMPLICIT-COMMIT
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 63,66,69,83,122,125,134,159,162,178,181,188,191,198,201,204

### SPEC-HAL-020A-Action-System-Core-Model-and-Invariants

- path: `docs/specs/SPEC-HAL-020A-Action-System-Core-Model-and-Invariants.md`
- title: SPEC-HAL-020A: Action System Core Model and Invariants
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Core interaction model (engine + widgets)`
    - `**Scope:** Action identity, definition, exposure, core state, invariants (NO dispatch, NO bindings, NO OS)`
    - `**Depends on:** SPEC-HAL-038 (focus/input routing baseline), SPEC-HAL-127/137 (overlay boundaries, where relevant)`
- named invariants (24): INV-ACT-API-1 INV-ACT-API-2 INV-ACT-DEF-1 INV-ACT-DEF-2 INV-ACT-EXP-1 INV-ACT-EXP-2 INV-ACT-EXP-3 INV-ACT-ID-1 INV-ACT-ID-2 INV-ACT-ID-3 INV-ACT-ID-4 INV-ACT-PARAM-1 INV-ACT-PARAM-2 INV-ACT-PERF-1 INV-ACT-PERF-2 INV-ACT-PERF-3 INV-ACT-PROV-1 INV-ACT-PROV-2 INV-ACT-SEP-1 INV-ACT-SEP-2 INV-ACT-SEP-3 INV-ACT-STATE-1 INV-ACT-STATE-2 INV-ACT-STATE-3
- named forbidden behaviors (3): FORBID-ACT-CAPTURE-CLOSURE FORBID-ACT-EPHEMERAL-ID FORBID-ACT-IMPLICIT-EXEC
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 68,71,74,77,96,99,104,122,125,128,147,150,155,158,167,170,173,180,183,193,199,231,234

### SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract

- path: `docs/specs/SPEC-HAL-020B-Contextual-Action-Resolution-and-Dispatch-Contract.md`
- title: SPEC-HAL-020B: Contextual Action Resolution and Dispatch Contract
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Engine coordination (input → intent → action resolution)`
    - `**Scope:** Action resolution order, priority, dispatch rules, rejection semantics`
    - `**Depends on:** SPEC-HAL-020A (Action System Core Model), SPEC-HAL-038 (focus & input routing), SPEC-HAL-127 / SPEC-HAL-137 (overlay boundaries)`
- named invariants (23): INV-ACT-CAPTURE-1 INV-ACT-CAPTURE-2 INV-ACT-DBG-1 INV-ACT-DBG-2 INV-ACT-DISP-1 INV-ACT-DISP-2 INV-ACT-DISP-3 INV-ACT-FOCUS-1 INV-ACT-FOCUS-2 INV-ACT-KEYLESS-1 INV-ACT-KEYLESS-2 INV-ACT-OVL-1 INV-ACT-OVL-2 INV-ACT-OVL-3 INV-ACT-PERF-RES-1 INV-ACT-PERF-RES-2 INV-ACT-REJ-1 INV-ACT-REJ-2 INV-ACT-REJ-3 INV-ACT-RES-ORDER-1 INV-ACT-RES-ORDER-2 INV-ACT-UNH-1 INV-ACT-UNH-2
- named forbidden behaviors (4): FORBID-ACT-CROSS-OVERLAY FORBID-ACT-GLOBAL-FIRST FORBID-ACT-SPECIAL-KEYS FORBID-ACT-UNH-EXIT
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 58,61,68,74,81,87,90,103,106,118,121,124,152,155,158,167,170,177,187,193

### SPEC-HAL-020C-Action-Binding-and-Input-Mapping

- path: `docs/specs/SPEC-HAL-020C-Action-Binding-and-Input-Mapping.md`
- title: SPEC-HAL-020C: Action Binding and Input Mapping
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Input interpretation (device → action intent)`
    - `**Scope:** Key / pointer / gesture → ActionId mapping, binding tables, conflict rules`
    - `**Depends on:** SPEC-HAL-020A (Action Core Model), SPEC-HAL-020B (Resolution & Dispatch)`
- named invariants (21): INV-ACT-BIND-CONF-1 INV-ACT-BIND-CTX-1 INV-ACT-BIND-ERR-1 INV-ACT-BIND-ERR-2 INV-ACT-BIND-IN-1 INV-ACT-BIND-OUT-1 INV-ACT-BIND-PERF-1 INV-ACT-BIND-PERF-2 INV-ACT-BIND-PLAT-1 INV-ACT-BIND-PRI-1 INV-ACT-BIND-PRI-2 INV-ACT-BIND-REB-1 INV-ACT-BIND-REB-2 INV-ACT-BIND-REB-3 INV-ACT-BIND-SEP-1 INV-ACT-BIND-SEP-2 INV-ACT-BIND-SEP-3 INV-ACT-BIND-SEQ-1 INV-ACT-BIND-SEQ-2 INV-ACT-BIND-TBL-1 INV-ACT-BIND-TBL-2
- named forbidden behaviors (4): FORBID-ACT-BIND-CTX-LEAK FORBID-ACT-BIND-EXEC FORBID-ACT-BIND-MULTI FORBID-ACT-BIND-SPECIAL
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 32,35,53,99,117,126,145,148,161,168,171,174,190,200,207,217,220

### SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle

- path: `docs/specs/SPEC-HAL-020D-Action-Execution-and-Scope-Lifecycle.md`
- title: SPEC-HAL-020D: Action Execution and Scope Lifecycle
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Action execution (post-resolution)`
    - `**Scope:** Action invocation, scope ownership, lifecycle, cancellation, propagation`
    - `**Depends on:**`
- named invariants (26): INV-ACT-EXEC-BOUND-1 INV-ACT-EXEC-BOUND-2 INV-ACT-EXEC-BOUND-3 INV-ACT-EXEC-CANCEL-1 INV-ACT-EXEC-CANCEL-2 INV-ACT-EXEC-ERR-1 INV-ACT-EXEC-ERR-2 INV-ACT-EXEC-LIFE-1 INV-ACT-EXEC-LIFE-2 INV-ACT-EXEC-MODAL-1 INV-ACT-EXEC-MODAL-2 INV-ACT-EXEC-OBS-1 INV-ACT-EXEC-OBS-2 INV-ACT-EXEC-PERF-1 INV-ACT-EXEC-PERF-2 INV-ACT-EXEC-PROP-1 INV-ACT-EXEC-PROP-2 INV-ACT-EXEC-REENT-1 INV-ACT-EXEC-REENT-2 INV-ACT-EXEC-SCOPE-1 INV-ACT-EXEC-SCOPE-2 INV-ACT-EXEC-SCOPE-3 INV-ACT-EXEC-SEM-1 INV-ACT-EXEC-SEM-2 INV-ACT-EXEC-TGT-1 INV-ACT-EXEC-TGT-2
- named forbidden behaviors (5): FORBID-ACT-EXEC-BIND FORBID-ACT-EXEC-GLOBAL-LEAK FORBID-ACT-EXEC-IMPLICIT-CANCEL FORBID-ACT-EXEC-MULTI-HANDLED FORBID-ACT-EXEC-RESOLVE
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 35,38,41,60,82,96,112,115,124,127,130,145,154,157,164,167,174,177,184,187,194,204,207,210

### SPEC-HAL-021-Animations

- path: `docs/specs/SPEC-HAL-021-Animations.md`
- title: SPEC-HAL-021: Animations & Transitions Engine
- status (verbatim): `**Status:** Draft (Proposed rewrite)`
- header fields (verbatim):
    - `**Layer:** Core runtime utility (time-driven value interpolation)`
    - `**Scope:** Value interpolation, easing, transition helpers, screen transition layer integration`
    - `**Depends on:** SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-042, SPEC-HAL-043`
- named invariants (10): INV-1 INV-10 INV-2 INV-3 INV-4 INV-5 INV-6 INV-7 INV-8 INV-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 51,64,74,75,87,91,92,96,114,124,129,132,133,141

### SPEC-HAL-021A-Pressed-Visual-Phase

- path: `docs/specs/SPEC-HAL-021A-Pressed-Visual-Phase.md`
- title: SPEC-HAL-021-A: Pressed Visual Phase (Button Only)
- status (verbatim): `**Status:** Draft / Binding Amendment`
- header fields (verbatim):
    - `**Scope:** Visual feedback only`
- named invariants (5): INV-1 INV-2 INV-3 INV-4 INV-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-022-Settings-Persistence

- path: `docs/specs/SPEC-HAL-022-Settings-Persistence.md`
- title: 1. Philosophy
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** App settings, UI layout persistence, widget configuration storage, profile system, JSON/TOML schema, autosave/restore.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-023-Accessibility-i18n

- path: `docs/specs/SPEC-HAL-023-Accessibility-i18n.md`
- title: 1. Philosophy
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Accessibility tree, keyboard-only operability, localization hooks, text measurement for multi-locale UI, optional but structured.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-024-Coordinate-Model

- path: `docs/specs/SPEC-HAL-024-Coordinate-Model.md`
- title: SPEC-HAL-024 — Coordinate Model (Authoritative)
- status (verbatim): `**Status:** Stable`
- header fields (verbatim):
    - `**Supersedes:** All coordinate-related content in SPEC-HAL-001…011`
    - `**Enforced by:** Claude Code, Halcyon Core`
    - `**Scope:** Layout → Paint → Scene → Renderer → Events → Hit-Test`
- named invariants (4): INV-COORD-SCROLL-1 INV-COORD-SCROLL-2 INV-COORD-SCROLL-3 INV-SA-GEOM-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 59,80,161,162,182,184,186,488,624,634,651

### SPEC-HAL-025-Multi-line-Text-Layout

- path: `docs/specs/SPEC-HAL-025-Multi-line-Text-Layout.md`
- title: SPEC-HAL-025 — Multi-line Text Layout (TextBlock)
- status (verbatim): `(NO STATUS LINE FOUND)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-026-Dirty-Flag-Layout-Invalidation

- path: `docs/specs/SPEC-HAL-026-Dirty-Flag-Layout-Invalidation.md`
- title: SPEC-HAL-026: Dirty Flag System & Layout Invalidation Model
- status (verbatim): `**Status:** Final`
- header fields (verbatim):
    - `**Scope:** Core Layout System`
    - `**Extended by:** SPEC-HAL-354, which separates paint-only invalidation from layout-and-paint invalidation and forbids using layout dirtiness as a generic value-refresh signal.`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-027-SceneGraph-Batching

- path: `docs/specs/SPEC-HAL-027-SceneGraph-Batching.md`
- title: SPEC-HAL-027: Scene Graph Batching & Draw-Call Minimization
- status (verbatim): `**Status:** Partially Implemented`
- header fields (verbatim):
    - `**Scope:** Rendering / Scene Graph`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-028-Modular-Shader-Pipelines

- path: `docs/specs/SPEC-HAL-028-Modular-Shader-Pipelines.md`
- title: SPEC-HAL-028: Modular Shader Pipelines
- status (verbatim): `**Status:** Design – Not Implemented`
- header fields (verbatim):
    - `**Scope:** Renderer Architecture`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-029-Glyph-Atlas-Cache

- path: `docs/specs/SPEC-HAL-029-Glyph-Atlas-Cache.md`
- title: SPEC-HAL-029: Glyph Atlas Cache
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** Text Rendering, GPU Optimization`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 223

### SPEC-HAL-030-Presentation-Policy-and-Swapchain-Semantics

- path: `docs/specs/SPEC-HAL-030-Presentation-Policy-and-Swapchain-Semantics.md`
- title: SPEC-HAL-030: Presentation Policy & Swapchain Semantics
- status (verbatim): `**Status:** Design — Partially Implemented`
- header fields (verbatim):
    - `**Scope:** Rendering Backend, Swapchain Configuration, Platform Presentation`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-031-Reactive-Signals

- path: `docs/specs/SPEC-HAL-031-Reactive-Signals.md`
- title: SPEC-HAL-031: Reactive Signals Layer
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** State Model, Dirty Invalidation, Widget API`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-032-Hit-Test-Acceleration

- path: `docs/specs/SPEC-HAL-032-Hit-Test-Acceleration.md`
- title: SPEC-HAL-032: Hit-Test Acceleration
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Core / Event Routing / WidgetTree`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-033-Input-Fusion-Layer

- path: `docs/specs/SPEC-HAL-033-Input-Fusion-Layer.md`
- title: SPEC-HAL-033: Input Fusion Layer
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (1): INV-RESIZE-SIGNAL-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 635,639

### SPEC-HAL-034-GPU-Text-Path-Merging

- path: `docs/specs/SPEC-HAL-034-GPU-Text-Path-Merging.md`
- title: SPEC-HAL-034: GPU Text Path Merging
- status (verbatim): `**Status:** Design – Not Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-035-Widget-Diff-Optimizer

- path: `docs/specs/SPEC-HAL-035-Widget-Diff-Optimizer.md`
- title: SPEC-HAL-035: Widget Diff Optimizer
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-036-Input-Coalescing

- path: `docs/specs/SPEC-HAL-036-Input-Coalescing.md`
- title: SPEC-HAL-036 — High-Frequency Input Coalescing (Pointer & Scroll Events)
- status (verbatim): `**Status:** Draft`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-037-Widget-Identity-Lifecycle

- path: `docs/specs/SPEC-HAL-037-Widget-Identity-Lifecycle.md`
- title: SPEC-HAL-037 — Persistent Widget Identity & Lifecycle Model
- status (verbatim): `**Status:** Draft`
- named invariants (7): INV-LIFECYCLE-DIRTY-1 INV-LIFECYCLE-DIRTY-F1 INV-LIFECYCLE-DIRTY-F2 INV-LIFECYCLE-DIRTY-F3 INV-LIFECYCLE-EPOCH-1 INV-LIFECYCLE-EPOCH-2 INV-LIFECYCLE-EPOCH-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 423,429,448,449,462,481

### SPEC-HAL-038-Focus-Model-Input-Routing

- path: `docs/specs/SPEC-HAL-038-Focus-Model-Input-Routing.md`
- title: SPEC-HAL-038 — Focus Model & Input Routing Hierarchy
- status (verbatim): `**Status:** Implemented / Locked`
- named invariants (16): INV-CLICK-NO-FOCUS-REPOSITION INV-FOCUS-AUTO-REVEAL-SCOPE INV-FOCUS-COORDSPACE INV-FOCUS-ENTRY-SCROLL-NEUTRALITY INV-FOCUS-NO-IMPLICIT-CAPTURE INV-FOCUS-NO-SCROLL-IF-VISIBLE INV-FOCUS-STRUCTURAL-1 INV-FOCUS-VIEWPORT-ENTRY INV-FOCUS-VISUAL-1 INV-FOCUS-VISUAL-2 INV-FOCUS-VISUAL-3 INV-INTERACTION-STATE-1 INV-INTERACTION-STATE-2 INV-INTERACTION-STATE-3 INV-INTERACTION-STATE-4 INV-INTERACTION-STATE-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 607,623,650,662,675,688,701,726,777,784,808,838,845,854,869,872,875

### SPEC-HAL-039-Scene-Diff-Compression

- path: `docs/specs/SPEC-HAL-039-Scene-Diff-Compression.md`
- title: SPEC-HAL-039: Scene Diff Compression (GPU Partial Updates)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Renderer 2.0 (`src/renderer/*`)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-040-GPU-Resource-Lifetime-Management

- path: `docs/specs/SPEC-HAL-040-GPU-Resource-Lifetime-Management.md`
- title: SPEC-HAL-040 — GPU Resource Lifetime Management
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** Renderer, GPU memory, WGPU internals`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-041-Unified-Timing-Animation-Clock

- path: `docs/specs/SPEC-HAL-041-Unified-Timing-Animation-Clock.md`
- title: SPEC-HAL-041 — Unified Timing / Animation Clock
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Timing, Input, Animation, Frame Pacing`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-042-Frame-Loop-and-Engine-Ticker

- path: `docs/specs/SPEC-HAL-042-Frame-Loop-and-Engine-Ticker.md`
- title: SPEC-HAL-042: Frame Loop & Engine Ticker
- status (verbatim): `Status: Implemented`
- header fields (verbatim):
    - `Depends on: SPEC-HAL-032 (Hit-Test Acceleration), SPEC-HAL-033 (Input Fusion Layer), SPEC-HAL-036 (Input Coalescing)`
    - `Extended by: SPEC-HAL-354 for cadence-neutral data invalidation, no-op clean phases, retained scene fragments, and proportional renderer preparation`
- named invariants (8): INV-FIRST-LAYOUT-MANDATORY INV-LAYOUT-SKIP-GUARDED INV-PAINT-NO-DATA-DERIVATION INV-PAINT-REQUIRES-LAYOUT-EPOCH INV-PIPELINE-DIRTY INV-PIPELINE-ORDER INV-PIPELINE-POST-SYNC INV-PIPELINE-PRE-SYNC
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 641,680,683

### SPEC-HAL-043-Frame-Timers-Throttling-Idle

- path: `docs/specs/SPEC-HAL-043-Frame-Timers-Throttling-Idle.md`
- title: SPEC-HAL-043: Frame Timers, Throttling & Idle Frames
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-042 (Frame Loop & Engine Ticker)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-044-Dedicated-UI-Thread

- path: `docs/specs/SPEC-HAL-044-Dedicated-UI-Thread.md`
- title: SPEC-HAL-044: Dedicated UI Thread & Engine Isolation
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-045-GPU-Triple-Buffer-Scene-Streaming

- path: `docs/specs/SPEC-HAL-045-GPU-Triple-Buffer-Scene-Streaming.md`
- title: SPEC-HAL-045: GPU Triple-Buffer Scene Streaming
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-046-High-Frequency-Scheduler

- path: `docs/specs/SPEC-HAL-046-High-Frequency-Scheduler.md`
- title: SPEC-HAL-046: Unified High-Frequency Scheduler (Charts, Animations, Low-Latency Systems)
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 102,145,146,244

### SPEC-HAL-047-Native-Text-Backends

- path: `docs/specs/SPEC-HAL-047-Native-Text-Backends.md`
- title: SPEC-HAL-047: Native Text Rendering Backends
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on: SPEC-HAL-006 (Text & Font System), SPEC-HAL-001 (Core Architecture), Renderer SPECs (040–041)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-048-Text-Layout-Engine

- path: `docs/specs/SPEC-HAL-048-Text-Layout-Engine.md`
- title: SPEC-HAL-048: Paragraph & Text Layout Engine
- status (verbatim): `Status: Implemented`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-049-Font-Collections-and-Fallback

- path: `docs/specs/SPEC-HAL-049-Font-Collections-and-Fallback.md`
- title: SPEC-HAL-049: Font Collections, Fallback Rules & Font Resolution
- status (verbatim): `Status: Implemented`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-050-HarfBuzz-Shaping-Integration

- path: `docs/specs/SPEC-HAL-050-HarfBuzz-Shaping-Integration.md`
- title: SPEC-HAL-050: Unified Text Shaping Architecture
- status (verbatim): `Status: Implemented`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-051-Font-Loading-and-Asset-Management

- path: `docs/specs/SPEC-HAL-051-Font-Loading-and-Asset-Management.md`
- title: SPEC-HAL-051: Font Loading, Runtime Injection & Font Asset Management
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-052-Interactive-Text-Editing-Model

- path: `docs/specs/SPEC-HAL-052-Interactive-Text-Editing-Model.md`
- title: SPEC-HAL-052: Interactive Text Editing Model
- status (verbatim): `Status: Implemented`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-053-IME-Composition

- path: `docs/specs/SPEC-HAL-053-IME-Composition.md`
- title: SPEC-HAL-053: IME Composition Model
- status (verbatim): `Status: Design – Not Implemented`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 85

### SPEC-HAL-054-TextField-Architecture

- path: `docs/specs/SPEC-HAL-054-TextField-Architecture.md`
- title: SPEC-HAL-054: TextField Architecture & Editable Paragraph Node
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-055-Undo-Redo-for-Text

- path: `docs/specs/SPEC-HAL-055-Undo-Redo-for-Text.md`
- title: SPEC-HAL-055: Undo/Redo System for Text Editing
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-056-Clipboard-Integration-for-Text

- path: `docs/specs/SPEC-HAL-056-Clipboard-Integration-for-Text.md`
- title: SPEC-HAL-056: Clipboard Integration for Text Editing
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-057-SecureEntry-and-PasswordField

- path: `docs/specs/SPEC-HAL-057-SecureEntry-and-PasswordField.md`
- title: SPEC-HAL-057: SecureEntry (PasswordField) Mode
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 238

### SPEC-HAL-058-Word-Navigation-and-Edit-Commands

- path: `docs/specs/SPEC-HAL-058-Word-Navigation-and-Edit-Commands.md`
- title: SPEC-HAL-058: Word Navigation, Word Deletion & Granular Text Commands
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 80

### SPEC-HAL-059-Virtual-Keyboard-and-Touch-Editing

- path: `docs/specs/SPEC-HAL-059-Virtual-Keyboard-and-Touch-Editing.md`
- title: SPEC-HAL-059: Virtual Keyboard & Touch Text Editing Model
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-060-RichTextField

- path: `docs/specs/SPEC-HAL-060-RichTextField.md`
- title: SPEC-HAL-060: RichTextField — Multi-Span Editable Text With Inline Styling
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-061-Rich-Clipboard-Serialization

- path: `docs/specs/SPEC-HAL-061-Rich-Clipboard-Serialization.md`
- title: SPEC-HAL-061: Rich Clipboard Serialization & Styled Copy/Paste
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-062-Inline-Widgets-in-Text

- path: `docs/specs/SPEC-HAL-062-Inline-Widgets-in-Text.md`
- title: SPEC-HAL-062: Inline Widgets in RichText — Embedded Elements, Chips, Icons, Images, UI Nodes Inside Text
- status (verbatim): `Status: Draft`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-063-Image-Loading-and-Caching

- path: `docs/specs/SPEC-HAL-063-Image-Loading-and-Caching.md`
- title: SPEC-HAL-063: Image Loading, Caching & Async Raster Assets
- status (verbatim): `Status: Design – Not Implemented`
- header fields (verbatim):
    - `Depends on:`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-064-MacOS-Subpixel-Text-Renderer

- path: `docs/specs/SPEC-HAL-064-MacOS-Subpixel-Text-Renderer.md`
- title: SPEC-HAL-064 — macOS Subpixel Text Renderer (Complete)
- status (verbatim): `**Status:** Design – Not Implemented`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-065-Complex-Text-Shaping

- path: `docs/specs/SPEC-HAL-065-Complex-Text-Shaping.md`
- title: SPEC-HAL-065 — Complex Text Shaping (rustybuzz Integration)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-066-Unified-Glyph-Raster-Pipeline

- path: `docs/specs/SPEC-HAL-066-Unified-Glyph-Raster-Pipeline.md`
- title: SPEC-HAL-066 — Unified Glyph Raster Pipeline (CPU Raster → GPU Atlas → Text Quads)
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 34,194,222,228,266,268,276,288,294,309

### SPEC-HAL-067-Subpixel-and-SDF-Text-Rendering-v2

- path: `docs/specs/SPEC-HAL-067-Subpixel-and-SDF-Text-Rendering-v2.md`
- title: SPEC-HAL-067 — Subpixel & SDF Text Rendering v2
- status (verbatim): `**Status:** Design – Not Implemented`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 131,132,133,143,155,190,194

### SPEC-HAL-068-Text-Compositing-Effects

- path: `docs/specs/SPEC-HAL-068-Text-Compositing-Effects.md`
- title: SPEC-HAL-068 — Text Compositing Effects (Shadows, Outlines, Glows)
- status (verbatim): `**Status:** Design – Not Implemented`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-069-Animated-Text-Effects

- path: `docs/specs/SPEC-HAL-069-Animated-Text-Effects.md`
- title: SPEC-HAL-069 — Animated Text Effects (Shadows, Outlines, Glows, Pulses)
- status (verbatim): `**Status:** Design – Not Implemented`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 30,36,40,46,245

### SPEC-HAL-070-Halcyon-Timeline-Animation-System

- path: `docs/specs/SPEC-HAL-070-Halcyon-Timeline-Animation-System.md`
- title: SPEC-HAL-070 — Halcyon Timeline Animation System (Keyframes, Curves, Graphs)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-071-Declarative-Animation-Language-and-State-Machine-DSL

- path: `docs/specs/SPEC-HAL-071-Declarative-Animation-Language-and-State-Machine-DSL.md`
- title: SPEC-HAL-071 — Declarative Animation Language & State Machine DSL
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-072-Declarative-Widget-Style-System

- path: `docs/specs/SPEC-HAL-072-Declarative-Widget-Style-System.md`
- title: SPEC-HAL-072 — Declarative Widget Style System (Halcyon StyleSheets v1)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-073-Composition-and-Nesting-Model

- path: `docs/specs/SPEC-HAL-073-Composition-and-Nesting-Model.md`
- title: SPEC-HAL-073 — Composition & Nesting Model for Declarative Styles (Variant Trees v1)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-074-Style-Runtime-Engine

- path: `docs/specs/SPEC-HAL-074-Style-Runtime-Engine.md`
- title: SPEC-HAL-074 — Style Runtime Engine (Cascade Resolver, Live Updates, Dirty Propagation)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-075-Style-Property-Indexing-and-SIMD-Merge-Engine

- path: `docs/specs/SPEC-HAL-075-Style-Property-Indexing-and-SIMD-Merge-Engine.md`
- title: SPEC-HAL-075 — Style Property Indexing & SIMD Merge Engine
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-076-StyleCache-v2

- path: `docs/specs/SPEC-HAL-076-StyleCache-v2.md`
- title: SPEC-HAL-076 — StyleCache v2 (Hot-Path Caching for Layout & Paint)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-077-Style-Animations-v1

- path: `docs/specs/SPEC-HAL-077-Style-Animations-v1.md`
- title: SPEC-HAL-077 — Style Animations v1 (Time-Driven Dynamic Style Layers)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-078-Layout-Transitions-v1

- path: `docs/specs/SPEC-HAL-078-Layout-Transitions-v1.md`
- title: SPEC-HAL-078 — Layout Transitions v1
- status (verbatim): `**Status:** Implemented / Binding`
- header fields (verbatim):
    - `**Layer:** Core / Layout / Transition`
    - `**Scope:** Engine-level geometry transitions only`
- named invariants (13): INV-1 INV-10 INV-11 INV-12 INV-13 INV-2 INV-3 INV-4 INV-5 INV-6 INV-7 INV-8 INV-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate

- path: `docs/specs/SPEC-HAL-078A-Layout-Transition-Authorization-and-Policy-Gate.md`
- title: SPEC-HAL-078A: Layout Transition Authorization & Policy Gate (v1)
- status (verbatim): `**Status:** Implemented / Binding`
- header fields (verbatim):
    - `**Layer:** Layout → Animation Boundary`
    - `**Depends on:** SPEC-HAL-078`
    - `**Scope:** Engine-level authorization only`
- named invariants (7): INV-1 INV-2 INV-3 INV-4 INV-5 INV-6 INV-7
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-078B-Layout-Transition-Authorization-and-Conflict-Law

- path: `docs/specs/SPEC-HAL-078B-Layout-Transition-Authorization-and-Conflict-Law.md`
- title: SPEC-HAL-078B: Layout Transition Authorization and Conflict Law
- status (verbatim): `**Status:** Implemented / Binding`
- header fields (verbatim):
    - `**Layer:** Layout → Animation → Rendering Boundary`
    - `**Depends on:** SPEC-HAL-078, SPEC-HAL-078A`
    - `**Scope:** Engine-level conflict resolution and legality rules`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-079-Unified-Event-Flow-v3

- path: `docs/specs/SPEC-HAL-079-Unified-Event-Flow-v3.md`
- title: SPEC-HAL-079 — Unified Event Flow v3 (Predictable Pointer & Gesture System)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-080-The-Halcyon-Interaction-Engine

- path: `docs/specs/SPEC-HAL-080-The-Halcyon-Interaction-Engine.md`
- title: SPEC-HAL-080 — The Halcyon Interaction Engine (HIE v1)
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-081-The-Halcyon-Compositor-v1

- path: `docs/specs/SPEC-HAL-081-The-Halcyon-Compositor-v1.md`
- title: SPEC-HAL-081 — The Halcyon Compositor v1 (Surfaces, Layers, Overlays, Modal System)
- status (verbatim): `**Status:** DEPRECATED — Historical Reference Only`
- header fields (verbatim):
    - `**Superseded By:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening

- path: `docs/specs/SPEC-HAL-081A-Compositor-Enforcement-and-Invariant-Hardening.md`
- title: SPEC-HAL-081A — Compositor Enforcement and Invariant Hardening
- status (verbatim): `**Status:** CLOSED (Fully Implemented)`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-081 (Compositor v1)`
    - `**Scope:** Compositor / Overlay / Multi-Window Enforcement`
- named invariants (36): INV-COMP INV-COMP-N01 INV-COMP-N02 INV-COMP-N03 INV-COMP-N04 INV-COMP-N05 INV-COMP-N06 INV-COMP-N07 INV-COMP-N08 INV-COMP-N09 INV-COMP-N10 INV-COMP-N11 INV-COMP-N12 INV-COMP-P01 INV-COMP-P02 INV-COMP-P03 INV-COMP-P04 INV-COMP-P05 INV-COMP-P06 INV-COMP-P07 INV-MW-01 INV-MW-02 INV-MW-03 INV-MW-04 INV-MW-05 INV-OVERLAY INV-OVERLAY-01 INV-OVERLAY-02 INV-OVERLAY-03 INV-OVERLAY-04 INV-OVERLAY-05 INV-OVERLAY-06 INV-OVERLAY-07 INV-OVERLAY-08 INV-OVERLAY-09 INV-OVERLAY-10
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 37,41,42,43,44,45,46,47,48,49,50,51,52,82,84,86,87,106,110,140,180

### SPEC-HAL-081B-Multi-Surface-Compositor

- path: `docs/specs/SPEC-HAL-081B-Multi-Surface-Compositor.md`
- title: SPEC-HAL-081B: Multi-Surface Compositor
- status (verbatim): `**Status:** CLOSED (Fully Implemented)`
- header fields (verbatim):
    - `**Depends On:** SPEC-HAL-081A (closed)`
    - `**Scope clarification:**`
- named invariants (32): INV-COMP-N INV-COMP-N01 INV-COMP-N05 INV-COMP-N11 INV-COMP-P INV-COMP-P01 INV-COMP-P03 INV-COMP-P04 INV-LIFE INV-LIFE-07 INV-MW INV-OVERLAY INV-P2 INV-P2-001 INV-P2-002 INV-P2-003 INV-P2-004 INV-P2-005 INV-P2-006 INV-P2-007 INV-PROV INV-RENDER-SHARED-ATTACHMENT INV-RG-002 INV-ROUTE INV-RT-00 INV-RT-004 INV-RT-005 INV-SURF-ROLE INV-WIDGET INV-ZORD INV-ZORD-01 INV-ZORD-02
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 334

### SPEC-HAL-081C-Overlay-Surface-Integration

- path: `docs/specs/SPEC-HAL-081C-Overlay-Surface-Integration.md`
- title: SPEC-HAL-081C — Overlay Surface Integration
- status (verbatim): `**Status:** Compositor-Complete (upstream routing pending)`
- header fields (verbatim):
    - `**Extends:** SPEC-HAL-081A (Compositor Enforcement, frozen base)`
    - `**Scope:** Overlay Surface Contract (compositor-level only)`
    - `**Depends on:**`
- named invariants (41): INV-COMP-P03 INV-LIFE INV-LIFE-01 INV-LIFE-02 INV-LIFE-03 INV-LIFE-04 INV-LIFE-05 INV-LIFE-06 INV-LIFE-07 INV-PROV INV-PROV-01 INV-PROV-02 INV-PROV-03 INV-PROV-04 INV-PROV-05 INV-PROV-06 INV-PROV-07 INV-ROUTE INV-ROUTE-01 INV-ROUTE-02 INV-ROUTE-03 INV-SURF-ROLE INV-SURF-ROLE-01 INV-SURF-ROLE-02 INV-SURF-ROLE-03 INV-SURF-ROLE-04 INV-WIDGET INV-WIDGET-01 INV-WIDGET-02 INV-WIDGET-03 INV-WIDGET-04 INV-WIDGET-05 INV-WIDGET-06 INV-ZORD INV-ZORD-01 INV-ZORD-02 INV-ZORD-03 INV-ZORD-04 INV-ZORD-05 INV-ZORD-06 INV-ZORD-07
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 109,114,125,137,140,157,177,180,183,188,197,200,203,282

### SPEC-HAL-082-Multi-Window-Architecture

- path: `docs/specs/SPEC-HAL-082-Multi-Window-Architecture.md`
- title: SPEC-HAL-082 — Multi-Window Architecture (Halcyon Windowing v1)
- status (verbatim): `Status Note:`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-082A-Multi-Window-Architecture-Amendment

- path: `docs/specs/SPEC-HAL-082A-Multi-Window-Architecture-Amendment.md`
- title: SPEC-HAL-082A — Multi-Window Architecture Amendment
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-082 — Multi-Window Architecture`
    - `**Scope:** Authority, ownership, and sovereignty clarification`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 24,48,81,151

### SPEC-HAL-083-Unified-SceneGraph-Diff-Engine-v2

- path: `docs/specs/SPEC-HAL-083-Unified-SceneGraph-Diff-Engine-v2.md`
- title: SPEC-HAL-083 — Unified SceneGraph Diff Engine v2
- status (verbatim): `**Status:** Closed / Complete`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-083A-SceneCache-Dispatch-Mandatory-Wiring

- path: `docs/specs/SPEC-HAL-083A-SceneCache-Dispatch-Mandatory-Wiring.md`
- title: SPEC-HAL-083A — SceneCache Dispatch Mandatory Wiring
- status (verbatim): `(NO STATUS LINE FOUND)`
- named invariants (3): INV-083A-1 INV-083A-2 INV-083A-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 31,37,51,64

### SPEC-HAL-084-RenderGraph-v2

- path: `docs/specs/SPEC-HAL-084-RenderGraph-v2.md`
- title: SPEC-HAL-084 — RenderGraph v2 (GPU Pass Orchestration Law)
- status (verbatim): `**Status:** Binding — Phase Boundary Enforcement: COMPLETE`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (19): INV-COMP-NO-LIES INV-COMPILE-003 INV-RG INV-RG-001 INV-RG-002 INV-RG-003 INV-RG-004 INV-RG-005 INV-RG-006 INV-RG-007 INV-RG-008 INV-RG-009 INV-RG-010 INV-RG-011 INV-RG-012 INV-RG-013 INV-RG-014 INV-RG-015 INV-RG-016
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 116,217,232,274,275,276,277,293,346,427,584,604,605,606,607,611,612,613,617,618,619

### SPEC-HAL-085-Audit-2026-01

- path: `docs/specs/SPEC-HAL-085-Audit-2026-01.md`
- title: SPEC-HAL-085 Compliance Audit Report
- status (verbatim): `(NO STATUS LINE FOUND)`
- header fields (verbatim):
    - `**Scope:** Shader-level contracts only`
- named invariants (9): INV-SHADER-ALPHA-1 INV-SHADER-BIND-0 INV-SHADER-BIND-1 INV-SHADER-COORD-2 INV-SHADER-ENTRY-1 INV-SHADER-ENTRY-2 INV-SHADER-UBO-1 INV-SHADER-VERT-1 INV-SHADER-VERT-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 84,138

### SPEC-HAL-085-Halcyon-Shader-Suite-v1

- path: `docs/specs/SPEC-HAL-085-Halcyon-Shader-Suite-v1.md`
- title: SPEC-HAL-085 — Halcyon Shader Suite v1
- status (verbatim): `**Status: Historical. Superseded by SPEC-HAL-085A. Not binding.**`
- header fields (verbatim):
    - `**Layer:** Renderer / GPU Substrate`
- named invariants (24): INV-SHADER-ALPHA-1 INV-SHADER-ALPHA-2 INV-SHADER-ALPHA-3 INV-SHADER-BIND-0 INV-SHADER-BIND-1 INV-SHADER-CLIP-1 INV-SHADER-COLOR-1 INV-SHADER-COLOR-2 INV-SHADER-COORD-1 INV-SHADER-COORD-2 INV-SHADER-DBG-1 INV-SHADER-ENTRY-1 INV-SHADER-ENTRY-2 INV-SHADER-IMG-1 INV-SHADER-PHASE-1 INV-SHADER-PHASE-2 INV-SHADER-PHASE-3 INV-SHADER-RECT-1 INV-SHADER-RECT-2 INV-SHADER-TEXT-1 INV-SHADER-TEXT-2 INV-SHADER-UBO-1 INV-SHADER-VERT-1 INV-SHADER-VERT-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 107,110,127,145,177,228,234

### SPEC-HAL-085A-Shader-Suite-v2-Binding

- path: `docs/specs/SPEC-HAL-085A-Shader-Suite-v2-Binding.md`
- title: SPEC-HAL-085A — Halcyon Shader Suite v2 (Binding)
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Supersedes:** SPEC-HAL-085 (Historical)`
    - `**Scope:** Renderer / Shader Interface Contracts`
- named invariants (1): INV-IMG-ALPHA-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 55,81,111,137,160,177,193,217,238,263,294,301,309,331

### SPEC-HAL-086-Scroll-and-Viewport-System

- path: `docs/specs/SPEC-HAL-086-Scroll-and-Viewport-System.md`
- title: SPEC-HAL-086 — Scroll & Viewport System (Unified Scroll Model v1)
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 434,544,550

### SPEC-HAL-087-Widget-Identity-Model

- path: `docs/specs/SPEC-HAL-087-Widget-Identity-Model.md`
- title: SPEC-HAL-087: Widget Identity Model
- status (verbatim): `(NO STATUS LINE FOUND)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-088-Unified-Viewport-and-Overflow-Model

- path: `docs/specs/SPEC-HAL-088-Unified-Viewport-and-Overflow-Model.md`
- title: SPEC-HAL-088 — Unified Viewport, Overflow, and Scroll Boundary Model
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (2): INV-SCROLL-FINITE-MEASURE INV-SCROLL-TIGHT-CONSTRAINTS
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 427

### SPEC-HAL-089-Focus-Memory-Policy

- path: `docs/specs/SPEC-HAL-089-Focus-Memory-Policy.md`
- title: SPEC-HAL-089 — Focus Memory Policy
- status (verbatim): `Status: Implemented`
- header fields (verbatim):
    - `Depends on: SPEC-HAL-038 Focus Model`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-090-Logical-Grid-System-and-Compact-Layout-Rules

- path: `docs/specs/SPEC-HAL-090-Logical-Grid-System-and-Compact-Layout-Rules.md`
- title: SPEC-HAL-090 — Halcyon Logical Grid System & Compact Layout Rules
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (3): INV-ROOT-INSET-CONTENT INV-ROOT-INSET-CONTRACT INV-SCREENHOST-NO-INSET
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 219

### SPEC-HAL-091-Adaptive-Density-Modes

- path: `docs/specs/SPEC-HAL-091-Adaptive-Density-Modes.md`
- title: SPEC-HAL-091 — Adaptive Density Modes
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-092-Unified-Typography-Rules

- path: `docs/specs/SPEC-HAL-092-Unified-Typography-Rules.md`
- title: SPEC-HAL-092 — Unified Typography Rules for Halcyon UI
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (4): INV-TYPO-CTRL-1 INV-TYPO-CTRL-2 INV-TYPO-CTRL-3 INV-TYPO-CTRL-4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 130,131,156,160,184,199,203,333,342,346,350,354,401,463,480

### SPEC-HAL-092A-Optical-Baseline-Adjustment-Contract

- path: `docs/specs/SPEC-HAL-092A-Optical-Baseline-Adjustment-Contract.md`
- title: SPEC-HAL-092A — Optical Baseline Adjustment Contract
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Typography / Text Placement`
    - `**Amends:** SPEC-HAL-092 (Unified Typography Rules)`
    - `**Scope:** Cross-platform baseline placement correctness`
- named invariants (5): INV-TYPO-OPT-1 INV-TYPO-OPT-2 INV-TYPO-OPT-3 INV-TYPO-OPT-4 INV-TYPO-OPT-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 64,65,66,83,84,85,86,94,187

### SPEC-HAL-092B-Font-Roles-and-Semantic-Typography-Binding

- path: `docs/specs/SPEC-HAL-092B-Font-Roles-and-Semantic-Typography-Binding.md`
- title: SPEC-HAL-092B — Font Roles and Semantic Typography Authority
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Core Architecture / Typography Semantics`
- named invariants (5): INV-TYPO-ROLE-1 INV-TYPO-ROLE-2 INV-TYPO-ROLE-3 INV-TYPO-ROLE-4 INV-TYPO-ROLE-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 93,101,117,119,180,181

### SPEC-HAL-093-Visual-Appearance-and-Radii-System

- path: `docs/specs/SPEC-HAL-093-Visual-Appearance-and-Radii-System.md`
- title: SPEC-HAL-093 — Visual Appearance & Radii System
- status (verbatim): `**Status:** PROPOSED (Amended)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-093A-Interactive-Element-States-and-Micro-Feedback

- path: `docs/specs/SPEC-HAL-093A-Interactive-Element-States-and-Micro-Feedback.md`
- title: SPEC-HAL-093A — Interactive Element States & Micro-Feedback
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Extends:** SPEC-HAL-093 — Visual Appearance & Radii System`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-094-Component-Geometry-and-Layout-Rules

- path: `docs/specs/SPEC-HAL-094-Component-Geometry-and-Layout-Rules.md`
- title: SPEC-HAL-094 — Component Geometry & Layout Rules (Unified Edition)
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (2): INV-GEOM-CTRL-TEXT-1 INV-GEOM-CTRL-TEXT-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 126,128,133

### SPEC-HAL-095-Iconography-Rules-and-Pixel-Grid

- path: `docs/specs/SPEC-HAL-095-Iconography-Rules-and-Pixel-Grid.md`
- title: SPEC-HAL-095 — Iconography Rules & Pixel Grid Alignment
- status (verbatim): `**Status:** PROPOSED (§1–10 active; §11–12 superseded by SPEC-HAL-264 + SPEC-HAL-265)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-096-Color-System-and-Semantic-Palette

- path: `docs/specs/SPEC-HAL-096-Color-System-and-Semantic-Palette.md`
- title: SPEC-HAL-096 — Color System & Semantic Palette
- status (verbatim): `**Status:** PROPOSED (Amended)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 230

### SPEC-HAL-096A-Style-Primitives-and-Decoration-Stack

- path: `docs/specs/SPEC-HAL-096A-Style-Primitives-and-Decoration-Stack.md`
- title: SPEC-HAL-096A — Style Primitives & Decoration Stack
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Theme / Visual Semantics`
    - `**Depends on:** SPEC-HAL-096, SPEC-HAL-011`
    - `**Scope:** Specification only (NO implementation)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-096B-Geometry-Tokenization-and-Theme-Authority

- path: `docs/specs/SPEC-HAL-096B-Geometry-Tokenization-and-Theme-Authority.md`
- title: SPEC-HAL-096B — Geometry Tokenization, Literal Boundaries, and Theme Authority
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Core / Design System / Theme–Layout Boundary`
    - `**Supersedes:** None`
    - `**Depends on:**`
- named invariants (1): INV-GEOM-SYNC-PANEL
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 26,75,93,113,130,131,148,149,158,186,201,215,216,229,230

### SPEC-HAL-096C-Geometry-Token-Enforcement-and-Migration-Law

- path: `docs/specs/SPEC-HAL-096C-Geometry-Token-Enforcement-and-Migration-Law.md`
- title: SPEC-HAL-096C — Geometry Token Enforcement and Migration Law
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Architecture / Enforcement`
    - `**Depends on:**`
    - `**Supersedes:** None`
    - `**Scope:** Widget layout, paint, hit-testing, and geometry literals`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 109,174,203,217

### SPEC-HAL-096D-Scrollbar-Hit-Expansion

- path: `docs/specs/SPEC-HAL-096D-Scrollbar-Hit-Expansion.md`
- title: SPEC-HAL-096D — Scrollbar Hit Expansion Geometry
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Theme / Geometry Authority`
    - `**Scope:** Interaction Geometry (Hit-Testing Only)`
- named invariants (2): INV-SCROLLBAR-HIT-1 INV-SCROLLBAR-HIT-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 61,71,72,76,78,91,101,124

### SPEC-HAL-097-Motion-and-Micro-Animation-Rules

- path: `docs/specs/SPEC-HAL-097-Motion-and-Micro-Animation-Rules.md`
- title: SPEC-HAL-097 — Motion & Micro-Animation Rules
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-097A-Motion-Authorization-and-Layout-Transition-Law

- path: `docs/specs/SPEC-HAL-097A-Motion-Authorization-and-Layout-Transition-Law.md`
- title: 1. Purpose
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Layer:** Engine Law / Motion Authorization`
    - `**Scope:** All motion that affects spatial position, size, or layout continuity`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-098-Cursor-and-Pointer-System

- path: `docs/specs/SPEC-HAL-098-Cursor-and-Pointer-System.md`
- title: SPEC-HAL-098 — Cursor & Pointer System
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-099-Input-Precision-and-Interaction-Model

- path: `docs/specs/SPEC-HAL-099-Input-Precision-and-Interaction-Model.md`
- title: SPEC-HAL-099 — Input Precision & Unified Interaction Model
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-100-Widget-Interaction-State-Machine

- path: `docs/specs/SPEC-HAL-100-Widget-Interaction-State-Machine.md`
- title: SPEC-HAL-100 — Unified Widget Interaction State Machine
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-101-TextField-Widget

- path: `docs/specs/SPEC-HAL-101-TextField-Widget.md`
- title: SPEC-HAL-101: TextField Widget (Single-Line Text Input)
- status (verbatim): `**Status:** Stage-4 Implemented (Proper Frame Timing + Vertical Alignment)`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-102-Widget-Template

- path: `docs/specs/SPEC-HAL-102-Widget-Template.md`
- title: Mandatory Rules Encoded in This Template
- status (verbatim): `**Status:** PROPOSED`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-103-System-UI-Font-Default

- path: `docs/specs/SPEC-HAL-103-System-UI-Font-Default.md`
- title: SPEC-HAL-103: Native SystemUI Font Pipeline & Default OS Font Adoption
- status (verbatim): `**Status:** Design – Not Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-104-Pixel-Stable-Text-Metrics-and-Glyph-Quad-Normalization

- path: `docs/specs/SPEC-HAL-104-Pixel-Stable-Text-Metrics-and-Glyph-Quad-Normalization.md`
- title: SPEC-HAL-104: Pixel-Stable Text Metrics & Glyph Quad Normalization
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (1): INV-GEOM-CTRL-TEXT-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 49,106,122,132,144,152,176,184,193,203,233,252,308,312,314,344,356,489

### SPEC-HAL-105-Unified-Text-Editing-Integration

- path: `docs/specs/SPEC-HAL-105-Unified-Text-Editing-Integration.md`
- title: SPEC-HAL-105: Unified Text Editing Integration
- status (verbatim): `**Status:** Design`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-106-System-Text-Fidelity-Pipeline

- path: `docs/specs/SPEC-HAL-106-System-Text-Fidelity-Pipeline.md`
- title: SPEC-HAL-106: System Text Fidelity Pipeline
- status (verbatim): `Status: Design`
- header fields (verbatim):
    - `Depends on:`
- named invariants (1): INV-TEXT-FIDELITY-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 546,563,564

### SPEC-HAL-107-TextField-Editing-Substrate-Wiring-Invariants

- path: `docs/specs/SPEC-HAL-107-TextField-Editing-Substrate-Wiring-Invariants.md`
- title: 1. Motivation
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** TextField widget only`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 50,51,52,53,71,72,73,79,97,111,119,123,132,159,166,182,188,223,224,225,841,855,856,863

### SPEC-HAL-108-Text-Editing-Policy

- path: `docs/specs/SPEC-HAL-108-Text-Editing-Policy.md`
- title: SPEC-HAL-108: Text Editing Policy Layer
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** TextField, TextArea`
    - `**Layer:** Widget-level policy (NOT substrate)`
- named invariants (9): INV-H1 INV-H2 INV-H3 INV-H4 INV-P1 INV-P2 INV-P3 INV-P4 INV-P5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 248,249,257,258,259,289,290,291,308,311,316,317,318,329,344,345,346,352,359,375,379,390,398,399

### SPEC-HAL-109-TextArea-Viewport-and-Editing-Wiring-Invariants

- path: `docs/specs/SPEC-HAL-109-TextArea-Viewport-and-Editing-Wiring-Invariants.md`
- title: SPEC-HAL-109: TextArea ↔ Editing Substrate & Viewport Wiring Invariants
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** TextArea widget only`
    - `**Layer:** Widget wiring (NOT substrate, NOT policy)`
    - `**Depends on:** SPEC-HAL-052, SPEC-HAL-107, SPEC-HAL-108`
- named invariants (4): INV-B INV-C INV-D INV-E
- named forbidden behaviors (4): FORBID-B FORBID-C FORBID-D FORBID-E
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 86,87,88,89,90,102,107,112,116,117,118,124,125,126,127,142,143,149,155,159,170,173,174,175,176,188,193,194,199,209,214,215,216,224,239,240,241,249,278,279,280,363,387,388,389,419,443,455,473,489,509,513,522,528,540,541,546,567,575,583,590,600,661,709,749,794,799,813,826,830,863,867,871,875,879,884,889,902,1022,1064,1240

### SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract

- path: `docs/specs/SPEC-HAL-110-Scroll-Overlay-and-Viewport-Contract.md`
- title: SPEC-HAL-110
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** Scrollable widgets using overlay scrollbars`
- named invariants (17): INV-C1 INV-CONTENT-HEIGHT-EXACT INV-CONTENT-OFFSET-ONCE INV-D1 INV-F1 INV-G1 INV-G2 INV-H1 INV-H2 INV-SCROLL-LOCALITY INV-SCROLLBAR-CONTAINER-SPACE INV-SCROLLBAR-GUTTER INV-VIEWPORT-AUTHORITY INV-VIEWPORT-CLIP INV-VIEWPORT-CONTENT-ONLY INV-W1 INV-W2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 52,69,89,116,171,172,173,195,241,261,269,273,274,287,296,337,343,348,365,372

### SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract

- path: `docs/specs/SPEC-HAL-111-Checkbox-and-RadioButton-Interaction-Contract.md`
- title: SPEC-HAL-111
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Discrete boolean / single-choice input widgets`
- named invariants (39): INV-A1 INV-A2 INV-A3 INV-D1 INV-D2 INV-D3 INV-D4 INV-E1 INV-E2 INV-E3 INV-E4 INV-F1 INV-F2 INV-F3 INV-F4 INV-F5 INV-F6 INV-K1 INV-K2 INV-K3 INV-K4 INV-K5 INV-L1 INV-M1 INV-P1 INV-P2 INV-P3 INV-P4 INV-R1 INV-R2 INV-R3 INV-S1 INV-S2 INV-S3 INV-S4 INV-T1 INV-T2 INV-T3 INV-T4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 46,52,57,58,65,98,102,158,163,172,177,182,185,186,187,224,234,239,244,245,249,295,300,304,305,309,314,319,324,325,328,329,348,410,524,588,593,606,608,609,646,671,686,703,723,735,736,744,782,792,793,794,811,824,844,861,874

### SPEC-HAL-112-Button-Interaction-and-Activation-Contract

- path: `docs/specs/SPEC-HAL-112-Button-Interaction-and-Activation-Contract.md`
- title: SPEC-HAL-112
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Discrete activation controls`
- named invariants (14): INV-A1 INV-D1 INV-E1 INV-F1 INV-F2 INV-H1 INV-H2 INV-K1 INV-K2 INV-K3 INV-P1 INV-P2 INV-P3 INV-PROG1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 49,63,83,103,125,130,136,149,150,151,165,174,186,194,203,220,244,250,265

### SPEC-HAL-113-Toggle-and-Switch-Behavior

- path: `docs/specs/SPEC-HAL-113-Toggle-and-Switch-Behavior.md`
- title: SPEC-HAL-113
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Binary visual switch controls`
- named invariants (12): INV-D1 INV-K2 INV-TS1 INV-TS10 INV-TS2 INV-TS3 INV-TS4 INV-TS5 INV-TS6 INV-TS7 INV-TS8 INV-TS9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 72,126,161,173,201,214

### SPEC-HAL-114-List-and-ListItem-Selection-Model

- path: `docs/specs/SPEC-HAL-114-List-and-ListItem-Selection-Model.md`
- title: SPEC-HAL-114
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Non-virtualized, non-columnar list selection and interaction`
- named invariants (24): INV-A1 INV-D1 INV-E1 INV-E2 INV-E3 INV-E4 INV-F1 INV-F2 INV-K1 INV-K2 INV-K3 INV-K4 INV-L1 INV-L2 INV-P1 INV-P2 INV-P3 INV-PROG1 INV-PROG2 INV-SEL1 INV-SEL2 INV-SEL3 INV-SEL4 INV-STATE1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 53,59,72,84,97,107,119,136,178,185,191,201,202,223,247,260,264,266,311,317,327,339,352,364,393,419

### SPEC-HAL-115-Dropdown-and-ComboBox-Contract

- path: `docs/specs/SPEC-HAL-115-Dropdown-and-ComboBox-Contract.md`
- title: SPEC-HAL-115
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Popup-based single-selection controls`
- named invariants (24): INV-C1 INV-C2 INV-C3 INV-CB1 INV-CB2 INV-D1 INV-D2 INV-D3 INV-D4 INV-E1 INV-F1 INV-F2 INV-F3 INV-H1 INV-H2 INV-K1 INV-K2 INV-K3 INV-O1 INV-O2 INV-PROG1 INV-S1 INV-S2 INV-S3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 63,73,85,87,167,223,224,234,288,298,321,349,362

### SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model

- path: `docs/specs/SPEC-HAL-116-Tree-and-TreeItem-Interaction-Model.md`
- title: SPEC-HAL-116
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Hierarchical tree structure interaction semantics`
- named invariants (30): INV-D1 INV-E1 INV-E2 INV-F1 INV-F2 INV-F3 INV-H1 INV-H2 INV-H3 INV-H4 INV-K1 INV-K2 INV-K3 INV-K4 INV-K5 INV-PROG1 INV-PROG2 INV-S1 INV-S2 INV-S3 INV-S4 INV-T1 INV-T2 INV-T3 INV-T4 INV-T5 INV-T6 INV-VIS1 INV-VIS2 INV-VIS3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 63,87,91,109,110,111,128,173,175,176,177,179,222,237,259,311,321,322,323,324,367,381,382,387,388,404,416,446,465,503,504,505,506,507,520,525,526

### SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract

- path: `docs/specs/SPEC-HAL-117-Columnar-Views-Headers-and-Resize-Contract.md`
- title: SPEC-HAL-117
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Scope:** Column layout, header interaction, and column resizing`
- named invariants (23): INV-A1 INV-C1 INV-C2 INV-C3 INV-C4 INV-COL-ID INV-D1 INV-H1 INV-H2 INV-H3 INV-H4 INV-H5 INV-PROG1 INV-R1 INV-R2 INV-R3 INV-R4 INV-R5 INV-R6 INV-R7 INV-S1 INV-S2 INV-S3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 44,51,92,94,95,96,104,108,114,127,133,136,137,138,175,176,177,178,188,192,252,266,283,313,314,322,329,334,342,367,381,407

### SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract

- path: `docs/specs/SPEC-HAL-118-Virtualized-ListView-and-TreeView-Contract.md`
- title: SPEC-HAL-118
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Scope:** Virtualization architecture for large item collections`
- named invariants (22): INV-H1 INV-H2 INV-I1 INV-I2 INV-K1 INV-K2 INV-P1 INV-P2 INV-PROG1 INV-R1 INV-R2 INV-R3 INV-S1 INV-S2 INV-S3 INV-SEL1 INV-SEL2 INV-T1 INV-T2 INV-V1 INV-V2 INV-V3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 88,113,133,134,135,145,150,156,169,182,188,201,213,214,233,251,284,304,312,331,339,347,359

### SPEC-HAL-118A-List-v1-Scope

- path: `docs/specs/SPEC-HAL-118A-List-v1-Scope.md`
- title: SPEC-HAL-118A: List v1 Scope and Non-Goals
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Widget contract (List)`
    - `**Depends on:** SPEC-HAL-118, SPEC-HAL-114, SPEC-HAL-131A/B/C`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 170,172

### SPEC-HAL-118B-ListView-Columnar-Contract

- path: `docs/specs/SPEC-HAL-118B-ListView-Columnar-Contract.md`
- title: SPEC-HAL-118B: ListView — Columnar List Contract
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Widget (Tier-1 Composite)`
    - `**Depends on:**`
- named invariants (8): INV-LV-V1-AUTOSIZE-1 INV-LV-V1-AUTOSIZE-2 INV-LV-V1-CLICK-1 INV-LV-V1-FOCUS-1 INV-LV-V1-MEASURE-1 INV-LV-V1-MEASURE-2 INV-LV-V1-WIDTH-1 INV-VIEWPORT-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 55,106,107

### SPEC-HAL-118C-ListView-Column-Presentation

- path: `docs/specs/SPEC-HAL-118C-ListView-Column-Presentation.md`
- title: SPEC-HAL-118C: ListView Column Presentation Contract
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Presentation (Visual Only)`
    - `**Scope:** ListView column visual semantics`
    - `**Depends on:** SPEC-HAL-118B`
- named invariants (4): INV-COL-ORDER-1 INV-COL-SEP-1 INV-COL-SYM-1 INV-COL-WIDTH-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 53,90,112,133,158,180

### SPEC-HAL-118D-ListView-Horizontal-Extent-Model

- path: `docs/specs/SPEC-HAL-118D-ListView-Horizontal-Extent-Model.md`
- title: SPEC-HAL-118D: ListView Horizontal Extent Model
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Layout / Viewport Geometry`
    - `**Scope:** Horizontal extent, overflow, and scrolling semantics for ListView`
    - `**Depends on:** SPEC-HAL-118B, SPEC-HAL-118C, SPEC-HAL-118I, SPEC-HAL-118J`
- named invariants (6): INV-HX-ACTIVATE-1 INV-HX-CLIP-1 INV-HX-EXTENT-1 INV-HX-EXTENT-2 INV-HX-OVERFLOW-1 INV-HX-SCROLL-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 67,106,140,157,167

### SPEC-HAL-118E-ListView-Horizontal-Scroll-Integration

- path: `docs/specs/SPEC-HAL-118E-ListView-Horizontal-Scroll-Integration.md`
- title: SPEC-HAL-118E: ListView Horizontal Scroll Integration
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Scroll Integration / Viewport Wiring`
    - `**Scope:** Horizontal scroll plumbing for ListView`
    - `**Depends on:** SPEC-HAL-118B, SPEC-HAL-118C, SPEC-HAL-118I, SPEC-HAL-118J, SPEC-HAL-118D`
- named invariants (7): INV-HX-APPLY-1 INV-HX-CLIP-1 INV-HX-META-1 INV-HX-SCROLL-AREA-1 INV-HX-SCROLLBAR-1 INV-HX-STRUCT-1 INV-HX-VERT-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 70,76,88,98,109

### SPEC-HAL-118F-ListView-Column-Resize-Contract

- path: `docs/specs/SPEC-HAL-118F-ListView-Column-Resize-Contract.md`
- title: SPEC-HAL-118F: ListView Column Resize Contract
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Column Interaction / Layout Contract`
    - `**Scope:** Column resize semantics and invariants for ListView`
    - `**Depends on:** SPEC-HAL-118D, SPEC-HAL-118E`
- named invariants (8): INV-COL-API-1 INV-COL-LAYOUT-1 INV-COL-OWN-1 INV-COL-RENDER-1 INV-COL-RESIZE-1 INV-COL-RESIZE-2 INV-COL-SCROLL-1 INV-COL-WIDTH-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 34,76,89,109,126,138,149,186

### SPEC-HAL-118G-ListView-Column-Reflow-Rules

- path: `docs/specs/SPEC-HAL-118G-ListView-Column-Reflow-Rules.md`
- title: SPEC-HAL-118G: ListView Column Reflow Rules
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Layout Resolution / Reflow Semantics`
    - `**Scope:** Column positioning and reflow rules for ListView`
    - `**Depends on:** SPEC-HAL-118F`
- named invariants (5): INV-COL-ALIGN-1 INV-COL-ORDER-1 INV-COL-REFLOW-1 INV-COL-REFLOW-2 INV-COL-STABILITY-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 60,102,108,122,159,173,181

### SPEC-HAL-118H-ListView-Sort-Affordance-Contract

- path: `docs/specs/SPEC-HAL-118H-ListView-Sort-Affordance-Contract.md`
- title: SPEC-HAL-118H: ListView Sort Affordance Contract
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** Interaction Affordance / UI Signaling`
    - `**Scope:** Sort affordances and signaling for ListView columns`
    - `**Depends on:** SPEC-HAL-118C, SPEC-HAL-118G`
- named invariants (5): INV-SORT-1 INV-SORT-2 INV-SORT-3 INV-SORT-4 INV-SORT-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 46,78,79,80,93,101,135,140,146,165,177

### SPEC-HAL-118I-ListView-Column-Alignment-Contract

- path: `docs/specs/SPEC-HAL-118I-ListView-Column-Alignment-Contract.md`
- title: SPEC-HAL-118I: ListView Column Alignment Contract
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Scope:** ListView only`
    - `**Layer:** Column presentation semantics`
    - `**Depends on:** SPEC-HAL-118B, SPEC-HAL-118C`
- named invariants (5): INV-COL-ALIGN-1 INV-COL-ALIGN-2 INV-COL-ALIGN-3 INV-COL-ALIGN-4 INV-COL-ALIGN-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 79,83,147

### SPEC-HAL-118J-ListView-Column-Separator-Model

- path: `docs/specs/SPEC-HAL-118J-ListView-Column-Separator-Model.md`
- title: SPEC-HAL-118J: ListView Column Separator Model
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Scope:** ListView only`
    - `**Layer:** Column presentation / visual structure`
    - `**Depends on:** SPEC-HAL-118B, SPEC-HAL-118C`
- named invariants (5): INV-COL-SEP-1 INV-COL-SEP-2 INV-COL-SEP-3 INV-COL-SEP-4 INV-COL-SEP-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 80,88,118,132

### SPEC-HAL-118K-ListView-Column-Pinning-Preparation

- path: `docs/specs/SPEC-HAL-118K-ListView-Column-Pinning-Preparation.md`
- title: SPEC-HAL-118K: ListView Column Pinning Preparation
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Scope:** ListView only`
    - `**Layer:** Column layout / future interaction preparation`
    - `**Depends on:** SPEC-HAL-118E, SPEC-HAL-118G`
- named invariants (5): INV-COL-PIN-1 INV-COL-PIN-2 INV-COL-PIN-3 INV-COL-PIN-4 INV-COL-PIN-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 60,64,68,72,82,91,97,143

### SPEC-HAL-118L-ListView-Column-Hit-Zone-Contract

- path: `docs/specs/SPEC-HAL-118L-ListView-Column-Hit-Zone-Contract.md`
- title: SPEC-HAL-118L: ListView Column Hit-Zone Contract
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** ListView / Header Interaction Geometry`
    - `**Depends on:**`
- named invariants (4): INV-HITZONE-1 INV-HITZONE-2 INV-HITZONE-3 INV-HITZONE-4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 44,72,89,90,100,102,119,139,149,150,156,177,183,186

### SPEC-HAL-118M-ListView-Header-Interaction-Routing

- path: `docs/specs/SPEC-HAL-118M-ListView-Header-Interaction-Routing.md`
- title: SPEC-HAL-118M: ListView Header Interaction Routing
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** ListView / Header Interaction Routing`
    - `**Depends on:**`
- named invariants (4): INV-HDR-ROUTE-1 INV-HDR-ROUTE-2 INV-HDR-ROUTE-3 INV-HDR-ROUTE-4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 76,82,98,115,116,135,145,146,169,178,195,201,211

### SPEC-HAL-118N-ListView-Column-State-Externalization

- path: `docs/specs/SPEC-HAL-118N-ListView-Column-State-Externalization.md`
- title: SPEC-HAL-118N: ListView Column State Externalization
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** ListView / State Ownership`
    - `**Depends on:**`
- named invariants (3): INV-COL-STATE-1 INV-COL-STATE-2 INV-COL-STATE-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 47,62,72,84,94,110,134,140,190

### SPEC-HAL-118O-ListView-Column-Visibility-Contract

- path: `docs/specs/SPEC-HAL-118O-ListView-Column-Visibility-Contract.md`
- title: SPEC-HAL-118O: ListView Column Visibility Contract
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** ListView / Column Projection`
    - `**Depends on:**`
- named invariants (3): INV-COL-VIS-1 INV-COL-VIS-2 INV-COL-VIS-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 110,111,123

### SPEC-HAL-118P-ListView-Band-Height-Resolution

- path: `docs/specs/SPEC-HAL-118P-ListView-Band-Height-Resolution.md`
- title: SPEC-HAL-118P: ListView Band Height Resolution
- status (verbatim): `**Status:** Deprecated`
- header fields (verbatim):
    - `**Layer:** ListView / Header–Footer Bands`
    - `**Depends on:**`
- named invariants (4): INV-BAND-HEIGHT-1 INV-BAND-HEIGHT-2 INV-BAND-HEIGHT-3 INV-BAND-HEIGHT-4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 51,86,111,115

### SPEC-HAL-118Q-ListView-Intent-Directive-Semantic-Lock

- path: `docs/specs/SPEC-HAL-118Q-ListView-Intent-Directive-Semantic-Lock.md`
- title: SPEC-HAL-118Q — ListView Intent / Directive Semantic Lock
- status (verbatim): `**Status:** Deprecated`
- named invariants (7): INV-LV-11-BOUNDARY-1 INV-LV-11-DIRECTIVE-1 INV-LV-11-IDEMP-1 INV-LV-11-INTENT-1 INV-LV-11-INTENT-2 INV-LV-11-PIPELINE-1 INV-LV-11-STRUCT-OWN-1
- named forbidden behaviors (4): FORBID-LV-11-SHORTCUT-1 FORBID-LV-11-SHORTCUT-2 FORBID-LV-11-SHORTCUT-3 FORBID-LV-11-SHORTCUT-4
- unnamed binding-verb lines: none

### SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides

- path: `docs/specs/SPEC-HAL-119-Tree-Visual-Affordances-and-Structural-Guides.md`
- title: SPEC-HAL-119
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Visual-only tree structure aids`
    - `**Depends on:** SPEC-HAL-116`
- named invariants (7): INV-E1 INV-T1 INV-VIRT1 INV-VIS1 INV-VIS2 INV-VIS3 INV-VIS4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 53,54,55,56,57,58,68,69,70,71,81,82,83,91,93,109,122,132,133,134,142,174,180

### SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics

- path: `docs/specs/SPEC-HAL-120-Tree-Expand-Collapse-Animation-Semantics.md`
- title: SPEC-HAL-120
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Optional visual animation for tree expansion state changes`
    - `**Depends on:** SPEC-HAL-116, SPEC-HAL-119`
- named invariants (9): INV-A1 INV-A2 INV-A3 INV-A4 INV-C1 INV-CFG1 INV-E1 INV-S1 INV-V1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 45,46,47,49,70,71,72,73,81,101,115,125,126,127,139,140,141,143,153,154,155,161,188,194

### SPEC-HAL-121-Tree-Drag-and-Drop-Reordering-Contract

- path: `docs/specs/SPEC-HAL-121-Tree-Drag-and-Drop-Reordering-Contract.md`
- title: SPEC-HAL-121
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Structural reordering of tree nodes via pointer drag-and-drop`
    - `**Depends on:** SPEC-HAL-116 (Tree & TreeItem Interaction Model), SPEC-HAL-110 (Scroll Overlay & Viewport)`
- named invariants (12): INV-DND1 INV-DND10 INV-DND11 INV-DND12 INV-DND2 INV-DND3 INV-DND4 INV-DND5 INV-DND6 INV-DND7 INV-DND8 INV-DND9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 37,57,63,75,83,88,97,98,109,120,121,134,135,147,172,173,176,187,188,200,201,202,222,232,245

### SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract

- path: `docs/specs/SPEC-HAL-122-Menu-and-MenuItem-Interaction-Contract.md`
- title: SPEC-HAL-122
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Menu-based command invocation and hierarchical menu navigation`
- named invariants (12): INV-A1 INV-A2 INV-D1 INV-E1 INV-F1 INV-F2 INV-H1 INV-K1 INV-K2 INV-K3 INV-SM1 INV-SM2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 54,55,87,88,112,181,191,203

### SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract

- path: `docs/specs/SPEC-HAL-123-Tooltip-and-Popover-Interaction-Contract.md`
- title: SPEC-HAL-123
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Non-modal transient informational overlays`
- named invariants (9): INV-E1 INV-G1 INV-G2 INV-PO1 INV-PO2 INV-PO3 INV-TT1 INV-TT2 INV-TT3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 49,50,51,52,75,76,133,141,142,143,168,179,191

### SPEC-HAL-124-Keyboard-Type-Ahead-Search-Contract

- path: `docs/specs/SPEC-HAL-124-Keyboard-Type-Ahead-Search-Contract.md`
- title: SPEC-HAL-124
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Incremental keyboard-driven item navigation via prefix matching`
    - `**Layer:** Interaction / Navigation`
    - `**Depends on:**`
- named invariants (14): INV-TA1 INV-TA10 INV-TA11 INV-TA12 INV-TA13 INV-TA14 INV-TA2 INV-TA3 INV-TA4 INV-TA5 INV-TA6 INV-TA7 INV-TA8 INV-TA9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 54,97,98,148,149,150,158,181,182,193,194,219,235,248

### SPEC-HAL-125-Accessibility-State-Projection-Layer

- path: `docs/specs/SPEC-HAL-125-Accessibility-State-Projection-Layer.md`
- title: SPEC-HAL-125
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Projection of UI state into accessibility-facing semantic state`
    - `**Layer:** Non-UI / Non-visual`
    - `**Depends on:**`
- named invariants (10): INV-A11Y-0 INV-A11Y-1 INV-A11Y-2 INV-A11Y-3 INV-A11Y-4 INV-A11Y-5 INV-A11Y-6 INV-A11Y-7 INV-A11Y-8 INV-A11Y-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 53,82,88,111,121,145,153,163,164,165,175,176,201,209,245,261,262,263,267,280,292,307

### SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract

- path: `docs/specs/SPEC-HAL-126-Focus-Traversal-and-Tab-Order-Contract.md`
- title: SPEC-HAL-126
- status (verbatim): `**Status:** Design — Approved`
- header fields (verbatim):
    - `**Scope:** Deterministic keyboard focus traversal and tab-order semantics`
    - `**Layer:** Interaction / Navigation`
    - `**Depends on:**`
- named invariants (14): INV-F0 INV-F1 INV-F10 INV-F11 INV-F12 INV-F13 INV-F2 INV-F3 INV-F4 INV-F5 INV-F6 INV-F7 INV-F8 INV-F9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 57,75,119,173,174,198,208,209,210,214,240,241,242,262,272,285

### SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract

- path: `docs/specs/SPEC-HAL-127-Overlay-Stack-and-Input-Capture-Contract.md`
- title: SPEC-HAL-127
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** Z-ordered overlays, modal layers, and exclusive input capture`
    - `**Layer:** Input routing / Focus / Event arbitration`
    - `**Depends on:**`
- named invariants (14): INV-OV1 INV-OV10 INV-OV11 INV-OV12 INV-OV13 INV-OV14 INV-OV2 INV-OV3 INV-OV4 INV-OV5 INV-OV6 INV-OV7 INV-OV8 INV-OV9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 84,86,161,167,177,179,187,188,213,225,237,238,239,240,261,271,283

### SPEC-HAL-128-Pointer-Capture-and-Gesture-Arbitration

- path: `docs/specs/SPEC-HAL-128-Pointer-Capture-and-Gesture-Arbitration.md`
- title: SPEC-HAL-128
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Scope:** Pointer capture, multi-gesture arbitration, drag/resize/scroll conflict resolution`
    - `**Layer:** Input routing / Gesture state machine`
    - `**Depends on:**`
- named invariants (29): INV-GA1 INV-GA2 INV-GA3 INV-GA4 INV-GA5 INV-GA6 INV-GS1 INV-GS10 INV-GS2 INV-GS3 INV-GS4 INV-GS5 INV-GS6 INV-GS7 INV-GS8 INV-GS9 INV-PC1 INV-PC2 INV-PC3 INV-PC4 INV-PC5 INV-PC6 INV-PC7 INV-PT1 INV-PT2 INV-PT3 INV-PT4 INV-PT5 INV-PT6
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 81,107,161,174,217,230,252,263,276,374,376,390,407,418,432,445,457,471,472,473,483,484,485,493,506

### SPEC-HAL-129-No-Stub-Test-Policy-and-RFC-107V-Reconciliation-Gate

- path: `docs/specs/SPEC-HAL-129-No-Stub-Test-Policy-and-RFC-107V-Reconciliation-Gate.md`
- title: SPEC-HAL-129: No-Stub Test Policy & SPEC-HAL-107-V Reconciliation Gate
- status (verbatim): `**Status:** Binding (Tests/Process)`
- header fields (verbatim):
    - `**Scope:** `tests/` only (no production code changes required by this SPEC)`
    - `**Layer:** Quality Gate / Verification Law`
- named invariants (5): INV-129-1 INV-129-2 INV-129-3 INV-129-4 INV-129-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-130-Radio-Group-State-Model

- path: `docs/specs/SPEC-HAL-130-Radio-Group-State-Model.md`
- title: SPEC-HAL-130
- status (verbatim): `**Status:** Design — In Progress`
- header fields (verbatim):
    - `**Scope:** Mutual-exclusion selection groups (1-of-N)`
- named invariants (18): INV-A1 INV-A2 INV-A3 INV-E1 INV-E2 INV-E3 INV-E4 INV-G1 INV-G2 INV-G3 INV-G4 INV-G5 INV-G6 INV-T1 INV-T2 INV-T3 INV-T4 INV-T5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 71,72,152,166,168,169,170,350,423,428

### SPEC-HAL-131-Virtualization-Projection-and-Scroll-Contract

- path: `docs/specs/SPEC-HAL-131-Virtualization-Projection-and-Scroll-Contract.md`
- title: 
- status (verbatim): `Status: Superseded (split into SPEC-HAL-131A and SPEC-HAL-131B)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration

- path: `docs/specs/SPEC-HAL-131A-Scroll-Substrate-and-Input-Arbitration.md`
- title: 
- status (verbatim): `Status: Binding / Locked`
- header fields (verbatim):
    - `Scope: Scroll state, input arbitration, scrollbar semantics, resize behavior`
    - `Layer: Core infrastructure (widget-agnostic, virtualization-agnostic)`
    - `Depends on: WidgetTree, Layout, EventRouter`
- named invariants (74): INV-ANCHOR-1 INV-ANCHOR-2 INV-ANCHOR-RESOLVE-1 INV-ANCHOR-RESOLVE-2 INV-CHAIN-1 INV-CHAIN-2 INV-CHAIN-3 INV-CHAIN-4 INV-EXTENT-1 INV-EXTENT-2 INV-EXTENT-3 INV-EXTENT-4 INV-FOCUS-ENTRY-SCROLL-NEUTRALITY INV-GESTURE-1 INV-GESTURE-2 INV-GESTURE-3 INV-IME-1 INV-IME-2 INV-IME-3 INV-IME-4 INV-INPUT-1 INV-INPUT-2 INV-INPUT-PRIORITY-STRICT INV-LAYOUT-CONTEXT-PURITY INV-LIFECYCLE-1 INV-LIFECYCLE-2 INV-LIFECYCLE-3 INV-LIFECYCLE-4 INV-PIPELINE-ORDER INV-PIPELINE-POST-SYNC INV-PIPELINE-PRE-SYNC INV-PRE-SYNC-1 INV-PRE-SYNC-2 INV-PRE-SYNC-3 INV-REALIZE-ORDER-1 INV-REALIZE-ORDER-2 INV-REALIZE-ORDER-3 INV-REALIZE-ORDER-4 INV-RESIZE-1 INV-RESIZE-2 INV-RESIZE-3 INV-RETAINED-Y-1 INV-RETAINED-Y-2 INV-RETAINED-Y-3 INV-RETAINED-Y-4 INV-RETAINED-Y-5 INV-SA-GEOM-1 INV-SCROLL-ARBITRATION-1 INV-SCROLL-BOUNDARY-STRICT INV-SCROLL-CORE-1 INV-SCROLL-CORE-2 INV-SCROLL-CORE-3 INV-SCROLL-CORE-4 INV-SCROLL-CORE-5 INV-SCROLL-CORE-6 INV-SCROLL-CORE-7 INV-SCROLL-DIRTY-1 INV-SCROLL-DIRTY-2 INV-SCROLL-DIRTY-3 INV-SCROLL-INTENT-1 INV-SCROLL-INTENT-2 INV-SCROLL-INTENT-3 INV-SCROLL-INTENT-4 INV-SCROLL-SYNC-5 INV-SCROLL-SYNC-SCOPE-1 INV-STATE-1 INV-STATE-2 INV-STATE-3 INV-STATE-4 INV-THUMB-1 INV-THUMB-2 INV-THUMB-3 INV-THUMB-4 INV-THUMB-5
- named forbidden behaviors (16): FORBID-CONTAINER-SELF-REVEAL FORBID-NESTED-SCROLL-INTERCEPT FORBID-SCROLL-1 FORBID-SCROLL-2 FORBID-SCROLL-3 FORBID-SCROLL-4 FORBID-SCROLL-5 FORBID-SCROLL-6 FORBID-SCROLL-FOCUS-ENTRY FORBID-SCROLL-HIJACK-HOVER FORBID-SCROLL-LATE-RESOLVE FORBID-SCROLL-LEAK-AT-BOUNDS FORBID-SCROLL-QUERY FORBID-SCROLL-REALIZATION FORBID-TIMING-HACKS FORBID-VALUE-CHANGE-WHEEL
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 73,76,163,203,204,341,354,400,404,457,463,519,523,527,531,568,576,642,649,662,669,681,686,727,731,756,770

### SPEC-HAL-131B-Realization-and-Virtualization

- path: `docs/specs/SPEC-HAL-131B-Realization-and-Virtualization.md`
- title: 
- status (verbatim): `Status: Binding / Locked`
- header fields (verbatim):
    - `Scope: DatasetView, RealizationWindow, slot reuse, variable height handling`
    - `Layer: Virtualization consumer (depends on scroll substrate)`
    - `Depends on: SPEC-HAL-131A, WidgetTree, Layout, Selection model`
- named invariants (135): INV-AXIS-GENERAL INV-AXIS-NO-VERTICAL-ONLY INV-CONSTRAINT-FLOW-1 INV-DND-1 INV-DND-2 INV-DND-3 INV-DND-4 INV-DND-5 INV-DND-6 INV-FILTER-1 INV-FILTER-2 INV-FILTER-3 INV-HEIGHT-1 INV-HEIGHT-2 INV-HEIGHT-3 INV-HEIGHT-4 INV-HEIGHT-5 INV-HEIGHT-6 INV-HEIGHT-7 INV-HEIGHT-MODEL-1 INV-HEIGHT-MODEL-2 INV-HEIGHT-MODEL-3 INV-ID-AUTHORITY-1 INV-ID-AUTHORITY-2 INV-ID-AUTHORITY-3 INV-INPUT-PROJ-1 INV-INPUT-PROJ-2 INV-INPUT-PROJ-3 INV-INPUT-PROJ-4 INV-INPUT-PROJ-5 INV-LAY-1 INV-LAY-2 INV-LAY-3 INV-LAY-4 INV-LAY-5 INV-LAY-6 INV-LAY-PLACEMENT-1 INV-LAY-PLACEMENT-2 INV-LAYOUT-AUTHORITY-1 INV-LIST-STATE-1 INV-LIST-VIEWPORT-1 INV-LIST-VIRTUALIZATION-1 INV-MUTATE-1 INV-MUTATE-2 INV-MUTATE-3 INV-NO-SHADOW-LOGIC-1 INV-OVERSCAN-1 INV-OVERSCAN-2 INV-OVERSCAN-3 INV-OVERSCAN-4 INV-PAGE-1 INV-PAGE-2 INV-PAGE-3 INV-PAGE-4 INV-PAGE-5 INV-PARTIAL-1 INV-PARTIAL-2 INV-PARTIAL-3 INV-PARTIAL-4 INV-PERF-1 INV-PERF-2 INV-PERF-3 INV-PERF-4 INV-PERF-5 INV-PREFETCH-1 INV-PREFETCH-2 INV-PREFETCH-3 INV-PREFETCH-4 INV-PREFETCH-5 INV-PREFETCH-6 INV-PREFETCH-NO-SECONDARY-1 INV-PREFETCH-NO-SECONDARY-2 INV-PREFETCH-NO-SECONDARY-3 INV-PROJECTION-SNAPSHOT-1 INV-REAL-1 INV-REAL-2 INV-REAL-3 INV-REAL-4 INV-ROWID-1 INV-ROWID-2 INV-ROWID-3 INV-ROWID-4 INV-SEL-1 INV-SEL-2 INV-SEL-3 INV-SEL-4 INV-SEL-5 INV-SEL-6 INV-SEL-EXTERN-1 INV-SEL-EXTERN-2 INV-SEL-EXTERN-3 INV-SLOT-1 INV-SLOT-2 INV-SLOT-3 INV-SLOT-4 INV-SLOT-5 INV-SLOT-6 INV-SLOT-AUTHORITY-1 INV-SLOT-AUTHORITY-2 INV-SORT-1 INV-SORT-2 INV-SUBSUME-1 INV-SUBSUME-2 INV-SUBSUME-3 INV-SUBSUME-BOUND INV-SUBSUME-MATH INV-TEXT-ANCHOR-1 INV-TEXT-ANCHOR-2 INV-TEXT-HORIZ-1 INV-TEXT-HORIZ-2 INV-TEXT-HORIZ-3 INV-TEXT-SCALE-1 INV-TEXT-SCALE-2 INV-TEXT-SCALE-3 INV-TEXT-VERT-1 INV-TEXT-VERT-2 INV-TEXT-VERT-3 INV-VIEW-1 INV-VIEW-2 INV-VIEW-3 INV-VIEW-4 INV-VIEW-REPRESENTATION INV-VIRT-1 INV-VIRT-2 INV-VIRT-3 INV-VIRT-4 INV-VIRT-5 INV-VIRT-COMPLETE-1 INV-VIRT-CONSUMER-1 INV-VIRT-DECOUPLE-1 INV-VIRT-SCROLL-1 INV-VIRT-SCROLL-2 INV-VIRT-SCROLL-3 INV-VIRT-SCROLL-4 INV-VIRTUAL-IDENTITY-1
- named forbidden behaviors (9): FORBID-VIRT-1 FORBID-VIRT-2 FORBID-VIRT-3 FORBID-VIRT-4 FORBID-VIRT-5 FORBID-VIRT-6 FORBID-VIRT-7 FORBID-VIRT-SCROLL-MUTATE FORBID-VIRT-VERTICAL-ONLY
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 32,112,115,172,181,188,192,193,209,216,224,245,337,341,354,358,371,379,380,419,426,429,432,457,462,470,726,729,815,827,858,870,885,886,916,923,942

### SPEC-HAL-131C-Input-Projection-Contract

- path: `docs/specs/SPEC-HAL-131C-Input-Projection-Contract.md`
- title: SPEC-HAL-131C: Input Projection Contract
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Layer:** Engine coordination (input routing)`
    - `**Scope:** Virtualization → Input hit-testing bridge`
    - `**Depends on:** SPEC-HAL-131A, SPEC-HAL-131B`
- named invariants (12): INV-INPUT-IDENTITY-1 INV-INPUT-PROJECTION-1 INV-INPUT-PROJECTION-2 INV-PROJECTION-CAPTURE-1 INV-PROJECTION-CONSUMER-1 INV-PROJECTION-HOVER-1 INV-PROJECTION-IMMUTABLE-1 INV-PROJECTION-SCROLL-1 INV-PROJECTION-SNAPSHOT-1 INV-SCROLL-SYNC-SCOPE-1 INV-SCROLL-SYNC-SCOPE-2 INV-SCROLL-SYNC-SCOPE-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 73,74,240,245,259,276,288,301,315

### SPEC-HAL-131D-Selection-Focus-Projection

- path: `docs/specs/SPEC-HAL-131D-Selection-Focus-Projection.md`
- title: SPEC-HAL-131D: Selection & Focus Projection
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Layer:** State management (virtualization bridge)`
    - `**Scope:** Selection and focus ownership via LogicalItemId`
    - `**Depends on:** SPEC-HAL-131C (Input Projection)`
- named invariants (4): INV-NO-IMPLICIT-REALIZE-1 INV-REALIZATION-VIEW-1 INV-STATE-IDENTITY-1 INV-STATE-SURVIVAL-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts

- path: `docs/specs/SPEC-HAL-132-Platform-Parity-Capabilities-and-System-Integration-Contracts.md`
- title: SPEC-HAL-132
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Engine infrastructure (cross-cutting, non-widget)`
    - `**Scope:** Capabilities required to reach parity with mature native UI frameworks`
    - `**Depends on:** SPEC-HAL-001, 002, 018, 042, 044, 079, 080, 131A, 131B`
- named invariants (17): INV-A11Y-1 INV-A11Y-2 INV-A11Y-3 INV-FOCUS-EXT-1 INV-FOCUS-EXT-2 INV-FOCUS-EXT-3 INV-LIFECYCLE-1 INV-LIFECYCLE-2 INV-LIFECYCLE-3 INV-PERF-CTX-1 INV-PERF-CTX-2 INV-SURFACE-1 INV-SURFACE-2 INV-SURFACE-3 INV-TEXT-SERVICE-1 INV-TEXT-SERVICE-2 INV-TEXT-SERVICE-3
- named forbidden behaviors (2): FORBID-A11Y-WIDGET-QUERY FORBID-SURFACE-IMPLICIT
- unnamed binding-verb lines: none

### SPEC-HAL-133-Linked-and-Synchronized-Scrolling

- path: `docs/specs/SPEC-HAL-133-Linked-and-Synchronized-Scrolling.md`
- title: SPEC-HAL-133: Linked and Synchronized Scrolling
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Engine coordination (cross-widget, non-render)`
    - `**Scope:** Coordinated scrolling across multiple `ScrollArea` surfaces`
    - `**Depends on:** SPEC-HAL-079, SPEC-HAL-080, SPEC-HAL-086, SPEC-HAL-110, SPEC-HAL-131, SPEC-HAL-131A, SPEC-HAL-131B`
- named invariants (16): INV-LINK-FAIL-ANCHOR-1 INV-LINK-FAIL-GEOM-1 INV-LINK-FAIL-ID-1 INV-LINK-LOOP-1 INV-LINK-LOOP-2 INV-LINK-MODE-ANCHOR-1 INV-LINK-MODE-ANCHOR-2 INV-LINK-MODE-FRACTION-1 INV-LINK-MODE-ID-1 INV-LINK-MODE-OFFSET-1 INV-LINK-MODE-OFFSET-2 INV-LINK-ORDER-1 INV-LINK-ORDER-2 INV-LINK-ORDER-3 INV-LINK-VIRT-1 INV-LINK-VIRT-2
- named forbidden behaviors (2): FORBID-LINK-SHARED-STATE FORBID-LINK-WIDGET-COORDINATION
- unnamed binding-verb lines: none

### SPEC-HAL-134-Variable-Item-Height-Virtualization

- path: `docs/specs/SPEC-HAL-134-Variable-Item-Height-Virtualization.md`
- title: SPEC-HAL-134: Variable Item Height Virtualization Invariants
- status (verbatim): `Status: Phase 1 + Phase 2 Implemented / Binding`
- header fields (verbatim):
    - `Layer: Virtualization Core`
    - `Depends on: SPEC-HAL-131B`
    - `Supersedes: None`
- named invariants (59): INV-ID-1 INV-ID-2 INV-ID-3 INV-ID-4 INV-ID-5 INV-INPUT-PROJ-1 INV-INPUT-PROJ-2 INV-INPUT-PROJ-3 INV-INPUT-PROJ-4 INV-INPUT-PROJ-5 INV-INPUT-PROJ-6 INV-PAINT-REQUIRES-LAYOUT-EPOCH INV-PREFETCH-1 INV-PREFETCH-2 INV-PREFETCH-3 INV-PREFETCH-4 INV-PREFETCH-5 INV-SCROLL-SYNC-SCOPE-1 INV-SEL-EXTERN-1 INV-SEL-EXTERN-2 INV-SEL-EXTERN-3 INV-SEL-EXTERN-4 INV-SEL-EXTERN-5 INV-SLOT-1 INV-SLOT-2 INV-SLOT-3 INV-SLOT-4 INV-SLOT-5 INV-STATE-IDENTITY-1 INV-VIRT-BASE-INDEX-AUTHORITY-1 INV-VIRT-HGT-1 INV-VIRT-HGT-10 INV-VIRT-HGT-11 INV-VIRT-HGT-12 INV-VIRT-HGT-13 INV-VIRT-HGT-14 INV-VIRT-HGT-15 INV-VIRT-HGT-16 INV-VIRT-HGT-17 INV-VIRT-HGT-18 INV-VIRT-HGT-2 INV-VIRT-HGT-3 INV-VIRT-HGT-4 INV-VIRT-HGT-5 INV-VIRT-HGT-6 INV-VIRT-HGT-7 INV-VIRT-HGT-8 INV-VIRT-HGT-9 INV-VIRT-HGT-COMPLETE-1 INV-VIRT-INDEX-SOURCE-1 INV-VIRT-INDEX-SOURCE-2 INV-VIRT-LAYOUT-EPOCH-1 INV-VIRT-LAYOUT-EPOCH-2 INV-VIRT-LAYOUT-EPOCH-3 INV-VIS-DIRTY-1 INV-VIS-DIRTY-2 INV-VIS-DIRTY-3 INV-VIS-PRE-SYNC-1 INV-VIS-SCOPE-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 55,56,59,67,68,71,85,91,104,111,114,120,128,135,143,158,200,295,321,341,363,446,447,448,481,488,495,569,578,586,587,672,673,674,679,685,694,766,774,782,790,800,1011,1025,1042,1043,1050,1053,1079,1111,1119,1132,1146,1189,1194,1195,1196,1197

### SPEC-HAL-135-List-Selection-Range-and-Drag-Semantics

- path: `docs/specs/SPEC-HAL-135-List-Selection-Range-and-Drag-Semantics.md`
- title: SPEC-HAL-135: List Selection, Range, and Drag Semantics
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Widget behavior (input → selection policy)`
    - `**Scope:** `List` widget selection only (mouse + keyboard modifiers)`
    - `**Depends on:** SPEC-HAL-052, SPEC-HAL-107, SPEC-HAL-128, SPEC-HAL-131`
- named invariants (14): INV-LIST-ACTIVATE-1 INV-LIST-ACTIVATE-2 INV-LIST-KEY-COMPAT-1 INV-LIST-SEL-CLICK-1 INV-LIST-SEL-CTRL-1 INV-LIST-SEL-DRAG-END-1 INV-LIST-SEL-DRAG-MOVE-1 INV-LIST-SEL-DRAG-SHIFT-ONLY INV-LIST-SEL-DRAG-START-1 INV-LIST-SEL-NO-ANCHOR-MUTATION INV-LIST-SEL-NO-DEFER INV-LIST-SEL-SHIFT-CLICK-1 INV-RANGE-FINALIZE-1 INV-RANGE-LIFECYCLE-1
- named forbidden behaviors (3): FORBID-LIST-ANCHOR-OVERLOAD FORBID-LIST-DEFERRED-SELECTION FORBID-LIST-PHASE-DEPENDENCE
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 173,178,185,208

### SPEC-HAL-135A-List-Selection-Policy

- path: `docs/specs/SPEC-HAL-135A-List-Selection-Policy.md`
- title: SPEC-HAL-135A — List Selection Policy
- status (verbatim): `**Status:** Draft / Binding`
- header fields (verbatim):
    - `**Scope:** List widget — selection *meaning and outcomes*`
    - `**Layer:** Policy (NOT mechanics, NOT event routing)`
    - `**Depends on:** SPEC-HAL-135`
- named invariants (6): INV-LIST-POL-1 INV-LIST-POL-2 INV-LIST-POL-3 INV-LIST-POL-ACT-1 INV-LIST-POL-ACT-2 INV-LIST-POL-DRAG-1
- named forbidden behaviors (3): FORBID-LIST-POL-1 FORBID-LIST-POL-2 FORBID-LIST-POL-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 58,59

### SPEC-HAL-135B-List-Keyboard-Selection-Semantics

- path: `docs/specs/SPEC-HAL-135B-List-Keyboard-Selection-Semantics.md`
- title: SPEC-HAL-135B — List Keyboard Selection Semantics
- status (verbatim): `**Status:** Draft / Binding`
- header fields (verbatim):
    - `**Scope:** List widget — keyboard-driven selection and anchor behavior`
    - `**Layer:** Policy + Semantics (NOT event routing, NOT key mapping)`
    - `**Depends on:** SPEC-HAL-135, SPEC-HAL-135A`
- named invariants (7): INV-LIST-KBD-1 INV-LIST-KBD-2 INV-LIST-KBD-3 INV-LIST-KBD-CONSISTENCY-1 INV-LIST-KBD-MODE-1 INV-LIST-KBD-SHIFT-1 INV-RANGE-FINALIZE-1
- named forbidden behaviors (4): FORBID-LIST-IMPLICIT-EXTEND-1 FORBID-LIST-KBD-1 FORBID-LIST-KBD-2 FORBID-LIST-KBD-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 62,63,64,74,75,76,214,219

### SPEC-HAL-136-Transactional-Selection-and-Commit

- path: `docs/specs/SPEC-HAL-136-Transactional-Selection-and-Commit.md`
- title: SPEC-HAL-136: Transactional Selection and Explicit Commit Semantics
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Interaction semantics (widget-level, non-render)`
    - `**Scope:** `List`, `Table`, future multi-item selectors`
    - `**Depends on:** SPEC-HAL-135`
- named invariants (34): INV-RANGE-FINALIZE-1 INV-SEL-TXN-CANCEL-1 INV-SEL-TXN-COMMIT-1 INV-SEL-TXN-COMMIT-2 INV-SEL-TXN-COMMIT-3 INV-SEL-TXN-CONTROL-1 INV-SEL-TXN-CONTROL-2 INV-SEL-TXN-CONTROL-3 INV-SEL-TXN-DRAG-1 INV-SEL-TXN-DRAG-2 INV-SEL-TXN-KBD-1 INV-SEL-TXN-KBD-2 INV-SEL-TXN-KBD-3 INV-SEL-TXN-KBD-4 INV-SEL-TXN-KBD-5 INV-SEL-TXN-LIFE-1 INV-SEL-TXN-LIFE-2 INV-SEL-TXN-LIFE-3 INV-SEL-TXN-LIFE-4 INV-SEL-TXN-LIFE-5 INV-SEL-TXN-ORDER-1 INV-SEL-TXN-ORDER-2 INV-SEL-TXN-ORDER-3 INV-SEL-TXN-ORDER-4 INV-SEL-TXN-PERF-1 INV-SEL-TXN-POINTER-1 INV-SEL-TXN-POINTER-2 INV-SEL-TXN-STATE-1 INV-SEL-TXN-STATE-2 INV-SEL-TXN-STATE-3 INV-SEL-TXN-STATE-4 INV-TRX-ADD-1 INV-TRX-ANCHOR-1 INV-TRX-ANCHOR-2
- named forbidden behaviors (3): FORBID-SEL-TXN-DESTRUCTIVE-CLICK FORBID-SEL-TXN-HIDDEN-STATE FORBID-SEL-TXN-IMPLICIT-COMMIT
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 71,74,81,128,152,160,186,195,196,209,236,268,275,291,294,303,306,330

### SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract

- path: `docs/specs/SPEC-HAL-137-Overlay-Stack-Hardening-and-Modal-Contract.md`
- title: SPEC-HAL-137: Overlay Stack Hardening and Modal Contract
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Engine coordination (event routing, focus, capture, overlay stacking)`
    - `**Scope:** Overlays: modal dialogs, popovers, menus, tooltips, transient panels`
    - `**Depends on:** SPEC-HAL-018, SPEC-HAL-122, SPEC-HAL-123, SPEC-HAL-127, SPEC-HAL-128`
- named invariants (28): INV-OVL-CAPS-1 INV-OVL-CAPTURE-1 INV-OVL-CAPTURE-2 INV-OVL-ESC-1 INV-OVL-ESC-2 INV-OVL-FOCUS-OPEN-1 INV-OVL-FOCUS-OPEN-2 INV-OVL-FOCUS-RESTORE-1 INV-OVL-FOCUS-RESTORE-2 INV-OVL-FOCUS-TRAP-1 INV-OVL-ID-1 INV-OVL-ID-2 INV-OVL-INPUT-1 INV-OVL-INPUT-2 INV-OVL-INPUT-3 INV-OVL-KIND-1 INV-OVL-KIND-2 INV-OVL-KIND-3 INV-OVL-KIND-4 INV-OVL-LIFE-1 INV-OVL-OUTSIDE-1 INV-OVL-OUTSIDE-2 INV-OVL-SCHED-1 INV-OVL-SCHED-2 INV-OVL-SCHED-3 INV-OVL-STACK-1 INV-OVL-STACK-2 INV-OVL-STACK-3
- named forbidden behaviors (6): FORBID-OVL-CAPTURE-CROSS-MODAL FORBID-OVL-ESC-AMBIG FORBID-OVL-FOCUS-LEAK FORBID-OVL-REENTRANT-CLOSE FORBID-OVL-SHARED-MUT FORBID-OVL-WIDGET-STACK
- unnamed binding-verb lines: none

### SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement

- path: `docs/specs/SPEC-HAL-137B-Overlay-Focus-Capture-and-Modal-Boundary-Enforcement.md`
- title: SPEC-HAL-137B: Overlay Focus, Capture, and Modal Boundary Enforcement
- status (verbatim): `**Status:** Binding / Enforcement`
- header fields (verbatim):
    - `**Layer:** Engine (input routing, focus, capture)`
    - `**Scope:** Runtime overlay behavior (modal correctness)`
    - `**Depends on:** SPEC-HAL-127, SPEC-HAL-128, SPEC-HAL-137`
- named invariants (12): INV-OVL-CAPTURE-CANCEL-1 INV-OVL-CAPTURE-CANCEL-2 INV-OVL-CAPTURE-CANCEL-3 INV-OVL-ESCAPE-ORDER-1 INV-OVL-FOCUS-RESTORE-1 INV-OVL-FOCUS-RESTORE-2 INV-OVL-FOCUS-RESTORE-3 INV-OVL-FOCUS-RESTORE-4 INV-OVL-FOCUS-RESTORE-5 INV-OVL-FOCUS-TRAP-PARITY-1 INV-OVL-FOCUS-TRAP-POINTER-1 INV-OVL-FOCUS-TRAP-POINTER-2
- named forbidden behaviors (3): FORBID-OVL-CAPTURE-SURVIVAL FORBID-OVL-FOCUS-HEURISTIC FORBID-OVL-FOCUS-LEAK
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 59,62,69,72,75,84,95,114,117,127,138,147

### SPEC-HAL-138-Confirmation-and-Validation-Pipeline

- path: `docs/specs/SPEC-HAL-138-Confirmation-and-Validation-Pipeline.md`
- title: SPEC-HAL-138: Confirmation and Validation Pipeline
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Interaction Control Flow (engine-owned)`
    - `**Scope:** Explicit confirmation, cancellation, and validation of user-driven intents`
    - `**Depends on:** SPEC-HAL-127, SPEC-HAL-128, SPEC-HAL-137`
- named invariants (13): INV-CONFIRM-ASK-1 INV-CONFIRM-EMIT-1 INV-CONFIRM-OVERLAY-1 INV-CONFIRM-OVERLAY-2 INV-CONFIRM-PERF-1 INV-CONFIRM-PERF-2 INV-CONFIRM-PERF-3 INV-CONFIRM-RESOLVE-1 INV-CONFIRM-RESOLVE-2 INV-CONFIRM-SELECT-1 INV-CONFIRM-SELECT-2 INV-CONFIRM-VALIDATE-1 INV-CONFIRM-VALIDATE-2
- named forbidden behaviors (2): FORBID-CONFIRM-AUTO-YES FORBID-CONFIRM-WIDGET-LOGIC
- unnamed binding-verb lines: none

### SPEC-HAL-139-Host-OS-Integration-Surface

- path: `docs/specs/SPEC-HAL-139-Host-OS-Integration-Surface.md`
- title: SPEC-HAL-139: OS-Level Integration and System Mediation Contract
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Platform Mediation (engine ↔ operating system)`
    - `**Scope:** Safe, explicit integration with host OS capabilities`
    - `**Depends on:** SPEC-HAL-127, SPEC-HAL-128, SPEC-HAL-137, SPEC-HAL-138`
- named invariants (17): INV-OS-A11Y-1 INV-OS-CAP-1 INV-OS-CLIP-1 INV-OS-CLIP-2 INV-OS-DIALOG-1 INV-OS-DIALOG-2 INV-OS-DND-1 INV-OS-DND-2 INV-OS-IME-1 INV-OS-MENU-1 INV-OS-MENU-2 INV-OS-MENU-3 INV-OS-MENU-4 INV-OS-PERF-1 INV-OS-PERF-2 INV-OS-PERF-3 INV-OS-WINDOW-1
- named forbidden behaviors (4): FORBID-OS-A11Y-MUTATION FORBID-OS-AMBIENT-ACCESS FORBID-OS-BACKDOOR FORBID-OS-IME-WIDGET
- unnamed binding-verb lines: none

### SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation

- path: `docs/specs/SPEC-HAL-140-Focus-vs-Capture-Interaction-Authority-Separation.md`
- title: SPEC-HAL-140: Focus vs Capture — Interaction Authority Separation
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Input & Interaction Model`
    - `**Scope:** Separation of navigational focus and exclusive input authority`
    - `**Depends on:** SPEC-HAL-038, SPEC-HAL-033, SPEC-HAL-131A, SPEC-HAL-128`
- named invariants (14): INV-CAPTURE-DOMAINED INV-CAPTURE-EXCLUSIVE INV-CAPTURE-EXPLICIT-ONLY INV-ESCAPE-RELEASES-CAPTURE INV-ESCAPE-STABLE INV-FOCUS-NO-AUTHORITY INV-FOCUS-STABILITY INV-FOCUS-VISIBILITY-ONLY INV-INTERACT-NO-HIDDEN-STATE INV-INTERACT-NO-SURPRISE INV-KEYBOARD-NO-AUTO-CAPTURE INV-SCROLL-CAPTURE-ONLY INV-SCROLL-NO-FALLTHROUGH INV-SCROLL-NO-HOVER
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 69,72,87,99,105,117,129,161

### SPEC-HAL-141-Rect-Mutation-Authority

- path: `docs/specs/SPEC-HAL-141-Rect-Mutation-Authority.md`
- title: SPEC-HAL-141: Rect Mutation Authority — Geometry Governance
- status (verbatim): `**Status:** Implemented / Binding`
- header fields (verbatim):
    - `**Layer:** Layout & Geometry Substrate`
    - `**Scope:** Authorization and ownership of all rect mutations`
    - `**Depends on:** SPEC-HAL-008, SPEC-HAL-024, SPEC-HAL-026, SPEC-HAL-078, SPEC-HAL-078A, SPEC-HAL-078B, SPEC-HAL-140`
- named invariants (18): INV-RECT-ANIM-CONSTRAINT-ONLY INV-RECT-ANIM-NO-DESYNC INV-RECT-ANIM-NO-RAW-MUTATION INV-RECT-AUTH-ENFORCED INV-RECT-AUTH-INSPECTABLE INV-RECT-LAYOUT-DETERMINISTIC INV-RECT-LAYOUT-EXCLUSIVE INV-RECT-LAYOUT-ONLY INV-RECT-NO-EXTRA-PASSES INV-RECT-NO-IMPLICIT-TRANSFER INV-RECT-NO-SKIP INV-RECT-O INV-RECT-SCROLL-AUTHORIZED INV-RECT-SCROLL-NO-LAYOUT-MUTATION INV-RECT-SCROLL-PROJECTION-ONLY INV-RECT-TRANSITION-BOUNDED INV-RECT-TRANSITION-EXPLICIT INV-RECT-TRANSITION-TEMPORAL
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 79,91,121,127,143,165

### SPEC-HAL-142-Visual-vs-Interaction-State-Separation

- path: `docs/specs/SPEC-HAL-142-Visual-vs-Interaction-State-Separation.md`
- title: SPEC-HAL-142: Visual State vs Interaction State — Explicit Separation
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Interaction & Rendering Model`
    - `**Scope:** Separation of visual presentation state from interaction logic state`
    - `**Depends on:** SPEC-HAL-038, SPEC-HAL-052, SPEC-HAL-107, SPEC-HAL-135, SPEC-HAL-140, SPEC-HAL-141`
- named invariants (16): INV-ANIM-CONSUMES-VISUALS INV-ANIM-NO-LOGIC INV-FOCUS-NO-VISUAL-INFERENCE INV-HIGHLIGHT-NO-LOGIC INV-HOVER-NO-AUTHORITY INV-HOVER-NO-INTERACT INV-INTERACT-AUTH-ONLY INV-INTERACT-EXPLICIT INV-LOGIC-TESTABLE-HEADLESS INV-SELECTION-INDEPENDENT INV-STATE-DETERMINISTIC INV-STATE-NO-FEEDBACK INV-VISUAL-DERIVED INV-VISUAL-FOCUS-NOT-AUTH INV-VISUAL-NO-ASSERTIONS INV-VISUAL-READONLY
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 44,71,89,92,101,104,113,116,125,128,137,147,150

### SPEC-HAL-142A-Visual-vs-Interaction-State-Enforcement

- path: `docs/specs/SPEC-HAL-142A-Visual-vs-Interaction-State-Enforcement.md`
- title: SPEC-HAL-142A: Visual vs Interaction State — Enforcement and Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Interaction Engine / State Model`
    - `**Scope:** Mechanical enforcement of visual vs interaction state separation`
    - `**Depends on:** SPEC-HAL-142, SPEC-HAL-038, SPEC-HAL-079, SPEC-HAL-100`
- named invariants (11): INV-FOCUS-VISUAL-INDEPENDENT INV-HOVER-NO-AUTHORITY INV-PROJECTION-ONLY INV-SELECTION-INTERACT-ONLY INV-SELECTION-VISUAL-DECOUPLE-1 INV-STATE-STORAGE-1 INV-STATE-STORAGE-2 INV-STATE-UPDATE-1 INV-STATE-UPDATE-2 INV-VIS-INT-SEP-1 INV-VIS-INT-SEP-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 54,57,69,86,89,94,97,118,121,128,131,137

### SPEC-HAL-143-Navigation-Cursor-Semantics

- path: `docs/specs/SPEC-HAL-143-Navigation-Cursor-Semantics.md`
- title: SPEC-HAL-143: Navigation Cursor — Engine-Level Semantic Target
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Input & Interaction Model`
    - `**Scope:** Definition and governance of the navigation cursor as a first-class concept`
    - `**Depends on:** SPEC-HAL-038, SPEC-HAL-107, SPEC-HAL-135, SPEC-HAL-140, SPEC-HAL-142`
- named invariants (15): INV-ACTIVATE-CURSOR-TARGET INV-CURSOR-DETERMINISTIC INV-CURSOR-EXPLICIT INV-CURSOR-NE-FOCUS INV-CURSOR-NO-RENDER-DEPENDENCY INV-CURSOR-SINGLETON INV-CURSOR-STABLE INV-CURSOR-TESTABLE INV-FOCUS-NE-CURSOR INV-HOVER-NO-CURSOR INV-KBD-MOVES-CURSOR INV-POINTER-SETS-CURSOR INV-RANGE-ANCHOR-CURSOR INV-RENDER-NO-CURSOR-LOGIC INV-SELECTION-REF-CURSOR
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 76,79,88,91,106,115,141,150,153,160

### SPEC-HAL-144-Intent-Routing-and-Provenance

- path: `docs/specs/SPEC-HAL-144-Intent-Routing-and-Provenance.md`
- title: SPEC-HAL-144: Intent Routing Contracts — Provenance and Authority
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Input & Interaction Model`
    - `**Scope:** Formal routing, ownership, and authority of user intent`
    - `**Depends on:** SPEC-HAL-033, SPEC-HAL-038, SPEC-HAL-140, SPEC-HAL-143`
- named invariants (15): INV-ACT-INTENT-EXPLICIT INV-EDIT-INTENT-FOCUS INV-INTENT-AUTHORITY-1 INV-INTENT-DETERMINISTIC INV-INTENT-NO-AMBIGUITY INV-INTENT-NO-BUBBLE INV-INTENT-NO-FALLBACK INV-INTENT-O INV-INTENT-PROVENANCE-1 INV-INTENT-REJECT-OBSERVABLE INV-INTENT-REJECT-STOP INV-INTENT-ROUTE-EXPLICIT INV-NAV-INTENT-CURSOR INV-SCROLL-INTENT-CAPTURE INV-SEL-INTENT-AUTH
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 66,69,77,86,104,107,122,142,171,174,204,207

### SPEC-HAL-145-Layout-Transitions-and-Reflow-Authority

- path: `docs/specs/SPEC-HAL-145-Layout-Transitions-and-Reflow-Authority.md`
- title: SPEC-HAL-145: Layout Transitions and Reflow — Authority Model
- status (verbatim): `**Status:** Implemented / Binding`
- header fields (verbatim):
    - `**Layer:** Layout & Geometry Engine`
    - `**Scope:** Authority, ownership, and legality of layout transitions and reflow`
    - `**Depends on:** SPEC-HAL-008, SPEC-HAL-026, SPEC-HAL-078, SPEC-HAL-142, SPEC-HAL-142A`
- named invariants (14): INV-ANIM-NO-LAYOUT INV-ANIM-PURE-PROJECTION INV-GEOM-NO-HIDDEN-WORK INV-GEOM-OWNERSHIP-O1 INV-LAYOUT-ATOMIC INV-LAYOUT-AUTH-ONLY INV-LAYOUT-NO-TWEEN INV-REFLOW-CANCELS-TRANSITION INV-REFLOW-TRIGGERS INV-SCROLL-POST-LAYOUT INV-SCROLL-VIEWPORT-ONLY INV-TRANSITION-BOUNDED INV-TRANSITION-EXPLICIT INV-TRANSITION-NO-RECOMPUTE
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 93,113,122,136,157,187,190

### SPEC-HAL-146-Temporal-Ownership-of-Geometry

- path: `docs/specs/SPEC-HAL-146-Temporal-Ownership-of-Geometry.md`
- title: SPEC-HAL-146: Temporal Ownership of Geometry
- status (verbatim): `**Status:** Satisfied by Enforcement`
- header fields (verbatim):
    - `**Layer:** Geometry, Layout, Animation Timing`
    - `**Scope:** Time-scoped ownership of geometric state and transitions`
    - `**Depends on:** SPEC-HAL-008, SPEC-HAL-026, SPEC-HAL-078, SPEC-HAL-145`
- named invariants (12): INV-FRAME-ORDERING INV-REFLOW-CANCELS-TIME INV-REFLOW-NO-BLEND INV-TIME-ENTER-ANIM INV-TIME-ENTER-LAYOUT INV-TIME-ENTER-TRANSITION INV-TIME-ENTER-VIEWPORT INV-TIME-EXIT-ANIM INV-TIME-EXIT-REFLOW INV-TIME-EXIT-TRANSITION INV-TIME-INSPECTABLE INV-TIME-OWNERSHIP-O1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 95,118,135,167,170

### SPEC-HAL-147-Animation-as-Authorized-State-Interpolation

- path: `docs/specs/SPEC-HAL-147-Animation-as-Authorized-State-Interpolation.md`
- title: SPEC-HAL-147: Animation as Authorized State Interpolation
- status (verbatim): `**Status:** Satisfied by Enforcement`
- header fields (verbatim):
    - `**Layer:** Animation, Geometry Projection`
    - `**Scope:** Animation constrained to authorized geometry states only`
    - `**Depends on:** SPEC-HAL-021, SPEC-HAL-078, SPEC-HAL-145, SPEC-HAL-146`
- named invariants (8): INV-ANIM-ENDPOINT-AUTH INV-ANIM-NO-HITTEST INV-ANIM-NO-INPUT INV-ANIM-O1 INV-ANIM-PURE INV-ANIM-REFLOW-CANCEL INV-ANIM-REPLAYABLE INV-ANIM-TEMPORAL-SECONDARY
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 61,80,92,112,115,147

### SPEC-HAL-148-Stable-Widget-Identity

- path: `docs/specs/SPEC-HAL-148-Stable-Widget-Identity.md`
- title: SPEC-HAL-148: Stable Widget Identity
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Identity, Diffing, Interaction Continuity`
    - `**Scope:** Stable, authoritative identity for widgets across frames, reflow, and virtualization`
    - `**Depends on:** SPEC-HAL-007, SPEC-HAL-015, SPEC-HAL-035, SPEC-HAL-037, SPEC-HAL-083`
- named invariants (12): INV-WID-ANIM-STABILITY INV-WID-CREATE-ONCE INV-WID-DESTROY-EXPLICIT INV-WID-DETERMINISTIC INV-WID-DIFF-MATCH INV-WID-DIFF-SAFETY INV-WID-INTERACTION-BIND INV-WID-NO-POSITIONAL-COUPLING INV-WID-O1 INV-WID-STABLE INV-WID-UNIQUE INV-WID-VIRT-REMAP-ONLY
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 63,78,89,96,103,109,133,142,151,154,175

### SPEC-HAL-149-Virtualized-Structures-with-Persistent-State

- path: `docs/specs/SPEC-HAL-149-Virtualized-Structures-with-Persistent-State.md`
- title: SPEC-HAL-149: Virtualized Structures with Persistent State
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Structural Virtualization, State Continuity`
    - `**Scope:** Virtualized lists, trees, and grids with stable interaction, focus, and selection state`
    - `**Depends on:** SPEC-HAL-083, SPEC-HAL-135, SPEC-HAL-136, SPEC-HAL-148`
- named invariants (11): INV-VIRT-ANIM-IDENTITY INV-VIRT-DETERMINISTIC INV-VIRT-FOCUS-LOGICAL INV-VIRT-ID-STABLE INV-VIRT-NO-LEAK INV-VIRT-O1-LOOKUP INV-VIRT-RANGE-STABLE INV-VIRT-REUSE-EXPLICIT INV-VIRT-SCROLL-INDEPENDENT INV-VIRT-STATE-PERSIST INV-VIRT-TRX-STABLE
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 69,75,83,93,102,114,116,122,125,128,139,145,148,167,170

### SPEC-HAL-150-Compositor-Authority-and-Limits

- path: `docs/specs/SPEC-HAL-150-Compositor-Authority-and-Limits.md`
- title: SPEC-HAL-150: Compositor Authority and Limits
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Rendering & Composition`
    - `**Scope:** Authority boundaries of the compositor and its interaction with layout, animation, and input`
    - `**Depends on:** SPEC-HAL-040, SPEC-HAL-145, SPEC-HAL-146, SPEC-HAL-147`
- named invariants (13): INV-COMP-ANIM-BOUNDARY INV-COMP-ANIM-CONSISTENT INV-COMP-DETERMINISTIC INV-COMP-FAIL-LOUD INV-COMP-INSPECTABLE INV-COMP-NO-GEOM-OWNERSHIP INV-COMP-NO-HIDDEN-STATE INV-COMP-NO-HITTEST INV-COMP-NO-INTENT INV-COMP-NO-LIES INV-COMP-NO-STATE INV-COMP-O1 INV-COMP-VISUAL-ONLY
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 74,77,80,100,106,115,127,136,138,145,156,157,168,171

### SPEC-HAL-151-Multi-Window-Focus-and-Interaction-Domains

- path: `docs/specs/SPEC-HAL-151-Multi-Window-Focus-and-Interaction-Domains.md`
- title: SPEC-HAL-151: Multi-Window Focus and Interaction Domains
- status (verbatim): `**Status:** IMPLEMENTED (engine-level)`
- header fields (verbatim):
    - `**Layer:** Windowing & Interaction Model`
    - `**Scope:** Focus, capture, and interaction isolation across multiple windows`
    - `**Depends on:** SPEC-HAL-038, SPEC-HAL-140, SPEC-HAL-142, SPEC-HAL-150`
- named invariants (18): INV-151-ACTIVE-WINDOW-GATE INV-151-DOMAIN-ISOLATION INV-151-FOCUS-TEARDOWN INV-151-NO-GLOBAL-ROUTING-STATE INV-151-PRIMARY-ONLY INV-151-WINDOW-ORIGIN INV-WIN-CAPTURE-LOCAL INV-WIN-CAPTURE-NO-STEAL INV-WIN-CAPTURE-NO-TRANSFER INV-WIN-CURSOR-LOCAL INV-WIN-DETERMINISTIC INV-WIN-FOCUS-NO-SHARE INV-WIN-FOCUS-OWNERSHIP INV-WIN-FOCUS-SINGLE INV-WIN-INPUT-ISOLATION INV-WIN-MODAL-EXCLUSIVE INV-WIN-O1 INV-WIN-STATE-PERSISTENCE
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 85,118,121,134,191,194

### SPEC-HAL-152-OS-Event-Ingress-and-Sanitization

- path: `docs/specs/SPEC-HAL-152-OS-Event-Ingress-and-Sanitization.md`
- title: SPEC-HAL-152: OS Event Ingress and Sanitization
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Platform Boundary / Input Ingress`
    - `**Scope:** Ingress, normalization, validation, and rejection of OS-originated events`
    - `**Depends on:** SPEC-HAL-033, SPEC-HAL-038, SPEC-HAL-140, SPEC-HAL-151`
- named invariants (12): INV-OS-CANONICAL-ONLY INV-OS-FOCUS-EXPLICIT INV-OS-NO-ALLOCATION INV-OS-NO-IMPLICIT-CAPTURE INV-OS-NO-IMPLICIT-FOCUS INV-OS-NO-PLATFORM-LEAK INV-OS-NO-RECOVERY INV-OS-O1 INV-OS-SEQUENCE-VALID INV-OS-TEMPORAL-MONOTONIC INV-OS-WINDOW-BOUNDARY INV-OS-WINDOW-VALID
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 85,93,109,116,119,141,142,157,164,167

### SPEC-HAL-153-Selection-Mechanics-Unification-Deferred-Integration-Contract

- path: `docs/specs/SPEC-HAL-153-Selection-Mechanics-Unification-Deferred-Integration-Contract.md`
- title: SPEC-HAL-153 — Selection Mechanics Unification: Deferred Integration Contract
- status (verbatim): `**Status:** Draft (Binding upon acceptance)`
- header fields (verbatim):
    - `**Layer:** Interaction Model / Selection Semantics`
    - `**Scope:** List, ListView, TreeView, and all selection-capable collection widgets`
    - `**Depends on:** SPEC-HAL-118*, SPEC-HAL-038, SPEC-HAL-033, SPEC-HAL-128, SPEC-HAL-140`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 62

### SPEC-HAL-154-Sealed-After-Layout-Deferred-Wiring-Contract

- path: `docs/specs/SPEC-HAL-154-Sealed-After-Layout-Deferred-Wiring-Contract.md`
- title: SPEC-HAL-154 — Sealed After Layout Deferred Wiring Contract
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Core Widget Construction / Structural Integrity`
    - `**Scope:** Composite widgets that require post-mount NodeId wiring`
    - `**Depends on:** Core widget/tree APIs (NodeId), Layout pass semantics`
- named invariants (5): INV-SEAL-1 INV-SEAL-2 INV-SEAL-3 INV-SEAL-4 INV-SEAL-5
- named forbidden behaviors (3): FORBID-SEAL-1 FORBID-SEAL-2 FORBID-SEAL-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 61,67,78,81,84,111,149

### SPEC-HAL-155-Resizable-Separator-and-Gutter-Interaction-Contract

- path: `docs/specs/SPEC-HAL-155-Resizable-Separator-and-Gutter-Interaction-Contract.md`
- title: SPEC-HAL-155: Resizable Separator & Gutter Interaction Contract
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Layout + Interaction Primitives`
    - `**Scope:** Engine-level layout interaction, not a widget`
    - `**Depends on:** SPEC-HAL-024 (Coordinate Model), SPEC-HAL-038 (Layout), SPEC-HAL-140 (Focus vs Capture)`
- named invariants (15): INV-SEP-ATTACH-1 INV-SEP-ATTACH-2 INV-SEP-ATTACH-3 INV-SEP-CAP-1 INV-SEP-CAP-2 INV-SEP-FLEX-1 INV-SEP-FLEX-2 INV-SEP-ORIENT-1 INV-SEP-RESIZE-1 INV-SEP-RESIZE-2 INV-SEP-RESIZE-3 INV-SEP-SIZE-1 INV-SEP-TX-1 INV-SEP-TX-2 INV-SEP-WIDGET-1
- named forbidden behaviors (3): FORBID-SEP-1 FORBID-SEP-2 FORBID-SEP-3
- unnamed binding-verb lines: none

### SPEC-HAL-156-Flex-Slot-Resize-Binding-Contract

- path: `docs/specs/SPEC-HAL-156-Flex-Slot-Resize-Binding-Contract.md`
- title: SPEC-HAL-156: Flex Slot Resize Binding Contract
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Layout Engine / Flex System`
    - `**Depends on:** SPEC-HAL-155`
    - `**Scope:** Flex container slot sizing, resize propagation`
- named invariants (11): INV-FLEX-RESIZE-1 INV-FLEX-RESIZE-2 INV-FLEX-RESIZE-3 INV-FLEX-RESIZE-TXN-1 INV-FLEX-RESIZE-TXN-2 INV-FLEX-SIZE-1 INV-FLEX-SIZE-2 INV-FLEX-SIZE-3 INV-GUTTER-BIND-1 INV-GUTTER-BIND-2 INV-GUTTER-BIND-3
- named forbidden behaviors (3): FORBID-FLEX-RESIZE-1 FORBID-FLEX-RESIZE-2 FORBID-FLEX-RESIZE-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 44

### SPEC-HAL-157-PointerDown-Capture-First-Routing-Authority-Contract

- path: `docs/specs/SPEC-HAL-157-PointerDown-Capture-First-Routing-Authority-Contract.md`
- title: SPEC-HAL-157 — PointerDown Capture-First Routing Authority Contract
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Core Event Routing / Input Authority`
    - `**Scope:** PointerDown routing, capture vs projected routing ordering`
    - `**Depends on:** Event phases (Capture / Target / Bubble), WidgetTree hit-testing, Pointer capture manager`
- named invariants (6): INV-PDOWN-AUTH-1 INV-PDOWN-COORD-1 INV-PDOWN-COORD-2 INV-PDOWN-ORDER-1 INV-PDOWN-ORDER-2 INV-PDOWN-ORDER-3
- named forbidden behaviors (5): FORBID-PDOWN-1 FORBID-PDOWN-2 FORBID-PDOWN-3 FORBID-PDOWN-4 FORBID-PDOWN-5
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 51,58,64,65,66,72,82,95,130,136,139,142,145

### SPEC-HAL-158-Layout-Authority-and-Invalidation-Law

- path: `docs/specs/SPEC-HAL-158-Layout-Authority-and-Invalidation-Law.md`
- title: SPEC-HAL-158: Layout Authority and Invalidation Law
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Scope:** Core Layout System, Widget Tree, Text Measurement`
- named invariants (20): INV-DIRTY-1 INV-DIRTY-2 INV-DIRTY-3 INV-DIRTY-4 INV-DIRTY-5 INV-PHASE-1 INV-PHASE-2 INV-PHASE-3 INV-PHASE-4 INV-TEXT-1 INV-TEXT-2 INV-TEXT-3 INV-TEXT-4 INV-TREE-1 INV-TREE-2 INV-TREE-3 INV-TREE-4 INV-ZERO-1 INV-ZERO-2 INV-ZERO-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 23,24,39,40,55,56,71,72,86,87,101,120,121,133,134,149,169,170,181,182,194,195,211,212,232,233,239,240,257,258,273,274,290,291,306,307,319,320,348,351,352

### SPEC-HAL-158A-Layout-Law-Violation-Matrix

- path: `docs/specs/SPEC-HAL-158A-Layout-Law-Violation-Matrix.md`
- title: SPEC-HAL-158A: Layout Law Violation Matrix
- status (verbatim): `**Status:** Draft`
- named invariants (20): INV-DIRTY-1 INV-DIRTY-2 INV-DIRTY-3 INV-DIRTY-4 INV-DIRTY-5 INV-PHASE-1 INV-PHASE-2 INV-PHASE-3 INV-PHASE-4 INV-TEXT-1 INV-TEXT-2 INV-TEXT-3 INV-TEXT-4 INV-TREE-1 INV-TREE-2 INV-TREE-3 INV-TREE-4 INV-ZERO-1 INV-ZERO-2 INV-ZERO-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 275,276,300,301,302,303,304,312,338,378

### SPEC-HAL-158B-Dirty-Authority-Contract

- path: `docs/specs/SPEC-HAL-158B-Dirty-Authority-Contract.md`
- title: SPEC-HAL-158B: Dirty Authority Contract Resolution
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-158 (Layout Invalidation Law)`
- named invariants (3): INV-DIRTY-LIST-1 INV-DIRTY-SCROLL-1 INV-DIRTY-TEXT-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 57,80,86,105,124,125,133,134,146,154,155,156,168

### SPEC-HAL-159-Text-Ownership-and-Layout-Authority

- path: `docs/specs/SPEC-HAL-159-Text-Ownership-and-Layout-Authority.md`
- title: SPEC-HAL-XXX — Text Ownership and Layout Authority
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Core Architecture / Layout Authority`
- named invariants (5): INV-TEXT-OWNERSHIP-1 INV-TEXT-OWNERSHIP-2 INV-TEXT-OWNERSHIP-3 INV-TEXT-OWNERSHIP-4 INV-TEXT-OWNERSHIP-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 71,79,87,99,102,108,130,162

### SPEC-HAL-160-High-Throughput-Interactive-Text-Log-Substrate

- path: `docs/specs/SPEC-HAL-160-High-Throughput-Interactive-Text-Log-Substrate.md`
- title: SPEC-HAL-160 — High-Throughput Interactive Text Log Substrate
- status (verbatim): `**Status:** Draft (Exploratory / Future)`
- header fields (verbatim):
    - `**Layer:** Core Architecture / Text & Data Presentation`
- named invariants (6): INV-LOG-160-1 INV-LOG-160-2 INV-LOG-160-3 INV-LOG-160-4 INV-LOG-160-5 INV-LOG-160-6
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 85,93,101,109,117,125

### SPEC-HAL-161-Cross-Window-Communication-and-Signals

- path: `docs/specs/SPEC-HAL-161-Cross-Window-Communication-and-Signals.md`
- title: SPEC-HAL-161 — Cross-Window Communication and Signals
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Core / Engine Substrate`
    - `**Scope:** Engine-internal cross-window and cross-domain signaling`
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-082A, SPEC-HAL-150, SPEC-HAL-151, SPEC-HAL-152`
- named invariants (8): INV-XWIN-001 INV-XWIN-002 INV-XWIN-003 INV-XWIN-004 INV-XWIN-005 INV-XWIN-006 INV-XWIN-007 INV-XWIN-008
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 272,275,278,281,284,287,290,293

### SPEC-HAL-162-Window-and-Domain-Lifecycle-and-Signal-Teardown

- path: `docs/specs/SPEC-HAL-162-Window-and-Domain-Lifecycle-and-Signal-Teardown.md`
- title: 1. Problem Statement
- status (verbatim): `**Status:** CLOSED / Binding`
- header fields (verbatim):
    - `**Layer:** Core / Engine Substrate`
    - `**Scope:** WindowId and InteractionDomainId lifecycle, signal teardown semantics`
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-082A, SPEC-HAL-151, SPEC-HAL-161`
- named invariants (8): INV-BG-PREPASS INV-LIFE-001 INV-LIFE-002 INV-LIFE-003 INV-LIFE-004 INV-LIFE-005 INV-LIFE-006 INV-LIFE-007
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 145,160,163,166,169,175,178,260

### SPEC-HAL-163-Surface-Scoped-Scene-Partitioning

- path: `docs/specs/SPEC-HAL-163-Surface-Scoped-Scene-Partitioning.md`
- title: SPEC-HAL-163: Surface-Scoped Scene Partitioning (FOUNDATION)
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Rendering / Scene Architecture`
    - `**Scope:** Scene construction, background prepass, multi-surface rendering`
    - `**Depends on:**`
- named invariants (6): INV-BG-TEXT-COHERENCE INV-SCENE-001 INV-SCENE-002 INV-SCENE-003 INV-SCENE-004 INV-SCENE-005
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-164-TabularSubstrate-Root-Abstraction-and-Invariants

- path: `docs/specs/SPEC-HAL-164-TabularSubstrate-Root-Abstraction-and-Invariants.md`
- title: SPEC-HAL-164: TabularSubstrate — Root Abstraction and Invariants
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Widget / Structural Composition`
    - `**Depends on:**`
    - `**Supersedes:** SPEC-HAL-117, SPEC-HAL-118*, SPEC-HAL-114 (as substrate)`
    - `**Extended by:** SPEC-HAL-353 for the data-layer/substrate order-authority split in SPEC-HAL-188-backed consumers`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-165-TabularSubstrate-Column-Model

- path: `docs/specs/SPEC-HAL-165-TabularSubstrate-Column-Model.md`
- title: SPEC-HAL-165: TabularSubstrate — Column Model and Geometry Resolution
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Structural Geometry / Layout Authority`
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-166-TabularSubstrate-Header-Domain

- path: `docs/specs/SPEC-HAL-166-TabularSubstrate-Header-Domain.md`
- title: SPEC-HAL-166: TabularSubstrate — Header Domain
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Structural Domains / Interaction Routing`
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-167-TabularSubstrate-Body-and-Row-Projection

- path: `docs/specs/SPEC-HAL-167-TabularSubstrate-Body-and-Row-Projection.md`
- title: SPEC-HAL-167: TabularSubstrate — Body Domain and Row Projection
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Structural Domains / Virtualization Projection`
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-168-TabularSubstrate-Horizontal-Geometry-Resolution

- path: `docs/specs/SPEC-HAL-168-TabularSubstrate-Horizontal-Geometry-Resolution.md`
- title: SPEC-HAL-168: TabularSubstrate — Horizontal Geometry Resolution
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Layout Authority / Geometry Resolution`
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-169-TabularSubstrate-Column-Resize-Interaction-Contract

- path: `docs/specs/SPEC-HAL-169-TabularSubstrate-Column-Resize-Interaction-Contract.md`
- title: SPEC-HAL-169: TabularSubstrate — Column Resize Interaction Contract
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Interaction / Intent Routing (Non-Mutating)`
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-170-TabularSubstrate-Column-Separators-and-Visual-Guides

- path: `docs/specs/SPEC-HAL-170-TabularSubstrate-Column-Separators-and-Visual-Guides.md`
- title: SPEC-HAL-170: TabularSubstrate — Column Separators and Visual Guides
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Structural Visualization (Non-Authoritative)`
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-171-TabularSubstrate-Sort-and-Header-Affordances

- path: `docs/specs/SPEC-HAL-171-TabularSubstrate-Sort-and-Header-Affordances.md`
- title: SPEC-HAL-171: TabularSubstrate — Sort and Header Affordances
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Interaction Affordance / Intent Emission (Non-Mutating)`
    - `**Depends on:**`
    - `**Extended by:** SPEC-HAL-353 for provider-authoritative multi-column sorting in ListView and other SPEC-HAL-188-backed consumers`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-172-Tree-Projection-over-TabularSubstrate

- path: `docs/specs/SPEC-HAL-172-Tree-Projection-over-TabularSubstrate.md`
- title: SPEC-HAL-172: Tree Projection over TabularSubstrate
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Structural Projection / Indentation Semantics`
    - `**Depends on:**`
    - `**Extended by:** SPEC-HAL-353 for provider-authoritative order in SPEC-HAL-188-backed consumers; tree sibling-order`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-173-TabularSubstrate-Cell-Content-Projection-Contract

- path: `docs/specs/SPEC-HAL-173-TabularSubstrate-Cell-Content-Projection-Contract.md`
- title: SPEC-HAL-173: TabularSubstrate — Cell Content Projection Contract
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Content Projection / Virtualization-Safe Embedding`
    - `**Depends on:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model

- path: `docs/specs/SPEC-HAL-174-TabularSubstrate-Inline-Editing-Lifecycle-and-Intent-Model.md`
- title: SPEC-HAL-174: TabularSubstrate — Inline Editing Lifecycle and Intent Model
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Interaction Semantics / Intent Routing (Non-Mutating)`
    - `**Depends on:**`
- named invariants (7): INV-174-1 INV-174-2 INV-174-3 INV-174-4 INV-174-5 INV-174-6 INV-174-7
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-174A-Deferred-Comparator-Application-During-Edit

- path: `docs/specs/SPEC-HAL-174A-Deferred-Comparator-Application-During-Edit.md`
- title: SPEC-HAL-174A: Deferred Comparator Application During Edit
- status (verbatim): `**Status:** Binding Addendum`
- header fields (verbatim):
    - `**Scope:** TabularSubstrate sort + edit interaction`
    - `**Extends:** SPEC-HAL-174 (Edit Authority), SPEC-HAL-171 (Sort Semantics)`
- named invariants (3): INV-EDIT-ORDER-1 INV-EDIT-ORDER-2 INV-EDIT-ORDER-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-175-TabularSubstrate-Cell-Focus-and-Navigation-Semantics

- path: `docs/specs/SPEC-HAL-175-TabularSubstrate-Cell-Focus-and-Navigation-Semantics.md`
- title: SPEC-HAL-175: TabularSubstrate — Cell Focus and Navigation Semantics
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Focus Projection / Navigation Semantics`
    - `**Depends on:**`
    - `**Extended by:** SPEC-HAL-353 for navigation over provider-confirmed revision-scoped order windows in`
- named invariants (9): INV-175-1 INV-175-2 INV-175-3 INV-175-4 INV-175-5 INV-175-6 INV-175-7 INV-175-8 INV-175-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 33

### SPEC-HAL-176-Explicit-Keyboard-Authority-Modes

- path: `docs/specs/SPEC-HAL-176-Explicit-Keyboard-Authority-Modes.md`
- title: SPEC-HAL-176: Explicit Keyboard Authority Modes
- status (verbatim): `**Status:** Design / Binding`
- header fields (verbatim):
    - `**Layer:** Interaction / Input Semantics / Focus Authority`
    - `**Scope:** Keyboard routing modes, authority transitions, spatial navigation, hierarchical capture`
    - `**Depends on:**`
- named invariants (20): INV-ACT-ID-1 INV-F0 INV-F3 INV-F8 INV-F9 INV-KBD-MODE-1 INV-KBD-MODE-10 INV-KBD-MODE-2 INV-KBD-MODE-3 INV-KBD-MODE-4 INV-KBD-MODE-5 INV-KBD-MODE-6 INV-KBD-MODE-7 INV-KBD-MODE-8 INV-KBD-MODE-9 INV-SPATIAL-1 INV-SPATIAL-2 INV-SPATIAL-3 INV-SPATIAL-4 INV-SPATIAL-5
- named forbidden behaviors (5): FORBID-KBD-ESCAPE-SEMANTICS FORBID-KBD-HEURISTIC-ROUTING FORBID-KBD-IMPLICIT-CAPTURE FORBID-KBD-MODE-BYPASS FORBID-KBD-NAV-MUTATION
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 338

### SPEC-HAL-177-Deferred-Intent-Queue-Semantics

- path: `docs/specs/SPEC-HAL-177-Deferred-Intent-Queue-Semantics.md`
- title: SPEC-HAL-177: Deferred Intent Queue Semantics for TabularSubstrate
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Scope:** TabularSubstrate intent infrastructure`
    - `**Depends on:** SPEC-HAL-174 (Edit Authority)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-178-TabularSubstrate-Selection-Semantics

- path: `docs/specs/SPEC-HAL-178-TabularSubstrate-Selection-Semantics.md`
- title: SPEC-HAL-178: TabularSubstrate — Row Selection Semantics
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Layer:** Engine / Interaction Semantics`
    - `**Depends on:** SPEC-HAL-174 (Edit Authority), SPEC-HAL-175 (Focus Semantics)`
    - `**Amended by:** SPEC-HAL-347 for current ListView storage only. ListView stores its single `OrderedSelectionState<RowId>` in `ListViewCore`, as recorded by SPEC-HAL-262, and mutates it only through the shared reducer. The selection semantics and single-authority laws in this SPEC remain binding; obsolete `substrate.ordered_selection()` storage/accessor wording does not require a second selection state in current ListView.`
    - `**Extended by:** SPEC-HAL-353 for range/ordered selection over provider-confirmed revision-scoped order windows in`
- named invariants (13): INV-178-1 INV-178-2 INV-178-3 INV-178-4 INV-178-5 INV-178-6 INV-178-7 INV-178-8 INV-178-9 INV-SEL-1 INV-SEL-4 INV-TAB-SEL-1 INV-TAB-SEL-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 145

### SPEC-HAL-179-Canonical-Row-Centric-ListView

- path: `docs/specs/SPEC-HAL-179-Canonical-Row-Centric-ListView.md`
- title: SPEC-HAL-179: Canonical Row-Centric ListView
- status (verbatim): `**Status:** Draft (Foundational)`
- header fields (verbatim):
    - `**Layer:** Core Widget / Interaction Component`
    - `**Scope:** ListView identity, responsibility, and boundaries`
    - `**Supersedes:** None (first lawful definition of ListView in Halcyon)`
    - `**Amended by:** SPEC-HAL-348, which admits an absent presentation header for redundant single-column and dense surfaces while preserving the closed composite and all owner-authored body geometry.`
    - `**Amended by:** SPEC-HAL-353, which assigns sort meaning, execution, applied state, and provider order to the data layer`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 142,144,156,203

### SPEC-HAL-179A-ListView-Column-Interaction-and-Demo-Constraints

- path: `docs/specs/SPEC-HAL-179A-ListView-Column-Interaction-and-Demo-Constraints.md`
- title: SPEC-HAL-179A: Column Interaction, Resizing, Sorting, and Demo Constraints
- status (verbatim): `**Status:** Draft (Amendment)`
- header fields (verbatim):
    - `**Layer:** Core Widget / Interaction Component`
    - `**Scope:** Column interaction intent mapping and demo constraints`
    - `**Amends:** SPEC-HAL-179 (Canonical ListView Component)`
    - `**Amended by:** SPEC-HAL-353 (provider-authoritative sorting and ordered projection)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 112

### SPEC-HAL-180-Column-System

- path: `docs/specs/SPEC-HAL-180-Column-System.md`
- title: SPEC-HAL-180: Column System (Horizontal Partition Authority)
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Widget Subsystems / Layout Consumer`
    - `**Scope:** ListView, TabularView, TreeView, all row-based tabular views`
    - `**Depends on:** SPEC-HAL-141, SPEC-HAL-158, SPEC-HAL-038, SPEC-HAL-079`
- named invariants (19): INV-CELL-PROJ-1 INV-COL-AUTH-1 INV-COL-AUTH-2 INV-COL-ELASTIC-1 INV-COL-ELASTIC-2 INV-COL-HIT-1 INV-COL-ID-1 INV-COL-ID-2 INV-COL-ORDER-1 INV-COL-ORDER-2 INV-COL-PERSIST-1 INV-COL-RESIZE-1 INV-COL-RESIZE-2 INV-COL-RESIZE-3 INV-COL-RESIZE-4 INV-COL-SIZE-1 INV-COL-SIZE-2 INV-COL-WIDTH-1 INV-COL-WIDTH-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 62,64,68,76,92,101,126,136,139,146,185,215,225,249,254,268,283,284,292

### SPEC-HAL-181-Row-Column-Widget-Binding-Model

- path: `docs/specs/SPEC-HAL-181-Row-Column-Widget-Binding-Model.md`
- title: SPEC-HAL-181: Row–Column–Widget Binding Model
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Core Widget / Interaction Subsystems`
    - `**Scope:** ListView, TreeView, all row-centric tabular views`
    - `**Depends on:** SPEC-HAL-179, SPEC-HAL-180, SPEC-HAL-167, SPEC-HAL-173, SPEC-HAL-178, SPEC-PM-001`
- named invariants (6): INV-BIND-EDIT-1 INV-BIND-OWN-1 INV-BIND-REORDER-1 INV-BIND-VIRT-1 INV-CELL-BIND-1 INV-WIDGET-OWN-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 61,67,90,174,181

### SPEC-HAL-182-Column-Reorder-Semantics

- path: `docs/specs/SPEC-HAL-182-Column-Reorder-Semantics.md`
- title: SPEC-HAL-182: Column Reorder Semantics
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** TabularSubstrate Column System / Interaction Law`
    - `**Scope:** ListView, TabularView, TreeView projections`
    - `**Depends on:** SPEC-HAL-164, SPEC-HAL-165, SPEC-HAL-168, SPEC-HAL-169, SPEC-HAL-177, SPEC-HAL-180, SPEC-HAL-181`
- named invariants (7): INV-COL-REORDER-AUTH-1 INV-COL-REORDER-BIND-1 INV-COL-REORDER-CAP-1 INV-COL-REORDER-EDIT-1 INV-COL-REORDER-GEOM-1 INV-COL-REORDER-ORIGIN-1 INV-COL-REORDER-SORT-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 55,68,72,78,129,147,149,150,160,191

### SPEC-HAL-183-ListView-Row-Height-Model

- path: `docs/specs/SPEC-HAL-183-ListView-Row-Height-Model.md`
- title: SPEC-HAL-183: ListView Row Height Model
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** TabularSubstrate Row System / Layout Consumer Law`
    - `**Scope:** ListView, TreeView projection over ListView, any virtualized row collection`
    - `**Depends on:** SPEC-HAL-164, SPEC-HAL-179, SPEC-HAL-167, SPEC-HAL-158, SPEC-HAL-141, SPEC-PM-001`
- named invariants (8): INV-ROW-H-AUTH-1 INV-ROW-H-CONTENT-1 INV-ROW-H-CONTENT-2 INV-ROW-H-MODE-1 INV-ROW-H-MODE-2 INV-ROW-H-PHASE-1 INV-ROW-H-VIRT-1 INV-ROW-H-VIRT-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 61,63,69,77,85,95,96,97,110,126,138

### SPEC-HAL-184-ListView-Focus-Entry-and-Exit-Rules

- path: `docs/specs/SPEC-HAL-184-ListView-Focus-Entry-and-Exit-Rules.md`
- title: SPEC-HAL-184: ListView Focus Entry and Exit Rules
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Interaction / Focus Law`
    - `**Scope:** ListView, TabularView-backed row-centric views, TreeView projection`
    - `**Depends on:** SPEC-HAL-179, SPEC-HAL-175, SPEC-HAL-038, SPEC-HAL-181, SPEC-HAL-183`
- named invariants (11): INV-FOCUS-EDIT-1 INV-FOCUS-ENTRY-1 INV-FOCUS-ENTRY-2 INV-FOCUS-ENTRY-3 INV-FOCUS-EXIT-1 INV-FOCUS-EXIT-2 INV-FOCUS-LV-1 INV-FOCUS-NAV-1 INV-FOCUS-NAV-2 INV-FOCUS-STAB-1 INV-FOCUS-STAB-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 41,42,61,67,69,94,100,119,157,173,179

### SPEC-HAL-185-ListView-Persistence-Scope-Law

- path: `docs/specs/SPEC-HAL-185-ListView-Persistence-Scope-Law.md`
- title: SPEC-HAL-185: ListView Persistence Scope Law
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** State / Temporal Consistency Law`
    - `**Scope:** ListView, TreeView projection, any TabularView-backed row-centric component`
    - `**Depends on:** SPEC-HAL-179, SPEC-HAL-180, SPEC-HAL-181, SPEC-HAL-182, SPEC-HAL-183, SPEC-HAL-184, SPEC-HAL-158`
    - `**Amended by:** SPEC-HAL-353 (requested SortSpec persistence and provider-applied-state authority)`
- named invariants (10): INV-PERSIST-ALLOW-1 INV-PERSIST-ALLOW-2 INV-PERSIST-AUTH-1 INV-PERSIST-CONSTR-1 INV-PERSIST-FAIL-1 INV-PERSIST-FOCUS-1 INV-PERSIST-GEOM-1 INV-PERSIST-SEL-1 INV-PERSIST-TIME-1 INV-PERSIST-TIME-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 14,46,54,72,81,109,119,123,159,167,187,195,206,224,231,242

### SPEC-HAL-186-ListView-Header-Body-Footer-Scroll-Partition

- path: `docs/specs/SPEC-HAL-186-ListView-Header-Body-Footer-Scroll-Partition.md`
- title: SPEC-HAL-186: ListView Header / Body / Footer Scroll Partition Law
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Core Widget / Layout Subsystems`
    - `**Scope:** ListView`
    - `**Depends on:** SPEC-HAL-158, SPEC-HAL-168, SPEC-HAL-179, SPEC-HAL-179A, SPEC-HAL-180`
- named invariants (15): INV-PART-COL-1 INV-PART-COL-2 INV-PART-COL-3 INV-PART-HSCROLL-1 INV-PART-HSCROLL-2 INV-PART-HSCROLL-3 INV-PART-HSCROLL-4 INV-PART-INTENT-1 INV-PART-INTENT-2 INV-PART-SPACE-1 INV-PART-SPACE-2 INV-PART-SPACE-3 INV-PART-VSCROLL-1 INV-PART-VSCROLL-2 INV-PART-VSCROLL-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 77,81,97,103,105

### SPEC-HAL-187-Pre-ListView-Lock-In-Laws

- path: `docs/specs/SPEC-HAL-187-Pre-ListView-Lock-In-Laws.md`
- title: SPEC-HAL-187: Pre-ListView Lock-In Laws
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** TabularSubstrate / ListView Authority Boundary`
    - `**Scope:** ListView, TreeView, adapters, demos, tests`
    - `**Depends on:** SPEC-HAL-164, SPEC-HAL-179, SPEC-HAL-180, SPEC-PM-001`
    - `**Amended by:** SPEC-HAL-347 for current ListView selection/focus delegation. ListView hosts one shared-engine `OrderedSelectionState<RowId>` in `ListViewCore` and delegates semantics to `reduce_ordered_selection`; data-authoritative `RowId` order supplies the reducer oracle. This is the SPEC-HAL-262 architecture, not duplicated widget semantics.`
    - `**Amended by:** SPEC-HAL-353 for provider order revisions and bounded revision-scoped RowId windows. A base-order`
- named invariants (2): INV-ROW-BASE-REPLACE INV-ROW-INDEX-EPHEMERAL
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 26,49,51,74,84

### SPEC-HAL-188-Data-Source-and-Mutation-Contracts

- path: `docs/specs/SPEC-HAL-188-Data-Source-and-Mutation-Contracts.md`
- title: SPEC-HAL-188: Data Source & Mutation Contract Layer
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Presentation / Data Boundary`
    - `**Scope:** TabularSubstrate consumers (ListView, TreeView, Grid, PropertyEditor)`
    - `**Amended by:** SPEC-HAL-353 (provider-authoritative sorting, order revisions, and bounded RowId windows)`
- named invariants (1): INV-ROW-BASE-REPLACE
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 17,95,96,187,189,218,220,238,241,453,456,471,481,482,485,491,492,514,519,523,625,627,629,682,699,776,804

### SPEC-HAL-188A-Presentation-Snapshot-Ownership-and-Adapter-Boundary-Clarification

- path: `docs/specs/SPEC-HAL-188A-Presentation-Snapshot-Ownership-and-Adapter-Boundary-Clarification.md`
- title: SPEC-HAL-188A: Presentation Snapshot Ownership and Adapter Boundary Clarification
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Presentation / Data Boundary (Clarification Addendum)`
    - `**Extended by:** SPEC-HAL-353 for revision-scoped bounded RowId order-window snapshots`
    - `**Scope:** All widgets and presentation-layer consumers of adapter-provided data (including ComboBox, menus, palettes, pickers, inspectors)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 59,60,66,72,92,93,97,113,114,149,159,160,170

### SPEC-HAL-189-Row-and-Cell-Reuse-and-Dirty-Flag-Law

- path: `docs/specs/SPEC-HAL-189-Row-and-Cell-Reuse-and-Dirty-Flag-Law.md`
- title: SPEC-HAL-189: Row and Cell Reuse & Dirty-Flag Law
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Lifecycle / Identity Management`
    - `**Scope:** ListView, TreeView, Grid, PropertyEditor, all TabularSubstrate consumers`
    - `**Depends on:** SPEC-HAL-164 (TabularSubstrate), SPEC-HAL-187 (Lock-In Laws), SPEC-HAL-188 (Data Contracts)`
- named invariants (17): INV-189-BASE-ORDER-REPLACED INV-189-CELL-IDENTITY INV-189-CELL-REUSE INV-189-CELLHOST INV-189-CELLS-INVALIDATED INV-189-CLEAN-NOOP INV-189-DIRTY-EXHAUSTIVE INV-189-EXTENT-CHANGED INV-189-FORBIDDEN INV-189-NESTED INV-189-POLICY-INVALIDATED INV-189-RECREATION INV-189-ROW-IDENTITY INV-189-ROW-REUSE INV-189-ROW-STABLE INV-189-ROWHOST INV-189-TESTS
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 36,56,71,103,166,172,212,247,257,278

### SPEC-HAL-190-Authority-Projection-and-Composite-Widget-Coordination

- path: `docs/specs/SPEC-HAL-190-Authority-Projection-and-Composite-Widget-Coordination.md`
- title: SPEC-HAL-190: Authority Projection & Composite Widget Coordination
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Core Architecture / Widget Model`
    - `**Supersedes:** Conceptual scope previously attempted in SPEC-E series`
- named invariants (41): INV-AUTH-ANCESTOR-ONLY INV-AUTH-INJECTION INV-AUTH-LOOKUP-1 INV-AUTH-LOOKUP-2 INV-AUTH-NO-SIBLING-READ INV-AUTH-NOT-MECHANICAL INV-AUTH-PHASE-BOUND INV-AUTH-PROJECTION-1 INV-AUTH-PROJECTION-2 INV-AUTH-QUALIFY-1 INV-AUTH-READ-ONLY INV-AUTH-REGISTER-1 INV-AUTH-REGISTER-2 INV-AUTH-SINGLE-OWNER INV-CLOSED-COMPOSITE-1 INV-CLOSED-COMPOSITE-2 INV-INTENT-BEST-EFFORT INV-INTENT-BUFFER-1 INV-INTENT-EMIT-1 INV-INTENT-EMIT-2 INV-INTENT-INDEPENDENCE INV-INTENT-PROCESS-1 INV-INTENT-PROCESS-2 INV-INVALIDATION-1 INV-INVALIDATION-2 INV-LAYOUT-SINGLE-SYSTEM INV-MECHANICAL-LINK-1 INV-MECHANICAL-LINK-2 INV-MUTATION-TIMING-1 INV-MUTATION-TIMING-2 INV-SCALE-1 INV-SCROLL-SOVEREIGNTY INV-SOVEREIGN-1 INV-SOVEREIGN-2 INV-SPEC-190-SCOPE-1 INV-SPEC-190-SCOPE-2 INV-SPEC-190-TRIGGER-1 INV-SPEC-190-UNITY INV-SYNC-SCROLL-1 INV-SYNC-SCROLL-2 INV-TREE-MUTATION-LEGAL
- named forbidden behaviors (9): FORBID-AUTH-DIRECT-MUTATION FORBID-AUTH-STORAGE FORBID-AUTHORITY-INFLATION FORBID-CROSS-AUTHORITY-FRAME-DEPENDENCY FORBID-CYCLIC-AUTHORITY FORBID-PARALLEL-UI-TREES FORBID-SCROLL-COMPENSATION FORBID-SHARED-SEMANTIC-AUTHORITY FORBID-WIDGET-COUPLING
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 83,89,109,276,314,321,338,343,478,526,527,573,648,649,650,691,940,944,945,950,951,954,970,1085,1100,1162,1447,1512,1513,1514,1515,1516,1517

### SPEC-HAL-191-ListView-to-TreeView-Generalization-Boundary

- path: `docs/specs/SPEC-HAL-191-ListView-to-TreeView-Generalization-Boundary.md`
- title: SPEC-HAL-191: ListView to TreeView Generalization Boundary
- status (verbatim): `**Status:** Design Note`
- header fields (verbatim):
    - `**Layer:** Widget Architecture`
    - `**Scope:** TreeView v1 precursor, no code`
    - `**Depends on:** SPEC-HAL-172, SPEC-HAL-187, SPEC-HAL-188, SPEC-HAL-189, SPEC-HAL-190 Appendix A`
- named invariants (3): INV-TREEVIEW-CLOSED-COMPOSITE INV-TREEVIEW-DIRECT-SUBSTRATE INV-TREEVIEW-HIERARCHY-INTERNAL
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 97

### SPEC-HAL-192-ListView-Closed-Composite-Lock

- path: `docs/specs/SPEC-HAL-192-ListView-Closed-Composite-Lock.md`
- title: SPEC-HAL-192: ListView Closed-Composite Lock
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Architecture`
    - `**Scope:** ListView only`
    - `**Depends on:** SPEC-HAL-190 Appendix A`
- named invariants (3): INV-LISTVIEW-CLOSED-1 INV-LISTVIEW-CLOSED-2 INV-LISTVIEW-CLOSED-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 51

### SPEC-HAL-193-ListView-Public-Extension-Point-Lock

- path: `docs/specs/SPEC-HAL-193-ListView-Public-Extension-Point-Lock.md`
- title: SPEC-HAL-193: ListView Public Extension Point Lock
- status (verbatim): `(NO STATUS LINE FOUND)`
- header fields (verbatim):
    - `**Amended by:** SPEC-HAL-347, which narrowly admits ListView's existing-policy configuration/readback, read-only focused-row query, and single focused-row callback. All other locks in this SPEC remain binding.`
- named invariants (7): INV-193-CELL-SEALED INV-193-CTOR-LOCK INV-193-FOOTER-SEALED INV-193-HEADER-SEALED INV-193-INTENT-SEALED INV-193-ROW-SEALED INV-193-TRAIT-LOCK
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 35

### SPEC-HAL-194-ListView-Spatial-Delegation-Invariant

- path: `docs/specs/SPEC-HAL-194-ListView-Spatial-Delegation-Invariant.md`
- title: SPEC-HAL-194: ListView Spatial Delegation Invariant
- status (verbatim): `(NO STATUS LINE FOUND)`
- named invariants (4): INV-194-FORBIDDEN-MATH INV-194-NO-REDESIGN INV-194-SOLE-AUTHORITY INV-LISTVIEW-SPATIAL-DELEGATION
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 21

### SPEC-HAL-195-Foundational-Column-Mechanics

- path: `docs/specs/SPEC-HAL-195-Foundational-Column-Mechanics.md`
- title: SPEC-HAL-195: Foundational Column Mechanics (FCM)
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Tabular Semantics / Cross-View Foundation`
    - `**Scope:** ListView, TreeView, GridView, any tabular derivative`
    - `**Depends On:** SPEC-HAL-164, SPEC-HAL-179, SPEC-HAL-180`
- named invariants (17): INV-AFF-1 INV-AFF-2 INV-COL-IDENTITY-1 INV-COL-IDENTITY-2 INV-COL-ORDER-1 INV-COL-ORDER-2 INV-COL-PIN-1 INV-COL-PIN-2 INV-COL-PIN-3 INV-COL-SEL-1 INV-COL-SEL-2 INV-COL-SORT-1 INV-COL-SORT-2 INV-COL-VIS-1 INV-COL-VIS-2 INV-COL-WIDTH-1 INV-COL-WIDTH-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-196-Column-Visibility-and-Recovery-Mechanisms

- path: `docs/specs/SPEC-HAL-196-Column-Visibility-and-Recovery-Mechanisms.md`
- title: SPEC-HAL-196: Column Visibility and Recovery Mechanisms
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** TabularSubstrate Column Model / ListView Semantics`
    - `**Scope:** ListView, TreeView projection over TabularSubstrate, Grid-like views consuming TabularSubstrate`
    - `**Depends On:** SPEC-HAL-179A, SPEC-HAL-195 (Authority), TabularSubstrate geometry/column model`
    - `**Amended by:** SPEC-HAL-353 (hidden active-sort policy for provider-authoritative consumers)`
- named invariants (13): INV-COLVIS INV-COLVIS-AUTH-1 INV-COLVIS-CONFIG-1 INV-COLVIS-CSEL-1 INV-COLVIS-GEOM-1 INV-COLVIS-HITTEST-1 INV-COLVIS-IDENTITY-1 INV-COLVIS-INTERACT-1 INV-COLVIS-MINV-1 INV-COLVIS-ORDER-1 INV-COLVIS-PAINT-1 INV-COLVIS-RECOVER-1 INV-COLVIS-RESIZE-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 58,62,66,72,81,90,101,110,114,155,169

### SPEC-HAL-197-Column-Pinning-Semantics-over-Scroll-Domains

- path: `docs/specs/SPEC-HAL-197-Column-Pinning-Semantics-over-Scroll-Domains.md`
- title: SPEC-HAL-197: Column Pinning Semantics over Scroll Domains
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** TabularSubstrate Column Model / Scroll Semantics`
    - `**Scope:** ListView, TreeView projection over TabularSubstrate, Grid-like views`
    - `**Depends On:** SPEC-HAL-196 (Column Visibility), SPEC-HAL-195 (Authority), SPEC-HAL-179A`
- named invariants (20): INV-PIN INV-PIN-AUTH-1 INV-PIN-EVENT-1 INV-PIN-GEOM-1 INV-PIN-GEOM-2 INV-PIN-GEOM-3 INV-PIN-GEOM-4 INV-PIN-HITTEST-1 INV-PIN-HITTEST-2 INV-PIN-IDENTITY-1 INV-PIN-ORDER-1 INV-PIN-PAINT-1 INV-PIN-PAINT-2 INV-PIN-RESIZE-1 INV-PIN-RESIZE-2 INV-PIN-SCROLL-1 INV-PIN-SCROLL-2 INV-PIN-SCROLL-3 INV-PIN-SEP-1 INV-PIN-VIS-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 57,67,71,75,93,99,103,113,151,192,196,227

### SPEC-HAL-198-Column-Selection-Model

- path: `docs/specs/SPEC-HAL-198-Column-Selection-Model.md`
- title: SPEC-HAL-198: Column Selection Model
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** TabularSubstrate Column Model / Interaction Semantics`
    - `**Scope:** All tabular consumers (ListView, TreeView projection, Grid-like views)`
    - `**Depends On:** SPEC-HAL-195 (Authority), SPEC-HAL-196 (Column Visibility), SPEC-HAL-197 (Pinning)`
- named invariants (21): INV-COLSEL INV-COLSEL-AUTH-1 INV-COLSEL-AUTH-2 INV-COLSEL-AUTH-3 INV-COLSEL-EVENT-1 INV-COLSEL-MODE-1 INV-COLSEL-ORDER-1 INV-COLSEL-PERSIST-1 INV-COLSEL-PERSIST-2 INV-COLSEL-PIN-1 INV-COLSEL-PIN-2 INV-COLSEL-RESIZE-1 INV-COLSEL-RESIZE-2 INV-COLSEL-SORT-1 INV-COLSEL-SORT-2 INV-COLSEL-VIS-1 INV-COLSEL-VIS-2 INV-COLSEL-VIS-3 INV-COLSEL-VISUAL-1 INV-COLSEL-VISUAL-2 INV-COLSEL-VISUAL-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 72,96,148,158,170,182,214,218,222,244

### SPEC-HAL-199-Popup-ComboBox-and-Anchored-Selection-Controls

- path: `docs/specs/SPEC-HAL-199-Popup-ComboBox-and-Anchored-Selection-Controls.md`
- title: SPEC-HAL-199: Popup, ComboBox, and Anchored Selection Controls
- status (verbatim): `**Status:** Draft (Proposed)`
- header fields (verbatim):
    - `**Layer:** Core UI Primitives / Interaction Infrastructure`
    - `**Scope:** All selection-based widgets (ListView, TreeView, GridView, Settings Panels, Context Menus)`
    - `**Depends On:** SPEC-HAL-179, SPEC-HAL-195, SPEC-HAL-196, SPEC-HAL-197, SPEC-HAL-198`
- named invariants (20): INV-CB-AMBIGUITY-1 INV-CB-AUTOCOMPLETE-OPTIONAL INV-CB-COMMIT-1 INV-CB-COMMIT-2 INV-CB-CUSTOM-1 INV-CB-DATA-1 INV-CB-DISMISS-1 INV-CB-FOCUS-1 INV-CB-INPUT-1 INV-CB-SELECTION-1 INV-CB-STATE-1 INV-LP-FOCUS-1 INV-LP-HEIGHT-1 INV-LP-KEYBOARD-1 INV-LP-SELECTION-1 INV-POPUP-ANCHOR-1 INV-POPUP-DISMISS-1 INV-POPUP-FOCUS-1 INV-POPUP-ROUTING-1 INV-POPUP-ZORDER-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 235,243,269

### SPEC-HAL-200-Tabular-Intent-Policy

- path: `docs/specs/SPEC-HAL-200-Tabular-Intent-Policy.md`
- title: SPEC-HAL-200: Tabular Intent Policy
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Interaction Semantics / Intent Interpretation`
    - `**Scope:** TabularSubstrate and all tabular consumers`
    - `**Depends On:** SPEC-HAL-169, SPEC-HAL-171, SPEC-HAL-174, SPEC-HAL-175, SPEC-HAL-178, SPEC-HAL-179`
    - `**Supersedes:** `ListInteractionPolicy` (widget-scoped, deleted upon adoption)`
    - `**Amended by:** SPEC-HAL-347. Current ListView stores one policy and one reducer-owned `OrderedSelectionState` in `ListViewCore`; policy configuration is allowed only before the first routed row interaction; `multi()` preserves established Shift-range drag through `DragPolicy::RangeOnDrag`.`
- named invariants (9): INV-INTENT-AUTH-1 INV-INTENT-AUTH-2 INV-INTENT-AUTH-3 INV-INTENT-IDENTITY-1 INV-INTENT-OWNERSHIP-1 INV-INTENT-PURE-1 INV-INTENT-SEMANTIC-1 INV-INTENT-SINGLE-1 INV-INTENT-STATELESS-1
- named forbidden behaviors (6): FORBID-INTENT-1 FORBID-INTENT-2 FORBID-INTENT-3 FORBID-INTENT-4 FORBID-INTENT-5 FORBID-INTENT-6
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 427,431,523,527,531,541

### SPEC-HAL-201-ComboBox-Widget-Resolver-Driven

- path: `docs/specs/SPEC-HAL-201-ComboBox-Widget-Resolver-Driven.md`
- title: SPEC-HAL-201: ComboBox Widget (Resolver-Driven, Zero Semantics)
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget / Interaction`
    - `**Scope:** ComboBox widget structure, input forwarding, popup lifecycle`
    - `**Depends On:** SPEC-HAL-199, SPEC-HAL-002`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 97

### SPEC-HAL-202-ComboBox-Composition-Audit

- path: `docs/specs/SPEC-HAL-202-ComboBox-Composition-Audit.md`
- title: SPEC-HAL-202: ComboBox Composition Audit with TabularSubstrate Consumers
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Scope:** ComboBox as editor widget inside ListView, TreeView, Grid, PropertyEditor`
- named invariants (25): INV-174-1 INV-174-2 INV-174-3 INV-174-5 INV-174-7 INV-A1 INV-CB-AUTH-1 INV-CB-AUTH-2 INV-CB-AUTH-3 INV-CB-AUTH-4 INV-CB-AUTH-5 INV-CB-FOCUS-1 INV-CB-FOCUS-2 INV-CB-FOCUS-3 INV-CB-LIFE-1 INV-CB-LIFE-2 INV-CB-LIFE-3 INV-CB-LIFE-4 INV-CB-SNAP-1 INV-CB-SNAP-2 INV-CB-SNAP-3 INV-FOCUS-EXIT-1 INV-FOCUS-LV-1 INV-ROW-BASE-REPLACE INV-ROW-INDEX-EPHEMERAL
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-203-ComboBox-Projection-and-Professional-Semantics

- path: `docs/specs/SPEC-HAL-203-ComboBox-Projection-and-Professional-Semantics.md`
- title: SPEC-HAL-203: ComboBox Projection Model & Professional Semantics
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Widget Semantics / Projection Consumption`
    - `**Depends On:** SPEC-HAL-164, SPEC-HAL-179, SPEC-HAL-188, SPEC-HAL-188A`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 30,44,95,104,105,106,148,149,150,158,179,243

### SPEC-HAL-204-Intent-Driven-Search-and-Projection-Model

- path: `docs/specs/SPEC-HAL-204-Intent-Driven-Search-and-Projection-Model.md`
- title: SPEC-HAL-204: Search Intent & Projection Derivation Contract
- status (verbatim): `**Status:** Draft (Foundational)`
- header fields (verbatim):
    - `**Layer:** Data Semantics / Projection / Widget-Data Boundary`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-205-Projection-Lifetime-Stability-and-Invalidation-Semantics

- path: `docs/specs/SPEC-HAL-205-Projection-Lifetime-Stability-and-Invalidation-Semantics.md`
- title: SPEC-HAL-205: Projection Lifetime, Stability & Invalidation Semantics
- status (verbatim): `**Status:** Draft (Foundational)`
- header fields (verbatim):
    - `**Layer:** Data Semantics / Projection Lifecycle`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-206-ComboBox-Binding-Invariants

- path: `docs/specs/SPEC-HAL-206-ComboBox-Binding-Invariants.md`
- title: SPEC-HAL-206: ComboBox Binding Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Contract`
    - `**Scope:** ComboBox only`
- named invariants (26): INV-A1 INV-A2 INV-A3 INV-A4 INV-B1 INV-B2 INV-B3 INV-B4 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-E3 INV-F1 INV-F2 INV-F3 INV-G1 INV-G2 INV-G3 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-207-Application-Layer-Value-Binding-and-UI-Boundary-Law

- path: `docs/specs/SPEC-HAL-207-Application-Layer-Value-Binding-and-UI-Boundary-Law.md`
- title: SPEC-HAL-207: Application-Layer Value Binding & UI Boundary Law
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Application / State Integration`
    - `**Scope:** All widget → application data flows`
- named invariants (12): INV-207-A1 INV-207-A2 INV-207-B1 INV-207-B2 INV-207-C1 INV-207-C2 INV-207-D1 INV-207-D2 INV-207-E1 INV-207-E2 INV-207-E3 INV-207-Z1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 473,483

### SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants

- path: `docs/specs/SPEC-HAL-208-Labeled-Controls-Ownership-Layout-and-Interaction-Invariants.md`
- title: SPEC-HAL-208: Labeled Controls — Ownership, Layout, and Interaction Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Contract / Interaction`
    - `**Scope:** Checkbox, RadioButton, RadioGroup (future: Switch, Toggle)`
- named invariants (20): INV-A1 INV-A2 INV-A3 INV-B1 INV-B2 INV-B3 INV-B4 INV-C1 INV-C2 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-E3 INV-F1 INV-F2 INV-G1 INV-G2 INV-G3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-208A-Configurable-Label-Side

- path: `docs/specs/SPEC-HAL-208A-Configurable-Label-Side.md`
- title: SPEC-HAL-208A: Labeled Controls — Configurable Label Side
- status (verbatim): `**Status:** Binding (Amendment)`
- header fields (verbatim):
    - `**Layer:** Widget Contract / Interaction`
    - `**Amends:** SPEC-HAL-208 (Labeled Controls — Ownership, Layout, and Interaction Invariants)`
    - `**Scope addition:** Switch, Toggle moved from *future* to *active* scope`
- named invariants (15): INV-A1 INV-A2 INV-A3 INV-B1 INV-B4 INV-C1 INV-D1 INV-D3 INV-G1 INV-G3 INV-H1 INV-H2 INV-H3 INV-H4 INV-H5
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-209-Switch-Toggle-Control-Invariants

- path: `docs/specs/SPEC-HAL-209-Switch-Toggle-Control-Invariants.md`
- title: SPEC-HAL-209: Switch / Toggle Control Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Contract`
    - `**Scope:** Switch / Toggle control only`
- named invariants (18): INV-A1 INV-A2 INV-A3 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-G3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants

- path: `docs/specs/SPEC-HAL-210-Slider-Control-and-Value-Exposure-Invariants.md`
- title: SPEC-HAL-210: Slider Control and Value Exposure Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Contract`
    - `**Scope:** Slider control only`
- named invariants (22): INV-A1 INV-A2 INV-A3 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-F1 INV-F2 INV-F3 INV-G1 INV-G2 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants

- path: `docs/specs/SPEC-HAL-211-Progress-and-Busy-Indicator-Invariants.md`
- title: SPEC-HAL-211: Progress and Busy Indicator Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Contract`
    - `**Scope:** ProgressBar / BusyIndicator controls`
- named invariants (21): INV-A1 INV-A2 INV-A3 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-212-SpinBox-Control-Invariants

- path: `docs/specs/SPEC-HAL-212-SpinBox-Control-Invariants.md`
- title: SPEC-HAL-212: SpinBox Control Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Contract`
    - `**Scope:** SpinBox (numeric increment / decrement control)`
- named invariants (21): INV-A1 INV-A2 INV-A3 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-213-Divider-Primitive-Invariants

- path: `docs/specs/SPEC-HAL-213-Divider-Primitive-Invariants.md`
- title: SPEC-HAL-213: Divider Primitive Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Visual Primitive / Layout Helper`
    - `**Scope:** Divider widget only`
- named invariants (12): INV-A1 INV-A2 INV-B1 INV-B2 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-E3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-214-SectionHeader-Primitive-Invariants

- path: `docs/specs/SPEC-HAL-214-SectionHeader-Primitive-Invariants.md`
- title: SPEC-HAL-214: SectionHeader Primitive Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Visual Primitive / Layout Structure`
    - `**Scope:** SectionHeader widget only`
    - `**Amended by:** SPEC-HAL-349, which adds theme-owned primary and subtle emphasis presentations without changing SectionHeader ownership or interaction semantics.`
- named invariants (17): INV-A1 INV-A2 INV-B1 INV-B2 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-D4 INV-E1 INV-E2 INV-E3 INV-F1 INV-F2 INV-F3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-215-CollapsibleSection-Controller-Invariants

- path: `docs/specs/SPEC-HAL-215-CollapsibleSection-Controller-Invariants.md`
- title: SPEC-HAL-215: CollapsibleSection Controller Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Controller / Composite Behavior`
    - `**Scope:** CollapsibleSection controller only`
- named invariants (15): INV-A1 INV-A2 INV-A3 INV-B1 INV-B2 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-F1 INV-F2 INV-F3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-216-PopupMenu-Control-Invariants

- path: `docs/specs/SPEC-HAL-216-PopupMenu-Control-Invariants.md`
- title: SPEC-HAL-216: PopupMenu Control Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Control / Transient UI`
    - `**Scope:** PopupMenu control only`
- named invariants (18): INV-A1 INV-A2 INV-B1 INV-B2 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-217-ContextMenu-Control-Invariants

- path: `docs/specs/SPEC-HAL-217-ContextMenu-Control-Invariants.md`
- title: SPEC-HAL-217: ContextMenu Control Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Control / Transient UI`
    - `**Scope:** ContextMenu control only`
- named invariants (19): INV-A1 INV-A2 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-218-DropdownMenu-Control-Invariants

- path: `docs/specs/SPEC-HAL-218-DropdownMenu-Control-Invariants.md`
- title: SPEC-HAL-218: DropdownMenu Control Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Control / Action Surface`
    - `**Scope:** DropdownMenu control only`
- named invariants (18): INV-A1 INV-A2 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-G3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-219-TabBar-Control-Invariants

- path: `docs/specs/SPEC-HAL-219-TabBar-Control-Invariants.md`
- title: SPEC-HAL-219: TabBar Control Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Control / Navigation Surface`
    - `**Scope:** TabBar control only`
- named invariants (18): INV-A1 INV-A2 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-G3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants

- path: `docs/specs/SPEC-HAL-220-Breadcrumbs-Navigation-Control-Invariants.md`
- title: SPEC-HAL-220: Breadcrumbs Navigation Control Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Navigation Control`
    - `**Scope:** Breadcrumbs control only`
- named invariants (22): INV-228-D1 INV-A1 INV-A2 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-D3 INV-E1 INV-E2 INV-E3 INV-F1 INV-F2 INV-G1 INV-G2 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants

- path: `docs/specs/SPEC-HAL-221-SeparatorGroup-Layout-Helper-Invariants.md`
- title: SPEC-HAL-221: SeparatorGroup Layout Helper Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Layout Helper / Visual Composition`
    - `**Scope:** SeparatorGroup only`
- named invariants (15): INV-A1 INV-A2 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-F1 INV-F2 INV-F3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-222-MenuItem-Primitive-Invariants

- path: `docs/specs/SPEC-HAL-222-MenuItem-Primitive-Invariants.md`
- title: SPEC-HAL-222: MenuItem Primitive Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Visual / Action Primitive`
    - `**Scope:** MenuItem only`
- named invariants (16): INV-A1 INV-A2 INV-B1 INV-B2 INV-B3 INV-C1 INV-C2 INV-D1 INV-D2 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-G3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-223-MenuSurface-Contract-Invariants

- path: `docs/specs/SPEC-HAL-223-MenuSurface-Contract-Invariants.md`
- title: SPEC-HAL-223: MenuSurface Contract Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Surface / Interaction Contract`
    - `**Scope:** MenuSurface only`
- named invariants (18): INV-A1 INV-A2 INV-B1 INV-B2 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-F1 INV-F2 INV-G1 INV-G2 INV-H1 INV-H2 INV-H3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants

- path: `docs/specs/SPEC-HAL-224-DisclosureIndicator-Primitive-Invariants.md`
- title: SPEC-HAL-224: DisclosureIndicator Primitive Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Visual Primitive`
    - `**Scope:** DisclosureIndicator only`
- named invariants (12): INV-A1 INV-A2 INV-B1 INV-B2 INV-C1 INV-C2 INV-C3 INV-D1 INV-D2 INV-E1 INV-E2 INV-E3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-225-Shared-Trigger-Chrome-Primitive

- path: `docs/specs/SPEC-HAL-225-Shared-Trigger-Chrome-Primitive.md`
- title: SPEC-HAL-225: Shared Trigger Chrome Primitive (Visual-Only)
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Visual Primitives / Control Chrome`
    - `**Scope:** Paint/layout helpers only (no semantics)`
- named invariants (6): INV-225-A1 INV-225-A2 INV-225-A3 INV-225-A4 INV-225-A5 INV-225-A6
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-226-Tooltip-Hint-Help-Surfaces

- path: `docs/specs/SPEC-HAL-226-Tooltip-Hint-Help-Surfaces.md`
- title: SPEC-HAL-226: Tooltip, Hint, and Help Surfaces (Overlay-Only, Non-Action)
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Transient UI / Informational Overlays`
    - `**Scope:** Tooltip / hint / help surfaces only`
- named invariants (13): INV-226-A1 INV-226-A2 INV-226-A3 INV-226-B1 INV-226-B2 INV-226-C1 INV-226-C2 INV-226-C3 INV-226-D1 INV-226-D2 INV-226-D3 INV-226-D4 INV-226-D5
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-226A-Tooltip-Wrapper-Consumer-API-Contract

- path: `docs/specs/SPEC-HAL-226A-Tooltip-Wrapper-Consumer-API-Contract.md`
- title: SPEC-HAL-226 Amendment A: Tooltip Wrapper — Consumer API Contract
- status (verbatim): `**Status:** Draft Amendment to SPEC-HAL-226`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (17): INV-226-B1 INV-226-H1 INV-226-H2 INV-226-H3 INV-226-M1 INV-226-M2 INV-226-M3 INV-226-P1 INV-226-P2 INV-226-P3 INV-226-P4 INV-226-T1 INV-226-T2 INV-226-T3 INV-226-T4 INV-226-T5 INV-226-T6
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-227-Tutorial-Coachmark-Guided-Hint-Sequencing

- path: `docs/specs/SPEC-HAL-227-Tutorial-Coachmark-Guided-Hint-Sequencing.md`
- title: SPEC-HAL-227: Tutorial, Coachmark, and Guided Hint Sequencing
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Policy / UX Orchestration`
    - `**Scope:** Tutorial flows, coachmarks, guided hints`
- named invariants (11): INV-227-A1 INV-227-A2 INV-227-A3 INV-227-B1 INV-227-B2 INV-227-B3 INV-227-C1 INV-227-C2 INV-227-D1 INV-227-D2 INV-227-E1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-228-NavigationHost-Navigation-State-Authority-and-Resolution

- path: `docs/specs/SPEC-HAL-228-NavigationHost-Navigation-State-Authority-and-Resolution.md`
- title: SPEC-HAL-228: NavigationHost — Navigation State Authority & Resolution
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Application Navigation / State Authority`
    - `**Scope:** Navigation state ownership and resolution`
- named invariants (17): INV-228-A1 INV-228-A2 INV-228-B1 INV-228-B2 INV-228-C1 INV-228-C2 INV-228-D1 INV-228-D2 INV-228-H0 INV-228-H1 INV-228-H2 INV-228-H3 INV-228-H4 INV-228-H5 INV-228-H6 INV-228-H7 INV-228-H8
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-229-NavigationHost-Surface-Scoping-and-Projection-Binding

- path: `docs/specs/SPEC-HAL-229-NavigationHost-Surface-Scoping-and-Projection-Binding.md`
- title: SPEC-HAL-229: NavigationHost Context Scoping & Projection Binding
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Application Navigation / Surface Architecture`
    - `**Scope:** NavigationHost context scoping, projection binding, multi-context and multi-surface rules`
- named invariants (15): INV-229-A1 INV-229-A2 INV-229-A3 INV-229-B1 INV-229-B2 INV-229-B3 INV-229-B4 INV-229-B5 INV-229-B6 INV-229-C1 INV-229-C2 INV-229-C3 INV-229-F1 INV-229-F2 INV-229-F3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-230-Hierarchy-Taxonomy-Structural-Authority

- path: `docs/specs/SPEC-HAL-230-Hierarchy-Taxonomy-Structural-Authority.md`
- title: SPEC-HAL-230: Hierarchy / Taxonomy Structural Authority
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Application Semantics / Structural Authority`
    - `**Depends On:** SPEC-HAL-002 (Constitution), SPEC-HAL-001 (Core Architecture)`
- named invariants (10): INV-HIER-DELETE-EXPLICIT INV-HIER-NAV-ORTHOGONAL INV-HIER-NO-HISTORY INV-HIER-NO-INFERENCE INV-HIER-NO-INTERACTION INV-HIER-NO-NAV INV-HIER-NO-POLICY INV-HIER-NO-SELECTION INV-HIER-OWNERSHIP-1 INV-HIER-VALIDATION
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 102,110,117,125,161,179,205,219,220

### SPEC-HAL-231-Application-Navigation-Guard-and-Resolution-Override

- path: `docs/specs/SPEC-HAL-231-Application-Navigation-Guard-and-Resolution-Override.md`
- title: SPEC-HAL-231: Application Navigation Guard and Resolution Override
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Application Semantics / Navigation Policy Seam`
    - `**Depends On:** SPEC-HAL-002, SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-220`
- named invariants (14): INV-NG-231-01 INV-NG-231-02 INV-NG-231-03 INV-NG-231-04 INV-NG-231-05 INV-NG-231-06 INV-NG-231-07 INV-NG-231-08 INV-NG-231-09 INV-NG-231-10 INV-NG-231-11 INV-NG-231-12 INV-NG-231-13 INV-NG-231-14
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 42,47,56,62,75,85,96,108,148,167,181,222

### SPEC-HAL-232-Navigation-and-UI-Governance-Constitution

- path: `docs/specs/SPEC-HAL-232-Navigation-and-UI-Governance-Constitution.md`
- title: SPEC-HAL-232: Navigation and UI Governance Constitution
- status (verbatim): `**Status:** Foundational / Binding`
- header fields (verbatim):
    - `**Layer:** System Constitution / Authority Model`
    - `**Depends On:** SPEC-HAL-001, SPEC-HAL-002, SPEC-HAL-228 through SPEC-HAL-231`
- named invariants (7): INV-232-A INV-232-B INV-232-C INV-232-D INV-232-E INV-232-F INV-232-G
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-233-Step-Oriented-Surface-Progression-Contract

- path: `docs/specs/SPEC-HAL-233-Step-Oriented-Surface-Progression-Contract.md`
- title: SPEC-HAL-233: Step-Oriented Surface Progression Contract
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Navigation Authority / UI Orchestration`
    - `**Depends On:** SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-230, SPEC-HAL-231, SPEC-HAL-232, SPEC-HAL-234`
- named invariants (12): INV-233-A1 INV-233-A2 INV-233-C1 INV-233-C2 INV-233-F1 INV-233-F2 INV-233-F3 INV-233-F4 INV-233-S1 INV-233-S2 INV-233-T1 INV-233-T2
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-234-Surface-Lifecycle-and-Termination-Authority

- path: `docs/specs/SPEC-HAL-234-Surface-Lifecycle-and-Termination-Authority.md`
- title: SPEC-HAL-234: Surface Lifecycle and Termination Authority
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Navigation / Surface Orchestration Authority`
    - `**Depends On:** SPEC-HAL-150, SPEC-HAL-163, SPEC-HAL-228, SPEC-HAL-231`
- named invariants (11): INV-234-A1 INV-234-A2 INV-234-C1 INV-234-F1 INV-234-F2 INV-234-F3 INV-234-F4 INV-234-F5 INV-234-S1 INV-234-T1 INV-234-T2
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-235-Focus-Resolution-and-Routing-Authority

- path: `docs/specs/SPEC-HAL-235-Focus-Resolution-and-Routing-Authority.md`
- title: SPEC-HAL-235: Focus Resolution and Routing Authority
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Input / Focus Authority / Navigation Coordination`
    - `**Depends On:** SPEC-HAL-002, SPEC-HAL-038, SPEC-HAL-150, SPEC-HAL-151, SPEC-HAL-228, SPEC-HAL-231, SPEC-HAL-232`
- named invariants (12): INV-235-A1 INV-235-A2 INV-235-A3 INV-235-D1 INV-235-F1 INV-235-F2 INV-235-F3 INV-235-F4 INV-235-F5 INV-235-R1 INV-235-R2 INV-235-S1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-236-Overlay-Layer-Composition-and-Hit-Test-Authority

- path: `docs/specs/SPEC-HAL-236-Overlay-Layer-Composition-and-Hit-Test-Authority.md`
- title: SPEC-HAL-236: Overlay Layer Composition and Hit-Test Authority
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Overlay Composition / Input Routing / Hit-Test Authority`
    - `**Depends On:** SPEC-HAL-002, SPEC-HAL-150, SPEC-HAL-151, SPEC-HAL-228, SPEC-HAL-231, SPEC-HAL-232, SPEC-HAL-235`
- named invariants (14): INV-236-A1 INV-236-A2 INV-236-A3 INV-236-C1 INV-236-F1 INV-236-F2 INV-236-F3 INV-236-F4 INV-236-F5 INV-236-F6 INV-236-H1 INV-236-N1 INV-236-R1 INV-236-S1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-237-Multiroot-Navigation-Isolation-and-Delegation-Contracts

- path: `docs/specs/SPEC-HAL-237-Multiroot-Navigation-Isolation-and-Delegation-Contracts.md`
- title: SPEC-HAL-237: Multiroot Navigation Isolation and Delegation Contracts
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Navigation Authority / Application Orchestration`
    - `**Depends On:** SPEC-HAL-002, SPEC-HAL-151, SPEC-HAL-228, SPEC-HAL-229, SPEC-HAL-231, SPEC-HAL-232, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-247`
- named invariants (22): INV-237-A1 INV-237-A2 INV-237-B1 INV-237-B2 INV-237-D1 INV-237-D2 INV-237-D3 INV-237-F1 INV-237-F10 INV-237-F2 INV-237-F3 INV-237-F4 INV-237-F5 INV-237-F6 INV-237-F7 INV-237-F8 INV-237-F9 INV-237-O1 INV-237-P1 INV-237-P2 INV-237-P3 INV-237-P4
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-238-Date-and-Time-Picker-Primitive-Invariants

- path: `docs/specs/SPEC-HAL-238-Date-and-Time-Picker-Primitive-Invariants.md`
- title: SPEC-HAL-238: DatePicker — Structural Contract and Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Supersedes:** SPEC-HAL-238 (Date and Time Picker Primitive Invariants — Draft)`
    - `**Layer:** Widget Primitives / Value Controls`
    - `**Scope:** DatePicker only. TimePicker and DateTimePicker are deferred to separate SPECs.`
    - `**Depends on:**`
- named invariants (55): INV-238-BIND-1 INV-238-BIND-2 INV-238-BIND-3 INV-238-BIND-4 INV-238-COMMIT-1 INV-238-COMMIT-2 INV-238-COMMIT-3 INV-238-COMMIT-4 INV-238-CON-1 INV-238-CON-2 INV-238-CON-3 INV-238-DV-1 INV-238-DV-2 INV-238-DV-3 INV-238-DV-4 INV-238-GRID-1 INV-238-GRID-2 INV-238-GRID-3 INV-238-GRID-4 INV-238-INLINE-1 INV-238-INLINE-2 INV-238-INT-1 INV-238-INT-2 INV-238-KBD-1 INV-238-KBD-2 INV-238-KBD-3 INV-238-KBD-4 INV-238-KBD-5 INV-238-KBD-6 INV-238-KBD-7 INV-238-KBD-8 INV-238-PAINT-1 INV-238-PAINT-2 INV-238-PAINT-3 INV-238-PAINT-4 INV-238-PAINT-5 INV-238-PHASE-1 INV-238-PHASE-2 INV-238-POLICY-1 INV-238-POLICY-2 INV-238-POLICY-3 INV-238-POPUP-1 INV-238-POPUP-2 INV-238-POPUP-3 INV-238-POPUP-4 INV-238-POPUP-5 INV-238-POPUP-6 INV-238-POPUP-7 INV-238-STATE-1 INV-238-STATE-2 INV-238-STATE-3 INV-238-STATE-4 INV-238-STATE-5 INV-238-STATE-6 INV-BG-FILL
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-239-System-File-Dialog-Bridge-Intent-and-Authority

- path: `docs/specs/SPEC-HAL-239-System-File-Dialog-Bridge-Intent-and-Authority.md`
- title: SPEC-HAL-239: System File Dialog Bridge — Intent and Authority
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Application Bridge / OS Integration Layer`
    - `**Scope:** File Open, File Save, Directory Selection`
- named invariants (1): INV-239
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-240-Asset-Browser-ViewModel-and-Projection-Authority

- path: `docs/specs/SPEC-HAL-240-Asset-Browser-ViewModel-and-Projection-Authority.md`
- title: SPEC-HAL-240: Asset Browser ViewModel and Projection Authority
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Application ViewModel / Projection Substrate`
    - `**Scope:** Application asset browsing, selection, preview, hierarchy projection`
- named invariants (1): INV-240
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-241-Drag-and-Drop-Interaction-Authority

- path: `docs/specs/SPEC-HAL-241-Drag-and-Drop-Interaction-Authority.md`
- title: SPEC-HAL-241: Drag and Drop Interaction Authority
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Interaction Model / Input Routing / Event System`
    - `**Scope:** Drag initiation, routing, target resolution, and drop action semantics`
- named invariants (1): INV-241
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-242-Asset-Metadata-Overlay-and-Affordance-Contracts

- path: `docs/specs/SPEC-HAL-242-Asset-Metadata-Overlay-and-Affordance-Contracts.md`
- title: SPEC-HAL-242: Asset Metadata Overlay and Affordance Contracts
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** ViewModel Overlay / Visual Affordance Composition`
    - `**Scope:** Metadata display, badges, status hints, hover overlays for asset representations`
- named invariants (1): INV-242
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-243-Multi-Mode-Asset-Browser-Layout-Switching

- path: `docs/specs/SPEC-HAL-243-Multi-Mode-Asset-Browser-Layout-Switching.md`
- title: SPEC-HAL-243: Multi-Mode Asset Browser Layout Switching
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** UI Composition / ViewModel Binding / Layout Authority`
    - `**Scope:** Switching between grid, list, tree, and custom views in the Asset Browser`
- named invariants (1): INV-243
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-244-Asset-Search-Filtering-and-Scope-Resolution

- path: `docs/specs/SPEC-HAL-244-Asset-Search-Filtering-and-Scope-Resolution.md`
- title: SPEC-HAL-244: Asset Search, Filtering, and Scope Resolution
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** ViewModel Query Layer / Search & Scope Binding`
    - `**Scope:** Asset search input, filtering UI, tag-based and scoped search semantics`
- named invariants (1): INV-244
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-245-Embedded-Asset-Picker-Projection-and-Control-Integration

- path: `docs/specs/SPEC-HAL-245-Embedded-Asset-Picker-Projection-and-Control-Integration.md`
- title: SPEC-HAL-245: Embedded Asset Picker — Projection and Control Integration
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** UI Composition / ViewModel Integration / Control Embedding`
    - `**Scope:** Using asset browsers as embedded controls within forms or property panels`
- named invariants (1): INV-245
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-246-SurfaceStack-Navigation-Projection-Contract

- path: `docs/specs/SPEC-HAL-246-SurfaceStack-Navigation-Projection-Contract.md`
- title: SPEC-HAL-246: Navigation Context Projection Contract
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends On:** SPEC-HAL-232, SPEC-HAL-233, SPEC-HAL-234, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-237`
    - `**Layer:** Core / Navigation → Runtime Projection Composition`
- named invariants (7): INV-246-01 INV-246-02 INV-246-03 INV-246-04 INV-246-05 INV-246-06 INV-246-07
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-247-Runtime-Authority-Map-Post-Navigation

- path: `docs/specs/SPEC-HAL-247-Runtime-Authority-Map-Post-Navigation.md`
- title: SPEC-HAL-247: Runtime Authority Map (Post-Navigation)
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Runtime / Authority Classification`
    - `**Scope:** Audit and codification of runtime-resident subsystems after Navigation v2 completion`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-248-Runtime-Navigation-Projection-Pull

- path: `docs/specs/SPEC-HAL-248-Runtime-Navigation-Projection-Pull.md`
- title: SPEC-HAL-248: Runtime Navigation Projection Pull Contract
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Runtime Frame Loop / Projection Consumption`
    - `**Depends On:** SPEC-HAL-233, SPEC-HAL-234, SPEC-HAL-235, SPEC-HAL-236, SPEC-HAL-237, SPEC-HAL-246, SPEC-HAL-247`
- named invariants (12): INV-246-06 INV-248-01 INV-248-02 INV-248-03 INV-248-04 INV-248-05 INV-248-06 INV-248-07 INV-248-08 INV-248-09 INV-248-10 INV-248-11
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-249-TreeSubstrate-Projection-and-Expand-Collapse-Law

- path: `docs/specs/SPEC-HAL-249-TreeSubstrate-Projection-and-Expand-Collapse-Law.md`
- title: SPEC-HAL-249: TreeSubstrate — Projection and Expand/Collapse Law
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Data Substrate / Projection Law`
    - `**Depends On:** SPEC-HAL-179 (ListView Identity & Projection), TabularSubstrate row virtualization model`
- named invariants (8): INV-249-1 INV-249-2 INV-249-3 INV-249-4 INV-249-5 INV-249-6 INV-249-7 INV-249-8
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-250-TreeSubstrate-Fixed-RowHeight-Virtualized-Projection

- path: `docs/specs/SPEC-HAL-250-TreeSubstrate-Fixed-RowHeight-Virtualized-Projection.md`
- title: SPEC-HAL-250: TreeSubstrate — Fixed Row Height Virtualized Projection
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Substrate / Projection Engine (Tree)`
    - `**Scope:** TreeSubstrate core state model, projection algorithm, fixed row height virtualization, expand/collapse stability, complexity guarantees.`
- named invariants (10): INV-250-001 INV-250-002 INV-250-003 INV-250-004 INV-250-005 INV-250-006 INV-250-007 INV-250-008 INV-250-009 INV-250-010
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-251-TreeSubstrate-State-Model-and-Projection-Law

- path: `docs/specs/SPEC-HAL-251-TreeSubstrate-State-Model-and-Projection-Law.md`
- title: SPEC-HAL-251: TreeSubstrate — State Model & Projection Law
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Data Substrate / Projection Authority`
    - `**Depends On:**`
- named invariants (5): INV-TREE-001 INV-TREE-002 INV-TREE-003 INV-TREE-004 INV-TREE-005
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 41,228,241,418

### SPEC-HAL-252-TreeSubstrate-Adapter-Contract

- path: `docs/specs/SPEC-HAL-252-TreeSubstrate-Adapter-Contract.md`
- title: SPEC-HAL-252: TreeSubstrate Adapter Contract
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Data Adapter / Identity & Topology Supply`
    - `**Depends On:** SPEC-HAL-002 (Constitution & Architectural Invariants), SPEC-HAL-037 (Widget Identity & Lifecycle)`
- named invariants (6): INV-ADP-001 INV-ADP-002 INV-ADP-003 INV-ADP-004 INV-ADP-005 INV-TS-INGEST-001
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 35,41,53,67,73,134,145,176

### SPEC-HAL-253-Tree-Expansion-Event-and-Action-Routing

- path: `docs/specs/SPEC-HAL-253-Tree-Expansion-Event-and-Action-Routing.md`
- title: SPEC-HAL-253: Tree Expansion Event Contract & Action Routing Model
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Interaction / Action System / Projection Authority`
    - `**Depends On:**`
- named invariants (4): INV-EXP-001 INV-EXP-002 INV-EXP-003 INV-EXP-004
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 42,76,112,168,171,178,180,200,219,225,247

### SPEC-HAL-254-TreeSubstrate-Internal-State-and-Storage-Layout

- path: `docs/specs/SPEC-HAL-254-TreeSubstrate-Internal-State-and-Storage-Layout.md`
- title: SPEC-HAL-254: TreeSubstrate Internal State Structure & Storage Layout
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Data Substrate / Projection Engine`
    - `**Depends On:**`
- named invariants (3): INV-TREE-STATE-001 INV-TREE-STATE-002 INV-TREE-STATE-003
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 116,117,119,131,184,199,313

### SPEC-HAL-255-Column-Geometry-Engine-Extraction

- path: `docs/specs/SPEC-HAL-255-Column-Geometry-Engine-Extraction.md`
- title: SPEC-HAL-255: Column Geometry Engine Extraction
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Shared Engine Layer`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-256-Row-Topology-Engine-Architecture

- path: `docs/specs/SPEC-HAL-256-Row-Topology-Engine-Architecture.md`
- title: SPEC-HAL-256: Row Topology Engine Architecture
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Shared Engine Layer`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-257-Virtualization-Strategy-Layer

- path: `docs/specs/SPEC-HAL-257-Virtualization-Strategy-Layer.md`
- title: SPEC-HAL-257: Virtualization Strategy Layer
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Shared Engine Layer`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-258-Engine-Invalidation-Graph-and-Data-Flow-Law

- path: `docs/specs/SPEC-HAL-258-Engine-Invalidation-Graph-and-Data-Flow-Law.md`
- title: SPEC-HAL-258: Engine Invalidation Graph & Data Flow Law
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Architectural Law`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-259-HierarchicalTabularSubstrate-Architecture

- path: `docs/specs/SPEC-HAL-259-HierarchicalTabularSubstrate-Architecture.md`
- title: SPEC-HAL-259: HierarchicalTabularSubstrate Architecture
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Amended by:** SPEC-HAL-337 (Shared Topology Substrate) — ownership (§4.1) and consumer mutation law (§8)`
    - `**Layer:** Substrate (Structural Engine)`
    - `**Depends On:**`
- named invariants (10): INV-337-A1 INV-337-M1 INV-337-M2 INV-337-O1 INV-337-O2 INV-HTS-001 INV-HTS-002 INV-HTS-003 INV-HTS-004 INV-HTS-005
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-260-PropertyEditor-and-Grid-Specialization-Model

- path: `docs/specs/SPEC-HAL-260-PropertyEditor-and-Grid-Specialization-Model.md`
- title: SPEC-HAL-260: PropertyEditor & Grid Specialization Model
- status (verbatim): `**Status:** Superseded — by SPEC-HAL-260A (PropertyEditor).`
- header fields (verbatim):
    - `**Layer:** Substrate Specialization`
    - `**Depends On:**`
- named invariants (9): INV-GRID-001 INV-GRID-002 INV-GRID-003 INV-PE-001 INV-PE-002 INV-PE-003 INV-PE-004 INV-PE-005 INV-PE-006
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-260A-PropertyEditor

- path: `docs/specs/SPEC-HAL-260A-PropertyEditor.md`
- title: SPEC-HAL-260A: PropertyEditor
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Supersedes:** SPEC-HAL-260 (the prior PropertyEditor design — "PropertyEditor and Grid Specialization Model" — is retired as a structural specification; that document remains as a historical reference only).`
    - `**Depends on:**`
- named invariants (16): INV-ARCHETYPE-HIERARCHY INV-BAND-FOCUS-WELLFORMED INV-CELL-1 INV-CELL-2 INV-CELL-FOCUS-WELLFORMED INV-CELL-PAINT-UNIFORM INV-DLS-1 INV-F8 INV-PE-CELL-FOCUS-ONLY INV-PE-COMMIT-EXPLICIT INV-PE-INTENT-FUNNEL INV-PE-SINGLE-EDIT INV-PE-SOVEREIGNTY INV-PE-TAB-PE-DRIVEN INV-PE-TREE-DEFERRED INV-PE-VERBATIM-COMMIT
- named forbidden behaviors (10): FORBID-DLS-1 FORBID-KBD-ESCAPE-SEMANTICS FORBID-PE-AUTO-MATCH-AT-COMMIT FORBID-PE-BYPASS-FUNNEL FORBID-PE-CALLBACK-TREE-MUTATION FORBID-PE-COLUMN-ID-CARVE-OUT FORBID-PE-COMMIT-FROM-OS-BLUR FORBID-PE-FILTER-IN-VIEW FORBID-PE-MULTI-EDIT FORBID-PE-PERMISSION-BYPASS
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 128

### SPEC-HAL-261-A1-Topology-Orchestration-Boundary-Freeze

- path: `docs/specs/SPEC-HAL-261-A1-Topology-Orchestration-Boundary-Freeze.md`
- title: SPEC-HAL-261-A1: Extraction Freeze Amendment — Topology Orchestration Boundary
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** TabularSubstrate / RowTopologyEngine Boundary Law`
    - `**Amends:** SPEC-HAL-255, SPEC-HAL-256, SPEC-HAL-257, SPEC-HAL-258, SPEC-HAL-261`
    - `**Amended by:** SPEC-HAL-353 for SPEC-HAL-188-backed consumers: provider-authoritative order windows replace local`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 35,61,67,87,94,110,116,126,146,148

### SPEC-HAL-261-Engine-Boundary-and-Ownership-Law

- path: `docs/specs/SPEC-HAL-261-Engine-Boundary-and-Ownership-Law.md`
- title: SPEC-HAL-261: TabularSubstrate Orchestration Boundary & Engine Contract Law
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Substrate / Engine Boundary Law`
    - `**Depends On:**`
    - `**Amended by:** SPEC-HAL-353 for SPEC-HAL-188-backed consumers: provider order revisions/windows replace local`
- named invariants (3): INV-1 INV-2 INV-3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-262-TreeView-Widget-Surface-Semantics-and-Parity-Law

- path: `docs/specs/SPEC-HAL-262-TreeView-Widget-Surface-Semantics-and-Parity-Law.md`
- title: SPEC-HAL-262
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Widget Layer (Composite over HierarchicalTabularSubstrate + Column Geometry Engine + Selection Engine)`
    - `**Depends on:** SPEC-HAL-178, 180-197, 249-259, 261`
    - `**Amended by:** SPEC-HAL-347 for ListView only. ListView exposes pre-interaction `TabularIntentPolicy` configuration; this is construction-time configuration, not runtime selection-mode switching. TreeView's surface remains unchanged.`
- named invariants (22): INV-FOCUS-VISIBLE INV-NO-REFCELL-PANICS INV-RESIZE-CANCEL-ROLLBACK INV-SEPARATOR-DBLCLICK-NOT-CONSUMED INV-STRUCTURAL-INVALIDATION INV-TV-EXP-1 INV-TV-EXP-2 INV-TV-FOOTER-1 INV-TV-FOOTER-2 INV-TV-PARITY-1 INV-TV-PARITY-2 INV-TV-PARITY-3 INV-TV-RENDER-1 INV-TV-RENDER-2 INV-TV-RENDER-3 INV-TV-RENDER-4 INV-TV-SEL-1 INV-TV-SEL-2 INV-TV-SEL-3 INV-TV-SEL-4 INV-TV-VIRT-1 INV-TV-VIRT-2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 80,94,100,145,205

### SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture

- path: `docs/specs/SPEC-HAL-263-Image-Pipeline-and-Texture-Resource-Architecture.md`
- title: SPEC-HAL-263 — Image Pipeline & Texture Resource Architecture
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-027, SPEC-HAL-040, SPEC-HAL-045, SPEC-HAL-081A, SPEC-HAL-083, SPEC-HAL-084, SPEC-HAL-150, SPEC-HAL-158`
- named invariants (8): INV-IMG-001 INV-IMG-002 INV-IMG-003 INV-IMG-004 INV-IMG-005 INV-IMG-006 INV-IMG-007 INV-IMG-008
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-264-Vector-Mesh-Pipeline-and-Cache-Architecture

- path: `docs/specs/SPEC-HAL-264-Vector-Mesh-Pipeline-and-Cache-Architecture.md`
- title: SPEC-HAL-264 — Vector Mesh Pipeline & Cache Architecture
- status (verbatim): `**Status:** Proposed`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-005 (Scene Graph), SPEC-HAL-027 (Batching), SPEC-R-004 (GPU Path Renderer), SPEC-HAL-024 (Coordinate Model), SPEC-HAL-030 (Presentation Policy), SPEC-HAL-084 (RenderGraph v2), SPEC-PM-004 (Geometry Authoring Space)`
    - `**Supersedes:** None (new subsystem)`
- named invariants (9): INV-VMP-001 INV-VMP-002 INV-VMP-003 INV-VMP-004 INV-VMP-005 INV-VMP-006 INV-VMP-007 INV-VMP-008 INV-VMP-009
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 373,379,409

### SPEC-HAL-265-Iconography-System-and-Vector-Symbol-Architecture

- path: `docs/specs/SPEC-HAL-265-Iconography-System-and-Vector-Symbol-Architecture.md`
- title: SPEC-HAL-265 — Iconography System & Vector Symbol Architecture
- status (verbatim): `**Status:** Proposed`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-264 (Vector Mesh Pipeline & Cache), SPEC-HAL-005 (Scene Graph), SPEC-HAL-027 (Batching), SPEC-HAL-024 (Coordinate Model), SPEC-HAL-096 (Color System), SPEC-HAL-095 (Iconography Rules & Pixel Grid), SPEC-HAL-263 (Image Pipeline), SPEC-PM-004 (Geometry Authoring Space), SPEC-HAL-158 (Layout Authority)`
    - `**Supersedes:** SPEC-HAL-095 §11–12 (asset pipeline and implementation plan sections only; §1–10 design rules remain valid)`
- named invariants (13): INV-ICO-001 INV-ICO-002 INV-ICO-003 INV-ICO-004 INV-ICO-005 INV-ICO-006 INV-ICO-007 INV-ICO-008 INV-ICO-009 INV-IMG-002 INV-IMG-007 INV-VMP-003 INV-VMP-004
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 455,479,524,541,547

### SPEC-HAL-265A-Icon-Visual-Rendering-Contract

- path: `docs/specs/SPEC-HAL-265A-Icon-Visual-Rendering-Contract.md`
- title: SPEC-HAL-265A — Icon Visual Rendering Contract
- status (verbatim): `**Status:** Proposed`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-265 (Iconography System), SPEC-HAL-095 (Iconography Rules & Pixel Grid), SPEC-HAL-264 (Vector Mesh Pipeline), SPEC-HAL-096 (Color System), SPEC-HAL-104 (Pixel-Stable Text Metrics), SPEC-HAL-092 (Unified Typography Rules)`
    - `**Supersedes:** Nothing (additive)`
- named invariants (7): INV-VRC-001 INV-VRC-002 INV-VRC-003 INV-VRC-004 INV-VRC-005 INV-VRC-006 INV-VRC-007
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 67,76,80,86,151,165,171,177,197,205,209,234,274,328,332,338,381,402,435,451,455,459

### SPEC-HAL-266-Device-Pixel-Ratio-Scene-Propagation

- path: `docs/specs/SPEC-HAL-266-Device-Pixel-Ratio-Scene-Propagation.md`
- title: SPEC-HAL-266: Device Pixel Ratio Propagation into Scene Build Phase
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (7): INV-CM-004 INV-DPR-001 INV-DPR-002 INV-DPR-003 INV-DPR-004 INV-DPR-005 INV-SCISSOR-001
- named forbidden behaviors (3): FORBID-DPR-001 FORBID-DPR-002 FORBID-DPR-003
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 141,147,153,165,175,179

### SPEC-HAL-267-SplitPane-Container-and-Resize-Invariants

- path: `docs/specs/SPEC-HAL-267-SplitPane-Container-and-Resize-Invariants.md`
- title: SPEC-HAL-267: SplitPane Container and Resize Invariants
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Widget Contract`
    - `**Scope:** SplitPane widget only`
    - `**Depends on:** SPEC-HAL-155 (Resizable Separator & Gutter), SPEC-HAL-156 (Flex Slot Resize Binding), SPEC-HAL-008 (Layout Engine), SPEC-HAL-024 (Coordinate Model), SPEC-HAL-094 (Component Geometry), SPEC-HAL-096B (Geometry Tokenization), SPEC-HAL-140 (Focus vs Capture), SPEC-HAL-098 (Cursor & Pointer System), SPEC-HAL-158 (Layout Authority)`
- named invariants (50): INV-SPLIT-A11Y-1 INV-SPLIT-A11Y-2 INV-SPLIT-A11Y-3 INV-SPLIT-CHILD-1 INV-SPLIT-CHILD-2 INV-SPLIT-CHILD-3 INV-SPLIT-COLLAPSE-1 INV-SPLIT-COLLAPSE-2 INV-SPLIT-COLLAPSE-3 INV-SPLIT-CURSOR-1 INV-SPLIT-CURSOR-2 INV-SPLIT-DBLCLICK-1 INV-SPLIT-FLEX-1 INV-SPLIT-FLEX-2 INV-SPLIT-FLEX-3 INV-SPLIT-HANDLE-1 INV-SPLIT-HANDLE-2 INV-SPLIT-HANDLE-3 INV-SPLIT-KB-1 INV-SPLIT-KB-2 INV-SPLIT-KB-3 INV-SPLIT-LAYOUT-1 INV-SPLIT-LAYOUT-2 INV-SPLIT-LAYOUT-3 INV-SPLIT-MINMAX-1 INV-SPLIT-MINMAX-2 INV-SPLIT-MINMAX-3 INV-SPLIT-NEST-1 INV-SPLIT-NEST-2 INV-SPLIT-NEST-3 INV-SPLIT-ORIENT-1 INV-SPLIT-ORIENT-2 INV-SPLIT-POS-1 INV-SPLIT-POS-2 INV-SPLIT-POS-3 INV-SPLIT-PTR-1 INV-SPLIT-PTR-2 INV-SPLIT-PTR-3 INV-SPLIT-PTR-4 INV-SPLIT-STATE-1 INV-SPLIT-STATE-2 INV-SPLIT-STATE-3 INV-SPLIT-STATE-4 INV-SPLIT-TX-1 INV-SPLIT-TX-2 INV-SPLIT-TX-3 INV-SPLIT-VIS-1 INV-SPLIT-VIS-2 INV-SPLIT-VIS-3 INV-SPLIT-VIS-4
- named forbidden behaviors (6): FORBID-SPLIT-1 FORBID-SPLIT-2 FORBID-SPLIT-3 FORBID-SPLIT-4 FORBID-SPLIT-5 FORBID-SPLIT-6
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 189

### SPEC-HAL-268-Proximity-Scroll-Edge-Driven-Cursor-Scrolling

- path: `docs/specs/SPEC-HAL-268-Proximity-Scroll-Edge-Driven-Cursor-Scrolling.md`
- title: SPEC-HAL-268: Proximity Scroll (Anchor-Displacement Cursor Scrolling)
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Supersedes:** Original edge-proximity design (v1)`
    - `**Layer:** Widget / Interaction`
- named invariants (5): INV-PROX-SCROLL-1 INV-PROX-SCROLL-2 INV-PROX-SCROLL-3 INV-PROX-SCROLL-4 INV-PROX-SCROLL-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 177,179,181,183,185

### SPEC-HAL-269-Toast-Notification-System

- path: `docs/specs/SPEC-HAL-269-Toast-Notification-System.md`
- title: SPEC-HAL-269: Toast Notification System
- status (verbatim): `**Status:** Proposed`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (13): INV-ANIM-ENTRY-VISUAL-ONLY INV-ANIM-EXIT-HIT INV-ANIM-TIMER INV-BG-FILL INV-DEFERRED-MUT INV-INPUT-NO-CAPTURE INV-LAYER INV-NO-MODAL INV-NO-SCRIM INV-TM-DEFERRED-RM INV-TM-LIFO-VISUAL INV-TM-MAX INV-TM-OWNER
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 61,65,68,69,72,74,77,81,82,139,193,198,199,259,260,261,262,282,283,298,299,325,326

### SPEC-HAL-269A-Toast-Stack-Interaction-Model

- path: `docs/specs/SPEC-HAL-269A-Toast-Stack-Interaction-Model.md`
- title: SPEC-HAL-269A: Toast Stack Interaction Model
- status (verbatim): `**Status:** Proposed`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-269 (Toast Notification System)`
    - `**Depends on:**`
- named invariants (7): INV-COLLAPSED-HIT INV-EXPANDED-HIT INV-GAP-CLOSE-VISUAL INV-HOVER-NO-CAPTURE INV-HOVER-STACK-RECT INV-SS-AUTHORITY INV-SS-SINGLE-ENTRY
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 179

### SPEC-HAL-270-Notification-Log-System

- path: `docs/specs/SPEC-HAL-270-Notification-Log-System.md`
- title: SPEC-HAL-270: Notification Log System
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (7): INV-NL-BORROW INV-NL-CAP INV-NL-IMMUTABLE INV-NL-ORDER INV-NL-OWNER INV-NL-SEPARATE INV-NL-TIMESTAMP
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-271-MenuSurfaceOverlay-Hover-Animation

- path: `docs/specs/SPEC-HAL-271-MenuSurfaceOverlay-Hover-Animation.md`
- title: SPEC-HAL-271: MenuSurfaceOverlay Hover Animation
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Overlay Rendering`
    - `**Scope:** `MenuSurfaceOverlay` only`
    - `**Depends on:**`
- named invariants (9): INV-G1 INV-G2 INV-HAL271-CHANGE-DETECT INV-HAL271-COSMETIC INV-HAL271-FADE-IN-ONLY INV-HAL271-NO-ANIM-HANDLE INV-HAL271-NO-TIMER INV-HAL271-PLACEMENT INV-HAL271-ZERO-ALLOC
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 45,116,125,127

### SPEC-HAL-272-ColorPicker-Structural-Contract-and-Invariants

- path: `docs/specs/SPEC-HAL-272-ColorPicker-Structural-Contract-and-Invariants.md`
- title: SPEC-HAL-272: ColorPicker — Structural Contract and Invariants
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Widget Primitives / Value Controls`
    - `**Scope:** Inline ColorPicker and composite ColorPickerField. OpacityPicker and palette systems are deferred.`
    - `**Depends on:**`
- named invariants (48): INV-272-BIND-1 INV-272-BIND-2 INV-272-BIND-3 INV-272-COMMIT-1 INV-272-COMMIT-2 INV-272-COMMIT-3 INV-272-COMMIT-4 INV-272-CV-1 INV-272-CV-2 INV-272-CV-3 INV-272-CV-4 INV-272-GRAD-1 INV-272-GRAD-2 INV-272-GRAD-3 INV-272-GRAD-4 INV-272-GRAD-5 INV-272-HEX-1 INV-272-HEX-2 INV-272-HEX-3 INV-272-HSV-1 INV-272-HSV-2 INV-272-HSV-3 INV-272-INLINE-1 INV-272-INLINE-2 INV-272-INT-1 INV-272-INT-2 INV-272-KBD-1 INV-272-KBD-2 INV-272-LAYOUT-1 INV-272-LAYOUT-2 INV-272-LAYOUT-3 INV-272-PAINT-1 INV-272-PAINT-2 INV-272-PAINT-3 INV-272-PAINT-4 INV-272-PHASE-1 INV-272-PHASE-2 INV-272-POPUP-1 INV-272-POPUP-2 INV-272-POPUP-3 INV-272-POPUP-4 INV-272-POPUP-5 INV-272-POPUP-6 INV-272-POPUP-7 INV-272-STATE-1 INV-272-STATE-2 INV-272-STATE-3 INV-272-STATE-4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 208

### SPEC-HAL-273-TimePicker-Structural-Contract-and-Invariants

- path: `docs/specs/SPEC-HAL-273-TimePicker-Structural-Contract-and-Invariants.md`
- title: SPEC-HAL-273: TimePicker — Structural Contract and Invariants
- status (verbatim): `**Status:** Implemented (Revision 4 — Final)`
- header fields (verbatim):
    - `**Depends on:**`
    - `**Amended by:** SPEC-HAL-273A (TimePicker Direction Amendment)`
- named invariants (45): INV-273-BOUND1 INV-273-BOUND2 INV-273-BOUND3 INV-273-BOUND4 INV-273-BOUND5 INV-273-C1 INV-273-C2 INV-273-C3 INV-273-C4 INV-273-C5 INV-273-C6 INV-273-CAP1 INV-273-CAP2 INV-273-CAP3 INV-273-CAP4 INV-273-CAP5 INV-273-COL1 INV-273-COL2 INV-273-COL3 INV-273-D1 INV-273-D2 INV-273-EDIT1 INV-273-EDIT2 INV-273-EDIT3 INV-273-KEY1 INV-273-KEY2 INV-273-KEY3 INV-273-KEY4 INV-273-KEY5 INV-273-L1 INV-273-R1 INV-273-R1A INV-273-R2 INV-273-R3 INV-273-R4 INV-273-R5 INV-273-S1 INV-273-S2 INV-273-S3 INV-273-S4 INV-273-S5 INV-273-V1 INV-273-V2 INV-273-V3 INV-273-V4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 40,43,46

### SPEC-HAL-273A-TimePicker-Direction-Amendment

- path: `docs/specs/SPEC-HAL-273A-TimePicker-Direction-Amendment.md`
- title: SPEC-HAL-273A: TimePicker Direction Amendment
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-273 (TimePicker)`
- named invariants (3): INV-273A-P1 INV-273A-P2 INV-273A-P3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-274-SegmentedControl-Structural-Contract-and-Invariants

- path: `docs/specs/SPEC-HAL-274-SegmentedControl-Structural-Contract-and-Invariants.md`
- title: SPEC-HAL-274: SegmentedControl — Structural Contract and Invariants
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (17): INV-274-I1 INV-274-I2 INV-274-I3 INV-274-I4 INV-274-L1 INV-274-L2 INV-274-L3 INV-274-R1 INV-274-R2 INV-274-R3 INV-274-R4 INV-274-R5 INV-274-S1 INV-274-S2 INV-274-V1 INV-274-V2 INV-274-V3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 51

### SPEC-HAL-275-RangeSlider-Structural-Contract-and-Invariants

- path: `docs/specs/SPEC-HAL-275-RangeSlider-Structural-Contract-and-Invariants.md`
- title: SPEC-HAL-275: RangeSlider — Structural Contract and Invariants
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (15): INV-275-H1 INV-275-H2 INV-275-H3 INV-275-I1 INV-275-I2 INV-275-I3 INV-275-I4 INV-275-L1 INV-275-R1 INV-275-R2 INV-275-R3 INV-275-R4 INV-275-V1 INV-275-V2 INV-275-V3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 33

### SPEC-HAL-276-MultiSelect-Structural-Contract-and-Invariants

- path: `docs/specs/SPEC-HAL-276-MultiSelect-Structural-Contract-and-Invariants.md`
- title: SPEC-HAL-276 v3: TagInput — Multi-Value Selection and Tag Creation Widget
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:**`
    - `**Supersedes:** SPEC-HAL-276 v1, SPEC-HAL-276 v2, SPEC-HAL-276A, SPEC-HAL-276B, SPEC-HAL-276C, SPEC-HAL-277`
- named invariants (58): INV-276-AN1 INV-276-AN2 INV-276-AN3 INV-276-AN4 INV-276-AN5 INV-276-ARCH1 INV-276-ARCH2 INV-276-ARCH3 INV-276-ARCH4 INV-276-C1 INV-276-C2 INV-276-C3 INV-276-C4 INV-276-CH1 INV-276-CH2 INV-276-CH3 INV-276-CH4 INV-276-CR1 INV-276-CR2 INV-276-CR3 INV-276-CR4 INV-276-CR5 INV-276-CR6 INV-276-CR7 INV-276-D1 INV-276-D2 INV-276-D3 INV-276-D4 INV-276-D5 INV-276-D6 INV-276-GH1 INV-276-GH2 INV-276-GH3 INV-276-GR1 INV-276-GR2 INV-276-GR3 INV-276-GR4 INV-276-POL1 INV-276-POL2 INV-276-POL3 INV-276-POL4 INV-276-PS1 INV-276-PS2 INV-276-PS3 INV-276-R1 INV-276-R2 INV-276-R3 INV-276-R4 INV-276-R5 INV-276-R6 INV-276-R7 INV-276-TC1 INV-276-TK1 INV-276-TK2 INV-276-UI1 INV-276-UI2 INV-276-UI3 INV-276-UI4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 48,383,390

### SPEC-HAL-278-Track-Widget-Display-Styles

- path: `docs/specs/SPEC-HAL-278-Track-Widget-Display-Styles.md`
- title: SPEC-HAL-278: Track Widget Display Styles
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (4): INV-278-A1 INV-278-A2 INV-278-A3 INV-278-A4
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-280-TimeSlotPicker

- path: `docs/specs/SPEC-HAL-280-TimeSlotPicker.md`
- title: SPEC-HAL-280: TimeSlotPicker — Constrained Time Selection from Available Slots
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (21): INV-280-C1 INV-280-C2 INV-280-C3 INV-280-DS1 INV-280-DS2 INV-280-DS3 INV-280-DS4 INV-280-I1 INV-280-I2 INV-280-I3 INV-280-I4 INV-280-I5 INV-280-L1 INV-280-L2 INV-280-R1 INV-280-R2 INV-280-R3 INV-280-R4 INV-280-V1 INV-280-V2 INV-280-V3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 47

### SPEC-HAL-281-TextField-Input-Mask-Mode

- path: `docs/specs/SPEC-HAL-281-TextField-Input-Mask-Mode.md`
- title: SPEC-HAL-281: Input Mask Mode for TextField
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-101 (TextField Widget), SPEC-HAL-054 (TextField Architecture)`
    - `**Depends on:**`
- named invariants (20): INV-281-B1 INV-281-B2 INV-281-B3 INV-281-B4 INV-281-B5 INV-281-B6 INV-281-B7 INV-281-B8 INV-281-B9 INV-281-M1 INV-281-M2 INV-281-M3 INV-281-R1 INV-281-R2 INV-281-R3 INV-281-VA1 INV-281-VA2 INV-281-VA3 INV-281-VA4 INV-281-X1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-282-TimeAxis-and-TimelineCanvas

- path: `docs/specs/SPEC-HAL-282-TimeAxis-and-TimelineCanvas.md`
- title: SPEC-HAL-282: TimeAxis and TimelineCanvas — Timeline Foundation Primitives
- status (verbatim): `**Status:** Superseded — never implemented. Superseded by SPEC-HAL-334 (Time Model), SPEC-HAL-335 (TemporalSubstrate Architecture), and SPEC-HAL-336 (TimelineHeader and TimelineCanvas).`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (25): INV-282-HTS1 INV-282-HTS2 INV-282-HTS3 INV-282-I1 INV-282-I2 INV-282-I3 INV-282-I4 INV-282-I5 INV-282-R1 INV-282-R10 INV-282-R11 INV-282-R2 INV-282-R3 INV-282-R4 INV-282-R5 INV-282-R6 INV-282-R7 INV-282-R8 INV-282-R9 INV-282-TA1 INV-282-TA2 INV-282-TA3 INV-282-TA4 INV-282-TA5 INV-282-TA6
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-283-TreeMap

- path: `docs/specs/SPEC-HAL-283-TreeMap.md`
- title: SPEC-HAL-283: TreeMap - Rectangular Hierarchical Area Visualization
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (12): INV-283-D1 INV-283-D2 INV-283-D3 INV-283-D4 INV-283-D5 INV-283-D6 INV-283-D7 INV-283-D8 INV-283-P1 INV-283-P2 INV-283-P3 INV-283-P4
- named forbidden behaviors (9): FORBID-283-0 FORBID-283-1 FORBID-283-2 FORBID-283-3 FORBID-283-4 FORBID-283-5 FORBID-283-6 FORBID-283-7 FORBID-283-8
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 67,433,508

### SPEC-HAL-284-Infinite-Canvas

- path: `docs/specs/SPEC-HAL-284-Infinite-Canvas.md`
- title: SPEC-HAL-284: Infinite Canvas — Pannable Zoomable Coordinate Space
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (29): INV-284-A1 INV-284-A2 INV-284-A2A INV-284-A3 INV-284-C1 INV-284-C2 INV-284-C3 INV-284-C4 INV-284-C5 INV-284-G1 INV-284-G2 INV-284-G3 INV-284-MM1 INV-284-MM2 INV-284-MM3 INV-284-P1 INV-284-P2 INV-284-P3 INV-284-PT1 INV-284-R1 INV-284-R2 INV-284-R3 INV-284-R4 INV-284-S1 INV-284-Z1 INV-284-Z2 INV-284-Z3 INV-284-Z4 INV-284-Z5
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 102,108,134

### SPEC-HAL-285-Canvas-Item-Protocol

- path: `docs/specs/SPEC-HAL-285-Canvas-Item-Protocol.md`
- title: SPEC-HAL-285: Canvas Projection Protocol
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (18): INV-285-A1 INV-285-A2 INV-285-A3 INV-285-A4 INV-285-G1 INV-285-G2 INV-285-I1 INV-285-I2 INV-285-ID1 INV-285-ID2 INV-285-P1 INV-285-P2 INV-285-P3 INV-285-P4 INV-285-P5 INV-285-PC1 INV-285-PC2 INV-285-PC3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 40,49,158,202,203,228

### SPEC-HAL-286-Node-Widget

- path: `docs/specs/SPEC-HAL-286-Node-Widget.md`
- title: SPEC-HAL-286: Node Widget — Visual Processing Block
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (25): INV-286-A1 INV-286-A2 INV-286-A3 INV-286-B1 INV-286-B2 INV-286-I1 INV-286-I2 INV-286-I3 INV-286-I4 INV-286-I5 INV-286-I6 INV-286-L1 INV-286-L2 INV-286-L3 INV-286-L4 INV-286-L5 INV-286-P1 INV-286-P2 INV-286-R1 INV-286-R2 INV-286-R3 INV-286-R4 INV-286-R5 INV-286-R6 INV-286-R7
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 61,198

### SPEC-HAL-287-Port-Model

- path: `docs/specs/SPEC-HAL-287-Port-Model.md`
- title: SPEC-HAL-287: Port Model — Connection Points and Type System
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (18): INV-287-A1 INV-287-A2 INV-287-CR1 INV-287-CR2 INV-287-CR3 INV-287-CR4 INV-287-CR5 INV-287-CR6 INV-287-H1 INV-287-H2 INV-287-H3 INV-287-R1 INV-287-R2 INV-287-R3 INV-287-R4 INV-287-T1 INV-287-T2 INV-287-T3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-288-Wire-Rendering

- path: `docs/specs/SPEC-HAL-288-Wire-Rendering.md`
- title: SPEC-HAL-288: Wire Rendering — Connection Visualization Between Ports
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (18): INV-288-A1 INV-288-A2 INV-288-G1 INV-288-G2 INV-288-G3 INV-288-G4 INV-288-H1 INV-288-H2 INV-288-H3 INV-288-H4 INV-288-R1 INV-288-R2 INV-288-R3 INV-288-R4 INV-288-R5 INV-288-T1 INV-288-T2 INV-288-T3
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 68

### SPEC-HAL-289-Connection-Interaction

- path: `docs/specs/SPEC-HAL-289-Connection-Interaction.md`
- title: SPEC-HAL-289: Connection Interaction — Drag-to-Connect Protocol
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (20): INV-287-CR1 INV-287-CR2 INV-287-CR4 INV-287-CR5 INV-287-R3 INV-289-C1 INV-289-C2 INV-289-C3 INV-289-C4 INV-289-C5 INV-289-C6 INV-289-C7 INV-289-C8 INV-289-F1 INV-289-F2 INV-289-F3 INV-289-R1 INV-289-R2 INV-289-R3 INV-289-SM1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-290-Node-Selection-and-Multi-Select

- path: `docs/specs/SPEC-HAL-290-Node-Selection-and-Multi-Select.md`
- title: SPEC-HAL-290: Node Selection and Multi-Select
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (24): INV-290-A1 INV-290-CP1 INV-290-CP2 INV-290-CP3 INV-290-D1 INV-290-D2 INV-290-DUP1 INV-290-DUP2 INV-290-I1 INV-290-I2 INV-290-I3 INV-290-M1 INV-290-M2 INV-290-M3 INV-290-M4 INV-290-RB1 INV-290-RB2 INV-290-RB3 INV-290-S1 INV-290-S2 INV-290-S3 INV-290-S4 INV-290-S5 INV-290-S6
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-291-Node-Search-Quick-Add

- path: `docs/specs/SPEC-HAL-291-Node-Search-Quick-Add.md`
- title: SPEC-HAL-291: Node Search / Quick Add
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (25): INV-291-C1 INV-291-C2 INV-291-C3 INV-291-C4 INV-291-I1 INV-291-I2 INV-291-I3 INV-291-I4 INV-291-I5 INV-291-OL1 INV-291-OL2 INV-291-OL3 INV-291-OL4 INV-291-OL5 INV-291-R1 INV-291-R2 INV-291-R3 INV-291-S1 INV-291-S2 INV-291-S3 INV-291-S4 INV-291-T1 INV-291-T2 INV-291-T3 INV-291-T4
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-292-Frame-and-Comment-Group

- path: `docs/specs/SPEC-HAL-292-Frame-and-Comment-Group.md`
- title: SPEC-HAL-292: Frame and Comment Group — Visual Containers
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (25): INV-292-A1 INV-292-A2 INV-292-A3 INV-292-CM1 INV-292-CM2 INV-292-CM3 INV-292-CM4 INV-292-CM5 INV-292-CM6 INV-292-HT1 INV-292-HT2 INV-292-I1 INV-292-I2 INV-292-I3 INV-292-I4 INV-292-I5 INV-292-I6 INV-292-I7 INV-292-R1 INV-292-R2 INV-292-R3 INV-292-R4 INV-292-R5 INV-292-R6 INV-292-R7
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 57

### SPEC-HAL-293-Node-Graph-Model

- path: `docs/specs/SPEC-HAL-293-Node-Graph-Model.md`
- title: SPEC-HAL-293: Node Graph Model — Data Structure and Serialization
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (25): INV-293-A1 INV-293-A2 INV-293-A3 INV-293-CAT1 INV-293-CAT2 INV-293-S1 INV-293-S2 INV-293-S2A INV-293-S3 INV-293-S4 INV-293-SG1 INV-293-T1 INV-293-T2 INV-293-T3 INV-293-T4 INV-293-U1 INV-293-U2 INV-293-U3 INV-293-U4 INV-293-U5 INV-293-U6 INV-293-V1 INV-293-V2 INV-293-V3 INV-293-V4
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 344

### SPEC-HAL-294-Node-Flow-Editor

- path: `docs/specs/SPEC-HAL-294-Node-Flow-Editor.md`
- title: SPEC-HAL-294: Node Flow View — Top-Level Composition Surface
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (15): INV-294-A1 INV-294-A2 INV-294-A3 INV-294-API1 INV-294-API2 INV-294-E1 INV-294-E2 INV-294-EV1 INV-294-EV2 INV-294-MV1 INV-294-MV2 INV-294-MV3 INV-294-MV4 INV-294-MV5 INV-294-RO1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 69,75,191,291

### SPEC-HAL-295-Custom-Render-Pass

- path: `docs/specs/SPEC-HAL-295-Custom-Render-Pass.md`
- title: SPEC-HAL-295: Custom Render Pass Extension Point
- status (verbatim): `**Status:** Implemented / Closed`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (17): INV-295-1 INV-295-2 INV-295-3 INV-295-4 INV-295-5 INV-295-6 INV-295-6A INV-295-7 INV-295-8 INV-295-DB1 INV-295-RES1 INV-295-RSZ1 INV-295-TEX1 INV-295-TEX2 INV-RG-001 INV-RG-002 INV-RG-015
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 459

### SPEC-HAL-296-Plot

- path: `docs/specs/SPEC-HAL-296-Plot.md`
- title: SPEC-HAL-296: Plot — Coordinate-Authority Rendering System
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (92): INV-296-1 INV-296-10 INV-296-11 INV-296-12 INV-296-13 INV-296-14 INV-296-15 INV-296-16 INV-296-17 INV-296-18 INV-296-19 INV-296-2 INV-296-3 INV-296-4 INV-296-5 INV-296-6 INV-296-7 INV-296-8 INV-296-9 INV-296-AA1 INV-296-AA2 INV-296-AA3 INV-296-AA4 INV-296-AA5 INV-296-AN1 INV-296-AN2 INV-296-DF1 INV-296-DF2 INV-296-DF3 INV-296-DRAG1 INV-296-DRAG2 INV-296-DRAG3 INV-296-GPU1 INV-296-GPU2 INV-296-GPU3 INV-296-HP1 INV-296-HP2 INV-296-HP3 INV-296-IA1 INV-296-IA2 INV-296-IA3 INV-296-IA4 INV-296-KB1 INV-296-KB2 INV-296-KB3 INV-296-LIVE1 INV-296-LIVE2 INV-296-LIVE3 INV-296-LIVE4 INV-296-LIVE5 INV-296-OFF1 INV-296-OFF2 INV-296-OFF3 INV-296-OFF4 INV-296-PB1 INV-296-PB2 INV-296-PB3 INV-296-PB4 INV-296-POOL1 INV-296-POOL2 INV-296-POOL3 INV-296-POOL4 INV-296-POOL5 INV-296-PR1 INV-296-PR2 INV-296-PR3 INV-296-PR4 INV-296-PR5 INV-296-PR6 INV-296-PR7 INV-296-PS1 INV-296-PS2 INV-296-S1 INV-296-S2 INV-296-SEL1 INV-296-SEL2 INV-296-SEL3 INV-296-SEL4 INV-296-THEME1 INV-296-THEME2 INV-296-THEME3 INV-296-THEME4 INV-296-THR1 INV-296-THR2 INV-296-THR3 INV-296-THR4 INV-296-THR5 INV-296-THR6 INV-296-TR1 INV-296-TR2 INV-296-VS1 INV-296-VS2
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 1078

### SPEC-HAL-296A-ScatterSeries

- path: `docs/specs/SPEC-HAL-296A-ScatterSeries.md`
- title: SPEC-HAL-296A: ScatterSeries — SDF Circle Rendering
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-296 §4.1 (Built-In Series), §14 (GPU Pipeline)`
- named invariants (7): INV-296-5 INV-296-GPU1 INV-296-SC1 INV-296-SC2 INV-296-SC3 INV-296-SC4 INV-296-SC5
- named forbidden behaviors (1): FORBID-296-SC1
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 326

### SPEC-HAL-296B-Plot-Connectors

- path: `docs/specs/SPEC-HAL-296B-Plot-Connectors.md`
- title: SPEC-HAL-296B: Plot Connector Primitives
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-296 §4.1 (Built-In Series), SPEC-HAL-296A (Circle Markers)`
- named invariants (5): INV-296B-1 INV-296B-2 INV-296B-3 INV-296B-4 INV-296B-5
- named forbidden behaviors (3): FORBID-296B-1 FORBID-296B-2 FORBID-296B-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 550,554,558

### SPEC-HAL-297-Plot-Tool-System

- path: `docs/specs/SPEC-HAL-297-Plot-Tool-System.md`
- title: SPEC-HAL-297: Plot Tool System
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (10): INV-297-1 INV-297-10 INV-297-2 INV-297-3 INV-297-4 INV-297-5 INV-297-6 INV-297-7 INV-297-8 INV-297-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-298-Widget-Spotlight

- path: `docs/specs/SPEC-HAL-298-Widget-Spotlight.md`
- title: SPEC-HAL-298: Widget Spotlight
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (9): INV-298-1 INV-298-2 INV-298-3 INV-298-4 INV-298-5 INV-298-6 INV-298-7 INV-298-8 INV-298-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-299-Plot-Price-Levels

- path: `docs/specs/SPEC-HAL-299-Plot-Price-Levels.md`
- title: SPEC-HAL-299: Plot Price Levels, Order Markers & Tags
- status (verbatim): `**Status:** Implemented`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (14): INV-299-1 INV-299-10 INV-299-11 INV-299-2 INV-299-3 INV-299-4 INV-299-5 INV-299-6 INV-299-7 INV-299-8 INV-299-9 INV-299-R1 INV-299-R2 INV-299-R3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-300-Depth-Bar-Series

- path: `docs/specs/SPEC-HAL-300-Depth-Bar-Series.md`
- title: SPEC-HAL-300: Depth Bar Series
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (10): INV-300-1 INV-300-10 INV-300-2 INV-300-3 INV-300-4 INV-300-5 INV-300-6 INV-300-7 INV-300-8 INV-300-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-301-Heatmap-Series

- path: `docs/specs/SPEC-HAL-301-Heatmap-Series.md`
- title: SPEC-HAL-301: Heatmap Series
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (4): INV-301-1 INV-301-2 INV-301-3 INV-301-4
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-302-Indicator-Series-Types

- path: `docs/specs/SPEC-HAL-302-Indicator-Series-Types.md`
- title: SPEC-HAL-302: Indicator Series Types
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (4): INV-302-1 INV-302-2 INV-302-3 INV-302-4
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-303-Order-Book-Widget

- path: `docs/specs/SPEC-HAL-303-Order-Book-Widget.md`
- title: SPEC-HAL-303: Order Book Widget
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (25): INV-303-0 INV-303-1 INV-303-10 INV-303-11 INV-303-12 INV-303-13 INV-303-14 INV-303-15 INV-303-16 INV-303-17 INV-303-18 INV-303-19 INV-303-2 INV-303-20 INV-303-21 INV-303-22 INV-303-23 INV-303-24 INV-303-3 INV-303-4 INV-303-5 INV-303-6 INV-303-7 INV-303-8 INV-303-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-305-Console-Widget

- path: `docs/specs/SPEC-HAL-305-Console-Widget.md`
- title: SPEC-HAL-305: Console Widget
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution)`
    - `**Scope boundary:** Console is a **text projection surface**.`
- named invariants (15): INV-305-0 INV-305-1 INV-305-10 INV-305-11 INV-305-12 INV-305-13 INV-305-14 INV-305-2 INV-305-3 INV-305-4 INV-305-5 INV-305-6 INV-305-7 INV-305-8 INV-305-9
- named forbidden behaviors (9): FORBID-305-0 FORBID-305-1 FORBID-305-2 FORBID-305-3 FORBID-305-4 FORBID-305-5 FORBID-305-6 FORBID-305-7 FORBID-305-8
- unnamed binding-verb lines: none

### SPEC-HAL-306-Pie-Donut-Chart

- path: `docs/specs/SPEC-HAL-306-Pie-Donut-Chart.md`
- title: SPEC-HAL-306: Pie / Donut Chart Widget
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution)`
- named invariants (5): INV-306-0 INV-306-1 INV-306-2 INV-306-3 INV-306-4
- named forbidden behaviors (3): FORBID-306-0 FORBID-306-1 FORBID-306-2
- unnamed binding-verb lines: none

### SPEC-HAL-307-Gauge-Widget

- path: `docs/specs/SPEC-HAL-307-Gauge-Widget.md`
- title: SPEC-HAL-307: Gauge Widget
- status (verbatim): `**Status:** Draft (v2)`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-278 (Radial Gauge Primitive)`
- named invariants (9): INV-307-0 INV-307-1 INV-307-2 INV-307-3 INV-307-4 INV-307-5 INV-307-6 INV-307-7 INV-307-8
- named forbidden behaviors (4): FORBID-307-0 FORBID-307-1 FORBID-307-2 FORBID-307-3
- unnamed binding-verb lines: none

### SPEC-HAL-308-Sparkline-Widget

- path: `docs/specs/SPEC-HAL-308-Sparkline-Widget.md`
- title: SPEC-HAL-308: Sparkline Widget
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution)`
- named invariants (7): INV-308-0 INV-308-1 INV-308-2 INV-308-3 INV-308-4 INV-308-5 INV-308-POLICY
- named forbidden behaviors (3): FORBID-308-0 FORBID-308-1 FORBID-308-2
- unnamed binding-verb lines: none

### SPEC-HAL-309-Documentation-System

- path: `docs/specs/SPEC-HAL-309-Documentation-System.md`
- title: SPEC-HAL-309: Documentation System
- status (verbatim): `**Status:** Adopted`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-000 §11 (Documentation Standards), SPEC-HAL-003 (Project Structure)`
- named invariants (9): INV-309-0 INV-309-1 INV-309-2 INV-309-3 INV-309-4 INV-309-5 INV-309-6 INV-309-7 INV-309-8
- named forbidden behaviors (9): FORBID-309-0 FORBID-309-1 FORBID-309-2 FORBID-309-3 FORBID-309-4 FORBID-309-5 FORBID-309-6 FORBID-309-7 FORBID-309-8
- unnamed binding-verb lines: none

### SPEC-HAL-310-Navigator

- path: `docs/specs/SPEC-HAL-310-Navigator.md`
- title: SPEC-HAL-310: Navigator — Multi-View Content Browser
- status (verbatim): `**Status:** Draft (v3)`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-188 (DataSource),`
- named invariants (17): INV-310-0 INV-310-1 INV-310-10 INV-310-11 INV-310-12 INV-310-13 INV-310-14 INV-310-15 INV-310-16 INV-310-2 INV-310-3 INV-310-4 INV-310-5 INV-310-6 INV-310-7 INV-310-8 INV-310-9
- named forbidden behaviors (8): FORBID-310-0 FORBID-310-1 FORBID-310-2 FORBID-310-3 FORBID-310-4 FORBID-310-5 FORBID-310-6 FORBID-310-7
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 846

### SPEC-HAL-311-Linear-Gauge

- path: `docs/specs/SPEC-HAL-311-Linear-Gauge.md`
- title: SPEC-HAL-311: Linear Gauge
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-307 (Gauge — shared types)`
- named invariants (4): INV-311-1 INV-311-2 INV-311-3 INV-311-4
- named forbidden behaviors (3): FORBID-311-1 FORBID-311-2 FORBID-311-3
- unnamed binding-verb lines: none

### SPEC-HAL-312-EventLog-Widget

- path: `docs/specs/SPEC-HAL-312-EventLog-Widget.md`
- title: SPEC-HAL-312: EventLog Widget
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
    - `**Scope boundary:** EventLog operates on **entries as items**.`
- named invariants (7): INV-312-1 INV-312-2 INV-312-3 INV-312-4 INV-312-5 INV-312-6 INV-312-7
- named forbidden behaviors (5): FORBID-312-1 FORBID-312-2 FORBID-312-3 FORBID-312-4 FORBID-312-5
- unnamed binding-verb lines: none

### SPEC-HAL-312A-EventLog-Row-Expansion

- path: `docs/specs/SPEC-HAL-312A-EventLog-Row-Expansion.md`
- title: SPEC-HAL-312A: EventLog Row Expansion
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (5): INV-312A-ACTIVATION-AUTHORITY INV-312A-EXACT-HEIGHT INV-312A-POLICY-ENFORCE INV-312A-SINGLE-SOURCE INV-312A-VARIABLE-SWITCH
- named forbidden behaviors (4): FORBID-312A-DIRECT-ROWMODEL FORBID-312A-MEASURE FORBID-312A-PAINT-TIME-STATE FORBID-312A-WIDTH-DEPENDENT
- unnamed binding-verb lines: none

### SPEC-HAL-313-Tabular-Row-Expansion

- path: `docs/specs/SPEC-HAL-313-Tabular-Row-Expansion.md`
- title: SPEC-HAL-313: Tabular Row Expansion (Substrate Primitive)
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Supersedes:** SPEC-HAL-312A §4–§8 (expansion state, policy, height propagation, activation, cell-painter detail rendering)`
    - `**Depends on:**`
- named invariants (11): INV-313-CAP-WRAP-1 INV-313-FACTORY-FN-1 INV-313-FACTORY-PURE-1 INV-313-FALLTHROUGH-1 INV-313-FILTER-UNMOUNT-1 INV-313-HEIGHT-EXACT-1 INV-313-NO-CONSUMER-1 INV-313-ORTHOGONAL-1 INV-313-PHASE-SEP-1 INV-313-SUBSTRATE-OWNS-1 INV-313-VIRT-BOUND-1
- named forbidden behaviors (4): FORBID-313-CONSUMER-STATE-1 FORBID-313-DIRECT-KEYCODE-1 FORBID-313-SELECTION-OVERLAY-BLEED-1 FORBID-313-WIDGET-FACTORY-IN-MODEL-1
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 75,76,77,248,249,250,251

### SPEC-HAL-315-Read-Only-Text-Selection

- path: `docs/specs/SPEC-HAL-315-Read-Only-Text-Selection.md`
- title: SPEC-HAL-315: Read-Only Text Selection
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (5): INV-315-1 INV-315-2 INV-315-3 INV-315-4 INV-315-5
- named forbidden behaviors (5): FORBID-315-1 FORBID-315-2 FORBID-315-3 FORBID-315-4 FORBID-315-5
- unnamed binding-verb lines: none

### SPEC-HAL-316-Annotation-Layer

- path: `docs/specs/SPEC-HAL-316-Annotation-Layer.md`
- title: SPEC-HAL-316: Annotation Layer
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (7): INV-316-1 INV-316-2 INV-316-3 INV-316-4 INV-316-5 INV-316-6 INV-316-7
- named forbidden behaviors (4): FORBID-316-1 FORBID-316-2 FORBID-316-3 FORBID-316-4
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 533,537,543,548

### SPEC-HAL-317-Agent-Integration

- path: `docs/specs/SPEC-HAL-317-Agent-Integration.md`
- title: SPEC-HAL-317: Agent Integration Architecture
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (9): INV-317-1 INV-317-2 INV-317-3 INV-317-4 INV-317-5 INV-317-6 INV-317-7 INV-317-8 INV-317-9
- named forbidden behaviors (6): FORBID-317-1 FORBID-317-2 FORBID-317-3 FORBID-317-4 FORBID-317-5 FORBID-317-6
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 591,596,601,606,611,613,616,617

### SPEC-HAL-317A-Semantic-Events

- path: `docs/specs/SPEC-HAL-317A-Semantic-Events.md`
- title: SPEC-HAL-317A: Semantic Agent Event Model
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-317 §4 (Event Channel)`
- named invariants (3): INV-317A-1 INV-317A-2 INV-317A-3
- named forbidden behaviors (2): FORBID-317A-1 FORBID-317A-2
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 312,318

### SPEC-HAL-318-Tower

- path: `docs/specs/SPEC-HAL-318-Tower.md`
- title: SPEC-HAL-318: Tower — Agent Orchestration Daemon
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (4): INV-318-1 INV-318-2 INV-318-3 INV-318-4
- named forbidden behaviors (3): FORBID-318-1 FORBID-318-2 FORBID-318-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 356,360,365

### SPEC-HAL-319-Runtime-UI-Composition

- path: `docs/specs/SPEC-HAL-319-Runtime-UI-Composition.md`
- title: SPEC-HAL-319: Runtime UI Composition via Agent
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (6): INV-319-1 INV-319-2 INV-319-3 INV-319-4 INV-319-5 INV-319-6
- named forbidden behaviors (4): FORBID-318-1 FORBID-319-1 FORBID-319-2 FORBID-319-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 453,459,460,464

### SPEC-HAL-320-MCP-Bridge-and-Remote-Agent-Orchestration

- path: `docs/specs/SPEC-HAL-320-MCP-Bridge-and-Remote-Agent-Orchestration.md`
- title: SPEC-HAL-320: Halcyon MCP Bridge — Remote Agent Orchestration
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-317 (Agent Infrastructure), SPEC-HAL-318 (Tower), SPEC-HAL-319 (Runtime UI Composition)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 38

### SPEC-HAL-321-Assembly-Composition-Protocol

- path: `docs/specs/SPEC-HAL-321-Assembly-Composition-Protocol.md`
- title: SPEC-HAL-321: Assembly Composition Protocol
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (6): INV-321-1 INV-321-2 INV-321-3 INV-321-4 INV-321-5 INV-321-6
- named forbidden behaviors (3): FORBID-321-1 FORBID-321-2 FORBID-321-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 306,316,318,320

### SPEC-HAL-322-Wireframe-Direct-Manipulation

- path: `docs/specs/SPEC-HAL-322-Wireframe-Direct-Manipulation.md`
- title: SPEC-HAL-322: Wireframe Direct Manipulation
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-319 (Wireframe), SPEC-HAL-321 (Assembly), SPEC-HAL-002 (Constitution)`
- named invariants (6): INV-322-1 INV-322-2 INV-322-3 INV-322-4 INV-322-5 INV-322-6
- named forbidden behaviors (4): FORBID-322-1 FORBID-322-2 FORBID-322-3 FORBID-322-4
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 29,265,288,292,295,298

### SPEC-HAL-325-Fresnel-Button-Dynamic-Edge-Glow

- path: `docs/specs/SPEC-HAL-325-Fresnel-Button-Dynamic-Edge-Glow.md`
- title: SPEC-HAL-325: Fresnel Button — Dynamic Edge Glow
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-HAL-011 (Button), SPEC-HAL-021 (Hover Animation), SPEC-HAL-093 (Pixel Stability)`
- named invariants (4): INV-HAL-325-1 INV-HAL-325-2 INV-HAL-325-3 INV-HAL-325-4
- named forbidden behaviors (3): FORBID-HAL-325-1 FORBID-HAL-325-2 FORBID-HAL-325-3
- unnamed binding-verb lines: none

### SPEC-HAL-326-Tree-Structured-Focus-Navigation

- path: `docs/specs/SPEC-HAL-326-Tree-Structured-Focus-Navigation.md`
- title: SPEC-HAL-326: Tree-Structured Focus Navigation
- status (verbatim): `(NO STATUS LINE FOUND)`
- header fields (verbatim):
    - `**Extends:** SPEC-HAL-038 (Focus), SPEC-HAL-176 (Keyboard Routing)`
- named invariants (6): INV-FNAV-1 INV-FNAV-2 INV-FNAV-3 INV-FNAV-4 INV-FNAV-5 INV-FNAV-6
- named forbidden behaviors (3): FORBID-FNAV-1 FORBID-FNAV-2 FORBID-FNAV-3
- unnamed binding-verb lines: none

### SPEC-HAL-327-Deferred-Popup-Paint

- path: `docs/specs/SPEC-HAL-327-Deferred-Popup-Paint.md`
- title: RFC: Deferred Popup Paint
- status (verbatim): `(NO STATUS LINE FOUND)`
- header fields (verbatim):
    - `**Extends:** SPEC-HAL-127 (Overlay Stack), SPEC-HAL-081C (Overlay Surface)`
- named invariants (5): INV-POPUP-1 INV-POPUP-2 INV-POPUP-3 INV-POPUP-4 INV-POPUP-5
- named forbidden behaviors (2): FORBID-POPUP-1 FORBID-POPUP-2
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 167,170,173,174,188,192

### SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture

- path: `docs/specs/SPEC-HAL-328-Keyboard-Authority-Focus-and-Capture.md`
- title: SPEC-HAL-328: Keyboard Authority, Focus, and Capture
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Supersedes as unified reference:**`
- named invariants (42): INV-CAPTURE-DOMAINED INV-CAPTURE-EXCLUSIVE INV-CAPTURE-EXPLICIT-ONLY INV-ESCAPE-RELEASES-CAPTURE INV-F0 INV-F1 INV-F10 INV-F12 INV-F3 INV-F5 INV-F7 INV-F8 INV-F9 INV-FC-2 INV-FC-3 INV-FC-7 INV-FC-COLOR INV-FC-CONTROL-BORDER INV-FC-NO-NEW-GEOMETRY INV-FC-NO-OVERLAY-PAINT INV-FC-NO-PARALLEL-STATE INV-FC-PAINT-OWNER INV-FC-SINGLETON INV-FC-WIDGET-GEOMETRY INV-FC-WIDTHS INV-FOCUS-NO-AUTHORITY INV-FOCUS-STABILITY INV-FOCUS-VISIBILITY-ONLY INV-KBD-MODE-1 INV-KBD-MODE-10 INV-KBD-MODE-2 INV-KBD-MODE-3 INV-KBD-MODE-4 INV-KBD-MODE-5 INV-KBD-MODE-6 INV-KBD-MODE-7 INV-KBD-MODE-8 INV-KBD-MODE-9 INV-KEYBOARD-NO-AUTO-CAPTURE INV-SPATIAL-2 INV-SPATIAL-3 INV-TREE-NAV-SCOPE
- named forbidden behaviors (16): FORBID-FC-CAPTURE-COLOR FORBID-FC-CONTROL-BORDER-CAPTURE FORBID-FC-CUSTOM-INDICATOR-COLOR FORBID-FC-DEFOCUS-ON-ESCAPE FORBID-FC-FOCUS-MEMORY-ON-ESCAPE FORBID-FC-FRAMEWORK-INDICATOR FORBID-FC-INLINE-PAINT FORBID-FC-NEW-PRIMITIVE FORBID-FC-PARALLEL-STATE FORBID-FC-WIDGET-ANIMATION FORBID-FC-WIDGET-FOCUS-ANIM FORBID-KBD-ESCAPE-SEMANTICS FORBID-KBD-HEURISTIC-ROUTING FORBID-KBD-IMPLICIT-CAPTURE FORBID-KBD-MODE-BYPASS FORBID-KBD-NAV-MUTATION
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 367,379,382,404,535,620,713,756,817,845,887,889,905,907,909,944,949,950,955,961,1038

### SPEC-HAL-328A-Category-K-Amendment

- path: `docs/specs/SPEC-HAL-328A-Category-K-Amendment.md`
- title: SPEC-HAL-329: KeybindEditor — Single-Stroke Keybinding Capture Widget
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (9): INV-KBE-BACKSPACE-CLEARS INV-KBE-DISPLAY-CANONICAL INV-KBE-EXPLICIT-COMMIT INV-KBE-NO-OVERRIDE-ESCAPE INV-KBE-NO-OVERRIDE-TAB INV-KBE-NO-REGISTRY INV-KBE-ONE-SHOT INV-KBE-SOVEREIGNTY INV-KBE-VERBATIM-COMMIT
- named forbidden behaviors (8): FORBID-KBD-ESCAPE-SEMANTICS FORBID-KBE-ESCAPE-OVERRIDE FORBID-KBE-MODIFIER-ONLY-COMMIT FORBID-KBE-MULTI-COMMIT FORBID-KBE-NORMALIZATION FORBID-KBE-OS-COMMIT FORBID-KBE-REGISTRY-ACCESS FORBID-KBE-TAB-OVERRIDE
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 71,358,360,362,364,366,368,370,392

### SPEC-HAL-331-Cell-Interaction-Policy

- path: `docs/specs/SPEC-HAL-331-Cell-Interaction-Policy.md`
- title: SPEC-HAL-331: Cell Interaction Policy
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Extends:** SPEC-HAL-260A §11 (PropertyEditorPolicy)`
    - `**Depends on:**`
- named invariants (8): INV-331-1 INV-331-2 INV-331-3 INV-331-4 INV-331-5 INV-331-6 INV-331-7 INV-331-8
- named forbidden behaviors (9): FORBID-315-4 FORBID-331-1 FORBID-331-2 FORBID-331-3 FORBID-331-4 FORBID-331-5 FORBID-331-6 FORBID-331-7 FORBID-331-8
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 192,316

### SPEC-HAL-332-Professional-Visual-Charter

- path: `docs/specs/SPEC-HAL-332-Professional-Visual-Charter.md`
- title: SPEC-HAL-332 — Professional Visual Charter
- status (verbatim): `**Status:** PROPOSED`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-332A-Visual-Charter-Principle-2-Refinement

- path: `docs/specs/SPEC-HAL-332A-Visual-Charter-Principle-2-Refinement.md`
- title: SPEC-HAL-332A — Visual Charter Principle 2 Refinement: Tonal Compression and Saturation Discipline
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-332 (Professional Visual Charter), §4 Principle 2`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection

- path: `docs/specs/SPEC-HAL-333-Menu-Bar-Host-and-Native-Projection.md`
- title: SPEC-HAL-333: Menu Bar Host and Native Projection
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Host / Platform Projection / Application Integration / Interaction Contract`
    - `**Scope:** Menu host layer — the application main menu, its macOS native projection, its framework-rendered in-window realization, and its application-level integration. Excludes context menus, dropdowns, popovers, menu surfaces, menu items, and in-menu interaction (SPEC-HAL-122, SPEC-HAL-222, SPEC-HAL-223).`
- named invariants (40): INV-A1 INV-A2 INV-A3 INV-A4 INV-A5 INV-A6 INV-B1 INV-B2 INV-B3 INV-B4 INV-B5 INV-C1 INV-C10 INV-C2 INV-C3 INV-C4 INV-C5 INV-C6 INV-C7 INV-C8 INV-C9 INV-D1 INV-D2 INV-D3 INV-D4 INV-D5 INV-D6 INV-E1 INV-E2 INV-E3 INV-F1 INV-F2 INV-F3 INV-G1 INV-G2 INV-G3 INV-G4 INV-S1 INV-S2 INV-S3
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-334-Time-Model

- path: `docs/specs/SPEC-HAL-334-Time-Model.md`
- title: SPEC-HAL-334: Time Model — Timestamp and Civil Types
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (5): INV-334-1 INV-334-2 INV-334-3 INV-334-4 INV-334-5
- named forbidden behaviors (3): FORBID-334-1 FORBID-334-2 FORBID-334-3
- unnamed binding-verb lines: none

### SPEC-HAL-335-TemporalSubstrate-Architecture

- path: `docs/specs/SPEC-HAL-335-TemporalSubstrate-Architecture.md`
- title: SPEC-HAL-335: TemporalSubstrate Architecture
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Amended by:** SPEC-HAL-337 (Shared Topology Substrate) — bound-mode row-geometry source (§7)`
    - `**Layer:** Substrate (Structural Engine)`
    - `**Supersedes:** SPEC-HAL-282 (TimeAxis and TimelineCanvas) — model layer`
    - `**Depends on:**`
- named invariants (25): INV-164-2 INV-284-C5 INV-334-3 INV-335-D1 INV-335-D2 INV-335-D3 INV-335-D4 INV-335-G1 INV-335-G2 INV-335-G3 INV-335-G4 INV-335-G5 INV-335-G6 INV-335-G7 INV-335-I1 INV-335-ID1 INV-335-L1 INV-335-L2 INV-335-R1 INV-335-R2 INV-335-S1 INV-335-S2 INV-337-R1 INV-CMS-002 INV-ROW-INDEX-EPHEMERAL
- named forbidden behaviors (6): FORBID-335-1 FORBID-335-2 FORBID-335-3 FORBID-335-4 FORBID-335-5 FORBID-337-2
- unnamed binding-verb lines: none

### SPEC-HAL-336-TimelineHeader-and-TimelineCanvas

- path: `docs/specs/SPEC-HAL-336-TimelineHeader-and-TimelineCanvas.md`
- title: SPEC-HAL-336: TimelineHeader and TimelineCanvas
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Supersedes:** SPEC-HAL-282 (TimeAxis and TimelineCanvas) — widget layer`
    - `**Depends on:**`
- named invariants (25): INV-164-2 INV-335-D4 INV-335-G3 INV-335-G4 INV-335-G5 INV-335-I1 INV-335-R2 INV-336-1 INV-336-H1 INV-336-I1 INV-336-I2 INV-336-R1 INV-336-R2 INV-336-R3 INV-336-R4 INV-336-R5 INV-336-R6 INV-336-R7 INV-336-R8 INV-337-O1 INV-337-S1 INV-338-G1 INV-338-P3 INV-GEOM-PARITY INV-HTSROWS-1
- named forbidden behaviors (7): FORBID-336-1 FORBID-336-2 FORBID-336-3 FORBID-336-4 FORBID-336-5 FORBID-337-2 FORBID-337-4
- unnamed binding-verb lines: none

### SPEC-HAL-337-Shared-Topology-Substrate

- path: `docs/specs/SPEC-HAL-337-Shared-Topology-Substrate.md`
- title: SPEC-HAL-337: Shared Topology Substrate — HTS Ownership and Mutation Law
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Amends:** SPEC-HAL-259 (HierarchicalTabularSubstrate) — ownership and consumer language`
    - `**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-082A (MWA Amendment), SPEC-HAL-161`
- named invariants (11): INV-337-A1 INV-337-M1 INV-337-M2 INV-337-O1 INV-337-O2 INV-337-P1 INV-337-R1 INV-337-S1 INV-337-X1 INV-PE-INTENT-FUNNEL INV-TV-5
- named forbidden behaviors (3): FORBID-337-1 FORBID-337-2 FORBID-337-4
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 74

### SPEC-HAL-338-Connector-Route-Geometry

- path: `docs/specs/SPEC-HAL-338-Connector-Route-Geometry.md`
- title: SPEC-HAL-338: Connector Route Geometry
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Engine (Structural Geometry)`
    - `**Depends on:**`
- named invariants (13): INV-288-G1 INV-288-G2 INV-288-H2 INV-288-R1 INV-335-D1 INV-335-D4 INV-336-R8 INV-338-G1 INV-338-G2 INV-338-G3 INV-338-P1 INV-338-P2 INV-338-P3
- named forbidden behaviors (4): FORBID-338-1 FORBID-338-2 FORBID-338-3 FORBID-338-4
- unnamed binding-verb lines: none

### SPEC-HAL-339-Temporal-Containment-and-the-SpanTree-Projection

- path: `docs/specs/SPEC-HAL-339-Temporal-Containment-and-the-SpanTree-Projection.md`
- title: SPEC-HAL-339: Temporal Containment and the SpanTree Projection
- status (verbatim): `**Status:** Ruled — fork (b), SpanTree-first, adopted (§6). §7 answered by SPEC-HAL-340 (Q1) and SPEC-HAL-341 (Q2–Q8). No code is authorized by this document; implementation is gated by SPEC-HAL-341 tasks.`
- header fields (verbatim):
    - `**Layer:** Architecture (Projection Family)`
    - `**Depends on:**`
- named invariants (2): INV-335-G3 INV-336-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-340-Temporal-Containment

- path: `docs/specs/SPEC-HAL-340-Temporal-Containment.md`
- title: SPEC-HAL-340: Temporal Containment
- status (verbatim): `**Status:** Design — Binding upon adoption (implementation gated on task authorization; no code authorized by this document)`
- header fields (verbatim):
    - `**Layer:** Substrate (Structural Engine)`
    - `**Depends on:**`
- named invariants (12): INV-334-3 INV-335-D1 INV-335-D2 INV-335-ID1 INV-340-C1 INV-340-C2 INV-340-C3 INV-340-C4 INV-340-C5 INV-340-C6 INV-341-V2 INV-341-V7
- named forbidden behaviors (4): FORBID-340-1 FORBID-340-2 FORBID-340-3 FORBID-340-4
- unnamed binding-verb lines: none

### SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In

- path: `docs/specs/SPEC-HAL-341-SpanTreeView-Dimensional-Drill-In.md`
- title: SPEC-HAL-341: SpanTreeView — Dimensional Drill-In
- status (verbatim): `**Status:** Design — Binding upon adoption (implementation gated on task authorization; no code authorized by this document)`
- header fields (verbatim):
    - `**Layer:** Projection (Widget)`
    - `**Depends on:**`
- named invariants (12): INV-335-G3 INV-335-ID1 INV-335-S2 INV-340-C1 INV-340-C2 INV-341-V1 INV-341-V2 INV-341-V3 INV-341-V4 INV-341-V5 INV-341-V6 INV-341-V7
- named forbidden behaviors (6): FORBID-341-1 FORBID-341-2 FORBID-341-3 FORBID-341-4 FORBID-341-5 FORBID-341-6
- unnamed binding-verb lines: none

### SPEC-HAL-342-Temporal-Emphasis

- path: `docs/specs/SPEC-HAL-342-Temporal-Emphasis.md`
- title: SPEC-HAL-342: Temporal Emphasis
- status (verbatim): `**Status:** Design — Binding upon adoption (implementation gated on task authorization; no code authorized by this document)`
- header fields (verbatim):
    - `**Layer:** Substrate (Structural Engine)`
    - `**Depends on:**`
- named invariants (14): INV-335-D3 INV-335-ID1 INV-335-S1 INV-335-S2 INV-340-C1 INV-340-C4 INV-342-E1 INV-342-E2 INV-342-E3 INV-342-E4 INV-342-E5 INV-342-E6 INV-342-E7 INV-342-E8
- named forbidden behaviors (8): FORBID-340-1 FORBID-342-1 FORBID-342-2 FORBID-342-3 FORBID-342-4 FORBID-342-5 FORBID-342-6 FORBID-342-7
- unnamed binding-verb lines: none

### SPEC-HAL-343-Spatial-Subsystem-Reconciliation

- path: `docs/specs/SPEC-HAL-343-Spatial-Subsystem-Reconciliation.md`
- title: SPEC-HAL-343: Spatial Subsystem Reconciliation
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Depends on:**`
- named invariants (20): INV-343-A1 INV-343-A2 INV-343-I1 INV-343-I2 INV-343-M1 INV-343-M2 INV-343-M3 INV-343-P0 INV-343-P1 INV-343-P2 INV-343-P3 INV-343-P4 INV-343-S1 INV-343-S2 INV-343-S3 INV-343-S4 INV-343-V1 INV-343-V2 INV-343-V3 INV-343-V4
- named forbidden behaviors (5): FORBID-343-1 FORBID-343-2 FORBID-343-3 FORBID-343-4 FORBID-343-5
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 204,214,225,233,276,292,352,446,450,471,534,592

### SPEC-HAL-344-Console-FPS-Diagnostic-and-Remediation

- path: `docs/specs/SPEC-HAL-344-Console-FPS-Diagnostic-and-Remediation.md`
- title: SPEC-HAL-344: Console FPS Diagnostic and Remediation
- status (verbatim): `**Status:** Verified`
- header fields (verbatim):
    - `**Layer:** Console Paint / Renderer Text Compile`
- named invariants (11): INV-344-0 INV-344-1 INV-344-10 INV-344-2 INV-344-3 INV-344-4 INV-344-5 INV-344-6 INV-344-7 INV-344-8 INV-344-9
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-345-ListView-TreeView-Performance-Diagnostic-and-Remediation

- path: `docs/specs/SPEC-HAL-345-ListView-TreeView-Performance-Diagnostic-and-Remediation.md`
- title: SPEC-HAL-345: ListView and TreeView Performance Diagnostic and Remediation
- status (verbatim): `**Status:** Complete`
- header fields (verbatim):
    - `**Layer:** Showcase dev build profile / ListView / TreeView / Text shaping hot path`
- named invariants (6): INV-345-0 INV-345-1 INV-345-2 INV-345-3 INV-345-4 INV-345-5
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-346-Oracle-Driven-Interaction-Fuzzing-and-Confidence-Smoke-Testing

- path: `docs/specs/SPEC-HAL-346-Oracle-Driven-Interaction-Fuzzing-and-Confidence-Smoke-Testing.md`
- title: SPEC-HAL-346: Oracle-Driven Interaction Fuzzing and Confidence Smoke Testing
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Layer:** Verification / Interaction Runtime / Developer Tooling`
    - `**Depends on:**`
- named invariants (24): INV-346-1 INV-346-10 INV-346-11 INV-346-12 INV-346-13 INV-346-14 INV-346-15 INV-346-16 INV-346-17 INV-346-18 INV-346-19 INV-346-2 INV-346-20 INV-346-21 INV-346-22 INV-346-23 INV-346-24 INV-346-3 INV-346-4 INV-346-5 INV-346-6 INV-346-7 INV-346-8 INV-346-9
- named forbidden behaviors (18): FORBID-346-1 FORBID-346-10 FORBID-346-11 FORBID-346-12 FORBID-346-13 FORBID-346-14 FORBID-346-15 FORBID-346-16 FORBID-346-17 FORBID-346-18 FORBID-346-2 FORBID-346-3 FORBID-346-4 FORBID-346-5 FORBID-346-6 FORBID-346-7 FORBID-346-8 FORBID-346-9
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 42,58,112,128,130,137,143,154,166,171,177,195,199,207,227,238,241,249,252,253,308,440,449,467,471,516,526,528,532,535,587,602,607,621,624,628,649,668,684,690,703,714,735,740,794,805,812,860,881,900,911,940,960,993,1050,1055,1265,1286,1288,1292,1296,1301,1561,1566,1611,1619,1621,1672,1719,1723,1724,1771,1773,1775,1779,1782,1821,1878,1879,1904,1905,2058,2095,2285,2314,2337,2346,2359,2362,2377,2378,2409,2451

### SPEC-HAL-347-ListView-Focused-Row-Observation

- path: `docs/specs/SPEC-HAL-347-ListView-Focused-Row-Observation.md`
- title: SPEC-HAL-347: ListView Focused-Row Observation
- status (verbatim): `**Status:** Active / Binding`
- header fields (verbatim):
    - `**Layer:** ListView Consumer API / Interaction Observation`
    - `**Scope:** ListView intent configuration, row-axis focus observation, activation delivery`
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-175, SPEC-HAL-178, SPEC-HAL-179, SPEC-HAL-187, SPEC-HAL-192, SPEC-HAL-193, SPEC-HAL-200, SPEC-HAL-262, SPEC-HAL-313`
    - `**Narrowly amends:** SPEC-HAL-178 selection-storage wording for current ListView; SPEC-HAL-187 selection/focus delegation wording; SPEC-HAL-193 §2–§3 public-surface lock; SPEC-HAL-200 pre-interaction configuration and multi-range-drag preset; SPEC-HAL-262 §14 ListView configuration statement`
- named invariants (9): INV-347-AUTHORITY-1 INV-347-BORROW-1 INV-347-CLOSED-1 INV-347-DISTINCTION-1 INV-347-DRAG-1 INV-347-IDENTITY-1 INV-347-POLICY-1 INV-347-POLICY-LOCK-1 INV-347-PRESENTATION-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-348-Optional-Tabular-Header-Band

- path: `docs/specs/SPEC-HAL-348-Optional-Tabular-Header-Band.md`
- title: SPEC-HAL-348: Optional Tabular Header Band
- status (verbatim): `**Status:** Active / Binding`
- header fields (verbatim):
    - `**Layer:** ListView and TreeView Consumer API / Composite Presentation`
    - `**Scope:** Header-band presence only`
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-179, SPEC-HAL-186, SPEC-HAL-192, SPEC-HAL-193, SPEC-HAL-262`
    - `**Narrowly amends:** SPEC-HAL-179 §3.3 and §8; SPEC-HAL-193 §3; SPEC-HAL-262 §§3 and 10`
- named invariants (6): INV-348-BODY-1 INV-348-CLOSED-1 INV-348-COLUMN-1 INV-348-GEOMETRY-1 INV-348-NATURAL-1 INV-348-PARITY-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-349-SectionHeader-Emphasis

- path: `docs/specs/SPEC-HAL-349-SectionHeader-Emphasis.md`
- title: SPEC-HAL-349: SectionHeader Emphasis
- status (verbatim): `**Status:** Active / Binding`
- header fields (verbatim):
    - `**Layer:** Visual Primitive / Dense Composition`
    - `**Scope:** SectionHeader presentation only`
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-092, SPEC-HAL-096, SPEC-HAL-214, SPEC-HAL-332`
    - `**Narrowly amends:** SPEC-HAL-214 invariant classes C, D, and E`
- named invariants (6): INV-349-NO-HIERARCHY-1 INV-349-SECONDARY-1 INV-349-SINGLE-PRIMITIVE-1 INV-349-SURFACE-1 INV-349-TEXT-1 INV-349-THEME-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-350-Readout-Typography

- path: `docs/specs/SPEC-HAL-350-Readout-Typography.md`
- title: SPEC-HAL-350: Readout Typography
- status (verbatim): `**Status:** Active / Binding`
- header fields (verbatim):
    - `**Layer:** Visual Primitive / Dense Readouts`
    - `**Scope:** `StatusGrid` and `KeyValueStrip` label/value typography`
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-092, SPEC-HAL-096, SPEC-HAL-096B, SPEC-HAL-332`
- named invariants (6): INV-350-CLIP-1 INV-350-GEOMETRY-1 INV-350-HIERARCHY-1 INV-350-OWNER-1 INV-350-SELECTION-1 INV-350-THEME-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-351-Section-Surface-Family

- path: `docs/specs/SPEC-HAL-351-Section-Surface-Family.md`
- title: SPEC-HAL-351: Section Surface Family
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Visual Primitive / Dense Composition`
    - `**Scope:** `SectionBandHeader`, `SectionMetaHeader`, and `DisclosureSectionHeader``
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-214, SPEC-HAL-215, SPEC-HAL-224, SPEC-HAL-260A, SPEC-HAL-332, SPEC-HAL-349, SPEC-HAL-350`
- named invariants (12): INV-351-BAND-1 INV-351-CONTROLLER-1 INV-351-DISCLOSURE-1 INV-351-DISCLOSURE-2 INV-351-DISCLOSURE-3 INV-351-HEADER-1 INV-351-INDICATOR-1 INV-351-META-1 INV-351-NO-CARD-1 INV-351-SCROLL-1 INV-351-SPLIT-1 INV-351-THEME-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions

- path: `docs/specs/SPEC-HAL-352-Transient-Scroll-Anchoring-Transactions.md`
- title: SPEC-HAL-352: Transient Scroll Anchoring Transactions
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Core scroll substrate / frame pipeline`
    - `**Scope:** Explicit vertical layout-change anchoring inside `ScrollArea``
    - `**Extends:** SPEC-HAL-131A`
    - `**Depends on:** SPEC-HAL-024, SPEC-HAL-026, SPEC-HAL-086, SPEC-HAL-088, SPEC-HAL-110, SPEC-HAL-128, SPEC-HAL-131A, SPEC-HAL-151`
- named invariants (55): INV-352-COLLAPSE-1 INV-352-COLLAPSE-2 INV-352-COLLAPSE-3 INV-352-COLLAPSE-4 INV-352-DIRTY-1 INV-352-DIRTY-2 INV-352-DOMAIN-1 INV-352-EXPAND-1 INV-352-EXPAND-2 INV-352-EXPAND-3 INV-352-EXPAND-4 INV-352-FAIL-1 INV-352-FAIL-2 INV-352-FOCUS-1 INV-352-FOCUS-2 INV-352-GEOM-1 INV-352-GEOM-2 INV-352-GEOM-3 INV-352-GEOM-4 INV-352-INPUT-1 INV-352-INPUT-2 INV-352-LIFE-1 INV-352-LIFE-2 INV-352-LIFE-3 INV-352-LIFE-4 INV-352-LIFE-5 INV-352-LINK-1 INV-352-LINK-2 INV-352-OWNER-1 INV-352-OWNER-2 INV-352-OWNER-3 INV-352-OWNER-4 INV-352-OWNER-5 INV-352-OWNER-6 INV-352-PIPELINE-1 INV-352-PIPELINE-2 INV-352-PIPELINE-3 INV-352-PIPELINE-4 INV-352-PIPELINE-5 INV-352-PIPELINE-6 INV-352-REQUEST-1 INV-352-REQUEST-2 INV-352-REQUEST-3 INV-352-REQUEST-4 INV-352-REQUEST-5 INV-352-REQUEST-6 INV-352-REQUEST-7 INV-352-SCROLLBAR-1 INV-352-VIRT-1 INV-352-VIRT-2 INV-352-VIRT-3 INV-352-VIRT-4 INV-CONTENT-HEIGHT-EXACT INV-E2 INV-EXTENT-1
- named forbidden behaviors (6): FORBID-SCROLL-1 FORBID-SCROLL-6 FORBID-SCROLL-LATE-RESOLVE FORBID-SCROLL-QUERY FORBID-SCROLL-REALIZATION FORBID-TIMING-HACKS
- unnamed binding-verb lines: none

### SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection

- path: `docs/specs/SPEC-HAL-353-Provider-Authoritative-ListView-Sorting-and-Order-Projection.md`
- title: SPEC-HAL-353: Provider-Authoritative ListView Sorting and Order Projection
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** ListView interaction / data-query authority / ordered row projection`
    - `**Scope:** ListView and every SPEC-HAL-188-backed tabular consumer that exposes column sorting`
    - `**Extends:** SPEC-HAL-164, SPEC-HAL-171, SPEC-HAL-179, SPEC-HAL-185, SPEC-HAL-187, SPEC-HAL-188`
    - `**Supersedes:** SPEC-HAL-179A §4.2 comparator-driven fulfillment, SPEC-HAL-261 §§2/4–6, and SPEC-HAL-261-A1 §§2–5 local sort/index-topology requirements for ListView and other SPEC-HAL-188-backed consumers; SPEC-HAL-185 single-key and sort-mode persistence clauses`
- named invariants (13): INV-353-AUTH-1 INV-353-AUTH-2 INV-353-AUTH-3 INV-353-CUSTOM-1 INV-353-CUSTOM-2 INV-353-MULTI-1 INV-353-MULTI-2 INV-353-REQUEST-1 INV-353-REQUEST-2 INV-353-REQUEST-3 INV-353-REQUEST-4 INV-353-SCALE-1 INV-353-SCALE-2
- named forbidden behaviors (7): FORBID-353-DUAL-AUTHORITY FORBID-353-FULL-MATERIALIZATION FORBID-353-INDEX-ORDER FORBID-353-LOCAL-ORDER FORBID-353-MANUAL-AS-SORT FORBID-353-OPTIMISTIC-TRUTH FORBID-353-PERSISTED-TRUTH
- unnamed binding-verb lines: none

### SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments

- path: `docs/specs/SPEC-HAL-354-Retained-Value-Updates-and-Scene-Fragments.md`
- title: SPEC-HAL-354: Retained Value Updates and Scene Fragments
- status (verbatim): `**Status:** Binding`
- header fields (verbatim):
    - `**Layer:** Core frame loop / WidgetTree invalidation / retained scene composition / renderer preparation`
    - `**Extends:** SPEC-HAL-015, SPEC-HAL-026, SPEC-HAL-035, SPEC-HAL-042, SPEC-HAL-083A`
    - `**Depends on:** SPEC-HAL-002, SPEC-HAL-024, SPEC-HAL-026, SPEC-HAL-083, SPEC-HAL-083A, SPEC-HAL-141, SPEC-HAL-146, SPEC-HAL-163`
- named invariants (18): INV-354-AUTH-1 INV-354-AUTH-2 INV-354-AUTH-3 INV-354-CADENCE-1 INV-354-CADENCE-2 INV-354-DIRTY-1 INV-354-DIRTY-2 INV-354-DIRTY-3 INV-354-DIRTY-4 INV-354-FRAGMENT-1 INV-354-FRAGMENT-2 INV-354-FRAGMENT-3 INV-354-FRAGMENT-4 INV-354-FRAGMENT-5 INV-354-FRAME-1 INV-354-FRAME-2 INV-354-FRAME-3 INV-354-FRAME-4
- named forbidden behaviors (7): FORBID-354-CROSS-PHASE-MUTATION FORBID-354-DATA-DRIVEN-FRAME FORBID-354-FRESH-WORLD FORBID-354-PAINT-AS-LAYOUT FORBID-354-REFERENCE-CACHE FORBID-354-STALE-FRAGMENT FORBID-354-UNBOUNDED-RETENTION
- unnamed binding-verb lines: none

### SPEC-MC-000-Mastery-and-Conditioning-Semantic-Authority-Training-Framework

- path: `docs/specs/SPEC-MC-000-Mastery-and-Conditioning-Semantic-Authority-Training-Framework.md`
- title: SPEC-MC-000: Mastery & Conditioning — Semantic Authority Training Framework
- status (verbatim): `**Status:** Draft (Binding upon adoption)`
- header fields (verbatim):
    - `**Layer:** Cognitive / Architectural Reasoning Discipline`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-PM-000-Pathology-and-Mistake-Prevention-Series

- path: `docs/specs/SPEC-PM-000-Pathology-and-Mistake-Prevention-Series.md`
- title: SPEC-PM-000: Pathology & Mistake Prevention (PM) Series — Purpose and Law
- status (verbatim): `**Status:** Active / Foundational`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Engineering Process`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-PM-001-Virtualization-Identity-and-Invisible-Selection-Failure

- path: `docs/specs/SPEC-PM-001-Virtualization-Identity-and-Invisible-Selection-Failure.md`
- title: SPEC-PM-001: Virtualization, Identity, and the “Invisible Selection” Failure
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 117,126,138,157,163

### SPEC-PM-002-Coordinate-Space-Confusion-in-Scroll-Containers

- path: `docs/specs/SPEC-PM-002-Coordinate-Space-Confusion-in-Scroll-Containers.md`
- title: SPEC-PM-002: Coordinate Space Confusion in Scroll Containers
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (3): INV-SCROLL-HIT-ONCE INV-SCROLL-MATCH INV-SCROLL-PAINT-ONCE
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 123,124,163,168

### SPEC-PM-003-Post-Reconciliation-Behavioral-Test-Debt

- path: `docs/specs/SPEC-PM-003-Post-Reconciliation-Behavioral-Test-Debt.md`
- title: SPEC-PM-003: Post-Reconciliation Behavioral Test Debt
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Test Integrity`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-PM-004-Geometry-Authoring-Space-Contract-Drift

- path: `docs/specs/SPEC-PM-004-Geometry-Authoring-Space-Contract-Drift.md`
- title: SPEC-PM-004: Geometry Authoring Space Contract Drift
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (3): INV-PM004-PIPELINE-PARITY INV-PM004-SINGLE-SCROLL INV-PM004-ZERO-SCROLL-MASK
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 119,125

### SPEC-PM-005-ScrollArea-Flex-Constraint-Feedback-Oscillation

- path: `docs/specs/SPEC-PM-005-ScrollArea-Flex-Constraint-Feedback-Oscillation.md`
- title: SPEC-PM-005: Layout Feedback Oscillation from Scrollbar Visibility Toggling
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (1): INV-LAYOUT-AUTHORITY-1
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 120,128,134

### SPEC-PM-006-Rendering-Pre-Flight-Checklist

- path: `docs/specs/SPEC-PM-006-Rendering-Pre-Flight-Checklist.md`
- title: SPEC-PM-006: Rendering Pre-Flight Checklist
- status (verbatim): `**Status:** Permanent Process Document (Binding)`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 55,108,198

### SPEC-PM-007-Clip-Hash-Ordering-Hazard

- path: `docs/specs/SPEC-PM-007-Clip-Hash-Ordering-Hazard.md`
- title: SPEC-PM-007: Clip-Hash Ordering Hazard — Z-Index Discipline
- status (verbatim): `**Status:** Post-Mortem + Permanent Rule`
- header fields (verbatim):
    - `**Amended:** 2026-07-05 — reconciled with the `90bf3812` ListView body ruling that normal column separators remain above row-state overlays.`
- named invariants (5): INV-PAINT-Z-ACROSS-CLIPS INV-PM-007-1 INV-PM-007-2 INV-PM-007-3 INV-PM-007-4
- named forbidden behaviors (4): FORBID-PM-007-1 FORBID-PM-007-2 FORBID-PM-007-3 FORBID-PM-007-4
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 71,72,79,93,100,108,113,116,126,131,133,142,147,157,160

### SPEC-PM-008-Projection-Truncation-Jitter

- path: `docs/specs/SPEC-PM-008-Projection-Truncation-Jitter.md`
- title: SPEC-PM-008: Projection Matrix Truncation Jitter at Fractional DPI
- status (verbatim): `**Status:** Post-Mortem + Permanent Rule`
- named invariants (3): INV-PM-008-1 INV-PM-008-2 INV-PM-008-3
- named forbidden behaviors (3): FORBID-PM-008-1 FORBID-PM-008-2 FORBID-PM-008-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 106

### SPEC-PM-009-Dual-Source-Geometry-Drift

- path: `docs/specs/SPEC-PM-009-Dual-Source-Geometry-Drift.md`
- title: SPEC-PM-009: Dual-Source Geometry Drift in Variable-Height Virtualization
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (3): INV-GEOM-DRIFT-ZERO INV-GEOM-PARITY INV-GEOM-SINGLE
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 123,125,131,133,134,135,141,143,151,159,166

### SPEC-PM-010-Incremental-Cache-Fragility

- path: `docs/specs/SPEC-PM-010-Incremental-Cache-Fragility.md`
- title: SPEC-PM-010: Incremental Cache Fragility in Ring-Buffered Virtualization
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (3): INV-CACHE-LONG-RUNNING INV-CACHE-MODE-SWITCH INV-CACHE-STEADY
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 128,149,157,165

### SPEC-PM-011-Overlay-Text-Rendering-Pipeline-Mismatch

- path: `docs/specs/SPEC-PM-011-Overlay-Text-Rendering-Pipeline-Mismatch.md`
- title: SPEC-PM-011: Overlay Text Rendering Pipeline Mismatch
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (0): none
- named forbidden behaviors (2): FORBID-PM-011-1 FORBID-PM-011-2
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 49,63,72

### SPEC-PM-012-Flex-Cross-Axis-Rect-Propagation-Failure

- path: `docs/specs/SPEC-PM-012-Flex-Cross-Axis-Rect-Propagation-Failure.md`
- title: SPEC-PM-012: Flex Cross-Axis Rect Propagation Failure
- status (verbatim): `**Status:** Active (root cause unresolved)`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (0): none
- named forbidden behaviors (1): FORBID-PM-012-1
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 56

### SPEC-PM-013-TextLayoutCache-Default-Font-Size-Mismatch

- path: `docs/specs/SPEC-PM-013-TextLayoutCache-Default-Font-Size-Mismatch.md`
- title: SPEC-PM-013: TextLayoutCache Default Font Size Mismatch
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (0): none
- named forbidden behaviors (2): FORBID-PM-013-1 FORBID-PM-013-2
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 53,60

### SPEC-PM-014-Composite-Widget-Embedded-Field-Management

- path: `docs/specs/SPEC-PM-014-Composite-Widget-Embedded-Field-Management.md`
- title: SPEC-PM-014: Composite Widget Embedded Field Management
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (0): none
- named forbidden behaviors (3): FORBID-PM-014-1 FORBID-PM-014-2 FORBID-PM-014-3
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 54,61,69,76

### SPEC-PM-015-Hit-Area-Inflation-in-Stretched-Containers

- path: `docs/specs/SPEC-PM-015-Hit-Area-Inflation-in-Stretched-Containers.md`
- title: SPEC-PM-015: Hit Area Inflation in Stretched Containers
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (0): none
- named forbidden behaviors (1): FORBID-PM-015-1
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 50,59

### SPEC-PM-016-Paint-Phase-Cell-Content-Resolution

- path: `docs/specs/SPEC-PM-016-Paint-Phase-Cell-Content-Resolution.md`
- title: SPEC-PM-016: Paint-Phase Cell Content Resolution in Virtualized Widgets
- status (verbatim): `**Status:** Active`
- header fields (verbatim):
    - `**Layer:** Meta-Architecture / Failure Law`
- named invariants (4): INV-PM-016-CACHE-EPOCH INV-PM-016-CONTENT-AT-LAYOUT INV-PM-016-COUNT-INDEPENDENCE INV-PM-016-FETCH-COUNT
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 89,91,97,99,105,111,119,129

### SPEC-PM-017-Content-Space-F32-Mantissa-Exhaustion

- path: `docs/specs/SPEC-PM-017-Content-Space-F32-Mantissa-Exhaustion.md`
- title: SPEC-PM-017: Content-Space f32 Mantissa Exhaustion
- status (verbatim): `**Status:** Post-Mortem + Permanent Rule`
- named invariants (5): INV-PM-017-1 INV-PM-017-2 INV-PM-017-3 INV-PM-017-4 INV-TV-PAINT-CONTENT-COORDS
- named forbidden behaviors (5): FORBID-337-2 FORBID-PM-017-1 FORBID-PM-017-2 FORBID-PM-017-3 FORBID-PM-017-4
- unnamed binding-verb lines: none

### SPEC-R-001-Clip-Stack-Rework

- path: `docs/specs/SPEC-R-001-Clip-Stack-Rework.md`
- title: SPEC-R-001: Clip Stack Rework
- status (verbatim): `**Status:** Implemented (Stages 1-4 Complete)`
- header fields (verbatim):
    - `**Scope:** Overhaul the clip stack in the renderer`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-002-GPU-Clip-Shaders-and-Rounded-Masks

- path: `docs/specs/SPEC-R-002-GPU-Clip-Shaders-and-Rounded-Masks.md`
- title: SPEC-R-002: GPU Clip Shader Implementation & Rounded Rect Masking
- status (verbatim): `**Status:** Retired — Superseded by SPEC-R-020 (GPU Scissoring & Stencilless Clip Regions)`
- header fields (verbatim):
    - `**Scope:** GPU-level implementation of clip masks`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-003-GPU-Path-Rendering-Primer

- path: `docs/specs/SPEC-R-003-GPU-Path-Rendering-Primer.md`
- title: SPEC-R-003: GPU Path Rendering Primer
- status (verbatim): `**Status:** Stage 2A Implemented`
- header fields (verbatim):
    - `**Scope:** Conceptual boundaries for future vector primitives`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-004-GPU-Path-Renderer

- path: `docs/specs/SPEC-R-004-GPU-Path-Renderer.md`
- title: SPEC-R-004 — GPU Path Renderer (MSAA Vector Pipeline v1)
- status (verbatim): `**Status:** Implemented (Stage 20 Complete)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-005-GPU-Distance-Field-Renderer

- path: `docs/specs/SPEC-R-005-GPU-Distance-Field-Renderer.md`
- title: SPEC-R-005 — GPU Distance Field Renderer (Vector SDF Pipeline v2)
- status (verbatim): `**Status:** Retired — SDF functions inlined in shadow/gradient shaders per SPEC-R-013-v2. Full SDF pipeline deferred indefinitely.`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-006-GPU-Vector-Stroke-Engine

- path: `docs/specs/SPEC-R-006-GPU-Vector-Stroke-Engine.md`
- title: SPEC-R-006 — GPU Vector Stroke Engine (Analytic Thick Strokes v1)
- status (verbatim): `**Status:** Retired — Stroke rendering handled by SPEC-R-004 path pipeline tessellation. Dedicated stroke engine deferred indefinitely.`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-007-GPU-Blend-Engine-v1

- path: `docs/specs/SPEC-R-007-GPU-Blend-Engine-v1.md`
- title: SPEC-R-007 — GPU Blend Engine v1 (Linear-Light, Premultiplied, Correct Compositing)
- status (verbatim): `**Status:** Retired — Premultiplied alpha blending sufficient for current needs. Advanced blend modes deferred indefinitely.`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-008-GPU-Composition-Graph-v1

- path: `docs/specs/SPEC-R-008-GPU-Composition-Graph-v1.md`
- title: SPEC-R-008 — GPU Composition Graph v1 (Multi-Pass, Ordering, Subpass Fusion)
- status (verbatim): `**Status:** Retired — No current consumer. Composition handled by existing scene graph and batcher.`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-010-GPU-Procedural-Pattern-Fills-v1

- path: `docs/specs/SPEC-R-010-GPU-Procedural-Pattern-Fills-v1.md`
- title: SPEC-R-010 — GPU Procedural Pattern Fills v1 (Checker, Stripe, Image-Tiled, Noise)
- status (verbatim): `**Status:** Retired — No current consumer. Deferred indefinitely.`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-011-GPU-Blend-Modes-v2

- path: `docs/specs/SPEC-R-011-GPU-Blend-Modes-v2.md`
- title: SPEC-R-011 — GPU Blend Modes & Composite Operators (Compositor v1)
- status (verbatim): `**Status:** Retired — Depends on R-007 which is retired. Advanced blend modes deferred indefinitely.`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-012-GPU-Gradients-v2

- path: `docs/specs/SPEC-R-012-GPU-Gradients-v2.md`
- title: SPEC-R-012-v2: Gradient Pipeline (Linear & Radial, Multi-Stop)
- status (verbatim): `**Status:** Design`
- header fields (verbatim):
    - `**Supersedes:** SPEC-R-009 (GPU Gradient Pipeline v1), SPEC-R-012 (GPU Gradients v2)`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-013-GPU-Shadows-and-Soft-Masking-Pipeline

- path: `docs/specs/SPEC-R-013-GPU-Shadows-and-Soft-Masking-Pipeline.md`
- title: SPEC-R-013-v2: Shadow Pipeline (Analytical Single-Pass)
- status (verbatim): `**Status:** Design`
- header fields (verbatim):
    - `**Supersedes:** SPEC-R-013 (GPU Shadows & Soft Masking Pipeline), SPEC-R-014 (GPU Drop Shadows & Ambient Soft Shadows)`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-015-GPU-Border-Effects-v2

- path: `docs/specs/SPEC-R-015-GPU-Border-Effects-v2.md`
- title: SPEC-R-015-v2: Border Effects & Visual Affordances
- status (verbatim): `**Status:** Design`
- header fields (verbatim):
    - `**Supersedes:** SPEC-R-015 (GPU Border Effects v2)`
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-016-Stroke-Tessellation-v2

- path: `docs/specs/SPEC-R-016-Stroke-Tessellation-v2.md`
- title: SPEC-R-016 — Stroke Tessellation v2 (Hybrid GPU Tessellation + Analytic SDF Fallback)
- status (verbatim): `**Status:** Deferred — After core visual polish (R-013-v2, R-012-v2, R-015-v2)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-017-Advanced-Fill-Tessellation-v2

- path: `docs/specs/SPEC-R-017-Advanced-Fill-Tessellation-v2.md`
- title: SPEC-R-017 — Advanced Fill Tessellation v2 (Curves, Self-Intersections, GPU Earcut/Monotone Hybrid)
- status (verbatim): `**Status:** Deferred — After gradient pipeline (R-012-v2)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-018-Pattern-and-Gradient-Fill-Engine-v1

- path: `docs/specs/SPEC-R-018-Pattern-and-Gradient-Fill-Engine-v1.md`
- title: SPEC-R-018 — Pattern & Gradient Fill Engine v1 (Linear, Radial, Angular, Image Patterns)
- status (verbatim): `**Status:** Deferred — After gradient pipeline (R-012-v2)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-019-Nine-Patch-and-Border-Image-Rendering

- path: `docs/specs/SPEC-R-019-Nine-Patch-and-Border-Image-Rendering.md`
- title: SPEC-R-019 — Nine-Patch & Border-Image Rendering (UI Skinning v1)
- status (verbatim): `**Status:** Deferred — After theming system`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines: none

### SPEC-R-020-GPU-Scissoring-Layered-Rect-Clips-and-Stencilless-Clip-Regions

- path: `docs/specs/SPEC-R-020-GPU-Scissoring-Layered-Rect-Clips-and-Stencilless-Clip-Regions.md`
- title: SPEC-R-020 — GPU Scissoring, Layered Rect Clips & Stencilless Clip Regions
- status (verbatim): `**Status:** Complete`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (4): INV-01 INV-RENDER-SCISSOR-OWNERSHIP INV-RENDER-SHARED-ATTACHMENT INV-SCISSOR-001
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 109,120,140

### SPEC-R-021-RoundedRect-Pipeline-Contract

- path: `docs/specs/SPEC-R-021-RoundedRect-Pipeline-Contract.md`
- title: SPEC-R-021 — RoundedRect Pipeline Contract
- status (verbatim): `**Status:** Active (Binding)`
- header fields (verbatim):
    - `**Depends On:**`
- named invariants (0): none
- named forbidden behaviors (0): none
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 66

### SPEC-R-022-SDF-RoundedRect-Pipeline

- path: `docs/specs/SPEC-R-022-SDF-RoundedRect-Pipeline.md`
- title: SPEC-R-022: SDF RoundedRect Pipeline
- status (verbatim): `**Status:** Draft`
- header fields (verbatim):
    - `**Depends on:** SPEC-R-021 (RoundedRect Pipeline Contract),`
- named invariants (5): INV-SDF-001 INV-SDF-002 INV-SDF-003 INV-SDF-004 INV-SDF-005
- named forbidden behaviors (2): FORBID-SDF-001 FORBID-SDF-002
- unnamed binding-verb lines (MUST/SHALL/REQUIRED, uppercase) at lines: 269,273

