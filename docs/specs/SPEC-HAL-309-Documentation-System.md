# SPEC-HAL-309: **Documentation System**

### *Human-First Reference Documentation for Halcyon*

**Author:** JC
**Status:** Adopted
**Depends on:** SPEC-HAL-002 (Constitution), SPEC-HAL-000 §11 (Documentation Standards), SPEC-HAL-003 (Project Structure)
**Adopted:** 2026-07-24, owner decision, reconciled at revision `68216f25e43b532dbbd3cddec48c229cca913016` (halcyon `0.189.2-beta`)

---

# 1. Problem

Halcyon's implemented surface — the runtime, rendering pipeline, text engine,
layout system, widget corpus, tabular subsystem, Plot, and the agent server —
is not documented for consumers. Every new session, human or AI, starts with
rediscovery: reading `mod.rs`, grepping for symbols, guessing at APIs, asking
questions the codebase already answers.

The primary usability requirement is that a Rust developer can understand and
use Halcyon's public API directly from its documentation. The same canonical
corpus supports AI consumers without requiring a separate API or documentation
system. Preserve precise signatures, searchable topics, revision-pinned facts
and complete examples; explain their ownership, lifecycle and practical use.

At adoption, the pre-existing material did not satisfy this:

- **SPECs** (`docs/specs/`) are design authority, not usage guides, and each
  carries exactly its declared status.
- **`docs/OVERVIEW.md`** is duplicated verbatim as the head of
  **`docs/WIDGET-CATALOG.md`**; both are unpinned legacy.
- **`docs/ENGINEERING.md`** is an engineering standards manual, not an API or
  architecture reference.
- **Fable/Opus survey documents** are research artifacts pinned to old
  revisions.
- **Rustdoc comments** exist on public items but are item-local, not
  connective.
- **Examples** exist but are not indexed or explained.

This SPEC owns the documentation system that fixes this: the canonical guide
corpus under `docs/guide/`, its document classes, its metadata and claim
contracts, and the replacement plan for the legacy documents.

---

# 2. Authority Model

Authority is separated and never collapses:

1. SPEC-HAL-002 and its amendment process are supreme ("If any SPEC or
   component contradicts this document, this document wins").
2. A governing SPEC carries exactly its declared status. A Draft is intent,
   not implemented truth.
3. Source, tests, compiler output, and runtime evidence establish implemented
   behavior at a particular revision.
4. `docs/guide/` explains and connects those sources. It never creates
   architecture and never silently resolves contradictions.
5. Rustdoc owns item-level public API documentation beside the code. Guides
   connect items; they do not replace item docs.
6. Examples demonstrate intended use; they do not prove general behavior.
7. Tests are executable evidence only when actually run against the cited
   revision.
8. Pre-contract guides and research are legacy or audit material until
   individually reverified and promoted. The adoption inventory is in §10.

---

# 3. Structure

SPECs stay in `docs/specs/` (unchanged). The canonical guide corpus lives in
`docs/guide/`:

```text
docs/guide/
├── index.md
├── overview.md
├── getting-started.md
├── runtime-and-frame-lifecycle.md
├── rendering-and-compositor.md
├── layout-scrolling-and-geometry.md
├── input-events-focus-and-actions.md
├── text-and-typography.md
├── theming-and-density.md
├── data-and-update-patterns.md
├── widget-catalog.md
├── tabular-and-hierarchical-views.md
├── plot-and-market-detail.md
├── agent-and-remote-control.md
├── examples-index.md
├── generated/
│   └── api-quick-reference.md
├── audits/
│   ├── implementation-status.md
│   └── contradictions.md
└── drafts/
    └── readme.md
```

Rules:

- Filenames are `lowercase-with-hyphens.md`.
- Canonical first-class guides stay flat directly under `docs/guide/`. No
  deeper nesting for canonical material.
- `generated/`, `audits/`, and `drafts/` are the only subdirectories. They
  physically separate non-canonical output so retrieval never mixes it with
  verified documentation. (This amends the earlier absolute flat-directory
  rule of this SPEC.)
- `CHANGELOG.md` stays at the workspace root.
- One doc per topic. Update existing docs instead of creating parallel ones.

---

# 4. Document Classes

**First-class** — architecture and runtime explanations, subsystem guides,
integration and data-flow guides, the widget catalog, getting-started
material, the examples index. Canonical reading.

**Generated** — public signature inventories, module/API inventories,
mechanically derived cross-reference tables. Generated does not mean
authoritative: its authority is exactly the source revision from which it was
produced, and each generated file records that revision and the generation
method.

**Audit** — implementation coverage, contradiction records, stale-document
detection, external review intake.

**Draft** — proposed text, unverified AI output, speculative architecture,
incomplete migration material. Never canonical reading.

**Operational doctrine** (outside the guide classes) — the internal development
rules and project-entry guidance govern repository work and verification. These
are separate from the public framework documentation. Product architecture
remains under the governing SPECs.

**Legacy** (transitional designation, not a class) — pre-contract documents
outside `docs/guide/`. The adoption inventory is recorded in §10.
`docs/DESIGN-INTELLIGENCE.md` remains legacy source material. Verify and promote
legacy material or retire it under §10.

[Design Rules](../DESIGN-RULES.md) gives current advisory guidance for composing
and reviewing desktop screens. The earlier Design Intelligence document remains
in the legacy register under §10. The governing SPECs retain their authority.

---

# 5. Index Contract

`docs/guide/index.md` is the sole canonical entry point. It contains:

- the authority hierarchy (§2);
- recommended reading paths by task;
- the document registry: every file under `docs/guide/`, its class, verified
  revision, verification date, freshness state, and governing SPECs;
- the governing SPECs of the documentation system;
- the legacy/research register.

No competing manifest or secondary table of contents may duplicate it. Drafts
are never linked as normal reading; they appear in the registry only as
bookkeeping rows.

Freshness states: `planned` (registered, not yet written), `current`
(verified revision equals HEAD at last check), `stale` (HEAD has advanced
past the verified revision), `legacy` (§4). A stale guide is a true statement
about its pinned revision, not retroactively false.

---

# 6. Document Metadata

Every document under `docs/guide/` begins with:

```yaml
---
doc-id: halcyon-guide-<topic>
class: first-class | generated | audit | draft
authority: explanatory-non-binding
halcyon-revision: <full 40-character SHA>
verified-at: <YYYY-MM-DD>
governing-specs:
  - SPEC-HAL-...
---
```

- `doc-id` is stable and unique.
- `authority` is always `explanatory-non-binding`: nothing under
  `docs/guide/` binds; binding authority lives in `docs/specs/`.
- `halcyon-revision` is the exact revision the document's claims were
  verified against. It is never advanced silently (§8).
- `governing-specs` lists the SPECs whose areas the document explains.

Generated documents additionally record the generation method (exact command
or procedure).

---

# 7. Claims, Classification, and Citation

Every material claim is classified on two independent axes:

- **Authority:** `binding` | `draft-intent` | `none` | `contradictory`
- **Implementation:** `implemented` | `partial` | `absent` | `unknown` |
  `not-applicable`

The axes never collapse into a single status. "binding + partial" and
"draft-intent + implemented" are legal, meaningful states.

Citation forms:

```text
Authority:
docs/specs/<SPEC file>.md:<lines>
status: <declared SPEC status>
revision: <full SHA>

Implementation:
<src path>:<lines>
symbol: <exact symbol>
revision: <full SHA>

Executable evidence:
<test path>
test: <exact test name>
command: <exact command>
result: PASS|FAIL
revision: <full SHA>

Runtime evidence:
artifact: <path>
captured-at: <timestamp>
build-revision: <full SHA>
environment: <exact platform/configuration>
```

Rules:

- Missing evidence → the only valid implementation state is `unknown`.
- Authority and implementation disagree → mark `contradictory`, cite both
  sides, and record the contradiction in `audits/contradictions.md`. Never
  harmonize a contradiction into clean prose.
- Never infer implementation from a SPEC, filename, comment, example, or
  external survey.
- SPEC status is reported exactly as declared, never upgraded or
  paraphrased.

## 7.1 Public framework scope

Public framework documentation must explain Halcyon's behavior without requiring
knowledge of a private application, development conversation or execution task.

- Express consumer-driven requirements through the actual framework mechanism,
  ownership boundary and observable behavior. Applications retain their domain
  catalogs, business rules, visual choices and deployment policy.
- Preserve exact public type, method and variant names. Explain an unfamiliar
  identifier in descriptive prose; editorial cleanup does not rename an API.
- Keep normative contracts self-contained in their owning SPECs. When an adopted
  amendment is incorporated from a separate packet, integrate its complete accepted
  scope and reconcile references before retiring that packet from the public tree.
  Preserve later amendments, status boundaries and the original acceptance record.
- Public RFC proposals and decision rationale belong in the separate
  `halcyon-framework/rfcs` repository. The framework source repository keeps
  the complete effective contracts in `docs/specs/`; it does not maintain a
  competing `docs/proposals/` layer.
- Each RFC states its problem, scope, rationale, status and governing SPEC
  relationships. RFC discussion and acceptance do not establish implementation
  or conformance. Adoption integrates the complete accepted scope into the
  owning SPEC, with explicit supersession and a reference to the decision.
  No external RFC is required to recover a current contract's normative meaning.
  Existing SPEC identifiers and their declared status remain intact.
- Issues remain the intake for reports, questions and proposals. The maintainer
  owns RFC text and final decisions; this structure does not open external
  implementation pull requests or create a delivery commitment.
- Superseded draft packets, executor tasks, conversation routing, workstation
  paths, private receipt inventories and application-specific acceptance plans
  are development records. Preserve required provenance separately and exclude
  those originals from the clean public source snapshot.
- A public contract must not depend on a private sibling repository or an
  unpublished task for its normative meaning. Describe the necessary framework
  requirement locally and link to publicly available specifications where relevant.
- Preserve the exact identity, inputs, result and limitations of regression and
  conformance evidence. Removing a consumer name must not turn one historical
  run into a general success claim, replace a required original fixture with an
  arbitrary example, or present unavailable evidence as reproducible public proof.

---

# 8. Revision Discipline

Every canonical guide is a statement about one exact revision:

- Capture one base revision when work on a document starts. Never advance it
  silently mid-document.
- A newer HEAD makes a guide `stale`, not wrong. Re-verification against a
  new revision updates `halcyon-revision` and `verified-at` together.
- Performance or behavior numbers appear only with exact benchmark/runtime
  evidence at a named revision.

---

# 9. Documentation Design Principles

**9.1 Self-contained topics.** One file per topic. A guide must be
self-sufficient for its topic; cross-references add depth, they never
substitute for the critical information in place.

**9.2 Complete consumer examples.** Supported usage has complete, verified
source with real imports and no omitted critical setup. Focused excerpts and
normative API declarations carry the explicit classification of section 17.3.

**9.3 Shallow structure.** Canonical guides sit flat under `docs/guide/`;
only the three non-canonical subdirectories of §3 exist.

**9.4 Type signatures first.** In reference material, the signature precedes
the explanation.

**9.5 No stale docs without detection.** Staleness is not forbidden —
undetected staleness is. Revision metadata (§6) plus the audits make
staleness mechanically detectable. Work that changes a public API includes
the corresponding documentation update in its task definition.

**9.6 Changelog as memory.** Root `CHANGELOG.md` remains the chronological
record. One line per entry, precise and searchable.

---

# 10. Legacy Replacement Plan

Verified state at adoption (revision `68216f25e43b532dbbd3cddec48c229cca913016`):

- `docs/OVERVIEW.md` (387 lines) is duplicated verbatim as the first 387
  lines of `docs/WIDGET-CATALOG.md` (666 lines).
- Both are unpinned: no revision metadata, no claim classification.
- `docs/fable-5-codebase-survey.md` pins itself to 2026-06-10 at
  `0.27.9-alpha` — a research artifact, not a current guide.
- `docs/opus-4-8-survey.md` is a pasted research-session transcript — a
  research artifact, not a current guide.
- `docs/fable-5-external-review-ledger.md` declares itself non-authoritative
  ("It is not authority.") — audit intake.

Plan:

1. `docs/guide/overview.md` supersedes `docs/OVERVIEW.md`.
2. `docs/guide/widget-catalog.md` plus
   `docs/guide/tabular-and-hierarchical-views.md` supersede
   `docs/WIDGET-CATALOG.md`; the tabular/hierarchical material is extracted
   into its own guide.
3. No blind migration: legacy prose is source material only; every reused
   claim is independently reverified and cited under §7 before it enters a
   canonical guide.
4. Legacy files remain in place, registered as `legacy` in the index, until
   their superseding guides are written and verified; their retirement
   (deletion or archival) is a separate owner-ordered unit. External pointers
   to them are updated in that unit, not before.
5. The surveys and review ledger served as research and audit intake.

On 2026-11-21, the top-level overview and widget catalog were retired after a
historical claim audit accounted for their useful claims. The surveys and review
ledger were also retired. The original audit record is retained privately; the
[guide index](../guide/index.md) lists the remaining legacy material.

---

# 11. Adoption Sequence

1. Reconcile this SPEC; create `docs/guide/index.md`.
2. `overview.md`, `runtime-and-frame-lifecycle.md` — current architecture
   and the actual frame/update/presentation lifecycle.
3. `rendering-and-compositor.md`, `text-and-typography.md`,
   `theming-and-density.md`.
4. `layout-scrolling-and-geometry.md`, `input-events-focus-and-actions.md`,
   `data-and-update-patterns.md`, `tabular-and-hierarchical-views.md`.
5. `getting-started.md` and complete runnable examples; `examples-index.md`.
6. `widget-catalog.md` from live public modules, in coherent families.
7. `plot-and-market-detail.md` — only after the currently dirty
   market-detail unit is settled.
8. `agent-and-remote-control.md` — agent server, capability profiles,
   bounded querying, fused input.
9. `generated/api-quick-reference.md` and the example inventory,
   mechanically.
10. Adversarial audit: every major claim classified, cited, and checked
    against its governing SPEC and implementation (`audits/`).
11. Final integration pass; duplication removed; `index.md` updated once.

One writer owns the active documentation unit and its index rows. Parallel
writers are allowed only in separate worktrees, on disjoint guide files,
with one integrator owning `index.md`.

---

# 12. Ownership

- JC is sole owner and final authority; SPEC authorship is attributed to JC.
- Documentation work follows the maintainer's internal development rules and
  the repository's governing project authority.
- Generated documents are produced mechanically; the producing command is
  recorded in the file (§6).
- Tasks that change a public API carry the affected-guide update step
  (§9.5).

---

# 13. Invariants

**INV-309-0:** The union of `widget-catalog.md`,
`tabular-and-hierarchical-views.md`, and `plot-and-market-detail.md` must
cover every public widget module in `src/widgets/mod.rs` at the catalog's
verified revision. A public widget module absent from all of them means the
catalog is incomplete.

**INV-309-1:** Examples advertised as runnable usage must compile against their
stated public API and target. Exact reference signatures, compile-failure
examples and normative design fixtures are classified under section 17.3;
none may be misrepresented as an executed consumer program.

**INV-309-2:** Root `CHANGELOG.md` is updated with every commit that changes
behavior. Documentation-only commits are exempt.

**INV-309-3:** The canonical guide corpus is Markdown, with no HTML or generated
sites. Developers and agents can read the same source directly.

**INV-309-4:** Every document under `docs/guide/` carries the §6 metadata
block with an exact 40-character revision.

**INV-309-5:** Material claims carry the two-axis classification of §7; the
axes are never collapsed.

**INV-309-6:** Authority/implementation disagreements are recorded as
`contradictory` with both citations; prose never harmonizes them.

**INV-309-7:** `index.md` is the sole registry: every file under
`docs/guide/` has exactly one registry row, and no competing manifest
exists.

**INV-309-8:** Generated documents record their exact source revision and
generation method; they carry no authority beyond that revision.

---

# 14. Forbidden Behaviors

**FORBID-309-0:** No rustdoc HTML output as the primary guide corpus.
Rustdoc owns item-level API documentation beside the code (§2.5); the flat
markdown corpus is the primary connective documentation.

**FORBID-309-1:** No documentation that requires a build step to read. Docs
are plain text files in the repo.

**FORBID-309-2:** No "see X for details" deferral of critical information;
the current document must be self-sufficient for the reader's immediate
need. Cross-references are fine for depth.

**FORBID-309-3:** No document under `docs/guide/` without the §6 metadata
block.

**FORBID-309-4:** No silent advancement of a document's `halcyon-revision`.

**FORBID-309-5:** No draft linked as canonical reading from `index.md`.

**FORBID-309-6:** No blind migration of legacy prose into canonical guides.

**FORBID-309-7:** No collapse of the authority and implementation axes into
one status.

**FORBID-309-8:** No implementation claims inferred from SPECs, filenames,
comments, examples, or external surveys.

---

# 15. Consistency Matrix (SPEC-HAL-002A)

| Pillar | Status |
|--------|--------|
| A — Retained-Mode Ownership | N/A — documentation, not code |
| B — Phase Separation | N/A |
| C — ID-based Identity | N/A |
| D — Pure Data | N/A |
| E — GPU-First | N/A |
| F — Sovereignty | N/A |

No permanent invariants affected. This SPEC governs documentation
infrastructure only. It is not a constitutional amendment: SPEC-HAL-002A
applies to changes to SPEC-HAL-002, which this SPEC does not touch.

---

# 16. Amendment Log

**2026-07-24 — Reconciliation and adoption** (owner decision, JC).
Reconciled the original Draft against live repository state at revision
`68216f25e43b532dbbd3cddec48c229cca913016`, halcyon `0.189.2-beta`:

- corrected the SPEC directory casing `docs/SPECs/` → `docs/specs/`;
- replaced the UPPERCASE flat guide inventory with the §3
  lowercase-with-hyphens structure;
- amended the absolute flat-directory rule: canonical guides stay flat,
  `generated/`, `audits/`, and `drafts/` are physically separated
  subdirectories;
- removed stale inventory claims (`docs/roadmap.md`, `docs/CHANGELOG.md`,
  widget/SPEC counts) and the stale `grip:symbols` tooling reference
  (superseded by the current internal verification workflow);
- replaced the stale actor-specific ownership table and corrected author
  attribution to JC;
- added: authority model (§2), document classes (§4), index contract (§5),
  metadata contract (§6), two-axis claim classification and citation forms
  (§7), revision discipline (§8), legacy replacement plan (§10), adoption
  sequence (§11), ownership (§12); extended invariants (INV-309-4…8) and
  forbidden behaviors (FORBID-309-3…8).

Status: Draft → Adopted. The guide corpus itself is under construction per
§11; per-document state is recorded in the `docs/guide/index.md` registry.

**2026-08-24 — Development authority consolidation (owner decision, JC).**
Updated §12 to identify one implementing-agent operating authority after
retiring the duplicate internal instruction file.

**2026-08-27 — Work Doctrine operational alignment (owner decision, JC).**
Classified internal development rules outside the guide classes, removed retired
role-file references, and aligned documentation ownership with the project entry.


**2026-11-23 — Public framework scope.**
Added §7.1 under the maintainer's documentation-cleanup mandate. Public contracts
must explain framework behavior independently of private consumers and execution
history. Exact API names, adopted requirements, original conformance obligations
and qualified evidence remain preserved. Historical packet retirement requires
complete integration of any incorporated normative scope.

**2026-12-03 - Human-first API and documentation direction.**
Under the maintainer's developer-experience mandate, replaced the AI-primary
audience declaration with direct human usability while preserving the same
precise, searchable, revision-pinned corpus for tools. Added section 17 and
qualified the runnable-example rule to distinguish consumer programs from
explicit normative API declarations. HAL-406 remains the design/quality owner;
this SPEC retains documentation-system authority.

# 17. Human-first documentation and consumer qualification

**Status: Binding scoped addition; public guide rewriting and runtime
qualification are not claimed by this amendment.**

This section makes the human-first direction operational. It preserves the
existing authority hierarchy, document classes, flat guide structure, metadata,
single index, claim classification and exact source/release distinctions.

## 17.1 Reader contract

An experienced Rust developer must be able to start with a concrete task,
identify the ordinary public API, understand its ownership and lifetime, run
the complete supported example and make a small meaningful change without
reading private work doctrine, prior conversations or framework internals.

The same documentation remains useful to agents because its types, semantics,
sources and examples are precise. Human usability is not obtained by removing
technical facts, hiding failure handling or replacing reference material with
marketing prose.

Explain what the developer owns and what the engine owns before introducing
internal machinery. A view struct containing WidgetHandles identifies
tree-owned mounts; it does not contain Widget references. Explain that fact
where the view struct first appears. Do not require the reader to infer it
from the word "handle" or an isolated update closure.

A beginner path may assume ordinary Rust competence and explain Halcyon's
specific model. It must not repeatedly teach language basics while leaving
framework lifecycle or effects unexplained.

## 17.2 Task progression and complete context

Maintain the existing guide index as the sole navigation/registry owner.
Reader paths lead from tasks to the appropriate guide, rustdoc and actual
example. They do not become a second compulsory curriculum or require all
SPECs as prerequisite reading.

The following progression supplies the minimal connected explanation for the
DX program. Update existing topics rather than create parallel ones:

| Developer task | Required connected explanation |
| --- | --- |
| Start an application | Exact dependency/source version, imports, entry point, configuration, target command and visible result. |
| Add one interaction | Where the control emits intent, where application state changes and how the current retained output updates. |
| Read a view struct | Ownership of model, composition object, tree-owned Widgets and stored identities; why the fields exist. |
| Extract a reusable part | Complete component module, host integration, explicit inputs/outputs and layout responsibility. |
| Mount two instances | Instance-local state/binding scope and explicit shared model ownership. |
| Add/remove a dynamic part | Lawful structural boundary, candidate failure cleanup, retirement and stale work disposition. |
| Consume asynchronous data | Owned ingress, bounded processing, request/subject/revision checks, cancellation and narrow invalidation. |
| Use Screens/modals/windows | Actual lifecycle and update behavior, navigation/domain ownership, supported MWA surface and stated limits. |
| Diagnose an error | A realistic failure, its typed outcome, cause and lawful handling; distinguish stale work from an integration defect. |

Every step must name the actual context/phase the code runs in. A function
body that cannot be placed in an application without guessing its owner is
not a complete learning example.

Complete context does not require copying a whole application into every
reference page. Keep one canonical runnable source for a given example.
A guide may show a focused excerpt when it identifies the exact complete
source and explains the immediate owner/lifetime/effect context locally.
The critical path must not depend on omitted setup, private helper code or
invented APIs.

Small examples and the Scientific Research Workbench's relevant intersections
use the same ownership model. Introductory material does not hide a second
architecture that becomes mandatory once a user adds another component.

New general DX examples use neutral application domains, such as a sample
counter, a document editor or a scientific dataset inspector. Existing
domain-specific demonstrations retain their actual capabilities; they are
not silently deleted or recast as generic proof.

## 17.3 Code and availability classification

This section qualifies section 9.2 and INV-309-1. Code has an explicit purpose:

| Code form | Obligation |
| --- | --- |
| Runnable consumer program/module | Complete source, real imports/dependencies and exact target/version; compilation is verified before it is advertised as runnable. |
| Focused usage excerpt | Exact reference to the complete verified consumer source; local explanation of necessary owner, inputs, effects and failure handling. |
| API declaration/reference signature | Exact item and containing type/module are identified; it is not misrepresented as a standalone program. |
| Compile-failure example | The intended rejected operation and actual compiler check are identified; it is not a working usage recipe. |
| Normative design declaration/fixture | Explicitly states proposed/adopted design and implementation status; it is not a claim that the current crate exports or runs it. |

An adopted SPEC may define an API before implementation. Its design fixture
must be coherent and complete for its stated scope; it must not be pasted
into a current usage guide as though adoption made it executable.

Before promotion to supported usage, qualify that fixture against the actual
implemented public surface. Record compilation separately from runtime,
input, layout/paint, platform and physical-presentation evidence. A successful
small prototype proves only its stated property, not the complete framework
integration.

Do not mark incomplete usage code ignored merely to obtain a green docs run.
Do not place future API in a released-crate tutorial without an explicit
availability boundary. Unsupported native/browser/multi-window steps must be
identified at the step where a developer would otherwise rely on them.

The exact owning SPEC decides runtime failure policy. Documentation must not
rewrite intentional signal drops into errors, recoverable retirement into
panic, or queued acceptance into completed execution for narrative convenience.

## 17.4 Item documentation and discoverability

Rustdoc remains the item-level owner. For new or changed APIs, document the
applicable contract facts from HAL-406 section 12: purpose, identity/ownership,
lawful context, results/errors, partial effects, invalidation and material
costs. Explain why an unusual signature exists rather than repeating its
tokens in prose.

Public imports and reexports must be shown as used by an external crate.
Reference material may present the signature first; task-oriented learning
material begins with the task and the complete flow. Preserve exact type and
method names and link between the two without maintaining competing examples.

Document whether a returned value means an effect occurred, an intent was
accepted, a value was unchanged, or an earlier message was dropped. Explain
what cloning or dropping a handle does. State any deliberate separation
between current mount, request relevance and window/domain eligibility.

Error examples demonstrate actual typed handling. Do not normalize
unwrap/expect as the policy for expected dynamic retirement. When an example
asserts a fixed-lifetime invariant, identify that invariant and explain why
a dynamic consumer handles it differently.

No generic API reference can conceal an essential operation-specific rule.
Composite editor access, sealed structural roles, action target admission and
single-surface binding each link to and summarize their actual supported seam.

## 17.5 Qualification from the consumer's position

Use the paired minimal and relevant SRW witnesses of HAL-406 and the technical
SPEC governing the change. Qualification begins at public entry points.
A package/source checkout, exact features and target are stated; unpublished
private context must not be needed to reproduce a public usage claim.

For an affected workflow, record:

1. The developer's task and the documentation entry point used.
2. The public source/example and exact API version.
3. The concepts and steps needed from start to observable result.
4. Any missing definition, private-source detour, misleading error or
   unsupported step actually encountered.
5. The evidence for normal use and the relevant failure/lifetime path.

A human usability review is described as human only when a human performed
it. An agent check can establish compilation, link correctness or a documented
workflow attempt, but cannot stand in for observed human comprehension.
Do not invent completion times, participant counts or satisfaction scores.

A first success that cannot be extended to a second independent component is
insufficient. Equally, a sophisticated stress demonstration does not excuse a
minimal example that requires internal knowledge or unexplained scaffolding.

Mechanical checks should cover the real risk: exported example compilation,
broken source/API links, required metadata and a negative type/lifetime case
when it is part of the contract. Runtime checks exercise actual visible or
interaction behavior when claimed. Do not require a full renderer suite for
a prose-only correction or count tests unrelated to the changed claim.

## 17.6 Completion and current migration boundary

A public API improvement is complete only with its affected rustdoc, connected
guide/example path, compatibility explanation and actual qualification under
the owning technical SPEC. A new SPEC, complete-looking snippet or successful
build alone does not establish developer usability.

This amendment changes the governing documentation contract. It does not
declare the existing guide corpus fully rewritten, current or human-qualified.
Retain existing pins and the guide index's actual records until each affected
guide is reviewed against its supported source/release.

The HAL-407 through HAL-410 design programs remain normative fixtures pending
implementation. They must not be advertised as current published-crate usage.
The retained child-window attachment gap recorded in HAL-410 remains visible;
scene-only child output is not a substitute for a promised retained UI path.

No second documentation authority, separate AI-only API manual, new publication
pipeline, Website change or implicit release is created by this amendment.
