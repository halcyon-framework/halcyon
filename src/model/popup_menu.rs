//! Explicit popup visibility and intent transport under HAL-216/HAL-223.
//!
//! The shared controller delegates index/path interaction to the menu surface.
//! Its single-slot result mailbox is not application state or action execution.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::model::{
    menu_item::{MenuItem, MenuItemId},
    menu_surface::MenuSurface,
};

/// Shared single-slot mailbox for a legacy selected item ID.
///
/// The controller clears it on show and dismiss, then publishes an accepted
/// selection after dismissal. The caller must take the result before another
/// show/dismiss clears it; this is neither a queue nor a reactive binding.
pub type SelectionSink = Rc<Cell<Option<MenuItemId>>>;

/// Popup session coordinator backed by a shared [`MenuSurface`].
///
/// Show replaces the temporary declarations. Accepted selection dismisses first,
/// then publishes to the external mailbox; no chosen application value is stored.
pub struct PopupMenuController {
    /// Delegated session, path and selection-publication state.
    surface: MenuSurface,
}

impl PopupMenuController {
    /// Creates a closed surface using the caller-owned single-slot result mailbox.
    fn new(selection_sink: SelectionSink) -> Self {
        Self {
            surface: MenuSurface::new(selection_sink),
        }
    }

    /// Replaces the session's declarations and opens it, clearing any previous result.
    pub fn show(&mut self, items: Vec<MenuItem>) {
        self.surface.show(items);
    }

    /// Dismisses the session and clears declarations, highlight, path and pending results.
    pub fn dismiss(&mut self) {
        self.surface.dismiss();
    }

    /// Requests selection of a current enabled leaf ID.
    ///
    /// Unknown, unavailable, branch or closed-session selections do nothing. An
    /// accepted selection dismisses before publishing its ID or managed token.
    pub fn select(&mut self, id: MenuItemId) {
        self.surface.select_id(id);
    }

    /// Reports whether the delegated surface is open.
    pub fn is_open(&self) -> bool {
        self.surface.is_open()
    }

    /// Borrows the current effective root declarations.
    pub fn items(&self) -> &[MenuItem] {
        self.surface.items()
    }

    /// Borrows the interaction surface without granting geometry or input ownership.
    pub fn surface(&self) -> &MenuSurface {
        &self.surface
    }

    /// Mutably borrows index/path interaction state; callers still own lawful scheduling.
    pub fn surface_mut(&mut self) -> &mut MenuSurface {
        &mut self.surface
    }
}

/// UI-local shared controller handle.
///
/// Clones share the same session through `Rc<RefCell<_>>`; they do not create an
/// independent popup or result mailbox.
pub type PopupMenuHandle = Rc<RefCell<PopupMenuController>>;

/// Creates a closed shared controller and its initially empty single-slot result mailbox.
pub fn popup_menu_handle() -> (PopupMenuHandle, SelectionSink) {
    let sink = Rc::new(Cell::new(None));
    let ctrl = Rc::new(RefCell::new(PopupMenuController::new(sink.clone())));
    (ctrl, sink)
}
