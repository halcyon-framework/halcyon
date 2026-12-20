# Halcyon project entry

This file locates project authority and concrete repository surfaces.
The current common Work Doctrine supplies engineering and execution discipline;
it is not copied into this repository.

## Workspace

The canonical registered Grip alias is halcyon. An explicitly assigned isolated
worktree uses its own registered WorkspaceId. Use that assigned identity rather
than switching to canonical while acting on an isolated candidate.
The package is halcyon-rs and the public Rust library is halcyon.

## Authority and reading

Read [HAL-002](docs/specs/SPEC-HAL-002-Constitution-and-Architectural-Invariants.md)
and [HAL-002A](docs/specs/SPEC-HAL-002A-Constitution-Amendment-Guidelines.md)
at entry. Then read the effective owning SPECs for the actual task, including
their declared statuses and applicable scoped amendments.

This entry declares no separate authority index. The status-declared documents
in docs/specs are the project authority sources;
a filename, source implementation or reference does not activate a Draft.

For public API and application-composition work, start with
[HAL-406](docs/specs/SPEC-HAL-406-API-Design-and-Developer-Experience-Foundations.md),
[HAL-407](docs/specs/SPEC-HAL-407-Typed-Widget-Access-and-Mutation.md),
[HAL-408](docs/specs/SPEC-HAL-408-Component-Composition-and-Lifecycle.md),
[HAL-409](docs/specs/SPEC-HAL-409-Application-State-and-Communication.md)
and [HAL-410](docs/specs/SPEC-HAL-410-Application-Screen-and-Window-Integration.md)
as applicable to the changed owner. The extensibility initiative is governed by
[HAL-425](docs/specs/SPEC-HAL-425-Consumer-Extensibility-and-Infrastructure-Reuse.md);
its technical companions retain their individual statuses.

For UI, UX, visual, layout, widget-selection or interaction-design work, also
read the applicable guidance in [Design Intelligence](docs/DESIGN-INTELLIGENCE.md).
It is advisory and does not replace the owning SPEC.

## Delegation

JC owns product direction, requirements and reserved decisions.
Primary owns architectural verification, technical specification authorship,
bounded task decisions and result acceptance within JC's delegated scope.
Actual owns implementation details within the supplied contract and returns
architectural or semantic gaps to Primary. Local commit admission belongs to
Primary; remote publication remains with JC.

This entry grants no additional product behavior or exception to an existing
contract. Current task instructions determine the exact candidate and scope.

## Concrete verification surfaces

The root package is halcyon-rs. Internal cross-module tests are registered
under src/tests; owner-local tests also exist alongside their production
modules. Public integration targets are under tests. Cargo examples are
under examples. The separate composition consumer workspace is
examples/composition/Cargo.toml; it is not a mandatory application architecture.

Select the actual owner and listed test pattern for each change. Ordinary
Rust checks in the selected checkout use this Grip proxy command:

```text
verify changed refresh check timeout 300
```

One existing focused test command is:

```text
verify package halcyon-rs test atomic_availability_stale_request_does_not_follow_replacement timeout 300
```

That example belongs to the availability owner in
src/core/event_router/availability_atomic_tests.rs. Use it when that boundary
is affected; it is not a general regression gate. Select other actual owner
patterns in the task. These are Grip proxy commands, not shell commands.
Check output establishes the action and scope it actually ran, not automatic
package-isolated proof. Documentation-only changes require their actual
reference, status and whitespace checks and no unrelated Rust or native replay.

Cargo.toml, Cargo.lock, CHANGELOG.md and examples/composition's manifests and
lockfile contain the existing package and exact consumer-version declarations.
Inspect those actual owners for release-bearing changes. An inactive design
proposal does not by itself change the delivered package version.

The explicit task's external-effect and desktop-custody boundaries remain
independent of source or documentation access.
