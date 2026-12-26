---
doc-id: halcyon-guide-index
class: first-class
authority: explanatory-non-binding
halcyon-revision: 6c4872ede0155f58d8d5090e35f097640e52efc4
verified-at: 2026-12-10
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
8. Remaining legacy material requires per-claim reverification before reuse.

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

- **Find common answers:** [FAQ](faq.md) covers getting started,
  development history, architecture, participation, licensing, security
  reporting, and project status.
- **Build a first application:** [Getting started](getting-started.md#current-source-your-first-native-application)
  begins with the current 0.292 checkout counter, a separate Cargo application,
  explicit state, weak command emission and retained projection. Continue with
  [ordered commands, independent counters and editor settlement](local-commands.md). The [published-package recipe](getting-started.md#published-package-native-and-web)
  uses exactly published 0.280.0-beta with the same typed construction and
  checked projection, qualified separately for native and Web.
- **Update a mounted control in current source.** [Typed widget access](data-and-update-patterns.md#current-source-update-a-mounted-widget)
  shows checked Label and TextField updates, scoped effects and dynamic target
  retirement using the complete Hello World counter and retained editors.
- **Show a validation error beside an input.** [Current-source form field](data-and-update-patterns.md#current-source-show-validation-beside-a-retained-field)
  uses a complete standalone example for a caption, wrapping help and checked feedback without replacing the input.
- **Place interactive content beside a toolbar button.** [Current-source Popover](input-events-focus-and-actions.md#current-source-open-a-filter-panel-beside-its-button)
  shows a scroll-clipped trigger, ordinary filter controls and Apply without
  leaking outside clicks to the list.
- **Describe choices and attach independent actions.** [Choice Presentation and Associated Actions](examples-index.md#current-source-choice-presentation-and-associated-actions-2026-12-19)
  shows passive ComboBox marks and a separately mounted choice-action Popover with exact occurrence settlement.
- **Show a full image and thumbnails.** [Current-source ImageView](data-and-update-patterns.md#current-source-show-a-still-image-and-a-thumbnail)
  shows one application-owned image as a contained detail and two aligned
  crops, then replaces and clears content without replacing the views.
- **Build a resizable workspace:** [Split panes in Application structure](application-structure.md#build-a-resizable-workspace)
  starts from the complete native example and shows independent pane recipes,
  scrolling and retained inspector placement, then explains
  [saving proportions across TODO inspector recreation](application-structure.md#keep-proportions-when-an-inspector-is-recreated)
  with an independent authored reset.
- **Replace a component in a live window:** [Safe editor replacement](application-structure.md#replace-an-editor-without-losing-the-one-that-is-open)
  shows how to keep an editor usable if opening its replacement is refused,
  using the same public construction and removal operations as Add and Remove.
- **Organize an application:** [Application structure](application-structure.md)
  covers the canonical TODO example, state and data-provider
  ownership, and shared native and Web entry points. Its
  [retained record inspector](application-structure.md#keep-an-inspector-mounted-while-switching-records)
  connects list activation, stock recipes and application-owned drafts.
- **Edit shared data in two native windows:** [Experiment Editors](multi-window-editors.md)
  connects the complete current-source example to independent drafts, owned
  form transfer, local commands/modals, conflict handling and close/reopen.
- **Understand why Halcyon is designed this way:** [Design philosophy and
  architectural rationale](design-rationale.md) explains its original goals,
  constitutional invariants, ownership, extension model, and trade-offs.
- **Understand the frame and update machinery:** `overview.md` →
  `runtime-and-frame-lifecycle.md` → `data-and-update-patterns.md`.
- **Rendering, text, and theming work:** `rendering-and-compositor.md` →
  `text-and-typography.md` → `theming-and-density.md`.
- **Layout, input, and interaction work:**
  `layout-scrolling-and-geometry.md` → `input-events-focus-and-actions.md`.
- **Tabular/hierarchical views (ListView, TreeView, engines):**
  `tabular-and-hierarchical-views.md` → `data-and-update-patterns.md`.
- **Plot and market-detail composition:** `plot-and-market-detail.md`.
- **Inspect the historical agent interface:** `agent-and-remote-control.md`.
- **Look up a public signature:** `generated/api-quick-reference.md`
  (complete member inventories, zero omissions).
- **Audit documentation truth:** `audits/implementation-status.md` →
  `audits/contradictions.md`. Private historical audit sources are not distributed.

The index navigation and FAQ retain their original Halcyon 0.270.2-beta
source pins from 2026-11-22. The current first-application/local-command path is
scoped to the 0.292.0-beta checkout candidate based on
`c336447e305656531bd3a5cd0d537ba1a3960822`. [Getting started](getting-started.md#source-contract-and-qualification-scope)
retains the earlier 2026-12-09 and native input records as dated historical evidence.
The [published 0.280.0-beta qualification](getting-started.md#published-package-qualification-2026-12-10)
uses registry source revision `6c4872ede0155f58d8d5090e35f097640e52efc4`:
native Button/counter and Web text/choice/counter interaction using the
default Regular controls' natural measurements.

Getting Started also preserves the original 0.268.2-beta runtime source pin
and the 0.270.2-beta source build and 0.270.3-beta release qualifications
dated 2026-11-24. The separate
[2026-11-29 registry qualification](getting-started.md#registry-qualification-2026-11-29)
verifies the published 0.272.0-beta starter under its recorded native and
browser conditions. The FAQ distribution guidance uses that scoped qualification;
the new source path does not advance those historical runtime claims.

The other rows record freshness at their own historical verification,
not a guarantee of current implementation coverage. The 2026-07-24 review
used `b3be05fc`, and the two market-detail-adjacent guides recorded four
uncommitted files in their provenance. Those historical pins require
reverification before supporting current implementation claims.

## Document Registry

| Path | Class | Freshness at verification | Verified revision | Verified at | Governing SPECs | Purpose |
|------|-------|---------------------------|-------------------|-------------|-----------------|---------|
| [local-commands.md](local-commands.md) | first-class | 0.292.0-beta checkout candidate with all three examples checked and routed application tests passing | `c336447e305656531bd3a5cd0d537ba1a3960822` plus the settlement/examples candidate | 2026-12-26 | SPEC-HAL-407/409/410/425F | Hello World, ordered commands, independent counters and the editor's full retry protocol |
| `index.md` | first-class | published starter path with historical registry and current-source paths retained | `6c4872ede0155f58d8d5090e35f097640e52efc4` (published starter), `0a633294d43dbc8ccc9df9c7bda3baf1dc600357` (original index) | 2026-12-10 (published starter and SplitPane preferences paths), 2026-12-09 (current-source path), 2026-11-29 (historical registry path), 2026-11-22 (original index) | SPEC-HAL-002, SPEC-HAL-309 | Canonical entry point and registry |
| `overview.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-001/002/003/018/042/354 | Architecture at a glance |
| `design-rationale.md` | first-class | rationale verified against governing sources; no full implementation requalification | `51beb5c3e5a1c86b3cc7b75e1c94cb4b4c9f6c71` | 2026-11-24 | SPEC-HAL-000/001/002/002A/010/018/266A/295/295A/309/354, SPEC-PM-000/001/027 | Original goals, design rationale, Constitution, extension boundaries, engineering lessons, and trade-offs |
| `getting-started.md` | first-class | 0.292 checkout counter checked with routed input, published typed starter and historical scopes retained | `c336447e305656531bd3a5cd0d537ba1a3960822` plus candidate (current 0.292 source), `6c4872ede0155f58d8d5090e35f097640e52efc4` (published 0.280.0-beta), `f575c417d5898663a3dee9a4c16c23c5ba872501` (historical source recipe), `d89987d5e6547d90bd27696e40a4e2678e0f9112` (earlier native consumer), `eec0b3045b653195d3b9d43c761d2b3170fe8dc9` (historical runtime), `85202ba1d138eca028c3ecdb363799c27cdceaeb` (historical registry scope) | 2026-12-26 (source command recipe), 2026-12-10 (published starter), 2026-12-09 (source recipe), 2026-12-04 (earlier consumer), 2026-11-22, 2026-11-24 and 2026-11-29 (historical scopes) | SPEC-HAL-002/011/018/309/398/400/406/407/408/409/410/425F | Published native/Web application with natural Regular controls, typed mount and checked counter projection, alongside the source counter and dated evidence |
| `application-structure.md` | first-class | Scoped retained TODO inspector with external tests, layout/routed-input and WASM compile evidence; earlier scopes retained | `eba89b4fa9013a51998b9c4ea2ad0077920a5272` (retained inspector); `4fa7be0b28ab6784e0bbcfe09456e909e7ddbbbd` (settled preferences/TODO); `370be7a969f43e377a82290928e7fe1bfa9f6957` (split panes); `978b3d442a5619b5fb3a8e94a6b24878dae70eb8` (editor replacement); `85202ba1d138eca028c3ecdb363799c27cdceaeb` (historical registry scope) | 2026-12-10 (retained inspector and settled preferences/TODO); 2026-12-07 (split panes); 2026-12-09 (editor replacement); 2026-11-29 (registry) | SPEC-HAL-002/018/154/260A/267/309/353/354/406/407/408/409/414 | Retained record forms, stock content recipes, application drafts, split panes/proportions, safe replacement, provider order, shared native/Web source and parent mounting; Starter Kits deferred |
| `multi-window-editors.md` | first-class | checked retained text verified separately from native window lifecycle | `3b3af11f4ccee84d1b92a55609d9801162b5c64d` (checked text projection), `5f0c51ec7e4f1b13c97dfc5b46e67687e9cac0b7` (adopted window contract base) | 2026-12-09 (text projection), 2026-12-05 (retained-window scope) | SPEC-HAL-002/020/087/101/148/151/154/161/162/163/207/248/309/328/354/406/407/408/409/410/411 | Native Experiment Editors, shared committed data and local retained drafts/lifecycle |
| `faq.md` | first-class | source pin retained with updated registry guidance | `0a633294d43dbc8ccc9df9c7bda3baf1dc600357` | 2026-11-22, 2026-11-24 and 2026-11-29 (registry guidance) | SPEC-HAL-002, SPEC-HAL-002A, SPEC-HAL-309; additional topic sources cited in FAQ | Common questions, project history, design rationale, founder and AI workflow, participation, sponsorship, licensing, security reporting, limitations and verification boundaries |
| `runtime-and-frame-lifecycle.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-001/002/018/026/030/042/043/354 | App/Screen/WidgetTree; update, rebuild, layout, scene, render, presentation boundaries |
| `rendering-and-compositor.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002/005/027/028/030/354 | Scene-to-GPU path, compositor boundary, render graph |
| `layout-scrolling-and-geometry.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-002/008/024/026 | Constraints, finite geometry, scroll state and links |
| `input-events-focus-and-actions.md` | first-class | stale §§1–8; current §9 | §§1–8: `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; §9: `15040b309cbcb425f970e3e440e88c08362bbdfd` | §§1–8: 2026-07-24; §9: 2026-10-21 | SPEC-HAL-002/009/020/033/112/128/151/176 | Event routing, focus/capture, actions, input fusion; separately verified native-contact continuation |
| `text-and-typography.md` | first-class | current-source API and source-owner review; bounded native consumer qualification recorded in the guide | `55494f082ce85c31d2f002aab3f0e6feb53b62d7` | 2026-12-05 | SPEC-HAL-002/018/048/049/051/066/085A/309/354/360/406/408/410 | Complete typography and startup-error programs, font admission/resolution, shaping and text realization |
| `theming-and-density.md` | first-class | current-source API and source-owner review; bounded native consumer qualification recorded in the guide | `870160ac68c2703bd0c02f254fab45886714de79` | 2026-12-05 | SPEC-HAL-002/012/018/309/406/408/410 | Complete Light/Dark application, density, appearance authority and retained theme propagation |
| `data-and-update-patterns.md` | first-class | scoped form field and typed text updates, with other evidence retained | `7792d8cb619a8dc32694c872299d05838dd8052e` (form field and feedback), `3b3af11f4ccee84d1b92a55609d9801162b5c64d` (ordinary TextField projection), `5f1c38f78852888c7eea8f768f7defa51c2b7fe0` (Async Analysis readouts), `946ead8c47fe8c95b875b21ca23359f1ee2029bb` (Label and TODO adoption), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` (original guide) | 2026-12-09 (form field and typed text updates), 2026-07-24 (original guide) | SPEC-HAL-002/007/031/188/354/407/414 | Retained form feedback, checked text projection, channels, polling, update-only invalidation |
| `widget-catalog.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` +4 dirty files | 2026-07-24 | SPEC-HAL-011/309 | Public widgets in coherent families; 81-module inventory (working-tree provenance noted in doc) |
| `tabular-and-hierarchical-views.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-164/179/188/189/259/262 | TabularSubstrate, engines, ListView, TreeView |
| `plot-and-market-detail.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` +4 dirty files | 2026-07-24 | SPEC-HAL-296/303 | Plot subsystem and market-detail composition (working-tree provenance noted in doc) |
| `agent-and-remote-control.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-317/318 | Agent server, capability profiles, bounded querying, fused input |
| `examples-index.md` | first-class | scoped form field entry, historical inventory retained | `7792d8cb619a8dc32694c872299d05838dd8052e` (Form Field), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` (historical inventory) | 2026-12-09 (Form Field), 2026-07-24 (historical inventory) | SPEC-HAL-000/309/414 | Example inventory and navigation; complete per-file purposes, APIs, SPEC refs, and verified build status |
| `generated/api-quick-reference.md` | generated | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Mechanical signature extract via internal rust-analyzer-backed semantic inspection; member inventory complete, zero omissions |
| `generated/authority-conformance-ledger.md` | generated | private historical record; not distributed | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-002, SPEC-HAL-309 | Original mechanical authority census retained privately; public audits describe its qualified results |
| `generated/rustdoc-inventory.md` | generated | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-309 | Mechanical public-API census: 330 exported modules, 6187 items with rustdoc-presence per item; quality sample in the census audit |
| `audits/implementation-status.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Coverage, evidence ledger, known unknowns |
| `audits/contradictions.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Contradiction register C1-C14 |
| `audits/legacy-claim-accounting.md` | audit | private historical record; not distributed | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Original per-claim accounting of the four legacy documents retained privately |
| `audits/conformance-census.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-002, SPEC-HAL-309 | Conformance-census methodology, evidence map, classification coverage, unknowns, owner dispositions |
| `audits/spec-hal-355-conformance.md` | audit | stale | Candidate based on `7985f1ddb945108248d17c32efb4268bc4684a4d` | 2026-08-23 | SPEC-HAL-355, SPEC-HAL-295A, SPEC-PM-007 | Historical candidate and backend conformance record |
| `audits/spec-hal-362-macos-conformance.md` | audit | stale | Not recorded in document metadata | Not recorded in document metadata | SPEC-HAL-362 | Historical macOS capture and admission record; current conformance unverified |
| `drafts/readme.md` | draft | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Draft-area rules (drafts are never canonical reading) |

The two historical conformance audit rows provide navigation to existing
records. HAL-355 identifies a candidate base; HAL-362 does not declare a
document verification revision or date. These entries do not establish
current implementation or backend conformance.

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
| `docs/DESIGN-INTELLIGENCE.md` | legacy | Composition guidance; advice layer retained-unique pending owner promotion; accounted for in the private historical legacy review |

## Freshness Legend

- `planned` — registered, not yet written.
- `current` — verified revision equals the last code-bearing revision at
  last check (documentation-only commits above it do not stale source
  claims; see the pin convention in How To Read These Documents).
- `stale` — a code-bearing commit has advanced past the verified
  revision; content remains true of its pinned revision.
- `legacy` — pre-contract material awaiting reverification or retirement.

## Desktop chrome specifications — source and adoption bookkeeping

These design records were registered on 2026-12-12. This table records
authority and bounded source evidence; it does not advance historical guide
or qualification pins above. HAL-419 sections 1–9 and HAL-420 sections 1–5
are adopted. HAL-421–423 retain Draft authority. Adoption alone supplies no
API availability or runtime claim.

| Specification | Design scope | Authority | Implementation evidence |
| --- | --- | --- | --- |
| [HAL-419](../specs/SPEC-HAL-419-Command-Composition.md) | Command compositions | adopted-intent | Adoption makes no implementation claim; current-source usage is recorded separately |
| [HAL-420](../specs/SPEC-HAL-420-Tab-Strip-Composition.md) | Tab strip presentation and associated controls | adopted-intent | Accepted source `de8cafcc3b5a752526d177b9812c3873f186b7a0`; native macOS Light/Dark observed |
| [HAL-421](../specs/SPEC-HAL-421-Choice-Presentation-and-Associated-Actions.md) | Choice presentation and associated actions | draft-intent | unknown |
| [HAL-422](../specs/SPEC-HAL-422-Status-Regions-and-Bar-Customization.md) | Status regions and local bar customization | draft-intent | unknown |
| [HAL-423](../specs/SPEC-HAL-423-Workspace-Presets.md) | Named workspace arrangements | draft-intent | unknown |

The [HAL-404 family reference](../specs/SPEC-HAL-404-Application-Chrome-and-Command-Surfaces.md#desktop-chrome-and-workspace-draft-family--2026-12-12)
connects their ownership and integrated qualification target. Existing
component contracts retain their declared statuses. HAL-420's native
observation does not assert Windows observation or product-owner pixel
acceptance. The original registration review used source
`5ef8d81d897e3ddf047db521f5bb0173e0735f0d`.
