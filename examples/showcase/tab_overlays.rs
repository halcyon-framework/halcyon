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

use halcyon::core::app::{
    ChildWindowAction, ChildWindowActionRegion, ChildWindowPaintContext, ChildWindowSceneState,
    ScreenContext, ScreenFrameContext,
};
use halcyon::core::event::{Event, EventPhase, FusedInputEvent, PointerButton};
use halcyon::core::layout::{Constraints, EdgeInsets, FlexParams, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::paint::{Color, ZIndex};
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

#[derive(Debug, Clone, Copy)]
enum OverlayTextRole {
    Primary,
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

fn overlay_border(cx: &mut PaintContext, rect: RectF, color: Color, z: ZIndex) {
    cx.scene
        .push_rect(RectF::new(rect.x, rect.y, rect.width, 1.0), color, z, None);
    cx.scene.push_rect(
        RectF::new(rect.x, rect.bottom() - 1.0, rect.width, 1.0),
        color,
        z,
        None,
    );
    cx.scene
        .push_rect(RectF::new(rect.x, rect.y, 1.0, rect.height), color, z, None);
    cx.scene.push_rect(
        RectF::new(rect.right() - 1.0, rect.y, 1.0, rect.height),
        color,
        z,
        None,
    );
}

fn overlay_text_clipped(cx: &mut PaintContext, rect: RectF, text: &str, size: f32, color: Color) {
    cx.scene.begin_clip(rect, None);
    let run = cx.text_engine.shape(text, size);
    let y = rect.y + ((rect.height - run.height) * 0.5).max(0.0);
    cx.text_engine.draw(&run, rect.x, y, color, cx.scene);
    cx.scene.end_clip();
}

fn overlay_text_at(cx: &mut PaintContext, text: &str, x: f32, y: f32, size: f32, color: Color) {
    let run = cx.text_engine.shape(text, size);
    cx.text_engine.draw(&run, x, y, color, cx.scene);
}

pub(super) struct OverlayLiveStatePanel {
    id: WidgetInternalId,
    menu_state: String,
    dialog_state: String,
    last_action: String,
    child_state: String,
    child_value: String,
    manager: Rc<RefCell<halcyon::model::toast::ToastManager>>,
}

impl OverlayLiveStatePanel {
    fn new(
        manager: Rc<RefCell<halcyon::model::toast::ToastManager>>,
        menu_state: impl Into<String>,
        dialog_state: impl Into<String>,
        last_action: impl Into<String>,
        child_state: impl Into<String>,
        child_value: impl Into<String>,
    ) -> Self {
        Self {
            id: WidgetInternalId::new(),
            menu_state: menu_state.into(),
            dialog_state: dialog_state.into(),
            last_action: last_action.into(),
            child_state: child_state.into(),
            child_value: child_value.into(),
            manager,
        }
    }

    pub(super) fn update_snapshot(
        &mut self,
        menu_state: impl Into<String>,
        dialog_state: impl Into<String>,
        last_action: impl Into<String>,
        child_state: impl Into<String>,
        child_value: impl Into<String>,
    ) {
        self.menu_state = menu_state.into();
        self.dialog_state = dialog_state.into();
        self.last_action = last_action.into();
        self.child_state = child_state.into();
        self.child_value = child_value.into();
    }
}

impl WidgetDowncast for OverlayLiveStatePanel {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for OverlayLiveStatePanel {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, 148.0))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let stats = self.manager.borrow().stats();
        let toast_state = if stats.active > 0 || stats.pending > 0 || stats.queue_len > 0 {
            "active"
        } else {
            "idle"
        };

        let colors = &cx.theme.colors;
        cx.scene.push_rect(rect, colors.surfaces.base0, 1, None);
        overlay_border(cx, rect, colors.borders.subtle, 3);

        let pad = 8.0;
        let gap = 6.0;
        let cell_h = 34.0;
        let cell_w = ((rect.width - pad * 2.0 - gap * 2.0) / 3.0).max(80.0);
        let label_size = 10.0;
        let value_size = 12.0;
        let cells = [
            ("MENU", self.menu_state.as_str()),
            ("DIALOG", self.dialog_state.as_str()),
            ("TOAST", toast_state),
            ("PARENT", "WindowId(0)"),
            ("CHILD", self.child_state.as_str()),
            ("VALUE", self.child_value.as_str()),
        ];

        for (index, (label, value)) in cells.iter().enumerate() {
            let col = index % 3;
            let row = index / 3;
            let x = rect.x + pad + col as f32 * (cell_w + gap);
            let y = rect.y + pad + row as f32 * (cell_h + gap);
            let cell = RectF::new(x, y, cell_w, cell_h);
            cx.scene.push_rect(cell, colors.surfaces.level1, 2, None);
            overlay_border(cx, cell, colors.borders.default, 4);
            overlay_text_at(
                cx,
                label,
                cell.x + 7.0,
                cell.y + 4.0,
                label_size,
                colors.typography.muted,
            );
            overlay_text_clipped(
                cx,
                RectF::new(cell.x + 7.0, cell.y + 15.0, cell.width - 14.0, 17.0),
                value,
                value_size,
                colors.typography.primary,
            );
        }

        let action_y = rect.y + pad + cell_h * 2.0 + gap * 2.0;
        let action = RectF::new(rect.x + pad, action_y, rect.width - pad * 2.0, 26.0);
        cx.scene.push_rect(action, colors.surfaces.level1, 2, None);
        overlay_border(cx, action, colors.borders.default, 4);
        overlay_text_at(
            cx,
            "LAST ACTION",
            action.x + 7.0,
            action.y + 7.0,
            label_size,
            colors.typography.muted,
        );
        overlay_text_clipped(
            cx,
            RectF::new(action.x + 94.0, action.y + 2.0, action.width - 101.0, 22.0),
            &self.last_action,
            value_size,
            colors.typography.primary,
        );

        let counter_y = action.bottom() + gap;
        let counter = RectF::new(rect.x + pad, counter_y, rect.width - pad * 2.0, 24.0);
        cx.scene.push_rect(counter, colors.surfaces.level1, 2, None);
        overlay_border(cx, counter, colors.borders.default, 4);
        let counters = [
            ("PUSHED", stats.total_pushed.to_string()),
            ("QUEUE", stats.queue_len.to_string()),
            ("ACTIVE", stats.active.to_string()),
            ("VISIBLE", stats.visible.to_string()),
            ("DISMISSED", stats.dismissed.to_string()),
            ("FLUSHED", stats.flushed_dismissed.to_string()),
        ];
        let counter_w = (counter.width - 12.0) / counters.len() as f32;
        for (index, (label, value)) in counters.iter().enumerate() {
            let x = counter.x + 6.0 + index as f32 * counter_w;
            overlay_text_clipped(
                cx,
                RectF::new(x, counter.y + 3.0, counter_w * 0.58, 18.0),
                label,
                10.0,
                colors.typography.muted,
            );
            overlay_text_clipped(
                cx,
                RectF::new(
                    x + counter_w * 0.58,
                    counter.y + 3.0,
                    counter_w * 0.38,
                    18.0,
                ),
                value,
                12.0,
                colors.typography.primary,
            );
        }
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
        "OverlayLiveStatePanel"
    }
}

#[derive(Clone)]
struct OverlayTableColumn {
    title: String,
    width: f32,
}

impl OverlayTableColumn {
    fn new(title: impl Into<String>, width: f32) -> Self {
        Self {
            title: title.into(),
            width,
        }
    }
}

#[derive(Clone)]
struct OverlayTableCell {
    text: String,
    strong: bool,
}

impl OverlayTableCell {
    fn new(text: impl Into<String>, strong: bool) -> Self {
        Self {
            text: text.into(),
            strong,
        }
    }
}

struct OverlayTable {
    id: WidgetInternalId,
    columns: Vec<OverlayTableColumn>,
    rows: Vec<Vec<OverlayTableCell>>,
}

impl OverlayTable {
    fn new(columns: Vec<OverlayTableColumn>, rows: Vec<Vec<OverlayTableCell>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            columns,
            rows,
        }
    }
}

impl WidgetDowncast for OverlayTable {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for OverlayTable {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let height = 24.0 + self.rows.len() as f32 * 22.0 + 2.0;
        LayoutResult::fit(Size::new(constraints.max_width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let colors = &cx.theme.colors;
        let header_h = 24.0;
        let row_h = 22.0;
        let pad_x = 8.0;
        let total_width: f32 = self.columns.iter().map(|column| column.width).sum();
        let scale = ((rect.width - pad_x * 2.0) / total_width).max(0.35);

        cx.scene.push_rect(rect, colors.surfaces.base0, 1, None);
        overlay_border(cx, rect, colors.borders.subtle, 4);
        cx.scene.push_rect(
            RectF::new(rect.x + 1.0, rect.y + 1.0, rect.width - 2.0, header_h),
            colors.surfaces.level2,
            2,
            None,
        );
        cx.scene.push_rect(
            RectF::new(rect.x + 1.0, rect.y + header_h, rect.width - 2.0, 1.0),
            colors.borders.default,
            4,
            None,
        );

        let mut x = rect.x + pad_x;
        for column in &self.columns {
            let width = column.width * scale;
            overlay_text_clipped(
                cx,
                RectF::new(x, rect.y + 3.0, width - 4.0, header_h - 6.0),
                &column.title,
                10.5,
                colors.typography.primary,
            );
            x += width;
        }

        for (row_index, row) in self.rows.iter().enumerate() {
            let y = rect.y + header_h + row_index as f32 * row_h + 1.0;
            let fill = if row_index % 2 == 0 {
                colors.surfaces.level1
            } else {
                colors.surfaces.base0
            };
            cx.scene.push_rect(
                RectF::new(rect.x + 1.0, y, rect.width - 2.0, row_h),
                fill,
                1,
                None,
            );
            cx.scene.push_rect(
                RectF::new(rect.x + 1.0, y + row_h - 1.0, rect.width - 2.0, 1.0),
                colors.borders.subtle,
                3,
                None,
            );

            let mut x = rect.x + pad_x;
            for (cell, column) in row.iter().zip(self.columns.iter()) {
                let width = column.width * scale;
                let color = if cell.strong {
                    colors.typography.primary
                } else {
                    colors.typography.secondary
                };
                overlay_text_clipped(
                    cx,
                    RectF::new(x, y + 2.0, width - 4.0, row_h - 4.0),
                    &cell.text,
                    12.0,
                    color,
                );
                x += width;
            }
        }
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
        "OverlayTable"
    }
}

struct OverlayPolicyStrip {
    id: WidgetInternalId,
}

impl OverlayPolicyStrip {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
        }
    }
}

impl WidgetDowncast for OverlayPolicyStrip {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for OverlayPolicyStrip {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, 58.0))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let colors = &cx.theme.colors;
        cx.scene.push_rect(rect, colors.surfaces.base0, 1, None);
        overlay_border(cx, rect, colors.borders.subtle, 3);
        let items = [
            ("NORMAL MODAL", "outside dismiss consumes click"),
            ("STRICT MODAL", "outside input blocked"),
            ("KEYBOARD", "modal focus owns navigation"),
            ("CONTEXT MENU", "anchor or pointer"),
        ];
        let item_w = (rect.width - 22.0) / 2.0;
        let item_h = 24.0;
        for (index, (label, value)) in items.iter().enumerate() {
            let col = index % 2;
            let row = index / 2;
            let x = rect.x + 8.0 + col as f32 * (item_w + 6.0);
            let y = rect.y + 6.0 + row as f32 * item_h;
            overlay_text_clipped(
                cx,
                RectF::new(x, y, item_w * 0.34, 18.0),
                label,
                10.0,
                colors.typography.muted,
            );
            overlay_text_clipped(
                cx,
                RectF::new(x + item_w * 0.34, y, item_w * 0.62, 18.0),
                value,
                12.0,
                colors.typography.primary,
            );
        }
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
        "OverlayPolicyStrip"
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

fn child_rect(cx: &mut ChildWindowPaintContext<'_>, rect: RectF, color: Color, z: ZIndex) {
    let scale = cx.scene.scale_factor();
    cx.scene
        .push_rect(rect.snap_to_physical_pixels(scale), color, z, None);
}

fn child_border(cx: &mut ChildWindowPaintContext<'_>, rect: RectF, color: Color, z: ZIndex) {
    child_rect(cx, RectF::new(rect.x, rect.y, rect.width, 1.0), color, z);
    child_rect(
        cx,
        RectF::new(rect.x, rect.bottom() - 1.0, rect.width, 1.0),
        color,
        z,
    );
    child_rect(cx, RectF::new(rect.x, rect.y, 1.0, rect.height), color, z);
    child_rect(
        cx,
        RectF::new(rect.right() - 1.0, rect.y, 1.0, rect.height),
        color,
        z,
    );
}

fn child_sculpted_rect(
    cx: &mut ChildWindowPaintContext<'_>,
    rect: RectF,
    fill: Color,
    raised: bool,
    z: ZIndex,
) {
    child_rect(cx, rect, fill, z);
    let (near_edge, far_edge) = if raised {
        (
            cx.theme.colors.borders.highlight,
            cx.theme.colors.borders.shadow,
        )
    } else {
        (
            cx.theme.colors.borders.shadow,
            cx.theme.colors.borders.highlight,
        )
    };
    child_rect(
        cx,
        RectF::new(rect.x, rect.y, rect.width, 1.0),
        near_edge,
        z + 1,
    );
    child_rect(
        cx,
        RectF::new(rect.x, rect.y, 1.0, rect.height),
        near_edge,
        z + 1,
    );
    child_rect(
        cx,
        RectF::new(rect.x, rect.bottom() - 1.0, rect.width, 1.0),
        far_edge,
        z + 1,
    );
    child_rect(
        cx,
        RectF::new(rect.right() - 1.0, rect.y, 1.0, rect.height),
        far_edge,
        z + 1,
    );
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
                    .with_padding(EdgeInsets::new(12.0, 12.0, 28.0, 12.0)),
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
            "Active surfaces, child-window state, and queue counters in one aligned readout.",
        );
        let child_state = self
            .overlay_child_window_id
            .map(|id| format!("open {:?}", id))
            .unwrap_or_else(|| "closed".to_string());
        let live_panel = cx.tree.add_child(
            outer,
            Box::new(OverlayLiveStatePanel::new(
                Rc::clone(&cx.app.toast_manager),
                menu_state,
                dialog_state,
                self.overlay_status.clone(),
                child_state.clone(),
                self.overlay_child_value.clone(),
            )),
            None,
            z,
        );
        self.overlay_live_state_panel_id = Some(live_panel);
        cx.tree.set_flex(live_panel, FlexParams::fixed(148.0));
        z += 1;

        z = add_overlay_section(
            cx,
            outer,
            z,
            "Window demo",
            "In-process OS window, fixed-size child surface, SignalBus return path.",
        );
        let window_demo_table = cx.tree.add_child(
            outer,
            Box::new(OverlayTable::new(
                vec![
                    OverlayTableColumn::new("PATH", 170.0),
                    OverlayTableColumn::new("STATE", 150.0),
                    OverlayTableColumn::new("PAYLOAD", 240.0),
                    OverlayTableColumn::new("WINDOW POLICY", 210.0),
                ],
                vec![
                    vec![
                        OverlayTableCell::new("Parent -> Child", false),
                        OverlayTableCell::new(child_state.clone(), true),
                        OverlayTableCell::new(self.overlay_child_value.clone(), true),
                        OverlayTableCell::new("fixed OS size", true),
                    ],
                    vec![
                        OverlayTableCell::new("Confirm", false),
                        OverlayTableCell::new("DialogConfirm", true),
                        OverlayTableCell::new("value returns to parent", true),
                        OverlayTableCell::new("child closes", true),
                    ],
                    vec![
                        OverlayTableCell::new("Cancel / Escape", false),
                        OverlayTableCell::new("DialogCancel", true),
                        OverlayTableCell::new("no mutation", true),
                        OverlayTableCell::new("child closes", true),
                    ],
                ],
            )),
            None,
            z,
        );
        cx.tree.set_flex(window_demo_table, FlexParams::fixed(92.0));
        z += 1;

        z = add_overlay_section(
            cx,
            outer,
            z,
            "Routing matrix",
            "Each row is a surface contract: owner, input boundary, dismissal, and render path.",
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
        let routing_table = cx.tree.add_child(
            outer,
            Box::new(OverlayTable::new(
                vec![
                    OverlayTableColumn::new("SURFACE", 92.0),
                    OverlayTableColumn::new("OWNER", 150.0),
                    OverlayTableColumn::new("INPUT", 154.0),
                    OverlayTableColumn::new("DISMISSAL", 190.0),
                    OverlayTableColumn::new("RENDER", 150.0),
                ],
                vec![
                    vec![
                        OverlayTableCell::new("Dialog", false),
                        OverlayTableCell::new("ModalStack", true),
                        OverlayTableCell::new(dialog_input, true),
                        OverlayTableCell::new(dialog_dismissal, true),
                        OverlayTableCell::new("modal overlay", true),
                    ],
                    vec![
                        OverlayTableCell::new("Menu", false),
                        OverlayTableCell::new("ContextMenuScreen", true),
                        OverlayTableCell::new(menu_input, true),
                        OverlayTableCell::new("outside/Esc closes", true),
                        OverlayTableCell::new("overlay route", true),
                    ],
                    vec![
                        OverlayTableCell::new("Tooltip", false),
                        OverlayTableCell::new("TooltipManager", true),
                        OverlayTableCell::new("hover target", true),
                        OverlayTableCell::new("leave/timeout", true),
                        OverlayTableCell::new("paint overlay", true),
                    ],
                    vec![
                        OverlayTableCell::new("Toast", false),
                        OverlayTableCell::new("ToastManager", true),
                        OverlayTableCell::new("passive lane", true),
                        OverlayTableCell::new("timeout/action", true),
                        OverlayTableCell::new("toast lane", true),
                    ],
                ],
            )),
            None,
            z,
        );
        cx.tree.set_flex(routing_table, FlexParams::fixed(114.0));
        z += 1;

        z = add_overlay_section(
            cx,
            outer,
            z,
            "Subsystem ledger",
            "Runtime authorities and scene boundaries exposed as a compact ledger.",
        );
        let ledger_table = cx.tree.add_child(
            outer,
            Box::new(OverlayTable::new(
                vec![
                    OverlayTableColumn::new("AREA", 144.0),
                    OverlayTableColumn::new("AUTHORITY", 162.0),
                    OverlayTableColumn::new("STATE", 168.0),
                    OverlayTableColumn::new("NOTE", 270.0),
                ],
                vec![
                    vec![
                        OverlayTableCell::new("Surface scenes", false),
                        OverlayTableCell::new("SurfaceId", true),
                        OverlayTableCell::new("one scene each", true),
                        OverlayTableCell::new("projection pulled before render", true),
                    ],
                    vec![
                        OverlayTableCell::new("Multi-window", false),
                        OverlayTableCell::new("shared device", true),
                        OverlayTableCell::new(
                            if self.overlay_child_window_id.is_some() {
                                "child open"
                            } else {
                                "ready"
                            },
                            true,
                        ),
                        OverlayTableCell::new("App::run child window", true),
                    ],
                    vec![
                        OverlayTableCell::new("Signals", false),
                        OverlayTableCell::new("SignalStore/Bus", true),
                        OverlayTableCell::new("before scene", true),
                        OverlayTableCell::new("guarded against re-entry", true),
                    ],
                    vec![
                        OverlayTableCell::new("Toast lane", false),
                        OverlayTableCell::new("ToastManager", true),
                        OverlayTableCell::new(if toast_live { "active" } else { "idle" }, true),
                        OverlayTableCell::new("passive; never captures focus", true),
                    ],
                ],
            )),
            None,
            z,
        );
        cx.tree.set_flex(ledger_table, FlexParams::fixed(114.0));
        z += 1;

        cx.tree.add_child(
            outer,
            Box::new(Divider::horizontal().with_color(cx.app.theme.colors.borders.default)),
            None,
            z + 1,
        );
        let policy_strip =
            cx.tree
                .add_child(outer, Box::new(OverlayPolicyStrip::new()), None, z + 2);
        cx.tree.set_flex(policy_strip, FlexParams::fixed(58.0));
    }

    pub(super) fn paint_overlay_child_window_scene(
        &self,
        window: &ChildWindowSceneState,
        cx: &mut ChildWindowPaintContext<'_>,
    ) -> bool {
        if self.overlay_child_window_id != Some(window.window_id) {
            return false;
        }

        let scale = cx.scene.scale_factor();
        let bounds = window.bounds.snap_to_physical_pixels(scale);
        let frame = bounds.shrink(8.0).snap_to_physical_pixels(scale);
        let header_h = 28.0;
        let route_h = 24.0;
        let label_h = 13.0;
        let field_h = 28.0;
        let payload_h = 24.0;
        let footer_h = 34.0;

        child_rect(cx, bounds, cx.theme.colors.surfaces.base0, 0);
        child_rect(cx, frame, cx.theme.colors.surfaces.base0, 1);
        child_border(cx, frame, cx.theme.colors.borders.strong, 4);

        let header_rect = RectF::new(frame.x, frame.y, frame.width, header_h);
        child_rect(cx, header_rect, cx.theme.colors.surfaces.level1, 2);
        child_rect(
            cx,
            RectF::new(frame.x, header_rect.bottom() - 1.0, frame.width, 1.0),
            cx.theme.colors.borders.strong,
            5,
        );
        let title_run = cx.text_engine.shape("SHOWCASE CHILD WINDOW", 12.0);
        cx.text_engine.draw(
            &title_run,
            header_rect.x + 8.0,
            header_rect.y + (header_rect.height - title_run.height) * 0.5,
            cx.theme.colors.typography.primary,
            cx.scene,
        );

        let route_rect = RectF::new(
            frame.x + 8.0,
            header_rect.bottom() + 6.0,
            frame.width - 16.0,
            route_h,
        )
        .snap_to_physical_pixels(scale);
        child_rect(cx, route_rect, cx.theme.colors.surfaces.level1, 2);
        child_border(cx, route_rect, cx.theme.colors.borders.subtle, 4);
        let route_label = cx.text_engine.shape("ROUTE", 10.0);
        cx.text_engine.draw(
            &route_label,
            route_rect.x + 6.0,
            route_rect.y + (route_rect.height - route_label.height) * 0.5,
            cx.theme.colors.typography.muted,
            cx.scene,
        );
        let route_text = format!(
            "Parent {:?}  ->  Child {:?}",
            window.parent_window_id, window.window_id
        );
        let route_run = cx.text_engine.shape(&route_text, 11.0);
        cx.text_engine.draw(
            &route_run,
            route_rect.x + 64.0,
            route_rect.y + (route_rect.height - route_run.height) * 0.5,
            cx.theme.colors.typography.secondary,
            cx.scene,
        );

        let content_x = frame.x + 10.0;
        let content_w = frame.width - 20.0;
        let value_text = if window.edit_buffer.is_empty() {
            "<empty>"
        } else {
            &window.edit_buffer
        };

        let value_label_y = route_rect.bottom() + 8.0;
        let value_label = cx.text_engine.shape("CURRENT VALUE", 10.0);
        cx.text_engine.draw(
            &value_label,
            content_x,
            value_label_y,
            cx.theme.colors.typography.primary,
            cx.scene,
        );
        let field_rect = RectF::new(content_x, value_label_y + label_h, content_w, field_h)
            .snap_to_physical_pixels(scale);
        child_sculpted_rect(cx, field_rect, cx.theme.colors.surfaces.level1, false, 2);
        let field_clip = field_rect.shrink(4.0);
        cx.scene.begin_clip(field_clip, None);
        let value_run = cx.text_engine.shape(value_text, 13.0);
        cx.text_engine.draw(
            &value_run,
            field_rect.x + 8.0,
            field_rect.y + (field_rect.height - value_run.height) * 0.5,
            cx.theme.colors.typography.primary,
            cx.scene,
        );
        cx.scene.end_clip();

        let payload_label_y = field_rect.bottom() + 8.0;
        let payload_label = cx.text_engine.shape("SIGNAL PAYLOAD", 10.0);
        cx.text_engine.draw(
            &payload_label,
            content_x,
            payload_label_y,
            cx.theme.colors.typography.primary,
            cx.scene,
        );
        let payload_rect = RectF::new(content_x, payload_label_y + label_h, content_w, payload_h)
            .snap_to_physical_pixels(scale);
        child_sculpted_rect(cx, payload_rect, cx.theme.colors.surfaces.level1, false, 2);
        let payload_text = format!("DialogConfirm(value = \"{}\")", value_text);
        let payload_clip = payload_rect.shrink(4.0);
        cx.scene.begin_clip(payload_clip, None);
        let payload_run = cx.text_engine.shape(&payload_text, 11.0);
        cx.text_engine.draw(
            &payload_run,
            payload_rect.x + 8.0,
            payload_rect.y + (payload_rect.height - payload_run.height) * 0.5,
            cx.theme.colors.typography.secondary,
            cx.scene,
        );
        cx.scene.end_clip();

        let footer_rect = RectF::new(frame.x, frame.bottom() - footer_h, frame.width, footer_h)
            .snap_to_physical_pixels(scale);
        child_rect(cx, footer_rect, cx.theme.colors.surfaces.level1, 1);
        child_rect(
            cx,
            RectF::new(frame.x, footer_rect.y, frame.width, 1.0),
            cx.theme.colors.borders.strong,
            5,
        );
        let hint = "Edit locally; Confirm returns value.";
        let hint_run = cx.text_engine.shape(hint, 10.0);
        cx.text_engine.draw(
            &hint_run,
            footer_rect.x + 8.0,
            footer_rect.y + (footer_rect.height - hint_run.height) * 0.5,
            cx.theme.colors.typography.secondary,
            cx.scene,
        );

        let button_h = 24.0;
        let button_gap = 6.0;
        let cancel_w = 70.0;
        let confirm_w = 98.0;
        let buttons_y = footer_rect.y + (footer_rect.height - button_h) * 0.5;
        let confirm_rect = RectF::new(
            footer_rect.right() - 8.0 - confirm_w,
            buttons_y,
            confirm_w,
            button_h,
        )
        .snap_to_physical_pixels(scale);
        let cancel_rect = RectF::new(
            confirm_rect.x - button_gap - cancel_w,
            buttons_y,
            cancel_w,
            button_h,
        )
        .snap_to_physical_pixels(scale);
        cx.action_regions.push(ChildWindowActionRegion {
            action: ChildWindowAction::Cancel,
            rect: cancel_rect,
        });
        cx.action_regions.push(ChildWindowActionRegion {
            action: ChildWindowAction::Confirm,
            rect: confirm_rect,
        });
        let cancel_hovered = window.hovered_action == Some(ChildWindowAction::Cancel);
        let cancel_armed = window.armed_action == Some(ChildWindowAction::Cancel);
        let confirm_hovered = window.hovered_action == Some(ChildWindowAction::Confirm);
        let confirm_armed = window.armed_action == Some(ChildWindowAction::Confirm);
        let cancel_fill = if cancel_armed {
            cx.theme.colors.controls.background_pressed
        } else if cancel_hovered {
            cx.theme.colors.controls.background_hover
        } else {
            cx.theme.colors.controls.background
        };
        let confirm_fill = if confirm_armed {
            cx.theme.colors.accents.hover
        } else if confirm_hovered {
            cx.theme.colors.accents.hover
        } else {
            cx.theme.colors.accents.primary
        };

        child_sculpted_rect(cx, cancel_rect, cancel_fill, !cancel_armed, 3);
        if cancel_hovered {
            child_border(cx, cancel_rect, cx.theme.colors.controls.border_hover, 6);
        }
        child_sculpted_rect(cx, confirm_rect, confirm_fill, !confirm_armed, 3);
        if confirm_hovered {
            child_border(cx, confirm_rect, cx.theme.colors.borders.focus, 6);
        }

        let cancel_run = cx.text_engine.shape("Cancel", 11.0);
        cx.text_engine.draw(
            &cancel_run,
            cancel_rect.x + (cancel_rect.width - cancel_run.width) * 0.5,
            cancel_rect.y + (cancel_rect.height - cancel_run.height) * 0.5,
            cx.theme.colors.controls.text,
            cx.scene,
        );
        let confirm_run = cx.text_engine.shape("Confirm", 11.0);
        cx.text_engine.draw(
            &confirm_run,
            confirm_rect.x + (confirm_rect.width - confirm_run.width) * 0.5,
            confirm_rect.y + (confirm_rect.height - confirm_run.height) * 0.5,
            cx.theme.colors.typography.inverse,
            cx.scene,
        );

        true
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
                    520,
                    236,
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
