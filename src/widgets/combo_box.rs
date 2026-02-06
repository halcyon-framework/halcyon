//! RFC-HAL-201: ComboBox Widget (Resolver-Driven, Zero Semantics)
//!
//! A resolver-driven selection control that uses `paint_overlay` + `OverlayHitRegion`
//! for its popup. All matching, filtering, ranking, and commit policy logic lives
//! in the `SelectionResolver` (via `ResolverHandle`), never in this widget.
//!
//! Presentation snapshot (RFC-HAL-188A): owned, inert, replace-only, authority-free
//! option data. The widget stores `Vec<(OptionId, String)>` and never interprets labels.

use crate::core::event::{Event, EventPhase, KeyCode, PointerButton, PointerEventKind};
use crate::core::layout::{Constraints, LayoutResult};
use crate::core::math::{RectF, Size};
use crate::core::paint::{LAYER_CONTENT, LAYER_FOCUS, LAYER_OVERLAY, RoundedCorners};
use crate::core::scene_identity::SceneNodeKey;
use crate::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use crate::core::widget_tree::{NodeId, OverlayHitRegion};
use crate::model::selection_resolver::{
    CommitSource, CommittedValue, OptionEntry, OptionId, ResolverDecision, ResolverHandle,
    ResolverInput,
};
use crate::utils::id::TreeWidgetId;
use crate::utils::id::WidgetInternalId;

// INV-COMBOBOX-GEO-1: Geometry constants, unmapped (no theme tokens in this task).
const CONTROL_HEIGHT: f32 = 30.0;
const ROW_HEIGHT: f32 = 24.0;
const MAX_POPUP_HEIGHT: f32 = 200.0;
const TEXT_PADDING: f32 = 6.0;
const FONT_SIZE: f32 = 14.0;
const BORDER_RADIUS: f32 = 4.0;

/// Which zone of the popup had focus when commit was triggered.
/// Drives `CommitSource` from the event path, NOT from state inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PopupFocusZone {
    TextInput,
    OptionList,
}

/// RFC-HAL-201: ComboBox widget.
///
/// Resolver-driven, zero-semantics interaction shell. The widget handles
/// input routing, popup display, and overlay hit regions. All commit
/// decisions are delegated to the `ResolverHandle`.
pub struct ComboBox {
    id: WidgetInternalId,
    // Presentation snapshot (RFC-HAL-188A: owned, inert, replace-only)
    options: Vec<(OptionId, String)>,
    // Resolver (opaque, widget calls resolve() only)
    resolver: ResolverHandle,
    // Control-surface state
    input_text: String,
    // Popup-transient state
    highlighted_id: Option<OptionId>,
    popup_open: bool,
    // Focus zone: drives CommitSource from event path, NOT from state inspection
    focus_zone: PopupFocusZone,
    // Widget state
    focused: bool,
    // Latched commit output (one-shot retrieval by parent)
    committed_latch: Option<CommittedValue>,
}

impl ComboBox {
    pub fn new(resolver: ResolverHandle) -> Self {
        Self {
            id: WidgetInternalId::new(),
            options: Vec::new(),
            resolver,
            input_text: String::new(),
            highlighted_id: None,
            popup_open: false,
            focus_zone: PopupFocusZone::TextInput,
            focused: false,
            committed_latch: None,
        }
    }

    /// Replace-only snapshot update (RFC-HAL-188A §4.2).
    /// Clears and rebuilds owned snapshot from borrowed input.
    pub fn set_options(&mut self, options: &[(OptionId, &str)]) {
        self.options.clear();
        self.options
            .extend(options.iter().map(|(id, label)| (*id, label.to_string())));
    }

    pub fn input_text(&self) -> &str {
        &self.input_text
    }

    pub fn set_input_text(&mut self, s: impl Into<String>) {
        self.input_text = s.into();
    }

    /// One-shot retrieval: returns and clears latch.
    pub fn take_committed(&mut self) -> Option<CommittedValue> {
        self.committed_latch.take()
    }

    /// Single auditable commit function. Called only on explicit user action.
    fn attempt_commit(&mut self, source: CommitSource) {
        let entries: Vec<OptionEntry<'_>> = self
            .options
            .iter()
            .map(|(id, label)| OptionEntry {
                id: *id,
                label: label.as_str(),
            })
            .collect();

        let input = ResolverInput {
            input_text: if self.input_text.is_empty() {
                None
            } else {
                Some(&self.input_text)
            },
            highlighted_id: self.highlighted_id,
            commit_source: source,
            options: &entries,
        };

        match self.resolver.resolve(&input) {
            ResolverDecision::Commit(value) => {
                self.committed_latch = Some(value);
                self.popup_open = false;
                self.highlighted_id = None;
            }
            ResolverDecision::Reject(_) => {
                // No fallback. No retry. No state mutation.
            }
        }
    }

    /// RFC-HAL-201 §6.2: Close without commit.
    /// Triggered by: Escape (when open), blur/focus-loss.
    fn close_without_commit(&mut self) {
        self.popup_open = false;
        self.highlighted_id = None; // popup-transient, cleared
        // input_text PRESERVED (control-surface state, not popup-transient)
    }

    /// Move highlight to next option in list.
    fn highlight_next(&mut self) {
        if self.options.is_empty() {
            return;
        }
        match self.highlighted_id {
            None => {
                self.highlighted_id = Some(self.options[0].0);
            }
            Some(current) => {
                if let Some(idx) = self.options.iter().position(|(id, _)| *id == current) {
                    let next = (idx + 1).min(self.options.len() - 1);
                    self.highlighted_id = Some(self.options[next].0);
                } else {
                    self.highlighted_id = Some(self.options[0].0);
                }
            }
        }
    }

    /// Move highlight to previous option in list.
    fn highlight_prev(&mut self) {
        if self.options.is_empty() {
            return;
        }
        match self.highlighted_id {
            None => {
                self.highlighted_id = Some(self.options[self.options.len() - 1].0);
            }
            Some(current) => {
                if let Some(idx) = self.options.iter().position(|(id, _)| *id == current) {
                    let prev = idx.saturating_sub(1);
                    self.highlighted_id = Some(self.options[prev].0);
                } else {
                    self.highlighted_id = Some(self.options[self.options.len() - 1].0);
                }
            }
        }
    }
}

impl WidgetDowncast for ComboBox {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ComboBox {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        let width = constraints.max_width;
        let height = CONTROL_HEIGHT.clamp(constraints.min_height, constraints.max_height);
        LayoutResult::fit(Size::new(width, height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let key = SceneNodeKey::from(self.id.0);
        cx.with_scene_key(key, |cx| {
            // Background
            cx.scene.push_rounded_rect(
                rect,
                cx.theme.colors.surfaces.content,
                RoundedCorners::uniform(BORDER_RADIUS),
                LAYER_CONTENT,
                cx.scene_key,
            );

            // Border
            let border_color = if self.focused {
                cx.theme.colors.borders.focus
            } else {
                cx.theme.colors.borders.default
            };
            cx.scene.push_border_rounded_rect(
                rect,
                border_color,
                1.0,
                RoundedCorners::uniform(BORDER_RADIUS),
                LAYER_CONTENT,
                None,
            );

            // Input text (or placeholder)
            let display_text = if self.input_text.is_empty() {
                ""
            } else {
                &self.input_text
            };
            if !display_text.is_empty() {
                let run = cx.text_engine.shape(display_text, FONT_SIZE);
                let text_y = rect.y + (rect.height - run.height) / 2.0;
                let text_color = cx.theme.colors.typography.primary;
                cx.text_engine
                    .draw(&run, rect.x + TEXT_PADDING, text_y, text_color, cx.scene);
            }

            // Focus ring
            if self.focused {
                cx.scene.push_border_rounded_rect(
                    rect,
                    cx.theme.colors.borders.focus,
                    1.5,
                    RoundedCorners::uniform(BORDER_RADIUS),
                    LAYER_FOCUS,
                    None,
                );
            }
        });
    }

    fn paint_overlay(&self, cx: &mut PaintContext, rect: RectF, tree_widget_id: TreeWidgetId) {
        if !self.popup_open {
            return;
        }

        let popup_height = (self.options.len() as f32 * ROW_HEIGHT).min(MAX_POPUP_HEIGHT);
        let popup_rect = RectF {
            x: rect.x,
            y: rect.y + rect.height,
            width: rect.width,
            height: popup_height,
        };

        // Register overlay hit region so clicks inside popup route to this widget
        cx.register_overlay_hit_region(OverlayHitRegion {
            abs_rect: popup_rect,
            owner_abs_rect: rect,
            widget_id: tree_widget_id,
        });

        // Popup background
        cx.scene.push_rounded_rect(
            popup_rect,
            cx.theme.colors.surfaces.content,
            RoundedCorners::uniform(BORDER_RADIUS),
            LAYER_OVERLAY,
            None,
        );

        // Popup border
        cx.scene.push_border_rounded_rect(
            popup_rect,
            cx.theme.colors.borders.default,
            1.0,
            RoundedCorners::uniform(BORDER_RADIUS),
            LAYER_OVERLAY,
            None,
        );

        // Option rows
        for (i, (id, label)) in self.options.iter().enumerate() {
            let row_y = popup_rect.y + i as f32 * ROW_HEIGHT;
            if row_y + ROW_HEIGHT > popup_rect.y + popup_rect.height {
                break;
            }

            let row_rect = RectF {
                x: popup_rect.x,
                y: row_y,
                width: popup_rect.width,
                height: ROW_HEIGHT,
            };

            // Highlighted row background
            if self.highlighted_id == Some(*id) {
                cx.scene.push_rect(
                    row_rect,
                    cx.theme.colors.surfaces.level2,
                    LAYER_OVERLAY,
                    None,
                );
            }

            // Row label text
            let run = cx.text_engine.shape(label, FONT_SIZE);
            let text_y = row_y + (ROW_HEIGHT - run.height) / 2.0;
            let text_color = cx.theme.colors.typography.primary;
            cx.text_engine.draw(
                &run,
                popup_rect.x + TEXT_PADDING,
                text_y,
                text_color,
                cx.scene,
            );
        }
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }

        match event {
            Event::Key(ke) if ke.is_down => match ke.key_code {
                KeyCode::Enter => {
                    if !self.popup_open {
                        // Control surface focused + popup closed → open popup
                        self.popup_open = true;
                        true
                    } else {
                        // Popup open: commit source from focus_zone
                        let source = match self.focus_zone {
                            PopupFocusZone::TextInput => CommitSource::InputConfirm,
                            PopupFocusZone::OptionList => CommitSource::Selection,
                        };
                        self.attempt_commit(source);
                        true
                    }
                }
                KeyCode::Space => {
                    if !self.popup_open {
                        self.popup_open = true;
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Escape => {
                    if self.popup_open {
                        self.close_without_commit();
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Down => {
                    if !self.popup_open {
                        self.popup_open = true;
                        true
                    } else {
                        self.highlight_next();
                        self.focus_zone = PopupFocusZone::OptionList;
                        true
                    }
                }
                KeyCode::Up => {
                    if self.popup_open {
                        self.highlight_prev();
                        self.focus_zone = PopupFocusZone::OptionList;
                        true
                    } else {
                        false
                    }
                }
                KeyCode::Backspace => {
                    if self.popup_open && !self.input_text.is_empty() {
                        self.input_text.pop();
                        self.focus_zone = PopupFocusZone::TextInput;
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            },
            Event::Text(text_event) => {
                if !self.focused {
                    return false;
                }
                self.input_text.push_str(&text_event.text);
                if !self.popup_open {
                    self.popup_open = true;
                }
                self.focus_zone = PopupFocusZone::TextInput;
                true
            }
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down => {
                    if pe.button != Some(PointerButton::Primary) {
                        return false;
                    }
                    let (_, local_y) = pe.local_pos;
                    if local_y < CONTROL_HEIGHT {
                        // Click on control surface
                        if !self.popup_open {
                            self.popup_open = true;
                            cx.request_focus();
                            true
                        } else {
                            false
                        }
                    } else if self.popup_open {
                        // Click in popup area — determine row
                        let row_index = ((local_y - CONTROL_HEIGHT) / ROW_HEIGHT) as usize;
                        if row_index < self.options.len() {
                            self.highlighted_id = Some(self.options[row_index].0);
                            // Pointer click on row: always CommitSource::Selection (event path)
                            self.attempt_commit(CommitSource::Selection);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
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
        true
    }

    fn accepts_keyboard_activation(&self) -> bool {
        true
    }

    fn on_keyboard_activate(&mut self, _cx: &mut EventContext) {
        if !self.popup_open {
            self.popup_open = true;
        }
    }

    fn on_focus(&mut self, _cx: &mut EventContext) {
        self.focused = true;
    }

    fn on_blur(&mut self, _cx: &mut EventContext) {
        self.focused = false;
        if self.popup_open {
            self.close_without_commit();
        }
    }

    fn debug_type_name(&self) -> &'static str {
        "ComboBox"
    }
}
