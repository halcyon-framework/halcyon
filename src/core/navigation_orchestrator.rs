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
/// Mechanically derived from (old_path, new_path) prefix-diff (SPEC-HAL-233).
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

/// Focus transition resulting from a navigation dispatch (SPEC-HAL-235).
/// Mechanically derived from (old_focused, new_focused) after reconciliation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTransition {
    /// Surface gained focus (no prior focus holder).
    Gained { surface: CompositorSurfaceId },
    /// Surface lost focus (no new focus holder).
    Lost { surface: CompositorSurfaceId },
    /// Focus moved from one surface to another.
    Transferred {
        from: CompositorSurfaceId,
        to: CompositorSurfaceId,
    },
    /// All focus removed. Unused until orchestrator shutdown API exists (future SPEC).
    Cleared,
}

/// Overlay kind for navigation-scoped overlay surfaces (SPEC-HAL-236).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayKind {
    Modal,
    Popover,
    ContextMenu,
}

/// Per-root z-band size. Each root gets Z_BAND_SIZE z-indices for navigation + overlay surfaces (SPEC-HAL-237).
const Z_BAND_SIZE: i32 = 1000;

/// Offset within a root's z-band where overlay surfaces begin.
/// Navigation surfaces: [z_base, z_base + OVERLAY_Z_OFFSET)
/// Overlay surfaces: [z_base + OVERLAY_Z_OFFSET, z_base + Z_BAND_SIZE)
const OVERLAY_Z_OFFSET: i32 = 500;

/// Unique identifier for a navigation root in a multiroot registry (SPEC-HAL-237).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NavigationRootId(pub u32);

/// Why a navigation-owned surface was terminated (SPEC-HAL-234).
/// Orchestrator-local: not exposed to compositor. Used for enforcement and diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceTerminationReason {
    /// Single step backward (removed == 1, added == 0).
    StepRetreat,
    /// Multi-step path change (removed > 1, or removed > 0 with added > 0).
    StepReplace,
    /// Path collapsed to root only.
    RootReset,
    /// Host teardown (future: explicit orchestrator shutdown).
    HostTeardown,
    /// Overlay explicitly closed via close_overlay() (SPEC-HAL-236).
    OverlayClosed,
    /// Overlay auto-terminated by navigation path change (SPEC-HAL-236 INV-236-N1).
    OverlayReplaced,
}

/// Result of an orchestrated navigation dispatch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestratedNavigationResult {
    pub decision: NavigationDecision,
    pub current_node: NavigationNodeId,
    pub active_surface: Option<CompositorSurfaceId>,
    pub step_transition: StepTransition,
    pub terminated_surfaces: Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,
    pub focus_transition: Option<FocusTransition>,
}

/// Read-only projection of orchestrator state for passive consumers (SPEC-HAL-246).
/// Pure snapshot. No authority. No behavior. No mutation capability.
/// Reconstructible every frame without loss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationProjection {
    /// Ordered navigation surfaces from path bottom to top.
    /// Index 0 = root surface. Index N-1 = active navigation surface.
    /// Directly sourced from orchestrator's node_surface_map iterated in nav_host.path() order.
    pub navigation_surfaces: Vec<CompositorSurfaceId>,
    /// Currently active (topmost visible) navigation surface.
    /// Directly sourced from orchestrator's active_surface field.
    pub active_surface: Option<CompositorSurfaceId>,
    /// Overlay surfaces in LIFO stack order (bottom to top).
    /// Directly sourced from orchestrator's overlay_stack (ids only, no OverlayKind).
    pub overlay_surfaces: Vec<CompositorSurfaceId>,
    /// Currently focused surface. Directly sourced from orchestrator's focused_surface field.
    /// This is the output of focus routing (SPEC-HAL-235). Consumers must not derive this from other fields.
    pub focused_surface: Option<CompositorSurfaceId>,
}

/// Bridges NavigationHost decisions to compositor surface mutations.
///
/// Translates Allow/Deny/Redirect decisions from the navigation model layer
/// into real compositor surface create/destroy/visibility changes, without
/// violating compositor semantic-freedom (SPEC-HAL-150).
///
/// NavigationHost is semantic-only (state + guard). This orchestrator is
/// the sole owner of compositor surface lifecycle for navigation.
pub struct NavigationSurfaceOrchestrator {
    nav_host: NavigationHost,
    node_surface_map: HashMap<NavigationNodeId, CompositorSurfaceId>,
    active_surface: Option<CompositorSurfaceId>,
    focused_surface: Option<CompositorSurfaceId>,
    overlay_stack: Vec<(CompositorSurfaceId, OverlayKind)>,
    z_base: i32,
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
        Self::new_with_z_base(nav_host, viewport, compositor, scene_key_allocator, 0)
    }

    /// Create orchestrator using an already-created root compositor surface.
    ///
    /// This binds the root navigation node to the caller-owned base surface
    /// without allocating a second render target.
    pub fn new_with_existing_root_surface(
        nav_host: NavigationHost,
        viewport: RectF,
        root_surface: CompositorSurfaceId,
        compositor: &mut Compositor,
        scene_key_allocator: Box<dyn SceneKeyAllocator>,
    ) -> Self {
        let mut orchestrator = Self {
            nav_host,
            node_surface_map: HashMap::new(),
            active_surface: None,
            focused_surface: None,
            overlay_stack: Vec::new(),
            z_base: 0,
            scene_key_allocator,
            viewport,
        };

        let initial_path = orchestrator.nav_host.path().to_vec();
        let last_idx = initial_path.len().saturating_sub(1);

        if let Some(root_node) = initial_path.first() {
            compositor.set_surface_z_index(root_surface, 0);
            compositor.set_surface_bounds(root_surface, viewport);
            let vis = if last_idx == 0 {
                SurfaceVisibility::Visible
            } else {
                SurfaceVisibility::Hidden
            };
            compositor.set_surface_visibility(root_surface, vis);
            orchestrator
                .node_surface_map
                .insert(*root_node, root_surface);
        }

        for (depth, node) in initial_path.iter().enumerate().skip(1) {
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
        orchestrator.focused_surface = orchestrator.active_surface;

        orchestrator
    }

    /// Create orchestrator with explicit z-band base (SPEC-HAL-237).
    /// Used by NavigationRootRegistry to partition z-index space across roots.
    fn new_with_z_base(
        nav_host: NavigationHost,
        viewport: RectF,
        compositor: &mut Compositor,
        scene_key_allocator: Box<dyn SceneKeyAllocator>,
        z_base: i32,
    ) -> Self {
        let mut orchestrator = Self {
            nav_host,
            node_surface_map: HashMap::new(),
            active_surface: None,
            focused_surface: None,
            overlay_stack: Vec::new(),
            z_base,
            scene_key_allocator,
            viewport,
        };

        // Create compositor surfaces for the initial path (typically just root).
        let initial_path = orchestrator.nav_host.path().to_vec();
        let last_idx = initial_path.len().saturating_sub(1);
        for (depth, node) in initial_path.iter().enumerate() {
            let scene_key = orchestrator.scene_key_allocator.allocate();
            let surface_id = compositor.create_surface(z_base + depth as i32, viewport, scene_key);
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
        orchestrator.focused_surface = orchestrator.active_surface;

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
        let old_focused = self.focused_surface;
        let decision = self.nav_host.decide(intent);

        let (step_transition, mut terminated_surfaces) = if decision != NavigationDecision::Deny {
            let new_path = self.nav_host.path().to_vec();
            self.reconcile_surfaces(&old_path, &new_path, compositor)
        } else {
            (StepTransition::NoOp, Vec::new())
        };

        // Auto-terminate overlays on path change (SPEC-HAL-236 INV-236-N1).
        if decision != NavigationDecision::Deny && step_transition != StepTransition::NoOp {
            let overlay_surfaces: Vec<CompositorSurfaceId> =
                self.overlay_stack.drain(..).map(|(id, _)| id).collect();
            for surface_id in overlay_surfaces {
                terminated_surfaces.push(self.terminate_surface(
                    surface_id,
                    SurfaceTerminationReason::OverlayReplaced,
                    compositor,
                ));
            }
        }

        // Derive focus transition deterministically (SPEC-HAL-235, SPEC-HAL-236).
        let focus_transition = if decision == NavigationDecision::Deny {
            None
        } else {
            let new_focused = if self.overlay_stack.is_empty() {
                self.active_surface
            } else {
                self.overlay_stack.last().map(|(id, _)| *id)
            };
            self.focused_surface = new_focused;
            if self.overlay_stack.is_empty() {
                // INV-235-02: Focus always follows the active navigation surface (when no overlays).
                debug_assert_eq!(self.focused_surface, self.active_surface);
            }
            Self::derive_focus_transition(old_focused, new_focused)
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
            terminated_surfaces,
            focus_transition,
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
        let old_focused = self.focused_surface;
        let decision = self.nav_host.decide_with_context(intent, context);

        let (step_transition, mut terminated_surfaces) = if decision != NavigationDecision::Deny {
            let new_path = self.nav_host.path().to_vec();
            self.reconcile_surfaces(&old_path, &new_path, compositor)
        } else {
            (StepTransition::NoOp, Vec::new())
        };

        // Auto-terminate overlays on path change (SPEC-HAL-236 INV-236-N1).
        if decision != NavigationDecision::Deny && step_transition != StepTransition::NoOp {
            let overlay_surfaces: Vec<CompositorSurfaceId> =
                self.overlay_stack.drain(..).map(|(id, _)| id).collect();
            for surface_id in overlay_surfaces {
                terminated_surfaces.push(self.terminate_surface(
                    surface_id,
                    SurfaceTerminationReason::OverlayReplaced,
                    compositor,
                ));
            }
        }

        // Derive focus transition deterministically (SPEC-HAL-235, SPEC-HAL-236).
        let focus_transition = if decision == NavigationDecision::Deny {
            None
        } else {
            let new_focused = if self.overlay_stack.is_empty() {
                self.active_surface
            } else {
                self.overlay_stack.last().map(|(id, _)| *id)
            };
            self.focused_surface = new_focused;
            if self.overlay_stack.is_empty() {
                // INV-235-02: Focus always follows the active navigation surface (when no overlays).
                debug_assert_eq!(self.focused_surface, self.active_surface);
            }
            Self::derive_focus_transition(old_focused, new_focused)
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
            terminated_surfaces,
            focus_transition,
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
    /// Derived from path length, not stored redundantly (SPEC-HAL-233 §5).
    pub fn step_index(&self) -> usize {
        self.nav_host.path().len().saturating_sub(1)
    }

    /// Total number of steps in current navigation path.
    /// Derived from path length, not stored redundantly (SPEC-HAL-233 §5).
    pub fn step_count(&self) -> usize {
        self.nav_host.path().len()
    }

    /// Read-only: currently focused compositor surface (SPEC-HAL-235).
    /// Always follows the active navigation surface.
    pub fn focused_surface(&self) -> Option<CompositorSurfaceId> {
        self.focused_surface
    }

    /// Open an overlay surface above the active navigation surface (SPEC-HAL-236).
    /// Overlay is pushed onto the LIFO overlay stack. Focus transfers to overlay.
    pub fn open_overlay(
        &mut self,
        kind: OverlayKind,
        compositor: &mut Compositor,
    ) -> CompositorSurfaceId {
        let scene_key = self.scene_key_allocator.allocate();
        let z = self.z_base + OVERLAY_Z_OFFSET + self.overlay_stack.len() as i32;
        let surface_id = compositor.create_surface(z, self.viewport, scene_key);
        compositor.set_surface_visibility(surface_id, SurfaceVisibility::Visible);
        self.overlay_stack.push((surface_id, kind));
        self.focused_surface = Some(surface_id);
        surface_id
    }

    /// Close an overlay surface. Destroyed through the lifecycle choke point (SPEC-HAL-234).
    /// Returns the terminated surface and reason, or None if surface not in overlay stack.
    pub fn close_overlay(
        &mut self,
        surface_id: CompositorSurfaceId,
        compositor: &mut Compositor,
    ) -> Option<(CompositorSurfaceId, SurfaceTerminationReason)> {
        let pos = self
            .overlay_stack
            .iter()
            .position(|(id, _)| *id == surface_id)?;
        self.overlay_stack.remove(pos);
        let terminated = self.terminate_surface(
            surface_id,
            SurfaceTerminationReason::OverlayClosed,
            compositor,
        );
        // Focus to new top overlay, or active navigation surface if no overlays remain.
        self.focused_surface = if let Some(&(top_id, _)) = self.overlay_stack.last() {
            Some(top_id)
        } else {
            self.active_surface
        };
        Some(terminated)
    }

    /// Read-only: topmost overlay surface (SPEC-HAL-236).
    pub fn active_overlay(&self) -> Option<CompositorSurfaceId> {
        self.overlay_stack.last().map(|(id, _)| *id)
    }

    /// Read-only: number of overlays in the stack (SPEC-HAL-236).
    pub fn overlay_stack_depth(&self) -> usize {
        self.overlay_stack.len()
    }

    /// Read-only projection of orchestrator state (SPEC-HAL-246).
    /// Pull-only. No side effects. No caching. No compositor calls.
    /// Returns owned snapshot. Two consecutive calls without intervening mutation return identical values.
    pub fn project(&self) -> NavigationProjection {
        let path = self.nav_host.path();
        let navigation_surfaces: Vec<CompositorSurfaceId> = path
            .iter()
            .filter_map(|node| self.node_surface_map.get(node).copied())
            .collect();
        let overlay_surfaces: Vec<CompositorSurfaceId> =
            self.overlay_stack.iter().map(|(id, _)| *id).collect();
        NavigationProjection {
            navigation_surfaces,
            active_surface: self.active_surface,
            overlay_surfaces,
            focused_surface: self.focused_surface,
        }
    }

    /// Teardown: terminate all owned surfaces (overlays + navigation) through the choke point.
    /// Used by NavigationRootRegistry::destroy_root() (SPEC-HAL-237).
    fn teardown(
        &mut self,
        compositor: &mut Compositor,
    ) -> Vec<(CompositorSurfaceId, SurfaceTerminationReason)> {
        let mut terminated = Vec::new();

        // Terminate overlays first (LIFO).
        let overlay_surfaces: Vec<CompositorSurfaceId> =
            self.overlay_stack.drain(..).map(|(id, _)| id).collect();
        for surface_id in overlay_surfaces {
            terminated.push(self.terminate_surface(
                surface_id,
                SurfaceTerminationReason::HostTeardown,
                compositor,
            ));
        }

        // Terminate all navigation surfaces.
        let nav_surfaces: Vec<CompositorSurfaceId> =
            self.node_surface_map.drain().map(|(_, id)| id).collect();
        for surface_id in nav_surfaces {
            terminated.push(self.terminate_surface(
                surface_id,
                SurfaceTerminationReason::HostTeardown,
                compositor,
            ));
        }

        self.active_surface = None;
        self.focused_surface = None;
        terminated
    }

    /// Derive focus transition from old/new focused surface (SPEC-HAL-235).
    /// Mechanically derivable — no heuristics (INV-235-07).
    fn derive_focus_transition(
        old: Option<CompositorSurfaceId>,
        new: Option<CompositorSurfaceId>,
    ) -> Option<FocusTransition> {
        match (old, new) {
            (Some(from), Some(to)) if from != to => Some(FocusTransition::Transferred { from, to }),
            (None, Some(surface)) => Some(FocusTransition::Gained { surface }),
            (Some(surface), None) => Some(FocusTransition::Lost { surface }),
            _ => None, // Same surface or both None — no transition
        }
    }

    /// Single choke point for all navigation-owned surface destruction (SPEC-HAL-234).
    /// Every compositor::destroy_surface call for navigation surfaces goes through here.
    fn terminate_surface(
        &mut self,
        surface: CompositorSurfaceId,
        reason: SurfaceTerminationReason,
        compositor: &mut Compositor,
    ) -> (CompositorSurfaceId, SurfaceTerminationReason) {
        compositor.destroy_surface(surface);
        (surface, reason)
    }

    /// Classify why surfaces are being terminated, from prefix-diff shape (SPEC-HAL-234).
    /// Mechanically derivable — no guessing.
    fn classify_termination_reason(
        removed: usize,
        added: usize,
        new_path_len: usize,
    ) -> SurfaceTerminationReason {
        if removed == 1 && added == 0 {
            SurfaceTerminationReason::StepRetreat
        } else if new_path_len == 1 {
            SurfaceTerminationReason::RootReset
        } else {
            SurfaceTerminationReason::StepReplace
        }
    }

    /// Reconcile compositor surfaces via prefix-diff. O(n) in path length.
    /// Returns step transition (SPEC-HAL-233) and terminated surfaces (SPEC-HAL-234).
    fn reconcile_surfaces(
        &mut self,
        old_path: &[NavigationNodeId],
        new_path: &[NavigationNodeId],
        compositor: &mut Compositor,
    ) -> (
        StepTransition,
        Vec<(CompositorSurfaceId, SurfaceTerminationReason)>,
    ) {
        // 1. Compute common prefix length.
        let prefix_len = old_path
            .iter()
            .zip(new_path.iter())
            .take_while(|(a, b)| a == b)
            .count();

        let removed = old_path.len() - prefix_len;
        let added = new_path.len() - prefix_len;

        // 2. Destroy tail surfaces through single choke point (SPEC-HAL-234).
        let terminated = if removed > 0 {
            let reason = Self::classify_termination_reason(removed, added, new_path.len());
            let to_destroy: Vec<CompositorSurfaceId> = old_path[prefix_len..]
                .iter()
                .filter_map(|node| self.node_surface_map.remove(node))
                .collect();
            let mut terminated = Vec::with_capacity(to_destroy.len());
            for surface_id in to_destroy {
                terminated.push(self.terminate_surface(surface_id, reason, compositor));
            }
            terminated
        } else {
            Vec::new()
        };

        // 3. Create surfaces for new_path[prefix_len..].
        for (i, node) in new_path[prefix_len..].iter().enumerate() {
            let scene_key = self.scene_key_allocator.allocate();
            let surface_id = compositor.create_surface(
                self.z_base + (prefix_len + i) as i32,
                self.viewport,
                scene_key,
            );
            self.node_surface_map.insert(*node, surface_id);
        }

        // 4. Single pass: z-index + visibility for full new path.
        let last_idx = new_path.len().saturating_sub(1);
        for (depth, node) in new_path.iter().enumerate() {
            if let Some(&surface_id) = self.node_surface_map.get(node) {
                compositor.set_surface_z_index(surface_id, self.z_base + depth as i32);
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

        // 6. Derive step transition from prefix-diff (SPEC-HAL-233).
        let step_transition = match (removed, added) {
            (0, 0) => StepTransition::NoOp,
            (0, 1) => StepTransition::Advance,
            (1, 0) => StepTransition::Retreat,
            _ => StepTransition::Replace { removed, added },
        };

        (step_transition, terminated)
    }
}

/// Registry for multiple independent navigation roots sharing a compositor (SPEC-HAL-237).
/// Each root is an authority island: no cross-root surface ownership, focus, or overlay leakage.
/// Z-index bands are partitioned per-root to prevent cross-root collisions.
pub struct NavigationRootRegistry {
    roots: HashMap<NavigationRootId, NavigationSurfaceOrchestrator>,
    next_band_index: i32,
}

impl NavigationRootRegistry {
    pub fn new() -> Self {
        Self {
            roots: HashMap::new(),
            next_band_index: 0,
        }
    }

    /// Create a new navigation root. Allocates a z-band and creates the initial surface.
    pub fn create_root(
        &mut self,
        root_id: NavigationRootId,
        host: NavigationHost,
        viewport: RectF,
        compositor: &mut Compositor,
        allocator: Box<dyn SceneKeyAllocator>,
    ) {
        let z_base = self.next_band_index * Z_BAND_SIZE;
        self.next_band_index += 1;
        let orch = NavigationSurfaceOrchestrator::new_with_z_base(
            host, viewport, compositor, allocator, z_base,
        );
        self.roots.insert(root_id, orch);
    }

    /// Destroy a navigation root. Terminates all owned surfaces (including overlays)
    /// through the orchestrator choke point (SPEC-HAL-234).
    pub fn destroy_root(
        &mut self,
        root_id: NavigationRootId,
        compositor: &mut Compositor,
    ) -> Vec<(CompositorSurfaceId, SurfaceTerminationReason)> {
        if let Some(mut orch) = self.roots.remove(&root_id) {
            orch.teardown(compositor)
        } else {
            Vec::new()
        }
    }

    /// Dispatch a navigation intent to a specific root.
    /// Returns None if root_id is not registered.
    pub fn dispatch(
        &mut self,
        root_id: NavigationRootId,
        intent: NavigationIntent,
        compositor: &mut Compositor,
    ) -> Option<OrchestratedNavigationResult> {
        self.roots
            .get_mut(&root_id)
            .map(|orch| orch.dispatch(intent, compositor))
    }

    /// Read-only: reference to a root's orchestrator.
    pub fn root(&self, root_id: NavigationRootId) -> Option<&NavigationSurfaceOrchestrator> {
        self.roots.get(&root_id)
    }

    /// Mutable reference to a root's orchestrator (for overlay operations, guard changes, etc.).
    pub fn root_mut(
        &mut self,
        root_id: NavigationRootId,
    ) -> Option<&mut NavigationSurfaceOrchestrator> {
        self.roots.get_mut(&root_id)
    }

    /// Number of registered roots.
    pub fn root_count(&self) -> usize {
        self.roots.len()
    }
}
