use crate::{
    core::app::UiWakeHandle,
    model::{
        menu_item::MenuItemId,
        menu_model::{MenuActivation, MenuModel},
    },
    runtime::actions::ActionRegistry,
};

pub trait MenuHost {
    /// HAL333 §7: initialize native application roles even without a product model.
    /// External and in-window hosts keep their existing behavior.
    fn initialize_application_roles(&mut self, _wake: Option<UiWakeHandle>) {}
    /// Consume one coalesced standard lifecycle role, never an ordinary item ID.
    fn take_quit_request(&mut self) -> bool {
        false
    }
    fn install(&mut self, model: &MenuModel, registry: &ActionRegistry);
    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);
    fn drain_activations(&mut self) -> Vec<MenuItemId>;
    /// Built-in hosts override this with the installed item's qualification.
    /// An ID-only custom host remains usable for legacy actions.
    fn drain_qualified_activations(&mut self) -> Vec<MenuActivation> {
        self.drain_activations().into_iter().map(MenuActivation::legacy_transport).collect()
    }

    /// Refresh platform equivalents when the authoritative binding view changes.
    fn sync_bindings(&mut self, _model: &MenuModel, _registry: &ActionRegistry) {}

    /// AppRoot supplies whether raw input has a competing context authority.
    fn set_native_equivalents_allowed(&mut self, _allowed: bool) {}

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
