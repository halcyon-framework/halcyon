// RFC-HAL-018 Demo: SimpleModal
//
// Modal screen demonstrating modal navigation and incremental rebuild.

use halcyon::core::app::{Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::{FusedInputEvent, KeyCode};
use halcyon::core::scene::Color;
use halcyon::core::widget::Widget;
use halcyon::utils::math::RectF;
use halcyon::widgets::label::Label;

/// SimpleModal: A modal overlay demonstrating modal navigation.
pub struct SimpleModal {
    placeholder: Label,
    needs_rebuild: bool,
    counter: u32,
}

impl SimpleModal {
    pub fn new() -> Self {
        Self {
            placeholder: Label::new("SimpleModal"),
            needs_rebuild: true,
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
    fn build<'a>(&'a mut self, cx: &mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        #[cfg(debug_assertions)]
        tracing::debug!("SimpleModal::build (counter={})", self.counter);

        // Modal title - magenta to stand out
        let title_label = Box::new(
            Label::new("Simple Modal")
                .with_size(28.0)
                .with_color(Color::from_hex(0xff66ff)),
        );
        let root_id = cx.mount_child(title_label);

        // Info label with counter
        let info_text = format!("Modal enter count: {}", self.counter);
        let info_label = Box::new(
            Label::new(&info_text)
                .with_size(16.0)
                .with_color(Color::WHITE),
        );
        let info_id = cx.tree.add_child(root_id, info_label, None, 1);

        // Help label
        let help_label = Box::new(
            Label::new("Press Esc to close modal")
                .with_size(12.0)
                .with_color(Color::from_hex(0xaaaaaa)),
        );
        let help_id = cx.tree.add_child(root_id, help_label, None, 2);

        // Position widgets - centered like a modal overlay
        if let Some(root_node) = cx.tree.node_mut(root_id) {
            root_node.rect = RectF::new(300.0, 250.0, 400.0, 200.0);
        }
        if let Some(node) = cx.tree.node_mut(info_id) {
            node.rect = RectF::new(0.0, 50.0, 400.0, 25.0);
        }
        if let Some(node) = cx.tree.node_mut(help_id) {
            node.rect = RectF::new(0.0, 90.0, 400.0, 20.0);
        }

        &mut self.placeholder
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        self.counter += 1;
        self.needs_rebuild = true;

        #[cfg(debug_assertions)]
        tracing::debug!("SimpleModal::on_enter (counter now {})", self.counter);
    }

    fn on_leave(&mut self, _cx: &mut ScreenContext<'_>) {
        #[cfg(debug_assertions)]
        tracing::debug!("SimpleModal::on_leave");
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::KeyDown { key_code, .. } = event {
            if *key_code == KeyCode::Escape {
                #[cfg(debug_assertions)]
                tracing::debug!("SimpleModal: close triggered via Esc");

                cx.nav_close_modal();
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
