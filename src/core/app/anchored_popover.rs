//! HAL-415's closed, native primary-host occurrence. Application values stay
//! outside this owner; the tree owns exactly one ordinary candidate branch.
use super::*;
use crate::core::{
    composition::{Mount, MountError, flex, mount},
    event::{CancellationReason, InteractionDomainState, PhysicalGesturePress, PointerButton, SessionQualifiedInput},
    paint::ModalPaintBand,
    widget::Widget,
    widget_tree::{OwnedWidgetPresentationGeometry, WidgetAccessError, WidgetHandle, WidgetMountToken},
};
use std::{cell::RefCell, fmt};
use crate::runtime::actions::ActionLifetime;

/// Recorded reason for closing one anchored popover occurrence.
///
/// A reason describes occurrence closure, not whether application draft values
/// were applied or discarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopoverCloseReason {
    /// The matching handle requested closure from its permitted Screen update scope.
    Requested,
    /// A primary pointer or touch press outside the body requested closure.
    OutsidePress,
    /// Escape reached the occurrence's dismissal boundary.
    Escape,
    /// The original anchor was removed, hidden, disabled or otherwise became ineligible.
    AnchorUnavailable,
    /// Placement became unusable, or initial focus admission failed.
    PlacementUnavailable,
    /// Focus moved outside the open body.
    FocusLeft,
    /// Required attachment or owning Screen state became unavailable.
    HostUnavailable,
}

/// Lifecycle state recorded for one anchored popover occurrence.
///
/// This records admission and closure. Current geometry still determines input
/// eligibility; the value does not certify that a frame was presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopoverStatus {
    /// The mounted candidate awaits completed placement and initial focus admission.
    Pending,
    /// Initial placement and focus were admitted for this occurrence.
    Open,
    /// Terminal closure with its recorded [`PopoverCloseReason`], retained after removal.
    Closed(PopoverCloseReason),
}

/// Why an anchored popover could not open in its current owner scope.
#[derive(Debug, PartialEq, Eq)]
pub enum PopoverOpenError {
    /// No attached native base Screen update owner was active.
    WrongOwnerScope,
    /// The original host or base Screen mount could not be resolved.
    HostUnavailable,
    /// The current update owner has an active or queued modal.
    ModalActive,
    /// The anchor was outside the current base, ineligible or invalidated during construction.
    AnchorUnavailable,
    /// An occurrence already exists, including a pending or closed one awaiting removal.
    AlreadyOpen,
    /// Checked anchor resolution failed; retains the original access error.
    Access(WidgetAccessError),
    /// Body construction or phase admission failed; retains the original mount error.
    Mount(MountError),
}

impl fmt::Display for PopoverOpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Access(e) => write!(f, "Popover anchor: {e}"),
            Self::Mount(e) => write!(f, "Popover construction: {e}"),
            other => write!(f, "Popover open refused: {other:?}"),
        }
    }
}

impl std::error::Error for PopoverOpenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(e) => Some(e),
            Self::Mount(e) => Some(e),
            _ => None,
        }
    }
}

/// A capability for one occurrence, not ownership of application draft state.
/// Its terminal status survives tree retirement. Dropping it does not close.
///
/// Clones observe the same occurrence. Application state and draft values remain
/// with their original owners.
#[derive(Clone, Debug)]
pub struct PopoverHandle {
    status: Rc<Cell<PopoverStatus>>,
}

impl PopoverHandle {
    /// Returns this exact occurrence's recorded [`PopoverStatus`].
    ///
    /// All clones share the value, which survives body retirement. Reading it does
    /// not perform placement, focus or presentation work.
    pub fn status(&self) -> PopoverStatus {
        self.status.get()
    }

    /// Qualify an original ordinary control in this exact open occurrence at
    /// the attached native primary base Screen's deferred update boundary.
    /// This is a read of current admission, not a new hit test or a focus request.
    pub fn admits_control<W: Widget>(&self, tree: &WidgetTree, control: &WidgetHandle<W>) -> bool {
        let scope = tree.anchored_popover.update.borrow().clone();
        self.admits_control_in_scope(tree, control, scope.as_ref())
    }

    /// HAL-422 structural settlement uses the same occurrence/member facts in
    /// the attached base reducer, which also owns checked action enrollment.
    pub(crate) fn admits_bar_control<W: Widget>(&self, tree: &WidgetTree, app: &AppContext, control: &WidgetHandle<W>) -> bool {
        let Some(scope) = tree.anchored_popover.bar_reducer.borrow().clone() else {
            return false;
        };

        if !Rc::ptr_eq(&scope.app, app.window_views.app_identity())
            || app.screen_invalidate_requested
            || app.window_views.has_pending_primary_base_change(&scope.entry, &app.nav_queue)
        {
            return false;
        }

        self.admits_control_in_scope(tree, control, Some(&scope.owner))
    }

    fn admits_control_in_scope<W: Widget>(&self, tree: &WidgetTree, control: &WidgetHandle<W>, scope: Option<&UpdateOwner>) -> bool {
        if crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active() {
            return false;
        }

        let Some(scope) = scope else { return false };
        let Some(current) = tree.anchored_popover.current.as_ref() else {
            return false;
        };

        if scope.modal
            || current.host != scope.host
            || current.base != scope.base
            || tree.anchored_popover.native_host.as_ref() != Some(&scope.host)
            || !Rc::ptr_eq(&self.status, &current.status)
            || current.status.get() != PopoverStatus::Open
            || !placement_basis_current(tree, current)
        {
            return false;
        }

        let Ok(node) = tree.resolve_widget(control) else { return false };
        let Some(body) = current.body_node(tree) else { return false };
        let Some(host) = current_mount(tree, &current.host) else { return false };

        if node == body
            || !tree.is_descendant_or_same(node, body)
            || !anchor_eligible(tree, node, host)
            || !tree.read_widget(control, |widget| widget.focusable()).unwrap_or(false)
        {
            return false;
        }

        // The admitted input may have dirtied its own layout. The completed
        // placement basis and exact live member still qualify; no second Layout
        // or routing operation is performed at settlement.
        let placement = current.geometry.expect("current placement basis");

        tree.own_presentation_geometry(node, placement.scale).is_some_and(|geometry| {
            geometry
                .rect
                .translate(-geometry.cumulative_scroll.0, -geometry.cumulative_scroll.1)
                .intersection(&geometry.clip)
                .and_then(|visible| visible.intersection(&geometry.root_viewport))
                .and_then(|visible| visible.intersection(&placement.body))
                .is_some_and(|visible| visible.width > 0.0 && visible.height > 0.0)
        })
    }

    /// Request close only during this native base Screen's ordinary update.
    /// A foreign, closed, replaced or out-of-scope capability has no effect.
    ///
    /// Returns `true` when this occurrence receives a new close request. Its recorded
    /// reason becomes [`PopoverCloseReason::Requested`]; deferred cleanup retains
    /// the existing interaction and tree owners.
    pub fn close(&self, tree: &mut WidgetTree) -> bool {
        if crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active() {
            return false;
        }

        let Some(scope) = tree.anchored_popover.update.borrow().clone() else {
            return false;
        };

        let Some(current) = tree.anchored_popover.current.as_ref() else {
            return false;
        };

        if !Rc::ptr_eq(&self.status, &current.status) || current.host != scope.host || current.base != scope.base || !current.live(tree) {
            return false;
        }

        request_close(tree, PopoverCloseReason::Requested)
    }
}

#[derive(Clone)]
struct UpdateOwner {
    host:  WidgetMountToken,
    base:  WidgetMountToken,
    modal: bool,
}

#[derive(Clone)]
pub(super) struct BarReducerOwner {
    owner: UpdateOwner,
    app:   Rc<()>,
    entry: ActionLifetime,
}

pub(super) struct UpdateScope<T>(Rc<RefCell<Option<T>>>);

impl<T> Drop for UpdateScope<T> {
    fn drop(&mut self) {
        self.0.borrow_mut().take();
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Geometry {
    anchor:   RectF,
    viewport: RectF,
    body:     RectF,
    scale:    f32,
}

struct Occurrence {
    host:           WidgetMountToken,
    base:           WidgetMountToken,
    anchor:         WidgetMountToken,
    body:           WidgetHandle<crate::widgets::flex::Flex>,
    status:         Rc<Cell<PopoverStatus>>,
    geometry:       Option<Geometry>,
    previous_focus: Option<WidgetMountToken>,
}

impl Occurrence {
    fn body_node(&self, tree: &WidgetTree) -> Option<NodeId> {
        tree.resolve_widget(&self.body).ok()
    }

    fn live(&self, tree: &WidgetTree) -> bool {
        [&self.host, &self.base, &self.anchor]
            .into_iter()
            .all(|mount| current_mount(tree, mount).is_some())
            && self.body_node(tree).is_some_and(|body| tree.parent(body) == current_mount(tree, &self.host))
    }
}

#[derive(Default)]
pub(crate) struct State {
    native_host: Option<WidgetMountToken>,
    update:      Rc<RefCell<Option<UpdateOwner>>>,
    bar_reducer: Rc<RefCell<Option<BarReducerOwner>>>,
    current:     Option<Occurrence>,
    consumed:    Vec<Rc<PhysicalGesturePress>>,
}

impl Drop for State {
    fn drop(&mut self) {
        if let Some(current) = &self.current {
            if !matches!(current.status.get(), PopoverStatus::Closed(_)) {
                current.status.set(PopoverStatus::Closed(PopoverCloseReason::HostUnavailable));
            }
        }
    }
}

fn current_mount(tree: &WidgetTree, mount: &WidgetMountToken) -> Option<NodeId> {
    (tree.concrete_mount(mount.owner()).as_ref() == Some(mount))
        .then(|| tree.find_by_id(mount.owner()))
        .flatten()
}

#[cfg(any(not(target_arch = "wasm32"), test))]
pub(crate) fn register_native_primary(tree: &mut WidgetTree, host: NodeId) {
    tree.anchored_popover.native_host = tree.node(host).and_then(|n| tree.concrete_mount(n.id));
}

fn native_base_owner(app: &AppRoot, tree: &WidgetTree, base: NodeId) -> Option<UpdateOwner> {
    tree.anchored_popover.native_host.as_ref().and_then(|host| {
        (app.composition_window == WindowId::PRIMARY && current_mount(tree, host) == Some(app.root_node))
            .then(|| tree.node(base).and_then(|n| tree.concrete_mount(n.id)))
            .flatten()
            .map(|base| UpdateOwner {
                host: host.clone(),
                base,
                modal: !app.modals.is_empty() || app.context.nav_queue.iter().any(|cmd| matches!(cmd, NavCommand::OpenModal(_))),
            })
    })
}

/// Called only around the actual attached base Screen::update, never a modal,
/// child window, mount callback, Layout, Paint or arbitrary WidgetTree update.
pub(super) fn update_base(app: &AppRoot, tree: &mut WidgetTree, base: NodeId, body: impl FnOnce(&mut WidgetTree)) {
    *tree.anchored_popover.update.borrow_mut() = native_base_owner(app, tree, base);
    let _scope = UpdateScope(tree.anchored_popover.update.clone());
    body(tree);
}

/// Exact membership admission during the already existing base Screen reducer.
/// Opening, closing and HAL-421 admission retain the original update scope.
pub(super) fn bar_reducer_scope(app: &AppRoot, tree: &WidgetTree, base: NodeId, lifetime: &ActionLifetime) -> Option<UpdateScope<BarReducerOwner>> {
    let current = tree.anchored_popover.current.as_ref()?;

    if current.status.get() != PopoverStatus::Open {
        return None;
    }

    let owner = native_base_owner(app, tree, base)?;
    *tree.anchored_popover.bar_reducer.borrow_mut() = Some(BarReducerOwner {
        owner,
        app: app.context.window_views.app_identity().clone(),
        entry: lifetime.clone(),
    });

    Some(UpdateScope(tree.anchored_popover.bar_reducer.clone()))
}

pub(crate) fn open<W: Widget, R: Mount>(tree: &mut WidgetTree, anchor: &WidgetHandle<W>, body: R) -> Result<(PopoverHandle, R::Output), PopoverOpenError> {
    let scope = tree.anchored_popover.update.borrow().clone().ok_or(PopoverOpenError::WrongOwnerScope)?;

    // Validate this update owner and its original anchor before constructing a body.
    if crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active() {
        return Err(PopoverOpenError::Mount(MountError::WrongPhase));
    }

    if scope.modal {
        return Err(PopoverOpenError::ModalActive);
    }

    let host = current_mount(tree, &scope.host).ok_or(PopoverOpenError::HostUnavailable)?;
    let base = current_mount(tree, &scope.base).ok_or(PopoverOpenError::HostUnavailable)?;
    let anchor_node = tree.resolve_widget(anchor).map_err(PopoverOpenError::Access)?;

    if !tree.is_descendant_or_same(anchor_node, base) || !anchor_eligible(tree, anchor_node, host) {
        return Err(PopoverOpenError::AnchorUnavailable);
    }

    if tree.anchored_popover.current.is_some() {
        return Err(PopoverOpenError::AlreadyOpen);
    }

    let anchor = tree
        .concrete_mount(tree.node(anchor_node).unwrap().id)
        .ok_or(PopoverOpenError::AnchorUnavailable)?;

    // Install one candidate, then recheck its host/base/anchor before publication.
    let (body, (output,)) = mount(tree, host, flex(crate::widgets::flex::Flex::column(), (body,)).capture()).map_err(PopoverOpenError::Mount)?;

    if current_mount(tree, &scope.host) != Some(host)
        || current_mount(tree, &scope.base) != Some(base)
        || current_mount(tree, &anchor) != Some(anchor_node)
        || !anchor_eligible(tree, anchor_node, host)
    {
        if let Ok(candidate) = tree.resolve_widget(&body) {
            tree.remove_node(candidate);
        }

        return Err(PopoverOpenError::AnchorUnavailable);
    }

    let status = Rc::new(Cell::new(PopoverStatus::Pending));
    let handle = PopoverHandle { status: status.clone() };

    tree.anchored_popover.current = Some(Occurrence {
        host: scope.host,
        base: scope.base,
        anchor,
        body,
        status,
        geometry: None,
        previous_focus: None,
    });

    Ok((handle, output))
}

fn anchor_eligible(tree: &WidgetTree, anchor: NodeId, host: NodeId) -> bool {
    let mut node = Some(anchor);

    while let Some(id) = node {
        let Some(n) = tree.node(id) else { return false };

        if tree.is_collapsed_split_child(id)
            || !tree.composite_presentation_visible(id)
            || crate::core::widget_availability::effective(n.widget.as_ref()).is_some_and(|p| !p.enabled)
        {
            return false;
        }

        if id == host {
            return true;
        }

        node = n.parent;
    }

    false
}

fn anchor_geometry(tree: &WidgetTree, current: &Occurrence, scale: f32) -> Option<(RectF, RectF)> {
    if !current.live(tree) {
        return None;
    }

    let host = current_mount(tree, &current.host)?;
    let anchor = current_mount(tree, &current.anchor)?;
    let base = current_mount(tree, &current.base)?;

    if !tree.is_descendant_or_same(anchor, base) || !anchor_eligible(tree, anchor, host) {
        return None;
    }

    let OwnedWidgetPresentationGeometry {
        rect,
        cumulative_scroll,
        root_viewport,
        clip,
        ..
    } = tree.own_presentation_geometry(anchor, scale)?;

    let displayed = rect.translate(-cumulative_scroll.0, -cumulative_scroll.1);
    let visible = displayed.intersection(&clip)?.intersection(&root_viewport)?;

    (visible.width > 0.0 && visible.height > 0.0 && root_viewport.width > 0.0 && root_viewport.height > 0.0).then_some((visible, root_viewport))
}

pub(crate) fn body_child(tree: &WidgetTree, host: NodeId, child: NodeId) -> bool {
    tree.anchored_popover
        .current
        .as_ref()
        .is_some_and(|c| current_mount(tree, &c.host) == Some(host) && c.body_node(tree) == Some(child))
}

pub(crate) fn contains(tree: &WidgetTree, node: NodeId) -> bool {
    tree.anchored_popover
        .current
        .as_ref()
        .and_then(|c| c.body_node(tree))
        .is_some_and(|root| tree.is_descendant_or_same(node, root))
}

pub(crate) fn admitted(tree: &WidgetTree) -> bool {
    tree.anchored_popover
        .current
        .as_ref()
        .is_some_and(|c| c.status.get() == PopoverStatus::Open && geometry_current(tree, c))
}

pub(super) fn pending_publication(tree: &WidgetTree, host: NodeId) -> bool {
    tree.anchored_popover
        .current
        .as_ref()
        .is_some_and(|c| current_mount(tree, &c.host) == Some(host) && c.status.get() == PopoverStatus::Pending)
}

pub(crate) fn branch_visible(tree: &WidgetTree, node: NodeId) -> bool {
    !contains(tree, node) || admitted(tree)
}

/// Local invalidation during a qualified original event does not retire its
/// mounted target or an existing capture. Fresh hit/paint/focus admission uses
/// the stricter completed-layout check and the AppRoot input boundary.
pub(crate) fn branch_participates(tree: &WidgetTree, node: NodeId) -> bool {
    !contains(tree, node)
        || tree
            .anchored_popover
            .current
            .as_ref()
            .is_some_and(|c| c.status.get() == PopoverStatus::Open && placement_basis_current(tree, c))
}

pub(crate) fn focus_admissible(tree: &WidgetTree, node: NodeId) -> bool {
    contains(tree, node)
        && tree
            .anchored_popover
            .current
            .as_ref()
            .is_some_and(|c| !matches!(c.status.get(), PopoverStatus::Closed(_)) && geometry_current(tree, c))
}

pub(crate) fn body_declaration(tree: &WidgetTree, host: NodeId) -> Option<WidgetMountToken> {
    let c = tree.anchored_popover.current.as_ref()?;
    (current_mount(tree, &c.host) == Some(host))
        .then(|| c.body_node(tree).and_then(|id| tree.node(id)).and_then(|n| tree.concrete_mount(n.id)))
        .flatten()
}

pub(crate) fn routing_body(tree: &WidgetTree, root: Option<NodeId>) -> Option<(NodeId, NodeId)> {
    if !admitted(tree) {
        return None;
    }

    let c = tree.anchored_popover.current.as_ref()?;
    let host = current_mount(tree, &c.host)?;

    if root.is_some_and(|root| root != host) {
        return None;
    }

    Some((host, c.body_node(tree)?))
}

pub(crate) fn priority_hit(
    tree: &WidgetTree,
    x: f32,
    y: f32,
    root: Option<NodeId>,
) -> Option<(crate::core::event::HitTestResult, crate::core::event::PointerRouteOrigin)> {
    let (host, body) = routing_body(tree, root)?;
    tree.anchored_popover_priority_hit(host, body, x, y)
}

// Compare the recorded placement basis without requiring clean Layout flags.
fn placement_basis_current(tree: &WidgetTree, current: &Occurrence) -> bool {
    let Some(g) = current.geometry else { return false };
    let Some((anchor, viewport)) = anchor_geometry(tree, current, g.scale) else {
        return false;
    };

    if anchor != g.anchor || viewport != g.viewport {
        return false;
    }

    let Some(host) = current_mount(tree, &current.host) else { return false };
    let Some(body) = current.body_node(tree) else { return false };

    tree.get_rect(body) == Some(g.body) && tree.geometry_scale_for(host).is_none_or(|s| s == g.scale)
}

// Fresh presentation/input admission also needs settled host and body Layout.
fn geometry_current(tree: &WidgetTree, current: &Occurrence) -> bool {
    placement_basis_current(tree, current)
        && current_mount(tree, &current.host).is_some_and(|host| tree.node(host).is_some_and(|n| !n.dirty_layout))
        && current.body_node(tree).is_some_and(|body| tree.node(body).is_some_and(|n| !n.dirty_layout))
}

pub(crate) fn request_close(tree: &mut WidgetTree, reason: PopoverCloseReason) -> bool {
    let Some(c) = tree.anchored_popover.current.as_ref() else { return false };

    if matches!(c.status.get(), PopoverStatus::Closed(_)) {
        return false;
    }

    c.status.set(PopoverStatus::Closed(reason));

    if let Some(node) = c.body_node(tree) {
        tree.mark_paint_dirty(node);
        tree.invalidate_hit_test_grid_for(node);
    }

    true
}

pub(crate) fn removing(tree: &mut WidgetTree, root: NodeId) {
    let Some(c) = tree.anchored_popover.current.as_ref() else { return };

    let host_lost = [&c.host, &c.base]
        .into_iter()
        .filter_map(|m| current_mount(tree, m))
        .any(|id| tree.is_descendant_or_same(id, root));
    let anchor_lost = current_mount(tree, &c.anchor).is_some_and(|id| tree.is_descendant_or_same(id, root));
    let body_lost = c.body_node(tree).is_some_and(|id| tree.is_descendant_or_same(id, root));

    if host_lost || body_lost {
        request_close(tree, PopoverCloseReason::HostUnavailable);
    } else if anchor_lost {
        request_close(tree, PopoverCloseReason::AnchorUnavailable);
    }
}

/// Final allocation belongs to the existing native Layout guard, after scroll
/// settlement. No child is measured here and no additional Layout entry exists.
pub(super) fn settle_geometry(tree: &mut WidgetTree, host: NodeId, scale: f32) {
    let Some(c) = tree.anchored_popover.current.as_ref() else { return };

    if current_mount(tree, &c.host) != Some(host) || matches!(c.status.get(), PopoverStatus::Closed(_)) {
        return;
    }

    let Some(body) = c.body_node(tree) else {
        request_close(tree, PopoverCloseReason::HostUnavailable);
        return;
    };

    if [host, body].into_iter().any(|id| tree.node(id).is_none_or(|node| node.dirty_layout)) || tree.has_pending_widget_availability_in_root(host) {
        return;
    }

    let Some((anchor, viewport)) = anchor_geometry(tree, c, scale) else {
        request_close(tree, PopoverCloseReason::AnchorUnavailable);
        return;
    };

    let Some(size) = tree.get_cached_size(body) else { return };
    let finite = [size.width, size.height, viewport.width, viewport.height]
        .into_iter()
        .all(|v| v.is_finite() && v > 0.0);

    if !finite
        || size.width > viewport.width
        || size.height > viewport.height
        || (anchor.bottom() + size.height > viewport.bottom() && anchor.y - size.height < viewport.y)
    {
        request_close(tree, PopoverCloseReason::PlacementUnavailable);
        return;
    }

    let (rect, _) = crate::core::popup::compute_popup_rect(anchor, size.width, size.height, viewport.right(), viewport.bottom());
    let geometry = Geometry {
        anchor,
        viewport,
        body: rect,
        scale,
    };

    let changed = c.geometry != Some(geometry) || tree.get_rect(body) != Some(rect);

    if changed {
        tree.set_rect(body, rect);
        compute_absolute_positions(tree, body, tree.get_absolute_xy(host).unwrap_or(Point::zero()));
        compute_absolute_paint_rects(tree, body, tree.get_absolute_paint_rect(host).map_or(Point::zero(), |r| Point::new(r.x, r.y)));
        tree.compute_viewports(body);
        tree.invalidate_hit_test_grid_for(body);
        tree.mark_paint_dirty(body);
    }

    tree.anchored_popover.current.as_mut().unwrap().geometry = Some(geometry);

    // Providers in the relocated branch must use its final canonical allocation.
    if changed {
        post_layout_populate_input_projections_in_roots(tree, Some(&[body]));
    }
}

pub(super) fn qualify_interpolation(tree: &mut WidgetTree, rects: &InterpolatedVisualRects) {
    let Some(c) = tree.anchored_popover.current.as_ref() else { return };

    // Reject body interpolation before walking the original anchor-to-host chain.
    if let Some(body) = c.body_node(tree) {
        if rects.iter().any(|(owner, rect)| {
            tree.find_by_id(*owner)
                .is_some_and(|id| tree.is_descendant_or_same(id, body) && tree.get_absolute_paint_rect(id) != Some(*rect))
        }) {
            request_close(tree, PopoverCloseReason::PlacementUnavailable);
            return;
        }
    }

    let mut node = current_mount(tree, &c.anchor);

    while let Some(id) = node {
        let Some(n) = tree.node(id) else { break };

        if rects.get(&n.id).is_some_and(|rect| Some(*rect) != tree.get_absolute_paint_rect(id)) {
            request_close(tree, PopoverCloseReason::PlacementUnavailable);
            return;
        }

        if n.id == c.host.owner() {
            break;
        }

        node = n.parent;
    }
}

fn focus_target(tree: &WidgetTree, root: NodeId) -> Option<TreeWidgetId> {
    let node = tree.node(root)?;

    if tree.is_collapsed_split_child(root) || !tree.composite_presentation_visible(root) {
        return None;
    }

    if node.widget.focusable() && crate::core::widget_availability::effective(node.widget.as_ref()).is_none_or(|p| p.enabled) {
        if tree.own_presentation_geometry(root, 1.0).is_some_and(|g| {
            g.rect
                .translate(-g.cumulative_scroll.0, -g.cumulative_scroll.1)
                .intersection(&g.clip)
                .is_some_and(|r| r.width > 0.0 && r.height > 0.0)
        }) {
            return Some(node.id);
        }
    }

    tree.children(root).into_iter().find_map(|child| focus_target(tree, child))
}

// Admit initial body focus once, then observe focus leaving the open occurrence.
pub(super) fn settle_focus(tree: &mut WidgetTree, router: &mut EventRouter, state: &mut InteractionDomainState, text: &mut dyn TextEngine) {
    let Some(c) = tree.anchored_popover.current.as_ref() else { return };

    if !geometry_current(tree, c) {
        return;
    }

    let body = c.body_node(tree).unwrap();

    match c.status.get() {
        PopoverStatus::Pending => {
            let Some(target) = focus_target(tree, body) else {
                request_close(tree, PopoverCloseReason::PlacementUnavailable);
                return;
            };

            let previous = state.focus_manager.focused().and_then(|id| tree.concrete_mount(id));
            router.request_focus_with_text_engine(tree, target, state, Some(text));

            if state.focus_manager.focused() != Some(target) {
                request_close(tree, PopoverCloseReason::PlacementUnavailable);
                return;
            }

            let c = tree.anchored_popover.current.as_mut().unwrap();
            c.previous_focus = previous;
            c.status.set(PopoverStatus::Open);
            tree.invalidate_hit_test_grid_for(body);
            tree.mark_paint_dirty(body);
        }
        PopoverStatus::Open if !state.focus_manager.focused().is_some_and(|id| tree.is_descendant_of_node(id, body)) => {
            request_close(tree, PopoverCloseReason::FocusLeft);
        }
        _ => {}
    }
}

impl AppRoot {
    /// The post-route retirement owner. Clear scoped interaction before ordinary
    /// removal so the legacy destroyed-control index fallback never owns restore.
    pub(super) fn reconcile_anchored_popover(
        &self,
        tree: &mut WidgetTree,
        router: &mut EventRouter,
        state: &mut InteractionDomainState,
        text: &mut dyn TextEngine,
    ) {
        if self.composition_window != WindowId::PRIMARY {
            return;
        }

        // Revalidate occurrence ownership before considering anchor and focus state.
        if let Some(c) = tree.anchored_popover.current.as_ref() {
            let host_ok = c.live(tree)
                && current_mount(tree, &c.host) == Some(self.root_node)
                && current_mount(tree, &c.base) == self.base_screen_node
                && self.modals.is_empty()
                && !self.context.nav_queue.iter().any(|cmd| matches!(cmd, NavCommand::OpenModal(_)));

            if !host_ok {
                request_close(tree, PopoverCloseReason::HostUnavailable);
            }
        }

        if let Some(c) = tree.anchored_popover.current.as_ref() {
            if !matches!(c.status.get(), PopoverStatus::Closed(_)) {
                let anchor_ok = current_mount(tree, &c.anchor)
                    .zip(current_mount(tree, &c.host))
                    .is_some_and(|(anchor, host)| anchor_eligible(tree, anchor, host));

                if !anchor_ok {
                    request_close(tree, PopoverCloseReason::AnchorUnavailable);
                } else if c.status.get() == PopoverStatus::Open
                    && !state
                        .focus_manager
                        .focused()
                        .is_some_and(|id| c.body_node(tree).is_some_and(|body| tree.is_descendant_of_node(id, body)))
                {
                    request_close(tree, PopoverCloseReason::FocusLeft);
                }
            }
        }

        // The first Layout can establish geometry, but focus must precede the
        // next ordinary Update publication consumed by stock widget paint.
        // Pending output requests that existing deferred turn, never a late G1.
        settle_focus(tree, router, state, text);

        let closed = tree
            .anchored_popover
            .current
            .as_ref()
            .is_some_and(|c| matches!(c.status.get(), PopoverStatus::Closed(_)));

        if !closed {
            return;
        }

        let c = tree.anchored_popover.current.take().unwrap();
        let body = c.body_node(tree);

        if let Some(body) = body {
            let restore = state.focus_manager.focused().is_some_and(|id| tree.is_descendant_of_node(id, body));
            router.retire_anchored_popover_interaction(tree, body, state, text);

            if restore && c.status.get() != PopoverStatus::Closed(PopoverCloseReason::FocusLeft) && self.modals.is_empty() {
                if let Some(previous) = c.previous_focus.as_ref().and_then(|m| current_mount(tree, m)) {
                    if anchor_eligible(tree, previous, self.root_node) && focus_target(tree, previous) == tree.node(previous).map(|n| n.id) {
                        router.request_focus_with_text_engine(tree, tree.node(previous).unwrap().id, state, Some(text));
                    }
                }
            }

            tree.remove_node(body);
        }

        if self.pending_widget_teardowns.is_empty() && self.modals.stack.iter().all(|modal| modal.mounted_node.is_some()) {
            self.publish_modal_composition(tree);
        } else {
            // The navigation owner will declare the complete new mounted set.
            // Retired body membership is never reused while attachment is pending.
            tree.set_modal_composition(None, self.root_node);
        }
    }
}

/// Exact registry-minted physical provenance, retained beyond body teardown.
pub(super) fn consume_sequence_tail(
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut InteractionDomainState,
    input: &SessionQualifiedInput,
) -> bool {
    if let FusedInputEvent::FocusChanged { window_id, focused: false, .. } = input.event() {
        // Deactivation already owns ordinary session cancellation. A consumed
        // Down may never have installed one; retire only this window's receipts.
        tree.anchored_popover
            .consumed
            .retain(|press| press.window != *window_id || press.domain != state.focus_manager.interaction_domain_id);
    }

    let index = input
        .press
        .as_ref()
        .and_then(|press| tree.anchored_popover.consumed.iter().position(|old| Rc::ptr_eq(old, press)));

    let Some(index) = index else {
        tree.anchored_popover
            .consumed
            .retain(|press| press.state.get() != crate::core::event::PhysicalPressState::Completed);
        return false;
    };

    let press = input.press.as_ref().unwrap();

    if matches!(
        input.event(),
        FusedInputEvent::PointerUp { .. }
            | FusedInputEvent::DragEnd { cancelled: true, .. }
            | FusedInputEvent::TouchUp { .. }
            | FusedInputEvent::TouchCancel { .. }
    ) {
        tree.anchored_popover.consumed.remove(index);

        // A consumed Down need not have installed a session. Its late terminal
        // cannot cancel a different, newer press sharing the numeric pointer.
        if press.window == input.event().window_id()
            && press.domain == state.focus_manager.interaction_domain_id
            && tree.owns_geometry_cutoff(&press.cutoff)
            && state
                .gesture_registry
                .physical_press(press.pointer)
                .is_some_and(|live| Rc::ptr_eq(&live, press))
        {
            router.cancel_pointer_session_with_tree(tree, press.pointer, CancellationReason::SystemCancel, state);
        }
    }

    input.finish_delivery(true);
    true
}

/// None: ordinary App dispatch; Some(false): real body widgets bypass a lower
/// Screen handler; Some(true): the occurrence consumes this original input.
pub(super) fn pointer_input(app: &AppRoot, tree: &mut WidgetTree, state: &mut InteractionDomainState, input: &SessionQualifiedInput) -> Option<bool> {
    if app.composition_window != WindowId::PRIMARY || input.event().window_id() != WindowId::PRIMARY {
        return None;
    }

    if !app.modals.is_empty() {
        request_close(tree, PopoverCloseReason::HostUnavailable);
        return None;
    }

    let c = tree.anchored_popover.current.as_ref()?;

    if c.status.get() != PopoverStatus::Open {
        return None;
    }

    let host = current_mount(tree, &c.host)?;

    if !c.live(tree) || !anchor_eligible(tree, current_mount(tree, &c.anchor)?, host) {
        request_close(tree, PopoverCloseReason::AnchorUnavailable);
        return None;
    }

    let pointer = input.press.as_ref().map_or_else(
        || match input.event() {
            FusedInputEvent::TouchDown { pointer_id, .. }
            | FusedInputEvent::TouchMove { pointer_id, .. }
            | FusedInputEvent::TouchUp { pointer_id, .. }
            | FusedInputEvent::TouchCancel { pointer_id, .. } => *pointer_id,
            _ => crate::core::event::PointerId::MOUSE,
        },
        |press| press.pointer,
    );

    if !matches!(input.event(), FusedInputEvent::Scroll { .. }) && state.pointer_capture_manager.is_captured(pointer) {
        return Some(false);
    }

    if !geometry_current(tree, c) {
        // Unadmitted geometry grants no consuming authority. Existing captured
        // routing above and the exact receipts already consumed remain owners.
        return None;
    }
    let body = c.body_node(tree)?;
    let point = match input.event() {
        FusedInputEvent::PointerDown { pos, .. } | FusedInputEvent::TouchDown { pos, .. } | FusedInputEvent::Scroll { pos, .. } => Some(*pos),
        _ => None,
    };

    // Higher window foreground and body targets keep ordinary delivery.
    // Outside presses retain this occurrence's original physical sequence.
    if let Some(point) = point {
        let hit = tree.hit_test_for_routing_in_root(point.x, point.y, Some(host));

        if hit
            .as_ref()
            .is_some_and(|(hit, _)| tree.modal_band(hit.widget_id) == Some(ModalPaintBand::WindowForeground))
        {
            return Some(false);
        }

        let inside = hit.as_ref().is_some_and(|(hit, _)| tree.is_descendant_of_node(hit.widget_id, body)) || c.geometry.is_some_and(|g| g.body.contains(point));

        if inside {
            return Some(false);
        }

        if matches!(input.event(), FusedInputEvent::Scroll { .. }) {
            state.clear_wheel_scroll_capture();
            return Some(true);
        }

        if matches!(
            input.event(),
            FusedInputEvent::PointerDown {
                button: PointerButton::Primary,
                ..
            } | FusedInputEvent::TouchDown {
                button: PointerButton::Primary,
                ..
            }
        ) {
            // An input without native session provenance cannot acquire ownership.
            let Some(press) = input.press.as_ref() else { return Some(true) };

            tree.dismiss_nonmodal_popup_for_press_in_root(point, hit.map(|(h, _)| h.widget_id), Some(body));
            tree.anchored_popover.consumed.push(press.clone());
            request_close(tree, PopoverCloseReason::OutsidePress);
            return Some(true);
        }

        return Some(true);
    }

    if state.focus_manager.focused().is_some_and(|id| tree.is_descendant_of_node(id, body)) {
        Some(false)
    } else {
        None
    }
}

// Existing child Escape ownership precedes closure of the generic occurrence.
pub(super) fn escape(
    tree: &mut WidgetTree,
    router: &mut EventRouter,
    state: &mut InteractionDomainState,
    input: &SessionQualifiedInput,
    text: &mut dyn TextEngine,
) -> bool {
    if !admitted(tree) {
        return false;
    }

    let body = tree.anchored_popover.current.as_ref().unwrap().body_node(tree).unwrap();

    if let Some(owner) = tree.anchored_popover_stock_owner(body) {
        if let Some(key) = input.event().key_event() {
            if router.offer_anchored_popover_child_escape(tree, owner, key, state, text) {
                return true;
            }
        }
    }

    request_close(tree, PopoverCloseReason::Escape)
}
