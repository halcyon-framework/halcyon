// SPEC-HAL-219: TabBar Control
// Pure navigation selector. Emits explicit selection intents.
// No content ownership, no layout authority, no routing.
//
// INV-A1: No content ownership.
// INV-A2: No layout authority.
// INV-B1: Single active tab.
// INV-B2: Explicit selection emission.
// INV-B3: No selection memory.
// INV-C1: Explicit activation only (pointer + keyboard).
// INV-C2: Keyboard parity.
// INV-C3: Re-selecting active tab is no-op.
// INV-D1: Tabs are visual labels.
// INV-D2: Geometry is self-contained.
// INV-D3: Overflow is explicit (clip).
// INV-E1: Disabled tab is inert.
// INV-E2: Disabled TabBar is absolute.
// INV-F1: Selection emission only.
// INV-F2: No form binding.
// INV-G1: Deterministic selection.
// INV-G2: No per-frame allocation.
// INV-G3: Invariant supremacy.

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_CONTENT, LAYER_FOCUS};
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::NodeId;
use crate::model::tab_bar::TabBarSink;
use crate::utils::id::WidgetInternalId;

/// Opaque tab identity for external coordination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u32);

pub struct TabBar {
    id: WidgetInternalId,
    /// External selection sink. Written on activation, read by caller.
    /// Widget retains zero knowledge of emitted values.
    sink: TabBarSink,
    /// Tab definitions: (id, label, enabled). Owned snapshot, replace-only.
    tabs: Vec<(TabId, String, bool)>,
    /// Externally provided active tab. TabBar does NOT own this.
    active_tab: Option<TabId>,
    /// Keyboard focus index within the tab list (roving focus).
    focus_index: usize,
    /// Widget focus state.
    focused: bool,
    /// Global disabled state. When true, all input is rejected.
    disabled: bool,
    /// Cached tab rects from layout (relative to widget origin).
    /// Recomputed only on layout, not per-frame.
    tab_rects: Vec<RectF>,
}

impl TabBar {
    pub fn new(sink: TabBarSink) -> Self {
        Self {
            id: WidgetInternalId::new(),
            sink,
            tabs: Vec::new(),
            active_tab: None,
            focus_index: 0,
            focused: false,
            disabled: false,
            tab_rects: Vec::new(),
        }
    }

    /// Replace tab definitions. Owned snapshot, replace-only.
    pub fn set_tabs(&mut self, tabs: &[(TabId, &str, bool)]) {
        self.tabs.clear();
        for &(id, label, enabled) in tabs {
            self.tabs.push((id, label.to_string(), enabled));
        }
        if !self.tabs.is_empty() && self.focus_index >= self.tabs.len() {
            self.focus_index = self.tabs.len() - 1;
        }
    }

    /// Set the externally-owned active tab.
    pub fn set_active_tab(&mut self, tab_id: Option<TabId>) {
        self.active_tab = tab_id;
    }

    /// Set global disabled state.
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    /// Attempt to activate the tab at the given index.
    /// Emits to external sink. Zero retention after write.
    /// No-op if: disabled, tab disabled, or already active (INV-C3).
    fn activate_tab(&mut self, index: usize) {
        if self.disabled {
            return;
        }
        if let Some((id, _, enabled)) = self.tabs.get(index) {
            if !enabled {
                return; // INV-E1: disabled tab is inert
            }
            if self.active_tab == Some(*id) {
                return; // INV-C3: re-selecting active tab is no-op
            }
            self.sink.set(Some(*id));
        }
    }

    /// Move focus_index by delta, skipping disabled tabs.
    /// Clamps at boundaries (does not wrap).
    fn move_focus(&mut self, delta: isize) {
        if self.tabs.is_empty() {
            return;
        }
        let len = self.tabs.len();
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
            if self.tabs[idx as usize].2 {
                break;
            }
        }
        self.focus_index = idx.clamp(0, (len - 1) as isize) as usize;
    }
}

impl WidgetDowncast for TabBar {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TabBar {
    fn layout(
        &mut self,
        cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let font_size = cx.theme.typography.font_size;
        let padding_x = cx.theme.geometry.button.padding_x;
        let height = cx.theme.geometry.button.height;

        self.tab_rects.clear();
        let mut cursor_x = 0.0f32;

        for (_, label, _) in &self.tabs {
            let run = cx.text_engine.shape(label, font_size);
            let tab_width = run.width + padding_x * 2.0;
            self.tab_rects
                .push(RectF::new(cursor_x, 0.0, tab_width, height));
            cursor_x += tab_width;
        }

        // INV-D2: Geometry is self-contained.
        // INV-D3: Overflow is explicit — clip policy.
        let width = if constraints.max_width.is_finite() {
            cursor_x.min(constraints.max_width)
        } else {
            cursor_x
        };

        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        if self.tabs.is_empty() {
            return;
        }

        let font_size = cx.theme.typography.font_size;
        let controls = &cx.theme.colors.controls;

        // INV-D3: Clip to widget bounds (overflow = clip).
        cx.scene.begin_clip(rect, None);

        for (i, ((id, label, enabled), tab_rect)) in
            self.tabs.iter().zip(self.tab_rects.iter()).enumerate()
        {
            let abs_rect = RectF::new(
                rect.x + tab_rect.x,
                rect.y + tab_rect.y,
                tab_rect.width,
                tab_rect.height,
            );

            // Background
            let is_active = self.active_tab == Some(*id);
            let bg = if is_active {
                controls.background_pressed
            } else {
                controls.background
            };
            cx.scene.push_rect(abs_rect, bg, LAYER_CONTENT, None);

            // Active indicator: 2px bar at bottom
            if is_active {
                let indicator_height = 2.0;
                let indicator_rect = RectF::new(
                    abs_rect.x,
                    abs_rect.y + abs_rect.height - indicator_height,
                    abs_rect.width,
                    indicator_height,
                );
                cx.scene.push_rect(
                    indicator_rect,
                    cx.theme.colors.borders.focus,
                    LAYER_CONTENT + 1,
                    None,
                );
            }

            // Text label
            let text_color = if !*enabled {
                cx.theme.colors.typography.muted
            } else {
                controls.text
            };
            let run = cx.text_engine.shape(label, font_size);
            let text_x = abs_rect.x + (abs_rect.width - run.width) * 0.5;
            let text_y = abs_rect.y + (abs_rect.height - run.height) * 0.5;
            cx.scene.push_text_with_backgrounds(
                &run,
                text_x,
                text_y,
                text_color,
                vec![],
                LAYER_CONTENT + 1,
                None,
            );

            // Focus ring on keyboard-focused tab
            if self.focused && i == self.focus_index {
                cx.scene.push_border_rect(
                    abs_rect,
                    cx.theme.colors.borders.focus,
                    1.5,
                    LAYER_FOCUS,
                    None,
                );
            }
        }

        cx.scene.end_clip();
    }

    fn handle_event(&mut self, _cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        // INV-E2: Disabled TabBar is absolute.
        if self.disabled {
            return false;
        }

        match event {
            Event::Pointer(pe) => {
                if pe.kind == PointerEventKind::Down && pe.button == Some(PointerButton::Primary) {
                    let (lx, ly) = pe.local_pos;
                    for (i, tab_rect) in self.tab_rects.iter().enumerate() {
                        if lx >= tab_rect.x
                            && lx < tab_rect.x + tab_rect.width
                            && ly >= tab_rect.y
                            && ly < tab_rect.y + tab_rect.height
                        {
                            self.focus_index = i;
                            self.activate_tab(i);
                            return true;
                        }
                    }
                }
                false
            }
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Left => {
                    self.move_focus(-1);
                    true
                }
                KeyCode::Right => {
                    self.move_focus(1);
                    true
                }
                KeyCode::Enter | KeyCode::Space => {
                    self.activate_tab(self.focus_index);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn focusable(&self) -> bool {
        !self.disabled
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
        // Initialize focus to active tab if possible
        if let Some(active) = self.active_tab {
            if let Some(idx) = self.tabs.iter().position(|(id, _, _)| *id == active) {
                self.focus_index = idx;
            }
        }
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
    }

    fn accepts_keyboard_activation(&self) -> bool {
        !self.disabled
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if self.disabled {
            return;
        }
        self.activate_tab(self.focus_index);
        cx.request_continuous_frames();
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn debug_type_name(&self) -> &'static str {
        "TabBar"
    }
}
