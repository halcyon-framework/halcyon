// ============================================================================
// RFC-HAL-127: Overlay Stack & Input Capture Contract
// Stage 1: OverlayRoot Skeleton (Modal-Only) — Invariants + Scaffolding
// ============================================================================
//
// This module defines the **single authoritative overlay stack** for the
// Halcyon application framework. Stage 1 provides structure and reserved
// fields only; no behavior is wired yet.
//
// **Reference RFCs:**
// - RFC-HAL-127: Overlay Stack & Input Capture Contract (primary)
// - RFC-HAL-128: Pointer Capture & Gesture Arbitration
// - RFC-HAL-126: Focus Traversal & Tab Order Contract
// - RFC-HAL-110: Unified Scroll Overlay & Viewport Contract
// - RFC-HAL-018: App Framework (ScreenStack/ModalStack)
// - RFC-HAL-038: Focus/Input Routing
// - RFC-HAL-089: Focus Memory Policy
//
// ============================================================================
// STAGE 1 INVARIANTS — Mechanically Checkable
// ============================================================================
//
// **S1.INV1 — Single Authority Container**
//
//   `OverlayRoot` is the only owner of overlay ordering state (stack vector).
//   `ModalStack` remains storage of modal screens; it is **not** a router.
//   No other component may maintain overlay stacking order.
//
// **S1.INV2 — Modal-Only Surface**
//
//   `OverlayRoot` entries in Stage 1 can represent only existing modals.
//   No popups, menus, or tooltips yet.
//   `OverlayKind::Modal` is the only valid kind in Stage 1.
//
// **S1.INV3 — No Behavior Wiring Yet**
//
//   `OverlayRoot` is not queried by routing.
//   `OverlayRoot` does not consume or transform input.
//   `OverlayRoot` does not mutate focus or scroll.
//   All existing modal routing behavior is unchanged.
//
// **S1.INV4 — Deterministic Stack Semantics**
//
//   `push_modal(...)` appends to the stack.
//   `pop_top_modal(...)` removes from the end.
//   No mid-stack removal API in Stage 1.
//   Stack is always LIFO.
//
// **S1.INV5 — Bookkeeping Fields Reserved**
//
//   Each `OverlayEntry` contains reserved fields (unused in Stage 1):
//   - `focus_restore_target: Option<TreeWidgetId>` — for focus restoration
//   - `dismiss_policy: DismissPolicy` — for outside-click/Escape handling
//   - `blocks_scroll: bool` — for scroll isolation
//
//   These fields exist for Stage 2+; logic is not implemented yet.
//
// ============================================================================

use crate::core::widget_tree::NodeId;
use crate::utils::id::TreeWidgetId;

// ============================================================================
// OverlayId — Stable Identifier
// ============================================================================

/// Stable identifier for an overlay in the stack.
///
/// Each overlay receives a unique, monotonically increasing ID when pushed.
/// IDs are never reused within a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OverlayId(u64);

impl OverlayId {
    /// Get the raw u64 value (for debugging/logging).
    pub fn raw(self) -> u64 {
        self.0
    }
}

// ============================================================================
// OverlayKind — Overlay Type Discriminant
// ============================================================================

/// Kind of overlay in the stack.
///
/// Stage 1 supports only `Modal`. Future stages will add:
/// - `Popup` — dropdown popups, popovers
/// - `Menu` — context menus, menu bar menus
/// - `Tooltip` — non-capturing informational overlays
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    /// Modal dialog overlay (captures input, traps focus).
    Modal,
    // Future: Popup, Menu, Tooltip
}

impl Default for OverlayKind {
    fn default() -> Self {
        OverlayKind::Modal
    }
}

// ============================================================================
// DismissPolicy — Reserved for Stage 2+
// ============================================================================

/// Policy for overlay dismissal behavior.
///
/// Reserved for Stage 2+. Currently unused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DismissPolicy {
    /// Dismiss on click outside the overlay bounds.
    pub on_outside_click: bool,
    /// Dismiss on Escape key.
    pub on_escape: bool,
}

impl DismissPolicy {
    /// Default modal policy: dismiss on Escape only.
    pub fn modal_default() -> Self {
        Self {
            on_outside_click: false,
            on_escape: true,
        }
    }

    /// Popup policy: dismiss on outside click and Escape.
    pub fn popup_default() -> Self {
        Self {
            on_outside_click: true,
            on_escape: true,
        }
    }
}

// ============================================================================
// OverlayEntry — Single Overlay in the Stack
// ============================================================================

/// A single entry in the overlay stack.
///
/// Contains the overlay metadata and reserved bookkeeping fields for
/// Stage 2+ behavior (focus restoration, dismissal, scroll blocking).
#[derive(Debug)]
pub struct OverlayEntry {
    /// Unique identifier for this overlay.
    pub id: OverlayId,

    /// Kind of overlay (Modal, Popup, Menu, Tooltip).
    pub kind: OverlayKind,

    /// Widget tree node for this overlay's root widget.
    ///
    /// Links OverlayRoot to the existing ModalStack/ScreenEntry system.
    /// May be None if overlay is not yet mounted.
    pub mounted_node: Option<NodeId>,

    // ========================================================================
    // Reserved Fields (S1.INV5) — Unused in Stage 1
    // ========================================================================
    /// Widget that had focus before this overlay opened.
    /// Used for focus restoration on dismissal.
    ///
    /// **Stage 1:** Reserved, not populated or used.
    pub focus_restore_target: Option<TreeWidgetId>,

    /// Dismissal policy for this overlay.
    ///
    /// **Stage 1:** Reserved, not checked.
    pub dismiss_policy: DismissPolicy,

    /// Whether this overlay blocks scroll events to lower layers.
    ///
    /// **Stage 1:** Reserved, not enforced.
    pub blocks_scroll: bool,
}

impl OverlayEntry {
    /// Create a new modal overlay entry.
    fn new_modal(id: OverlayId, mounted_node: Option<NodeId>) -> Self {
        Self {
            id,
            kind: OverlayKind::Modal,
            mounted_node,
            focus_restore_target: None,
            dismiss_policy: DismissPolicy::modal_default(),
            blocks_scroll: true,
        }
    }
}

// ============================================================================
// OverlayRoot — The Single Authority Container
// ============================================================================

/// RFC-HAL-127: The single authoritative overlay stack for the application.
///
/// `OverlayRoot` owns the ordered stack of active overlays. It is the **only**
/// component that may determine overlay stacking order.
///
/// **Stage 1:** Structure only. No input routing, focus management, or scroll
/// blocking behavior is implemented. The existing `ModalStack` and modal-first
/// routing remain unchanged.
///
/// **Stage 2+:** Will wire input routing, focus containment, and dismissal
/// through this structure.
#[derive(Debug)]
pub struct OverlayRoot {
    /// Ordered stack of overlay entries (bottom → top).
    ///
    /// Index 0 = bottom-most overlay (opened first).
    /// Last index = top-most overlay (receives input).
    stack: Vec<OverlayEntry>,

    /// Next ID to assign.
    next_id: u64,
}

impl OverlayRoot {
    /// Create a new empty overlay root.
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            next_id: 1,
        }
    }

    /// Returns true if the overlay stack is empty.
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Returns the number of overlays in the stack.
    pub fn len(&self) -> usize {
        self.stack.len()
    }

    /// Returns the ID of the topmost overlay, if any.
    pub fn top_id(&self) -> Option<OverlayId> {
        self.stack.last().map(|e| e.id)
    }

    /// Returns a reference to the topmost overlay entry, if any.
    pub fn top(&self) -> Option<&OverlayEntry> {
        self.stack.last()
    }

    /// Returns a mutable reference to the topmost overlay entry, if any.
    pub fn top_mut(&mut self) -> Option<&mut OverlayEntry> {
        self.stack.last_mut()
    }

    // ========================================================================
    // Modal Operations (S1.INV4 — Deterministic Stack Semantics)
    // ========================================================================

    /// Push a new modal overlay onto the stack.
    ///
    /// Returns the assigned `OverlayId` for the new overlay.
    ///
    /// **S1.INV4:** Appends to the stack (LIFO).
    pub fn push_modal(&mut self, mounted_node: Option<NodeId>) -> OverlayId {
        let id = OverlayId(self.next_id);
        self.next_id += 1;
        self.stack.push(OverlayEntry::new_modal(id, mounted_node));
        id
    }

    /// Pop the top modal overlay from the stack.
    ///
    /// Returns the removed `OverlayEntry`, or `None` if stack is empty.
    ///
    /// **S1.INV4:** Removes from the end (LIFO).
    pub fn pop_top_modal(&mut self) -> Option<OverlayEntry> {
        self.stack.pop()
    }

    // ========================================================================
    // Query Operations
    // ========================================================================

    /// Iterate over all overlay entries from bottom to top.
    pub fn iter(&self) -> impl Iterator<Item = &OverlayEntry> {
        self.stack.iter()
    }

    /// Iterate over all overlay entries mutably from bottom to top.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut OverlayEntry> {
        self.stack.iter_mut()
    }

    /// Find an overlay by its ID.
    pub fn get(&self, id: OverlayId) -> Option<&OverlayEntry> {
        self.stack.iter().find(|e| e.id == id)
    }

    /// Find an overlay by its ID (mutable).
    pub fn get_mut(&mut self, id: OverlayId) -> Option<&mut OverlayEntry> {
        self.stack.iter_mut().find(|e| e.id == id)
    }
}

impl Default for OverlayRoot {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// S1.INV4: Push/pop is LIFO.
    #[test]
    fn push_pop_is_lifo() {
        let mut root = OverlayRoot::new();

        let id1 = root.push_modal(None);
        let id2 = root.push_modal(None);
        let id3 = root.push_modal(None);

        assert_eq!(root.len(), 3);

        // Pop in reverse order
        let popped3 = root.pop_top_modal().unwrap();
        assert_eq!(popped3.id, id3);

        let popped2 = root.pop_top_modal().unwrap();
        assert_eq!(popped2.id, id2);

        let popped1 = root.pop_top_modal().unwrap();
        assert_eq!(popped1.id, id1);

        assert!(root.is_empty());
        assert!(root.pop_top_modal().is_none());
    }

    /// S1.INV4: top_id returns the last pushed overlay.
    #[test]
    fn top_modal_id_is_last() {
        let mut root = OverlayRoot::new();

        assert!(root.top_id().is_none());

        let id1 = root.push_modal(None);
        assert_eq!(root.top_id(), Some(id1));

        let id2 = root.push_modal(None);
        assert_eq!(root.top_id(), Some(id2));

        root.pop_top_modal();
        assert_eq!(root.top_id(), Some(id1));

        root.pop_top_modal();
        assert!(root.top_id().is_none());
    }

    /// S1.INV2: All entries in Stage 1 are Modal kind.
    #[test]
    fn all_entries_are_modal_kind() {
        let mut root = OverlayRoot::new();

        root.push_modal(None);
        root.push_modal(None);

        for entry in root.iter() {
            assert_eq!(entry.kind, OverlayKind::Modal);
        }
    }

    /// S1.INV5: Reserved fields exist with default values.
    #[test]
    fn reserved_fields_exist() {
        let mut root = OverlayRoot::new();
        root.push_modal(None);

        let entry = root.top().unwrap();

        // focus_restore_target is None by default
        assert!(entry.focus_restore_target.is_none());

        // dismiss_policy has modal defaults
        assert!(!entry.dismiss_policy.on_outside_click);
        assert!(entry.dismiss_policy.on_escape);

        // blocks_scroll is true for modals
        assert!(entry.blocks_scroll);
    }

    /// IDs are unique and monotonically increasing.
    #[test]
    fn ids_are_unique_and_monotonic() {
        let mut root = OverlayRoot::new();

        let id1 = root.push_modal(None);
        let id2 = root.push_modal(None);
        let id3 = root.push_modal(None);

        assert!(id1.raw() < id2.raw());
        assert!(id2.raw() < id3.raw());
        assert_ne!(id1, id2);
        assert_ne!(id2, id3);
    }

    /// Can associate mounted_node with overlay.
    #[test]
    fn mounted_node_association() {
        let mut root = OverlayRoot::new();

        let node = NodeId(42);
        let id = root.push_modal(Some(node));

        let entry = root.get(id).unwrap();
        assert_eq!(entry.mounted_node, Some(node));
    }
}
