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
| Toast / Notification (RFC-HAL-269 / 269A / 270) | Substantially complete — see below |

**Test count: 1221**

---

## Toast / Notification — Remaining Work

Model and widget complete. Three items pending before this track closes:

| Item | Status |
|---|---|
| Hover-pause timer (`task-toast-hover-pause-timer.md`) | Task written, not applied |
| RFC-HAL-270 document | Not written — model is implemented, RFC not filed |
| `NotificationLogWidget` | Not implemented — embeddable log panel |

Close-out order: hover-pause timer → RFC-HAL-270 → NotificationLogWidget.

---

## Deferred Visual Polish Items

Two items carried from prior session, not yet applied:

| Item | Notes |
|---|---|
| Dark theme button base color — lift `controls.background` from `0x32383F` to ~`0x48505A` | One-liner in theme.rs ColorSpec::dark() |
| Drag smoothing phase order — `session.update(dt)` runs before input processing | `task-track5-fix-smoothing-phase-order.md` |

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
1. Toast/Notification close-out (hover-pause timer → RFC-HAL-270 → NotificationLogWidget)
2. Deferred visual polish (button base color + smoothing phase order)
3. ContextMenu audit
4. Dialog / Modal
5. TextArea audit
6. DatePicker / ColorPicker / PropertyEditor (reassess priority and order)
7. MenuBar / Toolbar (decision required first)
8. R-series RFC review
```
