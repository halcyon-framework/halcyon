use std::any::Any;
use std::collections::HashMap;

use crate::compositor::{
    Compositor, SceneKey, SurfaceId as CompositorSurfaceId, SurfaceVisibility,
};
use crate::core::math::RectF;
use crate::model::navigation_host::{
    NavigationDecision, NavigationHost, NavigationIntent, NavigationNodeId,
};

/// Allocates unique SceneKeys for compositor surfaces.
pub trait SceneKeyAllocator {
    fn allocate(&mut self) -> SceneKey;
}

/// Default allocator: increments from `SceneKey::BASE.get() + 1`.
pub struct IncrementalSceneKeyAllocator {
    next: u64,
}

impl IncrementalSceneKeyAllocator {
    pub fn new() -> Self {
        Self {
            next: SceneKey::BASE.get() + 1,
        }
    }
}

impl SceneKeyAllocator for IncrementalSceneKeyAllocator {
    fn allocate(&mut self) -> SceneKey {
        let key = SceneKey::new(self.next);
        self.next += 1;
        key
    }
}

/// Describes the step transition resulting from a navigation dispatch.
/// Mechanically derived from (old_path, new_path) prefix-diff (RFC-HAL-233).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepTransition {
    /// Path extended by exactly one node. Forward progression (step N → N+1).
    Advance,
    /// Path shortened by exactly one node. Backward regression (step N → N-1).
    Retreat,
    /// Path diverged beyond single-step advance/retreat.
    /// Covers multi-step jumps and redirected replacements.
    Replace {
        /// Nodes removed from old path tail.
        removed: usize,
        /// Nodes added to new path tail.
        added: usize,
    },
    /// Paths identical. No surface mutation.
    NoOp,
}

/// Result of an orchestrated navigation dispatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrchestratedNavigationResult {
    pub decision: NavigationDecision,
    pub current_node: NavigationNodeId,
    pub active_surface: Option<CompositorSurfaceId>,
    pub step_transition: StepTransition,
}

/// Bridges NavigationHost decisions to compositor surface mutations.
///
/// Translates Allow/Deny/Redirect decisions from the navigation model layer
/// into real compositor surface create/destroy/visibility changes, without
/// violating compositor semantic-freedom (RFC-HAL-150).
///
/// NavigationHost is semantic-only (state + guard). This orchestrator is
/// the sole owner of compositor surface lifecycle for navigation.
pub struct NavigationSurfaceOrchestrator {
    nav_host: NavigationHost,
    node_surface_map: HashMap<NavigationNodeId, CompositorSurfaceId>,
    active_surface: Option<CompositorSurfaceId>,
    scene_key_allocator: Box<dyn SceneKeyAllocator>,
    viewport: RectF,
}

impl NavigationSurfaceOrchestrator {
    /// Create orchestrator. Creates initial compositor surface for root node.
    pub fn new(
        nav_host: NavigationHost,
        viewport: RectF,
        compositor: &mut Compositor,
        scene_key_allocator: Box<dyn SceneKeyAllocator>,
    ) -> Self {
        let mut orchestrator = Self {
            nav_host,
            node_surface_map: HashMap::new(),
            active_surface: None,
            scene_key_allocator,
            viewport,
        };

        // Create compositor surfaces for the initial path (typically just root).
        let initial_path = orchestrator.nav_host.path().to_vec();
        let last_idx = initial_path.len().saturating_sub(1);
        for (depth, node) in initial_path.iter().enumerate() {
            let scene_key = orchestrator.scene_key_allocator.allocate();
            let surface_id = compositor.create_surface(depth as i32, viewport, scene_key);
            let vis = if depth == last_idx {
                SurfaceVisibility::Visible
            } else {
                SurfaceVisibility::Hidden
            };
            compositor.set_surface_visibility(surface_id, vis);
            orchestrator.node_surface_map.insert(*node, surface_id);
        }

        orchestrator.active_surface = initial_path
            .last()
            .and_then(|n| orchestrator.node_surface_map.get(n).copied());

        orchestrator
    }

    /// Dispatch a navigation intent. Translates NavigationHost decision
    /// into compositor surface mutations.
    pub fn dispatch(
        &mut self,
        intent: NavigationIntent,
        compositor: &mut Compositor,
    ) -> OrchestratedNavigationResult {
        let old_path = self.nav_host.path().to_vec();
        let decision = self.nav_host.decide(intent);

        let step_transition = if decision != NavigationDecision::Deny {
            let new_path = self.nav_host.path().to_vec();
            self.reconcile_surfaces(&old_path, &new_path, compositor)
        } else {
            StepTransition::NoOp
        };

        OrchestratedNavigationResult {
            decision,
            current_node: self.nav_host.current(),
            active_surface: if decision == NavigationDecision::Deny {
                None
            } else {
                self.active_surface
            },
            step_transition,
        }
    }

    /// Dispatch with opaque application context (passed to guard).
    pub fn dispatch_with_context(
        &mut self,
        intent: NavigationIntent,
        compositor: &mut Compositor,
        context: &dyn Any,
    ) -> OrchestratedNavigationResult {
        let old_path = self.nav_host.path().to_vec();
        let decision = self.nav_host.decide_with_context(intent, context);

        let step_transition = if decision != NavigationDecision::Deny {
            let new_path = self.nav_host.path().to_vec();
            self.reconcile_surfaces(&old_path, &new_path, compositor)
        } else {
            StepTransition::NoOp
        };

        OrchestratedNavigationResult {
            decision,
            current_node: self.nav_host.current(),
            active_surface: if decision == NavigationDecision::Deny {
                None
            } else {
                self.active_surface
            },
            step_transition,
        }
    }

    /// Read-only: current active node.
    pub fn current_node(&self) -> NavigationNodeId {
        self.nav_host.current()
    }

    /// Read-only: compositor surface for a navigation node (if mapped).
    pub fn surface_for_node(&self, node: NavigationNodeId) -> Option<CompositorSurfaceId> {
        self.node_surface_map.get(&node).copied()
    }

    /// Read-only: reference to underlying NavigationHost.
    pub fn nav_host(&self) -> &NavigationHost {
        &self.nav_host
    }

    /// Mutable access to NavigationHost (for set_guard/clear_guard).
    pub fn nav_host_mut(&mut self) -> &mut NavigationHost {
        &mut self.nav_host
    }

    /// Current step index (0-based position of active node in path).
    /// Derived from path length, not stored redundantly (RFC-HAL-233 §5).
    pub fn step_index(&self) -> usize {
        self.nav_host.path().len().saturating_sub(1)
    }

    /// Total number of steps in current navigation path.
    /// Derived from path length, not stored redundantly (RFC-HAL-233 §5).
    pub fn step_count(&self) -> usize {
        self.nav_host.path().len()
    }

    /// Reconcile compositor surfaces via prefix-diff. O(n) in path length.
    /// Returns the step transition derived from the diff (RFC-HAL-233).
    fn reconcile_surfaces(
        &mut self,
        old_path: &[NavigationNodeId],
        new_path: &[NavigationNodeId],
        compositor: &mut Compositor,
    ) -> StepTransition {
        // 1. Compute common prefix length.
        let prefix_len = old_path
            .iter()
            .zip(new_path.iter())
            .take_while(|(a, b)| a == b)
            .count();

        let removed = old_path.len() - prefix_len;
        let added = new_path.len() - prefix_len;

        // 2. Destroy tail surfaces for old_path[prefix_len..].
        for node in &old_path[prefix_len..] {
            if let Some(surface_id) = self.node_surface_map.remove(node) {
                compositor.destroy_surface(surface_id);
            }
        }

        // 3. Create surfaces for new_path[prefix_len..].
        for (i, node) in new_path[prefix_len..].iter().enumerate() {
            let scene_key = self.scene_key_allocator.allocate();
            let surface_id =
                compositor.create_surface((prefix_len + i) as i32, self.viewport, scene_key);
            self.node_surface_map.insert(*node, surface_id);
        }

        // 4. Single pass: z-index + visibility for full new path.
        let last_idx = new_path.len().saturating_sub(1);
        for (depth, node) in new_path.iter().enumerate() {
            if let Some(&surface_id) = self.node_surface_map.get(node) {
                compositor.set_surface_z_index(surface_id, depth as i32);
                let vis = if depth == last_idx {
                    SurfaceVisibility::Visible
                } else {
                    SurfaceVisibility::Hidden
                };
                compositor.set_surface_visibility(surface_id, vis);
            }
        }

        // 5. Update active surface.
        self.active_surface = new_path
            .last()
            .and_then(|n| self.node_surface_map.get(n).copied());

        // 6. Derive step transition from prefix-diff (RFC-HAL-233).
        match (removed, added) {
            (0, 0) => StepTransition::NoOp,
            (0, 1) => StepTransition::Advance,
            (1, 0) => StepTransition::Retreat,
            _ => StepTransition::Replace { removed, added },
        }
    }
}
