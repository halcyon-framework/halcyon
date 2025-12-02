// RFC-HAL-018 Stage 13: SimpleModal
//
// Modal screen demonstrating modal navigation and incremental rebuild.
// Uses the same incremental rebuild pattern as MainScreen and DebugScreen.

use crate::core::app::{Screen, ScreenCtx, ScreenFrameCtx};
use crate::core::event::{FusedInputEvent, KeyCode};
use crate::core::scene::Color;
use crate::core::widget::Widget;
use crate::utils::math::RectF;
use crate::widgets::label::Label;

/// SimpleModal: A modal overlay demonstrating modal navigation.
///
/// RFC-HAL-018 Stage 13: This modal demonstrates:
/// - Modal navigation (open/close via ScreenCtx)
/// - Incremental rebuild pattern (same as MainScreen)
/// - Input handling for close on Esc
pub struct SimpleModal {
    /// Placeholder widget owned by the screen to satisfy the build() return type.
    placeholder: Label,

    /// Internal rebuild flag for incremental rebuild.
    needs_rebuild: bool,

    /// Counter state incremented on each on_enter call.
    counter: u32,
}

impl SimpleModal {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new("SimpleModal"),
            needs_rebuild: true, // Initial build required
            counter: 0,
        }
    }
}

impl Default for SimpleModal {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen for SimpleModal {
    fn build<'a>(&'a mut self, ctx: &mut ScreenFrameCtx<'a>) -> &'a mut dyn Widget {
        #[cfg(debug_assertions)]
        tracing::debug!("SimpleModal::build (counter={})", self.counter);

        // Modal title - bright color to stand out
        let title_label = Box::new(
            Label::new("Simple Modal")
                .with_size(28.0)
                .with_color(Color::from_hex(0xff66ff)), // Magenta
        );
        let root_id = ctx.mount_child(title_label);

        // Info label with counter
        let info_text = format!("Modal enter count: {}", self.counter);
        let info_label = Box::new(
            Label::new(&info_text)
                .with_size(16.0)
                .with_color(Color::WHITE),
        );
        let info_id = ctx.tree.add_child(root_id, info_label, None, 1);

        // Help label for closing
        let help_label = Box::new(
            Label::new("Press Esc to close modal")
                .with_size(12.0)
                .with_color(Color::from_hex(0xaaaaaa)),
        );
        let help_id = ctx.tree.add_child(root_id, help_label, None, 2);

        // Position widgets - centered area to look like a modal overlay
        if let Some(root_node) = ctx.tree.node_mut(root_id) {
            root_node.rect = RectF::new(300.0, 250.0, 400.0, 200.0);
        }
        if let Some(node) = ctx.tree.node_mut(info_id) {
            node.rect = RectF::new(0.0, 50.0, 400.0, 25.0);
        }
        if let Some(node) = ctx.tree.node_mut(help_id) {
            node.rect = RectF::new(0.0, 90.0, 400.0, 20.0);
        }

        &mut self.placeholder
    }

    fn on_enter(&mut self, _ctx: &mut ScreenCtx<'_>) {
        self.counter += 1;
        self.needs_rebuild = true;

        #[cfg(debug_assertions)]
        tracing::debug!("SimpleModal::on_enter (counter now {})", self.counter);
    }

    fn on_leave(&mut self, _ctx: &mut ScreenCtx<'_>) {
        #[cfg(debug_assertions)]
        tracing::debug!("SimpleModal::on_leave");
    }

    fn handle_input(&mut self, event: &FusedInputEvent, ctx: &mut ScreenCtx<'_>) -> bool {
        // Handle close on Escape
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if *key_code == KeyCode::Escape {
                #[cfg(debug_assertions)]
                tracing::debug!("SimpleModal: close triggered via Esc");

                ctx.nav_close_modal();
                return true;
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
