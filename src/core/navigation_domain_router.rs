//! Root-owned focus bindings and guarded navigation routing within interaction domains.
//!
//! A focus-binding port owns a navigation root's current surface/domain association
//! and its complete focus-tree membership. The domain router coordinates claims and
//! route eligibility with the existing overlay/focus owners; observations and prepared
//! testimony do not independently publish a route or change the focus graph.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use crate::{
    compositor::SurfaceId,
    core::{
        event::{InteractionDomainId, InteractionDomains},
        focus_authority::{FocusDomainGraphMutationTestimony, FocusDomainId},
        navigation_orchestrator::NavigationRootId,
        overlay_domain_coordinator::{DomainTransitionGuardToken, OverlayDomainCoordinator, OverlayDomainError, OverlayOwnerId, RouterEligibilityTestimony},
    },
};

/// Caller-supplied identity for a navigation root's focus-binding port.
///
/// Router association validates identity claims; constructing this value does not
/// create a port, reserve a claim, or establish instance identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NavigationRootFocusBindingPortId(pub u64);

/// Checked revision of one focus-binding port's published association/membership.
///
/// A successful replacement, membership change, or retirement advances the revision;
/// preparation alone holds a lease without advancing it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NavigationRootFocusBindingGeneration(u64);

impl NavigationRootFocusBindingGeneration {
    /// Read the port revision captured by this value.
    pub const fn get(self) -> u64 {
        self.0
    }

    fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

/// Port identity and revision captured for a nonblocking routing candidate.
///
/// Revalidate both against the live port before using the associated snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationRootFocusBindingCandidateIdentity {
    /// Caller-visible identity of the observed port.
    pub focus_binding_port_id: NavigationRootFocusBindingPortId,

    /// Port revision that the later snapshot must still match.
    pub generation: NavigationRootFocusBindingGeneration,
}

/// Nonblocking observation of whether a focus-binding port can supply a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationRootFocusBindingCandidate {
    /// A stable identity/revision pair is available for subsequent revalidation.
    Stable(NavigationRootFocusBindingCandidateIdentity),

    /// The state is mutably borrowed, a preparation is live, or the port has retired.
    Retry,
}

/// Owned snapshot of one stable root-to-surface/focus association.
///
/// This copies current port state and focus-tree membership; it is not a guard or a
/// capability to mutate domain focus, routing, or the compositor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationRootFocusBindingSnapshot {
    /// Identity of the live port that supplied this snapshot.
    pub focus_binding_port_id: NavigationRootFocusBindingPortId,

    /// Navigation surface currently associated with the root.
    pub navigation_surface_id: SurfaceId,

    /// Current focus domain selected within the root's owned set.
    pub focus_domain_id: FocusDomainId,

    /// Complete focus trees currently claimed by this root.
    pub owned_focus_domains: HashSet<FocusDomainId>,

    /// Port revision from which all snapshot fields were copied.
    pub generation: NavigationRootFocusBindingGeneration,
}

/// Expected and replacement current bindings for an owned-domain membership change.
///
/// Both expected values must match the port; the replacement focus domain must belong
/// to the complete ownership set produced by the accompanying graph mutation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NavigationRootFocusBindingReplacement {
    /// Surface that must still be current when preparing the membership change.
    pub expected_surface: SurfaceId,

    /// Focus domain that must still be current when preparing the membership change.
    pub expected_focus_domain: FocusDomainId,

    /// Surface to associate after the complete membership change is committed.
    pub next_surface: SurfaceId,

    /// Focus domain that must belong to the resulting ownership set.
    pub next_focus_domain: FocusDomainId,
}

impl NavigationRootFocusBindingReplacement {
    /// Describe the expected current pair and its proposed replacement without mutating a port.
    pub const fn new(expected_surface: SurfaceId, expected_focus_domain: FocusDomainId, next_surface: SurfaceId, next_focus_domain: FocusDomainId) -> Self {
        Self {
            expected_surface,
            expected_focus_domain,
            next_surface,
            next_focus_domain,
        }
    }
}

/// Refusal to prepare or inspect a root-owned focus binding.
///
/// Identity/guard, current association, complete-tree ownership, graph testimony,
/// lease and checked-generation failures remain distinct for the coordinating owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationRootFocusBindingError {
    /// The guard's coordinator identity does not match the port.
    GuardMismatch,

    /// The supplied graph/guard belongs to another interaction domain.
    WrongInteractionDomain {
        /// Interaction domain required by this port or admission guard.
        expected: InteractionDomainId,

        /// Interaction domain supplied by the mismatched guard or graph.
        actual: InteractionDomainId,
    },

    /// The candidate would leave a live root without any owned focus domains.
    EmptyOwnedFocusDomains,

    /// The current or proposed current focus domain is outside the owned set.
    CurrentFocusDomainNotOwned(FocusDomainId),

    /// An owned focus domain is absent from the prepared graph.
    UnknownFocusDomain(FocusDomainId),

    /// The claimed membership omits an ancestor or descendant, or contains an invalid ancestry cycle.
    IncompleteOwnedFocusTree(FocusDomainId),

    /// Initial admission attempted to remove focus domains instead of adding its forest.
    GraphRemovalDuringAdmission(FocusDomainId),

    /// A graph addition is already present in the root's ownership set.
    InvalidMembershipAddition(FocusDomainId),

    /// A graph removal does not belong to the root's current ownership set.
    InvalidMembershipRemoval(FocusDomainId),

    /// The captured current surface differs from the port's actual surface.
    ExpectedSurfaceMismatch {
        /// Surface supplied as the captured current binding.
        expected: SurfaceId,

        /// Surface currently recorded by the port.
        actual: SurfaceId,
    },

    /// The captured current focus domain differs from the port's actual binding.
    ExpectedFocusDomainMismatch {
        /// Focus domain supplied as the captured current binding.
        expected: FocusDomainId,

        /// Focus domain currently recorded by the port.
        actual: FocusDomainId,
    },

    /// The port revision no longer matches the captured membership candidate.
    StaleGeneration,

    /// Another prepared mutation already holds this port's lease.
    Busy,

    /// The port has already completed its terminal retirement.
    Retired,

    /// Removing the active current domain did not move graph focus to the replacement domain.
    ActiveReplacementMismatch {
        /// Replacement focus domain required by the current-binding change.
        expected: FocusDomainId,

        /// Active domain selected by the prepared graph mutation, if any.
        actual: Option<FocusDomainId>,
    },

    /// The graph's additions/removals do not match the required retirement ownership set.
    PreparedValueMismatch,

    /// A checked revision or preparation identity cannot advance.
    Exhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DomainGuardBinding {
    coordinator_identity:  u64,
    interaction_domain_id: InteractionDomainId,
    generation:            u64,
}

impl DomainGuardBinding {
    fn from_guard(guard: &DomainTransitionGuardToken) -> Self {
        Self {
            coordinator_identity:  guard.coordinator_identity(),
            interaction_domain_id: guard.interaction_domain_id(),
            generation:            guard.generation(),
        }
    }
}

#[derive(Debug)]
struct FocusBindingState {
    navigation_surface_id:                 SurfaceId,
    focus_domain_id:                       FocusDomainId,
    owned_focus_domains:                   HashSet<FocusDomainId>,
    generation:                            NavigationRootFocusBindingGeneration,
    last_preparation_identity:             u64,
    last_focus_graph_preparation_identity: Option<u64>,
    live_preparation:                      Option<u64>,
    retired:                               bool,
}

#[derive(Debug)]
struct FocusBindingPortInner {
    port_id:                                    NavigationRootFocusBindingPortId,
    root_id:                                    NavigationRootId,
    admission_preparation_identity:             u64,
    admission_focus_graph_preparation_identity: u64,
    coordinator_identity:                       u64,
    interaction_domain_id:                      InteractionDomainId,
    state:                                      RefCell<FocusBindingState>,
}

/// Shared owner of one root's current surface/focus binding and complete focus trees.
///
/// Clones refer to the same port instance and preparation lease. Guarded preparation
/// validates a candidate before reserving that lease; publication remains explicit.
/// The port does not itself mutate the focus graph, move input focus, register a root,
/// or publish compositor surfaces. Its application coordinator orders those owners.
#[derive(Debug, Clone)]
pub struct NavigationRootFocusBindingPort {
    inner: Rc<FocusBindingPortInner>,
}

impl NavigationRootFocusBindingPort {
    /// Prepare initial root/port binding data from one focus-graph addition candidate.
    ///
    /// Require the guard's interaction domain, additions only, a nonempty ownership set
    /// containing the current focus domain, and complete owned trees in the resulting graph.
    /// Capture the graph/guard identities without creating a live port or router claim.
    pub fn prepare_create_guarded<'a>(
        guard: &DomainTransitionGuardToken,
        prepared_root_id: NavigationRootId,
        focus_binding_port_id: NavigationRootFocusBindingPortId,
        initial_navigation_surface_id: SurfaceId,
        initial_focus_domain_id: FocusDomainId,
        prepared_initial_focus_graph_testimony: FocusDomainGraphMutationTestimony<'a>,
    ) -> Result<PreparedRootFocusBindingPortAdmission, NavigationRootFocusBindingError> {
        // Admission captures one guard and graph candidate without installing live ownership.
        let guard_binding = DomainGuardBinding::from_guard(guard);
        if prepared_initial_focus_graph_testimony.interaction_domain_id() != guard_binding.interaction_domain_id {
            return Err(NavigationRootFocusBindingError::WrongInteractionDomain {
                expected: guard_binding.interaction_domain_id,
                actual:   prepared_initial_focus_graph_testimony.interaction_domain_id(),
            });
        }

        // Initial admission adds its forest; removal belongs to a later lifecycle change.
        if let Some(domain_id) = prepared_initial_focus_graph_testimony.removals().first().copied() {
            return Err(NavigationRootFocusBindingError::GraphRemovalDuringAdmission(domain_id));
        }

        let owned_focus_domains = prepared_initial_focus_graph_testimony.additions().iter().copied().collect::<HashSet<_>>();
        if owned_focus_domains.is_empty() {
            return Err(NavigationRootFocusBindingError::EmptyOwnedFocusDomains);
        }

        // The current binding must be a member of the root's complete initial forest.
        if !owned_focus_domains.contains(&initial_focus_domain_id) {
            return Err(NavigationRootFocusBindingError::CurrentFocusDomainNotOwned(initial_focus_domain_id));
        }

        validate_complete_owned_trees(&owned_focus_domains, prepared_initial_focus_graph_testimony.parents_after())?;

        let preparation_identity = allocate_preparation_identity()?;

        Ok(PreparedRootFocusBindingPortAdmission {
            guard_binding,
            preparation_identity,
            focus_graph_preparation_identity: prepared_initial_focus_graph_testimony.preparation_identity(),
            root_id: prepared_root_id,
            port_id: focus_binding_port_id,
            navigation_surface_id: initial_navigation_surface_id,
            focus_domain_id: initial_focus_domain_id,
            owned_focus_domains,
        })
    }

    /// Create the live shared port from its prepared admission and the same guard binding.
    ///
    /// This publishes the port's initial association at revision one. It does not publish
    /// the separate graph or root-router association; the application coordinates those.
    ///
    /// # Panics
    ///
    /// Panics if the coordinator/domain/guard-generation binding changed since preparation.
    pub fn commit_create_guarded(guard: &DomainTransitionGuardToken, prepared: PreparedRootFocusBindingPortAdmission) -> Self {
        assert_eq!(prepared.guard_binding, DomainGuardBinding::from_guard(guard), "root focus-binding admission guard changed after preparation");

        Self {
            inner: Rc::new(FocusBindingPortInner {
                port_id:                                    prepared.port_id,
                root_id:                                    prepared.root_id,
                admission_preparation_identity:             prepared.preparation_identity,
                admission_focus_graph_preparation_identity: prepared.focus_graph_preparation_identity,
                coordinator_identity:                       prepared.guard_binding.coordinator_identity,
                interaction_domain_id:                      prepared.guard_binding.interaction_domain_id,
                state:                                      RefCell::new(FocusBindingState {
                    navigation_surface_id:                 prepared.navigation_surface_id,
                    focus_domain_id:                       prepared.focus_domain_id,
                    owned_focus_domains:                   prepared.owned_focus_domains,
                    generation:                            NavigationRootFocusBindingGeneration(1),
                    last_preparation_identity:             prepared.preparation_identity,
                    last_focus_graph_preparation_identity: Some(prepared.focus_graph_preparation_identity),
                    live_preparation:                      None,
                    retired:                               false,
                }),
            }),
        }
    }

    /// Read the caller-visible identity assigned to this port.
    pub fn port_id(&self) -> NavigationRootFocusBindingPortId {
        self.inner.port_id
    }

    /// Read the navigation root whose binding this port owns.
    pub fn root_id(&self) -> NavigationRootId {
        self.inner.root_id
    }

    /// Read the interaction domain captured when this port was admitted.
    pub fn interaction_domain_id(&self) -> InteractionDomainId {
        self.inner.interaction_domain_id
    }

    /// Try to capture a stable port identity/revision without blocking on its state.
    ///
    /// Return `Retry` for an unavailable borrow, live preparation, or retired port. A stable
    /// candidate is an observation to revalidate, not a held preparation lease.
    pub fn candidate_identity(&self) -> NavigationRootFocusBindingCandidate {
        // Candidate collection yields Retry when a mutable borrow prevents observation.
        let Ok(state) = self.inner.state.try_borrow() else {
            return NavigationRootFocusBindingCandidate::Retry;
        };

        // Busy and retired ports cannot supply a stable route candidate.
        if state.live_preparation.is_some() || state.retired {
            return NavigationRootFocusBindingCandidate::Retry;
        }

        NavigationRootFocusBindingCandidate::Stable(NavigationRootFocusBindingCandidateIdentity {
            focus_binding_port_id: self.inner.port_id,
            generation:            state.generation,
        })
    }

    /// Copy the current association and complete owned-domain set under a matching guard.
    ///
    /// Reject a mismatched coordinator/domain, retired port, or active preparation. The
    /// returned snapshot owns its data and does not retain the state borrow.
    pub fn snapshot_guarded(&self, guard: &DomainTransitionGuardToken) -> Result<NavigationRootFocusBindingSnapshot, NavigationRootFocusBindingError> {
        self.validate_guard(guard)?;
        let state = self.inner.state.borrow();

        if state.retired {
            return Err(NavigationRootFocusBindingError::Retired);
        }

        // A live successor lease excludes stable snapshot observations.
        if state.live_preparation.is_some() {
            return Err(NavigationRootFocusBindingError::Busy);
        }

        Ok(NavigationRootFocusBindingSnapshot {
            focus_binding_port_id: self.inner.port_id,
            navigation_surface_id: state.navigation_surface_id,
            focus_domain_id:       state.focus_domain_id,
            owned_focus_domains:   state.owned_focus_domains.clone(),
            generation:            state.generation,
        })
    }

    fn snapshot_candidate(&self, expected: NavigationRootFocusBindingCandidateIdentity) -> Option<NavigationRootFocusBindingSnapshot> {
        // Revalidate the observed identity and revision without acquiring a blocking borrow.
        let state = self.inner.state.try_borrow().ok()?;
        if state.live_preparation.is_some() || state.retired || self.inner.port_id != expected.focus_binding_port_id || state.generation != expected.generation
        {
            return None;
        }

        Some(NavigationRootFocusBindingSnapshot {
            focus_binding_port_id: self.inner.port_id,
            navigation_surface_id: state.navigation_surface_id,
            focus_domain_id:       state.focus_domain_id,
            owned_focus_domains:   state.owned_focus_domains.clone(),
            generation:            state.generation,
        })
    }

    /// Prepare a new current surface/focus pair within the existing owned-domain set.
    ///
    /// Require the matching guard, live unleased port and expected current surface. Capture
    /// the current focus domain/revision, validate the successor domain's membership, and
    /// reserve an exclusive preparation lease without publishing the replacement.
    pub fn prepare_replace_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        expected_surface: SurfaceId,
        next_surface: SurfaceId,
        next_focus_domain: FocusDomainId,
    ) -> Result<PreparedRootFocusBindingReplacement, NavigationRootFocusBindingError> {
        self.validate_guard(guard)?;
        let mut state = self.inner.state.borrow_mut();
        self.validate_mutable_state(&state)?;

        // Replacement is bound to the port's current surface, not a caller-inferred route.
        if state.navigation_surface_id != expected_surface {
            return Err(NavigationRootFocusBindingError::ExpectedSurfaceMismatch {
                expected: expected_surface,
                actual:   state.navigation_surface_id,
            });
        }

        // Replacing the current pair cannot silently transfer domain ownership.
        if !state.owned_focus_domains.contains(&next_focus_domain) {
            return Err(NavigationRootFocusBindingError::CurrentFocusDomainNotOwned(next_focus_domain));
        }

        let next_generation = state.generation.checked_next().ok_or(NavigationRootFocusBindingError::Exhausted)?;
        let preparation_identity = allocate_preparation_identity()?;

        state.live_preparation = Some(preparation_identity);

        Ok(PreparedRootFocusBindingReplacement {
            port: self.clone(),
            guard_binding: DomainGuardBinding::from_guard(guard),
            preparation_identity,
            expected_generation: state.generation,
            next_generation,
            expected_surface,
            expected_focus_domain: state.focus_domain_id,
            next_surface,
            next_focus_domain,
            completed: false,
        })
    }

    /// Publish the validated current-pair replacement and advance the port revision once.
    ///
    /// The graph, domain input focus, router and compositor are separate owners; this method
    /// updates only the port after their coordinating transaction has prepared its work.
    ///
    /// # Panics
    ///
    /// Panics for another port instance, changed guard binding, lost lease, changed revision,
    /// or a current surface/focus pair that no longer matches the preparation.
    pub fn commit_replace_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedRootFocusBindingReplacement) {
        self.assert_prepared_port(&prepared.port);
        assert_eq!(prepared.guard_binding, DomainGuardBinding::from_guard(guard), "root focus-binding replacement guard changed after preparation");

        let mut state = self.inner.state.borrow_mut();
        assert_eq!(state.live_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.generation, prepared.expected_generation);
        assert_eq!(state.navigation_surface_id, prepared.expected_surface);
        assert_eq!(state.focus_domain_id, prepared.expected_focus_domain);

        // Publish the captured successor pair and consume only this preparation lease.
        state.navigation_surface_id = prepared.next_surface;
        state.focus_domain_id = prepared.next_focus_domain;
        state.generation = prepared.next_generation;
        state.last_preparation_identity = prepared.preparation_identity;
        state.last_focus_graph_preparation_identity = None;
        state.live_preparation = None;
        prepared.completed = true;
    }

    /// Prepare complete owned-domain membership and an optional current-pair replacement.
    ///
    /// Apply only the supplied graph's removals/additions, require the captured port revision
    /// and complete nonempty resulting trees, and validate both expected binding values when
    /// a replacement is supplied. Removing an active current domain requires the graph's
    /// next active domain to match that replacement. Reserve the lease only after validation;
    /// this operation does not publish the graph or the port's successor state.
    pub fn prepare_owned_domain_change_guarded<'a>(
        &self,
        guard: &DomainTransitionGuardToken,
        expected_generation: NavigationRootFocusBindingGeneration,
        graph_testimony: FocusDomainGraphMutationTestimony<'a>,
        optional_current_binding_replacement: Option<NavigationRootFocusBindingReplacement>,
    ) -> Result<PreparedRootOwnedFocusDomainChange, NavigationRootFocusBindingError> {
        self.validate_guard(guard)?;

        if graph_testimony.interaction_domain_id() != self.inner.interaction_domain_id {
            return Err(NavigationRootFocusBindingError::WrongInteractionDomain {
                expected: self.inner.interaction_domain_id,
                actual:   graph_testimony.interaction_domain_id(),
            });
        }

        let mut state = self.inner.state.borrow_mut();
        self.validate_mutable_state(&state)?;

        if state.generation != expected_generation {
            return Err(NavigationRootFocusBindingError::StaleGeneration);
        }

        // Build and validate the entire successor ownership set before reserving its lease.
        let before_owned_focus_domains = state.owned_focus_domains.clone();
        let mut after_owned_focus_domains = before_owned_focus_domains.clone();
        for domain_id in graph_testimony.removals() {
            if !after_owned_focus_domains.remove(domain_id) {
                return Err(NavigationRootFocusBindingError::InvalidMembershipRemoval(*domain_id));
            }
        }

        for domain_id in graph_testimony.additions() {
            if !after_owned_focus_domains.insert(*domain_id) {
                return Err(NavigationRootFocusBindingError::InvalidMembershipAddition(*domain_id));
            }
        }

        // A live root retains at least one complete focus tree until explicit retirement.
        if after_owned_focus_domains.is_empty() {
            return Err(NavigationRootFocusBindingError::EmptyOwnedFocusDomains);
        }

        validate_complete_owned_trees(&after_owned_focus_domains, graph_testimony.parents_after())?;

        let (next_surface, next_focus_domain) = match optional_current_binding_replacement {
            Some(replacement) => {
                if replacement.expected_surface != state.navigation_surface_id {
                    return Err(NavigationRootFocusBindingError::ExpectedSurfaceMismatch {
                        expected: replacement.expected_surface,
                        actual:   state.navigation_surface_id,
                    });
                }

                // Surface and focus are separate captured expectations.
                if replacement.expected_focus_domain != state.focus_domain_id {
                    return Err(NavigationRootFocusBindingError::ExpectedFocusDomainMismatch {
                        expected: replacement.expected_focus_domain,
                        actual:   state.focus_domain_id,
                    });
                }

                // The proposed current domain must survive in the successor owned set.
                if !after_owned_focus_domains.contains(&replacement.next_focus_domain) {
                    return Err(NavigationRootFocusBindingError::CurrentFocusDomainNotOwned(replacement.next_focus_domain));
                }

                // Retiring active focus must land on the same domain as the new current binding.
                if graph_testimony.removals().contains(&state.focus_domain_id)
                    && graph_testimony.active_focus_domain_before() == Some(state.focus_domain_id)
                    && graph_testimony.active_focus_domain_after() != Some(replacement.next_focus_domain)
                {
                    return Err(NavigationRootFocusBindingError::ActiveReplacementMismatch {
                        expected: replacement.next_focus_domain,
                        actual:   graph_testimony.active_focus_domain_after(),
                    });
                }

                (replacement.next_surface, replacement.next_focus_domain)
            }
            None => {
                if !after_owned_focus_domains.contains(&state.focus_domain_id) {
                    return Err(NavigationRootFocusBindingError::CurrentFocusDomainNotOwned(state.focus_domain_id));
                }
                (state.navigation_surface_id, state.focus_domain_id)
            }
        };

        let next_generation = state.generation.checked_next().ok_or(NavigationRootFocusBindingError::Exhausted)?;
        let preparation_identity = allocate_preparation_identity()?;

        state.live_preparation = Some(preparation_identity);

        Ok(PreparedRootOwnedFocusDomainChange {
            port: self.clone(),
            guard_binding: DomainGuardBinding::from_guard(guard),
            preparation_identity,
            focus_graph_preparation_identity: graph_testimony.preparation_identity(),
            expected_generation,
            next_generation,
            before_owned_focus_domains,
            after_owned_focus_domains,
            next_surface,
            next_focus_domain,
            completed: false,
        })
    }

    /// Publish the prepared complete membership/current binding and advance its revision.
    ///
    /// Retain the graph preparation identity for router-side testimony checks. Graph and
    /// focus publication stay with their existing coordinator-owned operations.
    ///
    /// # Panics
    ///
    /// Panics for another port, changed guard binding, lost lease, changed revision, or an
    /// owned-domain set that differs from the captured preimage.
    pub fn commit_owned_domain_change_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedRootOwnedFocusDomainChange) {
        self.assert_prepared_port(&prepared.port);
        assert_eq!(prepared.guard_binding, DomainGuardBinding::from_guard(guard), "root-owned focus-domain change guard changed after preparation");

        let mut state = self.inner.state.borrow_mut();
        assert_eq!(state.live_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.generation, prepared.expected_generation);
        assert_eq!(state.owned_focus_domains, prepared.before_owned_focus_domains);

        // Graph identity and complete ownership move together in this port publication.
        state.owned_focus_domains = prepared.after_owned_focus_domains.clone();
        state.navigation_surface_id = prepared.next_surface;
        state.focus_domain_id = prepared.next_focus_domain;
        state.generation = prepared.next_generation;
        state.last_preparation_identity = prepared.preparation_identity;
        state.last_focus_graph_preparation_identity = Some(prepared.focus_graph_preparation_identity);
        state.live_preparation = None;
        prepared.completed = true;
    }

    /// Prepare retirement against a graph candidate removing exactly this root's domains.
    ///
    /// Require the matching guard, a live unleased port, no graph additions and an exact
    /// removal-set match. Whole-domain retirement uses its separate internal superset path.
    /// Preparation reserves a lease while leaving the live binding and membership intact.
    pub fn prepare_retire_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        graph_testimony: FocusDomainGraphMutationTestimony<'_>,
    ) -> Result<PreparedRootFocusBindingRetirement, NavigationRootFocusBindingError> {
        self.prepare_retire_inner(guard, graph_testimony, true)
    }

    pub(crate) fn prepare_retire_for_domain_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        graph_testimony: FocusDomainGraphMutationTestimony<'_>,
    ) -> Result<PreparedRootFocusBindingRetirement, NavigationRootFocusBindingError> {
        self.prepare_retire_inner(guard, graph_testimony, false)
    }

    fn prepare_retire_inner(
        &self,
        guard: &DomainTransitionGuardToken,
        graph_testimony: FocusDomainGraphMutationTestimony<'_>,
        require_exact_graph: bool,
    ) -> Result<PreparedRootFocusBindingRetirement, NavigationRootFocusBindingError> {
        self.validate_guard(guard)?;

        if graph_testimony.interaction_domain_id() != self.inner.interaction_domain_id {
            return Err(NavigationRootFocusBindingError::WrongInteractionDomain {
                expected: self.inner.interaction_domain_id,
                actual:   graph_testimony.interaction_domain_id(),
            });
        }

        let mut state = self.inner.state.borrow_mut();
        self.validate_mutable_state(&state)?;
        let retiring_domains = graph_testimony.removals().iter().copied().collect::<HashSet<_>>();

        // Root retirement is exact; domain retirement can remove a complete superset.
        if !graph_testimony.additions().is_empty()
            || (require_exact_graph && retiring_domains != state.owned_focus_domains)
            || (!require_exact_graph && !state.owned_focus_domains.is_subset(&retiring_domains))
        {
            return Err(NavigationRootFocusBindingError::PreparedValueMismatch);
        }

        let next_generation = state.generation.checked_next().ok_or(NavigationRootFocusBindingError::Exhausted)?;
        let preparation_identity = allocate_preparation_identity()?;

        state.live_preparation = Some(preparation_identity);

        Ok(PreparedRootFocusBindingRetirement {
            port: self.clone(),
            guard_binding: DomainGuardBinding::from_guard(guard),
            preparation_identity,
            focus_graph_preparation_identity: graph_testimony.preparation_identity(),
            expected_generation: state.generation,
            next_generation,
            navigation_surface_id: state.navigation_surface_id,
            focus_domain_id: state.focus_domain_id,
            owned_focus_domains: state.owned_focus_domains.clone(),
            completed: false,
        })
    }

    /// Commit terminal port retirement and advance the checked revision once.
    ///
    /// Clear its owned-domain set and mark this shared port retired. The coordinating owner
    /// removes graph, focus and router claims through their separate prepared operations.
    ///
    /// # Panics
    ///
    /// Panics for another port, changed guard binding, lost lease, changed revision, or a
    /// current association/ownership set that differs from the captured retirement.
    pub fn commit_retire_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedRootFocusBindingRetirement) {
        self.assert_prepared_port(&prepared.port);
        assert_eq!(prepared.guard_binding, DomainGuardBinding::from_guard(guard), "root focus-binding retirement guard changed after preparation");

        let mut state = self.inner.state.borrow_mut();
        assert_eq!(state.live_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.generation, prepared.expected_generation);
        assert_eq!(state.navigation_surface_id, prepared.navigation_surface_id);
        assert_eq!(state.focus_domain_id, prepared.focus_domain_id);
        assert_eq!(state.owned_focus_domains, prepared.owned_focus_domains);

        // Retirement releases membership permanently for this shared port instance.
        state.owned_focus_domains.clear();
        state.generation = prepared.next_generation;
        state.last_preparation_identity = prepared.preparation_identity;
        state.last_focus_graph_preparation_identity = Some(prepared.focus_graph_preparation_identity);
        state.live_preparation = None;
        state.retired = true;
        prepared.completed = true;
    }

    fn validate_guard(&self, guard: &DomainTransitionGuardToken) -> Result<(), NavigationRootFocusBindingError> {
        if guard.coordinator_identity() != self.inner.coordinator_identity {
            return Err(NavigationRootFocusBindingError::GuardMismatch);
        }

        if guard.interaction_domain_id() != self.inner.interaction_domain_id {
            return Err(NavigationRootFocusBindingError::WrongInteractionDomain {
                expected: self.inner.interaction_domain_id,
                actual:   guard.interaction_domain_id(),
            });
        }
        Ok(())
    }

    fn validate_mutable_state(&self, state: &FocusBindingState) -> Result<(), NavigationRootFocusBindingError> {
        // Retirement is terminal; it cannot be treated as a temporary busy lease.
        if state.retired {
            return Err(NavigationRootFocusBindingError::Retired);
        }

        // An unpublished successor keeps mutation admission exclusive.
        if state.live_preparation.is_some() {
            return Err(NavigationRootFocusBindingError::Busy);
        }
        Ok(())
    }

    fn assert_prepared_port(&self, prepared: &Self) {
        assert!(Rc::ptr_eq(&self.inner, &prepared.inner), "prepared root focus-binding value belongs to another port");
    }
}

/// Unpublished initial binding validated against one prepared focus-graph addition.
///
/// Contains the captured root/port/guard and complete initial ownership set. It has not
/// created a live port or registered a router association; dropping it publishes neither.
#[derive(Debug)]
pub struct PreparedRootFocusBindingPortAdmission {
    guard_binding:                    DomainGuardBinding,
    preparation_identity:             u64,
    focus_graph_preparation_identity: u64,
    root_id:                          NavigationRootId,
    port_id:                          NavigationRootFocusBindingPortId,
    navigation_surface_id:            SurfaceId,
    focus_domain_id:                  FocusDomainId,
    owned_focus_domains:              HashSet<FocusDomainId>,
}

impl PreparedRootFocusBindingPortAdmission {
    /// Borrow exact admission testimony while retaining this unpublished owner value.
    pub fn testimony(&self) -> PreparedRootFocusBindingPortAdmissionTestimony<'_> {
        PreparedRootFocusBindingPortAdmissionTestimony {
            guard_binding:                    self.guard_binding,
            preparation_identity:             self.preparation_identity,
            focus_graph_preparation_identity: self.focus_graph_preparation_identity,
            root_id:                          self.root_id,
            port_id:                          self.port_id,
            navigation_surface_id:            self.navigation_surface_id,
            focus_domain_id:                  self.focus_domain_id,
            owned_focus_domains:              &self.owned_focus_domains,
        }
    }
}

/// Borrowed testimony of one unpublished focus-binding port admission.
///
/// Carries the exact guard, root/port, preparation and focus-graph identities plus its
/// initial association and owned domains. Copying it grants no commit capability.
#[derive(Debug, Clone, Copy)]
pub struct PreparedRootFocusBindingPortAdmissionTestimony<'a> {
    guard_binding:                    DomainGuardBinding,
    preparation_identity:             u64,
    focus_graph_preparation_identity: u64,
    root_id:                          NavigationRootId,
    port_id:                          NavigationRootFocusBindingPortId,
    navigation_surface_id:            SurfaceId,
    focus_domain_id:                  FocusDomainId,
    owned_focus_domains:              &'a HashSet<FocusDomainId>,
}

/// Exclusive candidate for replacing a port's current surface/focus association.
///
/// The current membership set is retained. Dropping this value before commit releases
/// only its matching preparation lease and leaves the published association unchanged.
#[derive(Debug)]
pub struct PreparedRootFocusBindingReplacement {
    port:                  NavigationRootFocusBindingPort,
    guard_binding:         DomainGuardBinding,
    preparation_identity:  u64,
    expected_generation:   NavigationRootFocusBindingGeneration,
    next_generation:       NavigationRootFocusBindingGeneration,
    expected_surface:      SurfaceId,
    expected_focus_domain: FocusDomainId,
    next_surface:          SurfaceId,
    next_focus_domain:     FocusDomainId,
    completed:             bool,
}

impl PreparedRootFocusBindingReplacement {
    /// Borrow exact replacement testimony without consuming or publishing this candidate.
    pub fn testimony(&self) -> PreparedRootFocusBindingReplacementTestimony<'_> {
        PreparedRootFocusBindingReplacementTestimony {
            port:                  &self.port,
            guard_binding:         self.guard_binding,
            preparation_identity:  self.preparation_identity,
            expected_generation:   self.expected_generation,
            next_generation:       self.next_generation,
            expected_surface:      self.expected_surface,
            expected_focus_domain: self.expected_focus_domain,
            next_surface:          self.next_surface,
            next_focus_domain:     self.next_focus_domain,
        }
    }
}

/// Borrowed testimony of one exact prepared surface/focus binding replacement.
///
/// Binds its port instance, guard, preparation identity, old/new revisions and both
/// associations. It cannot outlive its prepared owner or publish the replacement.
#[derive(Debug, Clone, Copy)]
pub struct PreparedRootFocusBindingReplacementTestimony<'a> {
    port:                  &'a NavigationRootFocusBindingPort,
    guard_binding:         DomainGuardBinding,
    preparation_identity:  u64,
    expected_generation:   NavigationRootFocusBindingGeneration,
    next_generation:       NavigationRootFocusBindingGeneration,
    expected_surface:      SurfaceId,
    expected_focus_domain: FocusDomainId,
    next_surface:          SurfaceId,
    next_focus_domain:     FocusDomainId,
}

impl Drop for PreparedRootFocusBindingReplacement {
    fn drop(&mut self) {
        if !self.completed {
            release_port_preparation(&self.port, self.preparation_identity);
        }
    }
}

/// Exclusive candidate for changing a root's complete owned focus-domain membership.
///
/// Retains the graph preparation identity, old/next ownership sets and resulting current
/// binding. Drop abandons only this port lease; graph publication belongs to its owner.
#[derive(Debug)]
pub struct PreparedRootOwnedFocusDomainChange {
    port:                             NavigationRootFocusBindingPort,
    guard_binding:                    DomainGuardBinding,
    preparation_identity:             u64,
    focus_graph_preparation_identity: u64,
    expected_generation:              NavigationRootFocusBindingGeneration,
    next_generation:                  NavigationRootFocusBindingGeneration,
    before_owned_focus_domains:       HashSet<FocusDomainId>,
    after_owned_focus_domains:        HashSet<FocusDomainId>,
    next_surface:                     SurfaceId,
    next_focus_domain:                FocusDomainId,
    completed:                        bool,
}

impl PreparedRootOwnedFocusDomainChange {
    /// Borrow the old/next membership and exact graph/port preparation identities.
    pub fn testimony(&self) -> PreparedRootOwnedFocusDomainChangeTestimony<'_> {
        PreparedRootOwnedFocusDomainChangeTestimony {
            guard_binding:                    self.guard_binding,
            preparation_identity:             self.preparation_identity,
            focus_graph_preparation_identity: self.focus_graph_preparation_identity,
            port_id:                          self.port.inner.port_id,
            root_id:                          self.port.inner.root_id,
            expected_generation:              self.expected_generation,
            next_generation:                  self.next_generation,
            before_owned_focus_domains:       &self.before_owned_focus_domains,
            after_owned_focus_domains:        &self.after_owned_focus_domains,
            next_surface:                     self.next_surface,
            next_focus_domain:                self.next_focus_domain,
        }
    }
}

impl Drop for PreparedRootOwnedFocusDomainChange {
    fn drop(&mut self) {
        if !self.completed {
            release_port_preparation(&self.port, self.preparation_identity);
        }
    }
}

/// Borrowed testimony of a complete prepared focus-domain membership change.
///
/// Copies exact guard/root/port/revision and graph identities while borrowing the old
/// and next ownership sets. It neither publishes the graph nor advances the port.
#[derive(Debug, Clone, Copy)]
pub struct PreparedRootOwnedFocusDomainChangeTestimony<'a> {
    guard_binding:                    DomainGuardBinding,
    preparation_identity:             u64,
    focus_graph_preparation_identity: u64,
    port_id:                          NavigationRootFocusBindingPortId,
    root_id:                          NavigationRootId,
    expected_generation:              NavigationRootFocusBindingGeneration,
    next_generation:                  NavigationRootFocusBindingGeneration,
    before_owned_focus_domains:       &'a HashSet<FocusDomainId>,
    after_owned_focus_domains:        &'a HashSet<FocusDomainId>,
    next_surface:                     SurfaceId,
    next_focus_domain:                FocusDomainId,
}

/// Exclusive candidate for retiring a live root-focus binding.
///
/// Retains the current binding, complete owned domains and matching graph-removal
/// identity. Drop releases its lease; successful explicit commit marks the port retired.
#[derive(Debug)]
pub struct PreparedRootFocusBindingRetirement {
    port:                             NavigationRootFocusBindingPort,
    guard_binding:                    DomainGuardBinding,
    preparation_identity:             u64,
    focus_graph_preparation_identity: u64,
    expected_generation:              NavigationRootFocusBindingGeneration,
    next_generation:                  NavigationRootFocusBindingGeneration,
    navigation_surface_id:            SurfaceId,
    focus_domain_id:                  FocusDomainId,
    owned_focus_domains:              HashSet<FocusDomainId>,
    completed:                        bool,
}

impl PreparedRootFocusBindingRetirement {
    /// Borrow the complete retiring association, ownership set and preparation identities.
    pub fn testimony(&self) -> PreparedRootFocusBindingRetirementTestimony<'_> {
        PreparedRootFocusBindingRetirementTestimony {
            guard_binding:                    self.guard_binding,
            preparation_identity:             self.preparation_identity,
            focus_graph_preparation_identity: self.focus_graph_preparation_identity,
            port_id:                          self.port.inner.port_id,
            root_id:                          self.port.inner.root_id,
            generation:                       self.expected_generation,
            next_generation:                  self.next_generation,
            navigation_surface_id:            self.navigation_surface_id,
            focus_domain_id:                  self.focus_domain_id,
            owned_focus_domains:              &self.owned_focus_domains,
        }
    }
}

impl Drop for PreparedRootFocusBindingRetirement {
    fn drop(&mut self) {
        if !self.completed {
            release_port_preparation(&self.port, self.preparation_identity);
        }
    }
}

/// Borrowed testimony of a prepared root-focus binding retirement.
///
/// Binds the exact port/root/guard, graph-removal identity, revisions and retiring
/// association/membership. It is not a capability to remove routing or focus claims.
#[derive(Debug, Clone, Copy)]
pub struct PreparedRootFocusBindingRetirementTestimony<'a> {
    guard_binding:                    DomainGuardBinding,
    preparation_identity:             u64,
    focus_graph_preparation_identity: u64,
    port_id:                          NavigationRootFocusBindingPortId,
    root_id:                          NavigationRootId,
    generation:                       NavigationRootFocusBindingGeneration,
    next_generation:                  NavigationRootFocusBindingGeneration,
    navigation_surface_id:            SurfaceId,
    focus_domain_id:                  FocusDomainId,
    owned_focus_domains:              &'a HashSet<FocusDomainId>,
}

fn release_port_preparation(port: &NavigationRootFocusBindingPort, preparation_identity: u64) {
    let mut state = port.inner.state.borrow_mut();
    if state.live_preparation == Some(preparation_identity) {
        state.live_preparation = None;
    }
}

fn validate_complete_owned_trees(
    owned: &HashSet<FocusDomainId>,
    parents: &HashMap<FocusDomainId, Option<FocusDomainId>>,
) -> Result<(), NavigationRootFocusBindingError> {
    // Ownership includes every ancestor and must form complete, acyclic trees.
    for domain_id in owned {
        if !parents.contains_key(domain_id) {
            return Err(NavigationRootFocusBindingError::UnknownFocusDomain(*domain_id));
        }

        let mut cursor = *domain_id;
        let mut visited = HashSet::new();

        while let Some(parent) = parents.get(&cursor).copied().flatten() {
            if !visited.insert(cursor) {
                return Err(NavigationRootFocusBindingError::IncompleteOwnedFocusTree(*domain_id));
            }

            if !owned.contains(&parent) {
                return Err(NavigationRootFocusBindingError::IncompleteOwnedFocusTree(*domain_id));
            }

            cursor = parent;
        }
    }

    // Reject unclaimed descendants too; a root cannot retain only part of its tree.
    for candidate in parents.keys().copied().filter(|id| !owned.contains(id)) {
        let mut cursor = candidate;
        let mut visited = HashSet::new();

        while let Some(parent) = parents.get(&cursor).copied().flatten() {
            if !visited.insert(cursor) {
                break;
            }

            if owned.contains(&parent) {
                return Err(NavigationRootFocusBindingError::IncompleteOwnedFocusTree(candidate));
            }

            cursor = parent;
        }
    }

    Ok(())
}

static NEXT_PREPARATION_IDENTITY: AtomicU64 = AtomicU64::new(1);

fn allocate_preparation_identity() -> Result<u64, NavigationRootFocusBindingError> {
    NEXT_PREPARATION_IDENTITY
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1))
        .map_err(|_| NavigationRootFocusBindingError::Exhausted)
}

/// Checked published revision of one interaction domain's navigation routing state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NavigationRoutingGeneration(u64);

impl NavigationRoutingGeneration {
    /// Read the captured published router revision.
    pub const fn get(self) -> u64 {
        self.0
    }

    fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

/// Visibility phase of one domain's combined router publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationRoutingSnapshotPhase {
    /// Published state may be observed; a pending preparation can still exclude mutation.
    Stable,

    /// Combined publication is in progress and route candidates must retry.
    Committing,
}

/// Directed source/target pair stored in the strict LIFO delegation stack.
///
/// Returning consumes the same pair; it does not reverse or reinterpret navigation
/// history and does not choose another root implicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelegationFrame {
    /// Root suspended by this stored delegation edge.
    pub source_root: NavigationRootId,

    /// Root selected by this stored delegation edge.
    pub target_root: NavigationRootId,
}

#[derive(Debug, Clone)]
struct NavigationRootBinding {
    overlay_owner_id:   OverlayOwnerId,
    focus_binding_port: NavigationRootFocusBindingPort,
    routable:           bool,
}

#[derive(Debug)]
struct InteractionDomainNavigationState {
    roots:                     HashMap<NavigationRootId, NavigationRootBinding>,
    focus_binding_port_claims: HashMap<NavigationRootFocusBindingPortId, NavigationRootId>,
    focus_domain_claims:       HashMap<FocusDomainId, NavigationRootId>,
    primed_root:               Option<NavigationRootId>,
    delegation_stack:          Vec<DelegationFrame>,
    state_generation:          NavigationRoutingGeneration,
    snapshot_phase:            NavigationRoutingSnapshotPhase,
    pending_preparation:       Option<u64>,
    eligibility_lease:         Option<Rc<Cell<bool>>>,
}

impl InteractionDomainNavigationState {
    fn new() -> Self {
        Self {
            roots:                     HashMap::new(),
            focus_binding_port_claims: HashMap::new(),
            focus_domain_claims:       HashMap::new(),
            primed_root:               None,
            delegation_stack:          Vec::new(),
            state_generation:          NavigationRoutingGeneration(1),
            snapshot_phase:            NavigationRoutingSnapshotPhase::Stable,
            pending_preparation:       None,
            eligibility_lease:         None,
        }
    }

    fn effective_root(&self) -> Option<NavigationRootId> {
        self.delegation_stack.last().map(|frame| frame.target_root).or(self.primed_root)
    }

    fn root_is_suspended(&self, root_id: NavigationRootId) -> bool {
        self.delegation_stack.iter().any(|frame| frame.source_root == root_id)
    }

    fn release_expired_lease(&mut self) {
        if self.eligibility_lease.as_ref().is_some_and(|lease| !lease.get()) {
            self.eligibility_lease = None;
        }
    }

    fn prepare_mutation(&mut self) -> Result<(), NavigationDomainRouterError> {
        self.release_expired_lease();
        if self.snapshot_phase != NavigationRoutingSnapshotPhase::Stable
            || self.pending_preparation.is_some()
            || self.eligibility_lease.as_ref().is_some_and(|lease| lease.get())
        {
            return Err(NavigationDomainRouterError::Busy);
        }
        Ok(())
    }
}

#[derive(Debug)]
struct NavigationDomainRouterInner {
    coordinator: OverlayDomainCoordinator,
    domains:     RefCell<HashMap<InteractionDomainId, InteractionDomainNavigationState>>,
}

/// Shared router for root associations, focus claims, priming and LIFO delegation.
///
/// Clones share the same coordinator-bound domain state. Guarded preparation reserves
/// a domain lease without publishing successor claims or routing. Prepared publication
/// uses begin, any required apply stages, then finish under the same live domain guard.
///
/// Before begin, dropping a prepared value releases only its matching reservation.
/// After begin, route snapshots retry and the coordinating owner must finish the exact
/// sequence: Drop does not roll back a publication that has entered Committing.
/// Graph, input focus, overlay owners, navigation hosts and surfaces keep their own
/// prepared operations; this router does not infer their policy or publish for them.
#[derive(Debug, Clone)]
pub struct NavigationDomainRouter {
    inner: Rc<NavigationDomainRouterInner>,
}

/// Refusal to register, observe, prepare or mutate a domain's navigation routing state.
///
/// Identity/ownership, graph testimony, captured revisions, delegation eligibility and
/// busy admission remain distinct from overlay-coordinator failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationDomainRouterError {
    /// The selected interaction domain is not registered at the required owner.
    UnknownInteractionDomain(InteractionDomainId),

    /// The interaction domain already has router state.
    DuplicateInteractionDomain(InteractionDomainId),

    /// The domain still contains navigation state requiring retirement.
    DomainNotEmpty(InteractionDomainId),

    /// The root is absent or not eligible for the requested root operation.
    UnknownRoot(NavigationRootId),

    /// The root ID is already associated within this router.
    DuplicateRoot(NavigationRootId),

    /// The overlay owner is already associated with a root.
    DuplicateOverlayOwner(OverlayOwnerId),

    /// The selected domain has no root association for this overlay owner.
    UnknownOverlayOwner(OverlayOwnerId),

    /// The focus-binding port ID already has a root claim.
    DuplicateFocusBindingPort(NavigationRootFocusBindingPortId),

    /// A requested focus domain already has a router ownership claim.
    DuplicateFocusDomain(FocusDomainId),

    /// The snapshot or testimony does not share the operation's guard/domain binding.
    RootDomainMismatch,

    /// Prepared identity, association, ownership or captured preimage does not match.
    PreparedValueMismatch,

    /// Graph preparation identity or additions/removals differ from the port testimony.
    FocusGraphMismatch,

    /// Captured routing, port or delegation state no longer matches the current state.
    StaleGeneration,

    /// The root is suspended by an active delegation frame.
    SuspendedRoot(NavigationRootId),

    /// A root cannot be primed while delegation is active.
    DelegationActive,

    /// There is no top delegation frame to return through.
    DelegationUnavailable,

    /// The requested source is not the domain's current effective root.
    InvalidDelegationSource {
        /// Effective source root required by the domain, if any.
        expected: Option<NavigationRootId>,

        /// Source root supplied by the caller.
        actual: NavigationRootId,
    },

    /// The destination would repeat a root in the active delegation chain.
    DelegationCycle(NavigationRootId),

    /// The requested root or focus binding cannot currently provide an eligible route.
    RoutingUnavailable,

    /// Publication, another preparation or an eligibility lease excludes this operation.
    Busy,

    /// A checked routing revision or preparation identity cannot advance.
    Exhausted,

    /// The overlay/domain coordinator refused its part of the operation.
    Overlay(OverlayDomainError),
}

/// Prepared admission of one root association and its focus/port ownership claims.
///
/// Requires the captured port admission, graph candidate and overlay registration to
/// match during publication. Drop releases the router lease only before begin;
/// a begun admission must complete its apply and finish sequence.
#[derive(Debug)]
pub struct PreparedRootAssociation {
    router:                             NavigationDomainRouter,
    guard_binding:                      DomainGuardBinding,
    preparation_identity:               u64,
    focus_binding_preparation_identity: u64,
    focus_graph_preparation_identity:   u64,
    root_id:                            NavigationRootId,
    overlay_owner_id:                   OverlayOwnerId,
    focus_binding_port_id:              NavigationRootFocusBindingPortId,
    navigation_surface_id:              SurfaceId,
    focus_domain_id:                    FocusDomainId,
    owned_focus_domains:                HashSet<FocusDomainId>,
    expected_generation:                NavigationRoutingGeneration,
    next_generation:                    NavigationRoutingGeneration,
    begun:                              bool,
    applied:                            bool,
    completed:                          bool,
}

/// Router half of a prepared navigation/current-focus-binding replacement.
///
/// Finish validates the exact committed successor port before advancing routing once.
/// Drop abandons the reservation only before begin; begun publication is not rolled back.
#[derive(Debug)]
pub struct PreparedRoutedNavigationRouterCommit {
    router:                             NavigationDomainRouter,
    guard_binding:                      DomainGuardBinding,
    preparation_identity:               u64,
    root_id:                            NavigationRootId,
    focus_binding_port:                 NavigationRootFocusBindingPort,
    focus_binding_preparation_identity: u64,
    expected_port_generation:           NavigationRootFocusBindingGeneration,
    next_port_generation:               NavigationRootFocusBindingGeneration,
    next_surface:                       SurfaceId,
    next_focus_domain:                  FocusDomainId,
    expected_router_generation:         NavigationRoutingGeneration,
    next_router_generation:             NavigationRoutingGeneration,
    begun:                              bool,
    completed:                          bool,
}

/// Prepared push from the current effective root to a distinct eligible root.
///
/// Captures both owners and the destination focus-binding preimage. Drop releases its
/// router reservation only before begin; after begin, complete the matching finish.
#[derive(Debug)]
pub struct PreparedDelegationPush {
    router:                         NavigationDomainRouter,
    guard_binding:                  DomainGuardBinding,
    preparation_identity:           u64,
    frame:                          DelegationFrame,
    source_owner_id:                OverlayOwnerId,
    target_owner_id:                OverlayOwnerId,
    destination_focus_binding_port: NavigationRootFocusBindingPort,
    destination_focus_binding:      NavigationRootFocusBindingSnapshot,
    expected_router_generation:     NavigationRoutingGeneration,
    next_router_generation:         NavigationRoutingGeneration,
    begun:                          bool,
    completed:                      bool,
}

impl PreparedDelegationPush {
    /// Read the directed delegation frame that publication will push.
    pub const fn frame(&self) -> DelegationFrame {
        self.frame
    }

    /// Read the overlay owner of the source root being suspended.
    pub const fn source_owner_id(&self) -> OverlayOwnerId {
        self.source_owner_id
    }

    /// Read the overlay owner of the destination root.
    pub const fn target_owner_id(&self) -> OverlayOwnerId {
        self.target_owner_id
    }

    /// Borrow the destination port snapshot captured for publication revalidation.
    pub const fn destination_focus_binding(&self) -> &NavigationRootFocusBindingSnapshot {
        &self.destination_focus_binding
    }
}

impl Drop for PreparedDelegationPush {
    fn drop(&mut self) {
        if !self.completed && !self.begun {
            release_router_preparation(&self.router, self.guard_binding.interaction_domain_id, self.preparation_identity);
        }
    }
}

/// Prepared return through the exact top delegation frame.
///
/// The frame's original source is the return destination. Drop releases its reservation
/// only before begin; begun publication must finish its strict top-frame removal.
#[derive(Debug)]
pub struct PreparedDelegationReturn {
    router:                         NavigationDomainRouter,
    guard_binding:                  DomainGuardBinding,
    preparation_identity:           u64,
    frame:                          DelegationFrame,
    source_owner_id:                OverlayOwnerId,
    target_owner_id:                OverlayOwnerId,
    destination_focus_binding_port: NavigationRootFocusBindingPort,
    destination_focus_binding:      NavigationRootFocusBindingSnapshot,
    expected_router_generation:     NavigationRoutingGeneration,
    next_router_generation:         NavigationRoutingGeneration,
    begun:                          bool,
    completed:                      bool,
}

impl PreparedDelegationReturn {
    /// Read the original top frame being popped; its source is the return destination.
    pub const fn frame(&self) -> DelegationFrame {
        self.frame
    }

    /// Read the overlay owner of the original source root being resumed.
    pub const fn source_owner_id(&self) -> OverlayOwnerId {
        self.source_owner_id
    }

    /// Read the overlay owner of the original target root being left.
    pub const fn target_owner_id(&self) -> OverlayOwnerId {
        self.target_owner_id
    }

    /// Borrow the original source root's captured destination binding for return.
    pub const fn destination_focus_binding(&self) -> &NavigationRootFocusBindingSnapshot {
        &self.destination_focus_binding
    }
}

impl Drop for PreparedDelegationReturn {
    fn drop(&mut self) {
        if !self.completed && !self.begun {
            release_router_preparation(&self.router, self.guard_binding.interaction_domain_id, self.preparation_identity);
        }
    }
}

impl Drop for PreparedRoutedNavigationRouterCommit {
    fn drop(&mut self) {
        if !self.completed && !self.begun {
            release_router_preparation(&self.router, self.guard_binding.interaction_domain_id, self.preparation_identity);
        }
    }
}

impl Drop for PreparedRootAssociation {
    fn drop(&mut self) {
        if !self.completed && !self.begun {
            release_router_preparation(&self.router, self.guard_binding.interaction_domain_id, self.preparation_identity);
        }
    }
}

/// Prepared router claim change paired with a complete port membership/graph change.
///
/// Retains both ownership sets and exact port/graph identities. Drop releases the
/// reservation only before begin; after begin the apply/finish sequence is mandatory.
#[derive(Debug)]
pub struct PreparedRootFocusMembershipChange {
    router:                           NavigationDomainRouter,
    guard_binding:                    DomainGuardBinding,
    preparation_identity:             u64,
    port_preparation_identity:        u64,
    focus_graph_preparation_identity: u64,
    root_id:                          NavigationRootId,
    focus_binding_port_id:            NavigationRootFocusBindingPortId,
    expected_port_generation:         NavigationRootFocusBindingGeneration,
    next_port_generation:             NavigationRootFocusBindingGeneration,
    before_owned_focus_domains:       HashSet<FocusDomainId>,
    after_owned_focus_domains:        HashSet<FocusDomainId>,
    next_surface:                     SurfaceId,
    next_focus_domain:                FocusDomainId,
    expected_router_generation:       NavigationRoutingGeneration,
    next_router_generation:           NavigationRoutingGeneration,
    begun:                            bool,
    applied:                          bool,
    completed:                        bool,
}

/// Prepared ordered retirement of one root's claims, routing and association.
///
/// Captures the exact port/graph retirement and delegation-unwind plan. Drop releases
/// the reservation only before begin; it cannot roll back begun retirement stages.
#[derive(Debug)]
pub struct PreparedRootRetirement {
    router:                              NavigationDomainRouter,
    guard_binding:                       DomainGuardBinding,
    preparation_identity:                u64,
    port_preparation_identity:           u64,
    focus_graph_preparation_identity:    u64,
    root_id:                             NavigationRootId,
    overlay_owner_id:                    OverlayOwnerId,
    focus_binding_port_id:               NavigationRootFocusBindingPortId,
    expected_port_generation:            NavigationRootFocusBindingGeneration,
    next_port_generation:                NavigationRootFocusBindingGeneration,
    retiring_focus_domains:              HashSet<FocusDomainId>,
    replacement_primed_root:             Option<NavigationRootId>,
    expected_delegation_stack:           Vec<DelegationFrame>,
    remaining_delegation_len:            usize,
    unwound_delegation_frames_top_first: Vec<DelegationFrame>,
    current_effective_root:              Option<NavigationRootId>,
    final_effective_root:                Option<NavigationRootId>,
    expected_router_generation:          NavigationRoutingGeneration,
    next_router_generation:              NavigationRoutingGeneration,
    begun:                               bool,
    claims_applied:                      bool,
    routing_applied:                     bool,
    association_removed:                 bool,
    completed:                           bool,
}

#[derive(Debug)]
pub(crate) struct PreparedNavigationDomainRetirement {
    router:                     NavigationDomainRouter,
    guard_binding:              DomainGuardBinding,
    preparation_identity:       u64,
    roots:                      Vec<PreparedNavigationDomainRootRetirement>,
    retiring_focus_domains:     HashSet<FocusDomainId>,
    expected_primed_root:       Option<NavigationRootId>,
    expected_delegation_stack:  Vec<DelegationFrame>,
    expected_router_generation: NavigationRoutingGeneration,
    next_router_generation:     NavigationRoutingGeneration,
    begun:                      bool,
    claims_applied:             bool,
    routing_applied:            bool,
    associations_removed:       bool,
    completed:                  bool,
}

#[derive(Debug)]
struct PreparedNavigationDomainRootRetirement {
    root_id:                          NavigationRootId,
    overlay_owner_id:                 OverlayOwnerId,
    focus_binding_port_id:            NavigationRootFocusBindingPortId,
    port_preparation_identity:        u64,
    focus_graph_preparation_identity: u64,
    expected_port_generation:         NavigationRootFocusBindingGeneration,
    next_port_generation:             NavigationRootFocusBindingGeneration,
    owned_focus_domains:              HashSet<FocusDomainId>,
}

impl PreparedRootRetirement {
    /// Read the overlay owner that must retire before association removal.
    pub const fn overlay_owner_id(&self) -> OverlayOwnerId {
        self.overlay_owner_id
    }

    /// Borrow the captured delegation suffix in required top-first unwind order.
    pub fn unwound_delegation_frames_top_first(&self) -> &[DelegationFrame] {
        &self.unwound_delegation_frames_top_first
    }
}

impl Drop for PreparedRootRetirement {
    fn drop(&mut self) {
        if !self.completed && !self.begun {
            release_router_preparation(&self.router, self.guard_binding.interaction_domain_id, self.preparation_identity);
        }
    }
}

impl PreparedNavigationDomainRetirement {
    pub(crate) fn unwound_delegation_frames_top_first(&self) -> Vec<DelegationFrame> {
        self.expected_delegation_stack.iter().rev().copied().collect()
    }
}

impl Drop for PreparedNavigationDomainRetirement {
    fn drop(&mut self) {
        if !self.completed && !self.begun {
            release_router_preparation(&self.router, self.guard_binding.interaction_domain_id, self.preparation_identity);
        }
    }
}

impl Drop for PreparedRootFocusMembershipChange {
    fn drop(&mut self) {
        if !self.completed && !self.begun {
            release_router_preparation(&self.router, self.guard_binding.interaction_domain_id, self.preparation_identity);
        }
    }
}

impl From<OverlayDomainError> for NavigationDomainRouterError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

/// Owned route candidate captured from a stable router and focus-binding port.
///
/// This data can become stale and is revalidated by guarded preparation. Explicit root
/// scope selects a candidate without changing priming or acquiring routing authority.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutedNavigationSnapshot {
    /// Interaction domain in which this candidate was collected.
    pub interaction_domain_id: InteractionDomainId,

    /// Selected eligible navigation root.
    pub root_id: NavigationRootId,

    /// Overlay owner associated with that root.
    pub overlay_owner_id: OverlayOwnerId,

    /// Router revision used for candidate collection and later revalidation.
    pub router_generation: NavigationRoutingGeneration,

    /// Current port association, owned focus trees and port revision captured together.
    pub focus_binding: NavigationRootFocusBindingSnapshot,

    /// Whether the caller selected this root explicitly instead of using the effective root.
    pub explicitly_scoped: bool,
}

/// Captured retirement observations plus a shared handle to the live focus-binding port.
///
/// The snapshot and revision describe capture time; the retained port can later change.
/// Retirement preparation must revalidate both with its guard and prepared testimony.
#[derive(Debug, Clone)]
pub struct NavigationRootRetirementSnapshot {
    interaction_domain_id: InteractionDomainId,
    root_id:               NavigationRootId,
    overlay_owner_id:      OverlayOwnerId,
    focus_binding_port:    NavigationRootFocusBindingPort,
    focus_binding:         NavigationRootFocusBindingSnapshot,
    router_generation:     NavigationRoutingGeneration,
    primed:                bool,
}

#[derive(Debug, Clone)]
pub(crate) struct NavigationDomainRetirementSnapshot {
    roots:             Vec<NavigationRootRetirementSnapshot>,
    router_generation: NavigationRoutingGeneration,
}

impl NavigationDomainRetirementSnapshot {
    pub(crate) fn roots(&self) -> &[NavigationRootRetirementSnapshot] {
        &self.roots
    }

    pub(crate) const fn router_generation(&self) -> NavigationRoutingGeneration {
        self.router_generation
    }
}

/// Captured delegation/priming plan for retiring one root without implicit reselection.
///
/// Records the exact stack suffix to unwind top first and the expected effective roots.
/// This observation reserves no router mutation and is revalidated during retirement.
#[derive(Debug, Clone)]
pub struct NavigationRootDelegationRetirementPlan {
    guard_binding:                       DomainGuardBinding,
    root_id:                             NavigationRootId,
    expected_router_generation:          NavigationRoutingGeneration,
    expected_primed_root:                Option<NavigationRootId>,
    replacement_primed_root:             Option<NavigationRootId>,
    expected_delegation_stack:           Vec<DelegationFrame>,
    remaining_delegation_len:            usize,
    unwound_delegation_frames_top_first: Vec<DelegationFrame>,
    current_effective_root:              Option<NavigationRootId>,
    final_effective_root:                Option<NavigationRootId>,
}

impl NavigationRootDelegationRetirementPlan {
    /// Borrow the captured delegation suffix in required top-first unwind order.
    pub fn unwound_frames_top_first(&self) -> &[DelegationFrame] {
        &self.unwound_delegation_frames_top_first
    }

    /// Read the effective root expected before the retirement plan is applied.
    pub const fn current_effective_root(&self) -> Option<NavigationRootId> {
        self.current_effective_root
    }

    /// Read the effective root expected after the planned unwind and explicit priming change.
    pub const fn final_effective_root(&self) -> Option<NavigationRootId> {
        self.final_effective_root
    }

    /// Report whether this captured plan removes any delegation frames.
    pub const fn requires_delegation_unwind(&self) -> bool {
        !self.unwound_delegation_frames_top_first.is_empty()
    }
}

impl NavigationRootRetirementSnapshot {
    /// Read the captured interaction domain.
    pub const fn interaction_domain_id(&self) -> InteractionDomainId {
        self.interaction_domain_id
    }

    /// Read the root selected for retirement.
    pub const fn root_id(&self) -> NavigationRootId {
        self.root_id
    }

    /// Read the captured overlay owner association.
    pub const fn overlay_owner_id(&self) -> OverlayOwnerId {
        self.overlay_owner_id
    }

    /// Borrow the shared live port handle retained alongside the captured snapshot.
    pub fn focus_binding_port(&self) -> &NavigationRootFocusBindingPort {
        &self.focus_binding_port
    }

    /// Borrow the focus-binding snapshot captured for retirement revalidation.
    pub const fn focus_binding(&self) -> &NavigationRootFocusBindingSnapshot {
        &self.focus_binding
    }

    /// Read the router revision captured by this retirement observation.
    pub const fn router_generation(&self) -> NavigationRoutingGeneration {
        self.router_generation
    }

    /// Report whether this root was primed when the snapshot was captured.
    pub const fn is_primed(&self) -> bool {
        self.primed
    }
}

/// Result of collecting and revalidating a route candidate without publishing a route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutedNavigationCandidate {
    /// A candidate survived router/port revalidation and is ready for guarded preparation.
    Snapshot(RoutedNavigationSnapshot),

    /// No registered, eligible and unsuspended root can serve the requested scope.
    RoutingUnavailable,

    /// The router/port is committing or unstable, or changed during candidate collection.
    Retry,
}

impl NavigationDomainRouter {
    /// Create shared router state bound to the supplied overlay/domain coordinator.
    ///
    /// No interaction domain or default root is registered implicitly.
    pub fn new(coordinator: OverlayDomainCoordinator) -> Self {
        Self {
            inner: Rc::new(NavigationDomainRouterInner {
                coordinator,
                domains: RefCell::new(HashMap::new()),
            }),
        }
    }

    /// Register empty router state for an existing interaction domain.
    ///
    /// Require that InteractionDomains knows the ID and the coordinator admits its transition;
    /// reject duplicate router registration. Root admission and priming remain separate.
    pub fn register_domain(
        &self,
        interaction_domains: &InteractionDomains,
        interaction_domain_id: InteractionDomainId,
    ) -> Result<(), NavigationDomainRouterError> {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationDomainRouterError::UnknownInteractionDomain(interaction_domain_id));
        }

        let guard = self.inner.coordinator.begin_domain_transition(interaction_domain_id)?;
        self.inner.coordinator.validate_transition_guard(&guard)?;
        let mut domains = self.inner.domains.borrow_mut();

        if domains.contains_key(&interaction_domain_id) {
            return Err(NavigationDomainRouterError::DuplicateInteractionDomain(interaction_domain_id));
        }

        domains.insert(interaction_domain_id, InteractionDomainNavigationState::new());

        Ok(())
    }

    /// Validate that root, overlay-owner and port identities are available for admission.
    ///
    /// Require a matching live guard and mutable domain state, then check claims across this
    /// router's domains. This validation does not reserve a new preparation or create claims.
    pub fn validate_root_admission_absence_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
        overlay_owner_id: OverlayOwnerId,
        focus_binding_port_id: NavigationRootFocusBindingPortId,
    ) -> Result<(), NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let mut domains = self.inner.domains.borrow_mut();
        let domain = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        domain.prepare_mutation()?;

        // Admission identities must be absent across every domain owned by this router.
        if domains.values().any(|state| state.roots.contains_key(&root_id)) {
            return Err(NavigationDomainRouterError::DuplicateRoot(root_id));
        }

        if domains
            .values()
            .any(|state| state.roots.values().any(|binding| binding.overlay_owner_id == overlay_owner_id))
        {
            return Err(NavigationDomainRouterError::DuplicateOverlayOwner(overlay_owner_id));
        }

        if domains
            .values()
            .any(|state| state.focus_binding_port_claims.contains_key(&focus_binding_port_id))
        {
            return Err(NavigationDomainRouterError::DuplicateFocusBindingPort(focus_binding_port_id));
        }

        Ok(())
    }

    /// Collect a candidate for an explicit root or the domain's current effective root.
    ///
    /// Explicit scope never changes priming or falls back to another root. Missing, suspended
    /// or unroutable selections are unavailable. Revalidate router phase/revision, association
    /// and the port candidate before returning; committing or unstable observations retry.
    /// The returned snapshot holds no domain guard or mutation lease.
    pub fn route_snapshot(&self, interaction_domain_id: InteractionDomainId, explicitly_scoped_root: Option<NavigationRootId>) -> RoutedNavigationCandidate {
        let (generation, root_id, owner_id, port) = {
            let domains = self.inner.domains.borrow();
            let Some(state) = domains.get(&interaction_domain_id) else {
                return RoutedNavigationCandidate::RoutingUnavailable;
            };

            if state.snapshot_phase != NavigationRoutingSnapshotPhase::Stable {
                return RoutedNavigationCandidate::Retry;
            }

            let Some(root_id) = explicitly_scoped_root.or_else(|| state.effective_root()) else {
                return RoutedNavigationCandidate::RoutingUnavailable;
            };

            if state.root_is_suspended(root_id) {
                return RoutedNavigationCandidate::RoutingUnavailable;
            }

            let Some(binding) = state.roots.get(&root_id) else {
                return RoutedNavigationCandidate::RoutingUnavailable;
            };

            if !binding.routable {
                return RoutedNavigationCandidate::RoutingUnavailable;
            }
            (state.state_generation, root_id, binding.overlay_owner_id, binding.focus_binding_port.clone())
        };

        let NavigationRootFocusBindingCandidate::Stable(before_identity) = port.candidate_identity() else {
            return RoutedNavigationCandidate::Retry;
        };

        let Some(focus_binding) = port.snapshot_candidate(before_identity) else {
            return RoutedNavigationCandidate::Retry;
        };

        {
            let domains = self.inner.domains.borrow();
            let Some(state) = domains.get(&interaction_domain_id) else {
                return RoutedNavigationCandidate::Retry;
            };
            let binding_is_same = state.roots.get(&root_id).is_some_and(|binding| {
                binding.overlay_owner_id == owner_id && binding.routable && binding.focus_binding_port.port_id() == focus_binding.focus_binding_port_id
            });
            if state.snapshot_phase != NavigationRoutingSnapshotPhase::Stable
                || state.state_generation != generation
                || state.root_is_suspended(root_id)
                || !binding_is_same
                || explicitly_scoped_root.is_none() && state.effective_root() != Some(root_id)
            {
                return RoutedNavigationCandidate::Retry;
            }
        }

        if port.candidate_identity() != NavigationRootFocusBindingCandidate::Stable(before_identity) {
            return RoutedNavigationCandidate::Retry;
        }

        RoutedNavigationCandidate::Snapshot(RoutedNavigationSnapshot {
            interaction_domain_id,
            root_id,
            overlay_owner_id: owner_id,
            router_generation: generation,
            focus_binding,
            explicitly_scoped: explicitly_scoped_root.is_some(),
        })
    }

    /// Validate an explicit root's current focus binding for passive projection.
    ///
    /// Require stable unleased router state, a routable association and a nonempty stable port
    /// snapshot. This lookup does not choose the effective root or grant input-route eligibility.
    pub fn validate_projection_root_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
    ) -> Result<NavigationRootFocusBindingSnapshot, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let domains = self.inner.domains.borrow();
        let state = domains
            .get(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;

        if state.snapshot_phase != NavigationRoutingSnapshotPhase::Stable
            || state.pending_preparation.is_some()
            || state.eligibility_lease.as_ref().is_some_and(|lease| lease.get())
        {
            return Err(NavigationDomainRouterError::Busy);
        }

        let binding = state.roots.get(&root_id).ok_or(NavigationDomainRouterError::UnknownRoot(root_id))?;
        if !binding.routable {
            return Err(NavigationDomainRouterError::RoutingUnavailable);
        }

        let snapshot = binding.focus_binding_port.snapshot_guarded(guard).map_err(|error| match error {
            NavigationRootFocusBindingError::Busy => NavigationDomainRouterError::Busy,
            _ => NavigationDomainRouterError::RoutingUnavailable,
        })?;

        if snapshot.owned_focus_domains.is_empty() {
            return Err(NavigationDomainRouterError::RoutingUnavailable);
        }

        Ok(snapshot)
    }

    /// Capture one routable root's association, port snapshot, priming flag and router revision.
    ///
    /// Require stable unleased state under the live guard. The returned shared port handle and
    /// copied snapshot are revalidated when preparing the complete retirement transaction.
    pub fn root_retirement_snapshot_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
    ) -> Result<NavigationRootRetirementSnapshot, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let (overlay_owner_id, focus_binding_port, router_generation, primed) = {
            let domains = self.inner.domains.borrow();
            let state = domains
                .get(&guard.interaction_domain_id())
                .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
            if state.snapshot_phase != NavigationRoutingSnapshotPhase::Stable
                || state.pending_preparation.is_some()
                || state.eligibility_lease.as_ref().is_some_and(|lease| lease.get())
            {
                return Err(NavigationDomainRouterError::Busy);
            }
            let binding = state.roots.get(&root_id).ok_or(NavigationDomainRouterError::UnknownRoot(root_id))?;
            if !binding.routable {
                return Err(NavigationDomainRouterError::RoutingUnavailable);
            }
            (binding.overlay_owner_id, binding.focus_binding_port.clone(), state.state_generation, state.primed_root == Some(root_id))
        };

        let focus_binding = focus_binding_port
            .snapshot_guarded(guard)
            .map_err(|_| NavigationDomainRouterError::PreparedValueMismatch)?;

        Ok(NavigationRootRetirementSnapshot {
            interaction_domain_id: guard.interaction_domain_id(),
            root_id,
            overlay_owner_id,
            focus_binding_port,
            focus_binding,
            router_generation,
            primed,
        })
    }

    pub(crate) fn domain_retirement_snapshot_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
    ) -> Result<NavigationDomainRetirementSnapshot, NavigationDomainRouterError> {
        // Capture the complete root set under one stable guarded domain observation.
        self.validate_guard(guard)?;
        let (mut root_ids, router_generation) = {
            let domains = self.inner.domains.borrow();
            let state = domains
                .get(&guard.interaction_domain_id())
                .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;

            // A prepared or publishing domain cannot supply the retirement preimage.
            if state.snapshot_phase != NavigationRoutingSnapshotPhase::Stable
                || state.pending_preparation.is_some()
                || state.eligibility_lease.as_ref().is_some_and(|lease| lease.get())
            {
                return Err(NavigationDomainRouterError::Busy);
            }
            (state.roots.keys().copied().collect::<Vec<_>>(), state.state_generation)
        };

        // Release the domain-map borrow before taking deterministic per-root snapshots.
        root_ids.sort_by_key(|root_id| root_id.0);
        let roots = root_ids
            .into_iter()
            .map(|root_id| self.root_retirement_snapshot_guarded(guard, root_id))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(NavigationDomainRetirementSnapshot { roots, router_generation })
    }

    /// Plan the exact delegation suffix and priming change needed to retire this root.
    ///
    /// Unwind from its first stack reference, top first. A replacement primed root is accepted
    /// only when retiring the current primed root, and must be a distinct routable association.
    /// Capture revisions and expected stack state without reserving or publishing the plan.
    pub fn root_delegation_retirement_plan_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
        replacement_primed_root: Option<NavigationRootId>,
    ) -> Result<NavigationRootDelegationRetirementPlan, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        if !state.roots.get(&root_id).is_some_and(|binding| binding.routable) {
            return Err(NavigationDomainRouterError::UnknownRoot(root_id));
        }

        let retiring_primed_root = state.primed_root == Some(root_id);
        match (retiring_primed_root, replacement_primed_root) {
            (false, Some(_)) => return Err(NavigationDomainRouterError::PreparedValueMismatch),
            (true, Some(replacement)) => {
                if replacement == root_id || !state.roots.get(&replacement).is_some_and(|binding| binding.routable) {
                    return Err(NavigationDomainRouterError::UnknownRoot(replacement));
                }
            }
            _ => {}
        }

        let first_reference = state
            .delegation_stack
            .iter()
            .position(|frame| frame.source_root == root_id || frame.target_root == root_id);

        if retiring_primed_root && !state.delegation_stack.is_empty() && first_reference != Some(0) {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        let remaining_delegation_len = first_reference.unwrap_or(state.delegation_stack.len());
        let mut unwound_delegation_frames_top_first = state.delegation_stack[remaining_delegation_len..].to_vec();
        unwound_delegation_frames_top_first.reverse();
        let next_primed_root = if retiring_primed_root { replacement_primed_root } else { state.primed_root };
        let final_effective_root = state.delegation_stack[..remaining_delegation_len]
            .last()
            .map(|frame| frame.target_root)
            .or(next_primed_root);

        Ok(NavigationRootDelegationRetirementPlan {
            guard_binding: DomainGuardBinding::from_guard(guard),
            root_id,
            expected_router_generation: state.state_generation,
            expected_primed_root: state.primed_root,
            replacement_primed_root,
            expected_delegation_stack: state.delegation_stack.clone(),
            remaining_delegation_len,
            unwound_delegation_frames_top_first,
            current_effective_root: state.effective_root(),
            final_effective_root,
        })
    }

    pub(crate) fn focus_binding_port_for_routed_snapshot_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        snapshot: &RoutedNavigationSnapshot,
    ) -> Result<NavigationRootFocusBindingPort, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        if snapshot.interaction_domain_id != guard.interaction_domain_id() {
            return Err(NavigationDomainRouterError::RootDomainMismatch);
        }
        let port = {
            let mut domains = self.inner.domains.borrow_mut();
            let state = domains
                .get_mut(&guard.interaction_domain_id())
                .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
            state.prepare_mutation()?;
            if state.state_generation != snapshot.router_generation {
                return Err(NavigationDomainRouterError::StaleGeneration);
            }
            if state.root_is_suspended(snapshot.root_id) {
                return Err(NavigationDomainRouterError::SuspendedRoot(snapshot.root_id));
            }
            if !snapshot.explicitly_scoped && state.effective_root() != Some(snapshot.root_id) {
                return Err(NavigationDomainRouterError::StaleGeneration);
            }
            let binding = state
                .roots
                .get(&snapshot.root_id)
                .ok_or(NavigationDomainRouterError::UnknownRoot(snapshot.root_id))?;
            if !binding.routable
                || binding.overlay_owner_id != snapshot.overlay_owner_id
                || binding.focus_binding_port.port_id() != snapshot.focus_binding.focus_binding_port_id
            {
                return Err(NavigationDomainRouterError::PreparedValueMismatch);
            }
            binding.focus_binding_port.clone()
        };
        if port.snapshot_guarded(guard).map_err(|error| match error {
            NavigationRootFocusBindingError::StaleGeneration => NavigationDomainRouterError::StaleGeneration,
            _ => NavigationDomainRouterError::PreparedValueMismatch,
        })? != snapshot.focus_binding
        {
            return Err(NavigationDomainRouterError::StaleGeneration);
        }
        Ok(port)
    }

    /// Prepare routing publication for an exact snapshot and port-replacement testimony.
    ///
    /// Validate guard/domain, captured surface/focus/revisions, effective or explicit root
    /// scope, suspension, owner association and the shared port instance. Reserve the router
    /// lease without changing routing; the coordinated owner publishes the port separately.
    pub fn prepare_routed_navigation_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        snapshot: &RoutedNavigationSnapshot,
        replacement: PreparedRootFocusBindingReplacementTestimony<'_>,
    ) -> Result<PreparedRoutedNavigationRouterCommit, NavigationDomainRouterError> {
        self.validate_guard(guard)?;

        if snapshot.interaction_domain_id != guard.interaction_domain_id() || replacement.guard_binding != DomainGuardBinding::from_guard(guard) {
            return Err(NavigationDomainRouterError::RootDomainMismatch);
        }

        if replacement.port.root_id() != snapshot.root_id
            || replacement.port.port_id() != snapshot.focus_binding.focus_binding_port_id
            || replacement.expected_generation != snapshot.focus_binding.generation
            || replacement.expected_surface != snapshot.focus_binding.navigation_surface_id
            || replacement.expected_focus_domain != snapshot.focus_binding.focus_domain_id
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        if state.state_generation != snapshot.router_generation {
            return Err(NavigationDomainRouterError::StaleGeneration);
        }

        if state.root_is_suspended(snapshot.root_id) {
            return Err(NavigationDomainRouterError::SuspendedRoot(snapshot.root_id));
        }

        if !snapshot.explicitly_scoped && state.effective_root() != Some(snapshot.root_id) {
            return Err(NavigationDomainRouterError::StaleGeneration);
        }

        let binding = state
            .roots
            .get(&snapshot.root_id)
            .ok_or(NavigationDomainRouterError::UnknownRoot(snapshot.root_id))?;

        if !binding.routable || binding.overlay_owner_id != snapshot.overlay_owner_id || !Rc::ptr_eq(&binding.focus_binding_port.inner, &replacement.port.inner)
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        let next_router_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;
        let preparation_identity = allocate_router_preparation_identity()?;

        state.pending_preparation = Some(preparation_identity);

        Ok(PreparedRoutedNavigationRouterCommit {
            router: self.clone(),
            guard_binding: DomainGuardBinding::from_guard(guard),
            preparation_identity,
            root_id: snapshot.root_id,
            focus_binding_port: replacement.port.clone(),
            focus_binding_preparation_identity: replacement.preparation_identity,
            expected_port_generation: replacement.expected_generation,
            next_port_generation: replacement.next_generation,
            next_surface: replacement.next_surface,
            next_focus_domain: replacement.next_focus_domain,
            expected_router_generation: snapshot.router_generation,
            next_router_generation,
            begun: false,
            completed: false,
        })
    }

    /// Begin the prepared routed-navigation publication and hide intermediate routing state.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, lost domain/lease/revision, non-stable phase or repeated begin.
    pub fn begin_routed_navigation_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRoutedNavigationRouterCommit) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared routed-navigation domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Stable);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert!(!prepared.begun);

        // From here the coordinating owner must complete publication; Drop cannot roll it back.
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        prepared.begun = true;
    }

    /// Finish routing after the captured successor port replacement has committed.
    ///
    /// Validate its exact port preparation/revision/surface/focus, advance routing once and
    /// restore stable snapshots.
    ///
    /// # Panics
    ///
    /// Panics for a foreign guard/router, invalid begin/lease/phase/revision, missing root,
    /// or a port successor that differs from the prepared replacement.
    pub fn finish_routed_navigation_commit_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedRoutedNavigationRouterCommit) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.begun);

        // Require the exact successor port before exposing the new router revision.
        let port_state = prepared.focus_binding_port.inner.state.borrow();
        assert_eq!(port_state.generation, prepared.next_port_generation);
        assert_eq!(port_state.last_preparation_identity, prepared.focus_binding_preparation_identity);
        assert_eq!(port_state.navigation_surface_id, prepared.next_surface);
        assert_eq!(port_state.focus_domain_id, prepared.next_focus_domain);
        assert_eq!(prepared.expected_port_generation.checked_next(), Some(prepared.next_port_generation));
        drop(port_state);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared routed-navigation domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert!(state.roots.contains_key(&prepared.root_id));

        state.state_generation = prepared.next_router_generation;
        state.pending_preparation = None;
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Stable;
        prepared.completed = true;
    }

    /// Prepare delegation from the current effective root to a distinct eligible destination.
    ///
    /// Reject repeated roots/cycles, suspended or unroutable participants and missing owner
    /// registrations. Capture the destination port snapshot and reserve the router lease;
    /// this does not yet push a frame or move domain focus/overlay ownership.
    pub fn prepare_delegation_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        source_root: NavigationRootId,
        target_root: NavigationRootId,
    ) -> Result<PreparedDelegationPush, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        // Delegation starts only at the current effective root.
        if state.effective_root() != Some(source_root) {
            return Err(NavigationDomainRouterError::InvalidDelegationSource {
                expected: state.effective_root(),
                actual:   source_root,
            });
        }

        // The active delegation chain must remain acyclic.
        if source_root == target_root
            || state
                .delegation_stack
                .iter()
                .any(|frame| frame.source_root == target_root || frame.target_root == target_root)
        {
            return Err(NavigationDomainRouterError::DelegationCycle(target_root));
        }

        let source_binding = state.roots.get(&source_root).ok_or(NavigationDomainRouterError::UnknownRoot(source_root))?;
        if !source_binding.routable || state.root_is_suspended(source_root) {
            return Err(NavigationDomainRouterError::SuspendedRoot(source_root));
        }

        let source_owner_id = source_binding.overlay_owner_id;

        let target_binding = state.roots.get(&target_root).ok_or(NavigationDomainRouterError::UnknownRoot(target_root))?;
        if !target_binding.routable {
            return Err(NavigationDomainRouterError::RoutingUnavailable);
        }

        if state.root_is_suspended(target_root) {
            return Err(NavigationDomainRouterError::SuspendedRoot(target_root));
        }

        let target_owner_id = target_binding.overlay_owner_id;
        let destination_focus_binding_port = target_binding.focus_binding_port.clone();

        self.inner.coordinator.owner_registration_generation(source_owner_id)?;
        self.inner.coordinator.owner_registration_generation(target_owner_id)?;

        let destination_focus_binding = destination_focus_binding_port
            .snapshot_guarded(guard)
            .map_err(|_| NavigationDomainRouterError::PreparedValueMismatch)?;

        let next_router_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;
        let preparation_identity = allocate_router_preparation_identity()?;

        state.pending_preparation = Some(preparation_identity);

        Ok(PreparedDelegationPush {
            router: self.clone(),
            guard_binding: DomainGuardBinding::from_guard(guard),
            preparation_identity,
            frame: DelegationFrame { source_root, target_root },
            source_owner_id,
            target_owner_id,
            destination_focus_binding_port,
            destination_focus_binding,
            expected_router_generation: state.state_generation,
            next_router_generation,
            begun: false,
            completed: false,
        })
    }

    /// Begin a prepared delegation push while retaining the source as the expected effective root.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, changed source/domain/lease/revision/phase or repeated begin.
    pub fn begin_delegation_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedDelegationPush) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared delegation domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Stable);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert_eq!(state.effective_root(), Some(prepared.frame.source_root));
        assert!(!prepared.begun);

        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        prepared.begun = true;
    }

    /// Publish the prepared delegation frame after coordinated owner/focus work.
    ///
    /// Revalidate the destination port and both root/owner associations, push exactly this
    /// frame, advance routing once and restore stable snapshots.
    ///
    /// # Panics
    ///
    /// Panics for an invalid begun publication or changed captured destination/source/target state.
    pub fn finish_delegation_commit_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedDelegationPush) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.begun);

        let destination_focus_state = prepared.destination_focus_binding_port.inner.state.borrow();
        assert!(!destination_focus_state.retired);
        assert_eq!(destination_focus_state.generation, prepared.destination_focus_binding.generation);
        assert_eq!(destination_focus_state.navigation_surface_id, prepared.destination_focus_binding.navigation_surface_id);
        assert_eq!(destination_focus_state.focus_domain_id, prepared.destination_focus_binding.focus_domain_id);
        drop(destination_focus_state);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared delegation domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert_eq!(state.effective_root(), Some(prepared.frame.source_root));
        let source = state
            .roots
            .get(&prepared.frame.source_root)
            .expect("prepared delegation source must remain resident");
        assert!(source.routable);
        assert_eq!(source.overlay_owner_id, prepared.source_owner_id);
        let target = state
            .roots
            .get(&prepared.frame.target_root)
            .expect("prepared delegation target must remain resident");
        assert!(target.routable);
        assert_eq!(target.overlay_owner_id, prepared.target_owner_id);

        // Publish the exact frame only after validating both participants and the destination.
        state.delegation_stack.push(prepared.frame);
        state.state_generation = prepared.next_router_generation;
        state.pending_preparation = None;
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Stable;
        prepared.completed = true;
    }

    /// Prepare return through the exact current top delegation frame.
    ///
    /// Require the original source still suspended and both participants routable with live
    /// owner registrations. Capture the original source's destination binding and reserve
    /// the router lease; no alternative frame or root is selected.
    pub fn prepare_delegation_return_guarded(&self, guard: &DomainTransitionGuardToken) -> Result<PreparedDelegationReturn, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        let frame = state
            .delegation_stack
            .last()
            .copied()
            .ok_or(NavigationDomainRouterError::DelegationUnavailable)?;
        assert_eq!(state.effective_root(), Some(frame.target_root));

        let source_binding = state
            .roots
            .get(&frame.source_root)
            .ok_or(NavigationDomainRouterError::UnknownRoot(frame.source_root))?;

        if !source_binding.routable || !state.root_is_suspended(frame.source_root) {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        let source_owner_id = source_binding.overlay_owner_id;
        let destination_focus_binding_port = source_binding.focus_binding_port.clone();

        let target_binding = state
            .roots
            .get(&frame.target_root)
            .ok_or(NavigationDomainRouterError::UnknownRoot(frame.target_root))?;

        if !target_binding.routable || state.root_is_suspended(frame.target_root) {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        let target_owner_id = target_binding.overlay_owner_id;

        self.inner.coordinator.owner_registration_generation(source_owner_id)?;
        self.inner.coordinator.owner_registration_generation(target_owner_id)?;

        let destination_focus_binding = destination_focus_binding_port
            .snapshot_guarded(guard)
            .map_err(|_| NavigationDomainRouterError::PreparedValueMismatch)?;

        let next_router_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;
        let preparation_identity = allocate_router_preparation_identity()?;

        state.pending_preparation = Some(preparation_identity);

        Ok(PreparedDelegationReturn {
            router: self.clone(),
            guard_binding: DomainGuardBinding::from_guard(guard),
            preparation_identity,
            frame,
            source_owner_id,
            target_owner_id,
            destination_focus_binding_port,
            destination_focus_binding,
            expected_router_generation: state.state_generation,
            next_router_generation,
            begun: false,
            completed: false,
        })
    }

    /// Begin returning through the prepared top frame and hide intermediate routing state.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, changed domain/lease/revision/top frame/phase or repeated begin.
    pub fn begin_delegation_return_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedDelegationReturn) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared delegation-return domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Stable);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert_eq!(state.delegation_stack.last(), Some(&prepared.frame));
        assert!(!prepared.begun);

        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        prepared.begun = true;
    }

    /// Publish the prepared strict LIFO return after coordinated owner/focus work.
    ///
    /// Revalidate the destination binding and both participants, remove exactly the captured
    /// top frame, advance routing once and restore stable snapshots.
    ///
    /// # Panics
    ///
    /// Panics for an invalid begun publication or changed captured destination/participants/top frame.
    pub fn finish_delegation_return_commit_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedDelegationReturn) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.begun);

        let destination_focus_state = prepared.destination_focus_binding_port.inner.state.borrow();
        assert!(!destination_focus_state.retired);
        assert_eq!(destination_focus_state.generation, prepared.destination_focus_binding.generation);
        assert_eq!(destination_focus_state.navigation_surface_id, prepared.destination_focus_binding.navigation_surface_id);
        assert_eq!(destination_focus_state.focus_domain_id, prepared.destination_focus_binding.focus_domain_id);
        drop(destination_focus_state);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared delegation-return domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert_eq!(state.delegation_stack.last(), Some(&prepared.frame));
        let source = state
            .roots
            .get(&prepared.frame.source_root)
            .expect("prepared return source must remain resident");
        assert!(source.routable);
        assert_eq!(source.overlay_owner_id, prepared.source_owner_id);
        let target = state
            .roots
            .get(&prepared.frame.target_root)
            .expect("prepared return target must remain resident");
        assert!(target.routable);
        assert_eq!(target.overlay_owner_id, prepared.target_owner_id);

        // Consume only the still-matching top frame, then expose the successor revision.
        assert_eq!(state.delegation_stack.pop(), Some(prepared.frame));
        state.state_generation = prepared.next_router_generation;
        state.pending_preparation = None;
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Stable;
        prepared.completed = true;
    }

    /// Issue leased overlay-activation eligibility for one associated root owner.
    ///
    /// Require a mutable stable domain, unsuspended routable root, current port snapshot and
    /// live owner registration. Bind owner/router/port revisions and complete owned domains
    /// to the returned coordinator testimony while excluding competing router mutation.
    pub fn overlay_activation_eligibility_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        overlay_owner_id: OverlayOwnerId,
    ) -> Result<RouterEligibilityTestimony, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;
        let (root_id, binding) = state
            .roots
            .iter()
            .find(|(_, binding)| binding.overlay_owner_id == overlay_owner_id)
            .ok_or(NavigationDomainRouterError::UnknownOverlayOwner(overlay_owner_id))?;

        if state.root_is_suspended(*root_id) {
            return Err(NavigationDomainRouterError::SuspendedRoot(*root_id));
        }

        if !binding.routable {
            return Err(NavigationDomainRouterError::UnknownRoot(*root_id));
        }

        let snapshot = binding
            .focus_binding_port
            .snapshot_guarded(guard)
            .map_err(|_| NavigationDomainRouterError::PreparedValueMismatch)?;

        let owner_registration_generation = self.inner.coordinator.owner_registration_generation(overlay_owner_id)?;

        let lease = Rc::new(Cell::new(true));
        state.eligibility_lease = Some(lease.clone());

        Ok(RouterEligibilityTestimony::issue_leased(
            &self.inner.coordinator,
            guard.interaction_domain_id(),
            overlay_owner_id,
            owner_registration_generation,
            state.state_generation.get(),
            snapshot.generation.get(),
            snapshot.owned_focus_domains,
            lease,
        ))
    }

    /// Select a routable root as the domain's explicit primed routing fallback.
    ///
    /// Reject active delegation or excluded mutation. Repeating the current selection keeps
    /// the revision; changing it advances once through the committing/stable phases. This
    /// does not itself activate a focus target or overlay owner.
    pub fn prime_root_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
    ) -> Result<NavigationRoutingGeneration, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        if !state.roots.get(&root_id).is_some_and(|binding| binding.routable) {
            return Err(NavigationDomainRouterError::UnknownRoot(root_id));
        }

        if !state.delegation_stack.is_empty() {
            return Err(NavigationDomainRouterError::DelegationActive);
        }

        if state.primed_root == Some(root_id) {
            return Ok(state.state_generation);
        }

        let next_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;

        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        state.primed_root = Some(root_id);
        state.state_generation = next_generation;
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Stable;

        Ok(next_generation)
    }

    fn validate_guard(&self, guard: &DomainTransitionGuardToken) -> Result<(), NavigationDomainRouterError> {
        self.inner.coordinator.validate_transition_guard(guard)?;
        Ok(())
    }
}

impl NavigationDomainRouter {
    /// Prepare a root association from matching port-admission and graph testimony.
    ///
    /// Validate complete additions and unique root/owner/port/focus-domain claims, capture
    /// the next routing revision and reserve the domain lease without publishing claims.
    /// Port and overlay-owner admissions are committed by their separate owners.
    pub fn prepare_root_association_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        prepared_root_id: NavigationRootId,
        overlay_owner_id: OverlayOwnerId,
        port_testimony: PreparedRootFocusBindingPortAdmissionTestimony<'_>,
        graph_testimony: FocusDomainGraphMutationTestimony<'_>,
    ) -> Result<PreparedRootAssociation, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let guard_binding = DomainGuardBinding::from_guard(guard);

        // Port admission and graph testimony must describe the same guarded candidate.
        if port_testimony.guard_binding != guard_binding
            || port_testimony.root_id != prepared_root_id
            || graph_testimony.interaction_domain_id() != guard.interaction_domain_id()
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        if port_testimony.focus_graph_preparation_identity != graph_testimony.preparation_identity() || !graph_testimony.removals().is_empty() {
            return Err(NavigationDomainRouterError::FocusGraphMismatch);
        }

        let graph_owned = graph_testimony.additions().iter().copied().collect::<HashSet<_>>();
        if graph_owned != *port_testimony.owned_focus_domains || !graph_owned.contains(&port_testimony.focus_domain_id) {
            return Err(NavigationDomainRouterError::FocusGraphMismatch);
        }

        let mut domains = self.inner.domains.borrow_mut();
        // Claim uniqueness is checked before reserving this domain's publication lease.
        if domains.values().any(|state| state.roots.contains_key(&prepared_root_id)) {
            return Err(NavigationDomainRouterError::DuplicateRoot(prepared_root_id));
        }

        if domains
            .values()
            .any(|state| state.roots.values().any(|binding| binding.overlay_owner_id == overlay_owner_id))
        {
            return Err(NavigationDomainRouterError::DuplicateOverlayOwner(overlay_owner_id));
        }

        if domains
            .values()
            .any(|state| state.focus_binding_port_claims.contains_key(&port_testimony.port_id))
        {
            return Err(NavigationDomainRouterError::DuplicateFocusBindingPort(port_testimony.port_id));
        }

        if let Some(domain_id) = graph_owned
            .iter()
            .copied()
            .find(|domain_id| domains.values().any(|state| state.focus_domain_claims.contains_key(domain_id)))
        {
            return Err(NavigationDomainRouterError::DuplicateFocusDomain(domain_id));
        }

        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;
        let next_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;
        let preparation_identity = allocate_router_preparation_identity()?;

        state.pending_preparation = Some(preparation_identity);

        Ok(PreparedRootAssociation {
            router: self.clone(),
            guard_binding,
            preparation_identity,
            focus_binding_preparation_identity: port_testimony.preparation_identity,
            focus_graph_preparation_identity: graph_testimony.preparation_identity(),
            root_id: prepared_root_id,
            overlay_owner_id,
            focus_binding_port_id: port_testimony.port_id,
            navigation_surface_id: port_testimony.navigation_surface_id,
            focus_domain_id: port_testimony.focus_domain_id,
            owned_focus_domains: graph_owned,
            expected_generation: state.state_generation,
            next_generation,
            begun: false,
            applied: false,
            completed: false,
        })
    }

    /// Begin root association publication and hide its intermediate claim state.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, lost domain/lease/revision, non-stable phase or repeated begin.
    pub fn begin_root_association_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRootAssociation) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Stable);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_generation);
        assert!(!prepared.begun);

        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        prepared.begun = true;
    }

    /// Install the association and claims from the exact newly committed port admission.
    ///
    /// Validate its root/port/guard, admission/graph identities, initial revision and complete
    /// binding, and require the overlay owner registration already committed.
    ///
    /// # Panics
    ///
    /// Panics for an invalid begun/apply sequence, foreign or mismatched port admission,
    /// missing owner/domain/lease/phase, or colliding root/port/focus claims.
    pub fn apply_root_association_commit_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        prepared: &mut PreparedRootAssociation,
        newly_committed_focus_binding_port: NavigationRootFocusBindingPort,
    ) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        assert!(prepared.begun && !prepared.applied);
        assert_eq!(newly_committed_focus_binding_port.root_id(), prepared.root_id);
        assert_eq!(newly_committed_focus_binding_port.port_id(), prepared.focus_binding_port_id);
        assert_eq!(newly_committed_focus_binding_port.inner.admission_preparation_identity, prepared.focus_binding_preparation_identity);
        assert_eq!(newly_committed_focus_binding_port.inner.admission_focus_graph_preparation_identity, prepared.focus_graph_preparation_identity);
        assert_eq!(newly_committed_focus_binding_port.interaction_domain_id(), guard.interaction_domain_id());

        let snapshot = newly_committed_focus_binding_port
            .snapshot_guarded(guard)
            .expect("new focus-binding port must match its committed admission");
        assert_eq!(snapshot.navigation_surface_id, prepared.navigation_surface_id);
        assert_eq!(snapshot.focus_domain_id, prepared.focus_domain_id);
        assert_eq!(snapshot.owned_focus_domains, prepared.owned_focus_domains);
        assert_eq!(snapshot.generation, NavigationRootFocusBindingGeneration(1));

        self.inner
            .coordinator
            .owner_registration_generation(prepared.overlay_owner_id)
            .expect("prepared overlay owner registration must commit before router association");

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));

        // Publish the association and all ownership claims while snapshots remain blocked.
        assert!(
            state
                .roots
                .insert(
                    prepared.root_id,
                    NavigationRootBinding {
                        overlay_owner_id:   prepared.overlay_owner_id,
                        focus_binding_port: newly_committed_focus_binding_port,
                        routable:           true,
                    },
                )
                .is_none()
        );

        assert!(
            state
                .focus_binding_port_claims
                .insert(prepared.focus_binding_port_id, prepared.root_id)
                .is_none()
        );

        for domain_id in &prepared.owned_focus_domains {
            assert!(state.focus_domain_claims.insert(*domain_id, prepared.root_id).is_none());
        }

        prepared.applied = true;
    }

    /// Finish an applied root association and publish its next stable router revision.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, missing begin/apply, domain/lease or committing phase.
    pub fn finish_root_association_commit_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedRootAssociation) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.begun && prepared.applied);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));

        state.state_generation = prepared.next_generation;
        state.pending_preparation = None;
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Stable;
        prepared.completed = true;
    }

    /// Prepare complete focus-claim replacement from matching port and graph candidates.
    ///
    /// Recompute additions/removals, validate graph identity, captured router revision,
    /// port identity, exact previous claims and nonconflicting new domains. Reserve the
    /// lease without replacing claims or publishing the port/graph.
    pub fn prepare_root_focus_membership_change_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
        expected_router_generation: NavigationRoutingGeneration,
        port_testimony: PreparedRootOwnedFocusDomainChangeTestimony<'_>,
        graph_testimony: FocusDomainGraphMutationTestimony<'_>,
    ) -> Result<PreparedRootFocusMembershipChange, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let guard_binding = DomainGuardBinding::from_guard(guard);

        if port_testimony.guard_binding != guard_binding
            || port_testimony.root_id != root_id
            || graph_testimony.interaction_domain_id() != guard.interaction_domain_id()
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        if port_testimony.focus_graph_preparation_identity != graph_testimony.preparation_identity() {
            return Err(NavigationDomainRouterError::FocusGraphMismatch);
        }

        // Recompute the complete successor ownership from this exact graph candidate.
        let mut computed_after = port_testimony.before_owned_focus_domains.clone();
        for domain_id in graph_testimony.removals() {
            if !computed_after.remove(domain_id) {
                return Err(NavigationDomainRouterError::FocusGraphMismatch);
            }
        }

        for domain_id in graph_testimony.additions() {
            if !computed_after.insert(*domain_id) {
                return Err(NavigationDomainRouterError::FocusGraphMismatch);
            }
        }

        if computed_after != *port_testimony.after_owned_focus_domains {
            return Err(NavigationDomainRouterError::FocusGraphMismatch);
        }

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        if state.state_generation != expected_router_generation {
            return Err(NavigationDomainRouterError::StaleGeneration);
        }

        let binding = state.roots.get(&root_id).ok_or(NavigationDomainRouterError::UnknownRoot(root_id))?;
        if binding.focus_binding_port.port_id() != port_testimony.port_id {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        let current_claims = state
            .focus_domain_claims
            .iter()
            .filter_map(|(domain_id, owner)| (*owner == root_id).then_some(*domain_id))
            .collect::<HashSet<_>>();
        if current_claims != *port_testimony.before_owned_focus_domains
            || port_testimony
                .before_owned_focus_domains
                .iter()
                .any(|domain_id| state.focus_domain_claims.get(domain_id) != Some(&root_id))
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        if let Some(domain_id) = port_testimony
            .after_owned_focus_domains
            .difference(port_testimony.before_owned_focus_domains)
            .copied()
            .find(|domain_id| state.focus_domain_claims.contains_key(domain_id))
        {
            return Err(NavigationDomainRouterError::DuplicateFocusDomain(domain_id));
        }

        let next_router_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;
        let preparation_identity = allocate_router_preparation_identity()?;

        state.pending_preparation = Some(preparation_identity);

        Ok(PreparedRootFocusMembershipChange {
            router: self.clone(),
            guard_binding,
            preparation_identity,
            port_preparation_identity: port_testimony.preparation_identity,
            focus_graph_preparation_identity: graph_testimony.preparation_identity(),
            root_id,
            focus_binding_port_id: port_testimony.port_id,
            expected_port_generation: port_testimony.expected_generation,
            next_port_generation: port_testimony.next_generation,
            before_owned_focus_domains: port_testimony.before_owned_focus_domains.clone(),
            after_owned_focus_domains: port_testimony.after_owned_focus_domains.clone(),
            next_surface: port_testimony.next_surface,
            next_focus_domain: port_testimony.next_focus_domain,
            expected_router_generation,
            next_router_generation,
            begun: false,
            applied: false,
            completed: false,
        })
    }

    /// Begin the prepared complete focus-membership claim publication.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, lost domain/lease/revision, non-stable phase or repeated begin.
    pub fn begin_root_focus_membership_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRootFocusMembershipChange) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Stable);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert!(!prepared.begun);

        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        prepared.begun = true;
    }

    /// Replace focus claims after the exact port membership change has committed.
    ///
    /// Validate its preparation/graph identities, successor revision/current binding and
    /// complete next membership before removing old claims and installing new ones.
    ///
    /// # Panics
    ///
    /// Panics for an invalid begun/apply sequence, changed domain/lease/phase/port successor,
    /// missing old claims or colliding new claims.
    pub fn apply_root_focus_membership_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRootFocusMembershipChange) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.begun && !prepared.applied);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));

        let binding = state.roots.get(&prepared.root_id).expect("prepared root association must remain resident");
        assert_eq!(binding.focus_binding_port.port_id(), prepared.focus_binding_port_id);
        let snapshot = binding
            .focus_binding_port
            .snapshot_guarded(guard)
            .expect("focus-binding membership commit must precede router claim publication");

        {
            let port_state = binding.focus_binding_port.inner.state.borrow();
            assert_eq!(port_state.last_preparation_identity, prepared.port_preparation_identity);
            assert_eq!(port_state.last_focus_graph_preparation_identity, Some(prepared.focus_graph_preparation_identity));
        }

        assert_eq!(prepared.expected_port_generation.checked_next(), Some(prepared.next_port_generation));
        assert_eq!(snapshot.generation, prepared.next_port_generation);
        assert_eq!(snapshot.navigation_surface_id, prepared.next_surface);
        assert_eq!(snapshot.focus_domain_id, prepared.next_focus_domain);
        assert_eq!(snapshot.owned_focus_domains, prepared.after_owned_focus_domains);

        // Replace only the delta after verifying the complete committed port membership.
        for domain_id in prepared.before_owned_focus_domains.difference(&prepared.after_owned_focus_domains) {
            assert_eq!(state.focus_domain_claims.remove(domain_id), Some(prepared.root_id));
        }

        for domain_id in prepared.after_owned_focus_domains.difference(&prepared.before_owned_focus_domains) {
            assert!(state.focus_domain_claims.insert(*domain_id, prepared.root_id).is_none());
        }

        prepared.applied = true;
    }

    /// Finish an applied membership claim change and publish its next stable revision.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, missing begin/apply, domain/lease or committing phase.
    pub fn finish_root_focus_membership_commit_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedRootFocusMembershipChange) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.begun && prepared.applied);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));

        state.state_generation = prepared.next_router_generation;
        state.pending_preparation = None;
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Stable;
        prepared.completed = true;
    }

    /// Prepare one root's exact claims/routing retirement against its captured unwind plan.
    ///
    /// Validate guard, graph/port preparation identities, exact retiring ownership, router
    /// revision, port lease/preimage, priming/stack plan and explicit replacement root.
    /// Reserve the router lease without retiring claims, routing or association.
    pub fn prepare_root_retirement_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        root_id: NavigationRootId,
        expected_router_generation: NavigationRoutingGeneration,
        port_testimony: PreparedRootFocusBindingRetirementTestimony<'_>,
        graph_testimony: FocusDomainGraphMutationTestimony<'_>,
        delegation_plan: &NavigationRootDelegationRetirementPlan,
    ) -> Result<PreparedRootRetirement, NavigationDomainRouterError> {
        self.validate_guard(guard)?;
        let guard_binding = DomainGuardBinding::from_guard(guard);

        if port_testimony.guard_binding != guard_binding
            || port_testimony.root_id != root_id
            || graph_testimony.interaction_domain_id() != guard.interaction_domain_id()
            || delegation_plan.guard_binding != guard_binding
            || delegation_plan.root_id != root_id
            || delegation_plan.expected_router_generation != expected_router_generation
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        let graph_removals = graph_testimony.removals().iter().copied().collect::<HashSet<_>>();
        if port_testimony.focus_graph_preparation_identity != graph_testimony.preparation_identity()
            || !graph_testimony.additions().is_empty()
            || graph_removals != *port_testimony.owned_focus_domains
        {
            return Err(NavigationDomainRouterError::FocusGraphMismatch);
        }

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        if state.state_generation != expected_router_generation {
            return Err(NavigationDomainRouterError::StaleGeneration);
        }

        if state.primed_root != delegation_plan.expected_primed_root
            || state.delegation_stack != delegation_plan.expected_delegation_stack
            || delegation_plan.remaining_delegation_len > state.delegation_stack.len()
        {
            return Err(NavigationDomainRouterError::StaleGeneration);
        }

        let binding = state.roots.get(&root_id).ok_or(NavigationDomainRouterError::UnknownRoot(root_id))?;
        if !binding.routable || binding.focus_binding_port.port_id() != port_testimony.port_id {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        {
            let port_state = binding.focus_binding_port.inner.state.borrow();
            if port_state.live_preparation != Some(port_testimony.preparation_identity)
                || port_state.generation != port_testimony.generation
                || port_state.navigation_surface_id != port_testimony.navigation_surface_id
                || port_state.focus_domain_id != port_testimony.focus_domain_id
                || port_state.owned_focus_domains != *port_testimony.owned_focus_domains
            {
                return Err(NavigationDomainRouterError::PreparedValueMismatch);
            }
        }

        let current_claims = state
            .focus_domain_claims
            .iter()
            .filter_map(|(domain_id, owner)| (*owner == root_id).then_some(*domain_id))
            .collect::<HashSet<_>>();
        if current_claims != *port_testimony.owned_focus_domains || state.focus_binding_port_claims.get(&port_testimony.port_id) != Some(&root_id) {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        match (state.primed_root == Some(root_id), delegation_plan.replacement_primed_root) {
            (false, Some(_)) => return Err(NavigationDomainRouterError::PreparedValueMismatch),
            (true, Some(replacement)) => {
                if replacement == root_id || !state.roots.get(&replacement).is_some_and(|binding| binding.routable) {
                    return Err(NavigationDomainRouterError::UnknownRoot(replacement));
                }
            }
            _ => {}
        }

        let next_router_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;
        let preparation_identity = allocate_router_preparation_identity()?;

        state.pending_preparation = Some(preparation_identity);

        Ok(PreparedRootRetirement {
            router: self.clone(),
            guard_binding,
            preparation_identity,
            port_preparation_identity: port_testimony.preparation_identity,
            focus_graph_preparation_identity: graph_testimony.preparation_identity(),
            root_id,
            overlay_owner_id: binding.overlay_owner_id,
            focus_binding_port_id: port_testimony.port_id,
            expected_port_generation: port_testimony.generation,
            next_port_generation: port_testimony.next_generation,
            retiring_focus_domains: graph_removals,
            replacement_primed_root: delegation_plan.replacement_primed_root,
            expected_delegation_stack: delegation_plan.expected_delegation_stack.clone(),
            remaining_delegation_len: delegation_plan.remaining_delegation_len,
            unwound_delegation_frames_top_first: delegation_plan.unwound_delegation_frames_top_first.clone(),
            current_effective_root: delegation_plan.current_effective_root,
            final_effective_root: delegation_plan.final_effective_root,
            expected_router_generation,
            next_router_generation,
            begun: false,
            claims_applied: false,
            routing_applied: false,
            association_removed: false,
            completed: false,
        })
    }

    pub(crate) fn prepare_domain_retirement_guarded(
        &self,
        guard: &DomainTransitionGuardToken,
        expected_router_generation: NavigationRoutingGeneration,
        port_testimonies: &[PreparedRootFocusBindingRetirementTestimony<'_>],
        graph_testimony: FocusDomainGraphMutationTestimony<'_>,
    ) -> Result<PreparedNavigationDomainRetirement, NavigationDomainRouterError> {
        // Whole-domain retirement requires an empty successor focus graph.
        self.validate_guard(guard)?;
        let guard_binding = DomainGuardBinding::from_guard(guard);

        if graph_testimony.interaction_domain_id() != guard.interaction_domain_id()
            || !graph_testimony.additions().is_empty()
            || graph_testimony.active_focus_domain_after().is_some()
            || !graph_testimony.parents_after().is_empty()
        {
            return Err(NavigationDomainRouterError::FocusGraphMismatch);
        }

        let graph_removals = graph_testimony.removals().iter().copied().collect::<HashSet<_>>();
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .ok_or(NavigationDomainRouterError::UnknownInteractionDomain(guard.interaction_domain_id()))?;
        state.prepare_mutation()?;

        let claimed_focus_domains = state.focus_domain_claims.keys().copied().collect::<HashSet<_>>();
        // Graph removal may include unclaimed domains; every router claim must still be covered.
        if state.state_generation != expected_router_generation
            || !claimed_focus_domains.is_subset(&graph_removals)
            || port_testimonies.len() != state.roots.len()
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        // Collect exact, disjoint root, port and focus-domain testimony before reserving publication.
        let mut seen_roots = HashSet::new();
        let mut seen_ports = HashSet::new();
        let mut testified_domains = HashSet::new();
        let mut roots = Vec::with_capacity(port_testimonies.len());

        // Validate every root and its live port reservation against the same graph candidate.
        for testimony in port_testimonies {
            // Preparation identities and unique participants prevent duplicate retirement testimony.
            if testimony.guard_binding != guard_binding
                || testimony.focus_graph_preparation_identity != graph_testimony.preparation_identity()
                || !seen_roots.insert(testimony.root_id)
                || !seen_ports.insert(testimony.port_id)
            {
                return Err(NavigationDomainRouterError::PreparedValueMismatch);
            }

            let binding = state
                .roots
                .get(&testimony.root_id)
                .ok_or(NavigationDomainRouterError::UnknownRoot(testimony.root_id))?;

            if !binding.routable
                || binding.focus_binding_port.port_id() != testimony.port_id
                || state.focus_binding_port_claims.get(&testimony.port_id) != Some(&testimony.root_id)
            {
                return Err(NavigationDomainRouterError::PreparedValueMismatch);
            }

            let port_state = binding.focus_binding_port.inner.state.borrow();
            // The port must still hold the exact captured retirement lease and current binding.
            if port_state.live_preparation != Some(testimony.preparation_identity)
                || port_state.generation != testimony.generation
                || port_state.navigation_surface_id != testimony.navigation_surface_id
                || port_state.focus_domain_id != testimony.focus_domain_id
                || port_state.owned_focus_domains != *testimony.owned_focus_domains
            {
                return Err(NavigationDomainRouterError::PreparedValueMismatch);
            }

            drop(port_state);

            // Each retired root must own precisely its testified portion of the router claims.
            for focus_domain_id in testimony.owned_focus_domains {
                if state.focus_domain_claims.get(focus_domain_id) != Some(&testimony.root_id) || !testified_domains.insert(*focus_domain_id) {
                    return Err(NavigationDomainRouterError::PreparedValueMismatch);
                }
            }

            roots.push(PreparedNavigationDomainRootRetirement {
                root_id:                          testimony.root_id,
                overlay_owner_id:                 binding.overlay_owner_id,
                focus_binding_port_id:            testimony.port_id,
                port_preparation_identity:        testimony.preparation_identity,
                focus_graph_preparation_identity: testimony.focus_graph_preparation_identity,
                expected_port_generation:         testimony.generation,
                next_port_generation:             testimony.next_generation,
                owned_focus_domains:              testimony.owned_focus_domains.clone(),
            });
        }

        // Require complete root, port and domain coverage before any publication reservation.
        if testified_domains != claimed_focus_domains
            || seen_ports != state.focus_binding_port_claims.keys().copied().collect::<HashSet<_>>()
            || seen_roots != state.roots.keys().copied().collect::<HashSet<_>>()
        {
            return Err(NavigationDomainRouterError::PreparedValueMismatch);
        }

        roots.sort_by_key(|root| root.root_id.0);
        let next_router_generation = state.state_generation.checked_next().ok_or(NavigationDomainRouterError::Exhausted)?;
        let preparation_identity = allocate_router_preparation_identity()?;

        // Reserve only after the complete domain candidate has passed all ownership checks.
        state.pending_preparation = Some(preparation_identity);

        Ok(PreparedNavigationDomainRetirement {
            router: self.clone(),
            guard_binding,
            preparation_identity,
            roots,
            retiring_focus_domains: claimed_focus_domains,
            expected_primed_root: state.primed_root,
            expected_delegation_stack: state.delegation_stack.clone(),
            expected_router_generation,
            next_router_generation,
            begun: false,
            claims_applied: false,
            routing_applied: false,
            associations_removed: false,
            completed: false,
        })
    }

    /// Begin the prepared root retirement and hide its intermediate claim/routing state.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, lost domain/lease/revision, non-stable phase or repeated begin.
    pub fn begin_root_retirement_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRootRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Stable);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert!(!prepared.begun);

        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        prepared.begun = true;
    }

    /// Remove root focus/port claims after its exact port retirement has committed.
    ///
    /// Require the captured retirement/graph identity, next revision and empty retired port.
    ///
    /// # Panics
    ///
    /// Panics for an invalid begun/claims stage, changed guard/router/domain/phase, mismatched
    /// port retirement, or claims not owned by the captured root.
    pub fn apply_root_retirement_claims_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRootRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        assert!(prepared.begun && !prepared.claims_applied);
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);

        let binding = state.roots.get(&prepared.root_id).expect("prepared retiring root must remain associated");
        let port_state = binding.focus_binding_port.inner.state.borrow();
        assert!(port_state.retired);
        assert_eq!(prepared.expected_port_generation.checked_next(), Some(prepared.next_port_generation));
        assert_eq!(port_state.generation, prepared.next_port_generation);
        assert_eq!(port_state.last_preparation_identity, prepared.port_preparation_identity);
        assert_eq!(port_state.last_focus_graph_preparation_identity, Some(prepared.focus_graph_preparation_identity));
        assert!(port_state.owned_focus_domains.is_empty());
        drop(port_state);

        // Port retirement must precede removal of the router's exact ownership claims.
        for domain_id in &prepared.retiring_focus_domains {
            assert_eq!(state.focus_domain_claims.remove(domain_id), Some(prepared.root_id));
        }
        assert_eq!(state.focus_binding_port_claims.remove(&prepared.focus_binding_port_id), Some(prepared.root_id));

        prepared.claims_applied = true;
    }

    /// Retire root routing and apply the captured delegation/priming plan after claim removal.
    ///
    /// # Panics
    ///
    /// Panics for an invalid claims/routing stage, foreign router/guard, missing or unroutable
    /// root, changed captured delegation/effective-root state, or an unexpected final route.
    pub fn apply_root_routing_retirement_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRootRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        assert!(prepared.claims_applied && !prepared.routing_applied);
        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");

        let binding = state.roots.get_mut(&prepared.root_id).expect("prepared retiring root must remain associated");
        assert!(binding.routable);

        binding.routable = false;
        assert_eq!(state.delegation_stack, prepared.expected_delegation_stack);
        assert_eq!(state.effective_root(), prepared.current_effective_root);

        state.delegation_stack.truncate(prepared.remaining_delegation_len);
        if state.primed_root == Some(prepared.root_id) {
            state.primed_root = prepared.replacement_primed_root;
        }

        assert_eq!(state.effective_root(), prepared.final_effective_root);
        prepared.routing_applied = true;
    }

    /// Remove the retired root association after its overlay owner has been unregistered.
    ///
    /// # Panics
    ///
    /// Panics for an invalid routing/removal stage, foreign router/guard, still-registered
    /// owner, missing association or a mismatched/still-routable root.
    pub fn remove_root_association_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedRootRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        assert!(prepared.routing_applied && !prepared.association_removed);
        assert_eq!(
            self.inner.coordinator.owner_registration_generation(prepared.overlay_owner_id),
            Err(OverlayDomainError::UnknownOwner(prepared.overlay_owner_id)),
            "overlay owner must be unregistered before router association removal"
        );

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        let removed = state.roots.remove(&prepared.root_id).expect("prepared retiring root must remain associated");
        assert_eq!(removed.overlay_owner_id, prepared.overlay_owner_id);
        assert!(!removed.routable);

        prepared.association_removed = true;
    }

    /// Finish root retirement after association removal and publish the next stable revision.
    ///
    /// # Panics
    ///
    /// Panics for another router/guard, missing removal/domain/lease or non-committing phase.
    pub fn finish_root_retirement_commit_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedRootRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.association_removed);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));

        state.state_generation = prepared.next_router_generation;
        state.pending_preparation = None;
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Stable;
        prepared.completed = true;
    }

    pub(crate) fn begin_domain_retirement_commit_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedNavigationDomainRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Stable);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(state.state_generation, prepared.expected_router_generation);
        assert!(!prepared.begun);

        // Block route snapshots before publishing any whole-domain retirement effects.
        state.snapshot_phase = NavigationRoutingSnapshotPhase::Committing;
        prepared.begun = true;
    }

    pub(crate) fn apply_domain_retirement_claims_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedNavigationDomainRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.begun && !prepared.claims_applied);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);

        // Qualify every retired port before removing the first router ownership claim.
        for root in &prepared.roots {
            let binding = state.roots.get(&root.root_id).expect("prepared retiring root must remain associated");
            let port_state = binding.focus_binding_port.inner.state.borrow();
            assert!(port_state.retired);
            assert_eq!(root.expected_port_generation.checked_next(), Some(root.next_port_generation));
            assert_eq!(port_state.generation, root.next_port_generation);
            assert_eq!(port_state.last_preparation_identity, root.port_preparation_identity);
            assert_eq!(port_state.last_focus_graph_preparation_identity, Some(root.focus_graph_preparation_identity));
            assert!(port_state.owned_focus_domains.is_empty());
        }

        assert_eq!(state.focus_domain_claims.keys().copied().collect::<HashSet<_>>(), prepared.retiring_focus_domains);

        // Remove only the captured roots' claims after all port retirements are confirmed.
        for root in &prepared.roots {
            for focus_domain_id in &root.owned_focus_domains {
                assert_eq!(state.focus_domain_claims.remove(focus_domain_id), Some(root.root_id));
            }
            assert_eq!(state.focus_binding_port_claims.remove(&root.focus_binding_port_id), Some(root.root_id));
        }

        assert!(state.focus_domain_claims.is_empty());
        assert!(state.focus_binding_port_claims.is_empty());

        prepared.claims_applied = true;
    }

    pub(crate) fn apply_domain_routing_retirement_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedNavigationDomainRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.claims_applied && !prepared.routing_applied);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.primed_root, prepared.expected_primed_root);
        assert_eq!(state.delegation_stack, prepared.expected_delegation_stack);

        // Retire every associated route before clearing priming and delegation.
        for root in &prepared.roots {
            let binding = state.roots.get_mut(&root.root_id).expect("prepared retiring root must remain associated");
            assert!(binding.routable);
            binding.routable = false;
        }

        state.primed_root = None;
        state.delegation_stack.clear();
        prepared.routing_applied = true;
    }

    pub(crate) fn remove_domain_root_associations_guarded(&self, guard: &DomainTransitionGuardToken, prepared: &mut PreparedNavigationDomainRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.routing_applied && !prepared.associations_removed);

        // All overlay owners must be unregistered before removing any root association.
        for root in &prepared.roots {
            assert_eq!(
                self.inner.coordinator.owner_registration_generation(root.overlay_owner_id),
                Err(OverlayDomainError::UnknownOwner(root.overlay_owner_id)),
                "overlay owner must be unregistered before domain root removal"
            );
        }

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get_mut(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");

        // Remove exactly the prepared root associations after owner retirement is complete.
        for root in &prepared.roots {
            let removed = state.roots.remove(&root.root_id).expect("prepared retiring root must remain associated");
            assert_eq!(removed.overlay_owner_id, root.overlay_owner_id);
            assert!(!removed.routable);
        }

        assert!(state.roots.is_empty());
        prepared.associations_removed = true;
    }

    pub(crate) fn finish_domain_retirement_commit_guarded(&self, guard: &DomainTransitionGuardToken, mut prepared: PreparedNavigationDomainRetirement) {
        self.assert_prepared_router(&prepared.router);
        self.assert_prepared_guard(guard, prepared.guard_binding);
        assert!(prepared.associations_removed);

        let mut domains = self.inner.domains.borrow_mut();
        let state = domains
            .get(&guard.interaction_domain_id())
            .expect("prepared router domain must remain registered");
        assert_eq!(state.snapshot_phase, NavigationRoutingSnapshotPhase::Committing);
        assert_eq!(state.pending_preparation, Some(prepared.preparation_identity));
        assert_eq!(prepared.expected_router_generation.checked_next(), Some(prepared.next_router_generation));

        // The domain must be completely vacant before its router registration can disappear.
        assert!(state.roots.is_empty());
        assert!(state.focus_binding_port_claims.is_empty());
        assert!(state.focus_domain_claims.is_empty());
        assert!(state.primed_root.is_none());
        assert!(state.delegation_stack.is_empty());

        // Terminal retirement removes registration instead of publishing a surviving revision.
        domains.remove(&guard.interaction_domain_id());
        prepared.completed = true;
    }

    fn assert_prepared_router(&self, prepared: &Self) {
        assert!(Rc::ptr_eq(&self.inner, &prepared.inner), "prepared navigation-domain value belongs to another router");
    }

    fn assert_prepared_guard(&self, guard: &DomainTransitionGuardToken, expected: DomainGuardBinding) {
        self.validate_guard(guard).expect("navigation-domain transition guard must remain live");
        assert_eq!(expected, DomainGuardBinding::from_guard(guard));
    }
}

fn release_router_preparation(router: &NavigationDomainRouter, interaction_domain_id: InteractionDomainId, preparation_identity: u64) {
    let mut domains = router.inner.domains.borrow_mut();
    if let Some(state) = domains.get_mut(&interaction_domain_id)
        && state.snapshot_phase == NavigationRoutingSnapshotPhase::Stable
        && state.pending_preparation == Some(preparation_identity)
    {
        state.pending_preparation = None;
    }
}

static NEXT_ROUTER_PREPARATION_IDENTITY: AtomicU64 = AtomicU64::new(1);

fn allocate_router_preparation_identity() -> Result<u64, NavigationDomainRouterError> {
    NEXT_ROUTER_PREPARATION_IDENTITY
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1))
        .map_err(|_| NavigationDomainRouterError::Exhausted)
}
