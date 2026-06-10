// SPEC-HAL-333 Rev 2: MenuHost contract and host-kind resolution (Class B).
//
// INV-B1: resolution yields exactly one MenuHostKind; construction (App::run,
//         Class G) yields exactly one active MenuHost. Resolution never fails.
// INV-B2: native-first, fallback-total — compile-time arms on macOS / Windows /
//         WASM, runtime probe on Linux.
// INV-B3: Linux is LinuxDbus iff the session is X11 (XDG_SESSION_TYPE == "x11")
//         AND com.canonical.AppMenu.Registrar is owned on the session bus.
//         Wayland resolves InWindow unconditionally. The probe runs once at
//         startup; the kind is fixed for the process lifetime.
// INV-B5: resolution is a pure probe — no construction, no window, no widget
//         tree access. The platform layer never touches the widget tree.
//
// Host construction lives in App::run (Class G). Concrete hosts arrive in
// native_menu_macos.rs / native_menu_linux.rs / widgets/menu_bar.rs.

use crate::model::menu_item::MenuItemId;
use crate::model::menu_model::MenuModel;

/// Realization of a MenuModel on the current platform (SPEC-HAL-333 §1).
/// Exactly one is active per application (INV-B1).
pub trait MenuHost {
    /// Realize the full model: structure, bindings, state (INV-A2).
    fn install(&mut self, model: &MenuModel);

    /// Mirror one item's current model state (enabled / checked / label)
    /// into the projection. The model is the only source (INV-A5).
    fn sync_item(&mut self, model: &MenuModel, id: MenuItemId);

    /// Drain activations buffered since the last call (INV-E2). Hosts buffer
    /// internally; AppRoot drains once per frame on the UI loop.
    fn drain_activations(&mut self) -> Vec<MenuItemId>;

    /// True only for the in-window host (INV-C1).
    fn occupies_in_window_bar(&self) -> bool;
}

/// Output of host resolution (INV-B5): the kind, not the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuHostKind {
    MacOsNative,
    LinuxDbus,
    InWindow,
}

/// Pure probe (INV-B5). No construction, no window, no tree access.
/// Runs once at startup; the result is fixed for the process lifetime (INV-B3).
pub fn resolve_menu_host_kind() -> MenuHostKind {
    #[cfg(target_os = "macos")]
    {
        return MenuHostKind::MacOsNative;
    }

    #[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
    {
        if session_is_x11() && appmenu_registrar_owned() {
            return MenuHostKind::LinuxDbus;
        }
        return MenuHostKind::InWindow;
    }

    #[cfg(any(target_os = "windows", target_arch = "wasm32"))]
    {
        return MenuHostKind::InWindow;
    }
}

/// INV-B3 session gate, exact match per SPEC: anything other than "x11" —
/// including Wayland, and XWayland-backed windows under a Wayland session —
/// resolves in-window.
// Used by the Linux-only probe; kept un-gated so its tests run on every
// target. Dead on non-Linux non-test builds by design.
#[allow(dead_code)]
fn session_type_is_x11(value: Option<&str>) -> bool {
    value == Some("x11")
}

#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
fn session_is_x11() -> bool {
    session_type_is_x11(std::env::var("XDG_SESSION_TYPE").ok().as_deref())
}

/// INV-B3 registrar gate: NameHasOwner("com.canonical.AppMenu.Registrar")
/// on the session bus. Every failure path (no bus, no proxy, bad name) is
/// false — resolution never fails (INV-B1); absence of native capability
/// yields the in-window host.
#[cfg(all(unix, not(target_os = "macos"), not(target_arch = "wasm32")))]
fn appmenu_registrar_owned() -> bool {
    use zbus::blocking::{Connection, fdo::DBusProxy};
    use zbus::names::BusName;

    let Ok(connection) = Connection::session() else {
        return false;
    };
    let Ok(proxy) = DBusProxy::new(&connection) else {
        return false;
    };
    let Ok(name) = BusName::try_from("com.canonical.AppMenu.Registrar") else {
        return false;
    };
    proxy.name_has_owner(name).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x11_gate_is_exact() {
        assert!(session_type_is_x11(Some("x11")));
        assert!(!session_type_is_x11(Some("wayland")));
        assert!(!session_type_is_x11(Some("X11")));
        assert!(!session_type_is_x11(Some("tty")));
        assert!(!session_type_is_x11(None));
    }

    #[cfg(any(target_os = "windows", target_arch = "wasm32"))]
    #[test]
    fn resolve_is_in_window_on_this_target() {
        assert_eq!(resolve_menu_host_kind(), MenuHostKind::InWindow);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn resolve_is_native_on_macos() {
        assert_eq!(resolve_menu_host_kind(), MenuHostKind::MacOsNative);
    }

    // No Linux resolve test: the result depends on the live session
    // (XDG_SESSION_TYPE + session bus state) — environment-dependent
    // assertions are nondeterministic by definition.
}
