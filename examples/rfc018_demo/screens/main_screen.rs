// RFC-HAL-018 Demo: MainScreen
//
// Primary application screen for the navigation demo.

use halcyon::core::app::{Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::scene::Color;
use halcyon::core::widget::Widget;
use halcyon::utils::math::RectF;
use halcyon::widgets::label::Label;

use super::{DebugScreen, SimpleModal};

/// MainScreen: The primary application screen.
///
/// Demonstrates the Screen-based architecture with incremental rebuild.
pub struct MainScreen {
    placeholder: Label,
    needs_rebuild: bool,
    counter: u32,
}

impl MainScreen {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new("MainScreen"),
            needs_rebuild: true,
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
    fn build<'a>(&'a mut self, cx: &mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        #[cfg(debug_assertions)]
        tracing::debug!("MainScreen::build (counter={})", self.counter);

        // Title label
        let title_label = Box::new(
            Label::new("Halcyon UI Framework")
                .with_size(32.0)
                .with_color(Color::from_hex(0x5bc0ff)),
        );
        let root_id = cx.mount_child(title_label);

        // Subtitle label
        let subtitle_label = Box::new(
            Label::new("RFC-045: Triple-Buffer Scene Streaming")
                .with_size(18.0)
                .with_color(Color::from_hex(0xff4d4f)),
        );
        let subtitle_id = cx.tree.add_child(root_id, subtitle_label, None, 1);

        // Info label with counter
        let info_text = format!(
            "UI thread separated from platform thread (enter count: {})",
            self.counter
        );
        let info_label = Box::new(
            Label::new(&info_text)
                .with_size(14.0)
                .with_color(Color::WHITE),
        );
        let info_id = cx.tree.add_child(root_id, info_label, None, 2);

        // Help label showing navigation keybindings
        let help_label = Box::new(
            Label::new("Press D for DebugScreen, M for Modal")
                .with_size(12.0)
                .with_color(Color::from_hex(0x888888)),
        );
        let help_id = cx.tree.add_child(root_id, help_label, None, 3);

        // Position widgets
        if let Some(root_node) = cx.tree.node_mut(root_id) {
            root_node.rect = RectF::new(100.0, 100.0, 800.0, 400.0);
        }
        if let Some(node) = cx.tree.node_mut(subtitle_id) {
            node.rect = RectF::new(0.0, 50.0, 800.0, 30.0);
        }
        if let Some(node) = cx.tree.node_mut(info_id) {
            node.rect = RectF::new(0.0, 90.0, 800.0, 20.0);
        }
        if let Some(node) = cx.tree.node_mut(help_id) {
            node.rect = RectF::new(0.0, 120.0, 800.0, 20.0);
        }

        &mut self.placeholder
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        self.counter += 1;
        self.needs_rebuild = true;

        #[cfg(debug_assertions)]
        tracing::debug!("MainScreen::on_enter (counter now {})", self.counter);
    }

    fn on_leave(&mut self, _cx: &mut ScreenContext<'_>) {
        #[cfg(debug_assertions)]
        tracing::debug!("MainScreen::on_leave");
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            match key_code {
                KeyCode::Character('d') | KeyCode::Character('D') => {
                    #[cfg(debug_assertions)]
                    tracing::debug!("MainScreen: pushing DebugScreen");

                    cx.nav_push_screen(Box::new(DebugScreen::new()));
                    return true;
                }
                KeyCode::Character('m') | KeyCode::Character('M') => {
                    #[cfg(debug_assertions)]
                    tracing::debug!("MainScreen: opening SimpleModal");

                    cx.nav_open_modal(Box::new(SimpleModal::new()));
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
