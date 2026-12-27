# SPEC-HAL-406: API Design and Developer Experience Foundations

- **Author:** JC
- **Date:** 2026-12-03
- **Status:** Binding - design and qualification requirements only.
- **Layer:** Public API design, developer experience, and associated engineering quality.
- **Scope:** Evaluation, design, evolution and qualification of Halcyon's public consumer contracts and the internal mechanisms and documentation that support them.
- **Depends on:** HAL-002, HAL-002A, HAL-000, HAL-003, HAL-309, and the effective governing contracts of each affected capability.
- **Program:** [Engineering quality, API design, developer experience, and documentation (#8)](https://github.com/halcyon-framework/halcyon/issues/8).
- **Reference scenario:** [Scientific Research Workbench (SRW)](../scenarios/scientific-research-workbench.md), non-normative.

## 1. Problem and objective

Halcyon is a general-purpose retained-mode UI framework. A consumer's ordinary
task is to express the structure, appearance, state and behavior of an
application, not to operate the internal machinery of its UI engine.

A correct implementation can still expose a difficult consumer contract. For
example, at the beginning of this investigation, the minimal counter application
in examples/hello_world.rs constructs boxed widgets, records a mounted node
identifier, recovers a known concrete widget type through a runtime downcast,
compares application and displayed values, requests layout invalidation, and
maintains a rebuild flag. The Getting started guide presents related
obligations to new developers. These are source observations, not a finding
that every one of these operations is unnecessary or invalid. The technical
investigation must establish which obligations carry genuine semantic
information, which are consequences of a justified architectural boundary,
and which are avoidable implementation mechanics. The source of these initial
observations is examples/hello_world.rs, lines 14-95, and
docs/guide/getting-started.md, lines 92-170, at revision
d862d194ef472d6be4a72a29a162158f43ed3a9a. No new runtime result is asserted.

Making an isolated example shorter is not sufficient. A minimal application
can conceal ownership, identity, lifecycle, communication and performance
problems that become apparent only when the same operations are used within
a large, changing composition. Conversely, exposing a comprehensive
application architecture to every consumer makes even a trivial operation
needlessly difficult.

The governing design objective is:

> Halcyon must enable applications of arbitrary complexity through the
> composition of relatively simple, locally understandable, independently
> developed parts.

"Arbitrary complexity" expresses the design direction: growth of the whole
must not impose unnecessary growth of the conceptual and operational burden
of each part. It does not assert unlimited capacity, universal feature support
or compatibility with every conceivable application architecture.

The paired requirement is that the simple case remain a natural instance of
the general model.

**Developer needs drive API design. API design drives implementation.
Architectural invariants govern both.**

Engineering quality, public API design, developer experience and documentation
are interconnected responsibilities. An ergonomic facade over an unsound
implementation, an internally elegant engine with an unnecessarily difficult
consumer contract, and an excellent API that cannot be discovered or understood
are all incomplete results.

## 2. Authority and scope

This SPEC governs design decisions and their acceptance. It is not a new
runtime authority, an amendment to the Constitution, or an adoption of any
specific new public API or implementation.

HAL-002 remains supreme. HAL-002A governs constitutional amendments.
The effective owning SPECs continue to determine the exact semantics, owners,
phases, identities, error behavior, capabilities and compatibility boundaries
of their respective subsystems. This document neither replaces nor relaxes
those contracts.

The requirements below apply to the DX improvement program and to subsequent
design or substantive evolution of Halcyon's public consumer contracts.
They also govern relevant internal engineering improvements undertaken to
support those contracts. Verification is proportional to the actual scope of
change. A routine correction that does not alter a public contract need not
reopen unaffected API designs or requalify unrelated scenarios.

Existing public behavior and compatibility are preserved unless the
responsible authority explicitly adopts a justified change. A current API
does not become forbidden, deprecated or nonconforming merely because this
SPEC identifies an opportunity for improvement. This SPEC does not order
a blanket migration of existing applications.

A design may identify a deficiency in an existing contract, an unimplemented
requirement, a source-level defect or a genuinely missing capability.
These are different findings. None independently authorizes a new mechanism
or a change to an owning SPEC. Resolve the effective authority and any
necessary scope decision before implementation. In particular:

- An implemented behavior is not by itself adopted design authority.
- A Draft, Proposed, Withdrawn or historical record does not become binding
  through reference, similarity to a candidate design, or implementation.
  Explicitly adopted clauses inside a document with mixed statuses retain
  their own declared status.
- A design acceptance decision is not implementation or conformance evidence.
- A desired outcome in a stress scenario does not authorize a new product
  capability or an extension of the supported platform scope.

The scenario reference motivates and challenges designs; all operative
normative requirements must be recoverable from the applicable SPECs.
A technical SPEC must state its own contract and acceptance criteria without
depending on a private consumer, hypothetical application, design discussion
or external proposal for their meaning.

In this document MUST and MUST NOT establish requirements within this
scope. SHOULD establishes the preferred design direction; a material departure
requires a reason grounded in the affected operation and its contracts.
No preference in this SPEC overrides an existing binding requirement.

## 3. Vocabulary

These definitions are for design evaluation. They do not introduce new
runtime object categories, Rust types or authority holders.

| Term | Meaning |
| --- | --- |
| Consumer | A developer using Halcyon's supported public contracts, whether writing an application, a reusable component or a custom widget. |
| Workflow | A complete, observable developer task, including its initial conditions, setup, operations, relevant error handling, effects and lifetime obligations. |
| Semantic intent | Information the consumer must supply because it determines the actual requested behavior, owner, subject, state, policy or outcome. |
| Mechanical obligation | Work required by an API to express or execute an intent whose meaning is otherwise already established. Some obligations are necessary for safety or explicit authority; others may be avoidable. |
| Local comprehensibility | The ability to understand and correctly use a part from its public contract, its own implementation and its declared dependencies, without reconstructing unrelated parts of the application or private engine machinery. |
| Composition | Combining parts through explicit contracts while preserving the applicable properties and authority boundaries of those parts. This is stronger than merely organizing code into modules. |
| Reusable component | An application-facing unit of composition or behavior, possibly containing ordinary widgets, custom widgets, subcomponents or local state. The term does not require a new trait, independently owned WidgetTree, runtime host or component lifecycle system. |
| Qualification | Evidence-based assessment of a specified workflow or contract at an identified implementation revision and supported execution scope. |

Application composition is not identical to widget topology. Logical
dependencies may connect independent parts in different structural locations.
Such relationships do not create structural ownership, persistent references
between UI objects or additional mutation authority.

## 4. Binding design principles

The invariants in this section constrain candidate designs, public
contracts and their acceptance. They do not replace the engine-level
invariants that define how particular operations execute.

### INV-406-01 - Consumer intent precedes mechanism

A public API change MUST be justified by an identified consumer need or
a demonstrable contract deficiency. Its design MUST express the intended
operation in terms the consumer can understand, before selecting the
implementation mechanism.

Preserve the necessary semantic distinctions. Do not equate fewer lines,
fewer arguments or a more fluent syntax with a better contract. An argument
carrying actual layout intent, policy, identity, validation or scope is not
redundant simply because a shorter example can omit it.

The common supported path SHOULD require no manual implementation mechanics
that its legitimate framework owner can establish correctly from facts it
already owns. If a necessary fact cannot be inferred without inventing
semantics, keep the corresponding consumer decision explicit.

### INV-406-02 - Correctness and authority precede convenience

A design MUST preserve all applicable ownership, identity, phase, intent,
interaction, lifecycle and rendering contracts. Expressiveness must not
be obtained by weakening a safety boundary, hiding an authority transfer,
inventing a user decision, or relying on a convention where the owning
contract requires mechanical enforcement.

An abstraction may hide private implementation details; it MUST NOT hide
semantically relevant preconditions, effects, failure dispositions, costs
or ownership. The ordinary path must be safe according to the applicable
contract, not merely convenient in one successful demonstration.

### INV-406-03 - Compositionality and local reasoning

A supported reusable part MUST be expressible through an explicit public
contract, with the necessary inputs, outputs, dependencies, ownership and
lifetime conditions. Its ordinary integration must not require knowledge
of its private widget hierarchy or unrelated application internals.

When composition grows, the local correctness of an operation must not
depend on an incidental parent, a sibling's private state, the position
of a node, the number of instances, or an assumed unique active object
unless that dependency is part of the actual declared semantics.

A consumer-defined component may legitimately require host capabilities,
data, policies or context. Independent composition does not mean arbitrary
interchangeability, zero dependencies or permission to violate the
receiving context's contract.

A design MUST preserve the distinction between ordinary container children,
a composite's required structural roles, temporarily borrowed or extracted
objects, and genuine replacement. A single uniform syntax must not collapse
operations that have materially different lifetime or ownership effects.

### INV-406-04 - Simple and advanced use share a coherent model

A design MUST permit the ordinary supported case without requiring a
consumer to adopt infrastructure used only by more advanced cases. When
a case grows into a nested, repeated, data-driven or runtime-selected
composition, the same core contracts MUST remain valid within their
admitted scope. Additional obligations must follow actual new semantics,
not the incidental size or organization of the application.

Provide advanced control at the legitimate owning boundary when a supported
operation actually requires it. A simpler entry point may delegate to a
more expressive existing operation, but must not establish a second
semantic authority. Do not maintain incompatible "simple" and "advanced"
runtime models merely to optimize the introductory example.

This principle does not require one signature for every operation, one
universal trait, or the absence of specialized APIs. Differences must follow
the semantics or genuinely different requirements of the operation.

### INV-406-05 - Independent instances and explicit scope

A design involving retained access, composition, events, navigation or
state MUST account for multiple simultaneously live instances where the
affected capability admits them, including instances of the same type,
nested instances and dynamic creation and removal.

Identical type, content, key, domain object or structural position does not
by itself establish the identity, lifetime or authority of a particular
mounted instance. A domain object can have several independent presentations;
an instance can retain some state while its permitted child topology changes.

Use the applicable explicit addressing and scope contracts. An explicitly
addressed identity may be resolved by its legitimate owner; an explicitly
supplied context may carry an already established scope without requiring
the consumer to repeat it. Neither identity nor ambient state grants
additional authority. Do not select or substitute destinations using
unrelated ambient state, or depend on a global singleton merely to make
a local operation convenient.

### INV-406-06 - Idiomatic and proportionate type safety

Use Rust's type system, ownership and lifetimes to express facts that are
known statically, and lawful runtime checks for facts that can change or
are necessarily known only at runtime.

For an ordinary operation on a known concrete widget, avoid forcing the
consumer to erase and manually recover information the framework can
lawfully preserve. Where heterogeneity, dynamic selection, or type-erased
integration is needed, preserve that capability. The contract must state
what is known statically, what is validated dynamically, and which
failures remain possible.

A typed API must not imply that knowing a widget's type proves its mounted
identity, current membership, concrete lifetime or authorization. Do not
substitute a numeric slot or type match for the existing identity
contracts. A scoped access capability must not grant longer-lived borrows
or greater authority than the underlying legal operation.

This principle selects no concrete handle, generic wrapper, trait-object
strategy, macro, context signature or public type name.

### INV-406-07 - Explicit lifetimes, effects and failures

Where a public operation can create, attach, detach, remove, replace, enqueue,
publish, subscribe, retain or cancel, its contract MUST make the relevant
owner, effect boundary and validity conditions understandable.

Consider actual validity at use or delivery, not only at creation or enqueue,
when the owning contract requires it. Independent lifetimes must not be
silently conflated: application data, jobs, screen instances, component
instances, widget identities, concrete mounts, interaction domains and windows
can have different lifetimes.

Expected invalid, stale, unavailable, rejected or incomplete outcomes must
have a deliberate disposition consistent with the owning contract.
Do not force a consumer to use panics as ordinary recoverable control flow
when the operation's semantics admit recovery; equally, do not suppress a
required invariant failure, change an intentional drop policy, or promise
recovery from an unrecoverable engine or process failure.

A partial operation must have a defined observable result and resource
disposition. This does not mandate transactionality or universal rollback.
Domain transactions and their conflict, compensation and recovery policy
remain application responsibilities.

### INV-406-08 - Application freedom without authority leakage

Halcyon MUST provide lawful means to express supported application workflows
without imposing an unnecessary application organization or duplicating the
application's domain model.

Application data and business rules remain with their declared owners.
Widget state, framework interaction state, navigation, layout, rendering
and frame timing remain under their existing framework authorities.
Application code may organize its own models, services, modules, history,
synchronization groups and extension contracts; none of those choices
grants permission for direct cross-widget mutation, asynchronous UI
mutation, hidden global coupling or bypassing the owning runtime.

Do not adopt a compulsory global store, message enum, reactive graph,
application reducer, plugin host or other application methodology as
a consequence of this SPEC. A technical proposal involving any such
mechanism must demonstrate its own necessity, scope and conformity.
The same applies to a mandatory new component abstraction.

### INV-406-09 - Work follows semantic change

An ergonomic API MUST preserve the retained execution model and all
applicable scheduling, invalidation, resource and isolation contracts.
Its ordinary path must not force unjustified rebuilding, invalidation,
lookup, polling or per-event rendering merely to express a local update.

A design MUST account for the actual affected dependencies and legitimate
owners. Repeated equivalent updates, unchanged values and removal of
participants must not introduce unintended ongoing work. For a sustained
or asynchronous workflow, reason about queue growth, update cadence,
delivery ordering, stale work and resource release where relevant.

Performance locality is an engineering criterion, not a promise that
all local operations have constant cost or that all algorithms avoid
shared work. A legitimate layout or data dependency may require wider
work. The scope and cost of the operation must follow its semantics,
not incidental framework overhead.

Use the owning invalidation contracts rather than assuming that every
setter can automatically infer every possible effect. Do not silently
promote paint-only changes to layout work or grant data producers control
of frame cadence.

### INV-406-10 - Coherent public surface and diagnosable behavior

Equivalent public operations SHOULD use consistent terminology, parameter
roles, defaults, return conventions and lifetime semantics, subject to the
actual differences in their contracts. Prefer meaningful types, ordinary
Rust composition and discoverable interfaces over unnecessary cleverness.

Where the framework can diagnose a public contract violation or refused
operation, the information provided MUST be sufficient to understand its
relevant cause and scope, within the owning failure and diagnostic
contracts. Distinguish absence, type incompatibility, invalid lifetime,
wrong scope, disallowed phase, refused semantic intent and other materially
different conditions where they exist and affect consumer handling. This
is not a mandate to introduce one global error enum or expose private
runtime objects and identifiers.

Public documentation must explain the consumer-facing preconditions,
effects, ownership and failure semantics of new or changed APIs. Names
alone, undocumented engine conventions and copied snippets do not establish
a usable contract.

## 5. Existing authority and evidence boundaries

Use the following authority map when selecting the applicable technical
research. It locates relevant contracts, not an exhaustive dependency
closure, independent restatement of the law, or implementation status
inventory. Read the effective clauses and amendments for the exact
affected scope before designing or changing that scope.

| Area | Starting authorities and evidence |
| --- | --- |
| Constitution and ownership | HAL-002 and HAL-002A. |
| Widget construction, identity and lifecycle | HAL-010, HAL-037, HAL-087, HAL-148, HAL-154 and the owning widget and retained-lifetime contracts. Distinguish registered node identity, structural relationships and concrete mount identity. |
| Retained value updates and invalidation | HAL-354, including the status and applicability of its scoped amendments. |
| Application value transfer | HAL-207 and its applicable amendments. Preserve its binding, lock, phase and surface boundaries. |
| Semantic commands | HAL-020/A/B/C/D; primitive widget values and structural input retain their existing owners. |
| Navigation and screen integration | HAL-002, HAL-018 (including its distinct scoped adopted or binding additions), HAL-232 and the applicable navigation, projection, overlay and lifecycle contracts. |
| Multi-window architecture | HAL-082 as amended by HAL-082A, HAL-151, HAL-161 and HAL-162, and the applicable compositor, surface and interaction-domain contracts. |
| Public documentation | HAL-000 section 11 and HAL-309; current rustdoc, guides, examples and executable evidence. |
| Historical composition research | HAL-402, Withdrawn / Historical record; never adopted or implemented. Its findings may inform investigation; its proposed construction architecture has no active authority. |

In particular, do not infer general support for independently mounted
retained UI in every secondary OS window from existing multi-surface
rendering, interaction-domain isolation or cross-window signaling.
Determine the actual public, engine and target-platform capabilities
before selecting an implementation or asserting qualification.

HAL-402 is a relevant negative design precedent. Its withdrawal records
why a concrete construction inconvenience did not justify the proposed
allocation architecture, configuration redesign, compatibility restriction
or broad lifetime rule. Preserve the distinction between a demonstrated
problem, existing lawful mechanisms and the necessity of a particular
solution. The withdrawal does not eliminate the underlying consumer need
or authorize the historical proposal.

## 6. Design method

This section specifies the substantive evidence needed to select and accept
a public API design. It does not require a separate task, document, review
cycle or approval gate for every item. The evidence may be recorded in the
owning technical SPEC and its associated qualification material as appropriate.

### 6.1 Establish the consumer workflow

Start with the developer's desired outcome, independent of the current
API shape. Identify the operation, inputs, subject, observable behavior,
relevant failures, supported environments and preservation requirements.

Inspect the actual consumer code and documentation. Record the current
public path and its legitimate owner, the existing behavior and the
knowledge and operations it requires. Identify a concrete deficiency,
not a stylistic preference disguised as an architectural defect.

Where the deficiency is already demonstrated and the lawful correction is
established, proceed directly within that contract. Do not require a broad
exploratory exercise to resolve a bounded, well-understood correction.

### 6.2 Separate essential from accidental complexity

For each material obligation, determine whether it expresses:

- the actual requested application or presentation semantics;
- a necessary and understandable authority, type, lifetime, safety or
  performance distinction;
- a repeated low-level operation whose meaning is already established;
- a workaround for an API, documentation or implementation defect; or
- a genuinely optional choice, such as a custom layout or explicit policy.

An obligation must not be classified as unnecessary solely because it
appears verbose. Establish which owner has the information and authority
to remove or encapsulate it. If that owner does not possess the necessary
information, do not manufacture a default, infer intent or silently shift
responsibility to an unrelated owner.

### 6.3 Establish the effective contract and inspect implementation

Identify the controlling SPEC, amendments, relevant source and current
supported behavior. Trace the actual normal path, its authority and phase
boundaries, and its lifetime transitions. Inspect existing mechanisms that
may already satisfy the need or provide a lawful basis for improvement.

Distinguish a missing public entry point from a missing internal capability,
a defective implementation, a documented architectural limitation, and a
genuinely absent normative contract. A declaration, a type name, or a
historical proposal is not evidence that a mechanism actually provides
the required semantics.

If a suitable existing mechanism suffices, use or improve its owner-local
public expression. A new mechanism requires a demonstrated deficiency in
the available lawful paths. A missing or contradictory contract must be
resolved through its owning authority, not by an implementation choosing
its own semantics.

### 6.4 Form the candidate public contract

Express the complete consumer workflow as it would be used under the
candidate design, including the necessary setup, integration, success and
failure paths. Compare it with the real baseline at equivalent behavior,
not with a weakened example. Distinguish proposed signatures or design
illustrations from currently supported, runnable API usage.

Account for the relevant simple, composed and dynamic cases before
committing to a mechanism. In particular identify:

- who owns each state and relation, and which facts the caller must know;
- how the target is addressed and when its validity is established;
- when an operation is admitted, executed, settled or refused;
- what changes, what stays unchanged, and what work is incurred;
- how independent instances compose and how lifetimes terminate;
- how the contract interacts with existing APIs and supported targets.

Do not select a new Screen model, state model, event system, widget identity
representation or component lifecycle solely because it produces an
attractive counter example. The chosen design must justify each affected
contract independently and as part of the whole.

### 6.5 Reconcile the design before implementation

Use the smallest owner-correct normative change that fully satisfies the
authorized objective. Existing contracts govern unless their actual scope
requires a new provision or amendment. A specification boundary follows
semantic ownership, not a desire for a fixed number of documents.

A new technical SPEC or amendment MUST state its exact scope, dependency
and compatibility boundary; the contract, affected owners and phases;
supported outcomes and failures; and proportionate acceptance evidence.
Any contradiction, supersession, added capability or compatibility change
must be explicit and resolved by the appropriate authority. Do not silently
reinterpret old language to make a new mechanism appear authorized.

Technical design acceptance selects a contract, not implementation details
that can safely remain internal. Where the semantics are already settled,
implementation may resolve ordinary implementation choices without creating
a second design authority. Where semantics are not settled, implementation
does not settle them by accident.

### 6.6 Implement and qualify the complete consumer improvement

Implement the accepted contract through the legitimate owners. Preserve
existing working functionality within the authorized scope. Update affected
public item documentation, guides and examples under HAL-309, and use the
same consumer workflow to verify the result.

The result must improve the identified consumer deficiency, not merely
implement a new abstraction. If the proposed design introduces obligations
or regressions that negate the improvement, reject or correct it before
completion. The public path and the engine's behavior must both be qualified.

## 7. Paired qualification

Evaluate the affected public operations between two design poles: the
minimal independently usable workflow and the same operations inside a
complex, independently composed, dynamically changing application.

### 7.1 Minimal pole

The minimal workflow is a standalone application containing a Button and a
Label in a container. Activation of the Button changes a count and updates
the existing Label's text. Creation, initial configuration, composition,
event or action handling, ordinary update, relevant failure handling,
retained identity and invalidation are part of the workflow.

For the applicable change, examine the full consumer program and its
necessary knowledge. Preserve the original legitimate behavior, including
configuration and error semantics; do not make a candidate appear simpler
by omitting them. An ordinary operation must not require the consumer to
adopt machinery relevant only to large applications.

This is a conceptual qualification obligation, not a requirement to use
the counter example for every unrelated public API. Where the operation is
not represented by this counter, select the smallest complete supported
workflow that exercises it.

### 7.2 Terminal pole

Exercise the relevant behavior in the following circumstances, within the
actual supported scope of the operation:

| Dimension | Required design question |
| --- | --- |
| Independent composition | Can separately authored parts be nested and reused through their declared contracts without requiring knowledge of host-private topology or unrelated runtime machinery? |
| Multiplicity and heterogeneity | Can several independent instances of the same type and runtime-selected instances of different supported types coexist without accidental coupling? |
| Dynamic topology | What happens when instances, child relationships or required structural roles are created, removed, replaced or changed through their lawful lifecycle? |
| Identity and lifetime | What happens when an identifier or deferred operation survives removal, slot reuse, replacement, navigation or a change of domain subject? |
| Shared and local state | Can several presentations of shared domain data retain independent presentation and editing state, with explicit synchronization where requested? |
| Asynchrony and causality | Can operations be associated with the correct request, owner, subject and revision across out-of-order results, cancellation, sustained ingress and teardown? |
| Interaction continuity | Do unrelated updates preserve lawful focus, capture, selection, editing, IME, scrolling, animations and overlay state? How are genuine invalidations settled? |
| Action and communication scope | Do requests reach the qualified owner and subject through the applicable mechanism, including deferred execution, refusal, closure and independent recipients? |
| Screen and window integration | Does the design respect the supported navigation lifecycle, distinct instances, interaction-domain isolation, explicit addressing and closing/closed states? |
| Failure and resources | Is partial initialization or recoverable failure observable and owner-correct? Are resources, subscriptions and pending work bounded and retired appropriately? |
| Retained performance | Does ordinary change incur only justified work, including dependency-driven propagation, with no uncontrolled feedback or avoidable whole-application work? |
| Evolution and extensibility | Can a reusable part change its internal composition or use an admitted custom widget or renderer without exposing implementation details to its consumers? |
| Environment | Do supported changes of theme, scale, localization, visibility and platform retain their declared semantics without unrelated state loss? |

A design must consider relevant intersections of these dimensions, not
just their isolated happy paths. In particular, consider a live component
E1 that is removed while an edit draft, a queued request and background
results remain. A new component E2 of the same type mounts for another
subject, reusing storage, and encounters an initialization failure. A
result valid for an old data revision and a notification intended for E1
arrive while another receiving window closes. E3 subsequently opens the
original subject. Distinguish domain-owned work that may lawfully survive
from expired presentation-owned authority. No delivery to a replacement
may follow solely from equal type, key, subject or storage slot. Domain
revision and conflict policy remain the application's responsibility.

Use legal phase and interaction orderings; do not construct impossible
simultaneous states to prove a contract. Where the requested composition,
operation or target is not currently supported, identify the precise
boundary rather than asserting conformance, demanding an unauthorized
feature, or assuming the boundary will disappear.

The SRW reference contains the larger compound scenario and independent
development setting. It supplies test ideas, not additional law. Neither a
complete SRW application nor a particular stress fixture is mandated by
this SPEC. The applicable technical contract must specify its own decisive
witnesses and coverage.

### 7.3 Local behavior within large composition

When a public contract is intended for reusable parts, qualification must
include its ordinary operation in a representative independently authored
composition, not only as the root of a minimal application. Compare the
necessary code and declared dependencies of the local operation.

A component author must not need to understand the full application's
topology, number of windows, unrelated instances or private frame machinery
merely to perform a lawful local update. A host may legitimately supply
explicit integration context and application dependencies. What matters is
that these express the actual contract, rather than compensate for
framework internals leaking into the component.

A design that makes a small operation correct only in an isolated example,
or makes that operation adopt the full complexity of an advanced workflow,
does not meet the paired requirement.

## 8. Acceptance and evidence

### 8.1 Design acceptance

For the affected scope, the design must establish:

- **Purpose:** a real supported workflow or explicitly authorized extension,
  its observable deficiency and intended outcome.
- **Authority:** the effective existing contract and lawful owner, with
  every required change or unresolved conflict identified.
- **Public expression:** a complete consumer use of the proposed contract,
  its necessary decisions, integration and failure behavior.
- **Correctness:** identity, ownership, lifetime, phase, interaction and
  retained semantics preserved or explicitly amended under their authority.
- **Composition:** relevant multiplicity, dynamic topology, scope,
  dependency and compound cases accounted for.
- **Cost:** necessary runtime and consumer obligations identified; justified
  reuse or introduction of mechanisms; no false simplicity or implicit work.
- **Compatibility:** explicit treatment of existing public capabilities and
  callers, including affected independent and heterogeneous consumers.
- **Qualification:** concrete, observable success and adverse-case witnesses
  for the accepted scope, including the relevant paired design poles.

Design acceptance is not evidence that the implementation already satisfies
these criteria. A counterexample under an admitted scope blocks acceptance
of the affected claim until it is resolved.

### 8.2 Implementation qualification

Assess the delivered contract at its actual revision, through the ordinary
public path. Use the original baseline workflow and equivalent post-change
workflow, including relevant success, repeated use, invalid targets, failure
and lifecycle cases. Preserve application behavior and distinguish actual
improvement from omission of functionality or error handling.

Use focused source inspection, executable tests, appropriate native and
browser runtime evidence, and performance measurements where required by
the governing contract. Use external-consumer compilation and execution
where necessary to establish the promised public path. Compile-failure
witnesses can establish a static restriction when that restriction is part
of the claim; they do not prove dynamic validity or runtime behavior.

For affected cross-window, platform, rendering, interaction or timing
claims, the evidence must exercise the relevant execution boundary.
A headless test, source inspection or successful compilation does not
establish presented pixels, physical interaction, platform parity or
end-to-end behavior outside its actual proof.

For claimed performance improvements, compare equivalent work, relevant
resource use and affected execution counts or timings. Use the owning
performance and invalidation requirements, not a new universal complexity
bound. Do not count shifting work elsewhere, dropping required effects or
weakening fidelity as an improvement.

Record each material obligation as satisfied by the stated evidence,
failed, unverified, unsupported, or not applicable with its reason. Failed
or missing required evidence, including absent support for an explicitly
authorized outcome, blocks the corresponding completion claim. Unsupported
exploratory dimensions are not silently counted as passing and do not by
themselves require new product scope.
Evidence collection must remain proportional; do not duplicate already
valid proof or require unrelated tests merely because a broad scenario
contains them.

### 8.3 Developer experience is an observable result

Compare the before and after consumer obligations, not just source line
count. For the actual workflow, identify the concepts a developer must
learn, types and conversions to understand, ownership or lifetime checks
to perform, state to maintain, configuration to repeat, error paths to
handle, and private implementation details that must be understood.

A claimed improvement must remove or clarify the demonstrated avoidable
burden without transferring it to another consumer boundary, expanding
hidden runtime work, introducing accidental coupling or removing legitimate
control. Necessary semantic decisions must remain visible.

No fixed numeric DX score, line-count target, mandatory syntax or number
of abstractions is adopted. Use concrete workflows and identifiable
obligations as the evidence, and explain genuine trade-offs.

### 8.4 Documentation qualification

HAL-309 governs the documentation system; HAL-000 section 11 and HAL-003
retain their respective authority. Preserve the distinction between
normative design, implemented behavior, example and executable evidence.

Document the normal supported path with complete usable examples, public
item descriptions and connective guidance appropriate to the workflow.
Where a consumer must understand a limitation or choose a policy, make
that requirement discoverable at the relevant point. Do not document a
workaround as the preferred architecture without identifying its status
and justification.

Qualify examples against their identified source or published package
revision and target, as applicable. A speculative API may be discussed
as a proposal but not presented as runnable usage. Do not claim that a
new design, example or qualification result applies to a released crate
that does not contain it.

## 9. Research map and progression

The following areas organize the investigation. They do not establish
nine mandatory SPECs, a new ownership hierarchy, or a fixed implementation
sequence independent of actual findings.

| Area | Questions to resolve in the owning contracts |
| --- | --- |
| Design foundations | The objective, design and qualification criteria established by this SPEC. |
| Typed widget access | Construction, identification, typed observation and mutation, concrete mount validity, errors and invalidation. |
| Component composition | Independent authoring, nested and heterogeneous composition, encapsulation, declared dependencies and reuse. |
| Lifecycle and dynamic composition | Initialization, mounting, replacement, removal, partial failure, dynamic structure and resource retirement. |
| Application state and data flow | Domain and local state, shared presentations, drafts, value transfer, asynchronous ingress and appropriate change propagation. |
| Events, actions and communication | Ordinary events, primitive values, semantic actions, explicit recipients, deferred settlement and cross-domain signaling. |
| Application, Screen and Window integration | Existing application entry, navigation, instances, nested composition, MWA, interaction isolation and supported target boundaries. |
| Public API quality and diagnostics | Idiomatic Rust, consistency, discoverability, error behavior, compatibility and the necessary internal quality. |
| Documentation and qualification | Public item docs, guides, examples, independent consumer workflows and evidence. |

The initial consumer investigation starts with ordinary widget creation,
composition, retained access and updating existing widget values. It must
consider the affected aspects of lifecycle, independent instances,
heterogeneous storage, existing application integration and retained
invalidation before selecting an API. It does not authorize a particular
typed handle, a replacement Screen trait, or a new message or component
system in advance.

Investigate the real consumer workflows, then design the API and reconcile
the affected authorities. Author technical SPECs or amendments for the
actual contract gaps and decisions; implement and qualify coherent
improvements under the accepted contracts. Related areas may be resolved
together where they share a genuine semantic dependency. Unrelated or
already settled work need not wait for the full program to be specified.

Do not treat this research map as a mandate to design all mechanisms before
delivering any useful improvement, nor allow an isolated implementation
shortcut to determine the public architecture by precedent.

## 10. Explicit exclusions

This SPEC does not authorize:

- a new runtime, parallel identity, action, signal, invalidation or
  lifecycle authority;
- relaxing the Constitution, weakening governing widget policies, or
  silently reassigning ownership;
- forcing consumers into a particular application architecture or
  introducing a global store, binding graph or plugin infrastructure;
- implementing SRW or its unsupported application capabilities;
- removing or restricting working capabilities or using an incomplete,
  feature-gated substitute as the accepted improvement;
- documentation-only or syntactic changes presented as a correction of an
  actual unsolved contract or implementation defect;
- an implementation, migration, release, or compatibility break solely
  on the basis of these design foundations.

The absence of implementation authorization here is not an instruction to
defer an independently authorized, lawful correction. It establishes the
boundary between general design criteria and the concrete technical
contract needed for new behavior.

## 11. Constitutional consistency

This SPEC does not amend HAL-002. The following matrix records the
relationship of its design requirements to the existing pillars.

| Pillar | Consistency |
| --- | --- |
| A - Retained-mode ownership | Composition adds no owner of mounted widget instances. Existing WidgetTree authority and structural contracts remain controlling. |
| B - Explicit phase separation | Convenience APIs must retain legal mutation, event settlement and frame boundaries. |
| C - Identity through IDs | Static typing does not replace stable identity, scope or mount validity; persistent cross-widget references are not admitted. |
| D - Pure data in, explicit actions out | Application data and semantic decisions remain with their owners; existing value-transfer and action contracts remain controlling. |
| E - GPU-first rendering | Retained updates, layout, composition, deterministic scene construction and renderer authority remain intact. No per-event forced presentation or hidden renderer control is introduced. |
| F - Engine sovereignty | No OS, application convenience layer, ambient context or component acquires semantic authority belonging to the engine. |

All existing permanent prohibitions remain in force. Any actual future
constitutional amendment must independently comply with HAL-002A.
The design-policy status of this document asserts no new runtime
implementation and no conformance result for the overall DX program.

## 12. Public API and diagnostics qualification - 2026-12-03

**Status: Binding refinement of INV-406-06/07/10 and section 8.**

This section makes the public-quality criteria concrete without creating a
second API/diagnostics authority. Individual technical SPECs still own exact
types, outcomes and behavior. Source examples below refer to revision
2a8fb722de2a4aa22faf5235b5c84ea0ec2e220f.

### 12.1 Required public operation facts

For each new or materially changed public operation, its owning contract and
rustdoc must make these applicable facts recoverable:

| Fact | Required information |
| --- | --- |
| Identity | What the argument identifies; which lifetime/scope it belongs to; whether replacement preserves it. |
| Ownership | What is moved, borrowed, retained or merely observed, including callback captures. |
| Execution | Which existing owner and phase admit the operation; whether an intent is queued or an effect occurs now. |
| Result | What success proves, ordinary absence/refusal, any partial effects and resource disposition. |
| Invalidation | Which owner reports real effects and when retained output becomes current. |
| Cost | Material allocation, erasure, lookup, copying, queueing or wake behavior; no unmeasured "zero-cost" claim. |
| Compatibility | Existing consumers and capability paths preserved; any actual source or semantic migration identified. |
| Qualification | Complete normal use and the adverse boundary needed to establish the claim. |

Do not force all these facts into every function name or parameter list.
Use ordinary Rust types and item documentation. The goal is a locally readable
contract, not a universal descriptor object.

A type parameter should preserve information the caller already knows, not
force the caller to spell unrelated engine types. An erased boundary is
appropriate for actual heterogeneous storage; its checked recovery and
remaining runtime errors must remain explicit.

New generic handles must not acquire accidental Clone/Eq/Hash/Send/Sync bounds
from the referenced widget type when their owner contract promises metadata
semantics. Conversely, an API must not promise cross-thread UI access merely
because an identity value is Send. Qualify the actual bounds in an external
consumer context.

### 12.2 Error and diagnostic contract

**INV-406-ERR.** A failure must be distinguishable when its difference changes
the consumer's lawful next action.

| Condition | Contract and handling distinction |
| --- | --- |
| Ordinary absence | Option or the owning typed absence outcome where absence is expected; no fabricated default object. |
| Stale/retired target | Explicit retirement/cancellation outcome where the owner admits it; never resolve a successor by numeric slot or current focus. |
| Wrong tree/type/owner | Diagnose the actual integration mismatch; do not silently classify every failure as harmless retirement. |
| Wrong phase or missing required context | Identify the required operation boundary; do not perform a delayed hidden retry. |
| Unsupported operation | State the capability boundary; no successful no-op masquerading as support. |
| Domain validation/conflict | Preserve the application's outcome and original subject; do not convert it into a framework access error. |
| Partial application | Report actual completed effects and remaining failure; no rollback or replay promise without an owning transaction. |
| Hard invariant | Preserve existing all-build seal/construction/identity failures; no catch-and-continue policy for arbitrarily mutated state. |
| Intentional transport drop | Preserve the exact owning policy, including HAL-162's release behavior; this section does not mandate logging or side effects for every drop. |

New recoverable error types at ordinary public fallible boundaries implement
Debug, Display and std::error::Error and preserve an underlying cause where
one exists and the owner permits it. Machine handling uses the declared
variants/outcomes, not parsing Display strings. Do not combine independent
subsystems into one global error enum merely to meet this requirement.

Diagnostics identify the operation, relevant type/scope/lifetime condition and
the next lawful boundary where that is actionable. They do not dump model
contents, full text edits, secrets or raw internal pointers. Existing tracing
and error propagation are sufficient; no second global logger is introduced.

Actual examples illustrate why one blanket return convention is insufficient:

- [WidgetTree::node_mut](../../src/core/widget_tree.rs) returns Option for
  missing storage. That legacy surface alone cannot explain a typed mount
  mismatch; HAL-407 supplies a separate checked contract.
- [WidgetAvailabilityError](../../src/core/widget_availability.rs) already
  distinguishes unavailable tree/target, unsupported widget/read-only and
  obsolete mount. Preserve those semantic distinctions rather than collapsing
  them into an uninformative boolean.
- [SignalBus::enqueue](../../src/core/signal_bus.rs) returns false when an older
  envelope was dropped while accepting the new one. Documentation must state
  that exact meaning; false must not be reinterpreted as "nothing enqueued".
- HAL-410's additive construction bridge preserves old implementations but
  moves the missing-both-overrides diagnostic to runtime. That explicit
  tradeoff must not be advertised as an unchanged compile-time guarantee.

No bulk renaming, enum migration or release change follows from these examples.
Correct a public shape in the owner unit that has established the real problem
and compatibility boundary.

### 12.3 Compatibility and evidence

"Additive" is not automatic proof of source compatibility. Check external
implementors, trait object use, type inference, method resolution, exhaustive
matches where relevant, feature/target combinations and legitimate erased
consumers affected by the actual change. Do not broaden the test matrix to
unrelated capabilities.

Use a compiling external consumer to establish imports, public visibility,
trait bounds and required context. A compile-failure witness establishes only
the static restriction it exercises. Retired mounts, wrong-tree handles,
phase refusal, cleanup and invalidation still require their real owner paths.

Keep code safety and public ownership separate from syntax convenience.
New unsafe code, implicit authority or a global registry cannot be justified
solely by making a sample shorter. Internal implementation quality is
qualified through clear owner boundaries, reuse of the real identity/effect
mechanisms, bounded resource behavior and relevant failure paths. A style-only
rewrite is not an internal-quality result.

### 12.4 Human and tool qualification

The public API must be usable by an experienced Rust developer through its
ordinary imports, rustdoc, supported examples and guide path. Knowledge of
private doctrine, source internals or a previous design conversation is not a
precondition for routine use.

An agent successfully reconstructing the design from the repository is not
evidence that a human can discover the API. An actual human review must be
identified as such; an agent-authored exercise must not be reported as one.
Record the concrete missing concept, error, documentation detour or unsupported
step, rather than inventing a universal DX score.

HAL-309 owns the corresponding documentation and learning qualification.
The technical owner remains responsible when a clear guide exposes an
unnecessary API obligation that documentation cannot remove.

## 13. Adopted family map - 2026-12-03

This table maps the nine research areas to their current owning documents.
It is not a second guide index, an implementation-status registry or a claim
that every investigated capability is delivered.

| Research area | Adopted contract and present boundary |
| --- | --- |
| Design foundations | HAL-406, including the public API/diagnostic qualification above. |
| Typed widget access | [HAL-407](SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md), with scoped HAL-087/HAL-354 references; additive API awaiting implementation. |
| Component composition | [HAL-408](SPEC-HAL-408-Component-Composition-and-Lifecycle.md); ordinary independent Rust composition, no mandatory component runtime. |
| Lifecycle and dynamic composition | HAL-408; actual tree lifecycle, candidate cleanup and explicit resource ownership. |
| Application state and data flow | [HAL-409](SPEC-HAL-409-Application-State-and-Communication.md), with the scoped HAL-207 amendment; domain/draft/request ownership and projection. |
| Events, actions and communication | HAL-409 integrates the existing HAL-020 and HAL-161/162 owners without introducing another bus. |
| Application, Screen and Window integration | [HAL-410](SPEC-HAL-410-Application-Screen-and-Window-Integration.md), with the scoped HAL-018 amendment; exact mount bridge/modal update and explicit retained-child-window gap. |
| Public API quality and diagnostics | HAL-406 section 12; individual exact failure types and effects stay in their technical owners. |
| Documentation and qualification | [HAL-309](SPEC-HAL-309-Documentation-System.md) section 17 and the paired witnesses in each technical SPEC. |

The reusable source mechanisms, accepted new design and qualified runtime
remain separate. In particular:

- Full retained child-view attachment requires the owner reconciliation
  identified in HAL-410 section 5.2. Existing MWA foundations remain intact;
  the higher-level capability cannot be counted as delivered.
- HAL-410 §3.1 (2026-12-27) supersedes the legacy always-rebuild default.
  Structural requests stay explicit. Always-rebuild remains an explicit
  Screen override. No automatic scheduler is introduced.
- Transactional preservation of an old Screen on failed replacement is not
  supplied by the existing remove-before-build path. If required for a real
  workflow, it needs its own candidate/publication contract.

These are explicit limits of this family, not hidden implementation choices
delegated to an executor. The bounded accepted improvements can be implemented
and qualified without claiming the entire stress scenario has been solved.
