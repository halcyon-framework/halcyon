//! Explicit resolved-path navigation display for HAL220.
//!
//! The application supplies path order, current identity, and destination meaning.
//! Breadcrumbs keeps local focus and menu presentation state and writes chosen
//! [`CrumbId`] values to a shared single-slot [`BreadcrumbsSink`]; it does not
//! perform navigation or infer a hierarchy.
//!
//! Current-crumb menus use the existing shared dropdown/overlay owners described
//! by HAL218 and HAL223. Configuration setters do not schedule layout or paint.

use std::{cell::Cell, rc::Rc};

use crate::{
    core::{
        event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind},
        layout::{Constraints, LayoutResult},
        math::{RectF, Size, snap_to_physical},
        paint::{LAYER_CONTENT, LAYER_FOCUS, RoundedCorners},
        paragraph::TextStyle,
        theme::InsetSurfaceRecipe,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::{
        breadcrumbs::BreadcrumbsSink,
        dropdown_menu::DropdownMenuHandle,
        menu_item::{MenuItem, MenuItemId},
    },
    platform::font_manager::FontWeight,
    utils::id::{TreeWidgetId, WidgetInternalId},
    widgets::menu_surface::MenuSurfaceOverlay,
};

/// Paints the selected-crumb recipe inside snapped insets of the supplied allocation.
/// The caller retains the original outer rectangle as the dropdown anchor.
fn paint_current_crumb(cx: &mut PaintContext, rect: RectF, recipe: &InsetSurfaceRecipe) {
    let scale = cx.scale_factor;
    let x_inset = if rect.width > 2.0 { 1.0 } else { 0.0 };
    let y_inset = if rect.height > 4.0 { 2.0 } else { 0.0 };
    let left = snap_to_physical(rect.x + x_inset, scale);
    let top = snap_to_physical(rect.y + y_inset, scale);
    let width = snap_to_physical(rect.right() - x_inset, scale) - left;
    let height = snap_to_physical(rect.bottom() - y_inset, scale) - top;
    let extent = width.min(height);
    if extent <= 0.0 {
        return;
    }

    let radius = 4.0_f32.min(extent * 0.5);
    cx.scene
        .push_rounded_rect(RectF::new(left, top, width, height), recipe.edge, RoundedCorners::uniform(radius), LAYER_CONTENT, None);

    for (i, gradient) in [&recipe.inner_edge, &recipe.face].into_iter().enumerate() {
        let inset = cx.one_px() * (i as f32 + 1.0);
        if extent > 2.0 * inset {
            cx.scene.push_gradient_rect(
                RectF::new(left + inset, top + inset, width - 2.0 * inset, height - 2.0 * inset),
                (radius - inset).max(0.0),
                gradient,
                LAYER_CONTENT + i as u32 + 1,
                None,
            );
        }
    }
}

/// Caller-defined navigation key carried by Breadcrumbs intents.
///
/// The public tuple value is supplied by the application, not issued or validated
/// by this widget. Callers own uniqueness, path membership, and destination meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CrumbId(
    /// Application-defined navigation key, preserved verbatim in emitted intents.
    pub u32,
);

/// Separator character rendered between crumbs.
const SEPARATOR: &str = "\u{203A}"; // › (single right-pointing angle quotation mark)

/// Displays a caller-supplied resolved path and emits explicit navigation choices.
///
/// The application owns the ordered path, current identity, and routing. The widget
/// keeps local focus and dropdown presentation state; an activation writes to the
/// provided [`BreadcrumbsSink`] rather than navigating. New writes replace unread
/// slot values.
///
/// Current selection is explicit: None does not select the last crumb automatically.
/// Configuration setters do not request layout/paint invalidation; mounted callers
/// supply the required invalidation through their ordinary mutation owner.
pub struct Breadcrumbs {
    /// Stable identity of this widget instance.
    id: WidgetInternalId,

    /// Shared single-slot output, written by activation and consumed by the application.
    sink: BreadcrumbsSink,

    /// Owned ordered (ID, label, enabled) snapshot; it carries no routing authority.
    crumbs: Vec<(CrumbId, String, bool)>,

    /// Explicit current identity; None and unmatched values are retained as supplied.
    current_crumb: Option<CrumbId>,

    /// Local keyboard index, clamped to endpoints on nonempty paths.
    focus_index: usize,

    /// Local observation of framework Focus.
    focused: bool,

    /// Local input/activation gate, independent of popup lifetime settlement.
    disabled: bool,

    /// Most recently laid-out widget-local crumb allocations.
    crumb_rects: Vec<RectF>,

    /// Explicitly supplied shared dropdown controller.
    dropdown_controller: Option<DropdownMenuHandle>,

    /// Legacy menu result slot consumed by the raw-ID bridge.
    dropdown_sink: Option<Rc<Cell<Option<MenuItemId>>>>,

    /// Explicit menu declarations cloned when opening; no destinations are inferred.
    dropdown_items: Vec<MenuItem>,

    /// Existing prepared shared-menu projection and popup renderer.
    overlay: MenuSurfaceOverlay,

    /// Last absolute rectangle painted for an explicit current crumb.
    cached_current_rect: Cell<RectF>,
}

impl Breadcrumbs {
    /// Prepares shared menu geometry from supplied owner/viewport and cached crumb cells.
    /// A missing current match falls back to the last cell or owner for anchoring only;
    /// this never infers or changes the current crumb identity.
    pub(crate) fn prepare_menu_surface(
        &self,
        text: &mut dyn crate::core::text_engine::TextEngine,
        theme: &crate::core::theme::Theme,
        owner: RectF,
        viewport: RectF,
    ) -> bool {
        let Some(controller) = &self.dropdown_controller else {
            return false;
        };

        let index = self
            .crumbs
            .iter()
            .position(|(id, _, _)| Some(*id) == self.current_crumb)
            .or_else(|| self.crumbs.len().checked_sub(1));
        let cell = index.and_then(|index| self.crumb_rects.get(index));
        let current = cell.map_or(owner, |cell| RectF::new(owner.x + cell.x, owner.y + cell.y, cell.width, cell.height));
        self.overlay
            .prepare(text, theme, controller.borrow().surface(), (current.x, current.bottom()), current.width.max(120.0), owner, viewport)
    }

    /// Reports the prepared shared host's window-popup state for the configured controller.
    pub(crate) fn window_menu_open(&self) -> bool {
        self.dropdown_controller
            .as_ref()
            .is_some_and(|controller| self.overlay.window_popup_open(controller.borrow().surface()))
    }

    /// Creates an empty, enabled, unfocused navigation display using the supplied slot.
    ///
    /// No current crumb or dropdown is selected and the focus index starts at zero.
    /// The supplied sink is retained without clearing a value already stored in it.
    pub fn new(sink: BreadcrumbsSink) -> Self {
        Self {
            id: WidgetInternalId::new(),
            sink,
            crumbs: Vec::new(),
            current_crumb: None,
            focus_index: 0,
            focused: false,
            disabled: false,
            crumb_rects: Vec::new(),
            dropdown_controller: None,
            dropdown_sink: None,
            dropdown_items: Vec::new(),
            overlay: MenuSurfaceOverlay::new(),
            cached_current_rect: Cell::new(RectF::new(0.0, 0.0, 0.0, 0.0)),
        }
    }

    /// Copies (ID, label, enabled) entries in their supplied order, replacing the path snapshot.
    ///
    /// The focus index is clamped only when the new path is nonempty and the index is
    /// out of range. Current identity and the navigation slot remain unchanged. This
    /// does not validate IDs, dismiss an existing dropdown, or request layout/paint;
    /// the caller retains path coherence and mounted invalidation responsibilities.
    pub fn set_crumbs(&mut self, crumbs: &[(CrumbId, &str, bool)]) {
        self.crumbs.clear();
        for &(id, label, enabled) in crumbs {
            self.crumbs.push((id, label.to_string(), enabled));
        }

        if !self.crumbs.is_empty() && self.focus_index >= self.crumbs.len() {
            self.focus_index = self.crumbs.len() - 1;
        }
    }

    /// Stores the explicitly supplied current identity without inferring a replacement.
    ///
    /// None leaves no current crumb; a value is not checked for membership or uniqueness.
    /// This does not navigate or request invalidation.
    pub fn set_current_crumb(&mut self, id: Option<CrumbId>) {
        self.current_crumb = id;
    }

    /// Stores the local disabled flag used by input, activation, and focus eligibility.
    ///
    /// This assignment does not itself settle Focus, dismiss a menu, clear the output
    /// slot, or request paint. It is not a mounted availability transaction.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    /// Replaces the explicit current-crumb dropdown controller, selection slot, and items.
    ///
    /// Nothing is inferred, validated, opened, or invalidated by configuration. An enabled
    /// current crumb opens this menu only with a controller and nonempty items. Chosen
    /// menu IDs are converted to [`CrumbId`] values; callers own the destination mapping.
    pub fn enable_dropdown(&mut self, controller: DropdownMenuHandle, sink: Rc<Cell<Option<MenuItemId>>>, items: Vec<MenuItem>) {
        self.dropdown_controller = Some(controller);
        self.dropdown_sink = Some(sink);
        self.dropdown_items = items;
    }

    /// Compares the supplied ID with the explicit current value; None matches no ID.
    fn is_current(&self, id: CrumbId) -> bool {
        self.current_crumb == Some(id)
    }

    /// Requires a configured controller and at least one explicitly supplied menu item.
    fn has_dropdown(&self) -> bool {
        self.dropdown_controller.is_some() && !self.dropdown_items.is_empty()
    }

    /// Attempts the indexed activation under the local widget/crumb enabled gates.
    /// The current-menu branch returns true after invoking open; other enabled crumbs
    /// write their raw ID and still return false. False therefore does not imply no effect.
    fn activate_crumb(&mut self, index: usize) -> bool {
        if self.disabled {
            return false;
        }

        if let Some((id, _, enabled)) = self.crumbs.get(index) {
            // SPEC-HAL-220 INV-F2 makes disabled crumbs ineligible for navigation or dropdown activation.
            if !enabled {
                return false; // INV-F2: disabled crumb is inert
            }

            // SPEC-HAL-220 INV-C2 and INV-C3 limit current-crumb activation to an explicitly configured dropdown.
            if self.is_current(*id) {
                // INV-C2: current crumb is non-navigational by default
                // INV-C3: unless dropdown is configured
                if self.has_dropdown() {
                    self.open_dropdown();
                    return true;
                }
                return false;
            }

            // Past crumb: emit navigation intent (INV-G1)
            self.sink.set(Some(*id));
        }

        false
    }

    /// Clones configured declarations and opens the controller at the last painted current rectangle.
    fn open_dropdown(&mut self) {
        if let Some(ref controller) = self.dropdown_controller {
            let trigger_rect = self.cached_current_rect.get();
            let items = self.dropdown_items.clone();
            controller.borrow_mut().show(trigger_rect, items);
        }
    }

    /// Consumes one menu result and wraps its raw ID for the navigation slot.
    /// The bridge does not revalidate path membership or change current/path state.
    fn bridge_dropdown_selection(&self) {
        if let Some(ref sink) = self.dropdown_sink {
            if let Some(menu_item_id) = sink.take() {
                self.sink.set(Some(CrumbId(menu_item_id)));
            }
        }
    }

    /// Scans the focus index in the requested direction without wrapping.
    /// Endpoint clamping precedes the enabled test and can leave the index on a disabled edge.
    fn move_focus(&mut self, delta: isize) {
        if self.crumbs.is_empty() {
            return;
        }

        let len = self.crumbs.len();
        let mut idx = self.focus_index as isize;
        for _ in 0..len {
            idx += delta;
            if idx < 0 {
                idx = 0;
                break;
            }
            if idx >= len as isize {
                idx = (len - 1) as isize;
                break;
            }

            if self.crumbs[idx as usize].2 {
                break;
            }
        }

        self.focus_index = idx.clamp(0, (len - 1) as isize) as usize;
    }

    /// Reads the controller's logical open state, independently of physical presentation.
    fn is_dropdown_open(&self) -> bool {
        self.dropdown_controller.as_ref().is_some_and(|c| c.borrow().is_open())
    }
}

impl WidgetDowncast for Breadcrumbs {
    /// Exposes this concrete widget for immutable type inspection.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this concrete widget for a scoped mutable downcast.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Breadcrumbs {
    /// Measures labels/separators and caches widget-local crumb rectangles.
    ///
    /// Height comes from the theme's button geometry; the reported width is capped by a
    /// finite parent maximum. Cells retain their measured geometry for clipped painting.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let font_size = cx.theme.typography.font_size;
        let padding_x = cx.theme.geometry.button.padding_x;
        let height = cx.theme.geometry.button.height;
        let medium = TextStyle {
            font_size,
            weight: FontWeight::Medium,
            ..TextStyle::default()
        };
        let mechanical = cx.theme.ordinary_breadcrumbs();
        let body = cx.theme.ui_body(font_size);
        let active = cx.theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);
        let light_style = (!cx.theme.is_dark() && mechanical).then_some(medium);

        self.crumb_rects.clear();
        let mut cursor_x = 0.0f32;

        let separator_run = body.shape(cx.text_engine, SEPARATOR);
        let separator_gap = separator_run.width + padding_x;

        for (i, (_, label, _)) in self.crumbs.iter().enumerate() {
            // Separator gap before each crumb except the first
            if i > 0 {
                cursor_x += separator_gap;
            }

            let run = body.shape(cx.text_engine, label);
            let width = if active.font.is_some() || light_style.is_some() {
                active
                    .shape_styled(cx.text_engine, label, light_style.as_ref())
                    .map_or(run.width, |active_run| run.width.max(active_run.width))
            } else {
                run.width
            };
            let crumb_width = width + padding_x * 2.0;
            self.crumb_rects.push(RectF::new(cursor_x, 0.0, crumb_width, height));
            cursor_x += crumb_width;
        }

        // INV-E3: Geometry is self-contained.
        let width = if constraints.max_width.is_finite() { cursor_x.min(constraints.max_width) } else { cursor_x };

        LayoutResult::fit(Size::new(width, height))
    }

    /// Paints the cached path cells, separators, and explicit current/focus presentation.
    ///
    /// The live theme supplies recipes and text styling. Painting records the absolute
    /// rectangle of a painted current crumb for dropdown anchoring; an empty path emits
    /// no ordinary crumb paint.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.crumbs.is_empty() {
            return;
        }

        let font_size = cx.theme.typography.font_size;
        let controls = &cx.theme.colors.controls;
        let recipe = cx.theme.breadcrumb_current_recipe();
        let mechanical = recipe.is_some();
        let medium = TextStyle {
            font_size,
            weight: FontWeight::Medium,
            ..TextStyle::default()
        };

        // INV-E3: Clip to widget bounds (overflow = clip).
        cx.scene.begin_clip(rect, None);

        let body = cx.theme.ui_body(font_size);
        let active = cx.theme.ui_text(font_size, crate::platform::font_manager::DesktopFont::SemiBold);
        let separator_run = body.shape(cx.text_engine, SEPARATOR);

        for (i, ((id, label, enabled), crumb_rect)) in self.crumbs.iter().zip(self.crumb_rects.iter()).enumerate() {
            let abs_rect = RectF::new(rect.x + crumb_rect.x, rect.y + crumb_rect.y, crumb_rect.width, crumb_rect.height);

            // Separator between crumbs (painted in the gap before this crumb)
            if i > 0 {
                let prev = &self.crumb_rects[i - 1];
                let gap_start = rect.x + prev.x + prev.width;
                let gap_end = abs_rect.x;
                let sep_x = gap_start + (gap_end - gap_start - separator_run.width) / 2.0;
                let sep_y = abs_rect.y + (abs_rect.height - separator_run.height) / 2.0;
                cx.scene
                    .push_text_with_backgrounds(&separator_run, sep_x, sep_y, cx.theme.colors.typography.muted, vec![], LAYER_CONTENT + 1, None);
            }

            let is_current = self.is_current(*id);

            // Background for current crumb (INV-E2: visually distinct)
            if is_current {
                if let Some(recipe) = &recipe {
                    paint_current_crumb(cx, abs_rect, recipe);
                } else {
                    cx.scene.push_rect(abs_rect, controls.background_pressed, LAYER_CONTENT, None);
                }

                // The actual allocation remains the dropdown anchor.
                self.cached_current_rect.set(abs_rect);
            }

            // Text label
            let text_color = if !*enabled || (mechanical && self.disabled) {
                cx.theme.colors.typography.muted // INV-F2: disabled = muted
            } else if mechanical {
                cx.theme.colors.typography.primary
            } else {
                controls.text
            };

            let mut run = if is_current && active.font.is_some() {
                active.shape(cx.text_engine, label)
            } else {
                body.shape(cx.text_engine, label)
            };
            let mut text_y = abs_rect.y + (abs_rect.height - run.height) * 0.5;
            if mechanical && is_current && active.font.is_none() {
                if let Ok(styled) = cx.text_engine.shape_styled(label, Some(&medium), font_size) {
                    text_y += run.ascent - styled.ascent;
                    run = styled;
                }
            }
            let text_x = abs_rect.x + (abs_rect.width - run.width) * 0.5;
            cx.scene
                .push_text_with_backgrounds(&run, text_x, text_y, text_color, vec![], LAYER_CONTENT + if mechanical { 3 } else { 1 }, None);

            let focus_target = if mechanical {
                !self.disabled && *enabled && (!is_current || self.has_dropdown())
            } else {
                !is_current
            };

            if self.focused && i == self.focus_index && focus_target {
                cx.scene
                    .push_border_rect(abs_rect, cx.theme.colors.borders.strong.with_alpha(0.35), cx.one_px(), LAYER_FOCUS + u32::from(mechanical), None);
            }
        }

        cx.scene.end_clip();
    }

    /// Delegates an open controller's menu overlay using the cached current anchor.
    ///
    /// Menu projection, painting, and popup ownership remain with the shared overlay.
    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if let Some(ref controller) = self.dropdown_controller {
            let ctrl = controller.borrow();
            if !ctrl.is_open() {
                return;
            }

            // Anchor dropdown below current crumb
            let current_rect = self.cached_current_rect.get();
            let min_width = current_rect.width.max(120.0);
            self.overlay
                .paint(cx, ctrl.surface(), (current_rect.x, current_rect.y + current_rect.height), min_width, tree_widget_id, Some(rect), rect);
        }
    }

    /// Handles enabled target-phase input, offering an open menu the event first.
    ///
    /// Primary pointer Down activates a cached local cell. Key Down Left/Right moves the
    /// bounded local index; Enter/Space attempts activation. Handling can request frames
    /// or publish a slot value without executing application navigation.
    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        // INV-F1: Disabled breadcrumbs are absolute.
        if self.disabled {
            return false;
        }

        let dropdown_open = self.is_dropdown_open();

        // If dropdown is open, delegate to overlay first (INV-D1: follows SPEC-HAL-218).
        if dropdown_open {
            if let Some(ref controller) = self.dropdown_controller {
                let mut ctrl = controller.borrow_mut();
                let (reply, changed) = self.overlay.handle_event_observed(cx, ctrl.surface_mut(), event, true);
                if let Some(consumed) = reply {
                    if changed {
                        cx.invalidate_paint();
                    }

                    drop(ctrl);
                    // Bridge dropdown selection to BreadcrumbsSink (INV-D3: no breadcrumb state mutation)
                    self.bridge_dropdown_selection();
                    return consumed;
                }
            }
        }

        match event {
            Event::Pointer(pe) => {
                if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Primary) {
                    let (lx, ly) = pe.local_pos;
                    for (i, crumb_rect) in self.crumb_rects.iter().enumerate() {
                        if lx >= crumb_rect.x && lx < crumb_rect.x + crumb_rect.width && ly >= crumb_rect.y && ly < crumb_rect.y + crumb_rect.height {
                            self.focus_index = i;
                            self.activate_crumb(i);
                            cx.request_continuous_frames();
                            return true;
                        }
                    }
                }
                false
            }
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Left => {
                    self.move_focus(-1);
                    cx.request_continuous_frames();
                    true
                }
                KeyCode::Right => {
                    self.move_focus(1);
                    cx.request_continuous_frames();
                    true
                }
                KeyCode::Enter | KeyCode::Space => {
                    self.activate_crumb(self.focus_index);
                    cx.request_continuous_frames();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// Returns this widget instance's stable internal identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Allows framework Focus unless the local disabled flag is set.
    fn focusable(&self) -> bool {
        !self.disabled
    }

    /// Records Focus and chooses the first enabled crumb when one exists.
    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;

        if let Some(idx) = self.crumbs.iter().position(|(_, _, enabled)| *enabled) {
            self.focus_index = idx;
        }
    }

    /// Clears local Focus and calls the existing dropdown dismissal when it is open.
    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;

        if self.is_dropdown_open() {
            if let Some(ref controller) = self.dropdown_controller {
                controller.borrow_mut().dismiss();
            }
        }
    }

    /// Allows the existing framework keyboard-activation entry while locally enabled.
    fn accepts_keyboard_activation(&self) -> bool {
        !self.disabled
    }

    /// Attempts activation at the local focus index when enabled.
    ///
    /// Paint is invalidated only for the helper's current-menu branch. An ordinary crumb
    /// can publish its ID while that helper returns false and requests no local repaint.
    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if self.disabled {
            return;
        }

        if self.activate_crumb(self.focus_index) {
            cx.invalidate_paint();
        }
    }

    /// Participates in framework hit testing; target routing still checks cached crumb cells.
    fn hit_testable(&self) -> bool {
        true
    }
}
