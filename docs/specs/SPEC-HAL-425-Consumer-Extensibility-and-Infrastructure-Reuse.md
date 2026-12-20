# SPEC-HAL-425: Consumer Extensibility and Infrastructure Reuse

- **Author:** JC
- **Date:** 2026-12-20
- **Status:** Binding - architectural design and qualification requirements. No new runtime capability or implementation is adopted here.
- **Layer:** Consumer-facing extension design.
- **Depends on:** HAL-002, HAL-002A, HAL-406 and the effective governing contracts of each extended capability.
- **Scope:** Application-authored custom widgets, components, interaction behavior, appearance systems and specialized rendering built directly on Halcyon's ordinary public contracts.

## 1. Purpose

Halcyon is a general-purpose GUI framework for application developers.
An ordinary application developer must be able to create a widget comparable
in sophistication, correctness, performance and integration to a framework
widget, directly within an application, with minimal unnecessary ceremony.
Maximum reuse of relevant existing Halcyon infrastructure is the highest
and non-negotiable design priority of this initiative.

This extends the design objective of HAL-406 to application authors creating
their own widgets, components, presentations, interactions and rendering
solutions, not merely users of supplied widgets. Independent widget libraries,
component kits, theme packs and design systems are valuable consequences
of the same supported capabilities, not the primary architectural driver.
Do not introduce library-oriented abstraction layers, packaging requirements,
registration mechanisms or architectural responsibilities solely to support
a hypothetical extension ecosystem. A closed collection of predefined
controls, or an API that permits external drawing while requiring the consumer
to recreate the retained interaction and rendering machinery, does not satisfy
this purpose.

The unit of reuse is an actual capability with its established semantics,
ownership and execution contract, not an internal Rust type or its visibility.

## 2. Scope and canonical authority

HAL-406 continues to own general API design, documentation, diagnostics and
paired qualification. This SPEC owns only the additional extensibility
requirements below. HAL-002 remains supreme. Existing technical SPECs own
behavior, identities, lifetime, phases, admission, resource ownership and
failure disposition. Their current status and scoped amendments retain their
meaning; this document adopts no inactive clause.

This document authorizes neither a generic new runtime nor a public API merely
by naming a desirable capability. An extension contract, including any required
change to a current lock or allowed participant family, belongs in its actual
owning SPEC or a precisely scoped companion amendment. The applicable technical
contract must establish the concrete public expression before implementation.

## 3. Definitions

- **External consumer:** ordinary application or other consumer Rust code
  using the public Halcyon package. It may be compiled directly as an
  application or example target, or in a separate consumer workspace; it
  does not possess crate-private access, privileged framework registration,
  test-only injection or permission to patch Halcyon.
- **Framework capability:** an existing implemented mechanism, with the
  effective normative contract and actual execution path that make its
  behavior possible.
- **Reuse:** the external implementation participates in, delegates to,
  composes or configures that same mechanism under its supported contract.
  Reimplementing the mechanism outside the framework is not reuse.
- **Specialization:** consumer ownership of additional local semantics,
  policies, content, presentation or algorithms, integrated through an
  admitted framework boundary.
- **Comparable built-in:** the existing framework implementation or capability
  exercising the same relevant operation and guarantees. Comparison does
  not require two visually identical widgets or identical domain semantics.

These terms do not introduce new runtime entities.

## 4. Invariants

### INV-425-REUSE - Existing infrastructure first

For every proposed extension, identify the mechanism used by Halcyon's own
components for the corresponding operation. Consumers MUST be able to reuse
that mechanism to the extent required by an admitted external workflow,
rather than reconstructing its framework-owned responsibilities.

Assess the actual source, effective SPEC and complete consumer use before
selecting the public expression. If a capability is already appropriately
available, reuse it unchanged. If only admission or public expression is
missing, extend that boundary. Where reuse requires separating a local policy
from common execution, refactor the common implementation under its existing
owner and make both the built-in and the external workflow use it. A genuinely
missing mechanism requires its own justified contract.

Copying a private state machine into an external example, providing an
independent replacement implementation, or exposing a struct without a lawful
integration route does not satisfy this invariant.

### INV-425-LEVELS - Independent levels of specialization

The consumer model MUST admit independently useful levels of specialization:

1. Configure and replace the presentation of existing controls without
   reconstructing their behavior.
2. Compose existing controls and independently authored components.
3. Implement a new ordinary Widget, including its own layout, logical
   presentation, local semantic state and interactions.
4. Compose or specialize shared behavioral and data mechanisms for new
   controls, including appropriate selection, scroll, editing, motion and
   virtualized content.
5. Produce specialized rendering with the existing ordinary drawing,
   resource and custom-render participation boundaries.

These are capabilities, not prescribed classes, wrappers, traits or mutually
exclusive Widget categories. A consumer may combine relevant levels. A higher
level MUST NOT be an artificial ceiling on a lawful lower-level capability.
Additional obligations follow actual new semantics or resource ownership,
not an arbitrary distinction between built-in and external code.

The purpose of level 1 includes materially different visual presentations,
not merely changing a color or consuming a fixed stock skin. HAL-012 owns the
appearance value boundary. A change to the set of admitted appearance
capabilities or to the relationship of behavior and visual production requires
its exact owner contract. Finite existing skin contracts do not establish
completion of this level.

### INV-425-OWNER - Extension without authority transfer

An external widget is an ordinary participant of the existing retained engine.
It does not acquire another tree, scheduler, input resolver, focus or capture
authority, semantic action executor, layout phase, frame clock, renderer graph
or compositor by being extensible.

Expose bounded declarations, requests, local reusable mechanisms, scoped
contexts and existing owner-qualified results as appropriate to the capability.
The extension owns its local state and domain meaning. The existing engine
owner admits and settles framework effects. Actual phase, mount, domain,
target and resource qualifications remain mandatory. No public visibility,
numeric identifier, type match or consumer-supplied assertion substitutes for
owner-issued evidence.

A protected internal role is not a consumer extension point merely because an
implementation type is reachable. Conversely, a type's location inside the
framework is not a justification for withholding a legitimately reusable
mechanism. If a restriction blocks the objective, establish its purpose and
amend the actual owning contract where necessary. Do not silently relax the
restriction or declare a weaker substitute sufficient.

### INV-425-COMMON - Built-in and external integration

New public extension contracts MUST operate through the same actual owners
and framework guarantees as their comparable built-ins. An ordinary external
participant receives neither weaker identity/lifecycle semantics nor a
separate implementation of routing, retirement, retained work or publication.

Preserve specialized owner-specific guarantees where they apply. Common
behavior does not imply a universal semantic policy: press-release activation,
selection-on-press, text editing, gestures and domain-specific commands retain
their actual distinctions. A shared implementation must be reusable without
forcing an unrelated widget to adopt one of those policies.

The ordinary path does not require feature flags, a private registration list
of consumer types, or change to Halcyon every time an application introduces
a conforming participant. Where an exact admitted role cannot yet
meet this requirement, its limitation remains explicit pending owner
reconciliation.

### INV-425-PRESENT - Presentation and behavior remain separable

A visual customization MUST preserve the semantic state, identity,
interaction, focus/capture, selection, editing and action contracts of the
behavior it retains. Visual facts are obtained from their legitimate owners;
visual production cannot fabricate semantic authority. Reuse the canonical
appearance, text, drawing and retained resource mechanisms under their
respective contracts.

For new consumer-owned component roles, including repeated painted parts,
use HAL-012's declared component/part and independent-fact model. Styling a
part does not create an input target, logical member, lifecycle or child
widget. Changing a live configuration must follow HAL-012 and HAL-354's
coherence and actual-effect rules. Live theme/style switching is a consumer
workflow of this initiative, not the limit of extensibility.

### INV-425-PERF - Retained and scaled operation

The extension path MUST preserve the applicable performance locality and
resource contracts of the mechanism it reuses. An external participant must
not have to enumerate all domain items, rebuild unaffected mounts, invalidate
unrelated local fragments, run its own frame loop or copy framework-owned
resources merely to obtain a capability that the corresponding built-in
already performs without those costs.

This requirement concerns equivalent work and legitimate dependencies.
Different domain algorithms, additional presentation or explicitly required
computation can have different costs. No unmeasured zero-cost, constant-cost
or universal performance equivalence claim follows.

### INV-425-PUBLIC - Complete supported consumer expression

The normal external use MUST be expressible through documented production
public contracts. Its integration must account for construction, binding,
ordinary operation, refusal, cancellation, change, independent instances and
retirement as relevant. It must not depend on private topology, direct
implementation-state mutation, test-only access, synthetic authority or
special cooperation from Halcyon's maintainers for each external type.

Follow INV-406-01 through INV-406-10, INV-406-ERR and HAL-309. A public symbol
that cannot complete the required workflow establishes neither support nor
completion.

## 5. Existing architecture and progression

The source assessment at master aae3003f8dd47e3610766e2c3e5633c53d5231b8
(halcyon-rs 0.282.0-beta), recorded 2026-12-20, establishes the following
starting decisions. This is a research baseline, not a normative override of
the referenced contracts or a claim of full implementation.

| Area | Reuse decision and remaining boundary |
| --- | --- |
| Identity, composition and retained effects | Use ordinary Widget, WidgetTree, HAL-407 checked handles, HAL-408 composition and HAL-354 invalidation. Do not introduce a second component runtime, identity or cache. Sealed lowering and structural roles retain their owners. |
| Layout, hit testing, capture, focus and gestures | Use the actual contexts and global-per-domain engine adjudication under HAL-128, HAL-141 and HAL-328. External gesture declarations already participate. The fixed availability adapter and discrete activation integration leave a material consumer gap. |
| Actions and value transfer | Reuse HAL-020/A-D and HAL-207; Widget action providers and local requests exist. Fixed Button/DropdownMenu presentation admission does not yet establish equivalent external presentation binding. |
| Selection, scrolling and virtualization | Reuse ordered selection, ScrollArea and the actual geometry/data mechanisms. External viewport and prepared resident-scale operation require investigation of the existing input projection, HTS, CMS, window and topology engines; an enumerated generic projection is not parity evidence. |
| Closed table and editor roles | HAL-192/193, HAL-101 and HAL-391 retain their actual locks. Existing display-only CellPainter and expanded-detail admissions are narrow. Do not expose protected row, resident or delegated editor internals as a substitute for reusable infrastructure; reconcile the exact substrate or role authority required by an independent consumer. |
| Appearance and live configuration | HAL-012 already defines the custom-component and repeated-part contract. Reuse current configuration, facts, value preparation, resource and retained owners. Button's validated runtime replacement is a concrete implemented profile; generic role resolution and proportional whole-theme changes are not established. |
| Text, images, animation and ordinary drawing | Reuse text shaping/selection/edit operations, Timeline, PaintSink, scene identity and admitted Image bindings. Distinguish finite payload/role admission from a missing mechanism. Existing standalone editor composition remains valid; general mounted delegated-editor qualification is separate. |
| GPU and specialized rendering | HAL-295A and HAL-266A already authorize independent offscreen participants through ordinary runtime resources, per-target preparation, publication and Image composition. Preserve renderer-private work and target ownership. Use these mechanisms before considering new GPU integration; novel materials, shaders or producer privileges beyond the existing admission require governing-owner reconciliation. |
| Semantics and accessibility | Existing action and text facts do not establish a generic accessibility projection. HAL-125's implementation boundary must first be established; do not make a new consumer-only accessibility authority. |

The initial implementation sequence addresses shared ordinary control
participation (availability/retirement, then relevant shared activation
behavior and action presentation), appearance contracts and ordinary
application composition, followed by additional high-complexity reusable data,
editing, animation, semantic and rendering capabilities based on the actual
gaps. Independent owner units may proceed when their dependencies are ready.
This sequence is not an exhaustive feature list or a requirement to redesign
already working public mechanisms.

A change required only to reconcile a source/document discrepancy is scoped
to its effective owner; do not use this initiative to reopen unrelated
historical work. HAL-424's held candidate is not the supported baseline.

## 6. Qualification

### REQ-425-EXTERNAL

For each material capability extension, qualify a representative ordinary
application workflow using supported public imports. An ordinary application
or Cargo example target compiled as a consumer of the public library suffices;
a separate consumer workspace or independent library may additionally be
used when it demonstrates a meaningful capability. No mandatory independent
library, packaging arrangement or extra registration follows. No crate-private
import, special framework patch or harness-only capability may stand in for
the promised public path. Internal tests may establish owner invariants,
but do not substitute for actual application use. The representative workflow
must establish that the developer can express the intended extension directly
with minimal unnecessary ceremony and maximum reuse under INV-425-REUSE.

### REQ-425-PARITY

For the specific workflow, identify the comparable built-in operation, the
actual shared implementation, the semantic decisions that remain with the
external author and the framework operations the author no longer must
recreate. Execute equivalent behavior with the relevant real owner. Exercise
independent instances and lifetime/failure boundaries under HAL-406's paired
qualification. A new component does not have to use unrelated capabilities
merely to satisfy a universal demonstration checklist.

For behavior-preserving replacement, establish actual unchanged behavior
through the changed appearance. For a virtualized control, establish the
relevant bounded work and resident/lifetime guarantees at comparable data
scale. For render specialization, establish the admitted resource, target,
publication, retained scene and retirement behavior. Measure the applicable
work and cost at the real boundary when parity is claimed. No compile-only or
pure reducer result is evidence of full mounted behavior.

### REQ-425-COVERAGE

The program is complete only when the material capabilities required by the
authorized extensibility objective have been addressed through supported
public contracts and their corresponding qualification. A successful example
of one profile does not close an outstanding capability gap. Maintain the
distinction between available, qualified, intentionally owner-protected and
unresolved capability. Any material restriction still blocking an authorized
consumer workflow requires resolution or a Primary disposition based on
the actual governing contract; it is not implicitly waived by this SPEC.

Do not replay already valid evidence for unaffected contracts. Evidence is
proportional to the actual new capability and affected owners.

## 7. Constitutional consistency

| Pillar | Consistency |
| --- | --- |
| A | External widgets are owned by the existing WidgetTree; no second retained hierarchy. |
| B | Extension callbacks, effects and preparation obey existing phase boundaries. |
| C | Identity, scope and mount lifetime use existing owner-issued metadata. |
| D | Consumer domain state remains local; requests use explicit existing action/value paths. |
| E | Ordinary extensions emit pure presentation; admitted offscreen GPU work is subject to existing publication and renderer boundaries. |
| F | The engine owns semantic input routing, capture, focus, layout, frame timing and composition; a public extension receives only its declared participation authority. |

No constitutional amendment follows. All permanent invariants and the
HAL-002A amendment discipline remain binding.
