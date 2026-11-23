---
doc-id: halcyon-guide-faq
class: first-class
authority: explanatory-non-binding
halcyon-revision: 0a633294d43dbc8ccc9df9c7bda3baf1dc600357
verified-at: 2026-11-22
governing-specs:
  - SPEC-HAL-002
  - SPEC-HAL-002A
  - SPEC-HAL-309
---

# Halcyon FAQ

## Getting started and troubleshooting

### Where should I start?

Follow [Getting started](getting-started.md). It contains the tested
source-tree workflow and a complete application with its own Cargo root.
The [documentation index](index.md) provides the reading paths for the
rest of the framework.

### Why does a standalone application need dependency patches?

The documented setup uses corrected `winit` and `wgpu-hal` sources.
A separate application must select those sources in its own root Cargo
manifest. The source-tree examples already use Halcyon's root patches.

Use the exact pins and patches in
[Create a sibling application](getting-started.md#create-a-sibling-application).
That section also links the source notes explaining each correction.

## Architecture and design

### Why does Halcyon have a Constitution?

The [Constitution](../specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md)
defines the framework's foundational rules, including retained ownership,
stable identities, deferred mutation, and separation of frame phases.
It gives changes a common set of constraints across interconnected systems.

Its [amendment guidelines](../specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md)
define how those foundations may be changed. Ordinary implementation work
does not silently revise them.

### Does a specification mean that a capability is implemented?

No. Each specification carries its own declared status. A Draft describes
intent; it does not establish working behavior.

Source, tests, and observed execution establish implementation at a
particular revision. The guides explain those sources and record the
revision they were checked against. The
[documentation authority hierarchy](index.md#authority-hierarchy) explains
these distinctions.

### Can architectural decisions be questioned?

Yes. The Constitution and architectural specifications are published so that the project’s decisions and constraints can be examined.

Questions, counterexamples, and evidence of inconsistencies are welcome. Final decisions about the official implementation remain with the maintainer.

## Contributing and governance

### Who develops and maintains Halcyon?

Halcyon is developed and maintained by its founder, with extensive AI assistance.

I have led the project from its inception through continuous daily development. I define its direction and architectural contracts, direct implementation work, review changes, and take responsibility for the official implementation.

The project currently has one human maintainer. Its development pace and maintenance capacity reflect that.

### How is AI used?

AI tools are a substantial part of Halcyon’s engineering workflow, including implementation, investigation, testing, and review.

Architectural decisions, scope, acceptance criteria, and responsibility remain with me. I decide which changes become part of the official implementation and which claims the available evidence supports.

### How does sponsorship work?

Sponsorship supports Halcyon's ongoing development and maintenance. The founder
remains responsible for the project's direction, architecture, releases, and
participation policies.

Sponsorship does not confer decision-making authority, approval rights, or a
commitment to implement a particular feature. Sponsors are welcome to submit
questions and proposals through the same channels as other users.

Paid development or support services are agreed separately in writing, with
explicit scope, deliverables, and terms. Such agreements do not transfer
governance of the project.

### Why are external pull requests not accepted?

Halcyon is developed through an established workflow that keeps architectural decisions, implementation, and verification under one engineering lead.

Accepting an external implementation requires reviewing its assumptions, checking its interactions with existing contracts, resolving design differences, and taking responsibility for its continued maintenance. That work remains necessary even when a change applies cleanly and passes its tests.

With one maintainer, I have chosen to concentrate that capacity on developing and maintaining the official implementation. External pull requests are therefore not accepted.

There is no scheduled date for changing this policy. Any change to the participation model will be documented explicitly.

### How can I help?

Bug reports, reproducible examples, technical questions, criticism, and proposals are welcome through Issues.

For a bug report, describe the observed behavior, the expected behavior, the environment, and the steps needed to reproduce it. For a proposal, explain the use case, the desired behavior, and the relevant constraints.

Reports and proposals inform development. They do not establish a delivery commitment or a response deadline.

### Do I need to understand all the specifications before reporting a bug?

No. A clear description and a reproducible example are enough to report a
problem. References to specifications are useful when you have them.

### Can I include code in an Issue?

Yes. Code can make a report reproducible or explain a proposed approach.

A full implementation attached to an Issue is subject to the same intake
policy as a pull request. Opening an Issue does not create an obligation
to review or integrate that implementation.

### What about small fixes or documentation corrections?

Report them through Issues. The same policy applies to external pull
requests of every size, including documentation changes.

## Licensing and forks

### Which license is selected for the public release?

MIT has been selected for the planned public release. As of
2026-11-22, the project-level license notice is still being finalized.
This FAQ records the choice; it does not replace that notice.

Bundled third-party code and assets retain their applicable license
terms and notices.

### Does the participation policy restrict forks or independent development?

No. This policy describes how the official Halcyon project is maintained.
It adds no restrictions to the rights granted by the license accompanying
the source.

The maintainer's authority concerns the official project. Independent
development does not create an obligation for the maintainer to review,
integrate, or maintain a fork's changes.

## Project status and roadmap

### Is Halcyon a stable release?

Halcyon is an experimental beta. Public APIs and integration requirements
can change between releases, as stated in the [README](../../README.md).

### Which setup has been verified?

[Getting started](getting-started.md) records its tested Apple Silicon
macOS setup and browser WebAssembly route, with exact tool versions and
source pins. Its verification applies to the revision named in that guide.

Compilation, automated tests, rendered output, and physical device input
establish different facts. None of them alone establishes every platform
or interaction scenario. Physical iPhone host-picker and interactive
UIKit acceptance remain open at this FAQ's verification date.

### Where can I follow progress?

The [Changelog](../../CHANGELOG.md) records changes. The documentation
index records guide freshness, and each specification retains its own
status. Proposals and draft specifications do not establish a delivery
date or an implemented capability.

## Sources and verification scope

This FAQ explains the maintainer's decisions and the inspected sources.
It does not amend architectural contracts or license terms. Authority
and implementation are classified separately under
[HAL-309](../specs/SPEC-HAL-309-Documentation-System.md#7-claims-classification-and-citation).

| Claims | Authority | Implementation | Source |
|---|---|---|---|
| Founder, AI use, participation, and decision ownership | binding maintainer decision | not-applicable | Maintainer's explicit statements and public-documentation instructions, 2026-11-22 |
| Sponsorship and project governance | binding maintainer decision | not-applicable | Maintainer's sponsorship-policy instructions, 2026-11-23; this addition does not advance the source verification pin |
| Constitutional rules and amendment procedure | binding | not-applicable | HAL-002 and HAL-002A linked above; this FAQ makes no blanket implementation-conformance claim |
| Documentation hierarchy and claim status | binding | not-applicable | HAL-309 and the documentation index linked above |
| Starter setup and application-root patches | none; explanatory source report | implemented at the Getting Started pin | Getting Started; its historical verification is not advanced by this FAQ |
| Planned MIT release | binding maintainer choice | partial | Maintainer's decision; root license notice remains unfinished |
| Beta and platform verification boundaries | none; explanatory source report | partial | README, Getting Started, and the dated framework verification record |
