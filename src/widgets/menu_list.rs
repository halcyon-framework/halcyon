//! An ordinary retained command surface using the shared popup menu machinery.
//!
//! ```
//! use halcyon::{widgets::menu_list::MenuList, model::menu_item::MenuItem};
//! let rows = [MenuItem::ActionRow { id: 17, label: "Inspect".into(), icon: None,
//!     shortcut: Some("Enter".into()), disabled: false, submenu: None }];
//! let list = MenuList::new(&rows)?.on_activate(|id| { let _requested = id; });
//! # let _ = list;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::{
    core::{
        event::{Event, EventPhase, PointerButton, PointerEventKind, TouchHit, TouchTap, TouchTarget},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::{
        menu_item::{MenuItem, MenuItemId},
        menu_surface::MenuSurface,
    },
    utils::id::WidgetInternalId,
    widgets::menu_surface::MenuSurfaceOverlay,
};
use std::{cell::Cell, collections::HashSet, rc::Rc};

/// A refused flat declaration. Replacement is atomic on all errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MenuListError {
    /// IDs must be unique, even for unavailable commands.
    #[error("duplicate command identity {0}")]
    DuplicateId(MenuItemId),

    /// Retained flat lists do not open submenus.
    #[error("retained command lists require leaf commands")]
    Submenu,

    /// A separator cannot lead, trail or follow another separator.
    #[error("invalid command separator position")]
    InvalidSeparator,
}

fn validate(items: &[MenuItem]) -> Result<(), MenuListError> {
    let mut ids = HashSet::new();
    let mut separator = true;

    for item in items {
        match item {
            MenuItem::Separator if separator => return Err(MenuListError::InvalidSeparator),
            MenuItem::Separator => separator = true,
            MenuItem::ActionRow { id, submenu, .. } => {
                // Retained command offers are flat; a branch cannot be installed.
                if submenu.is_some() {
                    return Err(MenuListError::Submenu);
                }

                // Unavailable commands still require distinct identities.
                if !ids.insert(*id) {
                    return Err(MenuListError::DuplicateId(*id));
                }

                separator = false;
            }
        }
    }

    // A nonempty offer must end with a command.
    if !items.is_empty() && separator {
        return Err(MenuListError::InvalidSeparator);
    }

    Ok(())
}

/// A single-focus command list. It owns neither a popup session nor a current value.
/// Qualified touch taps use the same command owner as pointer and keyboard input;
/// touch Down and canceled or scrolling gestures never execute a command.
pub struct MenuList {
    id:          WidgetInternalId,
    surface:     MenuSurface,
    rows:        MenuSurfaceOverlay,
    sink:        Rc<Cell<Option<MenuItemId>>>,
    on_activate: Option<Box<dyn FnMut(MenuItemId)>>,
    focused:     bool,
}

impl MenuList {
    /// Copies a validated flat declaration, including an empty one.
    ///
    /// # Errors
    ///
    /// Returns [`MenuListError`] for repeated IDs, any submenu or leading,
    /// trailing or consecutive separators. Disabled commands also need unique IDs.
    pub fn new(items: &[MenuItem]) -> Result<Self, MenuListError> {
        validate(items)?;

        let sink = Rc::new(Cell::new(None));
        Ok(Self {
            id: WidgetInternalId::new(),
            surface: MenuSurface::retained(items.to_vec(), sink.clone()),
            rows: MenuSurfaceOverlay::new(),
            sink,
            on_activate: None,
            focused: false,
        })
    }

    /// Replaces the authored callback without opening or closing a surface.
    /// Clears the current press qualification before storing the new callback.
    pub fn on_activate(mut self, callback: impl FnMut(MenuItemId) + 'static) -> Self {
        self.rows.reset_press();
        self.on_activate = Some(Box::new(callback));
        self
    }

    /// Copies a validated replacement and retires stale press, hover and highlight.
    /// Mounted callers report ordinary Layout invalidation after success.
    ///
    /// # Errors
    ///
    /// Returns [`MenuListError`] for the same declaration errors as [`Self::new`].
    /// A validation error leaves the existing rows and interaction state unchanged.
    pub fn set_items(&mut self, items: &[MenuItem]) -> Result<(), MenuListError> {
        validate(items)?;

        self.surface.replace_retained(items.to_vec());
        self.rows.reset_press();
        self.rows.clear_retained_hover();

        Ok(())
    }

    /// Borrows the current copied declaration.
    pub fn items(&self) -> &[MenuItem] {
        self.surface.items()
    }

    /// Returns the transient enabled command candidate, independently of focus.
    pub fn candidate(&self) -> Option<MenuItemId> {
        self.rows.retained_candidate(&self.surface)
    }

    fn deliver_activation(&mut self) {
        if let Some(id) = self.sink.take()
            && let Some(callback) = &mut self.on_activate
        {
            callback(id);
        }
    }
}

impl WidgetDowncast for MenuList {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for MenuList {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        true
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let natural = MenuSurfaceOverlay::compute_popup_rect(cx.text_engine, cx.theme, &self.surface, (0.0, 0.0), 0.0);
        let size = constraints.constrain(Size::new(natural.width, natural.height));
        self.rows.prepare_retained(cx.text_engine, cx.theme, &self.surface, size);
        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        self.rows.paint_retained(cx, &self.surface, rect);
        if self.focused {
            cx.paint_control_focus(rect, 0.0, rect.height * 0.5, false, 7);
        }
    }

    fn on_focus(&mut self, cx: &mut EventContext) {
        self.focused = true;
        cx.invalidate_paint();
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: crate::core::event::PointerId, _: crate::core::event::CancellationReason) {
        if self.rows.owns_pointer(pointer) {
            self.rows.reset_press();
            cx.invalidate_paint();
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.focused = false;
        self.rows.cancel_pointer_press(cx);
        cx.invalidate_paint();
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.rows.clear_retained_hover();
        cx.invalidate_paint();
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        // This retained list owns its target-phase interaction only.
        if phase != EventPhase::Target {
            return false;
        }

        // A different physical pointer cannot affect the armed command.
        if matches!(event, Event::Pointer(pe) if !self.rows.permits_pointer(pe.id)) {
            return false;
        }

        // A primary pointer-down requests this list's focus target.
        if matches!(event, Event::Pointer(pe) if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Primary)) {
            cx.request_focus();
        }

        // Reuse the common retained-menu owner for qualified input.
        let (reply, changed) = self.rows.handle_retained_event_observed(cx, &mut self.surface, event, self.focused);

        if changed {
            cx.invalidate_paint();
        }

        self.deliver_activation();

        reply.unwrap_or(false)
    }

    fn touch_target(&self, hit: TouchHit) -> Option<TouchTarget> {
        if !RectF::new(0.0, 0.0, hit.size.width, hit.size.height).contains(hit.local_position) {
            return None;
        }

        self.rows
            .retained_item_at(&self.surface, hit.local_position)
            .map(|(id, _)| TouchTarget::Item(u64::from(id)))
    }

    fn touch_target_revision(&self) -> Option<u64> {
        Some(self.surface.item_projection_revision())
    }

    fn on_touch_tap(&mut self, cx: &mut EventContext, tap: TouchTap) -> bool {
        // Resolve an actual command target before checking the live projection.
        let TouchTarget::Item(raw) = tap.target else { return false };
        let Ok(id) = MenuItemId::try_from(raw) else { return false };

        // The current owner clip qualifies the actual tap point.
        let visible = cx.owner_visible_region();

        if !visible.is_some_and(|clip| {
            tap.local_position.x >= clip.x && tap.local_position.x < clip.right() && tap.local_position.y >= clip.y && tap.local_position.y < clip.bottom()
        }) {
            return false;
        }

        // The live hit must still name this exact command identity.
        if self.rows.retained_item_at(&self.surface, tap.local_position).map(|(item, _)| item) != Some(id) {
            return false;
        }

        let accepted = self.rows.activate_retained(&mut self.surface, id, visible);

        if accepted {
            self.deliver_activation();
            cx.request_focus();
            cx.invalidate_paint();
        }

        accepted
    }
}
