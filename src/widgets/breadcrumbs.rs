//! Externally resolved paths with ordinary, separately scoped menu sessions.
//!
//! The application supplies order, identity and destination meaning. Breadcrumbs
//! emits intents and keeps only its current presentation and internal target.

mod layout;

use std::{cell::Cell, rc::Rc};

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size},
        paint::{LAYER_CONTENT, LAYER_FOCUS},
        text_engine::GlyphRun,
        theme::Theme,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::{
        breadcrumbs::BreadcrumbsSink,
        dropdown_menu::{DropdownMenuHandle, dropdown_menu_handle},
        menu_item::{MenuItem, MenuItemId},
        tooltip::TooltipPayload,
    },
    platform::font_manager::DesktopFont,
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::menu_surface::MenuSurfaceOverlay,
};
use layout::{CrumbCell, CrumbTarget};

/// Caller-defined navigation key carried by Breadcrumbs intents.
///
/// The public tuple value is supplied by the application, not issued or validated
/// by this widget. Callers own uniqueness, path membership, and destination meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CrumbId(
    /// Application-defined navigation key, preserved verbatim in emitted intents.
    pub u32,
);

const SEPARATOR: &str = "›";

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    Current,
    Overflow,
}

#[derive(Clone, Copy)]
struct MenuSession {
    kind:   MenuKind,
    anchor: RectF,
    token:  u64,
}

/// Displays one caller-supplied path and emits explicit navigation choices.
///
/// The application owns the complete path, current identity and routing. A
/// preceding crumb writes its original ID to the supplied single-slot sink.
/// Hidden preceding entries use a separate ordinary dropdown. The current menu
/// remains opt-in and contains only explicitly supplied actions.
///
/// Current identity is explicit. Configuration setters do not schedule layout
/// or paint; mounted callers retain normal invalidation responsibilities.
pub struct Breadcrumbs {
    id:                  WidgetInternalId,
    sink:                BreadcrumbsSink,
    crumbs:              Vec<(CrumbId, String, bool)>,
    current_crumb:       Option<CrumbId>,
    roving:              Option<CrumbTarget>,
    hovered:             Option<CrumbTarget>,
    disabled:            bool,
    cells:               Vec<CrumbCell>,
    hidden:              Vec<usize>,
    layout_size:         Size,
    dropdown_controller: Option<DropdownMenuHandle>,
    dropdown_sink:       Option<Rc<Cell<Option<MenuItemId>>>>,
    dropdown_items:      Vec<MenuItem>,
    overflow_controller: DropdownMenuHandle,
    overflow_sink:       Rc<Cell<Option<MenuItemId>>>,
    pending_menu:        Option<MenuKind>,
    session:             Cell<Option<MenuSession>>,
    retired_capture:     Cell<bool>,
    overlay:             MenuSurfaceOverlay,
}

impl Breadcrumbs {
    /// Creates an empty enabled display. It preserves any unread navigation intent.
    pub fn new(sink: BreadcrumbsSink) -> Self {
        let (overflow_controller, overflow_sink) = dropdown_menu_handle();
        Self {
            id: WidgetInternalId::new(),
            sink,
            crumbs: Vec::new(),
            current_crumb: None,
            roving: None,
            hovered: None,
            disabled: false,
            cells: Vec::new(),
            hidden: Vec::new(),
            layout_size: Size::zero(),
            dropdown_controller: None,
            dropdown_sink: None,
            dropdown_items: Vec::new(),
            overflow_controller,
            overflow_sink,
            pending_menu: None,
            session: Cell::new(None),
            retired_capture: Cell::new(false),
            overlay: MenuSurfaceOverlay::new(),
        }
    }

    /// Replaces the offered path without inferring hierarchy or current identity.
    ///
    /// Equal content is inert. Changed content retires the old menu and geometry.
    /// Callers own stable distinct IDs, path coherence and mounted invalidation.
    pub fn set_crumbs(&mut self, crumbs: &[(CrumbId, &str, bool)]) {
        if self.crumbs.len() == crumbs.len()
            && self
                .crumbs
                .iter()
                .zip(crumbs)
                .all(|(old, new)| old.0 == new.0 && old.1 == new.1 && old.2 == new.2)
        {
            return;
        }

        self.retire_menu();
        self.pending_menu = None;
        self.crumbs = crumbs.iter().map(|(id, label, enabled)| (*id, (*label).to_owned(), *enabled)).collect();
        self.cells.clear();
        self.hidden.clear();
        self.hovered = None;
    }

    /// Stores the explicit current identity. None infers no replacement.
    ///
    /// A change retires obsolete geometry and menus, without navigating or
    /// requesting invalidation.
    pub fn set_current_crumb(&mut self, id: Option<CrumbId>) {
        if self.current_crumb != id {
            self.retire_menu();
            self.pending_menu = None;
            self.current_crumb = id;
            self.cells.clear();
        }
    }

    /// Stores the input gate and retires a menu when disabling the display.
    ///
    /// This does not replace the ordinary mounted availability transaction.
    pub fn set_disabled(&mut self, disabled: bool) {
        if self.disabled != disabled {
            self.disabled = disabled;
            if disabled {
                self.retire_menu();
                self.pending_menu = None;
                self.hovered = None;
            }
        }
    }

    /// Configures the independent, optional current-crumb menu.
    ///
    /// IDs remain caller-authored intents. Replacing the configuration retires
    /// any existing session. The caller supplies normal mounted invalidation.
    pub fn enable_dropdown(&mut self, controller: DropdownMenuHandle, sink: Rc<Cell<Option<MenuItemId>>>, items: Vec<MenuItem>) {
        self.retire_menu();
        self.pending_menu = None;
        self.dropdown_controller = Some(controller);
        self.dropdown_sink = Some(sink);
        self.dropdown_items = items;
    }

    fn has_dropdown(&self) -> bool {
        self.dropdown_controller.is_some() && !self.dropdown_items.is_empty()
    }

    fn controller(&self, kind: MenuKind) -> Option<&DropdownMenuHandle> {
        match kind {
            MenuKind::Current => self.dropdown_controller.as_ref(),
            MenuKind::Overflow => Some(&self.overflow_controller),
        }
    }

    fn retire_menu(&self) {
        if let Some(session) = self.session.take()
            && let Some(controller) = self.controller(session.kind)
        {
            self.retired_capture.set(true);
            let mut controller = controller.borrow_mut();
            if controller.surface().session() == session.token {
                controller.dismiss();
            }
        }
    }

    pub(crate) fn take_capture_retirement(&self) -> bool {
        self.retired_capture.replace(false) && self.session.get().is_none()
    }

    fn eligible(&self, target: CrumbTarget) -> bool {
        self.cells
            .iter()
            .find(|cell| cell.target == target)
            .is_some_and(|cell| self.cell_eligible(cell))
    }

    fn cell_eligible(&self, cell: &CrumbCell) -> bool {
        !self.disabled && cell.enabled && (!cell.current || self.has_dropdown())
    }

    fn input_geometry_current(&self, cx: &EventContext) -> bool {
        !self.cells.is_empty() && cx.widget_viewport_rect().is_some_and(|owner| owner.size() == self.layout_size)
    }

    fn focus_target(&self) -> Option<CrumbTarget> {
        let target = self.roving.map(|target| match target {
            CrumbTarget::Entry(id) if self.hidden.iter().any(|index| self.crumbs[*index].0 == id) => CrumbTarget::Overflow,
            other => other,
        });
        target
            .filter(|target| self.cells.iter().any(|cell| cell.target == *target) && self.eligible(*target))
            .or_else(|| self.cells.iter().find(|cell| self.cell_eligible(cell)).map(|cell| cell.target))
    }

    fn move_focus(&mut self, delta: isize) {
        let Some(target) = self.focus_target() else { return };
        let index = self.cells.iter().position(|cell| cell.target == target).unwrap();
        let mut next = index as isize + delta;
        while next >= 0 && next < self.cells.len() as isize {
            let target = self.cells[next as usize].target;
            if self.cell_eligible(&self.cells[next as usize]) {
                self.roving = Some(target);
                return;
            }
            next += delta;
        }
    }

    fn activate(&mut self, target: CrumbTarget, cx: &mut EventContext) {
        if !self.eligible(target) {
            return;
        }
        let menu = match target {
            CrumbTarget::Overflow => Some(MenuKind::Overflow),
            CrumbTarget::Entry(id) if Some(id) == self.current_crumb => Some(MenuKind::Current),
            CrumbTarget::Entry(id) => {
                self.sink.set(Some(id));
                None
            }
        };
        if let Some(kind) = menu {
            self.pending_menu = Some(kind);
            cx.request_keyboard_capture();
        }
        cx.invalidate_paint();
    }

    fn menu_target(&self, kind: MenuKind) -> Option<CrumbTarget> {
        match kind {
            MenuKind::Current => self.current_crumb.map(CrumbTarget::Entry),
            MenuKind::Overflow => Some(CrumbTarget::Overflow),
        }
    }

    fn menu_anchor(&self, kind: MenuKind, owner: RectF) -> Option<RectF> {
        let target = self.menu_target(kind)?;
        let cell = self.cells.iter().find(|cell| cell.target == target && self.eligible(target))?;
        Some(cell.rect.translate(owner.x, owner.y))
    }

    fn bridge_selection(&self) {
        let Some(session) = self.session.get() else { return };
        let Some(controller) = self.controller(session.kind) else { return };
        if controller.borrow().surface().session() != session.token {
            return;
        }
        let selected = match session.kind {
            MenuKind::Current => self.dropdown_sink.as_ref().and_then(|sink| sink.take()),
            MenuKind::Overflow => self
                .overflow_sink
                .take()
                .filter(|id| self.hidden.iter().any(|index| self.crumbs[*index].0.0 == *id && self.crumbs[*index].2)),
        };
        if let Some(id) = selected {
            self.sink.set(Some(CrumbId(id)));
        }
    }

    pub(crate) fn prepare_menu_surface(&self, text: &mut dyn crate::core::text_engine::TextEngine, theme: &Theme, owner: RectF, viewport: RectF) -> bool {
        let Some(session) = self.session.get() else { return false };
        if owner.size() != self.layout_size || self.menu_anchor(session.kind, owner) != Some(session.anchor) {
            self.retire_menu();
            return false;
        }
        let Some(controller) = self.controller(session.kind) else { return false };
        let controller = controller.borrow();
        if controller.surface().session() != session.token || !controller.is_open() {
            return false;
        }
        self.overlay
            .prepare(text, theme, controller.surface(), (session.anchor.x, session.anchor.bottom()), session.anchor.width.max(120.0), owner, viewport)
    }

    pub(crate) fn window_menu_open(&self) -> bool {
        self.session.get().is_some_and(|session| {
            self.controller(session.kind).is_some_and(|controller| {
                let controller = controller.borrow();
                controller.surface().session() == session.token && self.overlay.window_popup_open(controller.surface())
            })
        })
    }
}

fn label_run(theme: &Theme, text: &mut dyn crate::core::text_engine::TextEngine, caption: &str, current: bool) -> GlyphRun {
    let font = if current {
        theme.ui_text(theme.typography.font_size, DesktopFont::SemiBold)
    } else {
        theme.ui_body(theme.typography.font_size)
    };
    font.shape(text, caption)
}

impl WidgetDowncast for Breadcrumbs {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Breadcrumbs {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let projection = layout::resolve(&self.crumbs, self.current_crumb, cx, constraints);
        if self.cells != projection.cells || self.hidden != projection.hidden || self.layout_size != projection.size {
            self.retire_menu();
            self.pending_menu = None;
            self.hovered = None;
        }
        self.cells = projection.cells;
        self.hidden = projection.hidden;
        self.layout_size = projection.size;
        LayoutResult::fit(self.layout_size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        if self.cells.is_empty() {
            return;
        }
        let stock = cx.theme.ordinary_breadcrumbs();
        let inset = layout::inset(cx.theme);
        let separator = cx.theme.ui_body(cx.theme.typography.font_size).shape(cx.text_engine, SEPARATOR);
        let focus_target = self.focus_target();
        let tip_clip = cx.own_presentation_geometry().and_then(|geometry| {
            geometry
                .clip
                .translate(geometry.cumulative_scroll.0, geometry.cumulative_scroll.1)
                .intersection(&rect)
        });
        cx.scene.begin_clip(rect, None);
        for cell in &self.cells {
            let bounds = cell.rect.translate(rect.x, rect.y);
            let current = cell.current;
            let enabled = self.cell_eligible(cell);
            if let Some(gap) = cell.separator {
                let gap = gap.translate(rect.x, rect.y);
                cx.scene.push_text_with_backgrounds(
                    &separator,
                    gap.x + (gap.width - separator.width) * 0.5,
                    gap.y + (gap.height - separator.height) * 0.5,
                    cx.theme.colors.typography.muted,
                    vec![],
                    LAYER_CONTENT + 1,
                    None,
                );
            }
            if current && !stock {
                cx.scene.push_rect(bounds, cx.theme.colors.controls.background_pressed, LAYER_CONTENT, None);
            }
            let unavailable = self.disabled || !cell.enabled;
            let color = if unavailable {
                cx.theme.disabled_control_ink()
            } else if !stock {
                cx.theme.colors.controls.text
            } else if current || (enabled && self.hovered == Some(cell.target)) {
                cx.theme.colors.typography.primary
            } else {
                cx.theme.colors.typography.secondary
            };
            let run = label_run(cx.theme, cx.text_engine, &cell.caption, current);
            cx.scene.push_text_with_backgrounds(
                &run,
                bounds.x + inset.min((bounds.width - run.width).max(0.0) * 0.5),
                bounds.y + (bounds.height - run.height) * 0.5,
                color,
                vec![],
                LAYER_CONTENT + 1,
                None,
            );
            if enabled && self.hovered == Some(cell.target) {
                cx.scene.push_rect(
                    RectF::new(bounds.x + inset.min(bounds.width * 0.5), bounds.bottom() - 3.0, (bounds.width - inset * 2.0).max(0.0), cx.one_px()),
                    cx.theme.colors.borders.strong,
                    LAYER_CONTENT + 2,
                    None,
                );
            }
            if enabled && cx.has_focus_cue() && focus_target == Some(cell.target) && bounds.width >= 6.0 && bounds.height >= 6.0 {
                cx.scene.push_border_rect(
                    RectF::new(bounds.x + 1.0, bounds.y + 1.0, bounds.width - 2.0, bounds.height - 2.0),
                    cx.theme.colors.borders.focus,
                    2.0,
                    LAYER_FOCUS,
                    None,
                );
            }
            if cell.shortened {
                let caption = match cell.source {
                    None => "Hidden locations",
                    Some(index) => &self.crumbs[index].1,
                };
                if let Some(visible) = tip_clip.and_then(|clip| bounds.intersection(&clip)) {
                    cx.register_tooltip(visible, TooltipPayload::Text(caption.to_owned()));
                }
            }
        }
        cx.scene.end_clip();
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        let Some(session) = self.session.get() else { return };
        let Some(controller) = self.controller(session.kind) else { return };
        let controller = controller.borrow();
        if controller.is_open() && controller.surface().session() == session.token {
            self.overlay.paint(
                cx,
                controller.surface(),
                (session.anchor.x, session.anchor.bottom()),
                session.anchor.width.max(120.0),
                tree_widget_id,
                Some(rect),
                rect,
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target || self.disabled {
            return false;
        }
        if !self.input_geometry_current(cx) {
            self.on_capture_leave(cx);
            cx.release_keyboard_capture();
            return false;
        }
        if let Some(session) = self.session.get()
            && let Some(controller) = self.controller(session.kind).cloned()
        {
            let mut controller = controller.borrow_mut();
            if controller.surface().session() != session.token {
                drop(controller);
                self.overlay.cancel_pointer_press(cx);
                self.retire_menu();
                cx.release_keyboard_capture();
                return true;
            }
            let (reply, changed) = self.overlay.handle_event_observed(cx, controller.surface_mut(), event, true);
            let closed = !controller.is_open();
            drop(controller);
            if let Some(consumed) = reply {
                if changed {
                    cx.invalidate_paint();
                }
                if closed {
                    self.bridge_selection();
                    self.session.set(None);
                    cx.release_keyboard_capture();
                }
                return consumed;
            }
        }
        match event {
            Event::Pointer(pointer) => {
                let (x, y) = pointer.local_pos;
                let point = Point::new(x, y);
                let visible = cx.owner_visible_region().is_some_and(|region| region.contains(point));
                let target = self.cells.iter().find(|cell| visible && cell.rect.contains(point)).map(|cell| cell.target);
                if pointer.kind == PointerEventKind::Move {
                    let hovered = target.filter(|target| self.eligible(*target));
                    if self.hovered != hovered {
                        self.hovered = hovered;
                        cx.invalidate_paint();
                    }
                    return false;
                }
                if pointer.kind == PointerEventKind::Down
                    && pointer.button == Some(PointerButton::Primary)
                    && let Some(target) = target.filter(|target| self.eligible(*target))
                {
                    self.roving = Some(target);
                    self.activate(target, cx);
                    return true;
                }
                false
            }
            Event::Key(key) if key.is_down => match key.key_code {
                KeyCode::Left | KeyCode::Right => {
                    self.move_focus(if key.key_code == KeyCode::Left { -1 } else { 1 });
                    cx.invalidate_paint();
                    true
                }
                KeyCode::Enter | KeyCode::Space if !key.is_repeat => {
                    if let Some(target) = self.focus_target() {
                        self.activate(target, cx);
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        self.focus_target().is_some()
    }
    fn hit_testable(&self) -> bool {
        self.focus_target().is_some()
    }
    fn accepts_keyboard_activation(&self) -> bool {
        self.focus_target().is_some()
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if !self.input_geometry_current(cx) {
            self.on_capture_leave(cx);
            cx.release_keyboard_capture();
            return;
        }
        if let Some(target) = self.focus_target() {
            self.activate(target, cx);
        }
    }

    fn capture_eligible(&self) -> bool {
        !self.disabled && (self.pending_menu.is_some() || self.session.get().is_some())
    }

    fn on_capture_enter(&mut self, cx: &mut EventContext) {
        if !self.input_geometry_current(cx) {
            self.on_capture_leave(cx);
            cx.release_keyboard_capture();
            return;
        }
        let Some(kind) = self.pending_menu.take() else {
            cx.release_keyboard_capture();
            return;
        };
        let Some(anchor) = cx.widget_viewport_rect().and_then(|owner| self.menu_anchor(kind, owner)) else {
            cx.release_keyboard_capture();
            return;
        };
        self.retire_menu();
        self.retired_capture.set(false);
        self.overlay.cancel_pointer_press(cx);
        self.overlay = MenuSurfaceOverlay::new();
        let items = match kind {
            MenuKind::Current => self.dropdown_items.clone(),
            MenuKind::Overflow => self
                .hidden
                .iter()
                .map(|index| {
                    let (id, label, enabled) = &self.crumbs[*index];
                    MenuItem::ActionRow {
                        id:       id.0,
                        label:    label.clone(),
                        icon:     None,
                        shortcut: None,
                        disabled: !enabled,
                        submenu:  None,
                    }
                })
                .collect(),
        };
        let Some(controller) = self.controller(kind) else {
            cx.release_keyboard_capture();
            return;
        };
        let mut controller = controller.borrow_mut();
        controller.show(anchor, items);
        self.session.set(Some(MenuSession {
            kind,
            anchor,
            token: controller.surface().session(),
        }));
        cx.invalidate_paint();
    }

    fn on_capture_leave(&mut self, cx: &mut EventContext) {
        self.overlay.cancel_pointer_press(cx);
        self.pending_menu = None;
        self.retire_menu();
        self.retired_capture.set(false);
        cx.invalidate_paint();
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        self.hovered = None;
        self.on_capture_leave(cx);
    }

    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        if self.hovered.take().is_some() {
            cx.invalidate_paint();
        }
    }

    fn on_unmount(&mut self) {
        self.pending_menu = None;
        self.retire_menu();
    }
}

#[cfg(test)]
mod tests;
