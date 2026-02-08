// RFC-HAL-218: DropdownMenu Controller
// Action selector, not value control. Emits exactly one action per selection.
// Selection emitted to external sink immediately. Zero memory after emission.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::core::math::RectF;

/// Opaque identifier for a dropdown action.
pub type ActionId = u32;

/// A single dropdown menu entry: either an actionable item or a visual separator.
#[derive(Clone)]
pub enum DropdownAction {
    Action { id: ActionId, label: String },
    Separator,
}

/// External selection sink. Written by controller, read by caller.
/// Controller retains zero knowledge of emitted values.
pub type SelectionSink = Rc<Cell<Option<ActionId>>>;

/// Action selector controller for DropdownMenu.
/// Items are temporary (injected at show, cleared at dismiss).
/// Selection is emitted to an external sink — no internal selection state.
pub struct DropdownMenuController {
    open: bool,
    items: Vec<DropdownAction>,
    anchor_rect: Option<RectF>,
    selection_sink: SelectionSink,
}

impl DropdownMenuController {
    fn new(selection_sink: SelectionSink) -> Self {
        Self {
            open: false,
            items: Vec::new(),
            anchor_rect: None,
            selection_sink,
        }
    }

    /// Open the dropdown menu anchored to the given rect with the given items.
    /// Previous state is fully replaced.
    pub fn show(&mut self, anchor: RectF, items: Vec<DropdownAction>) {
        self.anchor_rect = Some(anchor);
        self.items = items;
        self.open = true;
    }

    /// Close and fully reset. Items and anchor cleared, no state survives.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.anchor_rect = None;
        self.items.clear();
    }

    /// Emit selection to external sink, then dismiss. Zero retention.
    pub fn select(&mut self, id: ActionId) {
        self.selection_sink.set(Some(id));
        self.dismiss();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn items(&self) -> &[DropdownAction] {
        &self.items
    }

    pub fn anchor_rect(&self) -> Option<RectF> {
        self.anchor_rect
    }
}

/// Shared handle for cross-component access.
pub type DropdownMenuHandle = Rc<RefCell<DropdownMenuController>>;

/// Create a shared DropdownMenuController handle and its external selection sink.
pub fn dropdown_menu_handle() -> (DropdownMenuHandle, SelectionSink) {
    let sink = Rc::new(Cell::new(None));
    let ctrl = Rc::new(RefCell::new(DropdownMenuController::new(sink.clone())));
    (ctrl, sink)
}
