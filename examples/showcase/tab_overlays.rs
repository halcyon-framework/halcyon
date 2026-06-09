// Showcase — Overlays & Surfaces tab.
//
// Dedicated home for Halcyon's transient-surface family. Each section
// exercises one surface type behind its own trigger. Built up surface by
// surface; this revision establishes the tab shell and the Tooltips section.
//
// Tooltips — SPEC-HAL-226 / 226A. A Display-only target registers a tooltip
// trigger for its painted rect via `cx.register_tooltip`; the framework
// TooltipManager (AppRoot) owns timing, placement, and dismissal. The target
// accepts no input (hit_testable = false) — tooltip hover is the only legal
// interaction for a Display element.

use halcyon::core::app::{ScreenContext, ScreenFrameContext};
use halcyon::core::event::{Event, EventPhase, FusedInputEvent, PointerButton};
use halcyon::core::layout::{Constraints, EdgeInsets, FlexParams, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::model::context_menu::{Anchor, context_menu_handle};
use halcyon::model::dialog::DialogHandle;
use halcyon::model::menu_item::MenuItem;
use halcyon::model::toast::ToastAction;
use halcyon::model::tooltip::{TooltipPayload, TooltipPlacement};
use halcyon::prelude::*;
use halcyon::utils::id::WidgetInternalId;
use halcyon::widgets::context_menu::ContextMenuScreen;
use halcyon::widgets::dialog::{Dialog, DialogButton, DialogConfig};
use halcyon::widgets::divider::Divider;
use halcyon::widgets::section_header::SectionHeader;
use std::cell::RefCell;
use std::rc::Rc;

use super::*;

/// Display-only tooltip target. Renders as a flat control cell and registers a
/// tooltip trigger over its painted rect (SPEC-HAL-226A). No input handling.
struct TooltipTarget {
    id: WidgetInternalId,
    label: String,
    tip: String,
    placement: TooltipPlacement,
}

impl TooltipTarget {
    fn new(label: &str, tip: &str, placement: TooltipPlacement) -> Self {
        Self {
            id: WidgetInternalId::new(),
            label: label.to_string(),
            tip: tip.to_string(),
            placement,
        }
    }
}

impl WidgetDowncast for TooltipTarget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TooltipTarget {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let font_size = cx.theme.typography.font_size;
        let run = cx.text_engine.shape(&self.label, font_size);
        let w = (run.width + 24.0).min(constraints.max_width);
        let h = (run.height + 10.0).min(constraints.max_height);
        LayoutResult::fit(Size::new(w, h))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rect(rect, cx.theme.colors.surfaces.level2, 1, None);

        let font_size = cx.theme.typography.font_size;
        let run = cx.text_engine.shape(&self.label, font_size);
        let tx = rect.x + (rect.width - run.width) / 2.0;
        let ty = rect.y + (rect.height - run.height) / 2.0;
        cx.scene.push_text_with_backgrounds(
            &run,
            tx,
            ty,
            cx.theme.colors.typography.primary,
            Vec::new(),
            2,
            None,
        );

        cx.register_tooltip_at(rect, TooltipPayload::Text(self.tip.clone()), self.placement);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }
}

struct ToastStatsProbe {
    id: WidgetInternalId,
    manager: Rc<RefCell<halcyon::model::toast::ToastManager>>,
}

impl ToastStatsProbe {
    fn new(manager: Rc<RefCell<halcyon::model::toast::ToastManager>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            manager,
        }
    }
}

impl WidgetDowncast for ToastStatsProbe {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ToastStatsProbe {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let line_h = cx
            .text_engine
            .metrics("0", cx.theme.typography.font_size)
            .line_height
            + 2.0;
        LayoutResult::fit(Size::new(constraints.max_width, line_h * 5.0))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let stats = self.manager.borrow().stats();
        let font_size = cx.theme.typography.font_size;
        let line_h = cx.text_engine.metrics("0", font_size).line_height + 2.0;
        let primary = cx.theme.colors.typography.primary;
        let secondary = cx.theme.colors.typography.secondary;
        let rows = [
            (
                format!("pushed {}", stats.total_pushed),
                format!("queue {}", stats.queue_len),
            ),
            (
                format!("tracked {}", stats.render_tracked),
                format!("active {}", stats.active),
            ),
            (
                format!("pending {}", stats.pending),
                format!("visible {}", stats.visible),
            ),
            (
                format!("exiting {}", stats.exiting),
                format!("dismissed {}", stats.dismissed),
            ),
            (
                format!("evicted {}", stats.capacity_evictions),
                format!("flushed {}", stats.flushed_dismissed),
            ),
        ];

        cx.scene.begin_clip(rect, None);
        let right_x = rect.x + rect.width * 0.5;
        for (i, (left, right)) in rows.iter().enumerate() {
            let y = rect.y + i as f32 * line_h;
            let left_run = cx.text_engine.shape(left, font_size);
            let right_run = cx.text_engine.shape(right, font_size);
            let left_color = if i == 0 { primary } else { secondary };
            cx.text_engine
                .draw(&left_run, rect.x, y, left_color, cx.scene);
            cx.text_engine
                .draw(&right_run, right_x, y, secondary, cx.scene);
        }
        cx.scene.end_clip();
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn needs_animation(&self) -> bool {
        self.manager.borrow().has_active()
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "ToastStatsProbe"
    }
}

#[derive(Debug, Clone, Copy)]
enum OverlayTextRole {
    Primary,
    Secondary,
    Muted,
}

struct OverlayText {
    id: WidgetInternalId,
    text: String,
    size: f32,
    role: OverlayTextRole,
}

impl OverlayText {
    fn new(text: impl Into<String>, role: OverlayTextRole) -> Self {
        Self {
            id: WidgetInternalId::new(),
            text: text.into(),
            size: 12.0,
            role,
        }
    }

    fn with_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl WidgetDowncast for OverlayText {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for OverlayText {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let run = cx.text_engine.shape(&self.text, self.size);
        LayoutResult::fit(Size::new(
            run.width.min(constraints.max_width),
            run.height.min(constraints.max_height),
        ))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let color = match self.role {
            OverlayTextRole::Primary => cx.theme.colors.typography.primary,
            OverlayTextRole::Secondary => cx.theme.colors.typography.secondary,
            OverlayTextRole::Muted => cx.theme.colors.typography.muted,
        };
        let run = cx.text_engine.shape(&self.text, self.size);
        cx.text_engine.draw(&run, rect.x, rect.y, color, cx.scene);
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "OverlayText"
    }
}

fn overlay_menu_items() -> Vec<MenuItem> {
    vec![
        MenuItem::ActionRow {
            id: 1,
            label: "Open".into(),
            icon: None,
            shortcut: Some("Enter".into()),
            disabled: false,
            submenu: None,
        },
        MenuItem::ActionRow {
            id: 2,
            label: "Inspect".into(),
            icon: None,
            shortcut: Some("I".into()),
            disabled: false,
            submenu: None,
        },
        MenuItem::Separator,
        MenuItem::ActionRow {
            id: 4,
            label: "Locked action".into(),
            icon: None,
            shortcut: None,
            disabled: true,
            submenu: None,
        },
        MenuItem::ActionRow {
            id: 3,
            label: "Dismiss".into(),
            icon: None,
            shortcut: Some("Esc".into()),
            disabled: false,
            submenu: None,
        },
    ]
}

fn overlay_menu_label(id: u32) -> &'static str {
    match id {
        1 => "Open",
        2 => "Inspect",
        3 => "Dismiss",
        4 => "Locked action",
        _ => "Unknown",
    }
}

fn add_overlay_caption(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    z: i16,
    text: impl Into<String>,
) {
    cx.tree.add_child(
        parent,
        Box::new(
            OverlayText::new(text.into().to_ascii_uppercase(), OverlayTextRole::Primary)
                .with_size(12.0),
        ),
        None,
        z,
    );
}

fn add_overlay_section(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    z: i16,
    title: impl Into<String>,
    subtitle: impl Into<String>,
) -> i16 {
    add_overlay_caption(cx, parent, z, title);
    cx.tree.add_child(
        parent,
        Box::new(OverlayText::new(subtitle.into(), OverlayTextRole::Muted).with_size(12.0)),
        None,
        z + 1,
    );
    cx.tree.add_child(
        parent,
        Box::new(Divider::horizontal().with_color(cx.app.theme.colors.borders.default)),
        None,
        z + 2,
    );
    z + 3
}

fn add_overlay_status_pair(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    z: i16,
    key: impl Into<String>,
    value: impl Into<String>,
) -> NodeId {
    let pair = cx
        .tree
        .add_child(parent, Box::new(Flex::row().with_spacing(6.0)), None, z);
    cx.tree.add_child(
        pair,
        Box::new(OverlayText::new(key.into(), OverlayTextRole::Muted).with_size(12.0)),
        None,
        0,
    );
    cx.tree.add_child(
        pair,
        Box::new(Label::new(value.into()).with_size(12.0)),
        None,
        1,
    )
}

fn add_overlay_table_row(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    z: i16,
    columns: &[(&str, f32, bool)],
) {
    let line = cx
        .tree
        .add_child(parent, Box::new(Flex::row().with_spacing(10.0)), None, z);
    for (i, &(text, width, strong)) in columns.iter().enumerate() {
        let role = if strong {
            OverlayTextRole::Primary
        } else {
            OverlayTextRole::Secondary
        };
        let label = cx.tree.add_child(
            line,
            Box::new(OverlayText::new(text, role).with_size(12.0)),
            None,
            i as i16,
        );
        cx.tree.set_flex(label, FlexParams::fixed(width));
    }
}

impl ShowcaseScreen {
    pub(super) fn build_overlays(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let writer = self.binder.writer();
        let menu_state = self
            .overlay_context_menu
            .as_ref()
            .map(|(handle, _)| {
                if handle.borrow().is_open() {
                    "open"
                } else {
                    "closing"
                }
            })
            .unwrap_or("closed");
        let dialog_state = self
            .overlay_dialog_handle
            .as_ref()
            .map(|handle| if handle.is_open() { "open" } else { "closing" })
            .unwrap_or("closed");
        let menu_open = menu_state == "open";
        let dialog_open = dialog_state == "open";
        let toast_stats = cx.app.toast_manager.borrow().stats();
        let toast_live =
            toast_stats.active > 0 || toast_stats.pending > 0 || toast_stats.queue_len > 0;

        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let outer = cx.tree.add_child(
            scroll,
            Box::new(
                Flex::column()
                    .with_spacing(8.0)
                    .with_padding(EdgeInsets::all(12.0)),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(outer));

        cx.tree.add_child(
            outer,
            Box::new(SectionHeader::new("Overlays and Windows").with_secondary(
                "Transient UI surfaces, real modal routing, and verified multi-window runtime state.",
            )),
            None,
            0,
        );

        let mut z = add_overlay_section(
            cx,
            outer,
            1,
            "Surface controls",
            "Actions exercise ownership; live routing is summarized below.",
        );

        let command_row =
            cx.tree
                .add_child(outer, Box::new(Flex::row().with_spacing(14.0)), None, z);
        z += 1;

        let tooltip_block = cx.tree.add_child(
            command_row,
            Box::new(Flex::column().with_spacing(6.0)),
            None,
            0,
        );
        cx.tree.set_flex(tooltip_block, FlexParams::fixed(360.0));
        add_overlay_caption(cx, tooltip_block, 0, "Tooltips");
        let tooltip_row = cx.tree.add_child(
            tooltip_block,
            Box::new(Flex::row().with_spacing(8.0)),
            None,
            1,
        );
        for (i, &(label, tip, placement)) in [
            ("North", "Above target", TooltipPlacement::Above),
            ("East", "Right of target", TooltipPlacement::Right),
            ("Cursor", "Auto placement", TooltipPlacement::Auto),
            ("Disabled", "Help text", TooltipPlacement::Auto),
        ]
        .iter()
        .enumerate()
        {
            cx.tree.add_child(
                tooltip_row,
                Box::new(TooltipTarget::new(label, tip, placement)),
                None,
                i as i16,
            );
        }

        let overlay_buttons = cx.tree.add_child(
            command_row,
            Box::new(Flex::column().with_spacing(6.0)),
            None,
            1,
        );
        cx.tree.set_flex(overlay_buttons, FlexParams::flexible(1.0));
        add_overlay_caption(cx, overlay_buttons, 0, "Commands");

        let button_row_a = cx.tree.add_child(
            overlay_buttons,
            Box::new(Flex::row().with_spacing(8.0)),
            None,
            1,
        );
        let menu_button_host = cx
            .tree
            .add_child(button_row_a, Box::new(Label::new("")), None, 0);
        self.overlay_menu_button_id = Some(menu_button_host);
        let menu_button_label = cx.tree.add_child(
            menu_button_host,
            Box::new(Label::new("Open Context Menu")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            menu_button_host,
            Box::new(
                Button::new(menu_button_label)
                    .with_binding("overlay_open_context_menu", writer.clone()),
            ),
        );

        let modal_button_host = cx
            .tree
            .add_child(button_row_a, Box::new(Label::new("")), None, 1);
        let modal_button_label = cx.tree.add_child(
            modal_button_host,
            Box::new(Label::new("Open Modal")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            modal_button_host,
            Box::new(
                Button::new(modal_button_label).with_binding("overlay_open_dialog", writer.clone()),
            ),
        );

        let strict_button_host = cx
            .tree
            .add_child(button_row_a, Box::new(Label::new("")), None, 2);
        let strict_button_label = cx.tree.add_child(
            strict_button_host,
            Box::new(Label::new("Strict Modal")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            strict_button_host,
            Box::new(
                Button::new(strict_button_label)
                    .with_binding("overlay_open_strict_dialog", writer.clone()),
            ),
        );

        let button_row_b = cx.tree.add_child(
            overlay_buttons,
            Box::new(Flex::row().with_spacing(8.0)),
            None,
            2,
        );
        let toast_row = cx.tree.add_child(
            button_row_b,
            Box::new(Flex::row().with_spacing(8.0)),
            None,
            0,
        );
        let toast_button_host = cx
            .tree
            .add_child(toast_row, Box::new(Label::new("")), None, 0);
        let toast_button_label = cx.tree.add_child(
            toast_button_host,
            Box::new(Label::new("Push Toast")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            toast_button_host,
            Box::new(
                Button::new(toast_button_label).with_binding("overlay_push_toast", writer.clone()),
            ),
        );

        let action_toast_button_host =
            cx.tree
                .add_child(toast_row, Box::new(Label::new("")), None, 1);
        let action_toast_button_label = cx.tree.add_child(
            action_toast_button_host,
            Box::new(Label::new("Action Toast")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            action_toast_button_host,
            Box::new(
                Button::new(action_toast_button_label)
                    .with_binding("overlay_push_action_toast", writer.clone()),
            ),
        );

        let burst_toast_button_host =
            cx.tree
                .add_child(toast_row, Box::new(Label::new("")), None, 2);
        let burst_toast_button_label = cx.tree.add_child(
            burst_toast_button_host,
            Box::new(Label::new("Burst x5")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            burst_toast_button_host,
            Box::new(
                Button::new(burst_toast_button_label)
                    .with_binding("overlay_push_toast_burst", writer.clone()),
            ),
        );

        let dismiss_toast_button_host =
            cx.tree
                .add_child(toast_row, Box::new(Label::new("")), None, 3);
        let dismiss_toast_button_label = cx.tree.add_child(
            dismiss_toast_button_host,
            Box::new(Label::new("Dismiss")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            dismiss_toast_button_host,
            Box::new(
                Button::new(dismiss_toast_button_label)
                    .with_binding("overlay_dismiss_toasts", writer.clone()),
            ),
        );

        let button_row_c = cx.tree.add_child(
            overlay_buttons,
            Box::new(Flex::row().with_spacing(8.0)),
            None,
            3,
        );
        let child_window_button_host =
            cx.tree
                .add_child(button_row_c, Box::new(Label::new("")), None, 0);
        let child_window_button_label = cx.tree.add_child(
            child_window_button_host,
            Box::new(Label::new("Open Child Window")),
            None,
            0,
        );
        cx.tree.replace_widget_only(
            child_window_button_host,
            Box::new(
                Button::new(child_window_button_label)
                    .with_binding("overlay_open_child_window", writer.clone()),
            ),
        );

        z = add_overlay_section(
            cx,
            outer,
            z,
            "Live state",
            "The readout reflects current handles, routing mode, and toast queue counters.",
        );
        let state_row = cx.tree.add_child(
            outer,
            Box::new(Flex::row().with_spacing(18.0).with_wrap()),
            None,
            z,
        );
        z += 1;
        self.overlay_menu_state_label_id = Some(add_overlay_status_pair(
            cx, state_row, 0, "Menu", menu_state,
        ));
        add_overlay_status_pair(cx, state_row, 1, "Dialog", dialog_state);
        add_overlay_status_pair(
            cx,
            state_row,
            2,
            "Toast",
            if toast_live { "active" } else { "idle" },
        );
        self.overlay_last_action_label_id = Some(add_overlay_status_pair(
            cx,
            state_row,
            3,
            "Last",
            &self.overlay_status,
        ));
        self.overlay_status_label_id = self.overlay_last_action_label_id;
        let child_state = self
            .overlay_child_window_id
            .map(|id| format!("open {:?}", id))
            .unwrap_or_else(|| "closed".to_string());
        add_overlay_status_pair(cx, state_row, 4, "Child", &child_state);

        let stats_row = cx.tree.add_child(
            outer,
            Box::new(Flex::row().with_spacing(18.0).with_wrap()),
            None,
            z,
        );
        z += 1;
        cx.tree.add_child(
            stats_row,
            Box::new(ToastStatsProbe::new(Rc::clone(&cx.app.toast_manager))),
            None,
            0,
        );

        z = add_overlay_section(
            cx,
            outer,
            z,
            "Window demo",
            "Open Child Window creates an in-process OS window; Enter confirms to parent, Escape cancels.",
        );
        let window_row = cx.tree.add_child(
            outer,
            Box::new(Flex::row().with_spacing(18.0).with_wrap()),
            None,
            z,
        );
        z += 1;
        add_overlay_status_pair(cx, window_row, 0, "Parent", "WindowId(0)");
        add_overlay_status_pair(cx, window_row, 1, "Child", &child_state);
        add_overlay_status_pair(cx, window_row, 2, "Value", &self.overlay_child_value);

        z = add_overlay_section(
            cx,
            outer,
            z,
            "Routing matrix",
            "Each row is a surface contract: owner, input boundary, dismissal, and render path.",
        );
        let routing_table =
            cx.tree
                .add_child(outer, Box::new(Flex::column().with_spacing(3.0)), None, z);
        z += 1;
        add_overlay_table_row(
            cx,
            routing_table,
            0,
            &[
                ("Surface", 82.0, false),
                ("Owner", 126.0, false),
                ("Input", 128.0, false),
                ("Dismissal", 154.0, false),
                ("Render", 138.0, false),
            ],
        );
        let dialog_input = if dialog_open {
            "dialog capture"
        } else {
            "modal on open"
        };
        let dialog_dismissal = if dialog_open {
            if self.overlay_dialog_strict {
                "strict policy"
            } else {
                "Esc/outside noop-click"
            }
        } else {
            "configured policy"
        };
        let menu_input = if menu_open {
            "menu top hit"
        } else {
            "anchor pending"
        };
        for (i, &(surface, owner, authority, dismissal, render)) in [
            (
                "Dialog",
                "ModalStack",
                dialog_input,
                dialog_dismissal,
                "modal overlay",
            ),
            (
                "Menu",
                "ContextMenuScreen",
                menu_input,
                "outside/Esc closes",
                "overlay route",
            ),
            (
                "Tooltip",
                "TooltipManager",
                "hover target",
                "leave/timeout",
                "paint overlay",
            ),
            (
                "Toast",
                "ToastManager",
                "passive lane",
                "timeout/action",
                "toast lane",
            ),
        ]
        .iter()
        .enumerate()
        {
            add_overlay_table_row(
                cx,
                routing_table,
                i as i16 + 1,
                &[
                    (surface, 82.0, false),
                    (owner, 126.0, true),
                    (authority, 128.0, true),
                    (dismissal, 154.0, true),
                    (render, 138.0, true),
                ],
            );
        }

        z = add_overlay_section(
            cx,
            outer,
            z,
            "Subsystem ledger",
            "Related surfaces and architecture signals without prose boxes.",
        );
        let ledger = cx
            .tree
            .add_child(outer, Box::new(Flex::column().with_spacing(3.0)), None, z);
        add_overlay_table_row(
            cx,
            ledger,
            0,
            &[
                ("Area", 112.0, false),
                ("Authority", 150.0, false),
                ("State", 150.0, false),
                ("Note", 210.0, false),
            ],
        );
        for (i, &(area, authority, state, note)) in [
            (
                "Surface scenes",
                "SurfaceId",
                "one scene each",
                "projection pulled before render",
            ),
            (
                "Multi-window",
                "shared device",
                if self.overlay_child_window_id.is_some() {
                    "child open"
                } else {
                    "ready"
                },
                "App::run child window",
            ),
            (
                "Signals",
                "SignalStore/Bus",
                "before scene",
                "guarded against re-entry",
            ),
            (
                "Toast lane",
                "ToastManager",
                if toast_live { "active" } else { "idle" },
                "passive; never captures focus",
            ),
        ]
        .iter()
        .enumerate()
        {
            add_overlay_table_row(
                cx,
                ledger,
                i as i16 + 1,
                &[
                    (area, 112.0, false),
                    (authority, 150.0, true),
                    (state, 150.0, true),
                    (note, 210.0, true),
                ],
            );
        }

        cx.tree.add_child(
            outer,
            Box::new(Divider::horizontal().with_color(cx.app.theme.colors.borders.default)),
            None,
            z + 1,
        );
        let policy_row = cx.tree.add_child(
            outer,
            Box::new(Flex::row().with_spacing(18.0).with_wrap()),
            None,
            z + 2,
        );
        add_overlay_status_pair(
            cx,
            policy_row,
            0,
            "Normal modal",
            "outside dismiss consumes click",
        );
        add_overlay_status_pair(cx, policy_row, 1, "Strict modal", "outside blocked");
        add_overlay_status_pair(cx, policy_row, 2, "Keyboard", "modal focus owns navigation");
        add_overlay_status_pair(cx, policy_row, 3, "Context menu", "anchor or pointer");
    }

    pub(super) fn handle_overlays_input(
        &mut self,
        event: &FusedInputEvent,
        cx: &mut ScreenContext<'_>,
    ) -> bool {
        match event {
            FusedInputEvent::PointerDown {
                button: PointerButton::Secondary,
                pos,
                ..
            } => {
                self.open_overlay_context_menu(cx, Anchor::Point(*pos));
                true
            }
            _ => false,
        }
    }

    pub(super) fn flush_overlay_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let selection_id = self
            .overlay_context_menu
            .as_ref()
            .and_then(|(_, sink)| sink.take());
        let menu_dismissed = self
            .overlay_context_menu
            .as_ref()
            .is_some_and(|(handle, _)| !handle.borrow().is_open());

        if let Some(id) = selection_id {
            self.overlay_status = format!("Selected: {}", overlay_menu_label(id));
            self.overlay_context_menu = None;
        } else if menu_dismissed {
            self.overlay_status = "Dismissed".to_string();
            self.overlay_context_menu = None;
        }

        if let Some(handle) = &self.overlay_dialog_handle {
            if !handle.is_open() {
                if let Some(key) = handle.pressed_key() {
                    self.overlay_status = format!("Dialog result: {}", key);
                } else {
                    self.overlay_status = "Dialog dismissed".to_string();
                }
                self.overlay_dialog_handle = None;
                self.overlay_dialog_strict = false;
                self.needs_rebuild = true;
            }
        }

        let mut open_menu = false;
        let mut open_dialog = false;
        let mut open_strict_dialog = false;
        let mut push_toast = false;
        let mut push_action_toast = false;
        let mut push_toast_burst = false;
        let mut dismiss_toasts = false;
        let mut open_child_window = false;
        self.binder.bind(cx, |b| {
            if b.bool("overlay_open_context_menu").take().is_some() {
                open_menu = true;
            }
            if b.bool("overlay_open_dialog").take().is_some() {
                open_dialog = true;
            }
            if b.bool("overlay_open_strict_dialog").take().is_some() {
                open_strict_dialog = true;
            }
            if b.bool("overlay_push_toast").take().is_some() {
                push_toast = true;
            }
            if b.bool("overlay_push_action_toast").take().is_some() {
                push_action_toast = true;
            }
            if b.bool("overlay_push_toast_burst").take().is_some() {
                push_toast_burst = true;
            }
            if b.bool("overlay_dismiss_toasts").take().is_some() {
                dismiss_toasts = true;
            }
            if b.bool("overlay_open_child_window").take().is_some() {
                open_child_window = true;
            }
        });

        if open_menu {
            if let Some(anchor) = self.overlay_menu_button_anchor(cx) {
                self.open_overlay_context_menu(cx, anchor);
            }
        }

        if open_dialog {
            self.open_overlay_dialog(
                cx,
                DialogConfig {
                    title: "Overlay Modal".to_string(),
                    body: "Dialog surface opened through nav_open_modal. Outside click and Escape both dismiss."
                        .to_string(),
                    buttons: vec![
                        DialogButton {
                            label: "Cancel".to_string(),
                            key: "cancel".to_string(),
                            is_default: false,
                            is_cancel: true,
                        },
                        DialogButton {
                            label: "Apply".to_string(),
                            key: "apply".to_string(),
                            is_default: true,
                            is_cancel: false,
                        },
                    ],
                    dismiss_on_escape: true,
                    dismiss_on_outside_click: true,
                },
                "Dialog opened",
                false,
            );
        }

        if open_strict_dialog {
            self.open_overlay_dialog(
                cx,
                DialogConfig {
                    title: "Strict Modal".to_string(),
                    body: "This modal captures the full background. Outside click is not a dismissal path."
                        .to_string(),
                    buttons: vec![
                        DialogButton {
                            label: "Cancel".to_string(),
                            key: "cancel".to_string(),
                            is_default: false,
                            is_cancel: true,
                        },
                        DialogButton {
                            label: "Run".to_string(),
                            key: "run".to_string(),
                            is_default: true,
                            is_cancel: false,
                        },
                    ],
                    dismiss_on_escape: false,
                    dismiss_on_outside_click: false,
                },
                "Strict dialog opened",
                true,
            );
        }

        if push_toast {
            cx.push_toast("Overlay toast from AppRoot queue.", 4000, None);
            self.overlay_status = "Toast pushed".to_string();
            self.needs_rebuild = true;
        }

        if push_action_toast {
            cx.push_toast(
                "Overlay action toast.",
                6000,
                Some(ToastAction {
                    label: "Review".to_string(),
                }),
            );
            self.overlay_status = "Action toast pushed".to_string();
            self.needs_rebuild = true;
        }

        if push_toast_burst {
            for i in 1..=5 {
                cx.push_toast(format!("Overlay burst toast {i}"), 5000, None);
            }
            self.overlay_status = "Toast burst pushed".to_string();
            self.needs_rebuild = true;
        }

        if dismiss_toasts {
            cx.app.toast_manager.borrow_mut().dismiss_all();
            self.overlay_status = "Visible toasts dismissed".to_string();
            self.needs_rebuild = true;
        }

        if open_child_window {
            if let Some(id) = self.overlay_child_window_id {
                self.overlay_status = format!("Child {:?} already open", id);
            } else {
                let id = cx.request_child_window(
                    "Showcase Child Window",
                    420,
                    220,
                    self.overlay_child_value.clone(),
                );
                self.overlay_child_window_id = Some(id);
                self.overlay_status = format!(
                    "Child {:?} requested; type letters, Enter confirms, Escape cancels",
                    id
                );
            }
            self.needs_rebuild = true;
        }
    }

    fn open_overlay_dialog(
        &mut self,
        cx: &mut ScreenContext<'_>,
        config: DialogConfig,
        status: &str,
        strict: bool,
    ) {
        let handle = DialogHandle::new();
        self.overlay_dialog_handle = Some(handle.clone());
        self.overlay_dialog_strict = strict;
        cx.nav_open_modal(Box::new(Dialog::new(config, handle)));
        self.overlay_status = status.to_string();
        self.needs_rebuild = true;
    }

    fn overlay_menu_button_anchor(&self, cx: &mut ScreenContext<'_>) -> Option<Anchor> {
        let node = self.overlay_menu_button_id?;
        let rect = cx.tree.as_ref()?.get_absolute_paint_rect(node)?;
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return None;
        }
        Some(Anchor::Rect(rect))
    }

    fn open_overlay_context_menu(&mut self, cx: &mut ScreenContext<'_>, anchor: Anchor) {
        if let Some((handle, _)) = &self.overlay_context_menu {
            handle.borrow_mut().dismiss();
        }
        let (handle, sink) = context_menu_handle();
        handle.borrow_mut().show(anchor, overlay_menu_items());
        cx.nav_open_modal(Box::new(ContextMenuScreen::new(handle.clone())));
        self.overlay_context_menu = Some((handle, sink));
        self.overlay_status = "Context menu open".to_string();
    }
}
