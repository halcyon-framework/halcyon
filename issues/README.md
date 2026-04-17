# Issues Directory

## What Is an Issue

An **Issue** is a temporary, investigative record of a known problem, regression, or failure.

Issues are:

- **Unnumbered** - filenames are descriptive slugs, not IDs
- **Disposable** - delete after resolution without ceremony
- Fix-oriented, not architecture-oriented
- Short-lived by design

The directory is the index. Use `ls issues/` to see active issues.

## How Issues Differ from SPECs

| Aspect | Issue | SPEC |
|--------|-------|-----|
| Lifespan | Temporary | Permanent |
| Guarantees | None | Binding |
| Architecture | Forbidden | Required |
| Deletion | Expected | Never |

Issues MUST NOT introduce new architecture.
If an issue requires architecture, it is promoted to an SPEC.

## Allowed Content

Issues may contain:

- Symptoms
- Reproduction steps
- Investigation logs
- Suspected causes
- Confirmed root causes
- Resolution status

Issues must NOT contain:

- Architectural proposals
- New invariants
- Design rationale
- Long-term commitments

## Relationship to SPECs

Issues MAY reference SPECs for:

- Violated invariants
- Expected behavior
- Contractual guarantees

Referencing an SPEC:

- Does NOT make the issue architectural
- Does NOT reopen or modify the SPEC

Issues document:

- Failures to meet SPEC contracts
- Uncertainties around SPEC application

**Promotion Rule:**

> If resolving an Issue requires changing, extending, or redefining an SPEC,
> the Issue MUST be closed and replaced by a new SPEC.

Issues may cite:

- SPEC numbers
- Invariant IDs
- Section headers

Issues MUST NOT:

- Redefine SPEC language
- Invent new invariants
- Patch architecture inline

## Issue Lifecycle

1. **open** - Problem identified, not yet investigated
2. **investigating** - Active analysis in progress
3. **blocked** - Cannot proceed without external input
4. **resolved** - Fixed and verified

Resolved issues may be deleted or archived at maintainer discretion.
