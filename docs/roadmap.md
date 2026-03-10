# Halcyon Roadmap — Revised March 10, 2026

## Completed

| Track | Status |
|---|---|
| 1. Widget Visual Integration | Complete |
| 2. Theme System Completion | Complete |
| 3. Micro-Animation | Complete |
| 4. Reactive Signals (RFC-031) | Complete |
| 5. Drag and Drop (RFC-241) | Complete |
| 6. Accessibility | Postponed indefinitely — keyboard integration is sufficient |
| Visual Polish | Complete |
| Toast / Notification (RFC-HAL-269 / 269A / 270) | Complete |

**Test count: 1221**

---

## Deferred Visual Polish Items

| Item | Notes |
|---|---|
| Dark theme button base color — lift `controls.background` from `0x32383F` to ~`0x48505A` | One-liner in `ColorSpec::dark()` in `src/core/theme.rs` |
| Drag smoothing phase order — `session.update(dt)` runs before input processing | No task file. Needs investigation before a task can be written. |

Apply before moving to new widgets.

---

## Next: Missing Widgets

### Already implemented (audit only)
- **ContextMenu** — exists in `src/widgets/context_menu.rs`. Audit: theme compliance, animation, FormBinder integration.

### Not implemented
- **Dialog / Modal** — blocking overlay, focus trap, confirm/cancel, escape to dismiss
- **DatePicker** — calendar popup, keyboard navigation, locale-aware
- **ColorPicker** — hue/saturation/value, hex input, alpha channel
- **PropertyEditor** — key-value grid, type-aware editors. After TextArea/ListView/TreeView refinement.

### Needs decision before implementation
- **MenuBar** — OS integration question open. Own full implementation vs platform hybrid (macOS global menu, Windows/Linux in-window). Decide before any work starts.
- **Toolbar** — previously ruled as Flex + Buttons, not a dedicated widget. Still correct unless overflow/reflow behavior requires dedicated layout logic.

---

## TextArea Audit

TextArea predates several significant changes:
- SignalStore integration
- Micro-animation infrastructure
- Theme system completion
- Drag and Drop (potential interaction with text selection)
- Multiple layout engine changes (flex overflow, ScrollArea constraint fix)

Audit scope:
1. Verify layout correctness after ScrollArea constraint changes (PM-005 fix)
2. Verify theme compliance — no hardcoded colors
3. Verify animation state — does it have hover_t / focus_t or is it still snapping?
4. Verify signal compatibility — does it expose a binding via FormBinder?
5. Run existing TextArea tests, check for regressions

---

## Later: R-Series RFCs

After missing widgets and TextArea audit are complete, return to R-series RFCs for review and implementation alignment. Scope to be determined at that point.

---

## Order

```
1. Deferred visual polish (button base color + drag smoothing phase order investigation)
2. ContextMenu audit
3. Dialog / Modal
4. TextArea audit
5. DatePicker / ColorPicker / PropertyEditor (reassess priority and order)
6. MenuBar / Toolbar (decision required first)
7. R-series RFC review
```
