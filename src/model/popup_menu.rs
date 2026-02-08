// RFC-HAL-216: PopupMenu Controller
// Visibility coordinator. Items injected at show(), cleared at dismiss().
// Selection emitted to external sink immediately. Zero memory after emission.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Opaque identifier for a menu item.
pub type MenuItemId = u32;

/// A single menu entry: either an actionable item or a visual separator.
pub enum MenuItem {
    Action { id: MenuItemId, label: String },
    Separator,
}

/// External selection sink. Written by controller, read by caller.
/// Controller retains zero knowledge of emitted values.
pub type SelectionSink = Rc<Cell<Option<MenuItemId>>>;

/// Visibility coordinator for popup menu.
/// Items are temporary (injected at show, cleared at dismiss).
/// Selection is emitted to an external sink — no internal selection state.
pub struct PopupMenuController {
    open: bool,
    items: Vec<MenuItem>,
    selection_sink: SelectionSink,
}

impl PopupMenuController {
    fn new(selection_sink: SelectionSink) -> Self {
        Self {
            open: false,
            items: Vec::new(),
            selection_sink,
        }
    }

    /// Open the popup with the given items. Previous state is fully replaced.
    pub fn show(&mut self, items: Vec<MenuItem>) {
        self.items = items;
        self.open = true;
    }

    /// Close and fully reset. Items cleared, no state survives.
    pub fn dismiss(&mut self) {
        self.open = false;
        self.items.clear();
    }

    /// Emit selection to external sink, then dismiss. Zero retention.
    pub fn select(&mut self, id: MenuItemId) {
        self.selection_sink.set(Some(id));
        self.dismiss();
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }
}

/// Shared handle for cross-component access.
pub type PopupMenuHandle = Rc<RefCell<PopupMenuController>>;

/// Create a shared PopupMenuController handle and its external selection sink.
pub fn popup_menu_handle() -> (PopupMenuHandle, SelectionSink) {
    let sink = Rc::new(Cell::new(None));
    let ctrl = Rc::new(RefCell::new(PopupMenuController::new(sink.clone())));
    (ctrl, sink)
}
