---
doc-id: halcyon-audit-implementation-status
class: audit
authority: explanatory-non-binding
halcyon-revision: 68216f25e43b532dbbd3cddec48c229cca913016
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-309
---

# Implementation Status and Coverage Audit

State of the documentation programme at revision
`68216f25e43b532dbbd3cddec48c229cca913016` (halcyon `0.189.2-beta`),
2026-07-24. Working-tree caveat active throughout: four dirty market-detail
files (`examples/showcase/tab_plot.rs`, `src/tests/market_detail.rs`,
`src/widgets/aligned_order_book.rs`, `src/widgets/mod.rs`) — never cited,
never staged.

## 1. Corpus State

| Document | State | Notes |
|---|---|---|
| `index.md` | current | sole registry; 19 rows |
| `overview.md` | current | module map from live `src/lib.rs` |
| `getting-started.md` | current | pattern from `examples/checkbox.rs`, source-cited, not executed |
| `runtime-and-frame-lifecycle.md` | current | production frame sequence line-cited |
| `rendering-and-compositor.md` | current | |
| `text-and-typography.md` | current | rustybuzz correction vs legacy |
| `theming-and-density.md` | current | light default verified twice |
| `layout-scrolling-and-geometry.md` | current | |
| `input-events-focus-and-actions.md` | current | |
| `data-and-update-patterns.md` | current | |
| `tabular-and-hierarchical-views.md` | current | no legacy-catalog reuse |
| `agent-and-remote-control.md` | current | |
| `examples-index.md` | current | 99+2 inventory; purposes mostly `unknown` by design |
| `generated/api-quick-reference.md` | current (generated) | method + omission table recorded |
| `audits/contradictions.md` | current | C1-C14 |
| `audits/implementation-status.md` | current | this file |
| `drafts/readme.md` | current | rules only |
| `widget-catalog.md` | current | written 2026-07-24 against `ad632311` + the four still-uncommitted market-detail files, on owner order; provenance in doc header; re-pin at unit commit |
| `plot-and-market-detail.md` | current | same provenance; cites `MarketDetailLink`/`AlignedOrderBook`/showcase tab + 12-test proof set |

## 2. Verification Method and Its Limits

- Every material claim in the corpus carries a citation produced from a
  same-session read of the cited lines via Grip semantic
  inspection/reads at the pinned revision; SPEC statuses are quoted as
  declared (SPEC-HAL-309 §7).
- Audit-time adversarial spot-check: five highest-risk claims re-read
  fresh from disk and CONFIRMED (list in `contradictions.md`
  §Audit-time re-verification).
- Single-writer self-audit: writer and auditor are the same session.
  Independent read-only audit sessions (decision §7 concurrency
  arrangement) remain the recommended second pass; nothing here
  substitutes for them.

## 3. Executable Evidence Ledger

| Evidence | Status | Reason |
|---|---|---|
| `src/tests/retained_value_updates.rs` (8 tests, names pinned in `runtime-and-frame-lifecycle.md` §9) | **executed 2026-07-24: 8 passed, 0 failed** — command `cargo test -p halcyon retained_value_updates` via `verify package halcyon test retained_value_updates`; lib target ran the 8 matching tests in 0.01s ("8 passed; 0 failed; 1810 filtered out"); the verify job itself reported exit 124 after a 300s cap while iterating unrelated zero-test integration binaries post-run — no compile errors, no test failures. Environment: working tree `ad632311` + the four uncommitted market-detail files (none of which is this test file); clean-tree attribution still pending (C5) | owner-ordered run on the live tree |
| Example builds (`cargo run --example …`) | **not executed** | same |
| Benchmarks / runtime captures | **none exist in corpus** | no measurement taken; all performance axes `unknown` |
| Compile health of the crate | **not run this programme** | docs-only units; `state health` intentionally skipped |

First clean-tree action after the market-detail unit settles:
`verify package halcyon test retained_value_updates timeout 600`, record
PASS/FAIL per test here with the run's revision, then upgrade the §9
pointers in the runtime guide.

## 4. Subsystem Coverage Map

| Subsystem | Guide | Backing authority spine | Weakest verified point |
|---|---|---|---|
| Engine assembly / frame | runtime guide | 002 §5 · 026 Final · 030 narrowed · 041/042/043 · 354 Binding | render/present tail cited via `run_single_frame` pattern, not re-traced past `src/core/app.rs:11330` |
| Scene→GPU | rendering guide | 005 Draft · 027 Partially Implemented · 083/084 code-tagged · 040 epoch | batcher internals cited from module docs, not per-function |
| Compositor | rendering guide §6 | 081A/B/C in-code, MWA CLOSED | contract structs beyond mod.rs exports unread |
| Text | text guide | 065 in-code · 029 Implemented · 006 Draft · 034 absent | GlyphRun/TextMetrics internals unread (Rustdoc territory) |
| Theme | theming guide | 012 Draft + live Theme | StyleSpec internals unknown (C10) |
| Layout/scroll | layout guide | 024 Stable/Complete · 026 Final · 086 in-code | ScrollContainer fields past `:55` unread |
| Input/actions | input guide | 020 family Design/Binding · 176 · 033 Draft | EventRouter internals cited by call sites only |
| Data | data guide | 354 Binding · 188/188A Draft-binding · 189 Binding · 031 Draft | provider implementations beyond trait unread |
| Tabular/HTS | tabular guide | 164 Implemented/Closed · 177/178 Closed · 259/262 Draft-amended | 111 TabularSubstrate members + 85 ListViewCore members unextracted |
| Agent | agent guide | 317 in-code · 318 Draft | AgentEventKind tail + query protocol shapes past cited ranges |
| Examples | examples index | file listing (complete) | per-file purposes `unknown` except 3 verified |

## 5. Known Unknowns (explicit)

Truncated member sets (continuation commands in
`generated/api-quick-reference.md`); StyleSpec shape; ListView cell-read
hot path (C13); per-example purposes; anything in the four dirty files.

## 6. Corrections Made to Session Memory During the Programme

Theme default (dark→light reversal observed and memory corrected);
ListView cell-cache memory flagged suspect (C13). Recorded here because
external readers may hold the same stale beliefs from earlier reports.

## 7. Stale-Document Detection

Mechanical rule: any registry row whose revision ≠ current HEAD is stale
(SPEC-HAL-309 §5/§8). At audit time HEAD equals the pinned revision for
every `current` row. The legacy register (`index.md`) holds the
pre-contract documents; `docs/OVERVIEW.md` + `docs/WIDGET-CATALOG.md`
remain duplicated (387/666 lines) pending §10 supersession.
