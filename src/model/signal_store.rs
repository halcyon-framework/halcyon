//! Scoped synchronous values, subscriptions and deferred dirty-node collection.
//!
//! HAL031 describes this source family. [`SignalStore`] owns boxed values and
//! subscriber memberships; changed values append raw node IDs to a buffer.
//! Existing frame/WidgetTree owners drain that buffer and apply layout dirty
//! marks at their normal cuts. Store calls do not directly update a tree or
//! wake the UI.
//!
//! Handles carry an ID and type marker, not creating-store or lifetime identity.
//! Callers must use the original store, matching type and valid node/phase.
//! User `Clone`, `PartialEq` and `Drop` behavior remains ordinary synchronous
//! Rust behavior, without a general panic or reentrancy-containment guarantee.

use std::{
    any::Any,
    collections::{HashMap, HashSet},
};

use crate::core::widget_tree::NodeId;

/// Opaque store-local numeric identifier with no public raw constructor or accessor.
///
/// The value alone is not bound to a creating-store lifetime.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SignalId(u32);

/// Copyable ID/type marker, without a stored value or creating-store reference.
///
/// The type parameter selects a downcast; it does not prevent wrong-store lookup.
/// Use the original store: another store can panic for a missing/wrong-typed ID
/// or silently address a same-ID, same-typed different value. Copying/cloning
/// neither clones `T` nor keeps the store alive.
#[derive(Debug)]
pub struct SignalHandle<T> {
    id:      SignalId,
    _marker: std::marker::PhantomData<T>,
}

impl<T> Clone for SignalHandle<T> {
    /// Copies only the ID and marker via `Copy`, without invoking `T::clone` or retaining a store.
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SignalHandle<T> {}

// Values and deduplicated subscriber membership share one store-owned slot.
struct SignalSlot {
    value:       Box<dyn Any>,
    subscribers: HashSet<NodeId>,
}

/// Owns type-erased values, per-signal subscriber sets and a raw pending dirty-node buffer.
///
/// Subscriptions deduplicate node IDs within each signal; queued IDs can repeat
/// across writes or signals and have unspecified order. Draining and applying
/// marks remain external frame/WidgetTree work. Calls perform no node-liveness,
/// creating-store or phase enforcement and add no automatic wakeup or cleanup.
pub struct SignalStore {
    slots:         HashMap<SignalId, SignalSlot>,
    next_id:       u32,
    // Raw IDs can repeat; the frame owner drains and applies them.
    pending_dirty: Vec<NodeId>,
}

impl SignalStore {
    /// Creates an empty value/subscriber map and dirty buffer with raw next ID zero.
    pub fn new() -> Self {
        Self {
            slots:         HashMap::new(),
            next_id:       0,
            pending_dirty: Vec::new(),
        }
    }

    /// Moves the initial value into a new unsubscribed slot and returns its typed handle.
    ///
    /// The raw counter advances before insertion. Although the signature requires
    /// `Clone + PartialEq`, this operation does not invoke those traits on the
    /// initial value. There is no checked exhaustion, collision reservation or
    /// cross-store uniqueness guarantee.
    ///
    /// # Panics
    ///
    /// The ordinary counter increment can panic when overflow checks are enabled;
    /// allocation and user value-drop behavior retain ordinary Rust semantics.
    pub fn create<T: 'static + Clone + PartialEq>(&mut self, initial: T) -> SignalHandle<T> {
        // Counter advancement precedes slot installation.
        let id = SignalId(self.next_id);
        self.next_id += 1;

        self.slots.insert(
            id,
            SignalSlot {
                value:       Box::new(initial),
                subscribers: HashSet::new(),
            },
        );

        SignalHandle {
            id,
            _marker: std::marker::PhantomData,
        }
    }

    /// Clones the current typed value from the caller's original store.
    ///
    /// # Panics
    ///
    /// Panics when the ID is missing or its stored type differs from `T`. User
    /// `Clone` runs synchronously and its panic or other behavior is not contained.
    /// A wrong store with a matching ID/type can silently return its own value.
    pub fn get<T: 'static + Clone>(&self, handle: SignalHandle<T>) -> T {
        self.slots
            .get(&handle.id)
            .and_then(|slot| slot.value.downcast_ref::<T>())
            .cloned()
            .expect("Signal type mismatch or missing signal")
    }

    /// Compares through user `PartialEq`, replacing the value only when unequal.
    ///
    /// An equal comparison skips stored-value replacement and new dirty IDs.
    /// Replacement appends every current subscriber in hash-set order, retaining duplicates
    /// already queued by other writes/signals. This does not directly mark a
    /// WidgetTree, apply UI work or issue a wakeup.
    ///
    /// # Panics
    ///
    /// Panics for a missing ID or stored-type mismatch. User comparison/value-drop
    /// behavior remains synchronous and is not caught or rolled back.
    pub fn set<T: 'static + Clone + PartialEq>(&mut self, handle: SignalHandle<T>, value: T) {
        let slot = self.slots.get_mut(&handle.id).expect("Signal missing");
        let current = slot.value.downcast_ref::<T>().expect("Signal type mismatch");

        if *current == value {
            return; // No stored-value replacement or new dirty IDs.
        }

        // Replace the value before collecting its current subscribers.
        slot.value = Box::new(value);
        for &node_id in &slot.subscribers {
            self.pending_dirty.push(node_id);
        }
    }

    /// Inserts the supplied node's membership, then clones the current typed value.
    ///
    /// Repeated subscription of that node to this signal is idempotent. Node
    /// liveness, creating-store identity and the caller's legal phase are not checked;
    /// the normal LayoutContext owner supplies its current node separately.
    ///
    /// # Panics
    ///
    /// Panics for a missing ID or stored-type mismatch, and propagates user `Clone`
    /// behavior. Membership is inserted before type checking/cloning, so a failed
    /// read need not roll it back.
    pub fn watch<T: 'static + Clone>(&mut self, handle: SignalHandle<T>, node_id: NodeId) -> T {
        let slot = self.slots.get_mut(&handle.id).expect("Signal missing");
        // Membership changes before the type check and user Clone.
        slot.subscribers.insert(node_id);
        slot.value.downcast_ref::<T>().cloned().expect("Signal type mismatch")
    }

    /// Moves out the whole pending buffer and leaves it empty, preserving raw duplicates and unspecified order.
    ///
    /// The existing frame owner applies returned IDs to WidgetTree layout dirtiness; this method applies no marks.
    pub fn take_pending_dirty(&mut self) -> Vec<NodeId> {
        std::mem::take(&mut self.pending_dirty)
    }

    /// Removes the node's membership from every signal.
    ///
    /// Stored values, handles and already queued dirty IDs remain unchanged; cleanup is explicit.
    pub fn remove_subscriber(&mut self, node_id: NodeId) {
        for slot in self.slots.values_mut() {
            slot.subscribers.remove(&node_id);
        }
    }

    /// Returns immediately for an empty slice; otherwise deduplicates requested IDs and removes their memberships across all slots.
    ///
    /// It does not purge queued dirty IDs, remove values or invalidate handles.
    pub fn remove_subscribers(&mut self, node_ids: &[NodeId]) {
        if node_ids.is_empty() {
            return;
        }

        let set: HashSet<NodeId> = node_ids.iter().copied().collect();

        for slot in self.slots.values_mut() {
            slot.subscribers.retain(|id| !set.contains(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_and_get() {
        let mut store = SignalStore::new();
        let handle = store.create(42u32);
        assert_eq!(store.get(handle), 42);
    }

    #[test]
    fn set_and_get() {
        let mut store = SignalStore::new();
        let handle = store.create(10i32);
        store.set(handle, 20);
        assert_eq!(store.get(handle), 20);
    }

    #[test]
    fn set_equal_no_dirty() {
        let mut store = SignalStore::new();
        let handle = store.create(5u32);
        let node = NodeId(1);
        store.watch(handle, node);
        let _ = store.take_pending_dirty();
        store.set(handle, 5); // same value
        assert!(store.take_pending_dirty().is_empty());
    }

    #[test]
    fn set_different_marks_dirty() {
        let mut store = SignalStore::new();
        let handle = store.create(5u32);
        let node = NodeId(1);
        store.watch(handle, node);
        let _ = store.take_pending_dirty();
        store.set(handle, 10);
        let dirty = store.take_pending_dirty();
        assert_eq!(dirty, vec![node]);
    }

    #[test]
    fn watch_subscribes() {
        let mut store = SignalStore::new();
        let handle = store.create(false);
        let node = NodeId(3);
        let val = store.watch(handle, node);
        assert!(!val);
        store.set(handle, true);
        let dirty = store.take_pending_dirty();
        assert_eq!(dirty, vec![node]);
    }

    #[test]
    fn multiple_subscribers() {
        let mut store = SignalStore::new();
        let handle = store.create(0u32);
        let n1 = NodeId(5);
        let n2 = NodeId(12);
        store.watch(handle, n1);
        store.watch(handle, n2);
        let _ = store.take_pending_dirty();
        store.set(handle, 1);
        let mut dirty = store.take_pending_dirty();
        dirty.sort_by_key(|n| n.0);
        assert_eq!(dirty, vec![n1, n2]);
    }

    #[test]
    fn remove_subscriber_no_dirty() {
        let mut store = SignalStore::new();
        let handle = store.create(0u32);
        let n1 = NodeId(1);
        let n2 = NodeId(2);
        store.watch(handle, n1);
        store.watch(handle, n2);
        let _ = store.take_pending_dirty();
        store.remove_subscriber(n1);
        store.set(handle, 99);
        let dirty = store.take_pending_dirty();
        assert_eq!(dirty, vec![n2]);
    }

    #[test]
    fn take_pending_dirty_clears() {
        let mut store = SignalStore::new();
        let handle = store.create(0u32);
        let node = NodeId(1);
        store.watch(handle, node);
        let _ = store.take_pending_dirty();
        store.set(handle, 1);
        let first = store.take_pending_dirty();
        assert_eq!(first.len(), 1);
        let second = store.take_pending_dirty();
        assert!(second.is_empty());
    }

    #[test]
    fn type_safety_via_handle() {
        let mut store = SignalStore::new();
        let bool_handle = store.create(true);
        let string_handle = store.create("hello".to_string());
        assert_eq!(store.get(bool_handle), true);
        assert_eq!(store.get(string_handle), "hello");
    }
}
