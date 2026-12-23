//! Separate latest-only output slots for HAL219 selection and HAL420 authored reorder.
//!
//! The application consumes [`TabBarSink`] or [`TabReorderSink`] and applies its
//! own active/content/order policy. These UI-local slots provide no queue,
//! persistence, history, model mutation or reactive scheduling.

use std::{cell::Cell, rc::Rc};

use crate::widgets::tab_bar::TabId;

/// UI-local shared single-slot selection output from a TabBar.
/// Cloned Rc handles share one Cell; a write replaces an unread identity. Consume
/// with Cell::take. The application owns selection validation and content routing.
pub type TabBarSink = Rc<Cell<Option<TabId>>>;

/// Creates a distinct selection slot initially containing None.
/// Construction emits no intent and installs no widget or input role.
pub fn tab_bar_sink() -> TabBarSink {
    Rc::new(Cell::new(None))
}

/// One application-owned move proposed against an exact offered ordered preimage.
/// HAL420 leaves order/document mutation to the application. Before applying, validate
/// this preimage, source and destination against current identities and reject stale
/// or no-op moves. Receiving this request does not apply or acknowledge a reorder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabReorderRequest {
    /// Stable identity of the dragged offered tab.
    pub dragged: TabId,

    /// Insert before this offered identity, or append when None.
    pub before: Option<TabId>,

    /// Complete offered identity order before the proposed move, for caller revalidation.
    pub order: Vec<TabId>,
}

/// Separate UI-local latest-only slot for authored mouse reorder requests.
/// A write replaces an unread request. Use Cell::take to consume the owned, non-Copy
/// payload; cloning the Rc shares the slot without applying a move or selecting.
pub type TabReorderSink = Rc<Cell<Option<TabReorderRequest>>>;

/// Creates a distinct empty reorder slot without authoring a widget's reorder role.
pub fn tab_reorder_sink() -> TabReorderSink {
    Rc::new(Cell::new(None))
}
