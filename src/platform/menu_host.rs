use crate::model::menu_item::MenuItemId;
use crate::model::menu_model::MenuModel;
use crate::runtime::actions::ActionRegistry;

pub trait MenuHost {
    fn install(&mut self, model: &MenuModel, registry: &ActionRegistry);
    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);
    fn drain_activations(&mut self) -> Vec<MenuItemId>;
    fn occupies_in_window_bar(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHostKind {
    MacOsNative,
    InWindow,
}

pub fn resolve_menu_host_kind() -> MenuHostKind {
    #[cfg(target_os = "macos")]
    {
        MenuHostKind::MacOsNative
    }

    #[cfg(not(target_os = "macos"))]
    {
        MenuHostKind::InWindow
    }
}
