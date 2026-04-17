# SPEC-HAL-289: **Connection Interaction — Drag-to-Connect Protocol**

### *Creating and Modifying Wire Connections Between Ports*

**Author:** JC
**Status:** Draft (Binding upon adoption)
**Depends on:**

* SPEC-HAL-002 (Constitution & Architectural Invariants)
* SPEC-HAL-287 (Port Model)
* SPEC-HAL-288 (Wire Rendering)

---

# 1. Purpose

Define the interaction model for creating, modifying, and removing connections between node ports. This is the core "feel" of a node editor — drag-to-connect must feel instant, forgiving, and predictable.

---

# 2. Connection Creation

### Drag-to-Connect Flow

**INV-289-C1: Initiate from Output Port**
`PointerDown` on an output port → begin connection drag. A preview wire renders from the output port to the cursor.

**INV-289-C2: Initiate from Input Port**
`PointerDown` on a disconnected input port → same behavior, but the preview wire extends from the cursor toward potential output ports. Direction is reversed visually.

**INV-289-C3: Initiate from Connected Input (Re-route)**
`PointerDown` on a connected input port → disconnect the existing wire, begin dragging it from the original output port. The user can drop it on a new input to re-route, or release on empty space to disconnect entirely.

**INV-289-C4: Compatibility Feedback**
During drag, all ports on all visible nodes update their visual state:
- Compatible ports: glow / highlight (per SPEC-287 §5 INV-287-R3)
- Incompatible ports: dim to 30% opacity
- The source port: pulsing ring

**INV-289-C5: Snap to Port**
When the cursor enters a compatible port's hit radius, the preview wire snaps to that port's center position. Visual: the port circle grows and brightens.

**INV-289-C6: Complete Connection**
`PointerUp` on a compatible port → create the connection. The preview wire becomes a permanent wire. `on_connection_created(from_node, from_port, to_node, to_port)` callback fires.

**INV-289-C7: Cancel Connection**
`PointerUp` on empty space or an incompatible port → cancel. Preview wire disappears. No connection created.

**INV-289-C8: Drop on Empty + Auto-Create (Optional)**
`PointerUp` on empty canvas space MAY trigger a node search popup (SPEC-291) at the drop position. The search is pre-filtered to node types that have a compatible port. Selecting a node type creates the node AND connects it in one action.

---

# 3. Connection Removal

**INV-289-R1: Select + Delete**
Click on a wire to select it (hit testing per SPEC-288 §6). Press Delete → remove the connection. `on_connection_removed(wire_id)` fires.

**INV-289-R2: Right-Click Disconnect**
Right-click on a wire → context menu with "Disconnect" option.

**INV-289-R3: Re-route Disconnect**
Dragging from a connected input port (INV-289-C3) disconnects the existing wire. If the user drops on empty space, the wire is removed.

---

# 4. Validation Pipeline

When a connection is about to be created, the following checks run in order:

1. **Direction check**: Output → Input only (INV-287-CR1)
2. **Self-connection check**: Not the same node (INV-287-CR2)
3. **Type compatibility check**: `registry.are_compatible()` (INV-287-CR4)
4. **Cardinality check**: Target port hasn't exceeded max connections (INV-287-CR3)
5. **Application veto**: `on_connection_validate()` callback (INV-287-CR5)

If any check fails, the connection is rejected. The preview wire shows a "reject" visual (brief red flash) and disappears.

---

# 5. Interaction State Machine

```
IDLE
  ├── PointerDown on output port → DRAGGING_FROM_OUTPUT
  ├── PointerDown on disconnected input → DRAGGING_FROM_INPUT
  └── PointerDown on connected input → REROUTING (detach existing wire first)

DRAGGING_FROM_OUTPUT
  ├── PointerMove → update preview wire endpoint + compatibility highlights
  ├── PointerUp on compatible input → CREATE_CONNECTION → IDLE
  ├── PointerUp on empty space → CANCEL (or open search) → IDLE
  └── Escape → CANCEL → IDLE

DRAGGING_FROM_INPUT
  ├── (same as DRAGGING_FROM_OUTPUT but reversed direction)

REROUTING
  ├── PointerMove → update preview wire (original output → cursor)
  ├── PointerUp on compatible input → CREATE_CONNECTION (new) → IDLE
  ├── PointerUp on empty → REMOVE_CONNECTION (original) → IDLE
  └── Escape → RESTORE_CONNECTION (reconnect original) → IDLE
```

---

# 6. Feedback Timing

**INV-289-F1: Instant Highlight**
Compatibility highlights update on every pointer move frame. No delay.

**INV-289-F2: Snap Threshold**
Port snap activates at `port_hit_radius * 1.5` distance. The transition is instant (not animated).

**INV-289-F3: Rejection Flash**
On rejected connection: preview wire turns red for 150ms, then disappears.

---

# 7. Acceptance Criteria

- Drag from output port shows preview wire following cursor
- Compatible ports highlight, incompatible ports dim during drag
- Drop on compatible port creates connection
- Drop on empty space cancels (or opens node search)
- Drag from connected input re-routes: drop on new input reconnects, drop on empty disconnects
- Select wire + Delete removes connection
- Validation pipeline runs all 5 checks before creating
- Escape cancels drag at any point
- Snap-to-port when cursor nears compatible port

---

# 8. Non-Goals

- Multi-wire drag (connecting multiple ports in one gesture — future)
- Wire splitting (inserting a node in the middle of an existing wire — future)
- Auto-layout after connection (application responsibility)
