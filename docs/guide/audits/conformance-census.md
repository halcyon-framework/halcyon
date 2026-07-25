---
doc-id: halcyon-audit-conformance-census
class: audit
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-25
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-309
---

# Conformance Census — Methodology, Coverage, Unknowns, Dispositions

Audit companion to `generated/authority-conformance-ledger.md`
(the mechanical layer). Generated content lives there; judgment,
methodology, contradictions, and owner dispositions live here.
Executed at working-tree HEAD `fa9fd4511b687a86e1738b95261a9f3955404135`
whose `src/` and `docs/specs/` are byte-identical to the pin
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` (docs-only commits between;
range-diff proof in `implementation-status.md` §2). The four dirty
market-detail files were never read as authority, cited, or staged.

## 1. Method

- **Phase 1 (authority inventory)** is fully mechanical: ledger §§1-3
  and §6 (452 files, verbatim statuses, 3272 INV + 362 FORBID
  identifiers, binding-verb line anchors, malformed/missing findings).
  Union proofs are embedded in ledger §1 and reproduce with the exact
  commands printed there.
- **Phase 2 (binding set + classification)**: the binding set is a
  mechanical status-string rule (ledger §4) that never upgrades Draft
  authority. Implementation classification (ledger §5a, 196 rows) uses
  a fixed evidence map (§2 below): `implemented`/`partial`/`absent`/
  `contradictory` appear only where the corpus already carries
  SPEC-HAL-309 §7-verified citations at this pin or tests executed at
  this pin; identifier anchors in `src/` (ledger §5) locate enforcement
  sites but NEVER imply implementation; everything else remains
  `unknown` with its anchor profile. Nothing was inferred from text
  search, filenames, comments, examples, or SPEC prose.
- Granularity: classification rows are per binding SPEC; named
  identifiers are accounted per identifier in ledger §5/§6; unnamed
  binding verbs are accounted by exact line anchors in each §6 block.

## 2. Evidence Map (reproduction)

The ledger's `ev()` map, verbatim by SPEC token — every pointer is a
corpus citation verified at the pin or an executed-test record in
`implementation-status.md` §3:

002 runtime guide §1-§8 + C3 · 002A process/N-A · 024 layout §1 +
SPEC self-declaration `:3-4` · 026 layout/runtime §5 · 027 rendering
§4 (partial per own status) · 029 text guide · 030 C4
(narrowed-binding + absent, own §10) · 065 text §1 (rustybuzz, C8) ·
081A rendering §6 + `contract.rs:142-147`/`:211-219` · 081B runtime
step 18 (`:11366`/`:11373`) · 083 step 18 (`:11200-11238`) · 084 step
18 (INV-RG-013 `:11380`) · 086 `scroll_container.rs:28-120` · 088
contradictory (4 clip tests FAIL at pin, `app.rs:3160`) · 146 guard
implemented and firing (`rect_authority.rs:703`; two tests fail
against it) · 161 C3 stage trace · 164 tabular §3 (151 members) · 167
cell cache (`core.rs:201`, `:961-996`) · 168 column-geometry
INVARIANT-1..7 · 176 input guide · 177 tabular §6 · 178 tabular §4 ·
189 tabular §6 · 192 closed-composite via 347 · 248 C3 stage · 255-257
engines (`engines/mod.rs:1-17`) · 263 image pipeline (`:11334-11337`)
· 268 `scroll_container.rs:78` · 295 texture drain (`:11334-11337`) ·
309 the corpus itself · 310 CellPainter · 312 EventLog provider
(`data_source.rs:43-244`) · 317 agent guide (`agent_server.rs:41-73`,
events `:29-90`) · 319 C3 stage + composition examples build · 321
`agent.rs:83-89` · 337 tabular §5 · 347 tabular §4 + PASS at pin
(`listview_dynamic_invalidation.rs:809`) · 354 runtime/data guides +
8/8 PASS at pin.

Map entries whose SPEC is outside the binding set are inert (the rule
decides membership, not the map).

## 3. Classification Coverage (from ledger §5a)

| Bucket | Count |
|---|---|
| binding-set SPECs | 196 |
| implemented (corpus/test evidence) | 27 |
| partial (own status; verified scope) | 1 (SPEC-HAL-027) |
| narrowed-binding + absent (own §10; C4) | 1 (SPEC-HAL-030) |
| contradictory evidence (tests fail at pin) | 1 (SPEC-HAL-088) |
| unknown — production-anchored identifiers, unverified | 69 |
| unknown — no src identifier anchor | 97 |

Identifier-level totals (ledger §5): 2698 identifier instances across
binding SPECs — 780 production-anchored, 10 test-only, 1908
unanchored. The 166 `unknown` SPEC rows and 1908 unanchored
identifiers are the census's honest frontier: no clean conclusions
were manufactured for them.

## 4. Boundary-Case Status Dispositions (owner attention)

Mechanical rule assignments that deserve owner review — all verbatim
strings, none reinterpreted:

- `**Status:** Post-Mortem + Permanent Rule` (3 files, e.g.
  SPEC-PM-017) — excluded from the binding set by the rule (no
  include-token), yet "Permanent Rule" reads as binding intent.
  Owner disposition needed: add an include-token or restate status.
- `**Status:** Active (root cause unresolved)` — excluded via
  `unresolved`; deliberate, but the SPEC self-describes as Active.
- `**Status:** Compositor-Complete (upstream routing pending)` —
  included via `Complete`; the pending clause stays visible verbatim.
- `**Status:** Satisfied by Enforcement` — included via `Satisfied`.
- `Status: Historical. Superseded by SPEC-HAL-085A. Not binding.` —
  excluded (three exclusion tokens); self-consistent.
- 8 SPECs with **no status line at all** (ledger §3b) — mechanically
  outside the binding set; owner disposition: add status headers
  (SPEC-HAL-025, 083A, 085-Audit, 087, 193, 194, 326, 327).
- 7 malformed identifiers (ledger §3a): `INV-RT-00x` placeholder and
  six lowercase-suffix shapes (`INV-K1a`…`INV-H3a`) — identifier-
  grammar cleanup is a SPEC edit, outside this census's writes.

## 5. Constitutional Consistency (Phase 3)

Pending: two independent read-only auditors are sweeping the binding
set halves against SPEC-HAL-002/002A; their both-sides findings land
here and, where they are true authority/implementation
contradictions, as new numbered entries in `contradictions.md`.

## 6. Executable Evidence Map (Phase 4)

Executed evidence at the pin (clean scratch-worktree runs recorded in
`implementation-status.md` §3; not re-run here — re-running equivalent
green checks is banned) plus this census's own Grip run. Every
executed claim carries its exact command, result, and revision.

| Requirement family | Symbol(s) | Tests | Command | Result @ revision |
|---|---|---|---|---|
| SPEC-HAL-354 retained pipeline (§8.1-8.12) | invalidation split, retained fragments, cadence (`src/core/app.rs`, widget tree) | 8 named `retained_value_updates` tests (`:140-431`) | `cargo test -p halcyon --lib retained_value_updates` (clean worktree) | 8 passed / 0 failed @ `b3be05fc` |
| SPEC-HAL-347 §8.9 / 354 §8.13 selection repaint | `dispatch_intents_and_focus` → `ListViewDispatchCallbacks.presentation_changed` (`core.rs:1002-1051`) | `retained_listview_pointer_and_keyboard_selection_repaint_body_without_layout` (`:809`) | `cargo test -p halcyon --lib listview_dynamic_invalidation` (clean worktree) | PASS; file family 9 passed / 2 pre-existing failures @ `b3be05fc` |
| SPEC-HAL-088 clip nodes | widget-tree clip machinery | 4 × `test_SPEC088_clip_node_*` | `cargo test -p halcyon --lib test_SPEC088` (clean worktree) | 4 FAIL deterministic @ `b3be05fc` (C15) |
| SPEC-HAL-146 paint-phase guard | `AllowPaintMutationGuard` (`src/core/rect_authority.rs:703`) | firing evidenced by the two listview failures above | same family run | guard fires @ `b3be05fc`; no dedicated guard-test enumeration — that mapping is `unknown` |
| Whole lib census | crate | 1817 lib tests | `cargo test -p halcyon --lib -- --test-threads=1` (clean worktree) | 1808 passed / 9 failed (named) @ `b3be05fc`; `renderer_staging` failure is suite-order-dependent (passes focused 2/2) |
| market-detail family | plot/market_detail seam | 30 tests | `cargo test -p halcyon --lib tests::market_detail` (clean worktree) | 28 passed / 2 failed @ `b3be05fc` (area of the uncommitted owner unit) |
| Examples build | all example targets | n/a | `cargo build --examples --keep-going` (clean worktree) | 99/101 @ `b3be05fc` (`navigation_host` E0382, `shape_primitives` E0004) |
| Crate documentation build | rustdoc over the exported API | n/a | `verify package halcyon doc timeout 900` (Grip, live tree: pin + the four dirty files — mixed-state caveat) | first run hit the runner's 300 s cargo cap while documenting dependencies (recorded verbatim); immediate rerun with cached dependency docs: **exit 0 in 18.11 s** — `halcyon (lib doc) generated 23 warnings`, zero errors |

Missing/insufficient proof (explicit): the 166 `unknown` binding
SPECs have no requirement-mapped executed evidence beyond the blanket
lib census; identifier-level test mapping exists only for the 10
test-anchored identifiers (ledger §5). No production code was fixed
or touched during this census.

## 6a. Rustdoc Census (Phase 5)

Mechanical layer: `generated/rustdoc-inventory.md` — 330 exported
module files (pub-mod chain from `lib.rs`), 6187 exported items, 4054
with a rustdoc line, 2133 missing (every one listed there); module
`//!` docs present in 84 of 330 files. Restricted-visibility items are
excluded; container members are cross-verified in
`generated/api-quick-reference.md`.

Quality axes (independent 40-item sample, ten families, doc read
against implementation): **29 complete-and-source-faithful ·
9 present-but-incomplete · 2 misleading-or-stale ·
0 broken-link-risk.** The two stale docs, both sides read:

- `src/core/widget_tree.rs:1410` `mark_subtree_dirty` — doc says
  "(downward only)" but the body's first call is
  `mark_layout_dirty(node_id)`, which propagates dirty upward through
  ancestors. Doc contradicts code.
- `src/core/scroll_container.rs:221` `update_visual` — doc says "call
  this each frame (typically in paint)" but the body asserts
  Update-phase mutation authority (SPEC-HAL-146); calling in paint
  panics in debug. Doc predates the phase-guard.

Representative incompleteness (full list in the sample record):
`WidgetTree::add_child` omits sibling-append ordering;
`Theme::set_density` also rebuilds spacing/list_geom;
`WgpuRenderer::gpu_resources` returns a placeholder scale_factor 1.0;
`AppConfig::with_tower` and `start_agent_server_with_profile` have
undocumented debug panics; `visible_rows_for_viewport` can be
transiently empty under windowed async order.

Broken-link-risk census (from the executed doc build — complete list,
8 `rustdoc::broken_intra_doc_links` + 15 `rustdoc::invalid_html_tags`
= 23):

- Unresolved intra-doc links: `src/agent/orchestrator/id.rs:12` (×2,
  `[Task:8]`/`[Instruction:8]` bit-layout brackets),
  `src/core/editing.rs:1262`,
  `src/engines/temporal/time_geometry.rs:169` (×2, `tiers[0]`/`[1]`),
  `src/widgets/list_view/list_view.rs:529`/`:530` (`children[0]`/`[1]`),
  `src/engines/hierarchical/mod.rs:829` (`sorted_indices[index]`).
- Invalid HTML tags (unescaped generics in docs):
  `src/platform/backend_text_engine.rs:1`, `src/plot/mod.rs:483`,
  `src/renderer/vertex.rs:192,193,206,207,208`,
  `src/runtime/binding_registry.rs:206`,
  `src/widgets/radio_group_widget.rs:152`,
  `src/widgets/scroll_area.rs:296`,
  `src/widgets/tabular_view/intent_policy.rs:232`,
  `src/widgets/tabular_view/row.rs:160`,
  `src/widgets/tabular_view/sort.rs:174`,
  `src/widgets/tabular_view/mod.rs:451`,
  `src/engines/hierarchical/mod.rs:822`.

All are warning-class (docs still generate); fixes are Rust edits —
owner-bound, outside this census's writes. The same run reproduced the
52 known lib dead-code warnings verbatim.

Classification policy applied corpus-wide: sampled items carry their
judged class above; every other documented item is **unverified**;
every undocumented item is **missing** (inventory §3). No Rustdoc was
edited during this census.

## 7. Unknowns Register

- 166 binding SPECs classified `unknown` (69 anchored / 97
  unanchored) — no semantic verification exists for them in the
  corpus at this pin; they are candidates for future targeted
  verification units, not silent claims.
- 1908 binding-spec identifiers without src anchors; 10 test-only.
- Anything inside the four dirty working-tree files.

## 8. Owner Dispositions Summary

1. Status-line hygiene: 8 missing status headers; boundary strings in
   §4 above.
2. Identifier-grammar hygiene: 7 malformed identifiers (ledger §3a).
3. SPEC-HAL-088: four failing clip tests at the pin (census truth;
   production-code work, outside documentation writes).
4. SPEC-HAL-146 paint-phase guard: two listview tests fail against
   the live guard (recorded in `implementation-status.md` §3).
