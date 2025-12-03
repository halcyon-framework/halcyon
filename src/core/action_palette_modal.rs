// ============================================================================
// RFC-HAL-020 Stage 7: Action Palette Modal
// ============================================================================

use crate::core::app::{Screen, ScreenCtx, ScreenFrameCtx};
use crate::core::event::{FusedInputEvent, KeyCode};
use crate::core::widget::Widget;
use crate::utils::math::RectF;
use crate::widgets::ActionPalette;

/// Action Palette Modal: Searchable action list overlay.
///
/// Stage 7: Modal screen that hosts the ActionPalette widget and handles:
/// - Keyboard input routing (text, arrows, Enter, Esc)
/// - Action execution on Enter
/// - Modal close on Esc or after execution
pub struct ActionPaletteModal {
    palette: ActionPalette,
    needs_rebuild: bool,
}

impl ActionPaletteModal {
    pub fn new() -> Self {
        Self {
            palette: ActionPalette::new(),
            needs_rebuild: true,
        }
    }
}

impl Default for ActionPaletteModal {
    fn default() -> Self {
        Self::new()
    }
}

impl Screen for ActionPaletteModal {
    fn build<'a>(&'a mut self, ctx: &mut ScreenFrameCtx<'a>) -> &'a mut dyn Widget {
        // Update search results from registry
        self.palette.update_search(&ctx.app.registry);

        // Mount palette widget
        let root_id = ctx.mount_child(Box::new(ActionPalette::new()));

        // Center the palette (600x400 as defined in ActionPalette::layout)
        if let Some(root_node) = ctx.tree.node_mut(root_id) {
            let window_width = 1000.0; // TODO: Get actual window size from context
            let window_height = 800.0;
            let palette_width = 600.0;
            let palette_height = 400.0;
            let x = (window_width - palette_width) / 2.0;
            let y = (window_height - palette_height) / 2.0;
            root_node.rect = RectF::new(x, y, palette_width, palette_height);
        }

        &mut self.palette
    }

    fn on_enter(&mut self, _ctx: &mut ScreenCtx<'_>) {
        self.needs_rebuild = true;
        // Clear any previous search state
        self.palette.set_query(String::new());
    }

    fn handle_input(&mut self, event: &FusedInputEvent, ctx: &mut ScreenCtx<'_>) -> bool {
        match event {
            FusedInputEvent::KeyDown { key_code, .. } => {
                match key_code {
                    KeyCode::Escape => {
                        // Close modal
                        ctx.nav_close_modal();
                        return true;
                    }
                    KeyCode::Enter => {
                        // Execute selected action and close
                        if let Some(action_id) = self.palette.selected_action_id() {
                            // Get handler (immutable borrow ends in this block)
                            let handler_opt = {
                                ctx.app
                                    .registry
                                    .actions
                                    .get(&action_id)
                                    .map(|action| action.handler)
                            };
                            // Execute handler if found (mutable borrow, no conflict)
                            if let Some(handler) = handler_opt {
                                handler(&mut ctx.app);
                            }
                        }
                        ctx.nav_close_modal();
                        return true;
                    }
                    KeyCode::Up => {
                        self.palette.on_move_up();
                        self.needs_rebuild = true;
                        return true;
                    }
                    KeyCode::Down => {
                        self.palette.on_move_down();
                        self.needs_rebuild = true;
                        return true;
                    }
                    KeyCode::Left => {
                        self.palette.on_move_left();
                        self.needs_rebuild = true;
                        return true;
                    }
                    KeyCode::Right => {
                        self.palette.on_move_right();
                        self.needs_rebuild = true;
                        return true;
                    }
                    KeyCode::Backspace => {
                        self.palette.on_backspace();
                        self.needs_rebuild = true;
                        return true;
                    }
                    KeyCode::Delete => {
                        self.palette.on_delete();
                        self.needs_rebuild = true;
                        return true;
                    }
                    KeyCode::Character(ch) => {
                        // Handle text input
                        self.palette.on_text_input(*ch);
                        self.needs_rebuild = true;
                        return true;
                    }
                    _ => {}
                }
            }
            _ => {}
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
