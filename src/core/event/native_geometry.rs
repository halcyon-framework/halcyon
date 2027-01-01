//! HAL-424 direct geometry in the existing per-window gesture domain.
//! Native samples are sealed at ingress, and ordinary arbitration is still
//! the sole means of obtaining the region's capture.
use super::{
    FusedInputEvent, GestureCandidateId, GestureRegistry, GestureSessionId, InteractionDomainId, PhysicalGesturePress, PointerButton, PointerId, PointerType,
    SessionQualifiedInput, WindowId,
};
use crate::{
    core::{
        app::{
            WindowGeometry, WindowResizeDirection,
            window_chrome::{chrome_member_available, chrome_member_participates, current_node},
        },
        composition::{WindowRegion, WindowRegionOperation},
        widget_tree::{NodeId, WidgetMountToken, WidgetTree},
    },
    widgets::screen_host::ScreenHost,
};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DesktopBasis {
    pub display:        u32,
    pub main_display:   u32,
    pub main_height:    f64,
    pub display_bounds: [f64; 4],
    pub scale:          f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct NativeGeometryObservation {
    pub basis: DesktopBasis,

    /// Native outer rectangle, in Quartz desktop points.
    pub outer: [f64; 4],

    pub minimum:       [f64; 2],
    pub maximum:       [f64; 2],
    pub window_number: i64,
    pub ordinary:      bool,
}

impl NativeGeometryObservation {
    fn valid(self) -> bool {
        self.ordinary
            && self.basis.scale.is_finite()
            && self.basis.scale > 0.0
            && self.outer.into_iter().all(f64::is_finite)
            && (0..2).all(|axis| {
                self.minimum[axis].is_finite()
                    && self.maximum[axis].is_finite()
                    && self.minimum[axis] >= 0.0
                    && self.maximum[axis] > 0.0
                    && self.maximum[axis] >= 1.0 / self.basis.scale
                    && self.maximum[axis] >= self.minimum[axis]
                    && self.outer[axis + 2] > 0.0
            })
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn from_platform(value: winit::platform::macos::NativeGeometryObservation) -> Self {
        Self {
            basis:         DesktopBasis {
                display:        value.basis.display,
                main_display:   value.basis.main_display,
                main_height:    value.basis.main_height,
                display_bounds: value.basis.display_bounds,
                scale:          value.basis.backing_scale,
            },
            outer:         value.outer,
            minimum:       value.minimum,
            maximum:       value.maximum,
            window_number: value.window_number,
            ordinary:      value.ordinary,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NativePointerPhase {
    Down,
    Drag,
    Up,
}

#[derive(Clone, Debug)]
enum SourcePress {
    #[cfg(target_os = "macos")]
    Mac(winit::platform::macos::NativePointerEvent),
    #[cfg(test)]
    Fixture(Rc<()>),
}

/// Associated with the same original native event before WindowEvent reduction.
/// A producer without that authority cannot construct a production sample.
#[derive(Clone, Debug)]
pub(crate) struct NativePointerSample {
    window:       WindowId,
    source:       SourcePress,
    pub phase:    NativePointerPhase,
    time:         f64,
    event_number: i64,
    source_index: u64,
    desktop:      [f64; 2],
    geometry:     NativeGeometryObservation,
}

impl NativePointerSample {
    #[cfg(test)]
    pub(crate) fn fixture(
        window: WindowId,
        source: Rc<()>,
        phase: NativePointerPhase,
        time: f64,
        desktop: [f64; 2],
        geometry: NativeGeometryObservation,
    ) -> Self {
        Self {
            window,
            source: SourcePress::Fixture(source),
            phase,
            time,
            event_number: (time * 1000.0) as i64,
            source_index: (time * 1000.0) as u64,
            desktop,
            geometry,
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn from_platform(window: WindowId, source: winit::platform::macos::NativePointerEvent) -> Self {
        use winit::platform::macos::NativePointerPhase as Phase;

        Self {
            window,
            phase: match source.phase() {
                Phase::Down => NativePointerPhase::Down,
                Phase::Drag => NativePointerPhase::Drag,
                Phase::Up => NativePointerPhase::Up,
            },
            time: source.timestamp(),
            event_number: source.event_number(),
            source_index: source.source_index(),
            desktop: source.desktop_position(),
            geometry: NativeGeometryObservation::from_platform(source.geometry()),
            source: SourcePress::Mac(source),
        }
    }

    pub(crate) fn window(&self) -> WindowId {
        self.window
    }

    fn same_press(&self, other: &Self) -> bool {
        self.window == other.window
            && match (&self.source, &other.source) {
                #[cfg(target_os = "macos")]
                (SourcePress::Mac(a), SourcePress::Mac(b)) => a.same_press(b),
                #[cfg(test)]
                (SourcePress::Fixture(a), SourcePress::Fixture(b)) => Rc::ptr_eq(a, b),
                #[allow(unreachable_patterns)]
                _ => false,
            }
    }

    fn follows(&self, previous: &Self) -> bool {
        // INV-424-STABLE-POINTER-BASIS: validate source, basis and ordering;
        // an equal ordinal below is legal only for the identical native sample.
        if !self.same_press(previous)
            || !self.time.is_finite()
            || self.time < previous.time
            || !self.desktop.into_iter().all(f64::is_finite)
            || !self.geometry.valid()
            || self.geometry.window_number != previous.geometry.window_number
            || self.geometry.basis != previous.geometry.basis
            || self.geometry.minimum != previous.geometry.minimum
            || self.geometry.maximum != previous.geometry.maximum
        {
            return false;
        }

        // CursorMoved and MouseInput can describe the very same native
        // Down/Up. DragStart and its first DragUpdate also share one sample.
        // An equal ordinal is valid only for that exact original fact set.
        if self.source_index == previous.source_index {
            return self.phase == previous.phase
                && self.event_number == previous.event_number
                && self.time == previous.time
                && self.desktop == previous.desktop
                && self.geometry == previous.geometry;
        }

        self.source_index > previous.source_index
            && matches!(previous.phase, NativePointerPhase::Down | NativePointerPhase::Drag)
            && matches!(self.phase, NativePointerPhase::Drag | NativePointerPhase::Up)
    }
}

/// Native continuity within one ordinary fused motion envelope. The first
/// sample is also required to follow the last sample admitted by the routed
/// owner. `None` is absorbing within a coalesced batch, including loss of an
/// intermediate sample. No physical press state is changed at ingress.
#[derive(Clone, Debug)]
pub(crate) struct NativePointerBatch {
    first:      NativePointerSample,
    last:       Option<NativePointerSample>,
    same_outer: bool,
}

impl NativePointerBatch {
    pub(crate) fn single(sample: NativePointerSample) -> Self {
        Self {
            first:      sample,
            last:       None,
            same_outer: true,
        }
    }

    fn latest(&self) -> &NativePointerSample {
        self.last.as_ref().unwrap_or(&self.first)
    }

    pub(crate) fn coalesce(pending: &mut Option<Self>, incoming: Option<&NativePointerSample>) {
        let Some(batch) = pending.as_mut() else { return };
        let Some(sample) = incoming.filter(|sample| sample.follows(batch.latest())) else {
            *pending = None;
            return;
        };

        batch.same_outer &= sample.geometry.outer == batch.first.geometry.outer;
        batch.last = Some(sample.clone());
    }

    fn follows(&self, previous: &NativePointerSample, tentative_outer: Option<[f64; 4]>) -> bool {
        self.first.follows(previous) && tentative_outer.is_none_or(|outer| self.same_outer && self.first.geometry.outer == outer)
    }
}

/// Read only during this exact Winit dispatch, before conversion or deferral.
pub(crate) fn native_pointer_sample(
    event_loop: &winit::event_loop::ActiveEventLoop,
    native: winit::window::WindowId,
    window: WindowId,
) -> Option<NativePointerSample> {
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::ActiveEventLoopExtMacOS;
        event_loop.native_pointer_event(native).map(|event| {
            let sample = NativePointerSample::from_platform(window, event);
            tracing::debug!(target: "halcyon::native_geometry", window = window.0, phase = ?sample.phase,
                event_number = sample.event_number, source_index = sample.source_index, source_time = sample.time, desktop = ?sample.desktop, geometry = ?sample.geometry,
                host_tick = ?crate::platform::window::native_geometry_host_tick(), "original native pointer ingress");

            sample
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (event_loop, native, window);
        None
    }
}

struct NativeCandidate {
    press:        Rc<PhysicalGesturePress>,
    mount:        WidgetMountToken,
    operation:    WindowRegionOperation,
    id:           GestureCandidateId,
    down:         NativePointerSample,
    last:         NativePointerSample,
    commit_ready: bool,
    committed:    bool,
}

#[derive(Clone, Debug)]
pub(crate) struct NativeGeometryRequest {
    pub window:              WindowId,
    pub basis:               NativeGeometryObservation,
    pub desired:             [f64; 4],
    pub source_event_number: i64,
    pub source_time:         f64,
    pub terminal:            bool,
    session:                 GestureSessionId,
    mount:                   WidgetMountToken,
    operation:               WindowRegionOperation,
}

/// Observed native outcome, distinct from an issued request or a frame submit.
#[derive(Debug)]
pub(crate) enum NativeGeometrySettlement {
    Observed(NativeGeometryObservation),
    Refused,

    /// The setter was issued but its causal effect could not be established.
    Unresolved(Option<NativeGeometryObservation>),
}

pub(crate) struct NativeGeometryOwner {
    app:       Rc<()>,
    window:    WindowId,
    domain:    InteractionDomainId,
    host:      WidgetMountToken,
    mode:      WindowGeometry,
    admitted:  bool,
    candidate: Option<NativeCandidate>,
    desired:   Option<NativeGeometryRequest>,

    // An unresolved issued effect prevents new conflicting geometry authority,
    // while no ordinary frame, other window or lifetime teardown waits on it.
    unresolved: Option<NativeGeometryRequest>,
}

impl NativeGeometryOwner {
    pub(crate) fn new(app: Rc<()>, window: WindowId, domain: InteractionDomainId, host: WidgetMountToken, mode: WindowGeometry) -> Self {
        Self {
            app,
            window,
            domain,
            host,
            mode,
            admitted: false,
            candidate: None,
            desired: None,
            unresolved: None,
        }
    }

    pub(crate) fn set_admission(&mut self, app: &Rc<()>, window: WindowId, domain: InteractionDomainId, host: NodeId, tree: &WidgetTree, admitted: bool) {
        self.admitted =
            admitted && Rc::ptr_eq(app, &self.app) && window == self.window && domain == self.domain && current_node(tree, &self.host) == Some(host);

        if !self.admitted {
            self.desired = None;
        }
    }

    fn member(&self, tree: &WidgetTree, mount: &WidgetMountToken, operation: WindowRegionOperation, needs_hit_geometry: bool) -> bool {
        if !self.admitted {
            return false;
        }

        // Resolve both current mounts before inspecting their widgets.
        let (Some(host), Some(node)) = (current_node(tree, &self.host), current_node(tree, mount)) else {
            return false;
        };

        let Some(screen_host) = tree.node(host).and_then(|n| n.widget.as_any().downcast_ref::<ScreenHost>()) else {
            return false;
        };

        screen_host.is_chrome_member(tree, host, node)
            && tree
                .node(node)
                .and_then(|n| n.widget.as_any().downcast_ref::<WindowRegion>())
                .is_some_and(|region| region.operation() == operation)
            && chrome_member_participates(tree, node, host)
            && if needs_hit_geometry || tree.node(host).is_some_and(|node| !node.dirty_layout) {
                chrome_member_available(tree, node, host)
            } else {
                // A committed direct operation retains its identity through
                // expected native resize invalidation. No second hit test.
                true
            }
    }

    pub(crate) fn enroll(
        &mut self,
        tree: &WidgetTree,
        registry: &mut GestureRegistry,
        mount: WidgetMountToken,
        operation: WindowRegionOperation,
        pointer: PointerId,
    ) {
        // Native custom-region Move has no admitted exact terminal channel on
        // this platform. Native edges remain the OS's independent operation.
        if self.mode != WindowGeometry::Managed {
            tracing::debug!(target: "halcyon::native_geometry", ?operation,
                "native retained region unavailable: exact asynchronous handoff terminal or native custom-region resize is unavailable");
            return;
        }

        // INV-424-PRECOMMIT-REGION: retain one eligible original region,
        // exact physical press and qualified native Down before enrollment.
        if self.candidate.is_some() || self.desired.is_some() || self.unresolved.is_some() || !self.member(tree, &mount, operation, true) {
            return;
        }

        let Some(press) = registry.physical_press(pointer) else { return };
        let Some(down) = press.native_down.clone() else {
            tracing::debug!(target: "halcyon::native_geometry", "native region refused: original desktop Down provenance unavailable");
            return;
        };

        // Require this domain's eligible primary-mouse Down and its native basis.
        if press.domain != self.domain
            || press.window != self.window
            || press.pointer_type != PointerType::Mouse
            || press.button != PointerButton::Primary
            || !press.eligible.get()
            || down.phase != NativePointerPhase::Down
            || down.window != self.window
            || !down.geometry.valid()
        {
            return;
        }

        // Publish the retained contender only after registry admission.
        if registry.register_candidate_request(pointer, mount.owner(), operation.gesture(), None) {
            let id = registry.candidates(pointer).last().expect("native candidate was registered").candidate_id;
            press.native_geometry.set(true);
            self.candidate = Some(NativeCandidate {
                press,
                mount,
                operation,
                id,
                last: down.clone(),
                down,
                commit_ready: false,
                committed: false,
            });
        }
    }

    pub(crate) fn tentative_id(&self) -> Option<GestureCandidateId> {
        self.candidate.as_ref().filter(|candidate| !candidate.committed).map(|candidate| candidate.id)
    }

    pub(crate) fn retire_tentative(&mut self, registry: &mut GestureRegistry) {
        if let Some(id) = self.tentative_id() {
            self.candidate = None;
            registry.retire_native_candidate(PointerId::MOUSE, id);
        }
    }

    pub(crate) fn committed(&self, pointer: PointerId) -> bool {
        self.candidate.as_ref().is_some_and(|c| c.committed && c.press.pointer == pointer)
    }

    pub(crate) fn belongs_to_input(&self, input: &SessionQualifiedInput) -> bool {
        self.candidate
            .as_ref()
            .is_some_and(|c| c.committed && input.press.as_ref().is_some_and(|press| Rc::ptr_eq(press, &c.press)))
    }

    pub(crate) fn qualifies_committed_input(&self, input: &SessionQualifiedInput) -> bool {
        self.candidate
            .as_ref()
            .is_some_and(|candidate| candidate.committed && Self::qualified_sample(candidate, input).is_some())
    }

    fn qualified_sample<'a>(candidate: &NativeCandidate, input: &'a SessionQualifiedInput) -> Option<&'a NativePointerSample> {
        let start = matches!(input.event(), FusedInputEvent::DragStart { .. });
        let terminal = matches!(input.event(), FusedInputEvent::DragEnd { cancelled: false, .. });

        input
            .native_pointer
            .as_ref()
            .filter(|batch| batch.follows(&candidate.last, (!candidate.committed).then_some(candidate.down.geometry.outer)))
            .map(NativePointerBatch::latest)
            .filter(|sample| {
                (!start || sample.phase == NativePointerPhase::Drag)
                    && (!terminal || sample.phase == NativePointerPhase::Up)
                    && (!candidate.committed || sample.phase != NativePointerPhase::Down)
            })
    }

    pub(crate) fn live(&self, tree: &WidgetTree, registry: &GestureRegistry, capture: &super::PointerCaptureManager) -> bool {
        self.candidate.as_ref().is_none_or(|c| {
            self.member(tree, &c.mount, c.operation, !c.committed)
                && registry.physical_press(c.press.pointer).is_some_and(|press| Rc::ptr_eq(&press, &c.press))
                && (!c.committed || capture.current_capture(c.press.pointer) == Some(c.mount.owner()))
        })
    }

    /// The existing DragStart hit supplies the same region's current identity.
    pub(crate) fn qualify_start_hit(&mut self, target: Option<crate::utils::id::TreeWidgetId>) {
        if let Some(c) = self.candidate.as_mut().filter(|c| !c.committed) {
            c.commit_ready &= target == Some(c.mount.owner());
        }
    }

    pub(crate) fn ready_for_commit(&self) -> bool {
        self.candidate.as_ref().is_some_and(|c| !c.committed && c.commit_ready)
    }

    pub(crate) fn cursor_allowed(&self, tree: &WidgetTree, owner: crate::utils::id::TreeWidgetId, operation: WindowRegionOperation) -> bool {
        self.mode == WindowGeometry::Managed
            && self.unresolved.is_none()
            && tree
                .concrete_mount(owner)
                .is_some_and(|mount| self.member(tree, &mount, operation, !self.committed(PointerId::MOUSE)))
    }

    pub(crate) fn retire_mounts(&mut self, owners: &[crate::utils::id::TreeWidgetId], registry: &mut GestureRegistry) {
        // Complete a committed press; retire only the contender before commitment.
        if self
            .candidate
            .as_ref()
            .is_some_and(|c| owners.contains(&c.mount.owner()) || owners.contains(&self.host.owner()))
        {
            if self.committed(PointerId::MOUSE) {
                if let Some(c) = self.candidate.take() {
                    c.press.state.set(super::PhysicalPressState::Completed);
                }
            } else {
                // A tentative native region owns only its contender. Other
                // candidates and their original causal watches remain live.
                self.retire_tentative(registry);
            }
        }

        // A removed region or host also invalidates its unissued request.
        if self
            .desired
            .as_ref()
            .is_some_and(|r| owners.contains(&r.mount.owner()) || owners.contains(&self.host.owner()))
        {
            self.desired = None;
        }
    }

    pub(crate) fn commit_winner(&mut self, winner: GestureCandidateId, captured: bool) -> bool {
        let Some(c) = self.candidate.as_mut() else { return true };

        // Retire this contender when a different candidate wins.
        if c.id != winner {
            self.candidate = None;
            return true;
        }

        // This contender needs both capture and its qualified start hit.
        if !captured || !c.commit_ready {
            self.candidate = None;
            return false;
        }

        c.committed = true;
        true
    }

    /// Only observe the exact already-admitted physical envelope. Returning
    /// false for an active owner requests ordinary forced cancellation.
    pub(crate) fn observe_input(&mut self, input: &SessionQualifiedInput, registry: &mut GestureRegistry) -> bool {
        let Some(c) = self.candidate.as_mut() else { return true };

        // Envelopes from another physical press remain with their existing owner.
        if !input.press.as_ref().is_some_and(|press| Rc::ptr_eq(press, &c.press)) {
            return true;
        }

        let event = input.event();
        let tentative = !c.committed;

        // An uncommitted release retires only this contender.
        if tentative && matches!(event, FusedInputEvent::PointerUp { .. } | FusedInputEvent::DragEnd { cancelled: false, .. }) {
            self.retire_tentative(registry);
            return true;
        }

        if matches!(event, FusedInputEvent::PointerUp { .. }) {
            // A committed direct operation must have consumed the qualified
            // DragEnd before its ordinary PointerUp.
            return false;
        }

        let start = matches!(event, FusedInputEvent::DragStart { .. });
        let terminal = matches!(event, FusedInputEvent::DragEnd { cancelled: false, .. });
        let update = matches!(event, FusedInputEvent::DragUpdate { .. });

        if !start && !terminal && !update && !matches!(event, FusedInputEvent::PointerMove { .. }) {
            return true;
        }

        // Lost native continuity retires a contender or forces active-owner cancellation.
        let sample = Self::qualified_sample(c, input);
        let Some(sample) = sample else {
            if tentative {
                self.retire_tentative(registry);
                return true;
            }

            return false;
        };

        c.last = sample.clone();

        if tentative {
            if start {
                c.commit_ready = true;
            }
            return true;
        }

        // Only committed update/terminal samples may replace the pending request.
        if update || terminal {
            let Some(desired) = desired_geometry(c.operation, c.down.geometry, c.down.desktop, sample.desktop) else {
                return false;
            };

            self.desired = Some(NativeGeometryRequest {
                window: self.window,
                basis: c.down.geometry,
                desired,
                source_event_number: sample.event_number,
                source_time: sample.time,
                terminal,
                session: c.press.session,
                mount: c.mount.clone(),
                operation: c.operation,
            });

            if terminal {
                self.candidate = None;
            }
        }

        true
    }

    pub(crate) fn cancel(&mut self, session: Option<GestureSessionId>) {
        // Retire session-owned work without clearing an unresolved native effect.
        if self.candidate.as_ref().is_some_and(|c| session.is_none_or(|id| id == c.press.session)) {
            self.candidate = None;
        }

        // Apply the same optional session filter to the unissued request.
        if self.desired.as_ref().is_some_and(|request| session.is_none_or(|id| id == request.session)) {
            self.desired = None;
        }
    }

    pub(crate) fn native_basis_current(&self, observation: Option<NativeGeometryObservation>) -> bool {
        let basis = self
            .candidate
            .as_ref()
            .map(|candidate| (candidate.down.geometry, !candidate.committed))
            .or_else(|| self.desired.as_ref().map(|request| (request.basis, false)));

        basis.is_none_or(|(basis, tentative)| {
            observation.is_some_and(|observed| {
                observed.valid()
                    && observed.basis == basis.basis
                    && observed.window_number == basis.window_number
                    && observed.minimum == basis.minimum
                    && observed.maximum == basis.maximum
                    && (!tentative || observed.outer == basis.outer)
            })
        })
    }

    pub(crate) fn has_interaction_intent(&self) -> bool {
        self.candidate.is_some() || self.desired.is_some()
    }

    pub(crate) fn has_unresolved_effect(&self) -> bool {
        self.unresolved.is_some()
    }

    pub(crate) fn take_request(&mut self, tree: &WidgetTree) -> Option<NativeGeometryRequest> {
        let request = self.desired.take()?;
        (self.unresolved.is_none() && self.member(tree, &request.mount, request.operation, false)).then_some(request)
    }

    pub(crate) fn settle(&mut self, request: NativeGeometryRequest, settlement: NativeGeometrySettlement) -> bool {
        match settlement {
            NativeGeometrySettlement::Observed(observed)
                if observed.valid()
                    && observed.basis == request.basis.basis
                    && observed.window_number == request.basis.window_number
                    && observed.outer == request.desired =>
            {
                true
            }
            NativeGeometrySettlement::Refused => false,
            NativeGeometrySettlement::Unresolved(observed) => {
                tracing::warn!(?observed, ?request, "HAL424 native geometry effect unresolved");
                self.unresolved = Some(request);
                false
            }
            NativeGeometrySettlement::Observed(observed) => {
                tracing::warn!(?observed, ?request, "HAL424 native geometry basis changed");
                self.unresolved = Some(request);
                false
            }
        }
    }
}

/// INV-424-RESIZE-ANCHOR. Always compute from the original observed rectangle,
/// clamping only the moving edges. No UI-scale or accumulated native deltas.
fn desired_geometry(operation: WindowRegionOperation, observation: NativeGeometryObservation, origin: [f64; 2], sample: [f64; 2]) -> Option<[f64; 4]> {
    use WindowResizeDirection::*;

    if !observation.valid() {
        return None;
    }

    let delta = [sample[0] - origin[0], sample[1] - origin[1]];
    let mut rect = observation.outer;

    if let WindowRegionOperation::Resize(direction) = operation {
        let left = matches!(direction, Left | TopLeft | BottomLeft);
        let right = matches!(direction, Right | TopRight | BottomRight);
        let top = matches!(direction, Top | TopLeft | TopRight);
        let bottom = matches!(direction, Bottom | BottomLeft | BottomRight);

        for (axis, from_start, from_end) in [(0, left, right), (1, top, bottom)] {
            if from_start || from_end {
                let old_extent = rect[axis + 2];
                let extent = (old_extent + if from_start { -delta[axis] } else { delta[axis] })
                    .clamp(observation.minimum[axis].max(1.0 / observation.basis.scale), observation.maximum[axis]);

                // Preserve the opposite edge when clamping a moving start edge.
                if from_start {
                    rect[axis] += old_extent - extent;
                }

                rect[axis + 2] = extent;
            }
        }
    } else {
        rect[0] += delta[0];
        rect[1] += delta[1];
    }

    rect.into_iter().all(f64::is_finite).then_some(rect)
}
