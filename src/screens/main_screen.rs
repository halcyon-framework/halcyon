// RFC-HAL-018 Stage 11: MainScreen
// RFC-HAL-018 Stage 12B: Incremental Rebuild Integration
// RFC-HAL-018 Stage 13: Navigation Hub
//
// The first real Screen implementation that wraps the legacy root view.
// This screen reproduces the demo UI that was previously built directly
// in the builder closure passed to run_ui_loop.
//
// Stage 12B: Demonstrates stateful screen with incremental rebuild:
// - Tracks internal needs_rebuild flag
// - Counter state that changes over frames (incremented on_enter)
// - Debug visibility into rebuild behavior
//
// Stage 13: Navigation hub that can:
// - Push DebugScreen (D key)
// - Open SimpleModal (M key)

use crate::core::app::{Screen, ScreenCtx, ScreenFrameCtx};
use crate::core::event::{FusedInputEvent, KeyCode};
use crate::core::scene::Color;
use crate::core::widget::Widget;
use crate::screens::{DebugScreen, SimpleModal};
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
///
/// RFC-HAL-018 Stage 12B: Demonstrates incremental rebuild pattern:
/// - Internal `needs_rebuild` flag controls when build() is called
/// - `counter` state shows visible state changes
/// - Implements mark_rebuild() and take_rebuild_flag()
pub struct MainScreen {
    /// Placeholder widget owned by the screen to satisfy the build() return type.
    /// The actual UI widgets are created fresh each frame and mounted to the tree.
    placeholder: Label,

    /// Stage 12B: Internal rebuild flag for incremental rebuild.
    /// When true, build() will be called; when false, build() is skipped.
    needs_rebuild: bool,

    /// Stage 12B: Counter state to demonstrate stateful screens.
    /// Incremented on each on_enter call.
    counter: u32,
}

impl MainScreen {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new("MainScreen"),
            needs_rebuild: true, // Initial build required
            counter: 0,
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

        #[cfg(debug_assertions)]
        tracing::debug!("MainScreen::build (counter={})", self.counter);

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

        // Info label (child of root) - Stage 12B: Show counter to demonstrate state
        let info_text = format!(
            "UI thread separated from platform thread (enter count: {})",
            self.counter
        );
        let info_label = Box::new(
            Label::new(&info_text)
                .with_size(14.0)
                .with_color(Color::WHITE),
        );
        let info_id = ctx.tree.add_child(root_id, info_label, None, 2);

        // Stage 13: Help label showing navigation keybindings
        let help_label = Box::new(
            Label::new("Press D for DebugScreen, M for Modal")
                .with_size(12.0)
                .with_color(Color::from_hex(0x888888)),
        );
        let help_id = ctx.tree.add_child(root_id, help_label, None, 3);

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
        if let Some(node) = ctx.tree.node_mut(help_id) {
            node.rect = RectF::new(0.0, 120.0, 800.0, 20.0);
        }

        // Return reference to placeholder widget (return value currently unused by AppRoot)
        &mut self.placeholder
    }

    fn on_enter(&mut self, _ctx: &mut ScreenCtx<'_>) {
        // Stage 12B: Increment counter and mark for rebuild on entry
        self.counter += 1;
        self.needs_rebuild = true;

        #[cfg(debug_assertions)]
        tracing::debug!("MainScreen::on_enter (counter now {})", self.counter);
    }

    fn on_leave(&mut self, _ctx: &mut ScreenCtx<'_>) {
        #[cfg(debug_assertions)]
        tracing::debug!("MainScreen::on_leave");
    }

    fn handle_input(&mut self, event: &FusedInputEvent, ctx: &mut ScreenCtx<'_>) -> bool {
        // Stage 13: Navigation handling
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            match key_code {
                // D key -> Push DebugScreen
                KeyCode::Character('d') | KeyCode::Character('D') => {
                    #[cfg(debug_assertions)]
                    tracing::debug!("MainScreen: pushing DebugScreen");

                    ctx.nav_push_screen(Box::new(DebugScreen::new()));
                    return true;
                }
                // M key -> Open SimpleModal
                KeyCode::Character('m') | KeyCode::Character('M') => {
                    #[cfg(debug_assertions)]
                    tracing::debug!("MainScreen: opening SimpleModal");

                    ctx.nav_open_modal(Box::new(SimpleModal::new()));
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
