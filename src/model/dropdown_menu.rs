//! Action-menu session coordination under HAL-218/HAL-223.
//!
//! This controller stores temporary declarations and a trigger anchor, not a
//! selected application value. Capture lifetime stays with the mounted host.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    core::math::RectF,
    model::{
        menu_item::{MenuItem, MenuItemId},
        menu_surface::MenuSurface,
    },
};

/// Shared single-slot mailbox for a legacy selected item ID.
///
/// Show/dismiss clear the slot; accepted leaf selection dismisses before writing
/// it. Read it before the next clearing operation. It is not a queue or value binding.
pub type SelectionSink = Rc<Cell<Option<MenuItemId>>>;

/// Temporary dropdown menu state delegated to [`MenuSurface`].
///
/// The trigger host owns actual Capture entry/leave and geometry. This controller
/// coordinates the current anchor, path and result publication only.
pub struct DropdownMenuController {
    /// Delegated path/highlight/session and result transport.
    surface: MenuSurface,

    /// Actual trigger rectangle supplied by the host for the current session.
    anchor_rect: Option<RectF>,
}

impl DropdownMenuController {
    /// Creates a closed controller with no trigger anchor.
    fn new(selection_sink: SelectionSink) -> Self {
        Self {
            surface:     MenuSurface::new(selection_sink),
            anchor_rect: None,
        }
    }

    /// Replaces the trigger anchor and items, opening a fresh session and clearing results.
    pub fn show(&mut self, anchor: RectF, items: Vec<MenuItem>) {
        self.anchor_rect = Some(anchor);
        self.surface.show(items);
    }

    /// Opens owner-enrolled slots against the actual trigger anchor, awaiting facts.
    pub(crate) fn show_actions(&mut self, anchor: RectF, items: Vec<MenuItem>, slots: &[MenuItemId]) {
        self.anchor_rect = Some(anchor);
        self.surface.show_projected_actions(items, slots.iter().copied());
    }

    /// Clears the anchor, surface declarations and any pending selection.
    pub fn dismiss(&mut self) {
        self.anchor_rect = None;
        self.surface.dismiss();
    }

    /// Retires the anchor while preserving a result already emitted by a closed surface.
    ///
    /// An open surface is dismissed; successful leaf publication has already closed
    /// it and therefore survives this Capture teardown.
    pub(crate) fn retire_capture(&mut self) {
        self.anchor_rect = None;
        if self.surface.is_open() {
            self.surface.dismiss();
        }
    }

    /// Requests selection of a current enabled leaf, then clears the trigger anchor.
    ///
    /// Unknown, branch, disabled or closed-session selections emit nothing. The
    /// anchor is cleared even on refusal; accepted publication follows dismissal.
    pub fn select(&mut self, id: MenuItemId) {
        self.surface.select_id(id);
        self.anchor_rect = None;
    }

    /// Reports whether the interaction surface is open.
    pub fn is_open(&self) -> bool {
        self.surface.is_open()
    }

    /// Borrows the current effective root declarations.
    pub fn items(&self) -> &[MenuItem] {
        self.surface.items()
    }

    /// Returns the stored trigger anchor without computing popup placement.
    pub fn anchor_rect(&self) -> Option<RectF> {
        self.anchor_rect
    }

    /// Borrows delegated index/path interaction state.
    pub fn surface(&self) -> &MenuSurface {
        &self.surface
    }

    /// Mutably borrows interaction state without acquiring Capture or geometry ownership.
    pub fn surface_mut(&mut self) -> &mut MenuSurface {
        &mut self.surface
    }
}

/// UI-local shared dropdown controller handle.
///
/// Clones share one session and result path through `Rc<RefCell<_>>`.
pub type DropdownMenuHandle = Rc<RefCell<DropdownMenuController>>;

/// Creates a closed shared controller and its initially empty single-slot result mailbox.
pub fn dropdown_menu_handle() -> (DropdownMenuHandle, SelectionSink) {
    let sink = Rc::new(Cell::new(None));
    let ctrl = Rc::new(RefCell::new(DropdownMenuController::new(sink.clone())));
    (ctrl, sink)
}
