// ============================================================================
// RFC-HAL-020: Built-in Actions - Stage 3
// ============================================================================

use crate::core::event::KeyCode;
use crate::runtime::actions::{Action, ActionId, ActionRegistry, ActionScope, Shortcut};

/// Register built-in actions into the action registry.
///
/// Stage 3: Registers one action (Toggle Theme) to verify the action system.
/// Future stages will add more built-in actions here.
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
}
