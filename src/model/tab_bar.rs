// SPEC-HAL-219: TabBar Selection Intent Model
// External selection sink. Written by widget, read by caller.
// Widget retains zero knowledge of emitted values.
// No persistence, no history, no binding.

use std::{cell::Cell, rc::Rc};

use crate::widgets::tab_bar::TabId;

/// External selection sink. Written by TabBar widget, read by caller.
/// Widget retains zero knowledge of emitted values after write.
pub type TabBarSink = Rc<Cell<Option<TabId>>>;

/// Create a new TabBar selection sink.
pub fn tab_bar_sink() -> TabBarSink {
    Rc::new(Cell::new(None))
}

/// HAL-420 section 7: one application-owned move against an exact ordered preimage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabReorderRequest {
    pub dragged: TabId,
    pub before:  Option<TabId>,
    pub order:   Vec<TabId>,
}

/// Separate from selection; written once by a successfully completed mouse drop.
pub type TabReorderSink = Rc<Cell<Option<TabReorderRequest>>>;

pub fn tab_reorder_sink() -> TabReorderSink {
    Rc::new(Cell::new(None))
}
