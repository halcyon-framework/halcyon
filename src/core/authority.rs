// ============================================================================
// SPEC-HAL-190: Authority Projection & Composite Widget Coordination
// ============================================================================
//
// This module implements the authority projection mechanism that allows
// sovereign widgets to own authoritative state and expose controlled,
// phase-bound access to child widgets.
//
// Invariants enforced:
// - INV-AUTH-SINGLE-OWNER: An authority has exactly one owner
// - INV-AUTH-INJECTION: Authority access is never constructed by widgets
// - INV-AUTH-PHASE-BOUND: Projections are valid only during the phase issued
// - INV-AUTH-READ-ONLY: Children cannot mutate authority directly
// - INV-AUTH-ANCESTOR-ONLY: Projection walks ancestor chain only
// - INV-AUTH-NO-SIBLING-READ: No sibling/cousin authority access
// ============================================================================

use std::{
    any::{Any, TypeId},
    collections::HashMap,
};

use crate::{core::widget_tree::NodeId, utils::id::TreeWidgetId};

// ============================================================================
// Step 1: Authority Marker Trait (SPEC-HAL-190 Section 13.1)
// ============================================================================

/// Marker trait for types that can be projected as authority.
///
/// This method-free marker identifies projectable types under SPEC-HAL-190 Section 13.1.
/// The marker alone does not register a value. The owning widget exposes its
/// value through [`Widget::provided_authority`](crate::core::widget::Widget::provided_authority).
///
/// An application panel can directly own one selection that a separately supplied
/// list and inspector read independently. The panel retains the selection when
/// either reader is removed.
///
/// # Examples
///
/// ```
/// use halcyon::core::authority::Authority;
/// use halcyon::widgets::tabular_view::row::RowId;
/// use std::any::TypeId;
///
/// struct Selection(Option<RowId>);
///
/// impl Authority for Selection {}
///
/// fn authority_id<A: Authority>(_: &A) -> TypeId {
///     TypeId::of::<A>()
/// }
///
/// let row = RowId::new();
/// let selection = Selection(Some(row));
///
/// assert_eq!(authority_id(&selection), TypeId::of::<Selection>());
/// assert_eq!(selection.0, Some(row));
/// ```
///
/// # Invariants
///
/// - INV-AUTH-QUALIFY-1: Only implement for state that passes the qualification filter:
///   1. Multiple consumers need to read it
///   2. Independent lifetime (meaningful even if consumers disappear)
///   3. Semantic weight (represents meaning, not presentation)
///   4. Single lawful owner
pub trait Authority: 'static {}

// ============================================================================
// Step 2: Projection Type (SPEC-HAL-190 Section 13.3)
// ============================================================================

/// Opaque construction marker for [`Projection`] with a private tuple field.
#[derive(Debug)]
pub struct SealedMarker(());

/// A shared view of an authority value issued for an engine phase.
///
/// The `'phase` parameter is the lifetime of the underlying authority borrow.
/// Rust checks that lifetime when a projection is used or stored in a field.
/// The engine context is responsible for issuing phase-bound borrows under
/// SPEC-HAL-190 Section 13.3.
///
/// [`LayoutContext::authority`](crate::core::widget::LayoutContext::authority)
/// checks the current node, then follows its parents toward the root. Read the
/// nearest match with [`Self::get`]. Lookup returns `None` if there is no current
/// node or matching authority on that path. See
/// [`Widget::as_authority_owner`](crate::core::widget::Widget::as_authority_owner)
/// for a complete tree example.
///
/// # Invariants
///
/// - The constructor is crate-private (INV-AUTH-PROJECTION-1).
/// - `Projection` implements neither `Clone` nor `Copy` (INV-AUTH-PROJECTION-2).
/// - Keep an issued projection within the phase that issued it (INV-AUTH-PHASE-BOUND).
///
/// # Example
///
/// This helper counts columns using the context supplied to a child's layout callback.
///
/// ```no_run
/// use halcyon::core::authority::Authority;
/// use halcyon::model::tabular::column::ColumnId;
/// use halcyon::prelude::LayoutContext;
///
/// struct Columns(Vec<ColumnId>);
///
/// impl Authority for Columns {}
///
/// fn column_count(cx: &LayoutContext<'_>) -> Option<usize> {
///     let columns = cx.authority::<Columns>()?;
///     Some(columns.get().0.len())
/// }
/// ```
pub struct Projection<'phase, A: Authority> {
    inner:   &'phase A,
    _sealed: SealedMarker,
}

impl<'phase, A: Authority> Projection<'phase, A> {
    pub(crate) fn new(inner: &'phase A) -> Self {
        Self {
            inner,
            _sealed: SealedMarker(()),
        }
    }

    /// Reborrow the authority immutably for the lifetime of the `&self` borrow.
    #[inline]
    pub fn get(&self) -> &A {
        self.inner
    }
}

// ============================================================================
// Step 3: AuthorityProvider Trait (SPEC-HAL-190 Section 13.2)
// ============================================================================

/// Trait for borrowing directly owned authority.
///
/// SPEC-HAL-190 Section 13.2 describes the registration pattern. WidgetTree calls
/// [`Widget::provided_authority`](crate::core::widget::Widget::provided_authority)
/// at insertion and during lookup. Implementing this separate trait alone does
/// not register authority. A widget's hook can delegate to [`Self::provided_authority`].
/// See [`Widget::as_authority_owner`](crate::core::widget::Widget::as_authority_owner)
/// for the tree example.
///
/// # Invariants
///
/// - INV-AUTH-REGISTER-1: A widget MUST return the same TypeId for its lifetime.
/// - INV-AUTH-REGISTER-2: Only direct ownership is permitted. A widget cannot
///   register authority it does not own.
///
/// # Example
///
/// This checks the borrows returned by the trait on a local panel.
///
/// ```
/// use halcyon::core::authority::{Authority, AuthorityProvider};
/// use halcyon::widgets::tabular_view::row::RowId;
/// use std::any::{Any, TypeId};
///
/// struct Selection(Option<RowId>);
///
/// impl Authority for Selection {}
///
/// struct Panel {
///     selection: Selection,
/// }
///
/// impl AuthorityProvider for Panel {
///     fn provided_authority(&self) -> Option<(&dyn Any, TypeId)> {
///         Some((&self.selection, TypeId::of::<Selection>()))
///     }
/// }
///
/// let row = RowId::new();
/// let mut panel = Panel {
///     selection: Selection(Some(row)),
/// };
///
/// let (value, type_id) = panel.provided_authority().unwrap();
/// let selection = value.downcast_ref::<Selection>().unwrap();
///
/// assert_eq!(type_id, TypeId::of::<Selection>());
/// assert!(std::ptr::eq(selection, &panel.selection));
/// assert_eq!(selection.0, Some(row));
/// assert!(panel.provided_authority_mut().is_none());
/// ```
pub trait AuthorityProvider {
    /// Request shared access to directly owned authority.
    ///
    /// A provider that supplies access returns `Some((authority, type_id))`
    /// with a type-erased borrow and a type ID stable for the widget's lifetime.
    /// The default returns `None`.
    fn provided_authority(&self) -> Option<(&dyn Any, TypeId)> {
        None
    }

    /// Request a mutable borrow for the owner's deferred mutation path.
    ///
    /// When supplied, `Some((authority, type_id))` carries a type-erased mutable
    /// borrow of directly owned authority and a type ID stable for the widget's
    /// lifetime. Override this method separately to supply mutable access. Its
    /// default returns `None`.
    fn provided_authority_mut(&mut self) -> Option<(&mut dyn Any, TypeId)> {
        None
    }
}

// ============================================================================
// Step 4: Authority Registry (SPEC-HAL-190 Section 13.2)
// ============================================================================

/// A widget node ID paired with an authority type ID for registration bookkeeping.
#[derive(Debug, Clone)]
pub struct AuthorityEntry {
    /// The NodeId of the widget providing this authority.
    pub node_id: NodeId,

    /// The TypeId of the authority being provided.
    pub type_id: TypeId,
}

/// Tracks the authority type IDs registered for each widget node.
///
/// SPEC-HAL-190 Section 13.2 describes this engine-maintained availability
/// mapping. INV-AUTH-MULTI-1 permits sovereign widgets to own multiple
/// authorities. Engine callers handle provider qualification, registration
/// lifecycle and ancestor lookup.
#[derive(Default)]
pub struct AuthorityRegistry {
    providers: HashMap<NodeId, Vec<TypeId>>,
}

impl AuthorityRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Append the authority type ID to the node's registrations, creating the
    /// node entry if needed. Repeated registrations of the same type are stored.
    pub fn register(&mut self, node_id: NodeId, type_id: TypeId) {
        self.providers.entry(node_id).or_default().push(type_id);
    }

    /// Remove the node's entire registration list, if present.
    pub fn unregister(&mut self, node_id: NodeId) {
        self.providers.remove(&node_id);
    }

    /// Check whether the node's registrations contain the given type ID.
    ///
    /// Returns `false` for an unregistered node.
    pub fn provides(&self, node_id: NodeId, type_id: TypeId) -> bool {
        self.providers.get(&node_id).map(|types| types.contains(&type_id)).unwrap_or(false)
    }

    /// Remove every node registration from the registry.
    pub fn clear(&mut self) {
        self.providers.clear();
    }

    /// Check if registry is empty.
    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }
}

// ============================================================================
// Step 6: Intent Trait (SPEC-HAL-190 Section 14.2)
// ============================================================================

/// Trait for structured requests expressing desired semantic change.
///
/// SPEC-HAL-190 Section 14.2 describes requests from child widgets. Use
/// [`EventContext::emit_intent`](crate::core::widget::EventContext::emit_intent)
/// during event handling. A `true` result means the request was buffered.
/// Only the authority owner decides what to apply during deferred handling.
///
/// # Examples
///
/// This checks recovery of a typed request from an erased intent.
///
/// ```
/// use halcyon::core::authority::Intent;
/// use halcyon::widgets::tabular_view::row::RowId;
/// use std::any::Any;
///
/// struct SelectRow(RowId);
///
/// impl Intent for SelectRow {
///     fn as_any(&self) -> &dyn Any {
///         self
///     }
/// }
///
/// let row = RowId::new();
/// let request = SelectRow(row);
/// let intent: &dyn Intent = &request;
///
/// assert_eq!(intent.as_any().downcast_ref::<SelectRow>().unwrap().0, row);
/// ```
///
/// # Invariants
///
/// - INV-INTENT-EMIT-1: Intents may only be emitted during event handling phase.
/// - INV-INTENT-EMIT-2: The child has no visibility into buffer contents or owner identity.
pub trait Intent: Any + Send {
    /// Downcast support for intent processing.
    ///
    /// Authority owners use this to downcast intents to concrete types
    /// during `process_intents()`.
    fn as_any(&self) -> &dyn Any;
}

// ============================================================================
// Step 7: Intent Buffer (SPEC-HAL-190 Section 14.1)
// ============================================================================

// SPEC-HAL-190 INV-INTENT-BUFFER-1 (draft) describes engine ownership of routed buffers.
// SPEC-HAL-190 (draft) INV-INTENT-PROCESS-2 and INV-INTENT-PROCESS-1 concern the drain and call for an admitted batch.
/// Stores pending intents for one authority owner in FIFO order.
///
/// Routed emission appends to this buffer. An eligible owner may later receive
/// its nonempty drained batch through [`AuthorityOwner::process_intents`].
#[derive(Default)]
pub struct IntentBuffer {
    intents: Vec<Box<dyn Intent>>,
}

impl IntentBuffer {
    /// Create a new empty intent buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Take ownership of an intent and append it to the buffer.
    pub fn push(&mut self, intent: Box<dyn Intent>) {
        self.intents.push(intent);
    }

    /// Move all pending intents out in insertion order, leaving an empty buffer.
    pub fn drain(&mut self) -> Vec<Box<dyn Intent>> {
        std::mem::take(&mut self.intents)
    }

    /// Check if the buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.intents.is_empty()
    }

    /// Get the number of pending intents.
    pub fn len(&self) -> usize {
        self.intents.len()
    }
}

/// Collection of pending-intent buffers keyed by owner.
///
/// In SPEC-HAL-190 Section 14.1, the engine owns these buffers and keys
/// them by the authority owner widget's `TreeWidgetId`.
#[derive(Default)]
pub struct IntentBuffers {
    buffers: HashMap<TreeWidgetId, IntentBuffer>,
}

impl IntentBuffers {
    /// Create a new empty intent buffer collection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Borrow the owner's buffer mutably, creating an empty one if absent.
    pub fn buffer_for(&mut self, owner_id: TreeWidgetId) -> &mut IntentBuffer {
        self.buffers.entry(owner_id).or_default()
    }

    /// Transfer the contents of nonempty buffers as `(owner_id, intents)` pairs.
    ///
    /// Each batch keeps its insertion order, and the order of owners is
    /// unspecified. The collection retains every owner entry with an empty buffer.
    pub fn drain_all(&mut self) -> Vec<(TreeWidgetId, Vec<Box<dyn Intent>>)> {
        let mut result = Vec::new();

        for (owner_id, buffer) in self.buffers.iter_mut() {
            if !buffer.is_empty() {
                result.push((*owner_id, buffer.drain()));
            }
        }

        result
    }

    /// Remove every owner entry and discard its pending intents.
    pub fn clear(&mut self) {
        self.buffers.clear();
    }

    /// Check if all buffers are empty.
    pub fn all_empty(&self) -> bool {
        self.buffers.values().all(|b| b.is_empty())
    }
}

// ============================================================================
// Step 9: AuthorityOwner Trait (SPEC-HAL-190 Section 14.4)
// ============================================================================

// SPEC-HAL-190 (draft) INV-INTENT-PROCESS-2 and INV-INTENT-PROCESS-1 concern the drain and single call for an admitted batch.
// SPEC-HAL-190 INV-INTENT-INDEPENDENCE (draft) calls for independent results because owner order is unspecified.
/// Receives deferred intents for a widget that exposes its authority owner via
/// [`as_authority_owner`](crate::core::widget::Widget::as_authority_owner).
///
/// After event routing and before layout, the engine calls [`Self::process_intents`]
/// for an admitted owner's nonempty drained batch. Owner order is unspecified,
/// so each batch's result must be independent of other owners' same-pass changes.
///
/// This example tests a standalone owner's reducer with an owned batch. The
/// owner checks its row and column IDs and accepts positive widths.
///
/// # Example
///
/// ```
/// use halcyon::core::authority::{AuthorityOwner, Intent};
/// use halcyon::model::tabular::column::ColumnId;
/// use halcyon::widgets::tabular_view::row::RowId;
/// use std::any::Any;
///
/// enum PanelIntent {
///     Select(RowId),
///     Resize(ColumnId, u32),
/// }
///
/// impl Intent for PanelIntent {
///     fn as_any(&self) -> &dyn Any {
///         self
///     }
/// }
///
/// struct Panel {
///     row: RowId,
///     column: ColumnId,
///     selection: Option<RowId>,
///     width: u32,
/// }
///
/// impl AuthorityOwner for Panel {
///     fn process_intents(&mut self, intents: Vec<Box<dyn Intent>>) {
///         for intent in intents {
///             match intent.as_any().downcast_ref::<PanelIntent>() {
///                 Some(PanelIntent::Select(row)) if *row == self.row => {
///                     self.selection = Some(*row);
///                 }
///                 Some(PanelIntent::Resize(column, width)) if *column == self.column && *width > 0 => {
///                     self.width = *width;
///                 }
///                 _ => {}
///             }
///         }
///     }
/// }
///
/// let row = RowId::new();
/// let column = ColumnId::new();
/// let mut panel = Panel {
///     row,
///     column,
///     selection: None,
///     width: 80,
/// };
///
/// panel.process_intents(vec![
///     Box::new(PanelIntent::Select(row)),
///     Box::new(PanelIntent::Resize(column, 120)),
///     Box::new(PanelIntent::Resize(column, 0)),
/// ]);
///
/// assert_eq!(panel.selection, Some(row));
/// assert_eq!(panel.width, 120);
/// ```
pub trait AuthorityOwner {
    /// Handles the owned `intents` batch for this authority owner.
    ///
    /// The engine empties the owner's buffer before passing the intents in
    /// insertion order. Validate requests against owner state and merge,
    /// reorder, clamp or reject as appropriate. Apply accepted changes
    /// through the owner's existing state and invalidation mechanisms.
    fn process_intents(&mut self, intents: Vec<Box<dyn Intent>>);
}

// ============================================================================
// Authority Lookup
// ============================================================================
//
// Authority lookup is implemented in WidgetTree::lookup_authority().
// There is exactly ONE lookup implementation (INV-AUTH-SINGLE-LOOKUP).
//
// The lookup algorithm (SPEC-HAL-190 Section 13.4):
// 1. Start from the requesting widget's NodeId
// 2. Walk the ancestor chain toward the root
// 3. For each ancestor, check if it provides the requested TypeId
// 4. Return the first (nearest) match as a Projection
//
// INV-AUTH-LOOKUP-1: Authority lookup is O(depth).
// INV-AUTH-LOOKUP-2: If multiple ancestors provide the same type, nearest wins.
// INV-AUTH-ANCESTOR-ONLY: Lookup only walks ancestors, never siblings/cousins.
// ============================================================================
