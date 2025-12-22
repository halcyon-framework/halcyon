# Virtualization Demo Readiness

Status: Ready for demos
Date: 2025-12-22

---

## Guarantees Demos CAN Rely On

- Click selection works — single click selects item by LogicalItemId
- Multi-selection works — Ctrl+Click toggles selection in Multi mode
- Scroll works — visible_range updates correctly, widgets reuse slots
- Focus works — keyboard focus survives widget reuse
- Selection survives scroll — scroll away and back, selection intact
- Focus survives scroll — scroll away and back, focus intact
- Rebind is automatic — widgets are rebound correctly when slots reuse
- Hit testing is stateless — same position always hits same logical item
- Input projection is LogicalItemId-based — never routes by widget identity

---

## What Demos MUST NOT Assume

- Drag does NOT exist — no press→move→release gesture handling
- Pointer capture is NOT implemented for items — ListItem handles immediate clicks only
- Gesture arbitration is NOT implemented — no scroll vs drag disambiguation
- Multi-frame pointer tracking is NOT implemented — each click is atomic
- Hover state is NOT persistent — hover is re-evaluated on each hit test
- Widget identity is NOT stable — same slot may render different items after scroll

---

## Explicit Feature Status

| Feature | Status |
|---------|--------|
| Click | Works |
| Scroll | Works |
| Focus | Works |
| Selection | Works |
| Keyboard navigation | Works |
| Drag | NOT IMPLEMENTED |
| Pointer capture (items) | NOT IMPLEMENTED |
| Gesture arbitration | NOT IMPLEMENTED |

---

## Why This Matters

Virtualization is closed. The substrate is stable. Demos should exercise:
- Scrolling through large lists
- Clicking to select items
- Keyboard navigation (arrows, Home, End)
- Multi-selection with Ctrl+Click

Demos should NOT attempt:
- Dragging items to reorder
- Drag-to-select (lasso selection)
- Press-and-hold interactions
- Any multi-frame pointer gesture

If a demo requires drag or gestures, it must wait for the gesture phase.
