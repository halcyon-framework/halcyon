---
doc-id: halcyon-guide-index
class: first-class
authority: explanatory-non-binding
halcyon-revision: 6c4872ede0155f58d8d5090e35f097640e52efc4
verified-at: 2026-12-10
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-309
  - SPEC-HAL-427
---

# Halcyon Documentation Index

Learning the API? Start with [your first window](getting-started.md#current-source-your-first-native-application).
Evaluating the framework? [Try a design review](design-rationale.md#would-this-fit-my-application).
Already have a question? [Look it up in the FAQ](faq.md#questions-that-come-up-when-building-a-real-screen).

Designing or reviewing a desktop screen? Use the current advisory
[Design Rules](../DESIGN-RULES.md). The governing SPECs retain their authority.

Looking for a particular control? [Find a widget by task](widget-catalog.md#find-a-type-by-task)
or [follow a value from editing to commit](widget-catalog.md#which-value-should-i-read).

## Learn by building

Use the native `0.298.0-beta` source checkout with default features. Start
with the counter, then use the same View API for a
[three-step review](application-structure.md#keep-one-screen-while-the-user-moves-through-steps).
Build both in the separate `halcyon-counter` project inside the checkout.
For components, try [two mounted views](../../examples/independent_views.rs).
For ordinary text input introduced in the `0.300.0-beta` source checkout, use
[the editable View form](data-and-update-patterns.md#what-about-a-field-the-user-edits).
For the optional `0.301.0-beta` shared calculation, follow
[the summary and TODO footer](data-and-update-patterns.md#share-a-computed-presentation-value).
The explicit local-command editor remains the lower-level alternative for
custom fields and transactions. The counter/review evidence below retains
its earlier source scope.

On 2026-12-28 at `4d81d69586ac587a6b1146673e68d9837a30dc71`, the separate
public counter and required review passed native compile checks and two
state tests each with default features on macOS arm64 (`aarch64-apple-darwin`).
The increment-by-two consumer also checked and passed both tests. These
results cover compilation and application state. Window walkthroughs remain manual.

The earlier retained Screen default was checked with the app lifecycle tests, the
three local-command examples and the standalone review on 2026-12-27.
The prior independent-readout and required-editor qualification used
`0.295.0-beta` at `b89282527d6e1fb2b08db102faef20e94c794725`.
The earlier **First window** through **Concurrent work** qualification used `0.294.0-beta` at
`4955837d47253a2ebac715e2bb4bb9e92e5e5546`.

| Level | Try this | Check your understanding |
| --- | --- | --- |
| First window | [Build the counter](getting-started.md#current-source-your-first-native-application) and [change its increment](getting-started.md#make-one-change-then-continue) | How can you check the new increment and overflow without opening a window? |
| Interaction | [Read a View source](data-and-update-patterns.md#where-does-a-label-source-get-its-value), then [order commands and settle an edit](local-commands.md) | When does a source run, and which work can an equal write avoid? |
| Forms | [Edit a Message with View](data-and-update-patterns.md#what-about-a-field-the-user-edits), then [attach custom field feedback](data-and-update-patterns.md#current-source-show-validation-beside-a-retained-field) | Which draft does Submit receive, and what stays unchanged after Clear or a refused display update? |
| Shared calculations | [Reuse one summary](data-and-update-patterns.md#share-a-computed-presentation-value) across text and progress | Which inputs belong in the key, and why must recovery still perform a checked write? |
| Application structure | [Add a three-step review](application-structure.md#keep-one-screen-while-the-user-moves-through-steps) with `View::required` | Which controls stay mounted when you change pages? |
| Editable review | [Review and reserve a shipment](application-structure.md#review-and-reserve-a-shipment) | Which action asks for a new reservation? |
| Concurrent work | [Process late results](background-jobs.md) and [refresh a declarative readout](background-jobs.md#update-a-declarative-readout) | Which ticket may enter application state before a View reads it? |
| Reusable components | [Extract a two-label readout](data-and-update-patterns.md#extract-a-reusable-readout) | When is it safe to record a revision as displayed? |
| Layout | [Resize a workspace](layout-scrolling-and-geometry.md#keep-an-inspector-usable-in-a-small-window) | Which divider position should survive a canceled drag? |
| Data views | [Sort tasks and extend a tree](tabular-and-hierarchical-views.md#find-the-same-record-after-a-sort) | Can you find the original record when its row number changes? |
| Advanced editing | [Switch documents](document-workspace.md) and [edit data in two windows](multi-window-editors.md) | Where does the last edit go when two views change at once? |
| GPU integration | [Compose two objects with shared depth](shared-depth-viewport.md) | What work changes when only the camera moves? |
| Rendering and input | [Test a hit without a window](shared-depth-viewport.md#prove-the-timing-without-a-window) | Is a hit still valid between requesting and preparing a new frame? |

[Examples by source file](examples-index.md#current-source-views-and-checked-commands)
lists the commands for the native path. The other dated exercises keep
their `0.292.0-beta` source revision `29388647dd6dc9e5bbea177c94b09425194b16c4`.
Earlier walkthroughs such as Experiment Editors retain their own
verification dates. For the separately verified
`0.280.0-beta` package, start with the
[registry instructions](getting-started.md#published-package-native-and-web).

## Go deeper by following one question

| Question | Follow the evidence |
| --- | --- |
| What lives between frames? | [Recipe, widget, handle and scene](runtime-and-frame-lifecycle.md#what-survives-a-click) |
| What belongs to the application, the screen and the ViewModel? | [Two reviews of one shipment](application-structure.md#where-does-the-application-live) |
| When do I need messages, signals or just a setter? | [Two counters](data-and-update-patterns.md#do-i-need-a-message-enum-or-a-signal-for-every-change) and [the cost of an equal write](data-and-update-patterns.md#is-an-equal-write-free) |
| Can an operation fail and settlement still complete? | [Reject a reservation](local-commands.md#what-if-the-reducer-cannot-finish) |
| Does each cell need to subscribe? | [A hundred thousand rows](tabular-and-hierarchical-views.md#what-if-one-cell-changes-in-a-hundred-thousand-rows) and [a shared timeline](tabular-and-hierarchical-views.md#can-two-views-scroll-together-without-sharing-widgets) |
| Who styles a toolbar button? | [Change the material policy](theming-and-density.md#where-does-sdf-fit) |
| Why does a letter have a colored edge? | [Inspect glyph coverage and icon geometry](text-and-typography.md#where-do-the-pixels-of-a-letter-come-from) |
| Which object gets the gesture over 3D? | [Trace the UI route and the ray](input-events-focus-and-actions.md#who-gets-a-click-over-a-3d-viewport) |
| Where do Device, Queue, buffers and textures fit? | [Read one draw](rendering-and-compositor.md#read-a-gpu-trace-in-terms-of-one-triangle), then [test a custom renderer without a window](custom-render-pass.md) |
| What does the frame rate tell me? | [Measure a viewport and estimate texture memory](diagnosing-a-frame.md) |

These questions use checkout `b6945ecbf40837cd08723d8a7588f087657851c2`
(`0.292.0-beta`). [Examples by comparison](examples-index.md#compare-two-implementations)
lists the sources. The GPU test and cadence exercise name their extra
features. Desktop walkthroughs remain manual unless a page identifies
a specific automated check.

### When something goes wrong

| Symptom | First check |
| --- | --- |
| A label shows the wrong count | [Follow one widget update](inspector.md) with the optional `inspector` feature on the current checkout. |
| A command appears to run twice | Compare [delivery and projection retry](local-commands.md#trace-a-failed-projection). |
| The last edit lands in the next document | Inspect [the order of form and tab processing](document-workspace.md#process-the-old-editor-before-switching). |
| A filter discards a draft | Distinguish [hidden and deleted rows](tabular-and-hierarchical-views.md#follow-a-sort-and-an-edit). |
| A theme change seems to do nothing | Check [pending selections and live publication](theming-and-density.md#change-a-running-applications-theme). |
| A result appears only after the mouse moves | Inspect [the wake after draining a batch](background-jobs.md#bound-work-without-losing-a-wake). |
| A click selects the previous position of an object | Check [the committed target and the hit's association](shared-depth-viewport.md#query-the-frame-that-actually-prepared). |

For item-level API details, run `cargo doc --locked --no-deps -p halcyon-rs --open`
in the checkout. The guides explain when to use each operation. Rustdoc
gives you its exact signature, return values and error conditions.

## About these guides

This file is the sole canonical entry point for `docs/guide/`
(SPEC-HAL-309 §5, INV-309-7). No other manifest or table of contents may
duplicate this registry. Everything under `docs/guide/` explains
and connects sources. The guides carry no authority to define architecture
or settle contradictions.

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

- Each first-class guide begins with the SPEC-HAL-309 §6 metadata block. Its
  `halcyon-revision` identifies the original verification scope. Where a
  chapter carries several dates, use the revision named beside the exercise
  and in the registry below.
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
  begins with the native checkout counter, a separate Cargo
  application, weak command emission and checked retained output. Continue with
  [ordered commands, independent counters and editor settlement](local-commands.md). The [published-package recipe](getting-started.md#published-package-native-and-web)
  uses exactly published 0.280.0-beta with the same typed construction and
  checked projection, qualified separately for native and Web.
- **Update a mounted control in current source.** [Typed widget access](data-and-update-patterns.md#current-source-update-a-mounted-widget)
  shows checked Label and TextField updates, scoped effects and dynamic target
  retirement using the complete Hello World counter and retained editors.
- **Show a validation error beside an input.** [Current-source form field](data-and-update-patterns.md#current-source-show-validation-beside-a-retained-field)
  uses a complete standalone example with wrapping help and checked feedback
  for the title at Save. The input stays mounted while you revise it.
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
source pins from 2026-11-22. The native learning path records its own
source revision. [Getting started](getting-started.md#source-contract-and-qualification-scope)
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
browser conditions. The FAQ now points to the 0.280.0-beta starter.
The newer source exercises keep the earlier runtime claims separate.

The other rows record freshness at their own historical verification,
not a guarantee of current implementation coverage. The 2026-07-24 review
used `b3be05fc`, and the two market-detail-adjacent guides recorded four
uncommitted files in their provenance. Those historical pins require
reverification before supporting current implementation claims.

## Document Registry

Use the source checkout in [Learn by building](#learn-by-building) for the
first exercises. The [question paths](#go-deeper-by-following-one-question)
and headless test use a separate pin. The source tree has since
advanced. The `stale` marker records that revision difference. The checks in each row apply to its named scope.

| Path | Class | Freshness at verification | Verified revision | Verified at | Governing SPECs | Purpose |
|------|-------|---------------------------|-------------------|-------------|-----------------|---------|
| [local-commands.md](local-commands.md) | first-class | `0.301.0-beta` source connection for explicit memoization and checked recovery. `0.300.0-beta` editable View source and mounted-owner qualification. View source, excerpt and link review with reused HAL-427 owner and Inspector evidence. Earlier `0.296.0-beta` examples and routed owner tests checked with the retained Screen default. Earlier independent readout, required editor and checked projection evidence retained | `0.301.0-beta` at `532b8611a449e2be3d939dd89dcb263409c63211` (shared summaries), `0.300.0-beta` source checkout (editable forms), `f8d64fbfb774ea5434137f65146556d3c946545f` (View source review), `4d81d69586ac587a6b1146673e68d9837a30dc71` (HAL-427 qualification), `0.296.0-beta` source checkout, `b89282527d6e1fb2b08db102faef20e94c794725` (0.295 readout and editor), `ca6fa32e51f9cd53891c41c1d9ccb6d1631d3721` (0.293 checked projection), `b6945ecbf40837cd08723d8a7588f087657851c2` (failure cases), `29388647dd6dc9e5bbea177c94b09425194b16c4` | 2026-12-29 (shared summaries and editable forms), 2026-12-28 (View source and links), 2026-12-27 (retained default, readout and prior projection cases), 2026-12-26 | SPEC-HAL-407/409/410/425F/427 | Command order, receipts, checked writes and projection-only recovery |
| [document-workspace.md](document-workspace.md) | first-class | `stale` · Native example compiled, workspace and replacement tests passed | `29388647dd6dc9e5bbea177c94b09425194b16c4` | 2026-12-26 | SPEC-HAL-407/408/409/410/420 | Edit a record, switch its view and close or reopen its document |
| [background-jobs.md](background-jobs.md) | first-class | `0.301.0-beta` source connection for explicit memoization and checked recovery. View source, excerpt and link review with reused HAL-427 owner and Inspector evidence. Earlier `0.293.0-beta` input-repair exercise. Earlier `0.292.0-beta` native compile, model and worker evidence retained | `0.301.0-beta` at `532b8611a449e2be3d939dd89dcb263409c63211` (memoization handoff), `f8d64fbfb774ea5434137f65146556d3c946545f` (View source review), `4d81d69586ac587a6b1146673e68d9837a30dc71` (HAL-427 qualification), `4ce67389b61b3cf04b0a1d1ab8ee04b458117c5f` (input repair), `29388647dd6dc9e5bbea177c94b09425194b16c4` (earlier example) | 2026-12-29 (memoization handoff), 2026-12-28 (View source and links), 2026-12-27 (input repair), 2026-12-26 (earlier example) | SPEC-HAL-407/409/410/411/427 | Check late results, release capacity and wake the UI |
| [shared-depth-viewport.md](shared-depth-viewport.md) | first-class | `stale` · Native example compiled, headless GPU and association tests passed | `29388647dd6dc9e5bbea177c94b09425194b16c4` | 2026-12-26 | SPEC-HAL-266A/295A/357 | Move an embedded plane and query the committed target |
| [custom-render-pass.md](custom-render-pass.md) | first-class | `stale` · Native headless test and green variant passed | `b6945ecbf40837cd08723d8a7588f087657851c2` | 2026-12-27 | SPEC-HAL-040/263A/266A/295A/355 | Record a triangle, check two Image pixels and verify registration lifetime |
| [inspector.md](inspector.md) | first-class | `0.297.0-beta` native builds, typed watches, routed input and offscreen GPU readback. Desktop walkthrough manual. | `f04af7f3f550f0f93dc31d3978cb20e5d761dec9` | 2026-12-27 | SPEC-HAL-328/354/407/425F/426 | Follow one retained widget update and check the compiled feature boundary |
| [diagnosing-a-frame.md](diagnosing-a-frame.md) | first-class | `stale` · Audited Showcase compiled, readout and atlas checks passed | `b6945ecbf40837cd08723d8a7588f087657851c2` | 2026-12-27 | SPEC-HAL-029/040/042/066/266A/295A/354/355/357/360 | Distinguish cadence from timing and model texture memory |
| `index.md` | first-class | `stale` · New reader questions and both native rendering labs. Native exercises and historical registry paths | `b6945ecbf40837cd08723d8a7588f087657851c2` (question paths), `29388647dd6dc9e5bbea177c94b09425194b16c4` (learning path), `6c4872ede0155f58d8d5090e35f097640e52efc4` (published starter), `0a633294d43dbc8ccc9df9c7bda3baf1dc600357` (original index) | 2026-12-27 (question paths), 2026-12-26 (learning path), 2026-12-10 (published starter and SplitPane preferences paths), 2026-12-09 (current-source path), 2026-11-29 (historical registry path), 2026-11-22 (original index) | SPEC-HAL-002, SPEC-HAL-309 | Starting points by task, troubleshooting and canonical registry |
| `overview.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-001/002/003/018/042/354 | Architecture at a glance |
| `design-rationale.md` | first-class | `stale` · Continuity and trade-offs with linked experiments. rationale verified against governing sources; no full implementation requalification | `b6945ecbf40837cd08723d8a7588f087657851c2` (application fit), `51beb5c3e5a1c86b3cc7b75e1c94cb4b4c9f6c71` | 2026-12-27 (application fit), 2026-11-24 | SPEC-HAL-000/001/002/002A/010/018/087/154/189/266A/295/295A/309/354/407/408/409/410/425F, SPEC-PM-000/001/027 | Original goals, design rationale, Constitution, extension boundaries, engineering lessons, and trade-offs |
| `getting-started.md` | first-class | `0.298.0-beta` public counter/review consumer and increment-by-two checks, 2/2 tests each. Earlier `0.296.0-beta` checkout counter checked with the retained Screen default. Earlier routed counter, published typed starter and historical scopes retained | `4d81d69586ac587a6b1146673e68d9837a30dc71` (counter/review public consumer), `0.296.0-beta` source checkout, `29388647dd6dc9e5bbea177c94b09425194b16c4` (0.292 source), `6c4872ede0155f58d8d5090e35f097640e52efc4` (published 0.280.0-beta), `f575c417d5898663a3dee9a4c16c23c5ba872501` (historical source recipe), `d89987d5e6547d90bd27696e40a4e2678e0f9112` (earlier native consumer), `eec0b3045b653195d3b9d43c761d2b3170fe8dc9` (historical runtime), `85202ba1d138eca028c3ecdb363799c27cdceaeb` (historical registry scope) | 2026-12-28 (counter/review and exercise), 2026-12-27 (retained default), 2026-12-26 (source command recipe), 2026-12-10 (published starter), 2026-12-09 (source recipe), 2026-12-04 (earlier consumer), 2026-11-22, 2026-11-24 and 2026-11-29 (historical scopes) | SPEC-HAL-002/011/018/309/398/400/406/407/408/409/410/425F/427 | Published native/Web application with natural Regular controls, typed mount and checked counter projection, alongside the source counter and dated evidence |
| `application-structure.md` | first-class | `0.298.0-beta` public counter/review consumer and increment-by-two checks, 2/2 tests each. Earlier `0.296.0-beta` standalone review excerpt and state test. Earlier lifetime, two-page and routed review evidence retained | `4d81d69586ac587a6b1146673e68d9837a30dc71` (counter/review public consumer), `0.296.0-beta` source checkout, `b6945ecbf40837cd08723d8a7588f087657851c2` (application roles), `29388647dd6dc9e5bbea177c94b09425194b16c4` (review), `eba89b4fa9013a51998b9c4ea2ad0077920a5272` (retained inspector); `4fa7be0b28ab6784e0bbcfe09456e909e7ddbbbd` (settled preferences/TODO); `370be7a969f43e377a82290928e7fe1bfa9f6957` (split panes); `978b3d442a5619b5fb3a8e94a6b24878dae70eb8` (editor replacement); `85202ba1d138eca028c3ecdb363799c27cdceaeb` (historical registry scope) | 2026-12-28 (counter/review and exercise), 2026-12-27 (retained review and application roles), 2026-12-26 (review), 2026-12-10 (retained inspector and settled preferences/TODO); 2026-12-07 (split panes); 2026-12-09 (editor replacement); 2026-11-29 (registry) | SPEC-HAL-002/018/154/260A/267/309/353/354/406/407/408/409/410/414/425F/427 | Steps within one screen, retained inspectors, split panes, editor replacement, provider order and shared entry points |
| `multi-window-editors.md` | first-class | checked retained text verified separately from native window lifecycle | `3b3af11f4ccee84d1b92a55609d9801162b5c64d` (checked text projection), `5f0c51ec7e4f1b13c97dfc5b46e67687e9cac0b7` (adopted window contract base) | 2026-12-09 (text projection), 2026-12-05 (retained-window scope) | SPEC-HAL-002/020/087/101/148/151/154/161/162/163/207/248/309/328/354/406/407/408/409/410/411 | Native Experiment Editors, shared committed data and local retained drafts/lifecycle |
| `faq.md` | first-class | `stale` · Source guidance and 0.280 registry route. Earlier evidence retained | `b6945ecbf40837cd08723d8a7588f087657851c2` (application and rendering questions), `6c4872ede0155f58d8d5090e35f097640e52efc4` (published starter), `0a633294d43dbc8ccc9df9c7bda3baf1dc600357` | 2026-12-27 (application and rendering questions), 2026-12-10 (published starter), 2026-11-22, 2026-11-24 and 2026-11-29 (registry guidance) | SPEC-HAL-002, SPEC-HAL-002A, SPEC-HAL-309; additional topic sources cited in FAQ | Common questions, project history, design rationale, founder and AI workflow, participation, sponsorship, licensing, security reporting, limitations and verification boundaries |
| `runtime-and-frame-lifecycle.md` | first-class | `0.296.0-beta` retained Screen construction and explicit rebuild checked. Earlier routed click, same-type replacement and frame evidence retained | `0.296.0-beta` source checkout, `b6945ecbf40837cd08723d8a7588f087657851c2` (mount lifetime), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-12-27 (retained default and mount lifetime), 2026-07-24 | SPEC-HAL-001/002/018/026/030/042/043/083/354/407/408/410/425F | App/Screen/WidgetTree; update, rebuild, layout, scene, render, presentation boundaries |
| `rendering-and-compositor.md` | first-class | `stale` · GPU vocabulary, preparation and shader handoff checked. Earlier evidence retained | `b6945ecbf40837cd08723d8a7588f087657851c2` (offscreen rendering), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-12-27 (offscreen rendering), 2026-07-24 | SPEC-HAL-002/005/027/028/030/040/263A/266A/295A/354/355/357 | Scene-to-GPU path, compositor boundary, render graph |
| `layout-scrolling-and-geometry.md` | first-class | `stale` · Native split example compiled and constrained layout tests passed, earlier geometry reference retained | `29388647dd6dc9e5bbea177c94b09425194b16c4` (split exercise), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-12-26 (split exercise), 2026-07-24 | SPEC-HAL-002/008/024/026/267/408 | Size nested panes, distinguish preview from preference and check scrolling |
| `input-events-focus-and-actions.md` | first-class | `stale` · Showcase selector, capture, wheel and cancellation tests. Earlier evidence retained | `b6945ecbf40837cd08723d8a7588f087657851c2` (3D gestures), §§1–8: `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`; §9: `15040b309cbcb425f970e3e440e88c08362bbdfd` | 2026-12-27 (3D gestures), §§1–8: 2026-07-24; §9: 2026-10-21 | SPEC-HAL-002/009/020/024/033/112/128/151/176/266A/355/356/357 | Event routing, focus/capture, actions, input fusion; separately verified native-contact continuation |
| `text-and-typography.md` | first-class | `stale` · Current startup source review and offline native consumer compile. Atlas, SVG and scene checks passed, gallery completeness test failed. Earlier API review and native checks retained | `25ba9957fabb50f4fabe0b8d05c9cf370786db2b` (startup source review), `b6945ecbf40837cd08723d8a7588f087657851c2` (glyph and icon exercises), `55494f082ce85c31d2f002aab3f0e6feb53b62d7` | 2026-12-29 (startup source review), 2026-12-27 (glyph and icon exercises), 2026-12-05 | SPEC-HAL-002/018/029/047/048/049/051/065/066/085A/265/309/354/360/406/408/410/424 | Complete typography and startup-error programs, font admission/resolution, shaping and text realization. [C19](audits/contradictions.md#c19-appstartuperror) records the startup enum discrepancy |
| `theming-and-density.md` | first-class | `stale` · Live-theme source/link review with reused nine-test graphite proof. Button demo built, explicit SDF edit checked and toolbar tests passed. Earlier API review and native checks retained | `8b14b7b082c7388b100d817e428c66f71a39a696` (live-theme source review), `76c55cb6a315c1ef6f6007f0320d9720e7474858` (live-theme tests), `b6945ecbf40837cd08723d8a7588f087657851c2` (toolbar appearance), `870160ac68c2703bd0c02f254fab45886714de79` | 2026-12-29 (live-theme source review), 2026-12-28 (reused live-theme tests), 2026-12-27 (toolbar appearance), 2026-12-05 | SPEC-HAL-002/011/012/018/309/405/406/408/410/420/425E | Startup, explicit and System choices, retained live-theme publication, density and appearance authority |
| `data-and-update-patterns.md` | first-class | `0.301.0-beta` keyed summary and TODO source, mounted recovery and workload checks. `0.300.0-beta` editable View source and mounted-owner qualification. View source, excerpt and link review with reused HAL-427 owner and Inspector evidence. Earlier `stale` · Signal demo and variant compiled, store and setter tests passed. Counter and form with routed input, typed access checks and earlier evidence | `0.301.0-beta` at `532b8611a449e2be3d939dd89dcb263409c63211` (shared summaries), `0.300.0-beta` source checkout (editable forms), `f8d64fbfb774ea5434137f65146556d3c946545f` (View source review), `4d81d69586ac587a6b1146673e68d9837a30dc71` (HAL-427 qualification), `b6945ecbf40837cd08723d8a7588f087657851c2` (signals and value comparison), `29388647dd6dc9e5bbea177c94b09425194b16c4` (counter and validation), `7792d8cb619a8dc32694c872299d05838dd8052e` (form field and feedback), `3b3af11f4ccee84d1b92a55609d9801162b5c64d` (ordinary TextField projection), `5f1c38f78852888c7eea8f768f7defa51c2b7fe0` (Async Analysis readouts), `946ead8c47fe8c95b875b21ca23359f1ee2029bb` (Label and TODO adoption), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` (original guide) | 2026-12-29 (shared summaries and editable forms), 2026-12-28 (View source and links), 2026-12-27 (signals and value comparison), 2026-12-26 (counter and validation), 2026-12-09 (form field and typed text updates), 2026-07-24 (original guide) | SPEC-HAL-002/007/031/161/162/188/263B/354/407/408/409/410/411/414/416/425F/427 | Form values, validation, checked property writes and background results |
| `widget-catalog.md` | first-class | current | `ff0f676c441f75ed4fdc7b9b9df423118f069a75` | 2026-12-27 | SPEC-HAL-011/201/273/309/354/405 | Widget choices, source paths and examples across 87 public modules |
| `tabular-and-hierarchical-views.md` | first-class | `stale` · Bound rows, body refresh and scroll reuse checks. Native file and tree examples compiled, TODO provider tests passed, earlier architecture retained | `b6945ecbf40837cd08723d8a7588f087657851c2` (refresh and scroll), `29388647dd6dc9e5bbea177c94b09425194b16c4` (provider and tree exercises), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-12-27 (refresh and scroll), 2026-12-26 (provider and tree exercises), 2026-07-24 | SPEC-HAL-164/179/188/189/259/262/335/336/337/353/354/382/407/408 | Order windows, row identity, sort and edit, tree data and earlier engine reference |
| `plot-and-market-detail.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` +4 dirty files | 2026-07-24 | SPEC-HAL-296/303 | Plot subsystem and market-detail composition (working-tree provenance noted in doc) |
| `agent-and-remote-control.md` | first-class | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-317/318 | Agent server, capability profiles, bounded querying, fused input |
| `examples-index.md` | first-class | `0.301.0-beta` shared-summary and TODO consumer checks. `0.300.0-beta` editable View source and mounted-owner qualification. `stale` · Native comparison targets built including audited Showcase. Scoped native exercise targets compiled, historical inventory retained | `0.301.0-beta` at `532b8611a449e2be3d939dd89dcb263409c63211` (shared summaries), `0.300.0-beta` source checkout (editable forms), `b6945ecbf40837cd08723d8a7588f087657851c2` (comparisons), `29388647dd6dc9e5bbea177c94b09425194b16c4` (native exercises), `7792d8cb619a8dc32694c872299d05838dd8052e` (Form Field), `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` (historical inventory) | 2026-12-29 (shared summaries and editable forms), 2026-12-27 (comparisons), 2026-12-26 (native exercises), 2026-12-09 (Form Field), 2026-07-24 (historical inventory) | SPEC-HAL-000/309/414/425F/427 | Runnable applications by task and historical example inventory |
| `generated/api-quick-reference.md` | generated | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Mechanical signature extract via internal rust-analyzer-backed semantic inspection; member inventory complete, zero omissions |
| `generated/authority-conformance-ledger.md` | generated | private historical record; not distributed | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-002, SPEC-HAL-309 | Original mechanical authority census retained privately; public audits describe its qualified results |
| `generated/rustdoc-inventory.md` | generated | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-25 | SPEC-HAL-309 | Mechanical public-API census: 330 exported modules, 6187 items with rustdoc-presence per item; quality sample in the census audit |
| `audits/implementation-status.md` | audit | current | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde` | 2026-07-24 | SPEC-HAL-309 | Coverage, evidence ledger, known unknowns |
| `audits/contradictions.md` | audit | stale | `b3be05fcbd6bbb11d6750520991a1bacd3c1ccde`, `25ba9957fabb50f4fabe0b8d05c9cf370786db2b` (C19 startup source review) | 2026-07-24, 2026-12-29 (C19 startup source review) | SPEC-HAL-018/309/424 | Historical register with separately dated entries including [C18](audits/contradictions.md#c18-timepicker) and [C19](audits/contradictions.md#c19-appstartuperror) |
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
| `docs/DESIGN-INTELLIGENCE.md` | legacy | Retained composition source, revision 2026-12-10. Current advisory guidance is in [Design Rules](../DESIGN-RULES.md). No source claim is promoted by this link. |

## Freshness Legend

- `planned` — registered, not yet written.
- `current` — verified revision equals the last code-bearing revision at
  last check (documentation-only commits above it do not stale source
  claims when verified as described in How To Read These Documents).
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
