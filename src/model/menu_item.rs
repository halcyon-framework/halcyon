// RFC-HAL-222: Shared MenuItem Primitive
// Canonical data definition for menu items across all menu surfaces.
// No state, no behavior, no surface knowledge, no menu ownership.

/// Opaque identifier for a menu item.
pub type MenuItemId = u32;

/// A single menu entry: either an actionable row or a visual separator.
/// Shared across PopupMenu, ContextMenu, DropdownMenu.
///
/// Invariants (RFC-HAL-222):
/// - No behavior: MenuItem defines data only, never executes actions.
/// - No hierarchy: MenuItem is flat; no parent/child/submenu ownership.
/// - No surface knowledge: MenuItem does not know which menu renders it.
/// - No state ownership: no hover, selection, open, or focus state.
///
/// Reserved visual slots (comment-only, no fields):
/// - Leading icon (not yet implemented)
/// - Trailing hint / keyboard shortcut (not yet implemented)
/// - Disclosure indicator for submenu (not yet implemented)
#[derive(Clone)]
pub enum MenuItem {
    ActionRow { id: MenuItemId, label: String },
    Separator,
}
