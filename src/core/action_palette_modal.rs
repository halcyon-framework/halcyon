//! Modal input and mounted child ownership for the action palette chooser.
//!
//! Under SPEC-HAL-020B/D, [`ActionPaletteModal`] displays the AppRoot's immutable
//! managed action projection in a real [`ActionPalette`] child. The modal edits
//! that child, qualifies pointer releases against the same row and activation,
//! then requests modal closure before queueing the chosen token.
//!
//! Contextual revalidation, continuation and business execution remain with the
//! action runtime. OverlayRoot retains Escape and dismissal policy; cached child
//! bounds supply modal point coverage.

use std::{cell::Cell, rc::Rc};

use crate::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        event::{FusedInputEvent, KeyCode, PointerButton, PointerId},
        layout::{Constraints, LayoutResult},
        math::{Point, RectF, Size},
        overlay_root::DismissPolicy,
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    runtime::actions::ActionActivationToken,
    utils::id::WidgetInternalId,
    widgets::ActionPalette,
};

// One modal root owns the dim layer and positions its real palette child.
struct PaletteLayer {
    id:           WidgetInternalId,
    palette_rect: Rc<Cell<RectF>>,
}

impl WidgetDowncast for PaletteLayer {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for PaletteLayer {
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, children: &[NodeId]) -> LayoutResult {
        let size = Size::new(constraints.max_width, constraints.max_height);

        if let [child] = children {
            let palette = cx.layout_child(*child, Constraints::loose(size));
            let bounds = RectF::new((size.width - palette.width) * 0.5, (size.height - palette.height) * 0.5, palette.width, palette.height);
            cx.set_child_rect(*child, bounds);
            self.palette_rect.set(bounds);
        }

        LayoutResult::fit(size)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene.push_rect(rect, Color::from_srgb(0.0, 0.0, 0.0, 0.67), 0, None);
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
}

// A release must revalidate this same pointer, row and activation as Enabled.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ArmedRow {
    index:      usize,
    activation: ActionActivationToken,
    pointer:    PointerId,
}

/// Modal chooser for the current AppRoot action projection.
///
/// Owns query/navigation input and an Enabled-row pointer arm. The widget tree
/// retains the mounted [`ActionPalette`] child; the modal stores its node and
/// shared cached bounds for hit testing and modal coverage. Its layer centres
/// the measured child and paints the dim surface. Accepting a choice requests
/// closure before queueing its exact activation token, without claiming that
/// domain work has completed.
pub struct ActionPaletteModal {
    needs_rebuild:     bool,
    palette_node:      Option<NodeId>,
    palette_rect:      Rc<Cell<RectF>>,
    armed:             Option<ArmedRow>,
    build_placeholder: crate::widgets::label::Label,
}

impl ActionPaletteModal {
    /// Creates an unmounted chooser with a pending rebuild and no armed row.
    ///
    /// Cached child bounds start at zero. The empty Label is only the Screen build
    /// placeholder; [`build`](Screen::build) mounts the actual palette child.
    pub fn new() -> Self {
        Self {
            needs_rebuild:     true,
            palette_node:      None,
            palette_rect:      Rc::new(Cell::new(RectF::zero())),
            armed:             None,
            build_placeholder: crate::widgets::label::Label::new(""),
        }
    }

    // Queue only after requesting close; business execution is external.
    fn accept(cx: &mut ScreenContext<'_>, activation: ActionActivationToken) {
        cx.nav_close_modal();
        cx.app.queue_action_activation(activation);
    }
}

impl Default for ActionPaletteModal {
    /// Creates the same unmounted, rebuild-pending chooser as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl Screen for ActionPaletteModal {
    /// Identifies this Screen to the action chooser lifecycle without exposing a
    /// second action provider or execution path.
    fn is_action_palette(&self) -> bool {
        true
    }

    /// Mounts the viewport dim layer and its real, measured [`ActionPalette`] child.
    ///
    /// Copies the current AppRoot projection into that child and records its node.
    /// The layer centres it during Layout; the returned empty Label is only the build
    /// placeholder, not the chooser's content.
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let layer = cx.mount_child(Box::new(PaletteLayer {
            id:           WidgetInternalId::new(),
            palette_rect: Rc::clone(&self.palette_rect),
        }));

        let mut palette = ActionPalette::new();
        palette.set_action_projections(&cx.app.action_palette_projection);
        self.palette_node = Some(cx.tree.add_child(layer, Box::new(palette), None, 0));

        &mut self.build_placeholder
    }

    /// Requests reconstruction on entry and clears any previously armed row.
    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        self.needs_rebuild = true;
        self.armed = None;
    }

    /// Handles chooser input after finding the mounted palette and refreshing its
    /// managed projection.
    ///
    /// Down selects a hit row and arms it only when Enabled. Moving off that row
    /// retires the arm; Up takes the arm and requires the same pointer, row and current
    /// Enabled activation. Touch cancellation clears it. Scroll and KeyDown clear the
    /// arm before bounded navigation; text input filters control characters before
    /// insertion and search. Nonrepeated Enter chooses only an Enabled selection.
    /// Escape and otherwise unhandled keys return `false` for the overlay owner.
    ///
    /// Changes mark only the existing palette node for Paint. A chosen token requests
    /// modal closure before it is queued for external action revalidation and execution.
    /// Returns `false` when the mounted child is unavailable or the event is not handled.
    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        // Input requires the current mount, tree and concrete child.
        let Some(node) = self.palette_node else { return false };
        let Some(tree) = cx.tree.as_deref_mut() else { return false };
        let Some(palette) = tree.node_mut(node).and_then(|n| n.widget.as_any_mut().downcast_mut::<ActionPalette>()) else {
            return false;
        };

        let bounds = self.palette_rect.get();
        let mut dirty = palette.set_action_projections(&cx.app.action_palette_projection);
        let mut chosen = None;

        let mut pointer_down = |point: Point, pointer: PointerId| {
            self.armed = None;

            if let Some(index) = palette.hit_row(point, bounds) {
                palette.set_selected(index);
                if let Some((index, activation, true)) = palette.selected_row() {
                    self.armed = Some(ArmedRow { index, activation, pointer });
                }
                dirty = true;
            }
        };

        match event {
            FusedInputEvent::PointerDown {
                pos,
                button: PointerButton::Primary,
                ..
            } if bounds.contains(*pos) => pointer_down(*pos, PointerId::MOUSE),
            FusedInputEvent::TouchDown { pos, pointer_id, .. } if bounds.contains(*pos) => pointer_down(*pos, *pointer_id),
            FusedInputEvent::PointerMove { pos, .. } | FusedInputEvent::TouchMove { pos, .. } => {
                if self.armed.is_some_and(|armed| palette.hit_row(*pos, bounds) != Some(armed.index)) {
                    self.armed = None;
                }
            }
            FusedInputEvent::PointerUp {
                pos,
                button: PointerButton::Primary,
                ..
            } => {
                // Taking the arm prevents reuse after any mouse release.
                if let Some(armed) = self.armed.take()
                    && armed.pointer == PointerId::MOUSE
                    && palette.hit_row(*pos, bounds) == Some(armed.index)
                    && palette.selected_row() == Some((armed.index, armed.activation, true))
                {
                    chosen = Some(armed.activation);
                }
            }
            FusedInputEvent::TouchUp { pos, pointer_id, .. } => {
                // Requalify both the touch identity and the current row token.
                if let Some(armed) = self.armed.take()
                    && armed.pointer == *pointer_id
                    && palette.hit_row(*pos, bounds) == Some(armed.index)
                    && palette.selected_row() == Some((armed.index, armed.activation, true))
                {
                    chosen = Some(armed.activation);
                }
            }
            FusedInputEvent::TouchCancel { .. } => self.armed = None,
            FusedInputEvent::Scroll { delta, .. } => {
                self.armed = None;
                if delta.1 < 0.0 {
                    palette.on_move_up();
                } else if delta.1 > 0.0 {
                    palette.on_move_down();
                }
                dirty = true;
            }
            FusedInputEvent::TextInput { text, .. } => {
                self.armed = None;

                for ch in text.chars().filter(|ch| !ch.is_control()) {
                    palette.on_text_input(ch);
                }

                palette.search_projections();
                dirty = true;
            }
            FusedInputEvent::KeyDown { key_code, repeat, .. } => {
                self.armed = None;

                match key_code {
                    // Escape remains with OverlayRoot.
                    KeyCode::Enter => {
                        if !repeat && let Some((_, activation, true)) = palette.selected_row() {
                            chosen = Some(activation);
                        }
                    }
                    KeyCode::Up => palette.on_move_up(),
                    KeyCode::Down => palette.on_move_down(),
                    KeyCode::Left => palette.on_move_left(),
                    KeyCode::Right => palette.on_move_right(),
                    KeyCode::Backspace => palette.on_backspace(),
                    KeyCode::Delete => palette.on_delete(),
                    _ => return false,
                }

                palette.search_projections();
                dirty = true;
            }
            _ => return false,
        }

        if dirty {
            tree.mark_paint_dirty(node);
        }

        if let Some(activation) = chosen {
            Self::accept(cx, activation);
        }

        true
    }

    /// Refreshes the mounted child's managed projection and marks Paint on change.
    ///
    /// Does not execute the selected action or request Layout or reconstruction. If
    /// the tree or concrete palette child is unavailable, no refresh is applied.
    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(node) = self.palette_node else { return };
        let Some(tree) = cx.tree.as_deref_mut() else { return };

        let changed = tree
            .node_mut(node)
            .and_then(|n| n.widget.as_any_mut().downcast_mut::<ActionPalette>())
            .is_some_and(|palette| palette.set_action_projections(&cx.app.action_palette_projection));

        if changed {
            tree.mark_paint_dirty(node);
        }
    }

    /// Supplies [`DismissPolicy::popup_default`] to the overlay dismissal owner.
    fn dismiss_policy(&self) -> DismissPolicy {
        DismissPolicy::popup_default()
    }

    /// Tests `point` against the palette child's last cached Layout rectangle.
    ///
    /// The dim layer covers the viewport visually; this coverage query uses only the
    /// palette bounds for modal hit shielding and dismissal.
    fn covers_point(&self, point: Point) -> bool {
        self.palette_rect.get().contains(point)
    }

    /// Sets the retained rebuild request for the framework's next construction decision.
    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    /// Returns and clears the retained rebuild request.
    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
