//! Shared output slot for explicit HAL220 Breadcrumbs navigation choices.
//!
//! The widget publishes a caller-defined [`CrumbId`]. The application consumes
//! the value and performs navigation; this model provides no queue, routing,
//! history, persistence, or reactive scheduling.

use std::{cell::Cell, rc::Rc};

use crate::widgets::breadcrumbs::CrumbId;

/// UI-local shared single-slot output for a Breadcrumbs navigation choice.
///
/// Cloning the Rc shares the same Cell; each write replaces any unread value.
/// Consumers can use `take()` to retrieve the current [`CrumbId`] and clear the
/// slot. The application owns destination interpretation and navigation execution.
pub type BreadcrumbsSink = Rc<Cell<Option<CrumbId>>>;

/// Creates a distinct navigation output slot initially containing None.
///
/// Pass a clone to the widget and consume values through the same shared slot;
/// construction does not schedule work or perform navigation.
pub fn breadcrumbs_sink() -> BreadcrumbsSink {
    Rc::new(Cell::new(None))
}
