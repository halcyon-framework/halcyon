// ============================================================================
// RFC-HAL-020: Built-in Actions - Stage 3
// ============================================================================

use crate::core::event::KeyCode;
use crate::runtime::actions::{Action, ActionId, ActionRegistry, ActionScope, Shortcut};

/// Register built-in actions into the action registry.
///
/// Stage 3: Registers one action (Toggle Theme) to verify the action system.
/// Stage 7: Adds Open Action Palette action.
pub fn register_builtin_actions(registry: &mut ActionRegistry) {
    // Action 1: Toggle Theme (Ctrl+Shift+L)
    registry.add(Action {
        id: ActionId(1),
        name: "Toggle Theme",
        description: "Switch between light and dark theme",
        category: "System",
        shortcut: Some(Shortcut::ctrl_shift(KeyCode::Character('l'))),
        scope: ActionScope::Global,
        handler: |ctx| {
            ctx.theme.toggle();
            tracing::info!(
                "Theme toggled to {}",
                if ctx.theme.is_dark { "dark" } else { "light" }
            );
        },
    });

    // Action 2: Open Action Palette (Cmd+Shift+P on macOS, Ctrl+Shift+P elsewhere)
    registry.add(Action {
        id: ActionId(2),
        name: "Open Action Palette",
        description: "Search and execute actions",
        category: "System",
        shortcut: Some(Shortcut::platform_command(KeyCode::Character('p'), true)),
        scope: ActionScope::Global,
        handler: |ctx| {
            let modal = Box::new(crate::core::action_palette_modal::ActionPaletteModal::new());
            ctx.queue_nav(crate::core::app::NavCommand::OpenModal(modal));
        },
    });
}
