use crate::compositor::Compositor;
use crate::core::event::{InteractionDomainId, InteractionDomains};
use crate::core::focus_authority::{
    FocusAuthorityError, FocusDomainAddition, FocusDomainId, FocusResolver,
    PreparedFocusDomainGraphMutation,
};
use crate::core::math::RectF;
use crate::core::navigation_domain_router::{
    NavigationDomainRouter, NavigationDomainRouterError, NavigationRootFocusBindingError,
    NavigationRootFocusBindingPort, NavigationRootFocusBindingPortId, PreparedRootAssociation,
    PreparedRootFocusBindingPortAdmission,
};
use crate::core::navigation_orchestrator::{
    NavigationRootId, NavigationRootPreparationError, NavigationRootRegistry, PreparedRegistryRoot,
    RootAdmissionPublicationCapability, SceneKeyAllocator,
};
use crate::core::overlay_domain_coordinator::{
    DomainTransitionGuardToken, OverlayActivationAdmission, OverlayDomainCoordinator,
    OverlayDomainError, OverlayOwnerLifecyclePort, PreparedOverlayOwnerRegistration,
};
use crate::model::navigation_host::NavigationHost;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationRootAdmissionError {
    UnknownInteractionDomain(InteractionDomainId),
    OwnerInteractionDomainMismatch,
    Registry(NavigationRootPreparationError),
    Overlay(OverlayDomainError),
    Focus(FocusAuthorityError),
    FocusBinding(NavigationRootFocusBindingError),
    Router(NavigationDomainRouterError),
}

impl From<NavigationRootPreparationError> for NavigationRootAdmissionError {
    fn from(value: NavigationRootPreparationError) -> Self {
        Self::Registry(value)
    }
}

impl From<OverlayDomainError> for NavigationRootAdmissionError {
    fn from(value: OverlayDomainError) -> Self {
        Self::Overlay(value)
    }
}

impl From<FocusAuthorityError> for NavigationRootAdmissionError {
    fn from(value: FocusAuthorityError) -> Self {
        Self::Focus(value)
    }
}

impl From<NavigationRootFocusBindingError> for NavigationRootAdmissionError {
    fn from(value: NavigationRootFocusBindingError) -> Self {
        Self::FocusBinding(value)
    }
}

impl From<NavigationDomainRouterError> for NavigationRootAdmissionError {
    fn from(value: NavigationDomainRouterError) -> Self {
        Self::Router(value)
    }
}

#[derive(Debug, Clone)]
pub struct NavigationApplicationCoordinator {
    overlay_domains: OverlayDomainCoordinator,
    navigation_domains: NavigationDomainRouter,
}

impl NavigationApplicationCoordinator {
    pub fn new(overlay_domains: OverlayDomainCoordinator) -> Self {
        Self {
            navigation_domains: NavigationDomainRouter::new(overlay_domains.clone()),
            overlay_domains,
        }
    }

    pub fn overlay_domains(&self) -> &OverlayDomainCoordinator {
        &self.overlay_domains
    }

    pub fn navigation_domains(&self) -> &NavigationDomainRouter {
        &self.navigation_domains
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_root_admission<'registry, 'compositor, 'focus>(
        &self,
        interaction_domains: &'focus mut InteractionDomains,
        registry: &'registry mut NavigationRootRegistry,
        compositor: &'compositor mut Compositor,
        interaction_domain_id: InteractionDomainId,
        root_id: NavigationRootId,
        host: NavigationHost,
        viewport: RectF,
        allocator: Box<dyn SceneKeyAllocator>,
        overlay_owner_port: OverlayOwnerLifecyclePort,
        focus_binding_port_id: NavigationRootFocusBindingPortId,
        initial_focus_domain_additions: &[FocusDomainAddition],
        initial_focus_domain_id: FocusDomainId,
    ) -> Result<
        PreparedNavigationRootAdmission<'registry, 'compositor, 'focus>,
        NavigationRootAdmissionError,
    > {
        if interaction_domains.state(interaction_domain_id).is_none() {
            return Err(NavigationRootAdmissionError::UnknownInteractionDomain(
                interaction_domain_id,
            ));
        }
        if overlay_owner_port.interaction_domain_id() != interaction_domain_id {
            return Err(NavigationRootAdmissionError::OwnerInteractionDomainMismatch);
        }
        let guard = self
            .overlay_domains
            .begin_domain_transition(interaction_domain_id)?;
        self.navigation_domains
            .validate_root_admission_absence_guarded(
                &guard,
                root_id,
                overlay_owner_port.owner_id(),
                focus_binding_port_id,
            )?;

        let prepared_root =
            registry.prepare_create_root(root_id, host, viewport, compositor, allocator)?;
        let prepared_initial_surface = prepared_root.current_surface();
        let prepared_owner = self.overlay_domains.prepare_owner_registration(
            overlay_owner_port,
            OverlayActivationAdmission::RouterEligibilityRequired,
        )?;
        let focus_manager = &mut interaction_domains
            .state_mut(interaction_domain_id)
            .expect("interaction domain was validated before root preparation")
            .focus_manager;
        let optional_initial_activation = focus_manager
            .active_focus_domain()
            .is_none()
            .then_some(initial_focus_domain_id);
        let resolver = FocusResolver::new();
        let prepared_focus_graph = resolver.prepare_focus_domain_graph_mutation(
            guard.focus_capability(),
            focus_manager,
            initial_focus_domain_additions,
            &[],
            vec![],
            optional_initial_activation,
        )?;
        let prepared_focus_binding = NavigationRootFocusBindingPort::prepare_create_guarded(
            &guard,
            prepared_root.root_id(),
            focus_binding_port_id,
            prepared_initial_surface,
            initial_focus_domain_id,
            prepared_focus_graph.testimony(),
        )?;
        let prepared_router_association =
            self.navigation_domains.prepare_root_association_guarded(
                &guard,
                prepared_root.root_id(),
                prepared_owner.owner_id(),
                prepared_focus_binding.testimony(),
                prepared_focus_graph.testimony(),
            )?;

        Ok(PreparedNavigationRootAdmission {
            application: self.clone(),
            prepared_router_association: Some(prepared_router_association),
            prepared_focus_binding: Some(prepared_focus_binding),
            prepared_focus_graph: Some(prepared_focus_graph),
            prepared_owner: Some(prepared_owner),
            prepared_root: Some(prepared_root),
            guard: Some(guard),
            completed: false,
        })
    }
}

pub struct PreparedNavigationRootAdmission<'registry, 'compositor, 'focus> {
    application: NavigationApplicationCoordinator,
    prepared_router_association: Option<PreparedRootAssociation>,
    prepared_focus_binding: Option<PreparedRootFocusBindingPortAdmission>,
    prepared_focus_graph: Option<PreparedFocusDomainGraphMutation<'focus>>,
    prepared_owner: Option<PreparedOverlayOwnerRegistration>,
    prepared_root: Option<PreparedRegistryRoot<'registry, 'compositor>>,
    guard: Option<DomainTransitionGuardToken>,
    completed: bool,
}

impl PreparedNavigationRootAdmission<'_, '_, '_> {
    pub fn root_id(&self) -> NavigationRootId {
        self.prepared_root
            .as_ref()
            .expect("prepared root admission is live")
            .root_id()
    }

    pub fn prepared_surface(&self) -> crate::compositor::SurfaceId {
        self.prepared_root
            .as_ref()
            .expect("prepared root admission is live")
            .current_surface()
    }

    pub fn prepared_surface_visibility(&self) -> Option<crate::compositor::SurfaceVisibility> {
        self.prepared_root
            .as_ref()
            .expect("prepared root admission is live")
            .current_surface_visibility()
    }

    pub fn commit(mut self) -> CommittedNavigationRootAdmission {
        let guard = self
            .guard
            .as_ref()
            .expect("prepared root admission guard is live");
        let association = self
            .prepared_router_association
            .as_mut()
            .expect("prepared router association is live");
        self.application
            .navigation_domains
            .begin_root_association_commit_guarded(guard, association);

        self.application.overlay_domains.commit_owner_registration(
            self.prepared_owner
                .take()
                .expect("prepared owner registration is live"),
        );
        FocusResolver::new().commit_focus_domain_graph_mutation(
            guard.focus_capability(),
            self.prepared_focus_graph
                .take()
                .expect("prepared focus graph is live"),
        );
        let focus_binding = NavigationRootFocusBindingPort::commit_create_guarded(
            guard,
            self.prepared_focus_binding
                .take()
                .expect("prepared focus binding is live"),
        );
        self.application
            .navigation_domains
            .apply_root_association_commit_guarded(guard, association, focus_binding.clone());

        let prepared_root = self
            .prepared_root
            .take()
            .expect("prepared registry root is live");
        let root_capability =
            RootAdmissionPublicationCapability::new(prepared_root.publication_binding());
        let root_id = prepared_root.commit_guarded(root_capability);
        self.application
            .navigation_domains
            .finish_root_association_commit_guarded(
                guard,
                self.prepared_router_association
                    .take()
                    .expect("prepared router association is live"),
            );
        self.completed = true;
        self.guard.take();
        CommittedNavigationRootAdmission {
            root_id,
            focus_binding,
        }
    }
}

impl Drop for PreparedNavigationRootAdmission<'_, '_, '_> {
    fn drop(&mut self) {
        if self.completed {
            return;
        }
        self.prepared_router_association.take();
        self.prepared_focus_binding.take();
        self.prepared_focus_graph.take();
        self.prepared_owner.take();
        self.prepared_root.take();
        self.guard.take();
    }
}

#[derive(Debug, Clone)]
pub struct CommittedNavigationRootAdmission {
    pub root_id: NavigationRootId,
    pub focus_binding: NavigationRootFocusBindingPort,
}
