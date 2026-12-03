# Scientific Research Workbench (SRW) - Terminal DX Stress Scenario

- **Status:** Non-normative design and qualification reference
- **Authority:** None
- **Implementation:** Not applicable (hypothetical application and scenario)
- **Program:** [Engineering quality, API design, developer experience, and documentation (#8)](https://github.com/halcyon-framework/halcyon/issues/8)
- **Investigation:** [Developer experience: evaluate real application development workflows (#9)](https://github.com/halcyon-framework/halcyon/issues/9)
- **Created:** 2026-12-03

## 1. Purpose and interpretation

Halcyon is a general-purpose UI framework. Its engineering quality and public API should be evaluated against the needs of ordinary application developers, not only against the convenience of its own implementation or the simplicity of a demonstration.

The fundamental objective of this investigation is:

> Halcyon should enable applications of arbitrary complexity through the composition of relatively simple, locally understandable, independently developed parts.

"Arbitrary complexity" here is a design direction, not a mathematical claim of unlimited expressiveness or capacity. The decisive question is whether increasing the complexity of the whole unnecessarily increases the complexity of each part. Local comprehensibility, independence and correctness should survive composition.

Developer needs drive API design. API design drives implementation. Architectural invariants govern both.

The Scientific Research Workbench (SRW) is a fictional, deliberately extreme application used to expose weaknesses in proposed public APIs. It complements the smallest Hello World application, which exposes unnecessary entry-level complexity. Neither alone is sufficient. A design that works only for the small case, or requires the small case to adopt the complexity of the large case, fails the intended evaluation.

This document describes a problem space, circumstances, observable application outcomes and questions for evaluation. It is not a SPEC, an RFC proposing a solution, a roadmap for building SRW, an implementation report or a conformance claim. All SRW capabilities, quantities and timings below are hypothetical. Existing governing SPECs retain their declared authority. Current implementation and platform support must be established separately from source and appropriate evidence. Features outside the existing supported scope are exploratory boundary cases, not implicit commitments to implement them.

No proposed handle, trait, context, message mechanism, state container, component runtime, binding system or application architecture is adopted here.

## 2. Research environment

An environmental research laboratory collects and studies observations of oceans, atmosphere and soil. Its researchers work with a distributed network of measurement stations, satellite imagery, historical datasets and computational models. They import, inspect, edit, compare, visualize and annotate observations; configure and run experiments; and produce research reports.

SRW may run continuously for weeks. Independent data producers and computational operations remain active while researchers navigate, edit and rearrange their workspaces. The application cannot determine its full runtime composition at compile time.

Researchers create multiple workspaces and windows, open multiple instances of the same editor or visualization, and choose which instances share a selection or time range. They add, remove and rearrange panels and tabs. A saved workspace describes an application configuration that can be restored; it is not a saved collection of live widget references.

The application has evolved over ten years. Twelve or more developers in independent teams maintain modules and Rust crates. Some modules predate the features with which they will later be composed. A component author cannot know the eventual parent hierarchy, peer components, number of instances, destination screens or windows, or the host application's private data architecture.

The ordinary integration case is a Rust module or statically linked crate, with component instances selected at runtime. Applications may expose their own extension contracts. Dynamic code loading, hot unloading, an ABI, third-party code sandboxing and a framework-owned plugin system are not implied. Independent development and runtime composition of available types are the central challenges, not binary plugin infrastructure.

## 3. Application composition

A workspace can contain all of the following concurrently:

| Component | Circumstances |
| --- | --- |
| Project Explorer | Hierarchical projects, datasets, stations, experiment definitions and reports; lazy loading, filtering, sorting, reordering and stable selections. |
| Dataset Editor | Millions of logical records, virtualized tables and trees, editable cells, stable domain identities, validation and contextual selection. |
| Live Monitor | Multiple continuously changing streams from measurement stations, varying rates, disconnections and recovery. |
| Visualization | Repeated independent charts, images, maps, heatmaps and specialized 3D or custom rendering components. |
| Experiment Designer | Metadata-defined forms, dependent fields, validation, conditional visibility and editability, dynamically added, removed or type-changed parameters. |
| Analysis Pipeline | Composable computational steps, dependencies, background execution, cancellation, progress, errors and results qualified by their input revision. |
| Report Editor | Text, tables, charts and scientific annotations, drafts, embedded views and undo/redo. |
| Job Monitor | Independent long-running work, status, progress, failure, cancellation and ownership-sensitive continuation. |
| Property Inspector | Contextual editing of heterogeneous selected objects, including changes to selection while a draft exists. |
| Workspace | Nested panels, toolbars, menus, tabs, screens, windows, transient overlays, modals, navigation and application-defined restoration. |

Components can be independently reused and combined into larger components. The same reusable part can appear as an entire screen, the content of a tab, a section of a larger screen, or a child of another reusable component. Twenty instances of a chart are no different in principle from one. Several instances can represent the same data while keeping independent visual and interaction state. The runtime can select between heterogeneous available component types according to application data.

The ordinary developer of a small component should not need to understand the internal implementation of its parent or siblings. Its externally relevant dependencies, operations, data and ownership responsibilities should be expressible through its public contract.

## 4. Identity, ownership and topology

Consider Dataset A, presented simultaneously by a table editor and a chart in Window A, statistical analysis in Window B and a report preview in Window C. Other components display Dataset B. Additional instances of these same component types can be created at any time.

The scenario distinguishes the following concepts. The names identify different questions of identity and lifetime, not a requirement for new framework types or registries.

| Concept | Question |
| --- | --- |
| Domain object | Which dataset, measurement, experiment, document or parameter does the application operation concern? |
| Domain revision or draft | Which version of the data or uncommitted editing session does it concern? |
| Presentation instance | Which independent editor, chart or other reusable component is involved? |
| Widget identity | Which particular widget is involved, independently of position, type or displayed content? |
| Concrete mount | Which lifetime of the particular mounted widget is valid for this operation? |
| Screen or containing scope | Which live instance and navigation or composition context is involved? |
| Tree or surface context | Which legitimate structural and presentation context contains the target? |
| Window and interaction domain | Which explicitly addressed live domain receives the operation? |
| Asynchronous operation | Which request, input revision, recipient and lifetime are associated with the result? |

Domain objects and long-lived jobs can outlive every presentation of them. A presentation can survive some changes to its widget topology. A mounted widget can disappear while the associated component and domain object remain alive. An interaction domain and an OS window must not be conflated. The existence of one lifetime does not establish the validity of another.

The structural UI topology and the application dependency topology are different. A hierarchical composition of widgets may represent an application whose logical dependencies form a changing graph. A dataset can have many independent consumers; a view can use several datasets; a synchronization group can change membership; components can exchange semantic information without being neighbors in the tree. Logical relationships must not require a fictitious structural parent-child relationship or direct sibling mutation.

Shared application data and independent local presentation state are different. For example, the measurements in Dataset A are shared, while zoom, scroll position, focus, selection where locally owned, draft and synchronization choices can differ between chart or editor instances. Explicitly shared selections and time ranges are application decisions, not accidental consequences of using the same widget type or data.

Domain identity must not be replaced by a recyclable UI slot, a row index, a label, memory address or a current tree position. Likewise, a domain identity alone does not establish the validity of a particular mounted representation. Consider removal and recreation of the same widget type for the same or a different domain object, including reuse of a storage slot.

A representative set of independent lifetime relationships is:

- The application and Dataset A remain alive through all the events in sections 5 and 6.
- A computation starts, crosses one or more presentation lifetimes, and can complete without any of its original observers.
- A window is closed and another is created; their identities remain distinct.
- A screen or component is removed and later reconstructed, possibly several times.
- Individual widget mounts within an otherwise retained component are replaced.
- An edit draft can persist across component removal if its application owner requires this.
- A queued action or completion can outlive its original recipient but gains no new authority from that fact.

These relationships must be reasoned about separately. A design should not make their safe management depend on unbounded manual bookkeeping throughout application code.

## 5. Compound scenario: the first fifteen minutes

The following sequence is one continuing workload, not fifteen disconnected examples. Unless an event changes a circumstance, it remains in effect. The time labels establish an order; they are not performance targets.

### 08:00 - Runtime composition and workspace restoration

The researcher opens a saved workspace. Several windows and screens, twenty charts, nested panels, editors, inspectors and contextual actions are created. Some forms and component types are selected using newly loaded metadata. The number of instances, their logical dependencies and their composition are not known in advance.

The application can subsequently create a workspace without using the same set of components. Navigating away from an active screen and returning to it follows its declared lifecycle; a retained object must not be confused with a newly constructed object of the same type.

### 08:01 - Shared data and independent presentations

Seven charts display the same dataset with different filters, scales and time intervals. Three are members of a linked time-range group; the others remain independent. The researcher changes the group membership at runtime, links and unlinks views, and opens an additional instance.

A range update reaches precisely the intended participants and does not accidentally cause a self-reinforcing notification loop. Other local presentation state remains independent. The application owns the meaning of its synchronization group.

### 08:02 - Sustained asynchronous ingress

Several million historical measurements begin importing while independent live measurement producers continue publishing data. Indexing and statistical computation run concurrently. Updates affect different subsets of components, including hidden or temporarily inactive presentations.

The UI remains usable while work is pending and under bursty input. A burst does not justify unbounded UI queues or indiscriminate rebuilding. Coalescing and dropping are only acceptable for operations whose semantics permit them. Commands and committed changes cannot be treated as interchangeable with replaceable display snapshots.

### 08:03 - Virtualization, editing and changing order

The researcher edits a specific record in a large virtualized table. While the editor is active, new measurements arrive, sorting changes the visible order, and a filter changes which records are visible. Presentation slots are recycled. The same logical record may later be represented by a different concrete mount.

The edit, validation result and deferred interaction must not be applied to another record. Focus, selection, editing and draft continuity follow their governing contracts; changes to visibility or index alone are not authorization to redirect a commit. If the record disappears or editing can no longer continue, the application and widget contracts determine the observable disposition rather than allowing silent corruption.

### 08:04 - Out-of-order completion

The researcher selects stations A, B and C in rapid succession. Each selection initiates a historical-data request. C completes first, B second, A last.

The active view remains associated with C. Older results may still be useful to the appropriate domain cache if application policy permits, but they must not overwrite C's presentation or acquire authority over its active request. Cancellation is not assumed to prevent an already produced completion.

### 08:05 - Concurrent editors and uncommitted state

The same experiment is open in two independently mounted editors, potentially in separate windows. In the first, the researcher changes a parameter but has not applied the draft. The second saves a change to the same parameter.

The application must be able to express its chosen conflict, merge, validation or refusal policy. The framework must not silently overwrite the uncommitted draft, treat it as committed, or resolve the domain conflict itself. An editor can still render the committed revision and the local draft according to their respective owners.

### 08:06 - Dynamic schema and partial structural changes

A new instrument description introduces additional parameters, removes some existing parameters and changes the type, availability, validation or dependencies of others. Experiment Designer changes only the necessary portions of its composition.

Unchanged instances retain lawful state and identity where their lifecycle permits. A replaced field of another type does not inherit old type-specific handles, events or editing authority merely because the field occupies the same place. Application-defined values and drafts survive or are rejected according to explicit domain semantics.

### 08:07 - Active interaction during unrelated changes

The researcher edits a scientific annotation with an input method editor (IME). Focus, capture, text editing, selection and an uncommitted composition are relevant to the interaction. A neighboring panel has popup or ComboBox activity as permitted by the active interaction policy; where simultaneous interaction states would be illegal, the scenario exercises the corresponding successive or isolated interactions instead.

An unrelated subtree changes, external data arrives and layout changes following a resize. The researcher also opens or dismisses transient overlays and modals. Unrelated changes do not arbitrarily discard lawful editing, focus, capture, selection or scroll state. Changes that genuinely invalidate their owner are settled through the existing interaction and lifecycle contracts.

### 08:08 - Contextual action routing

Delete is exposed through a toolbar, menu bar, context menu and keyboard shortcut. Depending on the valid semantic subject and scope, it may concern a measurement, annotation, experiment or report.

The invocation surface is not the semantic owner. Availability, subject capture, confirmation, execution and outcome must remain consistent with the relevant action contracts. An invocation captured for one subject must not act on a newly selected subject simply because focus or selection changed before execution. Screen-local, component-local and application-wide operations can coexist without hidden global authority.

### 08:09 - Nested lifecycle and immediate recreation

The researcher closes a tab composed of several independently developed nested components. Some own presentation-specific subscriptions, resources, timers and pending work; some observe jobs that belong to the research domain. A new tab of the same type is immediately created, potentially reusing internal storage.

Callbacks, handles, deliveries and results intended for the removed instances cannot act on the replacements. The old subtree's local resources and relationships receive their defined teardown. Independent jobs continue only when their actual owners require continuation; their old presentation subscriptions do not survive by accident.

### 08:10 - Multi-window lifecycle and communication

A secondary analysis window closes while work is pending and signals or responses are queued. Domain-owned analysis continues, while presentation-specific work is cancelled, detached or concluded according to its declared ownership.

Another window with the same visual composition opens. Pending communication cannot accidentally be delivered to the new window or its components. Independent windows and interaction domains retain their own lawful focus, capture, layout and other scoped state. Cross-window communication uses explicit recipients, not an implicit current window.

This is a test of API design against multi-window architecture, not a claim that arbitrary retained screen composition in every secondary OS window is currently implemented. Establish the exact supported scope and governing contracts independently.

### 08:11 - Failure isolation and partial success

One analysis step returns an error, a measurement station disconnects, and an unrelated dataset import encounters a damaged record. A resource needed by a newly created presentation also becomes unavailable.

Other independent work continues. Partially completed application and presentation operations have explicit observable dispositions. The domain owner decides whether to preserve, retry, compensate for or reject domain effects. A component's expected recoverable failure should not leave orphaned UI state, inconsistent subscriptions or accidental ownership of another component's resources. This is not a requirement to recover from arbitrary panics, process failure or every GPU/platform failure.

### 08:12 - Environmental and presentation changes

The researcher changes language, theme, text scale, window size and monitor DPI. Layout and text metrics change; some panels become temporarily hidden. Animations and other ordinary interactions continue as allowed.

Presentation changes do not silently reset application data, history, drafts or still-valid interaction identity. Localized text is not an identifier. A hidden or inactive view and a destroyed view are different lifecycle cases; the application can define when hidden views should continue to receive data or refresh.

### 08:13 - Independent histories

The researcher undoes an experimental parameter edit, a report edit and a workspace composition edit, then redoes selected operations. These are distinct application history scopes. Widget-level text editing history and domain-level transaction history are not automatically the same authority.

The appropriate command reaches the intended history owner. No implicit global undo stack combines unrelated domain operations simply because they share an invocation mechanism.

### 08:14 - Independent extension

A specialized scientific visualization supplied by an independently developed Rust crate is instantiated using an application extension contract. It has local state, custom rendering, interactions, nested ordinary controls and asynchronous data dependencies.

Its internal organization is unknown to the host. It must not depend on host-private widget topology or need modifications to framework internals merely to participate in ordinary supported composition and updates. Rendering, input and layout extensions still obey their applicable framework contracts. The scenario does not assume that every conceivable rendering or dynamic-code extension is supported.

### 08:15 - Recovery and continued operation

The disconnected station returns. Some original views have been closed; others now display different stations; several still display historical snapshots. Pending results and new live measurements are reconciled by the domain and addressed to the appropriate current presentations.

Recovery does not require the entire UI to be recreated. Live participants can resume according to their current data dependencies, and removed or retargeted participants cannot be revived by old notifications. Unrelated computation and user interaction continue throughout.

## 6. Terminal compound incident: independent components and overlapping lifetimes

The preceding workload is still running. Add the following incident within it, with independently developed components and no assumption that a component knows the overall composition or the private implementation of its peers.

1. An independently developed Experiment Editor instance E1 presents Dataset A, at domain revision R1, within a nested runtime-created component. The researcher begins editing parameter P. A draft belongs to the domain's edit session and must survive the removal of its current presentation.
2. Another component publishes schema revision R2. It removes some parameters, changes the types of others and preserves the remaining parameters. The application must determine whether the draft for P is still applicable and whether a conflict exists. Simultaneously, unrelated mounted controls and their interactions remain alive.
3. Background calculation J1 completes from inputs at R1. Its result is valid as a result of that calculation, but is not automatically a valid current projection of R2. J1 may be domain-owned independently of E1.
4. The researcher invokes Apply while E1 is active. The action has been captured for its actual subject and queued but is not yet executed. A second editor concurrently commits a different change to the shared experiment.
5. Before execution of the queued request, the legitimate structural owner removes E1 and its subtree. The domain experiment, its retained draft and domain-owned jobs remain alive. Determine whether the particular queued operation was a committed domain request that survives presentation teardown or a presentation-owned intent whose authority has ended. In neither case may its recipient, subject or revision be silently retargeted.
6. A new instance E2 of the same editor type is constructed for Dataset B. Some internal storage used by E1 is reused. E2 can include widgets whose concrete types, captions, keys and structural positions coincide with those of E1.
7. E2 encounters an expected resource-loading failure during initialization. Depending on the applicable creation contract, its valid partial state is exposed explicitly or its incomplete composition is rolled back. No abandoned callbacks, registrations or resources may later acquire authority over another instance. E1's domain draft and unrelated presentations are not part of this failure.
8. An old deferred callback, result and cross-window notification intended for E1 arrive. A new observation for Dataset A arrives at the same time. The old presentation deliveries must not affect E2. The observation can still update the appropriate live domain data and its legitimate consumers. Do not equate rejecting a dead presentation delivery with rejecting domain data.
9. Another participating window begins closing. Signals, responses and background completions are pending, and some dependencies span windows. Apply existing closing, delivery and teardown rules; no message may revive an invalid window, domain or mount. Domain jobs that are independent of that window remain independent.
10. Dataset A is reopened in E3, another new editor instance. It presents the preserved draft and current schema under the application's explicit conflict and revision policy. It must not resurrect E1's widget mounts, subscriptions, captured invocation authority or in-flight presentation callbacks. New operations bind to E3 and its actual subject.
11. The user continues working elsewhere: incoming data, animations, resizing, popup and modal interactions, selection changes and independent editing remain in flight. Any bounded failure or correction in E1, E2 or E3 does not acquire authority to reset unrelated components.

The investigation should consider legal variations in event and completion ordering, including a result arriving just before teardown, exactly at the settlement boundary, and after replacement; a request refused or accepted before removal; repeated close/reopen cycles; independent tree instances and recycled slots; and delivery to a live recipient whose domain subject has changed.

The exact disposition of a queued action, draft, result, resource or subscription is a contract question, not a universal rule that all work must be retained or cancelled. The scenario tests whether those distinctions can be expressed safely and locally. Qualification must not manufacture illegal concurrent phases or assume simultaneous interaction states forbidden by existing authority.

## 7. Integrity properties to evaluate

These are evaluation criteria for prospective designs, not additional normative engine invariants. Each case must be reconciled with the governing SPECs and the actual supported mechanisms.

| Property | Observable question |
| --- | --- |
| Identity integrity | Can an operation intended for E1, a removed cell or an old request ever affect E2 or a different record because an index, type or slot happens to match? |
| Ownership integrity | Is the owner of every relevant state, operation, relationship and resource explicit, including the distinction between domain and presentation ownership? |
| Temporal integrity | Is target and authority validity assessed at the relevant use or delivery boundary, including replacement, retargeting and teardown? |
| Interaction integrity | Do lawful focus, capture, selection, editing, IME, scroll, animation and transient overlay states retain continuity across unrelated updates? |
| Causal integrity | Can a developer determine the initiating action, addressed subject, relevant revision, delivery and observable outcome without reconstructing the entire engine? |
| Resource integrity | Are resources, pending deliveries, timers and subscriptions bounded and correctly scoped, including partial initialization and repeated removal? |
| Phase integrity | Can input, asynchronous ingress, action settlement, mutation, layout, paint and other engine phases remain separated without requiring routine consumer code to orchestrate the runtime? |
| Isolation | Do unrelated component instances, domains, windows and background operations remain independent when an operation fails, is cancelled or is removed? |
| Performance locality | Is work proportional to actual affected state and necessary dependencies, rather than automatically to the size of the whole application? Are overload and backpressure explicit where required? |
| Composition integrity | Do the public contracts and locally established properties of a reusable part remain valid when embedded in larger, independently developed compositions? |

An API that merely shortens code while hiding ownership, invalidity, expensive work, error handling or phase violations does not address these questions.

## 8. Developer experience evaluation

Evaluate a proposed API using complete consumer workflows, not isolated favorable snippets. The following criteria supplement the integrity questions.

| Dimension | Evidence to seek |
| --- | --- |
| Expressiveness | Ordinary creation, configuration, layout, typed access, value updates and removal communicate the developer's intent directly. Mechanical boxing, lookup, type recovery and duplicated bookkeeping do not overwhelm the operation. |
| Local comprehensibility | A developer can understand a component and its normal behavior from its own code and declared dependencies, without learning unrelated application structure. |
| Composition and reuse | Nested, independently authored parts and heterogeneous runtime-selected instances integrate without host-private assumptions. Internal changes remain encapsulated within the public contract. |
| Multiplicity | The first and twentieth instance use the same conceptual model; no implicit singleton, global active component or unique instance per type is assumed. |
| Dynamic topology | Creation, removal, lawful structural changes, replacement, partial initialization and navigation have understandable behavior and error boundaries. |
| Type and identity safety | Normal typed operations do not require consumers to reproduce downcasts and identity checks. Stale, incompatible or foreign targets cannot become successful accesses to an unrelated object. |
| State and data flow | Shared domain data, local presentation state, drafts, asynchronous ingress and legitimate update recipients are distinguishable; ordinary changes need no duplicated authority or compulsory global store. |
| Communication and actions | Addressing, context, deferred operations, cancellation and outcomes are explicit where semantically necessary. Existing mechanisms are respected rather than duplicated. |
| Predictability | Updates, effects and ordering are understandable; hidden cascades, global mutation, reentrancy and uncontrolled feedback are not the price of shorter code. |
| Lifecycle and failure | Consumers can express the intended lifetime and failure disposition without unbounded manual cleanup or runtime-specific workarounds. |
| Extensibility | Supported custom widgets, composites, rendering and external Rust components participate through appropriate public contracts without requiring framework forks. |
| Performance | The design preserves lawful retained operation, local invalidation, responsiveness under sustained updates and resource bounds. Any work depending on affected data has an understandable cost. |
| Debuggability | Errors and diagnostics identify the relevant operation, scope and cause; expected failure is not converted into unexplained panic or silence. |
| Discoverability | Names, signatures, documentation, examples and diagnostics expose the ordinary path without requiring source archaeology. |
| Incremental adoption | Simple programs do not need to adopt every mechanism required by the most advanced application. Advanced requirements do not force a wholesale migration to a different programming model. |
| Portability | Platform-independent application structure is not coupled to incidental backend details; differences in supported native and browser capabilities remain explicit and verifiable. |

These dimensions concern API quality, internal code quality and documentation together. A line count is not a measure of comprehension or correctness. Count only avoidable obligations, identify what the developer must know, and distinguish necessary application semantics from unnecessary framework mechanics.

## 9. Paired qualification: smallest and terminal cases

Use a minimal standalone application as the other end of the evaluation.

A developer creates a Button and a Label, arranges them in a container, and changes the existing Label's text when the Button is activated. The update preserves its valid mounted identity and goes through the authorized UI operation. Assess the actual Rust code, types, lifetime responsibilities, configuration, error handling and invalidation obligations. A minimal application need not adopt an elaborate architecture merely to perform this operation.

Now put an independently authored component implementing that same local behavior into SRW:

- Instantiate it twenty times, including nested instances under independently authored parents and heterogeneous compositions.
- Where the supported application lifecycle permits, use it under different screens, navigate away and return, dynamically remove and recreate instances, and include distinct windows or interaction domains in the applicable cases.
- Continue the workload of sections 5 and 6 while the small component performs its ordinary operations.
- Remove one instance while its own deferred work is pending. Recreate an instance with the same type and visually identical contents. Verify that only operations with valid authority can affect it.
- Evolve its private implementation without requiring consumers to learn its internal widget hierarchy.

The small component may legitimately require explicit data, a public integration contract or a scoped context from its host. The test is not the absence of all dependencies; it is the absence of unnecessary knowledge and coupling. Its ordinary code should remain comparable in conceptual complexity to the standalone use. It should not need to know the number of windows, the names of siblings, storage-slot reuse, internal engine queues, rendering passes or unrelated application state.

A solution only adequate for the toy example fails the large case. A solution that makes the toy example mandatory infrastructure for an entire application architecture fails the small case. The simple case must remain a natural instance of the general model.

## 10. Scope of the investigation

The framework provides lawful UI operations and the public abstractions needed to express supported workflows. It does not own scientific meaning, the application's data model, experiment revision policy, conflict resolution, persistence format, domain transaction semantics, scientific computations or the application-defined fate of domain jobs and drafts.

In particular, this scenario does not authorize:

- a mandatory application architecture, global state store, implicit context, reactive runtime, message model or new ownership authority;
- another identity, action, signal or lifecycle mechanism merely to shorten a consumer example;
- replacement of retained-mode semantics, existing lawful widget behavior or phase separation;
- implementation of a full scientific workbench, a dynamic plugin host, arbitrary docking, window restoration, arbitrary multi-window retained content, a general graph editor or new scientific widgets;
- performance, correctness, platform parity or implementation claims without appropriate evidence.

These are not blanket prohibitions on investigating a genuinely needed framework capability. If a desired outcome lies outside current authority or supported behavior, record that boundary. The responsible specification and product decisions, not this fictional scenario, determine whether and how to extend it.

Existing contracts for retained ownership, widget and mount identity, actions, navigation, interaction domains, multi-window signaling, lifecycle, invalidation and rendering remain the starting point for the technical investigation. Read their effective statuses and amendments before proposing changes. Do not infer implemented behavior solely from a SPEC or an example. Prefer owner-correct existing mechanisms; identify actual authority gaps rather than creating duplicate authorities.

## 11. Using this reference

For each candidate improvement, identify the actual user workflow, the present source and contract, the avoidable obligations or defect, and the intended observable outcome. Investigate the minimal case, the relevant current consumer examples and the applicable compound conditions of SRW. Use those findings to constrain design before implementing it.

Record the proposed API and its compatibility with existing architecture separately under the applicable decision and specification processes. The scenario itself remains neutral about the solution. A later SPEC may cite this reference for motivation and qualification context, but its own normative contract and acceptance criteria must be self-contained.

Use current runnable examples, focused public integration cases and appropriate source, test and runtime evidence to qualify the supported portions. It is not necessary to implement all of SRW to validate a design. Do not present conceptual reasoning, a successful build, a narrow regression test or one hypothetical trace as proof of the complete scenario. Mark unexercised or unsupported dimensions explicitly.

The central acceptance question for the investigation remains: can an ordinary developer safely compose, understand and operate a small part of a large, dynamically changing application without having to understand or manually manage the whole?

That is the intended upper stress boundary of the design exploration, not a promise of universal support. Additional cases are valuable when they expose a new dimension of complexity or a counterexample to a candidate contract. Merely increasing the number of views or features is not, by itself, a new architectural challenge.
