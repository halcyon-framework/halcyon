// ============================================================================
// RFC-HAL-020: Action System - Stage 1 (Core Types & Registry)
// Stage 2: Action Handlers & Execution
// ============================================================================

use crate::core::event::{KeyCode, Modifiers};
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
// ActionHandler (Stage 2)
// ============================================================================

/// Stage 2: Function pointer type for action handlers.
///
/// Action handlers take mutable access to AppContext and execute the action's logic.
/// This is a function pointer (not a closure) for simplicity and Send-ability.
pub type ActionHandler = fn(&mut crate::core::app::AppContext);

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

    /// Stage 2: Create a shortcut from key code and Modifiers struct.
    ///
    /// This helper bridges the gap between fused input events (which use Modifiers)
    /// and the action system's Shortcut representation.
    pub fn from_key_and_modifiers(key: KeyCode, modifiers: Modifiers) -> Self {
        Self {
            key,
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
            meta: modifiers.meta,
        }
    }

    /// Stage 3: Create a Ctrl+Shift+key shortcut.
    ///
    /// Convenience helper for registering common shortcut patterns.
    pub fn ctrl_shift(key: KeyCode) -> Self {
        Self {
            key,
            ctrl: true,
            alt: false,
            shift: true,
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
/// Stage 2: Includes handler function for execution.
pub struct Action {
    pub id: ActionId,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub shortcut: Option<Shortcut>,
    pub scope: ActionScope,
    /// Stage 2: Handler function that executes this action's logic.
    pub handler: ActionHandler,
}

// ============================================================================
// ActionRegistry
// ============================================================================

/// Central registry for all actions.
///
/// Stage 1: Just storage. No lookup logic beyond basic insertion.
/// - `actions`: Maps ActionId to Action definition
/// - `shortcut_map`: Maps Shortcut to ActionId for quick shortcut resolution
///
/// Stage 4: Added metadata index for querying and search.
/// - `list`: Stable, ordered list of all ActionIds (registration order)
pub struct ActionRegistry {
    pub actions: HashMap<ActionId, Action>,
    pub shortcut_map: HashMap<Shortcut, ActionId>,
    /// Stage 4: Ordered list of action IDs for stable iteration and search.
    pub list: Vec<ActionId>,
}

impl ActionRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            actions: HashMap::new(),
            shortcut_map: HashMap::new(),
            list: Vec::new(),
        }
    }

    /// Add an action to the registry.
    ///
    /// If the action has a shortcut, also registers the shortcut mapping.
    /// Stage 4: Also adds to the ordered list for stable iteration.
    pub fn add(&mut self, action: Action) {
        let id = action.id;

        // If action has a shortcut, register the mapping
        if let Some(shortcut) = action.shortcut {
            self.shortcut_map.insert(shortcut, id);
        }

        // Insert the action
        self.actions.insert(id, action);

        // Stage 4: Add to ordered list
        self.list.push(id);
    }

    /// Stage 2: Find an action ID by its keyboard shortcut.
    ///
    /// Returns Some(ActionId) if a shortcut is bound, None otherwise.
    /// This is an O(1) lookup using the shortcut_map.
    pub fn find_action_by_shortcut(&self, shortcut: &Shortcut) -> Option<ActionId> {
        self.shortcut_map.get(shortcut).copied()
    }

    /// Stage 2: Execute an action by its ID.
    ///
    /// Looks up the action in the registry and calls its handler with the given context.
    /// If the action is not found, this is a silent no-op.
    pub fn execute(&self, id: ActionId, ctx: &mut crate::core::app::AppContext) {
        if let Some(action) = self.actions.get(&id) {
            (action.handler)(ctx);
        }
    }

    /// Stage 2: Try to execute an action by shortcut.
    ///
    /// Looks up the shortcut, executes the bound action if found, and returns true.
    /// If no action is bound to this shortcut, returns false.
    ///
    /// This is the primary entry point for keyboard shortcut dispatch.
    pub fn try_execute_shortcut(
        &self,
        shortcut: &Shortcut,
        ctx: &mut crate::core::app::AppContext,
    ) -> bool {
        if let Some(id) = self.find_action_by_shortcut(shortcut) {
            self.execute(id, ctx);
            true
        } else {
            false
        }
    }

    /// Stage 4: Return all registered actions in registration order.
    ///
    /// This iterator respects the order in which actions were added via `add()`.
    /// No allocations are performed; the iterator filters over the action list.
    pub fn all(&self) -> impl Iterator<Item = &Action> {
        self.list.iter().filter_map(|id| self.actions.get(id))
    }

    /// Stage 4: Return actions filtered by scope.
    ///
    /// Returns an iterator over actions matching the given scope (Global, Screen, or Widget).
    /// Actions are returned in registration order.
    pub fn by_scope(&self, scope: ActionScope) -> impl Iterator<Item = &Action> {
        self.list
            .iter()
            .filter_map(|id| self.actions.get(id))
            .filter(move |a| a.scope == scope)
    }

    /// Stage 4: Case-insensitive prefix/substring search on name and description.
    ///
    /// This is a basic search implementation for Stage 4. Fuzzy matching will be added in Stage 5.
    ///
    /// # Search behavior:
    /// - Empty query: returns all actions in registration order
    /// - Non-empty query: case-insensitive match on:
    ///   - Name starts with query (prefix match)
    ///   - Name contains query (substring match)
    ///   - Description contains query (substring match)
    ///
    /// # Performance:
    /// - No allocations except for `to_lowercase()` conversions
    /// - Caller provides a mutable Vec buffer for output
    /// - Results respect registration order
    pub fn search_basic<'a>(&'a self, query: &str, out: &mut Vec<&'a Action>) {
        out.clear();

        if query.is_empty() {
            // Empty query: return all actions
            for id in &self.list {
                if let Some(a) = self.actions.get(id) {
                    out.push(a);
                }
            }
            return;
        }

        let q = query.to_lowercase();

        for id in &self.list {
            let a = match self.actions.get(id) {
                Some(a) => a,
                None => continue,
            };

            let name = a.name.to_lowercase();
            let desc = a.description.to_lowercase();

            if name.starts_with(&q) || name.contains(&q) || desc.contains(&q) {
                out.push(a);
            }
        }
    }
}

impl Default for ActionRegistry {
    fn default() -> Self {
        Self::new()
    }
}
