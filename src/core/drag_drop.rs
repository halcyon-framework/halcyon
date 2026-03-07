//! RFC-HAL-241: Drag and Drop session management.
//!
//! Centralized drag state, owned by the interaction domain.
//! One active session at a time per INV-241.1.

use std::any::{Any, TypeId};

use crate::core::math::Point;
use crate::utils::id::TreeWidgetId;

/// Active drag session. One at a time per interaction domain.
pub struct DragSession {
    pub source_widget: TreeWidgetId,
    pub payload: Box<dyn Any>,
    pub payload_type: TypeId,
    pub current_target: Option<TreeWidgetId>,
    pub origin: Point,
    pub current_pos: Point,
}

impl DragSession {
    pub fn new(source: TreeWidgetId, payload: Box<dyn Any>, origin: Point) -> Self {
        let payload_type = (*payload).type_id();
        Self {
            source_widget: source,
            payload,
            payload_type,
            current_target: None,
            origin,
            current_pos: origin,
        }
    }
}

/// Drag/drop state manager. Lives in the interaction domain.
pub struct DragDropState {
    session: Option<DragSession>,
}

impl DragDropState {
    pub fn new() -> Self {
        Self { session: None }
    }

    pub fn start(&mut self, session: DragSession) {
        debug_assert!(
            self.session.is_none(),
            "Cannot start drag while another is active"
        );
        self.session = Some(session);
    }

    pub fn active(&self) -> bool {
        self.session.is_some()
    }

    pub fn session(&self) -> Option<&DragSession> {
        self.session.as_ref()
    }

    pub fn session_mut(&mut self) -> Option<&mut DragSession> {
        self.session.as_mut()
    }

    /// End the drag session, returning the session for payload delivery.
    pub fn end(&mut self) -> Option<DragSession> {
        self.session.take()
    }

    /// Cancel without delivering payload. Returns the current target (if any)
    /// so the caller can fire on_drag_leave.
    pub fn cancel(&mut self) -> Option<TreeWidgetId> {
        let target = self.session.as_ref().and_then(|s| s.current_target);
        self.session = None;
        target
    }
}

impl Default for DragDropState {
    fn default() -> Self {
        Self::new()
    }
}
