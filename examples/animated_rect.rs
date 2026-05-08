// Standalone test: a single custom widget that draws a "track" + "thumb" pair.
// Click to toggle t between 0.0 and 1.0. Verifies whether a push_rect with a
// changing x position visually updates outside Switch / scroll context.

use std::cell::Cell;

use halcyon::core::animation::{Animation, Easing, TransitionHandle};
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{
    Event, EventPhase, FusedInputEvent, KeyCode, PointerButton, PointerEventKind,
};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size, snap_to_physical};
use halcyon::core::paint::Color;
use halcyon::core::widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::utils::id::WidgetInternalId;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    println!("=== Animated Rect Test ===");
    println!("Click the rect — blue should jump from left half to right half.");
    println!("Press Escape to exit.");
    println!("==========================\n");

    let app = App::new(AppConfig::new("Animated Rect").with_size(400.0, 200.0));
    app.run(AnimatedRectScreen::new());
}

// ---------------------------------------------------------------------------
// AnimatedRect: minimal custom widget with a moveable rect.
// ---------------------------------------------------------------------------

struct AnimatedRect {
    id: WidgetInternalId,
    t: Cell<f32>,
    last_logged_t: Cell<f32>,
    toggle_anim: Cell<Option<TransitionHandle>>,
    on: Cell<bool>,
}

impl AnimatedRect {
    fn new() -> Self {
        Self {
            id: WidgetInternalId::new(),
            t: Cell::new(0.0),
            last_logged_t: Cell::new(-1.0),
            toggle_anim: Cell::new(None),
            on: Cell::new(false),
        }
    }
}

impl WidgetDowncast for AnimatedRect {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for AnimatedRect {
    fn layout(
        &mut self,
        _cx: &mut LayoutContext,
        _constraints: Constraints,
        _children: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(64.0, 24.0))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        {
            let _allow = halcyon::core::rect_authority::AllowPaintMutationGuard::enter();
            if let Some(handle) = self.toggle_anim.get() {
                if let Some(value) = cx.get_animation::<f32>(handle) {
                    self.t.set(value);
                } else {
                    self.toggle_anim.set(None);
                }
            }
        }

        let scale = cx.scale_factor;
        let t = self.t.get();

        // Track — full 64×24 white rect.
        let track_x = snap_to_physical(rect.x, scale);
        let track_y = snap_to_physical(rect.y, scale);
        let track_r = snap_to_physical(rect.x + 64.0, scale);
        let track_b = snap_to_physical(rect.y + 24.0, scale);
        let track_rect = RectF::new(track_x, track_y, track_r - track_x, track_b - track_y);
        cx.scene.push_rect(
            track_rect,
            Color::from_srgb(1.0, 1.0, 1.0, 1.0),
            2,
            cx.scene_key,
        );

        // Thumb — 32×24 blue rect at x = rect.x + 32 * t.
        let thumb_x_logical = rect.x + 32.0 * t;
        let thumb_x = snap_to_physical(thumb_x_logical, scale);
        let thumb_r = snap_to_physical(thumb_x_logical + 32.0, scale);
        let thumb_y = snap_to_physical(rect.y, scale);
        let thumb_b = snap_to_physical(rect.y + 24.0, scale);
        let thumb_rect = RectF::new(thumb_x, thumb_y, thumb_r - thumb_x, thumb_b - thumb_y);
        cx.scene.push_rect(
            thumb_rect,
            Color::from_srgb(0.2, 0.4, 0.9, 1.0),
            4,
            cx.scene_key,
        );

        if (t - self.last_logged_t.get()).abs() > 0.01 {
            eprintln!(
                "[ANIMRECT] t={:.2} thumb_x={:.1} (rect.x={:.1})",
                t, thumb_x_logical, rect.x
            );
            self.last_logged_t.set(t);
        }
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        if phase != EventPhase::Target {
            return false;
        }
        match event {
            Event::Pointer(pe) => match pe.kind {
                PointerEventKind::Down if pe.button == Some(PointerButton::Primary) => {
                    cx.request_focus();
                    true
                }
                PointerEventKind::Up if pe.button == Some(PointerButton::Primary) => {
                    let new_on = !self.on.get();
                    self.on.set(new_on);
                    let target = if new_on { 1.0 } else { 0.0 };
                    let from = self.t.get();
                    let anim = Animation {
                        from,
                        to: target,
                        duration: 0.30,
                        easing: Easing::EaseOut,
                    };
                    if let Some(handle) = cx.start_animation(anim) {
                        self.toggle_anim.set(Some(handle));
                        eprintln!(
                            "[ANIMRECT] animation STARTED from={:.2} to={:.2}",
                            from, target
                        );
                    } else {
                        self.t.set(target);
                        self.toggle_anim.set(None);
                        eprintln!(
                            "[ANIMRECT] animation FAILED (None) — snapped to {:.2}",
                            target
                        );
                    }
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn focusable(&self) -> bool {
        true
    }
}

// ---------------------------------------------------------------------------
// Screen: minimal — mount one AnimatedRect and a hint Label.
// ---------------------------------------------------------------------------

struct AnimatedRectScreen {
    needs_rebuild: bool,
    placeholder: Label,
}

impl AnimatedRectScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
        }
    }
}

impl Screen for AnimatedRectScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let root = cx.mount_child(Box::new(Flex::column().with_spacing(16.0)));
        cx.tree
            .add_child(root, Box::new(FixedSpacer::vertical(40.0)), None, 0);
        cx.tree
            .add_child(root, Box::new(AnimatedRect::new()), None, 1);
        cx.tree.add_child(
            root,
            Box::new(Label::new(
                "Click the rect — blue should move. Escape to exit.",
            )),
            None,
            2,
        );
        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if matches!(key_code, KeyCode::Escape) {
                cx.request_exit();
                return true;
            }
        }
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
