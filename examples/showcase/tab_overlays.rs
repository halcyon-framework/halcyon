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
use halcyon::widgets::panel::Panel;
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

fn add_overlay_kv_row(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    z: i16,
    key: impl Into<String>,
    value: impl Into<String>,
    key_width: f32,
) -> NodeId {
    let line = cx
        .tree
        .add_child(parent, Box::new(Flex::row().with_spacing(10.0)), None, z);
    let key_id = cx
        .tree
        .add_child(line, Box::new(Label::new(key.into())), None, 0);
    cx.tree.set_flex(key_id, FlexParams::fixed(key_width));
    cx.tree
        .add_child(line, Box::new(Label::new(value.into())), None, 1)
}

fn add_overlay_triple_row(
    cx: &mut ScreenFrameContext<'_>,
    parent: NodeId,
    z: i16,
    first: impl Into<String>,
    second: impl Into<String>,
    third: impl Into<String>,
    first_width: f32,
    second_width: f32,
    third_width: f32,
) {
    let line = cx
        .tree
        .add_child(parent, Box::new(Flex::row().with_spacing(10.0)), None, z);
    let first_id = cx
        .tree
        .add_child(line, Box::new(Label::new(first.into())), None, 0);
    cx.tree.set_flex(first_id, FlexParams::fixed(first_width));
    let second_id = cx
        .tree
        .add_child(line, Box::new(Label::new(second.into())), None, 1);
    cx.tree.set_flex(second_id, FlexParams::fixed(second_width));
    let third_id = cx
        .tree
        .add_child(line, Box::new(Label::new(third.into())), None, 2);
    cx.tree.set_flex(third_id, FlexParams::fixed(third_width));
}

impl ShowcaseScreen {
    pub(super) fn build_overlays(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let writer = self.binder.writer();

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
            Box::new(SectionHeader::new("Overlay Surfaces").with_secondary(
                "Transient surfaces, placement policy, focus capture, and dismissal routing.",
            )),
            None,
            0,
        );

        let matrix_row = cx
            .tree
            .add_child(outer, Box::new(Flex::row().with_spacing(8.0)), None, 1);

        let probe_panel = cx
            .tree
            .add_child(matrix_row, Box::new(Label::new("")), None, 0);
        cx.tree.set_flex(probe_panel, FlexParams::flexible(1.0));
        let tips = cx.tree.add_child(
            probe_panel,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, probe_panel, Panel::new(tips).with_padding(10.0));

        cx.tree
            .add_child(tips, Box::new(Label::new("Tooltip Surface")), None, 0);
        cx.tree.add_child(
            tips,
            Box::new(Label::new("Target-registered overlay.")),
            None,
            1,
        );
        let row = cx
            .tree
            .add_child(tips, Box::new(Flex::row().with_spacing(8.0)), None, 2);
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
                row,
                Box::new(TooltipTarget::new(label, tip, placement)),
                None,
                i as i16,
            );
        }
        let probe_table =
            cx.tree
                .add_child(tips, Box::new(Flex::column().with_spacing(3.0)), None, 3);
        for (i, &(k, v)) in [
            ("Owner", "TooltipManager"),
            ("Widget", "TooltipSurface"),
            ("Input", "display-only"),
            ("Mount", "paint_overlay"),
        ]
        .iter()
        .enumerate()
        {
            let line = cx.tree.add_child(
                probe_table,
                Box::new(Flex::row().with_spacing(12.0)),
                None,
                i as i16,
            );
            let key = cx.tree.add_child(line, Box::new(Label::new(k)), None, 0);
            cx.tree.set_flex(key, FlexParams::fixed(92.0));
            cx.tree.add_child(line, Box::new(Label::new(v)), None, 1);
        }

        let menu_panel = cx
            .tree
            .add_child(matrix_row, Box::new(Label::new("")), None, 1);
        cx.tree.set_flex(menu_panel, FlexParams::flexible(1.0));
        let menu_col = cx.tree.add_child(
            menu_panel,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, menu_panel, Panel::new(menu_col).with_padding(10.0));
        cx.tree.add_child(
            menu_col,
            Box::new(Label::new("Context Menu Surface")),
            None,
            0,
        );
        cx.tree.add_child(
            menu_col,
            Box::new(Label::new("Button anchor or right-click.")),
            None,
            1,
        );

        let menu_button_host = cx
            .tree
            .add_child(menu_col, Box::new(Label::new("")), None, 2);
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

        self.overlay_status_label_id = Some(cx.tree.add_child(
            menu_col,
            Box::new(Label::new(&self.overlay_status)),
            None,
            3,
        ));

        let menu_table = cx.tree.add_child(
            menu_col,
            Box::new(Flex::column().with_spacing(3.0)),
            None,
            4,
        );
        for (i, &(key, value)) in [
            ("Anchor", "button rect or pointer"),
            ("Outside", "dismisses surface"),
            ("Rows", "shortcuts + disabled"),
            ("Keys", "Escape closes"),
        ]
        .iter()
        .enumerate()
        {
            add_overlay_kv_row(cx, menu_table, i as i16, key, value, 76.0);
        }

        let modal_panel = cx
            .tree
            .add_child(matrix_row, Box::new(Label::new("")), None, 2);
        cx.tree.set_flex(modal_panel, FlexParams::flexible(1.0));
        let modal_col = cx.tree.add_child(
            modal_panel,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            modal_panel,
            Panel::new(modal_col).with_padding(10.0)
        );
        cx.tree.add_child(
            modal_col,
            Box::new(Label::new("Dialog and Toast Surfaces")),
            None,
            0,
        );
        cx.tree.add_child(
            modal_col,
            Box::new(Label::new("Modal stack and toast lane.")),
            None,
            1,
        );

        let dialog_row =
            cx.tree
                .add_child(modal_col, Box::new(Flex::row().with_spacing(8.0)), None, 2);
        let modal_button_host = cx
            .tree
            .add_child(dialog_row, Box::new(Label::new("")), None, 0);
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
            .add_child(dialog_row, Box::new(Label::new("")), None, 1);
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

        let toast_row =
            cx.tree
                .add_child(modal_col, Box::new(Flex::row().with_spacing(8.0)), None, 3);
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

        let toast_tools_row =
            cx.tree
                .add_child(modal_col, Box::new(Flex::row().with_spacing(8.0)), None, 4);
        let burst_toast_button_host =
            cx.tree
                .add_child(toast_tools_row, Box::new(Label::new("")), None, 0);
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
                .add_child(toast_tools_row, Box::new(Label::new("")), None, 1);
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
                    .with_binding("overlay_dismiss_toasts", writer),
            ),
        );

        let modal_table = cx.tree.add_child(
            modal_col,
            Box::new(Flex::column().with_spacing(3.0)),
            None,
            5,
        );
        for (i, &(key, value)) in [
            ("Dialog", "modal screen"),
            ("Strict", "outside blocked"),
            ("Burst", "queues 5 entries"),
            ("Stack", "3 preview, hover expands"),
        ]
        .iter()
        .enumerate()
        {
            add_overlay_kv_row(cx, modal_table, i as i16, key, value, 64.0);
        }

        let routing_row =
            cx.tree
                .add_child(outer, Box::new(Flex::row().with_spacing(8.0)), None, 2);

        let stack_panel = cx
            .tree
            .add_child(routing_row, Box::new(Label::new("")), None, 0);
        cx.tree.set_flex(stack_panel, FlexParams::fixed(380.0));
        let stack_col = cx.tree.add_child(
            stack_panel,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            stack_panel,
            Panel::new(stack_col).with_padding(10.0)
        );
        cx.tree
            .add_child(stack_col, Box::new(Label::new("Stack Order")), None, 0);
        for (i, &(surface, owner, authority)) in [
            ("Dialog", "modal", "keyboard"),
            ("Menu", "MenuSurface", "pointer"),
            ("Tooltip", "TooltipSurface", "display"),
            ("Toast", "ToastWidget", "passive"),
        ]
        .iter()
        .enumerate()
        {
            let line = cx.tree.add_child(
                stack_col,
                Box::new(Flex::row().with_spacing(10.0)),
                None,
                i as i16 + 1,
            );
            let surface_id = cx
                .tree
                .add_child(line, Box::new(Label::new(surface)), None, 0);
            cx.tree.set_flex(surface_id, FlexParams::fixed(64.0));
            let owner_id = cx
                .tree
                .add_child(line, Box::new(Label::new(owner)), None, 1);
            cx.tree.set_flex(owner_id, FlexParams::fixed(118.0));
            let authority_id = cx
                .tree
                .add_child(line, Box::new(Label::new(authority)), None, 2);
            cx.tree.set_flex(authority_id, FlexParams::fixed(72.0));
        }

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

        let input_panel = cx
            .tree
            .add_child(routing_row, Box::new(Label::new("")), None, 1);
        cx.tree.set_flex(input_panel, FlexParams::fixed(400.0));
        let input_col = cx.tree.add_child(
            input_panel,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            input_panel,
            Panel::new(input_col).with_padding(10.0)
        );
        cx.tree
            .add_child(input_col, Box::new(Label::new("Input Routing")), None, 0);
        let input_rows = if dialog_open {
            let pointer_result = if self.overlay_dialog_strict {
                "outside blocked"
            } else {
                "outside dismisses"
            };
            let escape_result = if self.overlay_dialog_strict {
                "disabled"
            } else {
                "closes dialog"
            };
            vec![
                ("Pointer", "modal curtain", pointer_result),
                ("Keyboard", "dialog capture", "buttons first"),
                ("Escape", "dialog policy", escape_result),
                ("Toast", "toast lane", "behind modal"),
            ]
        } else if menu_open {
            vec![
                ("Pointer", "MenuSurface", "row hover/press"),
                ("Keyboard", "menu surface", "Escape only"),
                ("Escape", "menu surface", "dismiss menu"),
                ("Toast", "toast lane", "non-blocking"),
            ]
        } else if toast_live {
            vec![
                ("Pointer", "top hit", "widgets first"),
                ("Keyboard", "focus owner", "normal route"),
                ("Escape", "focus owner", "no overlay"),
                ("Toast", "toast lane", "overlay passive"),
            ]
        } else {
            vec![
                ("Pointer", "top hit", "widget target"),
                ("Keyboard", "focus owner", "normal route"),
                ("Escape", "focus owner", "no overlay"),
                ("Toast", "idle", "empty lane"),
            ]
        };
        for (i, &(event, target, result)) in input_rows.iter().enumerate() {
            let line = cx.tree.add_child(
                input_col,
                Box::new(Flex::row().with_spacing(10.0)),
                None,
                i as i16 + 1,
            );
            let event_id = cx
                .tree
                .add_child(line, Box::new(Label::new(event)), None, 0);
            cx.tree.set_flex(event_id, FlexParams::fixed(80.0));
            let target_id = cx
                .tree
                .add_child(line, Box::new(Label::new(target)), None, 1);
            cx.tree.set_flex(target_id, FlexParams::fixed(82.0));
            let result_id = cx
                .tree
                .add_child(line, Box::new(Label::new(result)), None, 2);
            cx.tree.set_flex(result_id, FlexParams::fixed(116.0));
        }

        let state_row = cx
            .tree
            .add_child(outer, Box::new(Flex::row().with_spacing(8.0)), None, 3);

        let state_panel = cx
            .tree
            .add_child(state_row, Box::new(Label::new("")), None, 0);
        cx.tree.set_flex(state_panel, FlexParams::fixed(360.0));
        let state_col = cx.tree.add_child(
            state_panel,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            state_panel,
            Panel::new(state_col).with_padding(10.0)
        );
        cx.tree.add_child(
            state_col,
            Box::new(Label::new("Live Overlay State")),
            None,
            0,
        );
        self.overlay_menu_state_label_id = Some(add_overlay_kv_row(
            cx, state_col, 1, "Menu", menu_state, 76.0,
        ));
        add_overlay_kv_row(cx, state_col, 2, "Dialog", dialog_state, 76.0);
        add_overlay_kv_row(cx, state_col, 3, "Toast lane", "AppRoot owned", 76.0);
        self.overlay_last_action_label_id = Some(add_overlay_kv_row(
            cx,
            state_col,
            4,
            "Last action",
            &self.overlay_status,
            76.0,
        ));
        cx.tree.add_child(
            state_col,
            Box::new(ToastStatsProbe::new(Rc::clone(&cx.app.toast_manager))),
            None,
            5,
        );

        let capability_panel = cx
            .tree
            .add_child(state_row, Box::new(Label::new("")), None, 1);
        cx.tree.set_flex(capability_panel, FlexParams::fixed(480.0));
        let capability_col = cx.tree.add_child(
            capability_panel,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            capability_panel,
            Panel::new(capability_col).with_padding(10.0)
        );
        cx.tree.add_child(
            capability_col,
            Box::new(Label::new("Surface Capabilities")),
            None,
            0,
        );
        let menu_behavior = if menu_open {
            "open, pointer owner"
        } else {
            "closed"
        };
        let dialog_behavior = if dialog_open {
            if self.overlay_dialog_strict {
                "strict capture"
            } else {
                "dismissible capture"
            }
        } else {
            "closed"
        };
        let toast_behavior = if toast_live {
            "active lane"
        } else {
            "empty lane"
        };
        for (i, &(surface, owner, behavior)) in [
            ("Tooltip", "TooltipManager", "hover registered"),
            ("Menu", "MenuSurface", menu_behavior),
            ("Dialog", "ModalStack", dialog_behavior),
            ("Toast", "ToastWidget", toast_behavior),
        ]
        .iter()
        .enumerate()
        {
            add_overlay_triple_row(
                cx,
                capability_col,
                i as i16 + 1,
                surface,
                owner,
                behavior,
                72.0,
                112.0,
                104.0,
            );
        }

        let architecture_row = cx.tree.add_child(
            outer,
            Box::new(Flex::row().with_spacing(8.0).with_wrap()),
            None,
            4,
        );

        let surface_panel = cx
            .tree
            .add_child(architecture_row, Box::new(Label::new("")), None, 0);
        cx.tree.set_flex(surface_panel, FlexParams::fixed(300.0));
        let surface_col = cx.tree.add_child(
            surface_panel,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            surface_panel,
            Panel::new(surface_col).with_padding(10.0)
        );
        cx.tree
            .add_child(surface_col, Box::new(Label::new("Surface Scenes")), None, 0);
        add_overlay_kv_row(cx, surface_col, 1, "Owner", "SurfaceId", 88.0);
        add_overlay_kv_row(cx, surface_col, 2, "Scene", "one per surface", 88.0);
        add_overlay_kv_row(cx, surface_col, 3, "Renderer", "HashMap input", 88.0);
        add_overlay_kv_row(cx, surface_col, 4, "Navigation", "projection pulled", 88.0);

        let mwa_panel = cx
            .tree
            .add_child(architecture_row, Box::new(Label::new("")), None, 1);
        cx.tree.set_flex(mwa_panel, FlexParams::fixed(300.0));
        let mwa_col = cx.tree.add_child(
            mwa_panel,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, mwa_panel, Panel::new(mwa_col).with_padding(10.0));
        cx.tree
            .add_child(mwa_col, Box::new(Label::new("MWA Status")), None, 0);
        add_overlay_kv_row(cx, mwa_col, 1, "Example", "multi_window", 88.0);
        add_overlay_kv_row(cx, mwa_col, 2, "Windows", "two OS surfaces", 88.0);
        add_overlay_kv_row(cx, mwa_col, 3, "Device", "shared GPU", 88.0);
        add_overlay_kv_row(cx, mwa_col, 4, "UI", "widgets blocked", 88.0);

        let signal_panel = cx
            .tree
            .add_child(architecture_row, Box::new(Label::new("")), None, 2);
        cx.tree.set_flex(signal_panel, FlexParams::fixed(300.0));
        let signal_col = cx.tree.add_child(
            signal_panel,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            signal_panel,
            Panel::new(signal_col).with_padding(10.0)
        );
        cx.tree.add_child(
            signal_col,
            Box::new(Label::new("Signal Subsystem")),
            None,
            0,
        );
        add_overlay_kv_row(cx, signal_col, 1, "Local", "SignalStore", 88.0);
        add_overlay_kv_row(cx, signal_col, 2, "Cross-win", "SignalBus", 88.0);
        add_overlay_kv_row(cx, signal_col, 3, "Phase", "before scene", 88.0);
        add_overlay_kv_row(cx, signal_col, 4, "Guard", "no re-entry", 88.0);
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
