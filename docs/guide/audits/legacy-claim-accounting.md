---
doc-id: halcyon-audit-legacy-claim-accounting
class: audit
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-309
---

# Legacy Claim Accounting (SPEC-HAL-309 §10)

Per-claim accounting of the four legacy documents designated by
SPEC-HAL-309 §4 and the `index.md` legacy register:
`docs/OVERVIEW.md` (387 lines), `docs/WIDGET-CATALOG.md` (666 lines;
head `:1-387` verified byte-identical to `OVERVIEW.md` via `diff`,
unique tail `:388-666`), `docs/ENGINEERING.md` (1208 lines),
`docs/DESIGN-INTELLIGENCE.md` (742 lines). **Nothing was deleted;
retirement remains an owner-ordered unit (SPEC-HAL-309 §10.4).** The
surveys and the external-review ledger are per §10.5 not migration
sources and are not accounted here.

## 0. Method and Disposition Vocabulary

Three line-anchored claim registers were extracted from the legacy
files (agent-assisted mechanical extraction, section-by-section, claims
typed architecture/api/behavior/process/advice/inventory), then every
section was dispositioned in this session; individually load-bearing
deviations were verified against live disk at
`b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`. No legacy prose was copied
into a canonical guide (FORBID-309-6); everything the corpus states was
independently sourced at writing time.

Dispositions:

- **superseded(→loc)** — the claim's subject is covered, independently
  verified, in the named corpus location.
- **superseded-with-correction(→loc)** — covered, and the legacy claim
  is false at this revision; the correction is recorded.
- **stale-absent(evidence)** — the legacy claim's referent does not
  exist at this revision; evidence cited.
- **delegated-to-example(→entry)** — the material is a code recipe
  whose compilable authority is a live example, referenced from
  `examples-index.md`; guides deliberately do not duplicate it
  (INV-309-1 would demand compile verification of any copy).
- **spec-owned(→SPEC)** — binding content whose authority is the SPEC
  itself; guides cite it, never restate it as their own.
- **out-of-scope(reason)** — not Halcyon documentation subject matter
  (Babylon process/architecture, session tooling law).
- **retained-unique** — useful content with no corpus counterpart;
  stays in the legacy file pending an owner decision (promotion would
  require a SPEC-HAL-309 §3 structure amendment).

## 1. docs/OVERVIEW.md (:1-387)

| Section | Disposition |
|---|---|
| Preamble identity/stack (:1-12) | superseded(→`overview.md` §What Halcyon Is) — EXCEPT `:8` "HarfBuzz shaping": contradiction-recorded (C8; live engine is rustybuzz, `src/core/text_shaper.rs:1-14`) |
| Frame loop, six phases (:14-34) | superseded(→`runtime-and-frame-lifecycle.md` §1-§4) + spec-owned(→SPEC-HAL-002 §5); `cx.update(\|state\|…)` (:32) is **stale-absent** (zero occurrences in `src/core/app.rs` at this revision) |
| Widget tree/IDs/trait (:36-67) | superseded(→`overview.md`, `runtime-and-frame-lifecycle.md` §2; full 58-fn Widget trait in `generated/api-quick-reference.md` — the legacy 7-method roster is a small subset) |
| App + Screen (:69-95) | superseded(→`getting-started.md`, runtime guide §2); navigation claim `Push/Pop/Replace` + `NavEvent` (:92, :383) is **stale-absent** (zero `NavEvent` occurrences in `src/`; live navigation is the SPEC-HAL-228 NavigationHost intent model — `examples-index.md` `navigation_host`) |
| Layout system (:97-123) | superseded(→`layout-scrolling-and-geometry.md`; density in `theming-and-density.md`) |
| Rendering pipeline (:125-172) | superseded(→`rendering-and-compositor.md`; PaintSink/SceneBuilder push vocabulary complete in `generated/api-quick-reference.md`) |
| Theme system (:174-208) | superseded-with-correction(→`theming-and-density.md`) — `:205` "Dark theme is default" is false at this revision: `Theme::default()` = light (`src/core/theme.rs:2289-2293`; C13 first bullet) |
| Event system (:210-240) | superseded(→`input-events-focus-and-actions.md`) |
| Channels (:242-271) | superseded(→`data-and-update-patterns.md` §2-§3) |
| Plot subsystem (:273-306) | superseded(→`plot-and-market-detail.md` §2-§3) |
| File structure (:308-354) | superseded(→`overview.md` module map); ":322 widgets/ 75+ modules" superseded by the verified 81-module inventory (`widget-catalog.md`); ":351 mod.rs is authoritative, never guess" carried as INV-309-0's operating basis |
| Key types (:356-374) | superseded(→`generated/api-quick-reference.md`) |
| Constitutional rules (:376-387) | spec-owned(→SPEC-HAL-002; guides cite it throughout) |

## 2. docs/WIDGET-CATALOG.md unique tail (:388-666)

| Section | Disposition |
|---|---|
| Tabular subsystem intro + authority map (:391-425) | superseded(→`tabular-and-hierarchical-views.md` §1-§4; INV-164-2 geometry law in its §2/§6) |
| Data contract (:427-447) | superseded(→`data-and-update-patterns.md` §4 + `DataSource` trait complete in `generated/api-quick-reference.md`) |
| Column model builder (:449-461) | superseded(→tabular guide §3 consumer construction; full `TabularSubstrate` member inventory in the generated reference) |
| Rendering paths / CellPainter / hosts (:463-535) | superseded(→tabular guide §2 `cell_mechanics` + §4) — the RowHost/CellHost "paint-only, no widget storage" narration describes the pre-CMS shape; at this revision the CMS engine owns realized-cell cache, editor reconciliation, and cell lifecycle (tabular guide §2, §4 hot-path paragraph) |
| Virtualization (:537-547) | superseded(→tabular guide §2 virtualization engine + §4); ":538-541 10,000-row demo realizes ~34 rows" is stale — `examples/listview.rs` is a 1,000,000-row proof at this revision (`examples-index.md`) |
| Intent policy / focused-row (:549-574) | superseded(→tabular guide §4 + SPEC-HAL-347 (`Active / Binding`) citations incl. INV-347-PRESENTATION-1) |
| Canonical wiring recipe (:576-623) | delegated-to-example(→`examples-index.md` `listview.rs` — the compilable authority; the guide describes the composition, the demo owns the order-sensitive recipe) |
| TreeView (:625-632) | superseded(→tabular guide §5; `examples-index.md` `treeview.rs`) |
| Reference reading + SPEC index (:634-666) | superseded(→tabular guide §1 SPEC family with declared statuses; `examples-index.md`) |

## 3. docs/ENGINEERING.md (:1-1208)

A Babylon engineering manual (process doctrine, invariant-enforcement
methodology, crate-boundary law for the Babylon trading engine) that
uses Halcyon files as reference patterns. Disposition:

- **Process/doctrine content** (foundation directive, roles, task
  chain, SPEC format, four-level invariant enforcement, error/test/git
  rules, Babylon architecture §8-§12, execution model §14):
  out-of-scope(Babylon-owned process; for this repository the
  governing operating law is `AGENTS.md`/`CLAUDE.md`, and Halcyon SPEC
  practice is governed by its own SPECs). Not Halcyon documentation
  subject matter; retained in place.
- **Halcyon-factual reference roster** (§5 pattern origins, §13
  gold-standard table): verified at this revision — the named files
  exist but the legacy paths are stale: `render_graph/` moved under
  the renderer (`src/renderer/render_graph/{forbidden,guard,pass,
  mod}.rs` all present; `src/compositor/abi_guard.rs` and
  `src/renderer/authority_firewall_guard.rs` present at their cited
  paths). Disposition: verified-present-at-moved-path; the corpus
  covers the architectural side (render-graph phases and INV-RG-013 in
  the runtime guide §4 step 18; compositor contract internals in the
  rendering guide §6); the guard-test methodology itself is
  out-of-scope process material.
- **Recorded observation (record-only):** the manual states
  `apply_trade`'s decrement side both ways (`:158` bid for
  buyer-maker vs `:253-255` ask for buyer-maker) — an internal
  inconsistency in a Babylon-domain example; outside Halcyon
  documentation writes.

## 4. docs/DESIGN-INTELLIGENCE.md (:1-742)

Agent-facing composition guidance: widget-selection rules (§1),
layout paradigms (§2), spatial rules (§3), heuristics (§4), JSON
composition patterns (§5), anti-patterns (§6), decision flowchart
(§7), MCP spatial-awareness protocol (§8), future directions (§9).
Disposition:

- **Advice/process layer** (the bulk of the file): **retained-unique**
  — genuinely useful composition guidance with no corpus counterpart;
  promotion into a canonical guide would add a file beyond the
  SPEC-HAL-309 §3 structure and is therefore an owner decision, not a
  documentation-programme write. Retained in place, registered as
  legacy.
- **Factual substrate**: widget existence/roles are superseded by
  `widget-catalog.md`; the agent-composition transport by
  `agent-and-remote-control.md`. The §8 MCP tool names
  (`halcyon_get_window_size`, `halcyon_compose`, …) are **not**
  covered by the corpus (verified: zero occurrences in the agent
  guide) — they are client-side MCP surface, unverified here; treat as
  legacy-unverified until owner-promoted.
- **Recorded observations (record-only):** §5 duplicates section
  numbers ("5.4" at `:510` and `:543`, "5.5" at `:530` and `:565`);
  the file is unpinned (no revision metadata), so its widget claims
  carry no revision authority (SPEC-HAL-309 §6/§8).

## 5. Outcome

Every section of all four legacy files is dispositioned above; the
individually deviating claims (HarfBuzz, dark default, `cx.update`,
`NavEvent`, 75+ modules, 10 000-row demo, RowHost/CellHost narration,
stale `render_graph/` paths) are each named with live evidence. Zero
useful claims are unaccounted; zero files were deleted or modified.
Retirement (§10.4) and any promotion of the retained-unique material
remain owner-ordered units.
