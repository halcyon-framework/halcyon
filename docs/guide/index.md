---
doc-id: halcyon-guide-index
class: first-class
authority: explanatory-non-binding
halcyon-revision: b3be05fcbd6bbb11d6750520991a1bacd3c1ccde
verified-at: 2026-07-24
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-309
---

# Halcyon Documentation Index

This file is the sole canonical entry point for `docs/guide/`
(SPEC-HAL-309 §5, INV-309-7). No other manifest or table of contents may
duplicate this registry. Everything under `docs/guide/` is
explanatory-non-binding: it explains and connects sources; it never creates
architecture and never silently resolves contradictions.

## Authority Hierarchy

1. SPEC-HAL-002 (Constitution) and its amendment process are supreme.
2. A governing SPEC carries exactly its declared status. A Draft is intent,
   not implemented truth.
3. Source, tests, compiler output, and runtime evidence establish
   implemented behavior at a particular revision.
4. `docs/guide/` explains and connects those sources.
5. Rustdoc owns item-level public API documentation beside the code.
6. Examples demonstrate intended use but do not prove general behavior.
7. Tests are executable evidence only when actually run against the cited
   revision.
8. Pre-existing top-level guides and Fable/Opus reports are legacy or audit
   material until individually reverified and promoted.

## How To Read These Documents

- Every document begins with the SPEC-HAL-309 §6 metadata block. Its
  `halcyon-revision` is the exact revision the claims were verified against.
- Material claims carry two independent axes (SPEC-HAL-309 §7) — Authority:
  `binding` / `draft-intent` / `none` / `contradictory`; Implementation:
  `implemented` / `partial` / `absent` / `unknown` / `not-applicable`. The
  axes are never collapsed.
- A document whose revision is behind HEAD is `stale`: a true statement
  about its pinned revision, not retroactively false.
- Pin convention: `halcyon-revision` names the last **code-bearing**
  revision (a documentation commit cannot contain its own hash).
  Documentation-only commits above the pin do not stale source or SPEC
  claims when the range diff proves `src/` and `docs/specs/` untouched;
  that proof is recorded in `audits/implementation-status.md` §2.
- Contradictions between authority and implementation are recorded in
  `audits/contradictions.md`, never harmonized into prose.

## Reading Paths By Task

- **Build a first application:** `overview.md` → `getting-started.md` →
  `widget-catalog.md` → `examples-index.md`.
- **Understand the frame and update machinery:** `overview.md` →
  `runtime-and-frame-lifecycle.md` → `data-and-update-patterns.md`.
- **Rendering, text, and theming work:** `rendering-and-compositor.md` →
  `text-and-typography.md` → `theming-and-density.md`.
- **Layout, input, and interaction work:**
  `layout-scrolling-and-geometry.md` → `input-events-focus-and-actions.md`.
- **Tabular/hierarchical views (ListView, TreeView, engines):**
  `tabular-and-hierarchical-views.md` → `data-and-update-patterns.md`.
- **Plot and market-detail composition:** `plot-and-market-detail.md`.
- **Drive Halcyon through the agent server:** `agent-and-remote-control.md`.
- **Look up a public signature:** `generated/api-quick-reference.md`
  (complete member inventories, zero omissions).
- **Audit documentation truth:** `audits/implementation-status.md` →
  `audits/contradictions.md` → `audits/legacy-claim-accounting.md`.

Registry rows are authoritative for freshness; on 2026-07-24 the whole
corpus was re-verified against `b3be05fc` — the last code-bearing
revision, which was HEAD at re-verification time; every commit above it
is documentation-only (range diff: `src/` and `docs/specs/` untouched)
— and all listed documents are `current` under the pin convention
above. The two market-detail-adjacent guides remain verified against
the working tree — the base commit plus the four still-uncommitted
market-detail files, on owner order — their rows and metadata carry
that provenance and they take a final clean re-pin when that unit
commits.

## Document Registry

| Path | Class | Freshness | Verified revision | Verified at | Governing SPECs | Purpose |
|------|-------|-----------|-------------------|-------------|-----------------|---------|
| `index.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002, SPEC-HAL-309 | Canonical entry point and registry |
| `overview.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-001/002/003/018/042/354 | Architecture at a glance |
| `getting-started.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-001/002/018 | First application, runnable |
| `runtime-and-frame-lifecycle.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-001/002/018/026/030/042/043/354 | App/Screen/WidgetTree; update, rebuild, layout, scene, render, presentation boundaries |
| `rendering-and-compositor.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002/005/027/028/030/354 | Scene-to-GPU path, compositor boundary, render graph |
| `layout-scrolling-and-geometry.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002/008/024/026 | Constraints, finite geometry, scroll state and links |
| `input-events-focus-and-actions.md` | first-class | stale §§1–8; current §9 | §§1–8: `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; §9: `15040b309cbcb425f970e3e440e88c08362bbdfd` | §§1–8: 2026-07-24; §9: 2026-10-21 | SPEC-HAL-002/009/020/033/112/128/151/176 | Event routing, focus/capture, actions, input fusion; separately verified native-contact continuation |
| `text-and-typography.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002/006/029/034 | Shaping, rasterization, metrics, caches |
| `theming-and-density.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002/012 | Theme tokens, density, runtime propagation |
| `data-and-update-patterns.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002/007/031/188/354 | Channels, polling, update-only invalidation |
| `widget-catalog.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` +4 dirty files | 2026-07-24 | SPEC-HAL-011/309 | Public widgets in coherent families; 81-module inventory (working-tree provenance noted in doc) |
| `tabular-and-hierarchical-views.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-164/179/188/189/259/262 | TabularSubstrate, engines, ListView, TreeView |
| `plot-and-market-detail.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` +4 dirty files | 2026-07-24 | SPEC-HAL-296/303 | Plot subsystem and market-detail composition (working-tree provenance noted in doc) |
| `agent-and-remote-control.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-317/318 | Agent server, capability profiles, bounded querying, fused input |
| `examples-index.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-000/309 | Example inventory and navigation; complete per-file purposes, APIs, SPEC refs, and verified build status |
| `generated/api-quick-reference.md` | generated | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Mechanical signature extract via Grip inspect; member inventory complete, zero omissions |
| `generated/authority-conformance-ledger.md` | generated | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-002, SPEC-HAL-309 | Mechanical authority census: all 452 SPECs (status verbatim, identifiers, binding-verb lines) with union proofs; conformance layers extend it |
| `generated/rustdoc-inventory.md` | generated | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-309 | Mechanical public-API census: 330 exported modules, 6187 items with rustdoc-presence per item; quality sample in the census audit |
| `audits/implementation-status.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Coverage, evidence ledger, known unknowns |
| `audits/contradictions.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Contradiction register C1-C14 |
| `audits/legacy-claim-accounting.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Per-claim §10 accounting of all four legacy documents |
| `audits/conformance-census.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-002, SPEC-HAL-309 | Conformance-census methodology, evidence map, classification coverage, unknowns, owner dispositions |
| `drafts/readme.md` | draft | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Draft-area rules (drafts are never canonical reading) |

## Governing SPECs Of The Documentation System

- **SPEC-HAL-002** — Constitution; supreme over all SPECs and documentation.
- **SPEC-HAL-309** — Documentation System; Adopted 2026-07-24; owns this
  corpus, its classes, metadata, claim classification, and the legacy
  replacement plan.
- **SPEC-HAL-000 §11** — Documentation Standards (code comments, SPEC
  format, examples).
- **SPEC-HAL-003** — Project Structure; repository layout the guides
  describe.

## Legacy And Research Register

Pre-contract material outside `docs/guide/`. None of it is canonical
reading; reuse requires per-claim reverification (SPEC-HAL-309 §10).

| Path | Designation | State |
|------|-------------|-------|
| `docs/OVERVIEW.md` | legacy | Duplicated verbatim as the first 387 lines of `docs/WIDGET-CATALOG.md`; fully claim-accounted 2026-07-24 (`audits/legacy-claim-accounting.md` §1) |
| `docs/WIDGET-CATALOG.md` | legacy | 666 lines; head duplicates `docs/OVERVIEW.md`; unique tail fully claim-accounted (`audits/legacy-claim-accounting.md` §2) |
| `docs/ENGINEERING.md` | legacy | Babylon engineering-process manual; Halcyon-factual roster verified at moved paths; accounted (`audits/legacy-claim-accounting.md` §3) |
| `docs/DESIGN-INTELLIGENCE.md` | legacy | Composition guidance; advice layer retained-unique pending owner promotion; accounted (`audits/legacy-claim-accounting.md` §4) |
| `docs/fable-5-codebase-survey.md` | research artifact | Self-pinned 2026-06-10 at `0.27.9-alpha`; historical |
| `docs/opus-4-8-survey.md` | research artifact | Pasted research-session transcript; historical |
| `docs/fable-5-external-review-ledger.md` | audit intake | Self-declared "not authority"; feeds `audits/` |
| Personal conversation | out of corpus | Outside the documentation corpus. |

## Freshness Legend

- `planned` — registered, not yet written.
- `current` — verified revision equals the last code-bearing revision at
  last check (documentation-only commits above it do not stale source
  claims; see the pin convention in How To Read These Documents).
- `stale` — a code-bearing commit has advanced past the verified
  revision; content remains true of its pinned revision.
- `legacy` — pre-contract material awaiting reverification or retirement.
