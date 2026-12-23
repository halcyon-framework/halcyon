//! Explicit context-menu invocation state under HAL-217/HAL-223.
//!
//! Callers supply the anchor and inert declarations. The shared menu surface
//! owns path/selection intent; application context and action execution remain
//! outside this UI-local controller.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::{
    core::math::{Point, RectF},
    model::{
        menu_item::{MenuItem, MenuItemId},
        menu_surface::MenuSurface,
    },
    runtime::actions::{ActionExposure, ActionRefusal},
};

/// Caller-supplied logical positioning basis for a context menu.
///
/// [`Self::origin`] computes the requested root origin; the prepared overlay may
/// clamp or reposition actual panels to its admitted viewport.
pub enum Anchor {
    /// Requested root origin at the supplied logical point.
    Point(Point),

    /// Requested root origin at the supplied rectangle's bottom-left corner.
    Rect(RectF),
}

impl Anchor {
    /// Returns the point, or `(rect.x, rect.y + rect.height)`, without viewport clamping.
    pub fn origin(&self) -> (f32, f32) {
        match self {
            Anchor::Point(p) => (p.x, p.y),
            Anchor::Rect(r) => (r.x, r.y + r.height),
        }
    }
}

/// Shared single-slot mailbox for a legacy selected item ID.
///
/// Show/dismiss clear the slot. Accepted leaf selection dismisses before writing
/// it, so the caller can take the result; it is not a queue or model binding.
pub type SelectionSink = Rc<Cell<Option<MenuItemId>>>;

/// Context-menu session and explicit anchor coordinator.
///
/// The surface owns index/path interaction. The caller supplies context and
/// consumes published legacy IDs; qualified managed execution remains external.
pub struct ContextMenuController {
    /// Shared menu interaction and result-publication state.
    surface: MenuSurface,

    /// Explicit invocation anchor, cleared by dismiss and select.
    anchor: Option<Anchor>,
}

impl ContextMenuController {
    /// Creates a closed controller with no anchor and the supplied result mailbox.
    fn new(selection_sink: SelectionSink) -> Self {
        Self {
            surface: MenuSurface::new(selection_sink),
            anchor:  None,
        }
    }

    /// Replaces the anchor and declarations, opening a fresh session and clearing results.
    pub fn show(&mut self, anchor: Anchor, items: Vec<MenuItem>) {
        self.anchor = Some(anchor);
        self.surface.show(items);
    }

    /// Opens a session with explicitly enrolled semantic command leaves.
    ///
    /// Duplicate enrollment IDs, engine-action requests or IDs that do not name leaf
    /// rows return `ActionRefusal::InvalidRequest` before changing the current anchor
    /// or session. Unenrolled leaves retain legacy ID emission; managed rows await
    /// current owner-published facts and emit opaque activation tokens.
    pub fn show_actions(&mut self, anchor: Anchor, items: Vec<MenuItem>, bindings: Vec<(MenuItemId, ActionExposure)>) -> Result<(), ActionRefusal> {
        MenuSurface::validate_action_bindings(&items, &bindings)?;

        self.anchor = Some(anchor);
        self.surface.show_actions(items, bindings);

        Ok(())
    }

    /// Clears the anchor and dismisses the surface, including pending results.
    pub fn dismiss(&mut self) {
        self.anchor = None;
        self.surface.dismiss();
    }

    /// Requests an enabled current leaf selection, then clears the anchor.
    ///
    /// The surface dismisses before accepted publication. Closed, unknown or invalid
    /// selections publish nothing, but this wrapper still clears its anchor.
    pub fn select(&mut self, id: MenuItemId) {
        self.surface.select_id(id);
        self.anchor = None;
    }

    /// Reports whether the surface remains open.
    pub fn is_open(&self) -> bool {
        self.surface.is_open()
    }

    /// Borrows the current effective root declarations.
    pub fn items(&self) -> &[MenuItem] {
        self.surface.items()
    }

    /// Borrows the current explicit anchor, if one is stored.
    pub fn anchor(&self) -> Option<&Anchor> {
        self.anchor.as_ref()
    }

    /// Borrows the index/path interaction surface without geometry ownership.
    pub fn surface(&self) -> &MenuSurface {
        &self.surface
    }

    /// Mutably borrows interaction state; it does not schedule projection or execution.
    pub fn surface_mut(&mut self) -> &mut MenuSurface {
        &mut self.surface
    }
}

/// UI-local shared context-menu controller handle.
///
/// Clones share one session and anchor through `Rc<RefCell<_>>`.
pub type ContextMenuHandle = Rc<RefCell<ContextMenuController>>;

/// Creates a closed shared controller and initially empty single-slot result mailbox.
///
/// The caller supplies each invocation's context and explicit anchor.
pub fn context_menu_handle() -> (ContextMenuHandle, SelectionSink) {
    let sink = Rc::new(Cell::new(None));
    let ctrl = Rc::new(RefCell::new(ContextMenuController::new(sink.clone())));
    (ctrl, sink)
}
