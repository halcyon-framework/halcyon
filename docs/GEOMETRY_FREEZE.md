# Geometry Authority Freeze

**Status:** CLOSED (January 2026)
**Tag:** `geom-freeze-2026-01`

## Overview

The geometry audit is complete. All framework widget geometry values are now either theme-authoritative or explicitly documented with invariant comments. No new geometry literals may be introduced without following the process below.

## Allowed Patterns

1. **Theme-in-layout:** Read geometry from theme tokens (`cx.theme.borders`, `cx.theme.padding`, `cx.theme.radii`, `cx.theme.spacing`) exclusively within `layout()`.

2. **Cached sync:** Store theme values in struct fields during `layout()`, then consume those cached values in `paint()` and `handle_event()`. Direct theme reads outside `layout()` are forbidden.

3. **Explicit invariant:** If a literal is required (e.g., typography, demo-only values), document it with an `INV-*` comment explaining why it's exempt from tokenization.

## Enforcement

- **`widgets/mod.rs`:** Contains GEOMETRY AUTHORITY ENFORCEMENT block prohibiting new literals.
- **`core/theme.rs`:** Contains GEOMETRY-AUDIT-STATUS: CLOSED marker.
- **`tests/geometry_authority_guard.rs`:** Compile-time test scanning widgets for violations.

## Future Changes

Any new geometry tokens or exceptions require the RFC process.
