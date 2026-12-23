//! Main-menu projection protocol under HAL-333.
//!
//! AppRoot owns installation, synchronization and checked activation dispatch.
//! A host mirrors menu data and buffers events; it does not gain model, widget
//! tree, action, focus or lifecycle execution authority.

use crate::{
    core::app::UiWakeHandle,
    model::{
        menu_item::MenuItemId,
        menu_model::{MenuActivation, MenuModel},
    },
    runtime::actions::ActionRegistry,
};

/// Projection-only bridge for the application's main menu.
///
/// Implement installation, per-item synchronization, legacy event drain and
/// footprint reporting. Built-in hosts preserve installed activation qualification;
/// an ID-only custom host's default drain remains suitable only for legacy rows.
/// Standard Quit is a separate coalesced lifecycle request, never a menu item ID.
pub trait MenuHost {
    /// Initializes standard application roles even before a product model exists.
    ///
    /// The default does nothing. A native implementation may retain the supplied
    /// ordinary UI wake handle; it must buffer lifecycle requests rather than execute
    /// them or invoke application cleanup from a platform callback.
    fn initialize_application_roles(&mut self, _wake: Option<UiWakeHandle>) {}

    /// Consumes one coalesced standard Quit request, if present.
    ///
    /// The default returns false. The caller owns lifecycle admission and shutdown;
    /// this is separate from the ordinary item-activation drain.
    fn take_quit_request(&mut self) -> bool {
        false
    }

    /// Installs a complete projection from the current model and action registry.
    ///
    /// The model remains authoritative. Platform equivalents are projection data,
    /// not an additional command registry or direct execution route.
    fn install(&mut self, model: &MenuModel, registry: &ActionRegistry);

    /// Mirrors one row's current effective model presentation into the installed host.
    ///
    /// The caller has already changed/published model state; this is not an edit channel.
    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);

    /// Consumes buffered item IDs through the legacy transport interface.
    ///
    /// The application owner must resolve and admit them; reporting an ID executes
    /// nothing. Prefer [`Self::drain_qualified_activations`] for installed snapshots.
    fn drain_activations(&mut self) -> Vec<MenuItemId>;

    /// Consumes activations with their installed projection qualification.
    ///
    /// The default wraps [`Self::drain_activations`] IDs as legacy transport only.
    /// Concrete hosts must override it to preserve managed model-lifetime/item/action
    /// qualification; an ID-only event cannot authorize a managed exposure.
    fn drain_qualified_activations(&mut self) -> Vec<MenuActivation> {
        self.drain_activations().into_iter().map(MenuActivation::legacy_transport).collect()
    }

    /// Refreshes native key equivalents from the authoritative current binding view.
    ///
    /// The default does nothing. It does not install a second key-dispatch table or
    /// transfer binding/context authority to the host.
    fn sync_bindings(&mut self, _model: &MenuModel, _registry: &ActionRegistry) {}

    /// Receives the existing input owner's native-equivalent eligibility gate.
    ///
    /// The default does nothing. Concrete native projections must respect competing
    /// context authority; this flag grants no raw input or action-routing ownership.
    fn set_native_equivalents_allowed(&mut self, _allowed: bool) {}

    /// Reports whether this realization occupies an in-window menu-bar strip.
    fn occupies_in_window_bar(&self) -> bool;
}

/// Compile-target main-menu realization selected independently of construction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHostKind {
    /// Native macOS application main-menu projection with no in-window bar.
    MacOsNative,

    /// Framework-rendered in-window menu bar.
    InWindow,
}

/// Returns the compile-target default host kind without constructing a host.
///
/// macOS selects MacOsNative; other targets select InWindow. This function performs
/// no runtime capability probe, cache mutation or platform menu operation.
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
