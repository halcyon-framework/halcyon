//! Use the public modules and reexports for typed semantic operations, legacy
//! descriptors and layered key binding configuration. Registering an action,
//! matching a binding and authorizing execution are separate steps.
//!
//! [`ActionRegistry::new`] creates an empty registry. [`AppRoot::new`](crate::core::app::AppRoot::new)
//! installs built-ins in its context's registry. For a standalone registry that needs
//! those defaults, call [`register_builtin_actions`] once. Each call appends the
//! tagged navigation bindings.

pub mod actions;
pub mod binding_registry;
pub mod builtins;

pub use actions::*;
pub use binding_registry::*;
pub use builtins::register_builtin_actions;
