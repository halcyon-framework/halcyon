// Dialog modal screen.
//
// A blocking modal overlay presenting a title, body content, and action buttons.
// Opened via `cx.nav_open_modal()`, closed via button press or DismissPolicy.

use std::cell::Cell;
use std::rc::Rc;

use crate::core::app::{Screen, ScreenContext, ScreenFrameContext};
use crate::core::event::{Event, EventPhase, FusedInputEvent, KeyCode};
use crate::core::layout::{Constraints, Justification, LayoutResult};
use crate::core::math::{Point, RectF, Size};
use crate::core::overlay_root::DismissPolicy;
use crate::core::paint::Color;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::dialog::DialogHandle;
use crate::model::form_binder::FormBinder;
use crate::utils::id::WidgetInternalId;
use crate::widgets::button::Button;
use crate::widgets::fixed_spacer::FixedSpacer;
use crate::widgets::flex::Flex;
use crate::widgets::label::Label;
use crate::widgets::text_block::TextBlock;

// ============================================================================
// Config types
// ============================================================================

pub struct DialogConfig {
    pub title: String,
    pub body: String,
    pub buttons: Vec<DialogButton>,
    pub dismiss_on_escape: bool,
    pub dismiss_on_outside_click: bool,
}

pub struct DialogButton {
    pub label: String,
    pub key: String,
    pub is_default: bool,
    pub is_cancel: bool,
}

// ============================================================================
// DialogRoot: internal centering + scrim + shadow widget
// ============================================================================

struct DialogRoot {
    id: WidgetInternalId,
    panel_rect_shared: Rc<Cell<RectF>>,
    panel_radius: f32,
}

impl DialogRoot {
    fn new(panel_rect_shared: Rc<Cell<RectF>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            panel_rect_shared,
            panel_radius: 6.0,
        }
    }
}

impl WidgetDowncast for DialogRoot {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for DialogRoot {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        children: &[NodeId],
    ) -> LayoutResult {
        let size = Size::new(constraints.max_width, constraints.max_height);

        if let Some(&panel_id) = children.first() {
            // Panel gets fixed 360px width, unconstrained height
            let panel_constraints = Constraints::new(0.0, 360.0, 0.0, constraints.max_height);
            let panel_size = cx.layout_child(panel_id, panel_constraints);

            // Center panel in available space
            let x = (size.width - panel_size.width) / 2.0;
            let y = (size.height - panel_size.height) / 2.0;
            let panel_rect = RectF::new(x, y, panel_size.width, panel_size.height);
            cx.set_child_rect(panel_id, panel_rect);

            // Share panel rect for covers_point hit-testing
            self.panel_rect_shared.set(panel_rect);
        }

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        // Backdrop scrim: full-screen semi-transparent overlay
        cx.scene
            .push_rect(rect, Color::from_srgb(0.0, 0.0, 0.0, 0.67), 0, None);

        // Elevation shadow behind the panel
        let panel_rect = self.panel_rect_shared.get();
        if panel_rect.width > 0.0 {
            cx.paint_elevation_shadow(panel_rect, self.panel_radius, 3);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

// ============================================================================
// Dialog Screen
// ============================================================================

pub struct Dialog {
    config: DialogConfig,
    binder: FormBinder,
    handle: DialogHandle,
    needs_rebuild: bool,
    placeholder: Label,
    panel_rect: Rc<Cell<RectF>>,
}

impl Dialog {
    pub fn new(config: DialogConfig, handle: DialogHandle) -> Self {
        Self {
            config,
            binder: FormBinder::new(),
            handle,
            needs_rebuild: true,
            placeholder: Label::new(""),
            panel_rect: Rc::new(Cell::new(RectF::zero())),
        }
    }
}

impl Drop for Dialog {
    fn drop(&mut self) {
        self.handle.set_closed();
    }
}

impl Screen for Dialog {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let writer = self.binder.writer();

        // Theme values for visual styling
        let title_font_size = cx.app.theme.typography.font_size + 2.0;
        let secondary_color = cx.app.theme.colors.typography.secondary;
        let panel_bg = cx.app.theme.colors.surfaces.level3;
        let panel_radius = 6.0;

        // Root: centering container with scrim + shadow
        let root = cx.mount_child(Box::new(DialogRoot::new(self.panel_rect.clone())));

        // Panel container: fixed 360px width, background, rounded corners
        // Step 1: Add placeholder at panel position
        let container_id = cx.tree.add_child(root, Box::new(Label::new("")), None, 0);

        // Step 2: Build content column inside container
        let column = cx.tree.add_child(
            container_id,
            Box::new(Flex::column().with_spacing(0.0)),
            None,
            0,
        );

        // Title
        cx.tree.add_child(
            column,
            Box::new(Label::new(&self.config.title).with_size(title_font_size)),
            None,
            0,
        );

        // Spacer after title
        cx.tree
            .add_child(column, Box::new(FixedSpacer::vertical(8.0)), None, 1);

        // Body text
        cx.tree.add_child(
            column,
            Box::new(
                TextBlock::new(&self.config.body)
                    .with_size(cx.app.theme.typography.font_size)
                    .with_color(secondary_color),
            ),
            None,
            2,
        );

        // Spacer before buttons
        cx.tree
            .add_child(column, Box::new(FixedSpacer::vertical(16.0)), None, 3);

        // Button row: right-aligned
        let button_row = cx.tree.add_child(
            column,
            Box::new(
                Flex::row()
                    .with_spacing(8.0)
                    .with_justify_content(Justification::End),
            ),
            None,
            4,
        );

        // Buttons
        for (i, btn_config) in self.config.buttons.iter().enumerate() {
            // Placeholder for Button (needs child NodeId first)
            let btn_id = cx
                .tree
                .add_child(button_row, Box::new(Label::new("")), None, i as i16);
            let label_id =
                cx.tree
                    .add_child(btn_id, Box::new(Label::new(&btn_config.label)), None, 0);
            cx.tree.replace_widget_only(
                btn_id,
                Box::new(Button::new(label_id).with_binding(&btn_config.key, writer.clone())),
            );
        }

        // Step 3: Replace container placeholder with actual Container
        cx.tree.replace_widget_only(
            container_id,
            Box::new(
                crate::widgets::container::Container::new(column, 16.0)
                    .with_background(panel_bg)
                    .with_radius(panel_radius)
                    .with_width(360.0),
            ),
        );

        &mut self.placeholder
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        self.needs_rebuild = true;
    }

    fn handle_input(&mut self, event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        match event {
            FusedInputEvent::KeyDown { key_code, .. } => match key_code {
                KeyCode::Enter => {
                    // Activate default button
                    if let Some(btn) = self.config.buttons.iter().find(|b| b.is_default) {
                        let writer = self.binder.writer();
                        let key = writer.intern(&btn.key);
                        writer.set_bool(key, true);
                    }
                    true
                }
                KeyCode::Escape => {
                    if !self.config.dismiss_on_escape {
                        // Custom cancel: activate cancel button
                        if let Some(btn) = self.config.buttons.iter().find(|b| b.is_cancel) {
                            let writer = self.binder.writer();
                            let key = writer.intern(&btn.key);
                            writer.set_bool(key, true);
                        }
                        return true;
                    }
                    // dismiss_on_escape=true: let engine handle via DismissPolicy
                    false
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn dismiss_policy(&self) -> DismissPolicy {
        DismissPolicy {
            on_escape: self.config.dismiss_on_escape,
            on_outside_click: self.config.dismiss_on_outside_click,
        }
    }

    fn covers_point(&self, logical_pos: Point) -> bool {
        if !self.config.dismiss_on_outside_click {
            // Full-screen capture: no clicks are "outside"
            return true;
        }
        // Only panel interior is "inside" — clicks outside the panel trigger dismissal
        self.panel_rect.get().contains(logical_pos)
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let mut pressed_key: Option<String> = None;

        for btn in &self.config.buttons {
            let key_str = btn.key.clone();
            let mut was_pressed = false;
            self.binder.bind(cx, |b| {
                if b.bool(&key_str).take().is_some() {
                    was_pressed = true;
                }
            });
            if was_pressed {
                pressed_key = Some(btn.key.clone());
                break;
            }
        }

        if let Some(key) = pressed_key {
            self.handle.set_pressed(key);
            cx.nav_close_modal();
        }
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
