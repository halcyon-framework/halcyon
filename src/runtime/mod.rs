//! Action definitions, layered key bindings and the existing runtime bootstrap.
//! The public modules and reexports expose typed semantic values, legacy compatibility
//! and configuration APIs. Registration and matching remain distinct from qualified
//! execution; [`register_builtin_actions`](crate::runtime::builtins::register_builtin_actions)
//! supplies the existing startup defaults.

pub mod actions;
pub mod binding_registry;
pub mod builtins;

pub use actions::*;
pub use binding_registry::*;
pub use builtins::register_builtin_actions;
