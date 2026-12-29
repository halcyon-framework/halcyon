//! Dialog Screen, configuration and checked appearance roles under HAL137 section M.
//!
//! [`Dialog`] builds real ordinary [`Button`] children inside the shared private
//! modal card. Callbacks stage an action index; ordinary Screen settlement
//! publishes the configured result through [`DialogHandle`] and requests close.
//! The existing modal/Screen owners retain opening, input, dismissal and focus
//! restoration. Construction and handle observations do not establish modal membership.

use std::{
    cell::{Cell, RefCell},
    fmt,
    rc::Rc,
};

use crate::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        event::{FusedInputEvent, KeyCode},
        icon::IconId,
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size},
        overlay_root::DismissPolicy,
        widget::{LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast},
        widget_tree::{ControlSubtreePlacement, NodeId},
    },
    model::dialog::DialogHandle,
    utils::id::WidgetInternalId,
    widgets::{
        button::{Button, ButtonTone},
        label::Label,
        modal_frame::{self, CONTENT_GAP, CardMetrics, HeadingLayout},
    },
};

/// Caller-supplied heading, initial body, ordered actions and dismissal policy.
///
/// All fields are explicit; this type has no Default implementation. Dialog keeps
/// the configuration immutable while its local body can change through
/// [`Dialog::with_body_update`]. Action keys and default/cancel flags are not
/// globally validated or given an alternate Button appearance.
pub struct DialogConfig {
    /// Heading text measured and wrapped by the shared card layout.
    pub title: String,

    /// Initial body text, copied into local body storage when Dialog is constructed.
    pub body: String,

    /// Ordered action definitions; each becomes one ordinary Button and keeps its configured result key.
    pub buttons: Vec<DialogButton>,

    /// Allows direct Escape dismissal through the existing overlay policy.
    /// When false, an Escape delivered to the Screen is still consumed and queues
    /// the first configured cancel action, if present.
    pub dismiss_on_escape: bool,

    /// Allows engine dismissal outside the cached actual panel rectangle.
    /// This does not grant the underlay the original modal press.
    pub dismiss_on_outside_click: bool,
}

/// One ordinary Dialog action with a caller-owned result key and focus/cancel flags.
/// Keys need not be unique globally. Default/cancel flags select existing behavior;
/// they do not change the ordinary Button's material, input or action ownership.
pub struct DialogButton {
    /// Caption copied into the real ordinary Button.
    pub label: String,

    /// Result string published when this configured action settles.
    pub key: String,

    /// Marks a candidate for initial deferred focus; the first default wins before cancel/first-button fallback.
    pub is_default: bool,

    /// Marks a cancel action; the first is used by the delivered Escape fallback when direct Escape dismissal is off.
    pub is_cancel: bool,
}

/// Refusal to assign an explicit appearance role to exactly one configured action key.
/// The original requested key is retained. Display explains the mismatch; the
/// standard Error implementation does not supply a chained source.
#[derive(Debug, PartialEq, Eq)]
pub enum DialogAppearanceError {
    /// No configured action has the requested key.
    UnknownButtonKey {
        /// Requested appearance key, retained unchanged in the refusal.
        key: String,
    },

    /// More than one configured action has the requested key.
    AmbiguousButtonKey {
        /// Requested appearance key whose configured matches are ambiguous.
        key: String,
    },
}

impl fmt::Display for DialogAppearanceError {
    /// Formats the missing/ambiguous-key explanation and the original requested key.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownButtonKey { key } => write!(f, "Dialog has no button with key {key:?}"),
            Self::AmbiguousButtonKey { key } => write!(f, "Dialog has multiple buttons with key {key:?}"),
        }
    }
}

impl std::error::Error for DialogAppearanceError {}

/// Local appearance metadata, independent of configured results and ordinary Button style.
#[derive(Clone, Default)]
struct DialogPresentation {
    /// Optional registry identity; configuration reserves the heading's existing icon offset.
    icon: Option<IconId>,

    /// Unique configured action indices that request dialog-level destructive emphasis.
    destructive: Vec<usize>,
}

/// Shared local body text and optional ordinary-Update producer, separate from immutable configuration.
struct DialogBody {
    /// Current owned body text, initially copied from DialogConfig.
    text: String,

    /// Optional engine-delta producer; None/equal replacements retain the current body.
    update: Option<Box<dyn FnMut(f32) -> Option<String>>>,
}

impl DialogBody {
    /// Starts static body storage without a live producer.
    fn new(text: String) -> Self {
        Self { text, update: None }
    }
}

/// HAL137 M: body text uses Main7 between shared chrome Main0..6 and the complete action group at Main16.
const DIALOG_BODY_LAYER: u32 = 7;

/// Logical gap between actual action Buttons and between wrapped footer rows.
const BUTTON_GAP: f32 = 8.0;

/// Private shared-card root that measures real action children and paints heading/body only.
struct DialogWidget {
    /// Stable retained identity for this private layout root.
    id: WidgetInternalId,

    /// Immutable configured heading/actions used by measurement.
    config: Rc<DialogConfig>,

    /// Explicit dialog-level appearance metadata, not ordinary Button styling.
    presentation: DialogPresentation,

    /// Current body and optional producer shared with the owning Screen.
    body: Rc<RefCell<DialogBody>>,

    /// Panel observation used by Screen outside-dismissal checks; Layout publishes local and Paint absolute bounds.
    panel_rect_shared: Rc<Cell<RectF>>,

    /// Layout-cached panel rectangle relative to the root.
    panel_rect: Cell<RectF>,

    /// Wrapped body lines published by Layout and read by Paint.
    body_lines: RefCell<Vec<String>>,

    /// Shared measured heading layout.
    heading: RefCell<HeadingLayout>,

    /// Layout-cached logical body start relative to the panel top.
    body_offset: Cell<f32>,

    /// Measured body line pitch and the stock Dark action band's local extent.
    body_line_height: Cell<f32>,
    action_bar:       Cell<Option<RectF>>,
}

impl DialogWidget {
    /// Retains immutable configuration and shared body/panel storage with empty layout caches.
    fn new(config: Rc<DialogConfig>, body: Rc<RefCell<DialogBody>>, panel_rect_shared: Rc<Cell<RectF>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            config,
            presentation: DialogPresentation::default(),
            body,
            panel_rect_shared,
            panel_rect: Cell::new(RectF::zero()),
            body_lines: RefCell::new(Vec::new()),
            heading: RefCell::new(HeadingLayout::default()),
            body_offset: Cell::new(0.0),
            body_line_height: Cell::new(0.0),
            action_bar: Cell::new(None),
        }
    }

    /// Stores explicit card/heading presentation without changing action controls.
    fn with_presentation(mut self, presentation: DialogPresentation) -> Self {
        self.presentation = presentation;
        self
    }
}

impl WidgetDowncast for DialogWidget {
    /// Exposes this private layout root for immutable concrete-type inspection.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this private layout root for a scoped mutable downcast.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DialogWidget {
    /// Calls the installed body producer with ordinary engine delta and publishes a changed string locally.
    /// None/equal text leaves layout untouched; changed text invalidates Layout without rebuilding action Buttons.
    fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
        let mut body = self.body.borrow_mut();
        let Some(update) = body.update.as_mut() else { return };

        let Some(next) = update(dt) else { return };

        if next != body.text {
            body.text = next;
            cx.invalidate_layout();
        }
    }

    /// Keeps ordinary Update participation while a producer exists, even after it returns None.
    fn needs_update(&self) -> bool {
        self.body.borrow().update.is_some()
    }

    /// Measures content-derived card width, wraps heading/body and arranges actual Button rows.
    /// Publishes the panel, text and heading caches without changing child membership or input ownership.
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let screen_width = if constraints.max_width.is_finite() {
            constraints.max_width
        } else {
            modal_frame::CARD_WIDTH + 2.0 * modal_frame::VIEWPORT_MARGIN
        };

        let desktop = cx.theme.is_dark();
        let font_size = cx.theme.typography.font_size;
        let body_font = cx.theme.ui_body(font_size);
        let heading_font = modal_frame::heading_font(cx.theme);
        let body_width = self
            .body
            .borrow()
            .text
            .split('\n')
            .map(|line| body_font.measure(cx.text_engine, line).0)
            .fold(0.0, f32::max);
        let heading_width = if desktop {
            self.config
                .title
                .split('\n')
                .map(|line| heading_font.measure(cx.text_engine, line).0)
                .fold(0.0, f32::max)
        } else {
            heading_font.measure(cx.text_engine, &self.config.title).0
        } + if self.presentation.icon.is_some() { 30.0 } else { 0.0 };

        let natural_sizes: Vec<_> = children.iter().map(|&child| cx.layout_child(child, Constraints::unbounded())).collect();
        let footer_width = natural_sizes.iter().map(|size| size.width).sum::<f32>() + BUTTON_GAP * children.len().saturating_sub(1) as f32;
        let chrome_padding = if desktop { modal_frame::DESKTOP_CHROME_INSET } else { modal_frame::CARD_PADDING };
        let desired_width = (body_width + 2.0 * modal_frame::CARD_PADDING)
            .max(heading_width.max(footer_width) + 2.0 * chrome_padding)
            .clamp(280.0, modal_frame::CARD_WIDTH);
        let metrics = CardMetrics::for_width(desired_width.min((screen_width - 2.0 * modal_frame::VIEWPORT_MARGIN).max(0.0)));

        let heading = modal_frame::measure_heading(cx.text_engine, cx.theme, &self.config.title, &metrics, self.presentation.icon.is_some());
        let body_lines = body_font.wrap(cx.text_engine, &self.body.borrow().text, metrics.content_width);
        let (_, line_height) = body_font.measure(cx.text_engine, "Ag");
        let body_height = body_lines.len() as f32 * line_height;
        let footer_inset = metrics.chrome_inset(cx.theme);
        let footer_content_width = (metrics.width - 2.0 * footer_inset).max(0.0);
        let button_sizes: Vec<_> = children
            .iter()
            .map(|&child| cx.layout_child(child, Constraints::new(0.0, footer_content_width, 0.0, f32::INFINITY)))
            .collect();

        let mut rows = Vec::new();
        let (mut start, mut row_width, mut row_height) = (0, 0.0, 0.0_f32);
        for (i, size) in button_sizes.iter().enumerate() {
            if i > start && row_width + BUTTON_GAP + size.width > footer_content_width {
                rows.push((start, i, row_width, row_height));
                start = i;
                row_width = 0.0;
                row_height = 0.0;
            }

            row_width += if i > start { BUTTON_GAP + size.width } else { size.width };
            row_height = row_height.max(size.height);
        }

        // The last row is retained even when no further Button forces a wrap.
        if start < button_sizes.len() {
            rows.push((start, button_sizes.len(), row_width, row_height));
        }

        let rows_height = rows.iter().map(|row| row.3).sum::<f32>() + BUTTON_GAP * rows.len().saturating_sub(1) as f32;
        let stock_bar = desktop && !rows.is_empty();
        let footer_height = if stock_bar { (rows_height + 14.0).max(40.0) } else { rows_height };
        let body_offset = metrics.heading_top(cx.theme) + heading.height + if body_lines.is_empty() { 0.0 } else { CONTENT_GAP };
        let footer_gap = if rows.is_empty() { 0.0 } else { modal_frame::FOOTER_GAP };
        let footer_top = body_offset + body_height + footer_gap;
        let panel_height = footer_top + footer_height + if stock_bar { 0.0 } else { metrics.padding };
        let screen_height = if constraints.max_height.is_finite() {
            constraints.max_height
        } else {
            panel_height + 2.0 * modal_frame::VIEWPORT_MARGIN
        };
        let screen_size = constraints.constrain(Size::new(screen_width, screen_height));
        let panel_rect =
            RectF::new((screen_size.width - metrics.width) * 0.5, ((screen_size.height - panel_height) * 0.5).max(0.0), metrics.width, panel_height);

        let mut y = panel_rect.y + footer_top + (footer_height - rows_height) * 0.5;
        for (start, end, width, height) in rows {
            let mut x = panel_rect.right() - footer_inset - width;
            for i in start..end {
                let size = button_sizes[i];
                cx.set_child_rect(children[i], RectF::new(x, y + (height - size.height) * 0.5, size.width, size.height));
                x += size.width + BUTTON_GAP;
            }
            y += height + BUTTON_GAP;
        }

        self.panel_rect.set(panel_rect);
        self.panel_rect_shared.set(panel_rect);
        *self.body_lines.borrow_mut() = body_lines;
        *self.heading.borrow_mut() = heading;
        self.body_offset.set(body_offset);
        self.body_line_height.set(line_height);
        self.action_bar
            .set(stock_bar.then(|| RectF::new(panel_rect.x, panel_rect.y + footer_top, panel_rect.width, footer_height)));

        LayoutResult::fit(screen_size)
    }

    /// Paints shared card chrome and cached body at Main7, publishing the absolute panel observation.
    /// The real action subtree retains its separately installed Main16 paint and Button ownership.
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let panel_rect = self.panel_rect.get();

        if panel_rect.width <= 0.0 {
            return;
        }

        let panel_abs_rect = panel_rect.translate(rect.x, rect.y);
        self.panel_rect_shared.set(panel_abs_rect);

        modal_frame::paint_chrome(cx, rect, panel_abs_rect, &self.heading.borrow(), self.presentation.icon, !self.presentation.destructive.is_empty(), 0);

        if let Some(bar) = self.action_bar.get() {
            let edge = cx.one_px();
            let band = RectF::new(bar.x + rect.x + edge, bar.y + rect.y, (bar.width - 2.0 * edge).max(0.0), (bar.height - edge).max(0.0));
            let fill = cx.theme.desktop_toolbar_fill().unwrap_or(cx.theme.colors.surfaces.chrome);
            cx.scene.push_rect(band, fill, 8, None);
            cx.scene
                .push_rect(RectF::new(band.x, band.y, band.width, edge.min(band.height)), cx.theme.colors.borders.default, 9, None);
        }

        let font = cx.theme.ui_body(cx.theme.typography.font_size);
        let metrics = CardMetrics::for_width(panel_rect.width);
        let line_height = self.body_line_height.get();
        let body_y_start = panel_abs_rect.y + self.body_offset.get();

        for (i, line) in self.body_lines.borrow().iter().enumerate() {
            if line.is_empty() {
                continue;
            }

            let run = font.shape(cx.text_engine, line);
            cx.text_engine.draw(
                &run,
                panel_abs_rect.x + metrics.padding,
                body_y_start + i as f32 * line_height,
                cx.theme.colors.typography.primary,
                DIALOG_BODY_LAYER,
                cx.scene,
            );
        }
    }

    /// Returns the private layout root's stable internal identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Declares the real action subtree as a focus scope, without adding a virtual action target.
    fn is_focus_scope(&self) -> bool {
        true
    }
}

/// Modal Screen using shared compact card layout and real ordinary action Buttons.
///
/// Construct this value, then open it through the existing Screen/modal owner.
/// [`DialogHandle::is_open`] is a shared observation flag, not proof of actual
/// modal membership. Button callbacks stage the latest configured index; ordinary
/// Screen settlement records its key and requests modal closure.
///
/// Initial deferred focus chooses the first default action, then the first cancel,
/// then the first action. Dynamic body updates reflow the existing controls.
/// Dropping this Screen marks the shared handle closed without clearing a stored
/// result; constructing a Dialog does not reset a reused handle.
pub struct Dialog {
    /// Immutable owned configuration shared with each constructed card root.
    config: Rc<DialogConfig>,

    /// Explicit heading/icon and destructive-emphasis metadata.
    presentation: DialogPresentation,

    /// Explicit ordinary Button appearance by uniquely configured action index.
    button_tones: Vec<(usize, ButtonTone)>,

    /// Mutable local body/producer retained across ordinary body reflow.
    body: Rc<RefCell<DialogBody>>,

    /// Shared result observation; its lifetime is distinct from live modal membership.
    handle: DialogHandle,

    /// Existing Screen reconstruction request, initially true.
    needs_rebuild: bool,

    /// Inert return value for the Screen build interface after real children are mounted.
    placeholder: Label,

    /// Latest pending configured action index; callbacks publish, ordinary flush takes it.
    pressed_index: Rc<Cell<Option<usize>>>,

    /// Latest shared panel observation for the Screen's covers_point contract.
    panel_rect: Rc<Cell<RectF>>,
}

impl Dialog {
    /// Owns the supplied configuration and shared result handle without opening a modal.
    /// Starts with the configured body, no producer/appearance roles, an empty pending
    /// action index and rebuild requested. Existing handle flags/keys are not reset.
    pub fn new(config: DialogConfig, handle: DialogHandle) -> Self {
        let body = Rc::new(RefCell::new(DialogBody::new(config.body.clone())));

        Self {
            config: Rc::new(config),
            presentation: DialogPresentation::default(),
            button_tones: Vec::new(),
            body,
            handle,
            needs_rebuild: true,
            placeholder: Label::new(""),
            pressed_index: Rc::new(Cell::new(None)),
            panel_rect: Rc::new(Cell::new(RectF::zero())),
        }
    }

    /// Stores a registry identity for the shared modal heading.
    /// An unknown identity emits no icon, while configured icon spacing remains reserved.
    pub fn with_header_icon(mut self, icon: IconId) -> Self {
        self.presentation.icon = Some(icon);
        self
    }

    /// Marks exactly one configured key for dialog-level destructive emphasis.
    ///
    /// This can tint the heading icon; it does not override ordinary Button appearance,
    /// results or default/cancel behavior. Reapplying the same role is idempotent and
    /// multiple distinct roles are allowed.
    ///
    /// # Errors
    ///
    /// Zero matches returns UnknownButtonKey; multiple matches returns
    /// AmbiguousButtonKey, each carrying the requested key. This builder consumes
    /// the Dialog: refusal drops it and marks its shared handle closed, preserving
    /// any previously stored result key. It is not a state-preserving refusal.
    pub fn with_destructive_button(mut self, key: impl Into<String>) -> Result<Self, DialogAppearanceError> {
        let index = self.button_index(key.into())?;
        if !self.presentation.destructive.contains(&index) {
            self.presentation.destructive.push(index);
        }
        Ok(self)
    }

    /// Apply an explicit [`ButtonTone`] to the ordinary Button for a unique action key.
    ///
    /// The last tone for that key wins. The action keeps its existing result,
    /// focus and dismissal behavior. Other Buttons keep their own appearance.
    ///
    /// # Errors
    ///
    /// Uses the same key checks and consuming refusal as [`Self::with_destructive_button`].
    pub fn with_button_tone(mut self, key: impl Into<String>, tone: ButtonTone) -> Result<Self, DialogAppearanceError> {
        let index = self.button_index(key.into())?;
        if let Some((_, current)) = self.button_tones.iter_mut().find(|(action, _)| *action == index) {
            *current = tone;
        } else {
            self.button_tones.push((index, tone));
        }
        Ok(self)
    }

    fn button_index(&self, key: String) -> Result<usize, DialogAppearanceError> {
        let mut matches = self.config.buttons.iter().enumerate().filter(|(_, button)| button.key == key);

        // Appearance roles require an existing configured action key.
        let Some((index, _)) = matches.next() else {
            return Err(DialogAppearanceError::UnknownButtonKey { key });
        };

        // Reject ambiguity before recording the role's action index.
        if matches.next().is_some() {
            return Err(DialogAppearanceError::AmbiguousButtonKey { key });
        }

        Ok(index)
    }

    /// Replaces the local body producer with an owned engine-delta callback.
    ///
    /// The mounted widget calls it during ordinary Update with delta seconds. None or
    /// equal text retains the current body without invalidation; a changed string
    /// requests Layout only. The producer's presence keeps needs_update true, including
    /// after None. No producer means the initial configured body remains static.
    /// Body changes reflow the same root/Buttons without reconstruction, action replay,
    /// or a new timer, polling service or reactive subscription.
    pub fn with_body_update(self, update: impl FnMut(f32) -> Option<String> + 'static) -> Self {
        self.body.borrow_mut().update = Some(Box::new(update));
        self
    }
}

impl Drop for Dialog {
    /// Marks the shared handle closed without clearing a prior result key or directly navigating.
    fn drop(&mut self) {
        self.handle.set_closed();
    }
}

impl Screen for Dialog {
    /// Mounts the shared private card root and one real ordinary Button per configured action.
    /// Wires the fresh same-parent cyclic neighbors, installs the complete Main16 action
    /// group and requests initial deferred focus in default/cancel/first order.
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let widget = DialogWidget::new(self.config.clone(), self.body.clone(), self.panel_rect.clone()).with_presentation(self.presentation.clone());
        let root = cx.mount_child(Box::new(widget));
        let mut buttons = Vec::new();
        let mut handles = Vec::new();

        for (index, action) in self.config.buttons.iter().enumerate() {
            let pending = self.pressed_index.clone();
            let mut button = Button::with_text(action.label.clone()).on_click(move || pending.set(Some(index)));
            if let Some((_, tone)) = self.button_tones.iter().find(|(action, _)| *action == index) {
                button = button.with_tone(*tone);
            }
            let node = cx.tree.add_child(root, Box::new(button), None, 0);
            buttons.push(node);
            handles.push(cx.tree.widget_handle::<Button>(node).expect("fresh Dialog Button mount"));
        }

        // NOTE: This is the complete freshly mounted action group; its handles belong to this same parent.
        assert_eq!(cx.tree.children(root), buttons);

        if handles.len() > 1 {
            for (index, handle) in handles.iter().enumerate() {
                let previous = handles[(index + handles.len() - 1) % handles.len()].clone();
                let next = handles[(index + 1) % handles.len()].clone();
                cx.tree
                    .update_widget(handle, |button, _effects| button.set_dialog_neighbors(previous, next))
                    .expect("fresh Dialog action membership");
            }
        }

        cx.tree
            .set_control_subtree_order(root, &buttons, ControlSubtreePlacement::Main { z_index: 16 })
            .expect("fresh complete Dialog action order");

        let initial = self
            .config
            .buttons
            .iter()
            .position(|button| button.is_default)
            .or_else(|| self.config.buttons.iter().position(|button| button.is_cancel))
            .or_else(|| (!buttons.is_empty()).then_some(0));

        if let Some(index) = initial {
            cx.tree.defer_focus_sequence([buttons[index]]);
        }

        &mut self.placeholder
    }

    /// Requests the existing Screen build path by setting its rebuild flag.
    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        self.needs_rebuild = true;
    }

    /// Handles only an Escape KeyDown actually delivered while direct Escape dismissal is disabled.
    /// Queues the first configured cancel action when present and consumes the key even
    /// without one. Other input and actual Capture/Escape priority remain framework-owned.
    fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        match event {
            FusedInputEvent::KeyDown { key_code: KeyCode::Escape, .. } if !self.config.dismiss_on_escape => {
                if let Some(index) = self.config.buttons.iter().position(|button| button.is_cancel) {
                    self.pressed_index.set(Some(index));
                }
                true
            }
            _ => false,
        }
    }

    /// Copies the configured direct Escape/outside dismissal policy for the existing modal owner.
    fn dismiss_policy(&self) -> DismissPolicy {
        DismissPolicy {
            on_escape:        self.config.dismiss_on_escape,
            on_outside_click: self.config.dismiss_on_outside_click,
        }
    }

    /// Covers all points when outside dismissal is off, otherwise checks the cached panel rectangle.
    /// The engine retains modal routing and original-input blocking.
    fn covers_point(&self, logical_pos: Point) -> bool {
        !self.config.dismiss_on_outside_click || self.panel_rect.get().contains(logical_pos)
    }

    /// Takes one pending action index and, when valid, stores its configured key/closed flag before requesting modal close.
    /// This does not replay the Button callback or directly mutate an application model.
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        if let Some(index) = self.pressed_index.take()
            && let Some(button) = self.config.buttons.get(index)
        {
            self.handle.set_pressed(button.key.clone());
            cx.nav_close_modal();
        }
    }

    /// Marks this Screen for its existing deferred reconstruction path.
    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    /// Consumes the reconstruction request, leaving the flag false.
    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::{
            app::{AppContext, AppRoot, RetainedSceneTestHarness},
            appearance::{AppearanceRole, ButtonMaterialPolicy},
            event::{
                InteractionDomains, KeyboardAuthorityMode, Modifiers, PhysicalKeyCode, PointerButton, PointerButtonsState, PointerDevice, PointerId, WindowId,
            },
            event_router::EventRouter,
            rect_authority::{enter_paint_authority, exit_paint_authority},
            scene::{SceneBuilder, SceneNode},
            text_engine::TextEngine,
            theme::Theme,
            widget_tree::{OverlayHitRegion, WidgetHandle, WidgetTree},
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        runtime::binding_registry::BindingRegistry,
        utils::id::TreeWidgetId,
        widgets::{button::ButtonState, screen_host::ScreenHost},
    };
    use std::{collections::HashMap, sync::Arc, time::Instant};

    fn confirmation_config() -> DialogConfig {
        DialogConfig {
            title:                    "Delete task?".into(),
            body:                     "Delete this task from the planner?".into(),
            buttons:                  vec![
                DialogButton {
                    label:      "Cancel".into(),
                    key:        "cancel".into(),
                    is_default: true,
                    is_cancel:  true,
                },
                DialogButton {
                    label:      "Delete".into(),
                    key:        "delete".into(),
                    is_default: false,
                    is_cancel:  false,
                },
            ],
            dismiss_on_escape:        true,
            dismiss_on_outside_click: true,
        }
    }

    fn open_dialog(dialog: Dialog, theme: &Theme) -> (AppRoot, WidgetTree, NodeId, NodeId) {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut app = AppRoot::new(AppContext::new(theme.clone()), root);
        {
            let mut cx = ScreenContext::new(&mut app.context, &mut app.screens, &mut app.modals, Some(&mut tree));
            cx.nav_open_modal(Box::new(dialog));
        }
        app.process_nav_queue();
        app.rebuild_active_view(&mut tree);
        let modal = app.active_modal_input_root_node().unwrap();

        (app, tree, root, modal)
    }

    fn mounted(tree: &WidgetTree, node: NodeId) -> &DialogWidget {
        tree.node(node).unwrap().widget().as_any().downcast_ref::<DialogWidget>().unwrap()
    }

    fn button_handles(tree: &WidgetTree, modal: NodeId) -> Vec<WidgetHandle<Button>> {
        tree.children(modal)
            .into_iter()
            .map(|node| tree.widget_handle::<Button>(node).unwrap())
            .collect()
    }

    fn settle_initial_focus(
        tree: &mut WidgetTree,
        modal: NodeId,
        router: &mut EventRouter,
        domains: &mut InteractionDomains,
        text: &mut FontManagerTextEngine,
    ) {
        let requests = tree.take_deferred_focus_requests_in_root(modal);
        let state = domains.resolve_window_mut(WindowId::PRIMARY).unwrap();
        router.sync_focus_scopes(tree, &[modal], state);
        for node in requests {
            let owner = tree.widget_id_for_node(node).unwrap();
            router.request_focus_with_text_engine(tree, owner, state, Some(text));
        }
    }

    fn route(
        tree: &mut WidgetTree,
        modal: NodeId,
        router: &mut EventRouter,
        domains: &mut InteractionDomains,
        text: &mut FontManagerTextEngine,
        event: FusedInputEvent,
    ) {
        router.route_input_event(tree, event, Some(modal), text, None, domains.resolve_window_mut(WindowId::PRIMARY).unwrap(), &mut BindingRegistry::new());
    }

    fn key(code: KeyCode, down: bool, repeat: bool, shift: bool) -> FusedInputEvent {
        let modifiers = Modifiers { shift, ..Modifiers::default() };
        if down {
            FusedInputEvent::KeyDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers,
                repeat,
            }
        } else {
            FusedInputEvent::KeyUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                key_code: code,
                physical_key: PhysicalKeyCode::Unknown,
                reservation: None,
                modifiers,
            }
        }
    }

    fn pointer(pos: Point, down: bool) -> FusedInputEvent {
        if down {
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            }
        } else {
            FusedInputEvent::PointerUp {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos,
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
            }
        }
    }

    fn center(tree: &WidgetTree, handle: &WidgetHandle<Button>) -> Point {
        let rect = tree.get_absolute_paint_rect(tree.resolve_widget(handle).unwrap()).unwrap();
        Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5)
    }

    #[test]
    fn dialog_keyboard_focus_cycles_buttons_and_activates_selected() {
        let mut config = confirmation_config();
        config.title = "Confirm".into();
        config.body = "Proceed?".into();
        config.buttons[0].is_default = false;
        config.buttons[1] = DialogButton {
            label:      "OK".into(),
            key:        "ok".into(),
            is_default: true,
            is_cancel:  false,
        };
        let dialog = Dialog::new(config, DialogHandle::new());
        let pending = dialog.pressed_index.clone();
        let theme = Theme::dark();
        let (_app, mut tree, root, modal) = open_dialog(dialog, &theme);
        let buttons = button_handles(&tree, modal);
        assert_eq!(buttons.len(), 2);
        assert!(!mounted(&tree, modal).focusable());
        assert!(mounted(&tree, modal).is_focus_scope());
        assert!(!mounted(&tree, modal).needs_update());

        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        harness.frame(&mut tree, root, Constraints::tight(Size::new(800.0, 600.0)), &theme, &mut text, &crate::core::icons::builtin_registry());
        settle_initial_focus(&mut tree, modal, &mut router, &mut domains, &mut text);
        let owners: Vec<_> = buttons
            .iter()
            .map(|handle| tree.widget_id_for_node(tree.resolve_widget(handle).unwrap()).unwrap())
            .collect();
        assert_eq!(domains.resolve_window_mut(WindowId::PRIMARY).unwrap().focus_manager.focused(), Some(owners[1]));

        for (code, shift, expected) in [
            (KeyCode::Tab, false, 0),
            (KeyCode::Right, false, 1),
            (KeyCode::Left, false, 0),
            (KeyCode::Up, false, 1),
            (KeyCode::Down, false, 0),
            (KeyCode::Tab, true, 1),
            (KeyCode::Tab, false, 0),
        ] {
            route(&mut tree, modal, &mut router, &mut domains, &mut text, key(code, true, false, shift));
            route(&mut tree, modal, &mut router, &mut domains, &mut text, key(code, false, false, shift));
            assert_eq!(domains.resolve_window_mut(WindowId::PRIMARY).unwrap().focus_manager.focused(), Some(owners[expected]));
            assert_eq!(pending.get(), None);
        }

        route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, true, false, false));
        route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, true, true, false));
        assert_eq!(pending.get(), None, "ordinary Button activation waits for release");
        route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, false, false, false));
        assert_eq!(pending.take(), Some(0));
        route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, false, false, false));
        assert_eq!(pending.get(), None, "an unmatched release cannot activate again");
    }

    #[test]
    fn dialog_paint_exports_absolute_panel_rect_for_offset_modal_root() {
        let config = Rc::new(confirmation_config());
        let panel_rect_shared = Rc::new(Cell::new(RectF::zero()));
        let widget = DialogWidget::new(config.clone(), Rc::new(RefCell::new(DialogBody::new(config.body.clone()))), panel_rect_shared.clone());
        widget.panel_rect.set(RectF::new(220.0, 180.0, 360.0, 120.0));
        *widget.body_lines.borrow_mut() = vec!["Proceed?".into()];

        let tree = WidgetTree::new();
        let theme = Theme::dark();
        let mut text = FontManagerTextEngine::new();
        let mut scene = SceneBuilder::new();
        let timeline = crate::core::animation::Timeline::new();
        let interpolated = HashMap::new();
        let mut hits: Vec<OverlayHitRegion> = Vec::new();
        let mut tooltips = Vec::new();
        let icons = crate::core::icons::builtin_registry();
        let owner_rect = RectF::new(0.0, 28.0, 800.0, 572.0);
        {
            let mut cx = PaintContext::new(
                &tree,
                &mut scene,
                &theme,
                &mut text,
                &icons,
                0,
                &timeline,
                &interpolated,
                &mut hits,
                &mut tooltips,
                1.0,
                None,
                KeyboardAuthorityMode::Navigation,
            );
            enter_paint_authority();
            widget.paint(&mut cx, owner_rect, &[]);
            widget.paint_overlay(&mut cx, owner_rect, TreeWidgetId(1));
            exit_paint_authority();
        }

        assert_eq!(panel_rect_shared.get(), RectF::new(220.0, 208.0, 360.0, 120.0));
        assert!(hits.is_empty(), "ordinary children use actual hit geometry; no blanket overlay region masks them");
    }

    #[test]
    fn dialog_dynamic_body_updates_retained_modal_without_rebuilding_or_retargeting() {
        let pending = Rc::new(RefCell::new(None::<String>));
        let ticks = Rc::new(Cell::new(0));
        let handle = DialogHandle::new();
        let mut config = confirmation_config();
        config.title = "Confirm".into();
        config.body = "Remaining: 10".into();
        config.dismiss_on_outside_click = false;
        config.buttons[0].is_default = false;
        config.buttons[1] = DialogButton {
            label:      "Keep".into(),
            key:        "keep".into(),
            is_default: true,
            is_cancel:  false,
        };
        let dialog = Dialog::new(config, handle.clone()).with_body_update({
            let pending = pending.clone();
            let ticks = ticks.clone();
            move |dt| {
                assert!(crate::core::rect_authority::is_update_authority_active());
                assert_eq!(dt, 0.0);
                ticks.set(ticks.get() + 1);
                pending.borrow_mut().take()
            }
        });
        let result = dialog.pressed_index.clone();
        let theme = Theme::dark();
        let (mut app, mut tree, root, modal) = open_dialog(dialog, &theme);
        let owner = tree.widget_id_for_node(modal).unwrap();
        let root_handle = tree.widget_handle::<DialogWidget>(modal).unwrap();
        let buttons = button_handles(&tree, modal);
        let button_nodes: Vec<_> = buttons.iter().map(|handle| tree.resolve_widget(handle).unwrap()).collect();
        let action_owner = tree.widget_id_for_node(button_nodes[1]).unwrap();
        let overlay = app.overlay_root.top_id();
        let structure = tree.structure_generation();
        let mut harness = RetainedSceneTestHarness::new();
        let constraints = Constraints::tight(Size::new(800.0, 600.0));
        let mut text = FontManagerTextEngine::new();
        let icons = crate::core::icons::builtin_registry();
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();

        assert!(tree.any_widget_needs_update());
        assert!(!tree.any_widget_needs_animation());
        assert!(harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons).scene_built);
        assert_eq!(ticks.get(), 1);
        let initial_panel = mounted(&tree, modal).panel_rect.get();
        settle_initial_focus(&mut tree, modal, &mut router, &mut domains, &mut text);
        let press = center(&tree, &buttons[1]);
        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(press, true));
        harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert_eq!(tree.read_widget(&buttons[1], |button| button.state).unwrap(), ButtonState::Pressed);
        let old_fragment = harness.local_fragment(owner).unwrap();

        let next = "Remaining: 9\nAdditional details".to_string();
        *pending.borrow_mut() = Some(next.clone());
        let changed = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
        assert!(changed.scene_built && changed.visual_changed);
        assert!(mounted(&tree, modal).panel_rect.get().height > initial_panel.height);
        assert_eq!(mounted(&tree, modal).config.body, "Remaining: 10");
        assert_eq!(*mounted(&tree, modal).body_lines.borrow(), ["Remaining: 9", "Additional details"]);
        let new_fragment = harness.local_fragment(owner).unwrap();
        assert!(!Arc::ptr_eq(&old_fragment, &new_fragment));
        for expected in ["Remaining: 9", "Additional details"] {
            assert!(new_fragment.iter().any(|node| matches!(node, SceneNode::Text(text) if text.text == expected)));
        }

        app.rebuild_active_view(&mut tree);
        assert_eq!(app.active_modal_input_root_node(), Some(modal));
        assert_eq!(app.overlay_root.top_id(), overlay);
        assert_eq!(tree.structure_generation(), structure);
        assert_eq!(tree.resolve_widget(&root_handle), Ok(modal));
        for (handle, &node) in buttons.iter().zip(&button_nodes) {
            assert_eq!(tree.resolve_widget(handle), Ok(node));
        }
        assert_eq!(tree.read_widget(&buttons[1], |button| button.state).unwrap(), ButtonState::Pressed);
        assert_eq!(result.get(), None);
        let state = domains.resolve_window_mut(WindowId::PRIMARY).unwrap();
        assert_eq!(state.focus_manager.focused(), Some(action_owner));
        assert_eq!(state.keyboard_mode, KeyboardAuthorityMode::Navigation);
        assert_eq!(state.pointer_capture.captured_widget, Some(action_owner));
        assert_eq!(state.pointer_capture_manager.current_capture(PointerId::MOUSE), Some(action_owner));
        assert!(handle.is_open());

        for unchanged in [Some(next), None] {
            *pending.borrow_mut() = unchanged;
            let before_ticks = ticks.get();
            let clean = harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
            assert_eq!(ticks.get(), before_ticks + 1);
            assert!(!clean.scene_built && !clean.visual_changed);
            assert!(!clean.needs_next_frame);
            assert!(tree.any_widget_needs_update());
            assert!(Arc::ptr_eq(&new_fragment, &harness.local_fragment(owner).unwrap()));
        }

        let release = center(&tree, &buttons[1]);
        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(release, false));
        assert_eq!(result.get(), Some(1));
        app.flush_pending_actions_all(&mut tree);
        app.process_nav_queue();
        app.rebuild_active_view(&mut tree);
        assert_eq!(handle.pressed_key().as_deref(), Some("keep"));
        assert!(!handle.is_open());
        assert!(tree.node(modal).is_none());
        assert!(tree.resolve_widget(&root_handle).is_err());
        assert!(buttons.iter().all(|handle| tree.resolve_widget(handle).is_err()));
        assert!(app.overlay_root.top_id().is_none());
        assert!(!tree.any_widget_needs_update());
    }

    #[test]
    fn dialog_appearance_keys_are_checked_idempotent_and_preserve_default_cancel() {
        assert_eq!(
            Dialog::new(confirmation_config(), DialogHandle::new()).with_destructive_button("missing").err(),
            Some(DialogAppearanceError::UnknownButtonKey { key: "missing".into() })
        );
        let mut duplicate = confirmation_config();
        duplicate.buttons[0].key = "delete".into();
        assert_eq!(
            Dialog::new(duplicate, DialogHandle::new()).with_destructive_button("delete").err(),
            Some(DialogAppearanceError::AmbiguousButtonKey { key: "delete".into() })
        );

        let handle = DialogHandle::new();
        let dialog = Dialog::new(confirmation_config(), handle.clone())
            .with_header_icon(IconId::TRASH)
            .with_destructive_button("delete")
            .unwrap()
            .with_destructive_button("delete")
            .unwrap();
        assert_eq!(dialog.presentation.destructive, [1]);
        assert_eq!(dialog.presentation.icon, Some(IconId::TRASH));
        let dialog = dialog.with_destructive_button("cancel").unwrap();
        assert_eq!(dialog.presentation.destructive, [1, 0], "explicit cancel/default metadata changes no command semantics");
        let theme = Theme::light();
        let (mut app, mut tree, root, modal) = open_dialog(dialog, &theme);
        let buttons = button_handles(&tree, modal);
        let cancel = tree.widget_id_for_node(tree.resolve_widget(&buttons[0]).unwrap()).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        harness.frame(&mut tree, root, Constraints::tight(Size::new(800.0, 600.0)), &theme, &mut text, &crate::core::icons::builtin_registry());
        settle_initial_focus(&mut tree, modal, &mut router, &mut domains, &mut text);
        assert_eq!(domains.resolve_window_mut(WindowId::PRIMARY).unwrap().focus_manager.focused(), Some(cancel));

        route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, true, false, false));
        assert_eq!(handle.pressed_key(), None);
        route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, false, false, false));
        app.flush_pending_actions_all(&mut tree);
        app.process_nav_queue();
        app.rebuild_active_view(&mut tree);
        assert_eq!(handle.pressed_key().as_deref(), Some("cancel"));
        assert!(!handle.is_open());
    }

    #[test]
    fn desktop_chrome_dialog_tone_keys_and_real_action_band() {
        use crate::core::{appearance::ButtonPaintCase, paint::Color};

        assert_eq!(
            Dialog::new(confirmation_config(), DialogHandle::new())
                .with_button_tone("missing", ButtonTone::Primary)
                .err(),
            Some(DialogAppearanceError::UnknownButtonKey { key: "missing".into() })
        );
        let mut duplicate = confirmation_config();
        duplicate.buttons[0].key = "delete".into();
        assert_eq!(
            Dialog::new(duplicate, DialogHandle::new()).with_button_tone("delete", ButtonTone::Danger).err(),
            Some(DialogAppearanceError::AmbiguousButtonKey { key: "delete".into() })
        );

        for width in [320.0, 390.0] {
            let mut theme = Theme::dark();
            theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
            let handle = DialogHandle::new();
            let dialog = Dialog::new(confirmation_config(), handle.clone())
                .with_destructive_button("delete")
                .unwrap()
                .with_button_tone("delete", ButtonTone::Primary)
                .unwrap()
                .with_button_tone("delete", ButtonTone::Danger)
                .unwrap();
            let (mut app, mut tree, root, modal) = open_dialog(dialog, &theme);
            let mut harness = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let constraints = Constraints::tight(Size::new(width, 420.0));
            let icons = crate::core::icons::builtin_registry();
            harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            settle_initial_focus(&mut tree, modal, &mut router, &mut domains, &mut text);
            harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);
            let widget = mounted(&tree, modal);
            let card = widget.panel_rect.get();
            let bar = widget.action_bar.get().unwrap();
            assert_eq!(widget.heading.borrow().height, 30.0);
            assert_eq!(bar.height, 40.0);
            assert_eq!(bar.bottom(), card.bottom());
            assert!(card.x >= 16.0 && card.right() <= width - 16.0);
            let buttons = button_handles(&tree, modal);
            let nodes: Vec<_> = buttons.iter().map(|button| tree.resolve_widget(button).unwrap()).collect();
            for node in nodes.iter() {
                let action = tree.get_rect(*node).unwrap();
                assert!(action.x >= bar.x + 12.0 && action.right() <= bar.right() - 12.0);
                assert!(action.y >= bar.y && action.bottom() <= bar.bottom());
            }
            assert!(tree.read_widget(&buttons[0], |button| button.sdf_request_snapshot().is_some()).unwrap());
            assert!(
                tree.read_widget(&buttons[1], |button| {
                    let appearance = button.resolved_appearance().unwrap();
                    appearance.paint_case() == ButtonPaintCase::Resting && appearance.content_color() == Color::WHITE && button.sdf_request_snapshot().is_none()
                })
                .unwrap()
            );
            assert_eq!(domains.primary_state().focus_manager.focused(), tree.widget_id_for_node(nodes[0]));
            route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Right, true, false, false));
            assert_eq!(domains.primary_state().focus_manager.focused(), tree.widget_id_for_node(nodes[1]));
            route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, true, false, false));
            route(&mut tree, modal, &mut router, &mut domains, &mut text, key(KeyCode::Enter, false, false, false));
            app.flush_pending_actions_all(&mut tree);
            app.process_nav_queue();
            app.rebuild_active_view(&mut tree);
            assert_eq!(handle.pressed_key().as_deref(), Some("delete"));
            assert!(!handle.is_open());
        }
    }

    #[test]
    fn dialog_narrow_layout_wraps_real_text_and_keeps_button_navigation_order() {
        let mut config = confirmation_config();
        config.title = "AnUnbrokenInternationalHeading".repeat(2);
        config.body = "A".repeat(64);
        config.buttons[1].label = "A longer destructive action".into();
        config.buttons.push(DialogButton {
            label:      "An additional long action".into(),
            key:        "third".into(),
            is_default: false,
            is_cancel:  false,
        });
        let theme = Theme::light();
        let (_app, mut tree, root, modal) = open_dialog(Dialog::new(config, DialogHandle::new()).with_header_icon(IconId::TRASH), &theme);
        let buttons = button_handles(&tree, modal);
        let mut text = FontManagerTextEngine::new();
        let mut harness = RetainedSceneTestHarness::new();
        harness.frame(&mut tree, root, Constraints::tight(Size::new(320.0, 660.0)), &theme, &mut text, &crate::core::icons::builtin_registry());

        let widget = mounted(&tree, modal);
        let card = widget.panel_rect.get();
        let metrics = CardMetrics::for_viewport(320.0);
        assert_eq!(card.width, 288.0);
        assert!(card.x >= 16.0 && card.right() <= 304.0 && card.y >= 16.0 && card.bottom() <= 644.0);
        let heading = widget.heading.borrow();
        assert!(heading.lines.len() > 1);
        for line in &heading.lines {
            assert!(text.measure(line, theme.typography.font_size + 3.0).0 <= metrics.content_width - heading.text_offset);
        }
        for line in widget.body_lines.borrow().iter() {
            assert!(text.measure(line, theme.typography.font_size).0 <= metrics.content_width);
        }

        let rects: Vec<_> = buttons
            .iter()
            .map(|button| tree.get_absolute_paint_rect(tree.resolve_widget(button).unwrap()).unwrap())
            .collect();
        assert_eq!(rects.len(), 3);
        assert!(
            rects
                .windows(2)
                .all(|pair| pair[0].y <= pair[1].y && (pair[0].y != pair[1].y || pair[0].x < pair[1].x))
        );
        assert!(rects[2].y > rects[0].y, "the footer actually wraps complete ordinary controls");
        for (button, rect) in buttons.iter().zip(rects) {
            assert!(rect.x >= card.x + metrics.padding && rect.right() <= card.right() - metrics.padding + 0.001);
            assert!(rect.height > 0.0 && rect.bottom() <= card.bottom() - metrics.padding + 0.001);
            assert_eq!(tree.read_widget(button, |button| button.layout_bounds).unwrap(), rect.size());
        }
    }

    #[test]
    fn dialog_chrome_and_real_buttons_use_separate_order_and_one_actual_focus_cue() {
        use crate::core::paint::Color;

        for mut theme in [Theme::light(), Theme::dark()] {
            theme.button_material_policy = ButtonMaterialPolicy::SdfV3;
            let dialog = Dialog::new(confirmation_config(), DialogHandle::new())
                .with_header_icon(IconId::TRASH)
                .with_destructive_button("delete")
                .unwrap();
            let (_app, mut tree, root, modal) = open_dialog(dialog, &theme);
            let owner = tree.widget_id_for_node(modal).unwrap();
            let buttons = button_handles(&tree, modal);
            let mut harness = RetainedSceneTestHarness::new();
            let mut text = FontManagerTextEngine::new();
            let mut domains = InteractionDomains::new();
            let mut router = EventRouter::new();
            let icons = crate::core::icons::builtin_registry();
            let constraints = Constraints::tight(Size::new(390.0, 660.0));
            harness.frame(&mut tree, root, constraints, &theme, &mut text, &icons);
            settle_initial_focus(&mut tree, modal, &mut router, &mut domains, &mut text);
            harness.frame_with_appearance(&mut tree, root, constraints, &theme, &mut text, &icons, &domains, WindowId::PRIMARY);

            let chrome = harness.local_fragment(owner).unwrap();
            let heading = if theme.is_dark() {
                assert!(
                    chrome
                        .iter()
                        .any(|node| matches!(node, SceneNode::Rect(rect) if rect.z_index == 2 && rect.color == theme.colors.surfaces.level1.into()))
                );
                assert!(
                    chrome
                        .iter()
                        .any(|node| matches!(node, SceneNode::Rect(rect) if rect.z_index == 3 && rect.color == theme.colors.surfaces.level2.into()))
                );
                assert_eq!(
                    chrome
                        .iter()
                        .filter(|node| matches!(node, SceneNode::BorderRect(rect) if rect.z_index == 4 && rect.radius == 0.0))
                        .count(),
                    1
                );
                assert!(
                    chrome
                        .iter()
                        .any(|node| matches!(node, SceneNode::Rect(rect) if rect.z_index == 8 && rect.color == Color::from_hex(0x222325).into()))
                );
                chrome
                    .iter()
                    .find_map(|node| match node {
                        SceneNode::Clip(clip) => Some(clip.children.as_slice()),
                        _ => None,
                    })
                    .unwrap()
            } else {
                assert!(
                    chrome
                        .iter()
                        .any(|node| matches!(node, SceneNode::GradientRect(rect) if rect.z_index == 2 && rect.radius == 4.0))
                );
                assert!(chrome.iter().any(|node| matches!(node, SceneNode::BorderRect(rect) if rect.z_index == 3)));
                assert!(chrome.iter().any(|node| matches!(node, SceneNode::BorderRect(rect) if rect.z_index == 4)));
                chrome.as_ref()
            };
            assert!(heading.iter().any(|node| matches!(node, SceneNode::Path(path) if path.z_index == 5)));
            assert!(
                heading
                    .iter()
                    .any(|node| matches!(node, SceneNode::Text(text) if text.z_index == 6 && text.text == "Delete task?"))
            );
            assert!(chrome.iter().any(|node| matches!(node, SceneNode::Text(text) if text.z_index == 7)));
            assert!(
                !chrome
                    .iter()
                    .any(|node| matches!(node, SceneNode::Text(text) if text.text == "Cancel" || text.text == "Delete"))
            );
            assert!(harness.overlay_fragment(owner).is_none_or(|fragment| fragment.is_empty()));

            let focus_count = buttons.iter().enumerate().map(|(index, handle)| {
                let expected = if theme.is_dark() { crate::widgets::button::ButtonSdfRestingProfile::DarkV3 } else { crate::widgets::button::ButtonSdfRestingProfile::LightV3 };
                assert_eq!(tree.read_widget(handle, |button| button.sdf_request_snapshot().unwrap().profile).unwrap(), expected);
                let inspection = tree.read_widget(handle, Button::inspect_appearance).unwrap();
                let appearance = inspection.resolution.unwrap();
                assert!(appearance.composition().iter().all(|layer| !matches!(&layer.primitive, crate::core::appearance::AppearancePrimitive::Surface(crate::core::appearance::AppearanceSurface::Solid(color)) if *color == theme.colors.semantic.error)));
                let cues = inspection.layers.iter().filter(|layer| layer.role == AppearanceRole::FocusCue).count();
                assert_eq!(cues, usize::from(index == 0));
                cues
            }).sum::<usize>();
            assert_eq!(focus_count, 1);
        }
    }

    #[test]
    fn dialog_pointer_first_exit_and_invalid_release_do_not_activate_or_rearm() {
        let dialog = Dialog::new(confirmation_config(), DialogHandle::new());
        let pending = dialog.pressed_index.clone();
        let theme = Theme::light();
        let (_app, mut tree, root, modal) = open_dialog(dialog, &theme);
        let buttons = button_handles(&tree, modal);
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let mut router = EventRouter::new();
        let mut domains = InteractionDomains::new();
        harness.frame(&mut tree, root, Constraints::tight(Size::new(800.0, 600.0)), &theme, &mut text, &crate::core::icons::builtin_registry());
        settle_initial_focus(&mut tree, modal, &mut router, &mut domains, &mut text);
        let target = center(&tree, &buttons[1]);
        let outside = Point::new(2.0, 2.0);

        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(target, false));
        assert_eq!(pending.get(), None);
        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(target, true));
        for pos in [outside, target] {
            route(
                &mut tree,
                modal,
                &mut router,
                &mut domains,
                &mut text,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time: Instant::now(),
                    pos,
                    delta: (0.0, 0.0),
                    device: PointerDevice::Mouse,
                    buttons: PointerButtonsState {
                        primary: true,
                        ..PointerButtonsState::default()
                    },
                },
            );
        }
        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(target, false));
        assert_eq!(pending.get(), None);
        assert!(
            domains
                .resolve_window_mut(WindowId::PRIMARY)
                .unwrap()
                .pointer_capture_manager
                .current_capture(PointerId::MOUSE)
                .is_none()
        );

        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(target, true));
        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(target, false));
        assert_eq!(pending.take(), Some(1));
        route(&mut tree, modal, &mut router, &mut domains, &mut text, pointer(target, false));
        assert_eq!(pending.get(), None);
    }

    #[test]
    fn dialog_content_fit_width_distinguishes_short_long_and_actual_narrow_allocation() {
        let theme = Theme::light();
        let mut text = FontManagerTextEngine::new();
        for (body, viewport, expected) in [
            ("Proceed?".into(), 1080.0, 280.0),
            ("Long body ".repeat(12), 1080.0, 360.0),
            ("Long body ".repeat(12), 390.0, 358.0),
            ("Long body ".repeat(12), 320.0, 288.0),
        ] {
            let mut config = confirmation_config();
            config.title = "Confirm".into();
            config.body = body;
            let (_app, mut tree, root, modal) = open_dialog(Dialog::new(config, DialogHandle::new()), &theme);
            let mut harness = RetainedSceneTestHarness::new();
            harness.frame(&mut tree, root, Constraints::tight(Size::new(viewport, 660.0)), &theme, &mut text, &crate::core::icons::builtin_registry());
            let panel = mounted(&tree, modal).panel_rect.get();
            assert_eq!(panel.width, expected);
            assert!(panel.x >= 16.0 && panel.right() <= viewport - 16.0);
            for handle in button_handles(&tree, modal) {
                let rect = tree.get_absolute_paint_rect(tree.resolve_widget(&handle).unwrap()).unwrap();
                assert!(rect.right() <= panel.right() - 16.0);
            }
        }
    }
}
