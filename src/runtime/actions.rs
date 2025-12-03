// ============================================================================
// RFC-HAL-020: Action System - Stage 1 (Core Types & Registry)
// ============================================================================

use crate::core::event::KeyCode;
use std::collections::HashMap;

// ============================================================================
// ActionId
// ============================================================================

/// Unique identifier for an action.
///
/// This is a simple u64 wrapper used as a stable reference to registered actions.
/// Actions are identified by this ID throughout the action system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionId(pub u64);

// ============================================================================
// Shortcut (data only)
// ============================================================================

/// Keyboard shortcut definition for actions.
///
/// Represents a key combination (key + modifiers) that can trigger an action.
/// This is a data-only struct - no parsing logic or helpers in Stage 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub key: KeyCode,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

impl Shortcut {
    /// Create a new shortcut with the given key and modifier flags.
    pub fn new(key: KeyCode, ctrl: bool, alt: bool, shift: bool, meta: bool) -> Self {
        Self {
            key,
            ctrl,
            alt,
            shift,
            meta,
        }
    }

    /// Create a shortcut with no modifiers.
    pub fn key_only(key: KeyCode) -> Self {
        Self {
            key,
            ctrl: false,
            alt: false,
            shift: false,
            meta: false,
        }
    }
}

// ============================================================================
// ActionScope
// ============================================================================

/// Scope in which an action is valid.
///
/// - `Global`: Action is available throughout the application
/// - `Screen`: Action is only available on the current screen
/// - `Widget`: Action is only available when a specific widget has focus
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionScope {
    Global,
    Screen,
    Widget,
}

// ============================================================================
// Action
// ============================================================================

/// Definition of an action in the action system.
///
/// An action represents a named operation that can be triggered by shortcuts,
/// the command palette, or programmatically.
///
/// Stage 1: No handler field - execution pipeline is Stage 3.
pub struct Action {
    pub id: ActionId,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub shortcut: Option<Shortcut>,
    pub scope: ActionScope,
}

// ============================================================================
// ActionRegistry
// ============================================================================

/// Central registry for all actions.
///
/// Stage 1: Just storage. No lookup logic beyond basic insertion.
/// - `actions`: Maps ActionId to Action definition
/// - `shortcut_map`: Maps Shortcut to ActionId for quick shortcut resolution
pub struct ActionRegistry {
    pub actions: HashMap<ActionId, Action>,
    pub shortcut_map: HashMap<Shortcut, ActionId>,
}

impl ActionRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            actions: HashMap::new(),
            shortcut_map: HashMap::new(),
        }
    }

    /// Add an action to the registry.
    ///
    /// If the action has a shortcut, also registers the shortcut mapping.
    pub fn add(&mut self, action: Action) {
        let id = action.id;

        // If action has a shortcut, register the mapping
        if let Some(shortcut) = action.shortcut {
            self.shortcut_map.insert(shortcut, id);
        }

        // Insert the action
        self.actions.insert(id, action);
    }
}

impl Default for ActionRegistry {
    fn default() -> Self {
        Self::new()
    }
}
