# Halcyon Canonical Appearance — recorded design intent

**Author and final owner:** JC; final decision and veto remain with JC.  
**Recorded:** 2026-10-29  
**Status:** NON-BINDING DESIGN-INTENT — agreed product/design direction only.  
**Authority effect:** None. Not a Binding SPEC, constitutional amendment, adoption packet or implementation authorization.  
**Scope:** Quality of the canonical standard-control family, bounded styling and material/performance discipline. This is not an executable task or a claim of delivered appearance.

## 1. Purpose and provenance

Halcyon's standard controls should form a professionally finished, visually coherent system that is pleasant for sustained use without application-specific repair. Public styling should offer justified, maintainable variation without turning each standard control into an unlimited visual constructor.

This records the direction agreed with JC in the Halcyon conversation
and explicitly requested for preservation in the present documentation-only mandate. Conversation continuity supplies the design intent; accepted repository authority continues to govern behavior.

The visual reference is the recently generated **light professional Halcyon Showcase**, as described by JC. Its image bytes or a stable image attachment were not available in this unit. The description below preserves the reference without inventing an image path, extracting exact colors/radii or claiming an independent pixel review. A generated concept is not evidence that Halcyon renders that result.

Claim classification for the intended design below: **authority = draft-intent; implementation = unknown, not assessed here**. “Canonical” names the intended framework default family; it does not make this document canonical authority or verified guide reading.

## 2. Recorded visual direction

- **Surfaces:** calm, neutral light surfaces with a readable hierarchy between application structure, editable content and floating surfaces. Depth remains subtle and supports the content.
- **Geometry:** soft, moderate, hierarchical rounding. Related controls share a geometric character without forcing one radius onto fields, tags, thumbs, containers and popups. Nested boundaries should read cleanly.
- **Accent:** expressive, controlled blue for deliberate emphasis, with readable text and distinct semantic states. This records a visual direction, not palette values or a universal color constraint on product skins.
- **Material:** microgradients, delicate highlights and restrained material depth are welcome where they make a control clearer and more finished. They should not become conspicuous gloss, visual noise or a substitute for good proportions.
- **Affordance:** precise boundaries, balanced insets, typography and icons should make pressable, editable and selectable elements understandable at rest. Supported hover, press, focus, capture, selection, disabled and validation facts remain distinct under their existing owners.
- **Family coherence:** ComboBox, TextInput/TextField, TextArea, TagInput, DatePicker and Slider belong to the same visual system. These names identify design subjects, not new public API declarations. Editor faces, attached affordances, tag chips, popup/calendar surfaces, tracks and thumbs need related surface, edge, spacing and state treatment while retaining each control's own anatomy.
- **Quality boundary:** a polished individual Button or custom Showcase composition is insufficient. Ordinary canonical controls should look finished together on an ordinary surface and remain coherent in a complete application.

The light reference is an anchor for this direction. It neither selects the runtime startup theme nor removes other themes or accepted density/geometry behavior. No numerical token, radius cap, typography change or per-control visual recipe is adopted here.

## 3. Bounded styling and custom work

The framework takes responsibility for a complete canonical family. A consumer should not need to repair its standard controls before building a professional interface.

Styling is intended to expose a bounded set of meaningful, justified and supportable choices for product identity. Palette, contrast, typography, density and visual variants are subjects for owner-qualified review, not a newly admitted settings list. Their exact public surface remains undecided.

A small internal detail does not automatically deserve a public parameter. Independent knobs for every highlight, bevel, gradient, border, shadow and state combination would multiply maintenance obligations and undermine a coherent canonical design. Infinite CSS-like parameterization is outside this design intent. This does not select or prohibit an authoring frontend.

Principally different widget anatomy or presentation beyond an admitted component/material contract belongs in a developer-supplied widget or material through the existing lawful extension boundaries, rather than endless expansion of standard-control flags. Custom work preserves engine ownership, identity, phase, geometry, input and resource contracts; it does not establish a second semantic or GPU owner.

This boundary **does not revoke HAL-012 §1 and §16**: an admitted product skin may substantially change standard-control colors, rectangular materials, borders, content appearance and decoration while preserving semantics. A different permitted skin alone does not require replacing the semantic widget. The exact boundary between canonical variants and custom extensions needs a separate governing-owner decision before implementation or API restrictions.

“Canonical appearance”, “theme/appearance choices” and “custom widget/material” describe responsibilities here. They do not create three new subsystems, a registry, a resolver, a cache or a hierarchy.

## 4. Shaders, performance and lifecycle

Shaders are allowed as a design means; visual quality is not subject to a blanket shader ban. This is permission to consider lawful mechanisms, not execution admission for an arbitrary shader, material family, consumer, target or scale. Existing accepted renderer/resource and appearance boundaries remain controlling.

Assumed space complexity or VRAM cost should not impose an artificially primitive visual ceiling. They remain engineering quantities that must be understood and bounded for the intended target. This document does not establish that they are negligible, that a shader is cheap, or that future hardware removes lifecycle and resource limits.

Performance and lifecycle correctness are mandatory constraints of this direction. Any separately authorized realization needs evidence proportionate to its actual claims: preparation and replacement cost, CPU/GPU work, allocations and memory/VRAM growth, unchanged-state reuse, frame pacing and idle demand, resize/layout/scale changes, and retirement after replacement or unmount. No benchmark budget, cache architecture or new measurement task is assigned here.

**SPEC-PM-022 is a mandatory prevention/review reference for this direction under JC's present mandate.** Its repository status remains **Proposed pathology record pending Core Architecture review**; this note does not adopt it or give it independent execution authority. Its already accepted owning contracts remain binding.

In particular, preserve the distinctions recorded by PM-022:

- immutable generation content **C**, complete current target eligibility **K**, and actual registered generation **G**;
- preparation/request acceptance, genuine admission, current publication/commitment, produced output, submission, completion and native display;
- independently settled producer-write, CPU-use and GPU-sampling obligations before safe retirement.

Matching content is not current-target evidence. Queued production is not Ready. Valid current placement and complete supported output cannot be replaced by stale material or a missing face reported as success. Resource preparation/polling does not move into Paint; appearance gains no independent clock, frame loop or scheduler. Existing scoped exceptions stay scoped.

**No 1000-instance measurement is asserted.** This unit ran no performance benchmark, Rust test, GPU diagnostic or native application. Existing limited proof cannot establish a universal default or all-scale/all-state readiness.

## 5. Relationship to current documents

The following are current-source status observations, not implementation-conformance claims. Status labels are preserved exactly; lower-status text is not silently adopted.

| Document and inspected scope | Declared status | Relationship to this record |
|---|---|---|
| [HAL-002](../specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md) and [002A](../specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md), full documents | Foundational (Immutable except for explicit amendments); Permanent Appendix to SPEC-HAL-002 | Supreme ownership, identity, phase and amendment boundaries remain unchanged. |
| [HAL-012](../specs/SPEC-HAL-012-Theming.md), full document, especially §§1, 5–16 and 18 | Adopted / Binding | Governs appearance values, product skins, finite composition and capability/lifecycle boundaries; whole-contract implementation is explicitly incomplete. Its Proposed 363/364 clauses remain inactive. |
| [HAL-093](../specs/SPEC-HAL-093-Visual-Appearance-and-Radii-System.md), full document | PROPOSED (Amended) | Its predominantly sharp R-0 direction and numerical caps differ from the moderate rounding recorded here. Neither text is amended or adopted by this record. |
| [HAL-096](../specs/SPEC-HAL-096-Color-System-and-Semantic-Palette.md), full document | PROPOSED (Amended) | Palette and surface vocabulary are context, not newly accepted color values. |
| [HAL-072](../specs/SPEC-HAL-072-Declarative-Widget-Style-System.md) and [074](../specs/SPEC-HAL-074-Style-Runtime-Engine.md), full documents | Draft | Their broad properties/cascade proposals are not selected architecture or an unlimited canonical customization commitment. |
| [HAL-096A](../specs/SPEC-HAL-096A-Style-Primitives-and-Decoration-Stack.md) and [096B](../specs/SPEC-HAL-096B-Geometry-Tokenization-and-Theme-Authority.md), full documents | Draft | Existing vocabulary does not adopt their fixed stack, geometry policy or conflicting focus rules. |
| [HAL-093A](../specs/SPEC-HAL-093A-Interactive-Element-States-and-Micro-Feedback.md), declared status and relevant editor/focus/validation/accessibility sections | PROPOSED | Micro-feedback context; no adoption of state recipes, timing or capability claims. |
| [HAL-332](../specs/SPEC-HAL-332-Professional-Visual-Charter.md) and [332A](../specs/SPEC-HAL-332A-Visual-Charter-Principle-2-Refinement.md), full documents | PROPOSED; Draft (Binding upon adoption) | Earlier dark-first, sharp-corner and gradient restrictions are not accepted engine law. The present direction records a different light reference/material emphasis without rewriting either document. |
| [HAL-309](../specs/SPEC-HAL-309-Documentation-System.md), full document | Adopted | Authority and implementation claims remain separate; this file is outside the canonical guide corpus and creates no competing registry. |
| [Design Intelligence](../DESIGN-INTELLIGENCE.md), full document | Advisory design guidance; retained legacy document under SPEC-HAL-309. | Existing default-control craftsmanship guidance remains advisory; this is a bounded direction record, not its replacement. |
| [PM-022](../specs/SPEC-PM-022-Procedural-Material-Generation-Eligibility-and-Lifetime-Conflation.md), full document | Proposed pathology record pending Core Architecture review | Mandatory prevention/review input as qualified in §4; existing owner authority is unchanged. |

The existing [default Button family proposal](default-button-family-policy-amendment-2026-10-27.md) remains **Proposed — NOT ADOPTED; NO IMPLEMENTATION AUTHORITY**. This record does not lift the universal-default replacement hold or choose its V3/SDF implementation.

Inspected working-tree bindings on 2026-10-29, based on HEAD `52a638bd` (already dirty; HEAD alone does not identify these bytes):

| Source | Complete-file SHA-256 |
|---|---|
| HAL-012 | `c4ada1058ba3923fe09148a041043e07fb893fe666b9658a2e405b926ded73e3` |
| HAL-093 | `8d1021325abba1a1e1935de715582010f38b4d4f39334e3ea676b8d9e2d92bc5` |
| HAL-309 | `883eabdce15a3b6d145a2de788bcb223a0a86e6c784f7ff8497c93d4ac599fc6` |
| PM-022 | `8171206bbb95479d5ee2ea3a9738a5b0b21e1ac7b9a549461ec1e698c92de327` |

## 6. Preservation and completion boundary

This unit owns only this new document. It changes no source code, widgets, accepted SPEC, existing proposal, startup/authority document, manifest, lockfile, version or changelog. Parallel G1 work and all foreign dirty/staged state are outside its scope.

No renderer/material strategy, shader source/ABI, cache/resource sharing policy, public API, default-theme flip, numerical design tokens or implementation sequence is chosen. Converting this direction into binding component/default policy or engineering work requires a separate explicit governing-owner decision; JC retains final ownership and veto.

Document completion means that the bounded intent is saved and its contents, links, headings, status, whitespace and preservation are checked through Grip. It proves no implemented visual result, native acceptance, performance acceptance or G1 completion. There is no release-bearing behavior change and no commit or push in this unit.
