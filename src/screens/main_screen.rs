// RFC-HAL-018 Stage 11: MainScreen
//
// The first real Screen implementation that wraps the legacy root view.
// This screen reproduces the demo UI that was previously built directly
// in the builder closure passed to run_ui_loop.

use crate::core::app::{Screen, ScreenCtx, ScreenFrameCtx};
use crate::core::scene::Color;
use crate::core::widget::Widget;
use crate::utils::math::RectF;
use crate::widgets::label::Label;

/// MainScreen: The primary application screen.
///
/// RFC-HAL-018 Stage 11: This screen wraps the legacy demo UI that was
/// previously constructed directly in the builder closure. It demonstrates
/// the Screen-based architecture where:
/// - Screen owns widget state/configuration
/// - build() mounts widgets to the tree via ScreenFrameCtx
/// - Lifecycle methods (on_enter/on_leave) are called appropriately
pub struct MainScreen {
    /// Placeholder widget owned by the screen to satisfy the build() return type.
    /// The actual UI widgets are created fresh each frame and mounted to the tree.
    placeholder: Label,
}

impl MainScreen {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new("MainScreen"),
        }
    }
}

impl Default for MainScreen {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen for MainScreen {
    fn build<'a>(&'a mut self, ctx: &mut ScreenFrameCtx<'a>) -> &'a mut dyn Widget {
        // RFC-HAL-018 Stage 11: Reproduce the legacy demo UI.
        // Create the same widget structure that was in the builder closure.

        // Title label (root content widget for this screen)
        let title_label = Box::new(
            Label::new("Halcyon UI Framework")
                .with_size(32.0)
                .with_color(Color::from_hex(0x5bc0ff)),
        );
        let root_id = ctx.mount_child(title_label);

        // Subtitle label (child of root)
        let subtitle_label = Box::new(
            Label::new("RFC-045: Triple-Buffer Scene Streaming")
                .with_size(18.0)
                .with_color(Color::from_hex(0xff4d4f)),
        );
        let subtitle_id = ctx.tree.add_child(root_id, subtitle_label, None, 1);

        // Info label (child of root)
        let info_label = Box::new(
            Label::new("UI thread separated from platform thread")
                .with_size(14.0)
                .with_color(Color::WHITE),
        );
        let info_id = ctx.tree.add_child(root_id, info_label, None, 2);

        // Position widgets for visual demo (same positions as legacy builder)
        if let Some(root_node) = ctx.tree.node_mut(root_id) {
            root_node.rect = RectF::new(100.0, 100.0, 800.0, 400.0);
        }
        if let Some(node) = ctx.tree.node_mut(subtitle_id) {
            node.rect = RectF::new(0.0, 50.0, 800.0, 30.0);
        }
        if let Some(node) = ctx.tree.node_mut(info_id) {
            node.rect = RectF::new(0.0, 90.0, 800.0, 20.0);
        }

        // Return reference to placeholder widget (return value currently unused by AppRoot)
        &mut self.placeholder
    }

    fn on_enter(&mut self, _ctx: &mut ScreenCtx<'_>) {
        tracing::debug!("MainScreen::on_enter");
    }

    fn on_leave(&mut self, _ctx: &mut ScreenCtx<'_>) {
        tracing::debug!("MainScreen::on_leave");
    }
}
