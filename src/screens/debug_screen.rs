// RFC-HAL-018 Stage 13: DebugScreen
//
// Second screen demonstrating navigation and incremental rebuild.
// Uses the same incremental rebuild pattern as MainScreen.

use crate::core::app::{Screen, ScreenCtx, ScreenFrameCtx};
use crate::core::event::{FusedInputEvent, KeyCode};
use crate::core::scene::Color;
use crate::core::widget::Widget;
use crate::utils::math::RectF;
use crate::widgets::label::Label;

/// DebugScreen: A secondary screen demonstrating navigation.
///
/// RFC-HAL-018 Stage 13: This screen demonstrates:
/// - Screen navigation (push/pop via ScreenCtx)
/// - Incremental rebuild pattern (same as MainScreen)
/// - Input handling for back navigation
pub struct DebugScreen {
    /// Placeholder widget owned by the screen to satisfy the build() return type.
    placeholder: Label,

    /// Internal rebuild flag for incremental rebuild.
    needs_rebuild: bool,

    /// Counter state incremented on each on_enter call.
    counter: u32,
}

impl DebugScreen {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new("DebugScreen"),
            needs_rebuild: true, // Initial build required
            counter: 0,
        }
    }
}

impl Default for DebugScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen for DebugScreen {
    fn build<'a>(&'a mut self, ctx: &mut ScreenFrameCtx<'a>) -> &'a mut dyn Widget {
        #[cfg(debug_assertions)]
        tracing::debug!("DebugScreen::build (counter={})", self.counter);

        // Title label - different color to distinguish from MainScreen
        let title_label = Box::new(
            Label::new("Debug Screen")
                .with_size(32.0)
                .with_color(Color::from_hex(0x00ff88)), // Green
        );
        let root_id = ctx.mount_child(title_label);

        // Subtitle label
        let subtitle_label = Box::new(
            Label::new("Demonstrating navigation and rebuild flags")
                .with_size(18.0)
                .with_color(Color::from_hex(0xffaa00)), // Orange
        );
        let subtitle_id = ctx.tree.add_child(root_id, subtitle_label, None, 1);

        // Info label with counter
        let info_text = format!("DebugScreen enter count: {}", self.counter);
        let info_label = Box::new(
            Label::new(&info_text)
                .with_size(14.0)
                .with_color(Color::WHITE),
        );
        let info_id = ctx.tree.add_child(root_id, info_label, None, 2);

        // Help label for navigation
        let help_label = Box::new(
            Label::new("Press Backspace or Esc to go back")
                .with_size(12.0)
                .with_color(Color::from_hex(0x888888)),
        );
        let help_id = ctx.tree.add_child(root_id, help_label, None, 3);

        // Position widgets - offset from MainScreen for visual distinction
        if let Some(root_node) = ctx.tree.node_mut(root_id) {
            root_node.rect = RectF::new(100.0, 150.0, 800.0, 400.0);
        }
        if let Some(node) = ctx.tree.node_mut(subtitle_id) {
            node.rect = RectF::new(0.0, 50.0, 800.0, 30.0);
        }
        if let Some(node) = ctx.tree.node_mut(info_id) {
            node.rect = RectF::new(0.0, 90.0, 800.0, 20.0);
        }
        if let Some(node) = ctx.tree.node_mut(help_id) {
            node.rect = RectF::new(0.0, 130.0, 800.0, 20.0);
        }

        &mut self.placeholder
    }

    fn on_enter(&mut self, _ctx: &mut ScreenCtx<'_>) {
        self.counter += 1;
        self.needs_rebuild = true;

        #[cfg(debug_assertions)]
        tracing::debug!("DebugScreen::on_enter (counter now {})", self.counter);
    }

    fn on_leave(&mut self, _ctx: &mut ScreenCtx<'_>) {
        #[cfg(debug_assertions)]
        tracing::debug!("DebugScreen::on_leave");
    }

    fn handle_input(&mut self, event: &FusedInputEvent, ctx: &mut ScreenCtx<'_>) -> bool {
        // Handle back navigation via Backspace or Escape
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            match key_code {
                KeyCode::Backspace | KeyCode::Escape => {
                    #[cfg(debug_assertions)]
                    tracing::debug!("DebugScreen: back navigation triggered");

                    ctx.nav_pop_screen();
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
