# Halcyon Framework Rot Audit — Plan

Author: Daedalus · Date: 2026-05-23 · Status: Draft for JC approval before execution in a separate chat

## 0. Purpose

Systematic, evidence-based audit of all framework code I authored tasks for. Identify every architectural violation currently in `src/...` and self-authored `docs/specs/...`, classify it, produce a remediation task list. Output is per-family written reports citing exact code locations and exact spec invariants — defensible, not opinion-based.

## 1. Scope (families)

| # | Family | Surface | Evidence |
|----|--------|---------|----------|
| F1 | PropertyEditor v2 implementation | `src/widgets/property_editor_v2/*`, `src/engines/cell_source.rs` | ~25 commits, `property_editor_v2:` series |
| F2 | SPEC-HAL-260 / 260A authorship | `docs/specs/SPEC-HAL-260*.md` | 9e795335, ec4bc898, 687daee9, 119f53dd |
| F3 | SPEC-HAL-331 authorship | `docs/specs/SPEC-HAL-331-*.md` | e8f76455, 006630d0 |
| F4 | EventLog bug-fix series | `src/widgets/event_log*.rs` | per session transcript |
| F5 | SPEC-HAL-315 Text Selection Phases 1+2 | `src/core/text_selection.rs`, `src/core/mod.rs` | uncommitted at last checkpoint |
| F6 | TagInput rename + SPEC-HAL-276 | `src/widgets/tag_input.rs`, `docs/specs/SPEC-HAL-276-*.md` | March 2026 rename |
| F7 | text_field capture-leave | `src/widgets/text_field.rs`, `src/widgets/keybind_editor.rs` | 30af7e28, 67abe86c, 076c48f9, a2e33ae7 |
| F8 | cell_source RowArchetype | `src/engines/cell_source.rs` | 0af8f461 |
| F9 | theme additions | `src/core/theme.rs` | 0d23966b |
| F10 | SplitPane drag-during-drag bug | `src/widgets/split_pane.rs` + core invalidation propagation | runtime symptom; needs git-blame |
| F11 | TreeView disclosure-click invalidation | `src/widgets/tree_view/*` + core invalidation | runtime symptom; same root-cause hypothesis as F10 |

F10/F11 are bug-investigation families; if git-blame shows the relevant code untouched by Daedalus tasks, they're framework-baseline bugs (still need fix tasks, but not "Daedalus rot").

**Out of scope:** pre-existing framework code untouched by my tasks; performance audit; test-coverage audit; the remediation itself.

## 2. Foundational specs

- **Tier 1 — every audit reads in full:** SPEC-HAL-001, 002, 008, 010, 026, 073, 141, 154, 158, 158A, 158B.
- **Tier 2 — read per applicability:** SPEC-HAL-086, 087, 088, 094, 131, 148, 149, 156, 190, 328.
- **Tier 3 — read when widget is in family:** SPEC-HAL-118 / 179 / 188 (List/DataSource); 262 (TreeView); 267 (SplitPane); 260 / 260A (PE); 276 (TagInput); 315 (Text Selection); 331 (Cell Interaction); 312 / 312A (EventLog); 101 / 052 / 054 (TextField).

## 3. Per-family procedure

For each family produce one report at `docs/audits/AUDIT-F{N}-{family}.md` with this structure:

- **Surface** — files touched; commit hashes with subjects; task artifacts referenced or "not archived"
- **Specs cross-referenced** — Tier 1 (all), Tier 2 (applicable), Tier 3 (applicable)
- **Per-commit findings** — for each commit: hash, files, governing SPECs, verdict (COMPLIANT / VIOLATION / INDETERMINATE), and if VIOLATION cite (a) invariant ID, (b) exact code location, (c) explanation
- **Cumulative findings** — violations table (Inv-ID, count, severity Critical/Major/Minor); architectural patterns observed; cross-family interactions
- **Proposed fix tasks** — one per violation, severity-ordered, with scope and verification
- **Verdict** — CLEAN / CONTAINED VIOLATIONS (N tasks) / STRUCTURAL ROT (requires rework)

**Methodology per commit:** read full diff (`grip:git_show {hash}`) → identify governing SPECs → read SPEC §1–§3 fully then §4+ as relevant → read resulting file at HEAD → check each spec invariant against code → classify.

**Budget per family:** 1–4 hours. Tools: grip (read, symbols, explore_symbol, git_show, git_log, git_blame). No code edited during audit phase. Findings only.

## 4. Family-specific audit questions

### F1 PropertyEditor v2

- Does `PropertyEditor::layout` (`property_editor.rs:531`) respect INV-TREE-1 (persistent node exclusivity), INV-TREE-3 (take/restore symmetry), INV-TREE-4 (single layout authority)?
- Does `PropertyEditorBody` reconcile its three child pools (disclosure, always-mounted Bool, edit-session) per INV-CHILD-BOUNDED and SPEC-HAL-189?
- Does `Rc<RefCell<PropertyEditorCore>>` have aliasing footguns under reentrancy (paint during event handler)?
- Does INV-PE-TREE-DEFERRED hold under all paint/event paths?
- Does `ResizeState` satisfy SPEC-HAL-155 and SPEC-HAL-156?
- Does cell hit-test fork (f6474acc, f1a6bcf4) distinguish section vs data rows per 260A §10.2 / §14.3?
- Does `apply_column_width` route through `commit_user_resize` per SPEC-HAL-165/169 INV-RESIZE-5?

### F2 SPEC-HAL-260/260A

- Does the three-archetype row model (Data/Section/SubSection) conflict with SPEC-HAL-179 or SPEC-HAL-167?
- Does INV-CELL-PAINT-UNIFORM interact correctly with SPEC-HAL-173?
- Does FORBID-PE-COLUMN-ID-CARVE-OUT collide with any other widget's column model assumptions?
- Are 260A's invariants strictly additive to foundational invariants, or do any contradict 158?

### F3 SPEC-HAL-331

- Does INV-331-7 (universal click-routing precedence under capture) violate SPEC-HAL-157 (PointerDown Capture-First Routing)?
- Does per-cell mount-strategy axis introduce new authority bleed?
- Does INV-PE-SINGLE-EDIT hold across all entry paths?
- Does 331 weaken SPEC-HAL-128?

### F4 EventLog

Zero-width guard — invariant-preserving or masking SPEC-HAL-158 INV-ZERO? DoubleClick coordinate-space fix satisfies SPEC-PM-002? Natural-expansion path complies with SPEC-HAL-134? HardBreak fix in engine or widget — engine contract intact?

### F5 Text Selection

`TextSelectionPolicy` aligns with SPEC-HAL-315 §3? Hit-test as free functions on `&GlyphRun` (not trait methods)? `ReadOnlyTextSelection` and `SelectionDrag` satisfy INV-PHASE-2 and INV-PHASE-4? 14 unit tests cover violation cases?

### F6 TagInput

The typing-doesn't-work bug — SPEC-HAL-328 violation, SPEC-HAL-140 violation, or SPEC-HAL-276 defect? Rename preserved all 276 invariants? Dangling references to old type names? `TagCreationMode` correctly gates inline-input capture?

### F7 text_field

invalidate-on-capture-leave violates or correctly implements INV-DIRTY-1? `on_capture_leave` → `on_cancel` chain handles SPEC-HAL-328 §3.2 semantics? `keybind_editor` follows same pattern?

### F8/F9 cell_source + theme

`RowArchetype` belongs at engines layer or leaks widget concerns into engine (cross-check SPEC-HAL-261)? `ListColors::subheader_background` follows SPEC-HAL-096 / SPEC-HAL-012 conventions?

### F10 SplitPane drag-during-drag

- git_blame `src/widgets/split_pane.rs` — relevant lines modified by my tasks?
- Why doesn't `cx.invalidate_layout()` propagate when SplitPane is nested in Flex::column → SplitPane → Flex::column?
- Does `cx.invalidate_layout()` mark only the calling widget dirty, or propagate upward per INV-DIRTY-5?
- Does propagation stop at parents not themselves dirty?
- Cross-check SPEC-HAL-158B and SPEC-HAL-267 INV-SPLIT-TX-2.

### F11 TreeView disclosure-click

Same shape as F10 — git_blame `tree_view/body.rs` DoubleClick handler and `disclosure_toggle.rs` PointerUp; does `core.hts.toggle_by_id(node_id)` bump HTS revision; does next layout pass read new revision; root cause in `HierarchicalTabularSubstrate` invalidation?

## 5. Sequencing

1. **F10 + F11 combined** — most user-visible, likely shared root cause, fix unblocks a class of bugs. First.
2. **F3 (SPEC-HAL-331)** — recent, contained, my own spec. Quick read against foundational. Establishes recent spec-authoring soundness.
3. **F2 (260A amendments)** — same as F3 for PE spec family.
4. **F1 (PE v2 implementation)** — largest surface; depends on F2/F3 spec contracts being clear.
5. **F5 (Text Selection)** — well-bounded.
6. **F6 (TagInput)** — small surface; typing bug is high JC-visibility.
7. **F7 (text_field)** — small commits, foundational widget.
8. **F4 (EventLog)** — multiple fixes, larger surface; lower priority because battle-tested.
9. **F8 / F9** — small; fold into F1's audit.

One report at a time, presented to JC, next family begins only after previous is accepted. Prevents pipelined garbage if early methodology has defects.

## 6. Acceptance criteria

- Every commit in §1 has a verdict in its family report.
- Every VIOLATION has a proposed fix task (scope, expected edits, verification).
- Every INDETERMINATE has a named follow-up action.
- Meta-report `AUDIT-SUMMARY.md` signed off by JC.
- Audit is NOT a fix campaign — fixes follow as discrete tasks afterward.

## 7. Anti-patterns the audit specifically looks for

- **Panel-wrap of composite widgets** — wrapping a `children: &[NodeId]`-routing widget inside a single-`self.child` container (Panel). Triggers SPEC-HAL-154 panic. Confirmed in showcase B1D.
- **Placeholder NodeId without seal completion** — `NodeId(0)` left unset before first layout. INV-SEAL-3.
- **Basis-only FlexParams** — `FlexParams::new(0.0, 0.0, basis)` as sizing hack. SPEC-HAL-156 violation. Confirmed in B1B (removed).
- **State mutation without invalidation** — mutating layout-affecting state without `cx.invalidate_layout()`. SPEC-HAL-158 INV-DIRTY-1.
- **Rect mutation outside layout phase** — `cx.set_child_rect` from paint or event. SPEC-HAL-141 / SPEC-HAL-158 INV-PHASE-4.
- **Take-restore asymmetry** — `take_widget` without matching `restore_widget` same pass. INV-TREE-3.
- **Multi-source-of-truth state** — same conceptual state in widget local + tree state + engine state. SPEC-HAL-007 / INV-SINGLE-SOURCE.
- **Fake widget reimplementation** — building "list" from Flex::column of Labels when List exists. Memory edit 22 (Architectural Alarm Duty) / SPEC-HAL-010 §6.
- **Spec contradictions across self-authored SPECs** — invariants that contradict foundational or each other.
- **Authority bleed in event handlers** — mutating state owned by another authority (e.g., layout-owned rects from event phase).

## 8. Authorization & delivery

Reports land in `docs/audits/`. On JC authorization: audit executes in a fresh chat; Tier 1 + Tier 2 specs uploaded to project knowledge before that chat begins; additional Tier 3 specs pulled in as families demand. If JC modifies family list, sequencing, or template before authorization, plan is revised first.
