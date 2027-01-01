//! HAL411 App-owned retained-window requests and composition lifetimes.
//!
//! Opening validates the current origin before transferring a Screen to deferred
//! window work. Receipts describe progress; the existing lifecycle owner admits
//! operations. Handles own no widget, native-window or renderer resource. Optional
//! chrome/geometry declarations retain their bounded HAL424 investigation scope.

use super::*;
use crate::core::event::{InteractionDomainId, Modifiers};
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    fmt,
    hash::{Hash, Hasher},
};

/// Creation options with a requested title and initial OS-logical client extent (HAL024).
/// Construction stores raw dimensions; opening validates them. Chrome and progression
/// declarations remain independent, with native defaults and no extra DPI policy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowOptions {
    pub(super) title:    String,
    pub(super) width:    u32,
    pub(super) height:   u32,
    pub(super) chrome:   WindowChrome,
    pub(super) geometry: WindowGeometry,
}

impl WindowOptions {
    /// Stores `title` and the supplied client `width`/`height`, defaulting both chrome and geometry to `Native`.
    /// Zero dimensions are stored here and refused by opening after runtime/origin checks;
    /// this constructor opens no window or Screen lifecycle.
    pub fn new(title: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            title: title.into(),
            width,
            height,
            chrome: WindowChrome::Native,
            geometry: WindowGeometry::Native,
        }
    }

    /// Replaces the creation-time decoration declaration without invoking its factory.
    /// Geometry remains unchanged. Custom chrome is a bounded HAL424 investigation setting;
    /// the actual creation path checks current runtime/configuration support.
    pub fn with_window_chrome(mut self, chrome: WindowChrome) -> Self {
        self.chrome = chrome;
        self
    }

    /// Replaces the independent creation-time progression declaration; no interaction starts here.
    /// The current configuration gate admits `Managed` only with custom chrome on macOS.
    /// This bounded HAL424 setting does not establish production or platform qualification.
    pub fn with_window_geometry(mut self, geometry: WindowGeometry) -> Self {
        self.geometry = geometry;
        self
    }
}

/// An immediate opening refusal before identity allocation, queue transfer or native acquisition.
/// The existing validator checks runtime/configuration, binding, parent, size and checked identity in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowOpenErrorKind {
    /// The current runtime or requested chrome/geometry configuration does not admit retained opening.
    UnsupportedRuntime,

    /// The ScreenContext has no explicit originating attachment binding.
    UnboundContext,

    /// The bound origin belongs to another App lifetime or is no longer lifecycle-Alive.
    ParentUnavailable,

    /// At least one requested client dimension is zero.
    InvalidSize,

    /// The checked runtime WindowId allocator cannot advance; identities are not wrapped or reused.
    IdentityExhausted,
}

/// An immediate refusal preserving the original options and owned Screen value.
/// For a boxed Screen the exact Box/object is retained. Diagnostics do not require
/// `S: Debug`; asynchronous failures instead belong to the handle's progress receipt.
pub struct WindowOpenError<S> {
    kind:    WindowOpenErrorKind,
    options: WindowOptions,
    screen:  S,
}

impl<S> WindowOpenError<S> {
    /// Copies the immediate refusal category without consuming the preserved Screen.
    pub fn kind(&self) -> WindowOpenErrorKind {
        self.kind
    }

    /// Consumes the error and returns the original options and exact owned Screen value.
    pub fn into_parts(self) -> (WindowOptions, S) {
        (self.options, self.screen)
    }
}

impl<S> fmt::Debug for WindowOpenError<S> {
    /// Formats the kind and options as a non-exhaustive diagnostic, without inspecting the Screen or requiring `S: Debug`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowOpenError")
            .field("kind", &self.kind)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl<S> fmt::Display for WindowOpenError<S> {
    /// Formats the fixed opening-refusal prefix and kind, without formatting the Screen.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot open retained window: {:?}", self.kind)
    }
}

impl<S> std::error::Error for WindowOpenError<S> {}

/// A checked secondary-window close-request refusal, separate from later close-policy outcome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowAccessError {
    /// The handle belongs to a different App lifetime.
    WrongApp,

    /// The target is neither lifecycle-Alive/Closing nor an accepted queued opening.
    Retired,

    /// This secondary-close operation was given the primary identity; App exit keeps its existing owner.
    PrimaryWindow,
}

impl fmt::Display for WindowAccessError {
    /// Formats the fixed window-access prefix and refusal category.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "window access: {self:?}")
    }
}

impl std::error::Error for WindowAccessError {}

/// An owned snapshot of attachment progress, not lifecycle admission or presentation authority.
/// The actual lifecycle/resource owners publish it; a previously read value cannot admit a later operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WindowViewStatus {
    /// The opening request was accepted; no mount, native window or output is certified.
    Queued,

    /// Host, Screen and lifecycle were admitted; content startup or first usable output may still be pending.
    Mounted,

    /// Cleanup remains incomplete and its resources/stage remain with their current owners.
    Closing {
        /// The optional original failure retained while cleanup is incomplete; `None` denotes no recorded failure.
        failure: Option<WindowViewFailure>,
    },

    /// Normal retirement, including the required physical resource release, was reported complete.
    Closed,

    /// Opening/attachment failed and its required cleanup was reported complete.
    Failed(WindowViewFailure),
}

/// A typed asynchronous failure with the concrete owner's diagnostic.
/// Its public data describes failure; it is not permission to retry against a successor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowViewFailure {
    /// The owner boundary that reported the failure.
    pub kind: WindowViewFailureKind,

    /// The concrete owner's diagnostic message, not a lifecycle or operation capability.
    pub message: String,
}

/// The owner boundary reporting creation, startup or retirement failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowViewFailureKind {
    /// The originating attachment retired before the new attachment could be admitted.
    ParentRetired,

    /// The native platform-window creation owner failed.
    PlatformCreation,

    /// The render-target creation owner failed.
    RenderTargetCreation,

    /// The actual retained attachment could not be admitted.
    AttachmentAdmission,

    /// The retained content startup owner failed.
    ContentStartup,

    /// A required retirement/cleanup owner failed; incomplete cleanup remains represented by `Closing`.
    Teardown,
}

/// The active retained-secondary base Screen's ordinary native-close policy decision.
/// It neither changes primary App-exit policy nor infers whether a draft is dirty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCloseDecision {
    /// Allows the existing owner to begin ordered retirement; this value is not completed destruction.
    Close,

    /// Refuses this close attempt while keeping the view; a later explicit request may be considered again.
    KeepOpen,
}

/// An opaque App-qualified identity and shared progress receipt, with no widget, OS or renderer ownership.
/// Clones retain the same identity/receipt. Dropping a handle does not close the window;
/// an old receipt never targets a later window with an equal title or application subject.
#[derive(Clone)]
pub struct WindowViewHandle {
    app:     Rc<()>,
    id:      WindowId,
    receipt: Rc<RefCell<WindowViewStatus>>,
}

impl WindowViewHandle {
    /// Copies this App-qualified view's nonreused runtime WindowId; the number alone is not operation admission.
    pub fn window_id(&self) -> WindowId {
        self.id
    }

    /// Clones the current owned progress snapshot without consulting lifecycle admission or requesting work.
    /// `Mounted` does not prove startup readiness or rendered output, and a retained receipt keeps no native resources alive.
    pub fn status(&self) -> WindowViewStatus {
        self.receipt.borrow().clone()
    }
}

impl fmt::Debug for WindowViewHandle {
    /// Formats the window ID and an owned current status snapshot as a non-exhaustive diagnostic.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowViewHandle")
            .field("window", &self.id)
            .field("status", &self.status())
            .finish_non_exhaustive()
    }
}

impl PartialEq for WindowViewHandle {
    /// Compares App lifetime identity and WindowId, independent of the receipt's current status.
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.app, &other.app) && self.id == other.id
    }
}

impl Eq for WindowViewHandle {}

impl Hash for WindowViewHandle {
    /// Hashes App lifetime identity and WindowId, matching equality without hashing receipt contents.
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.app).hash(state);
        self.id.hash(state);
    }
}

#[derive(Clone)]
pub(super) struct WindowContextBinding {
    handle: WindowViewHandle,
    entry:  crate::runtime::actions::ActionLifetime,
    modal:  bool,
}

impl WindowContextBinding {
    pub fn is_modal(&self) -> bool {
        self.modal
    }

    pub fn for_entry(&self, entry: &crate::runtime::actions::ActionLifetime, modal: bool) -> Self {
        Self {
            handle: self.handle.clone(),
            entry: entry.clone(),
            modal,
        }
    }
}

pub(super) struct WindowOpenRequest {
    pub handle:  WindowViewHandle,
    pub options: WindowOptions,
    pub screen:  Box<dyn Screen>,
    pub origin:  WindowContextBinding,
}

pub(super) enum WindowLocalCommand {
    Navigate(WindowContextBinding, NavCommand),
    Rebuild(WindowContextBinding, bool),
}

/// Request storage is App-local. The lifecycle cell below is the same registry
/// used by native delivery and retirement, not a second validity table.
pub(super) struct WindowViews {
    app:            Rc<()>,
    pub native:     bool,
    pub lifecycle:  Rc<RefCell<crate::core::lifecycle::LifecycleRegistry>>,
    receipts:       BTreeMap<u64, WindowViewHandle>,
    pub opens:      VecDeque<WindowOpenRequest>,
    pub closes:     HashSet<WindowId>,
    pub commands:   VecDeque<WindowLocalCommand>,
    pub revision:   u64,
    native_metrics: HashMap<WindowId, NativeMetricObservation>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct NativeTargetMetrics {
    pub size:    winit::dpi::PhysicalSize<u32>,
    pub density: f32,
}

struct NativeMetricObservation {
    metrics:  NativeTargetMetrics,
    revision: u64,
    pending:  bool,
}

/// One immutable actual attachment/extent/scale basis of a Compile attempt.
#[derive(Clone, Copy, Debug)]
pub(super) struct NativeFrameBasis {
    pub window:  WindowId,
    pub surface: crate::compositor::SurfaceId,
    pub metrics: NativeTargetMetrics,
    pub scale:   f32,
    revision:    u64,
}

impl NativeTargetMetrics {
    pub(super) fn observe(window: &winit::window::Window) -> Self {
        Self { size: window.inner_size(), density: window.scale_factor() as f32 }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn native_renderer_basis_matches(renderer: &WgpuRenderer, surface: crate::compositor::SurfaceId, metrics: NativeTargetMetrics, scale: f32) -> bool {
    // Inactive extents compare target activity rather than its retained configuration.
    if metrics.size.width == 0 || metrics.size.height == 0 {
        return !renderer.target_has_active_extent(surface);
    }

    let expected =
        CustomRenderTargetSnapshot::new(surface, crate::renderer::pixel_coverage::PhysicalExtent::new(metrics.size.width, metrics.size.height), scale);
    match (expected, renderer.custom_render_target_snapshot(surface)) {
        (Ok(expected), Ok(current)) => expected == current,
        _ => false,
    }
}

/// One actual App target admission cut for native attachments. Surface
/// configuration and acquisition remain with WgpuRenderer.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn admit_native_target_metrics(
    app: &mut AppContext,
    renderer: &mut WgpuRenderer,
    compositor: &mut crate::compositor::Compositor,
    surface: crate::compositor::SurfaceId,
    metrics: NativeTargetMetrics,
    effective: f32,
    primary: bool,
    extent_changed: bool,
) -> Result<RectF, String> {
    let size = metrics.size;
    let bounds = if size.width == 0 || size.height == 0 {
        RectF::new(0.0, 0.0, 0.0, 0.0)
    } else {
        crate::utils::coords::checked_logical_viewport(size.width, size.height, effective).map_err(|error| format!("{error:?}"))?
    };

    // Keep this target's renderer scale on its effective factor.
    if renderer.scale_factor(surface) != effective {
        renderer.set_target_scale_factor(surface, effective, primary);
    }

    // Resize only when the physical extent changed.
    if extent_changed {
        renderer
            .resize_render_target(surface, (size.width, size.height))
            .map_err(|error| error.to_string())?;
    }

    // The primary target also supplies the compositor viewport.
    if primary {
        compositor.set_viewport(bounds);
    }

    // Publish target-local bounds and output facts through their existing owners.
    compositor.set_surface_bounds(surface, bounds);
    app.ui_scale.set_target(
        surface,
        metrics.density,
        (size.width, size.height),
        effective,
        if size.width == 0 || size.height == 0 {
            UiScaleTargetOutput::Inactive
        } else {
            UiScaleTargetOutput::Pending
        },
    );

    tracing::debug!(target: "halcyon::native_geometry", surface = surface.raw(), ?metrics, effective, ?bounds,
        host_tick = ?crate::platform::window::native_geometry_host_tick(), "native target metrics admitted");

    Ok(bounds)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn admit_retained_native_metrics(
    root: &mut AppRoot,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    renderer: &mut WgpuRenderer,
    compositor: &mut crate::compositor::Compositor,
) {
    for child in children.values_mut() {
        // Only retained views that are not closing consume queued metrics.
        let Some(view) = child.retained.as_mut().filter(|view| view.closing.is_none()) else {
            continue;
        };

        // Consume pending metrics for this exact window.
        let Some(metrics) = root.context.window_views.take_native_metrics(child.window_id) else {
            continue;
        };

        // Skip a sample matching the child's cached extent and density.
        if metrics.size == child.physical_size && metrics.density == child.platform_density {
            continue;
        }

        // Resolve effective scale before handing this sample to target admission.
        let scale = crate::utils::coords::effective_scale_factor(metrics.density, root.context.ui_scale.admitted().get());
        let admitted = scale.map_err(|error| format!("{error:?}")).and_then(|scale| {
            admit_native_target_metrics(&mut root.context, renderer, compositor, child.surface_id, metrics, scale, false, metrics.size != child.physical_size)
                .map(|_| scale)
        });

        match admitted {
            Ok(scale) => {
                child.platform_density = metrics.density;
                child.scale_factor = scale;
                child.physical_size = metrics.size;
                view.geometry_pending = true;

                // Re-express a saved physical pointer using this admitted scale.
                if let Some((x, y)) = child.physical_cursor_pos {
                    child.last_cursor_pos = crate::utils::coords::physical_xy_to_logical_point(x, y, scale.into());
                }
            }
            Err(message) => begin_window_retirement(
                &mut root.context,
                child.window_id,
                view,
                Some(WindowViewFailure {
                    kind: WindowViewFailureKind::RenderTargetCreation,
                    message,
                }),
            ),
        }
    }
}

impl WindowViews {
    pub fn new() -> Self {
        Self {
            app:            Rc::new(()),
            native:         false,
            lifecycle:      Rc::new(RefCell::new(crate::core::lifecycle::LifecycleRegistry::new())),
            receipts:       BTreeMap::new(),
            opens:          VecDeque::new(),
            closes:         HashSet::new(),
            commands:       VecDeque::new(),
            revision:       0,
            native_metrics: HashMap::new(),
        }
    }

    pub fn handle(&self, window: WindowId) -> Option<WindowViewHandle> {
        self.receipts.get(&window.0).cloned()
    }

    pub(super) fn app_identity(&self) -> &Rc<()> {
        &self.app
    }

    pub(super) fn observe_native_metrics(&mut self, window: WindowId, size: winit::dpi::PhysicalSize<u32>, density: f32) {
        if self.native && self.lifecycle.borrow().is_window_alive(window) {
            // A first sample starts pending; a changed sample advances its revision.
            let metrics = NativeTargetMetrics { size, density };
            let observation = self.native_metrics.entry(window).or_insert(NativeMetricObservation {
                metrics,
                revision: 1,
                pending: true,
            });

            if observation.metrics != metrics {
                observation.metrics = metrics;
                observation.revision = observation.revision.checked_add(1).expect("native metrics revision exhausted");
                observation.pending = true;
            }
        }
    }

    pub(super) fn seed_native_metrics(&mut self, window: WindowId, metrics: NativeTargetMetrics) {
        assert!(self.native_metrics.insert(window, NativeMetricObservation { metrics, revision: 1, pending: false }).is_none());
    }

    pub(super) fn take_native_metrics(&mut self, window: WindowId) -> Option<NativeTargetMetrics> {
        let observation = self.native_metrics.get_mut(&window)?;
        std::mem::take(&mut observation.pending).then_some(observation.metrics)
    }

    pub(super) fn has_native_metrics(&self, window: WindowId) -> bool {
        self.native_metrics.get(&window).is_some_and(|observation| observation.pending)
    }

    pub(super) fn native_frame_basis(&self, window: WindowId, surface: crate::compositor::SurfaceId, metrics: NativeTargetMetrics, scale: f32) -> Option<NativeFrameBasis> {
        let observation = self.native_metrics.get(&window)?;
        (!observation.pending && observation.metrics == metrics && self.lifecycle.borrow().is_window_alive(window)).then_some(
            NativeFrameBasis { window, surface, metrics, scale, revision: observation.revision },
        )
    }

    pub(super) fn native_frame_basis_current(&self, basis: NativeFrameBasis) -> bool {
        self.native_frame_basis(basis.window, basis.surface, basis.metrics, basis.scale)
            .is_some_and(|current| current.revision == basis.revision)
    }

    pub(super) fn has_pending_modal_for(&self, window: WindowId, entry: Option<&crate::runtime::actions::ActionLifetime>, unbound: &[NavCommand]) -> bool {
        (window == WindowId::PRIMARY && unbound.iter().any(|command| matches!(command, NavCommand::OpenModal(_))))
            || (self.lifecycle.borrow().is_window_alive(window) && self.commands.iter().any(|command| {
                matches!(command, WindowLocalCommand::Navigate(binding, NavCommand::OpenModal(_))
                    if Rc::ptr_eq(&binding.handle.app, &self.app) && binding.handle.id == window
                        && !binding.modal && entry == Some(&binding.entry))
            }))
    }

    /// Read pending navigation or rebuild that can invalidate admission of this exact
    /// primary base entry. The ordinary navigation owner still settles it.
    pub(super) fn has_pending_primary_base_change(&self, entry: &crate::runtime::actions::ActionLifetime, unbound: &[NavCommand]) -> bool {
        let invalidates_base = |command: &NavCommand| {
            matches!(
                command,
                NavCommand::OpenModal(_) | NavCommand::PushScreen(_) | NavCommand::PopScreen | NavCommand::ReplaceScreen(_) | NavCommand::ClearScreens
            )
        };

        if unbound.iter().any(invalidates_base) {
            return true;
        }

        // Bound work must still match this App, primary host and exact base entry.
        self.lifecycle.borrow().is_window_alive(WindowId::PRIMARY)
            && self.commands.iter().any(|command| {
                let binding = match command {
                    WindowLocalCommand::Navigate(binding, command) if invalidates_base(command) => binding,
                    WindowLocalCommand::Rebuild(binding, false) => binding,
                    _ => return false,
                };

                Rc::ptr_eq(&binding.handle.app, &self.app) && binding.handle.id == WindowId::PRIMARY && !binding.modal && &binding.entry == entry
            })
    }

    fn receipt(&mut self, id: WindowId, status: WindowViewStatus) -> WindowViewHandle {
        let handle = WindowViewHandle {
            app: self.app.clone(),
            id,
            receipt: Rc::new(RefCell::new(status)),
        };
        assert!(self.receipts.insert(id.0, handle.clone()).is_none(), "INV-411-ID: reused WindowId");
        handle
    }

    pub fn bind_native_primary(&mut self) {
        assert!(!self.native, "INV-411-RUNTIME: App attached twice");
        self.native = true;

        // Register the primary window and domain through the existing lifecycle owner.
        let mut life = self.lifecycle.borrow_mut();
        assert!(life.register_window(WindowId::PRIMARY));
        assert!(life.activate_window(WindowId::PRIMARY));
        assert!(life.register_domain(InteractionDomainId::PRIMARY));
        assert!(life.activate_domain(InteractionDomainId::PRIMARY));
        drop(life);

        // End the lifecycle borrow before creating its progress receipt.
        self.receipt(WindowId::PRIMARY, WindowViewStatus::Queued);
    }

    pub fn publish(&mut self, window: WindowId, status: WindowViewStatus) -> bool {
        let Some(handle) = self.receipts.get(&window.0) else {
            return false;
        };

        if *handle.receipt.borrow() == status {
            return false;
        }

        *handle.receipt.borrow_mut() = status;
        self.revision = self.revision.checked_add(1).expect("window receipt revision exhausted");
        true
    }
}

impl ScreenContext<'_> {
    /// Queues an ordinary retained Screen for a new native view under HAL411.
    /// Immediate validation precedes boxing/queue transfer: runtime/configuration support,
    /// explicit binding, live matching-App origin, nonzero size, then checked identity.
    /// On success ownership transfers to the queued request and existing window work is woken;
    /// no OS creation, Screen callback or tree mount occurs synchronously here.
    ///
    /// # Errors
    ///
    /// Returns the original options and exact Screen value on immediate refusal. Later
    /// creation/startup/cleanup outcomes are reported through the returned handle; `Ok`
    /// acknowledges a request, not a mounted or presented window.
    pub fn open_window<S: Screen + 'static>(&mut self, options: WindowOptions, screen: S) -> Result<WindowViewHandle, WindowOpenError<S>> {
        let id = match self.validate_window_request(&options) {
            Ok(id) => id,
            Err(kind) => {
                return Err(WindowOpenError { kind, options, screen });
            }
        };

        Ok(self.enqueue_window(id, options, Box::new(screen)))
    }

    /// Queues an existing `Box<dyn Screen>` through the same admission path as [`Self::open_window`].
    /// Immediate refusal returns the exact original Box/object and options, without a forwarding wrapper.
    /// Call from an explicitly bound native Screen context; WASM/UI-worker contexts refuse.
    /// Success transfers the Box to the engine-owned queue and acknowledges no synchronous
    /// native creation, lifecycle callback or presentation.
    ///
    /// # Errors
    ///
    /// Runtime/configuration, binding/origin, size and checked-identity refusals preserve
    /// the original Box. Asynchronous outcomes remain in the returned progress receipt.
    ///
    /// ```no_run
    /// use halcyon::core::app::{Screen, ScreenContext, ScreenFrameContext,
    ///     WindowOpenError, WindowOptions, WindowViewHandle};
    /// use halcyon::core::composition::widget;
    /// use halcyon::widgets::label::Label;
    ///
    /// struct Secondary;
    /// impl Screen for Secondary {
    ///     fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
    ///         cx.mount(widget(Label::new("Retained secondary"))).unwrap();
    ///     }
    ///     fn take_rebuild_flag(&mut self) -> bool { false }
    /// }
    /// fn open(cx: &mut ScreenContext<'_>)
    ///     -> Result<WindowViewHandle, WindowOpenError<Box<dyn Screen>>>
    /// {
    ///     let screen: Box<dyn Screen> = Box::new(Secondary);
    ///     cx.open_boxed_window(WindowOptions::new("Secondary", 640, 480), screen)
    /// }
    /// # fn main() {}
    /// ```
    pub fn open_boxed_window(&mut self, options: WindowOptions, screen: Box<dyn Screen>) -> Result<WindowViewHandle, WindowOpenError<Box<dyn Screen>>> {
        let id = match self.validate_window_request(&options) {
            Ok(id) => id,
            Err(kind) => {
                return Err(WindowOpenError { kind, options, screen });
            }
        };

        Ok(self.enqueue_window(id, options, screen))
    }

    fn validate_window_request(&mut self, options: &WindowOptions) -> Result<WindowId, WindowOpenErrorKind> {
        let views = &self.app.window_views;

        // Runtime/configuration admission precedes origin and payload checks.
        if !views.native || !super::window_chrome::configuration_supported(&options.chrome, options.geometry) {
            return Err(WindowOpenErrorKind::UnsupportedRuntime);
        }

        // Require an explicit origin instead of inferring one from active focus.
        let binding = self.window_binding.as_ref().ok_or(WindowOpenErrorKind::UnboundContext)?;

        // Match the App lifetime and the bound window's current lifecycle.
        if !Rc::ptr_eq(&binding.handle.app, &views.app) || !views.lifecycle.borrow().is_window_alive(binding.handle.id) {
            return Err(WindowOpenErrorKind::ParentUnavailable);
        }

        // Reject zero dimensions only after admitting the origin.
        if options.width == 0 || options.height == 0 {
            return Err(WindowOpenErrorKind::InvalidSize);
        }

        // Advance the checked identity allocator after the earlier refusal checks.
        let next = self.app.next_runtime_window_id.checked_add(1).ok_or(WindowOpenErrorKind::IdentityExhausted)?;
        let id = WindowId(self.app.next_runtime_window_id);
        self.app.next_runtime_window_id = next;

        Ok(id)
    }

    fn enqueue_window(&mut self, id: WindowId, options: WindowOptions, screen: Box<dyn Screen>) -> WindowViewHandle {
        let origin = self.window_binding.clone().expect("validated window origin");
        let handle = self.app.window_views.receipt(id, WindowViewStatus::Queued);

        // Transfer the owned Screen and origin into deferred window work.
        self.app.window_views.opens.push_back(WindowOpenRequest {
            handle: handle.clone(),
            options,
            screen,
            origin,
        });

        // Notify the loop only after the request is visible in its queue.
        self.app.wake_window_work();

        handle
    }

    /// Clones the context's explicit attachment binding, or returns `None` when unbound.
    /// It neither discovers a window from OS focus nor freshly checks the binding's lifecycle.
    pub fn window(&self) -> Option<WindowViewHandle> {
        self.window_binding.as_ref().map(|binding| binding.handle.clone())
    }

    /// Requests a retained secondary's existing close policy and ordered retirement.
    /// Foreign-App and primary handles refuse first. Already-Closing targets return `Ok`;
    /// otherwise the target must be lifecycle-Alive or still queued for opening. Repeated
    /// pending requests coalesce and only a newly inserted request wakes window work.
    ///
    /// # Errors
    ///
    /// Returns `WrongApp`, `PrimaryWindow` or `Retired` in that admission order.
    /// `Ok` is asynchronous intent, not the policy result or completed destruction: it does
    /// not bypass a live draft veto, and queued cancellation need not mount the Screen.
    pub fn request_window_close(&mut self, window: &WindowViewHandle) -> Result<(), WindowAccessError> {
        let views = &mut self.app.window_views;

        // Reject a foreign handle before classifying its numeric window ID.
        if !Rc::ptr_eq(&window.app, &views.app) {
            return Err(WindowAccessError::WrongApp);
        }

        // Primary-window exit keeps its existing App owner.
        if window.id == WindowId::PRIMARY {
            return Err(WindowAccessError::PrimaryWindow);
        }

        // Closing already represents an accepted request, even while cleanup is pending.
        let state = views.lifecycle.borrow().window_state(window.id);
        if state == Some(crate::core::lifecycle::LifecycleState::Closing) {
            return Ok(());
        }

        // A queued opening remains cancellable before native acquisition.
        if !matches!(state, Some(crate::core::lifecycle::LifecycleState::Alive)) && !views.opens.iter().any(|request| request.handle == *window) {
            return Err(WindowAccessError::Retired);
        }

        // Coalesce close intents; only a newly queued one needs a wake.
        if views.closes.insert(window.id) {
            self.app.wake_window_work();
        }

        Ok(())
    }

    // Preserve the explicit destination; only unbound compatibility calls use the legacy App queue.
    pub(super) fn queue_local_navigation(&mut self, command: NavCommand) {
        if let Some(binding) = self.window_binding.clone() {
            self.queue_window_command(WindowLocalCommand::Navigate(binding, command));
        } else {
            self.app.queue_nav(command);
        }
    }

    pub(super) fn queue_window_command(&mut self, command: WindowLocalCommand) {
        let binding = match &command {
            WindowLocalCommand::Navigate(binding, _) | WindowLocalCommand::Rebuild(binding, _) => binding,
        };

        // A cleanup callback still runs, but cannot publish fresh owned work
        // after its attachment has entered Closing. Refusal drops its payload.
        if Rc::ptr_eq(&binding.handle.app, &self.app.window_views.app) && self.app.window_views.lifecycle.borrow().is_window_alive(binding.handle.id) {
            self.app.window_views.commands.push_back(command);
        }
    }
}

impl AppContext {
    pub(super) fn wake_window_work(&self) {
        if let Some(waker) = &self.ui_waker {
            if let Err(error) = waker.wake() {
                tracing::debug!(?error, "window work wake unavailable");
            }
        }
    }

    pub(super) fn publish_window_status(&mut self, window: WindowId, status: WindowViewStatus) {
        if self.window_views.publish(window, status) {
            self.wake_window_work();
        }
    }
}

/// Existing Screen/modal/action composition payload for one actual attachment.
/// AppContext, ActionRegistry and WidgetTree remain singular.
pub(super) struct WindowComposition {
    pub host:        crate::core::widget_tree::WidgetMountToken,
    pub domain:      InteractionDomainId,
    screens:         ScreenStack,
    modals:          ModalStack,
    shortcuts:       GlobalShortcuts,
    overlays:        OverlayRoot,
    root:            NodeId,
    base:            Option<NodeId>,
    base_mount:      Option<crate::core::widget_tree::WidgetMountToken>,
    teardowns:       Vec<NodeId>,
    dismiss_pointer: bool,
    dismiss_touches: HashSet<(WindowId, crate::core::event::PointerId)>,
    toast:           Option<NodeId>,
    menu_host:       Option<Box<dyn crate::platform::menu_host::MenuHost>>,
    menu_bar:        Option<NodeId>,
    menu:            Option<crate::model::menu_model::MenuModel>,
    menu_installed:  bool,
    actions:         semantic_actions::SemanticActions,
    palette:         Vec<crate::runtime::actions::ActionProjection>,
    chrome:          Option<super::window_chrome::MountedWindowChrome>,
}

pub(super) struct RuntimeChildWindow {
    pub window:              Arc<winit::window::Window>,
    pub window_id:           WindowId,
    pub parent_window_id:    WindowId,
    pub surface_id:          crate::compositor::SurfaceId,
    pub title:               String,
    pub platform_density:    f32,
    pub scale_factor:        f32,
    pub physical_size:       winit::dpi::PhysicalSize<u32>,
    pub edit_buffer:         String,
    pub action_regions:      Vec<ChildWindowActionRegion>,
    pub last_cursor_pos:     Point,
    pub physical_cursor_pos: Option<(f64, f64)>,
    pub hovered_action:      Option<ChildWindowAction>,
    pub armed_action:        Option<ChildWindowAction>,
    pub retained:            Option<NativeWindowView>,
}

/// Own the primary native resource until the ordinary event-loop closure is
/// dropped. Its terminal receipt follows the actual last window release.
#[cfg(not(target_arch = "wasm32"))]
pub(super) struct NativePrimaryWindow {
    window:    Option<Arc<winit::window::Window>>,
    handle:    WindowViewHandle,
    lifecycle: Rc<RefCell<crate::core::lifecycle::LifecycleRegistry>>,
    terminal:  RefCell<Option<WindowViewStatus>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl NativePrimaryWindow {
    pub fn new(window: Arc<winit::window::Window>, views: &WindowViews) -> Self {
        Self {
            window:    Some(window),
            handle:    views.handle(WindowId::PRIMARY).expect("bound primary receipt"),
            lifecycle: views.lifecycle.clone(),
            terminal:  RefCell::new(None),
        }
    }

    fn finish_when_released(&self, status: WindowViewStatus) {
        *self.terminal.borrow_mut() = Some(status);
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl std::ops::Deref for NativePrimaryWindow {
    type Target = Arc<winit::window::Window>;
    fn deref(&self) -> &Self::Target {
        self.window.as_ref().expect("live primary physical owner")
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for NativePrimaryWindow {
    fn drop(&mut self) {
        let remaining = self.window.as_ref().map_or(0, Arc::strong_count);
        drop(self.window.take());

        // Drop this owner's window reference before reporting terminal progress.
        if let Some(terminal) = self.terminal.get_mut().take() {
            if remaining > 1 {
                *self.handle.receipt.borrow_mut() = WindowViewStatus::Closing {
                    failure: Some(WindowViewFailure {
                        kind:    WindowViewFailureKind::Teardown,
                        message: format!("primary physical resource still has {} other owners at App exit", remaining - 1),
                    }),
                };
                return;
            }

            // Finalize lifecycle only after the surviving-owner guard accepts release.
            let mut life = self.lifecycle.borrow_mut();
            life.finalize_domain_teardown(InteractionDomainId::PRIMARY);
            life.finalize_window_teardown(WindowId::PRIMARY);
            *self.handle.receipt.borrow_mut() = terminal;
        }
    }
}

pub(super) struct NativeWindowView {
    pub router:                     EventRouter,
    pub cache:                      RetainedSceneCache,
    pub recycled_scene:             Option<RecycledSceneStorage>,
    pub tooltip:                    crate::model::tooltip::TooltipManager,
    pub deferred_input:             VecDeque<DeferredAppInput>,
    pub geometry_pending:           bool,
    pub startup_complete:           bool,
    pub modifiers:                  Modifiers,
    pub modifier_keys:              crate::platform::window::ModifierKeyTracker,
    pub closing:                    Option<WindowCloseProgress>,
    pub acquired_domain:            Option<InteractionDomainId>,
    pub acquired_host:              Option<NodeId>,
    pub acquired_target:            bool,
    pub acquired_overlay_domain:    bool,
    pub acquired_navigation_domain: bool,
    pub os_focused:                 bool,
    #[cfg(target_os = "macos")]
    pub startup_presentation:       Option<crate::platform::native_startup_macos::NativeStartupPresentation>,
}

impl NativeWindowView {
    pub fn new(theme: &Theme) -> Self {
        Self {
            router:                                           EventRouter::new(),
            cache:                                            RetainedSceneCache::default(),
            recycled_scene:                                   None,
            tooltip:                                          crate::model::tooltip::TooltipManager::new(crate::model::tooltip::TooltipTiming {
                show_delay_ms:    theme.tooltip.show_delay_ms,
                hide_delay_ms:    theme.tooltip.hide_delay_ms,
                reshow_window_ms: theme.tooltip.reshow_window_ms,
            }),
            deferred_input:                                   VecDeque::new(),
            geometry_pending:                                 true,
            startup_complete:                                 false,
            modifiers:                                        Modifiers::default(),
            modifier_keys:                                    crate::platform::window::ModifierKeyTracker::default(),
            closing:                                          None,
            acquired_domain:                                  None,
            acquired_host:                                    None,
            acquired_target:                                  false,
            acquired_overlay_domain:                          false,
            acquired_navigation_domain:                       false,
            os_focused:                                       false,
            #[cfg(target_os = "macos")]
            startup_presentation:                             None,
        }
    }
}

pub(super) struct WindowCloseProgress {
    pub stage:   WindowRetirementStage,
    pub failure: Option<WindowViewFailure>,
}

// Use this attachment's text scale, restoring the caller's scale on normal return.
pub(super) fn with_attachment_text_scale<R>(renderer: &mut WgpuRenderer, scale: f32, apply: impl FnOnce(&mut WgpuRenderer) -> R) -> R {
    let previous = renderer.text_engine_mut().scale();
    renderer.text_engine_mut().set_scale(scale);
    let result = apply(renderer);
    renderer.text_engine_mut().set_scale(previous);
    result
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WindowRetirementStage {
    Projection,
    Input,
    Overlay,
    Content,
    RemovedOwners,
    Domain,
    Physical,
}

impl WindowComposition {
    fn exchange(&mut self, root: &mut AppRoot) {
        use std::mem::swap;

        // Exchange attachment-local payload; keep the AppContext object and tree shared.
        swap(&mut self.screens, &mut root.screens);
        swap(&mut self.modals, &mut root.modals);
        swap(&mut self.shortcuts, &mut root.shortcuts);
        swap(&mut self.overlays, &mut root.overlay_root);
        swap(&mut self.root, &mut root.root_node);
        swap(&mut self.base, &mut root.base_screen_node);
        swap(&mut self.base_mount, &mut root.base_screen_mount);
        swap(&mut self.teardowns, &mut root.pending_widget_teardowns);
        swap(&mut self.dismiss_pointer, &mut root.modal_dismiss_pointer_sequence_active);
        swap(&mut self.dismiss_touches, &mut root.modal_dismiss_touch_sequences);
        swap(&mut self.toast, &mut root.toast_widget_node);
        swap(&mut self.menu_host, &mut root.menu_host);
        swap(&mut self.menu_bar, &mut root.menu_bar_node);
        swap(&mut self.menu, &mut root.context.menu_model);
        swap(&mut self.menu_installed, &mut root.context.menu_model_installed);
        swap(&mut self.actions, &mut root.context.semantic_actions);
        swap(&mut self.palette, &mut root.context.action_palette_projection);
        swap(&mut self.chrome, &mut root.window_chrome);
    }
}

impl AppRoot {
    pub(super) fn window_origin_is_live(&self, origin: &WindowContextBinding) -> bool {
        if !Rc::ptr_eq(&origin.handle.app, &self.context.window_views.app) || !self.context.window_views.lifecycle.borrow().is_window_alive(origin.handle.id) {
            return false;
        }

        // Require the original Screen/modal entry to remain in its own stack.
        let matches = |screens: &ScreenStack, modals: &ModalStack| {
            if origin.modal {
                modals.stack.iter().any(|entry| entry.action_lifetime == origin.entry)
            } else {
                screens.stack.iter().any(|entry| entry.action_lifetime == origin.entry)
            }
        };

        if origin.handle.id == WindowId::PRIMARY {
            matches(&self.screens, &self.modals)
        } else {
            self.window_compositions
                .get(&origin.handle.id.0)
                .is_some_and(|view| matches(&view.screens, &view.modals))
        }
    }

    pub(super) fn projection_window_access<'a>(
        &self,
        window: WindowId,
        compositor: &crate::compositor::Compositor,
        tree: &'a mut WidgetTree,
    ) -> Option<crate::core::frame_projection_binding_registry::FrameProjectionWindowAccess<'a>> {
        use crate::core::frame_projection_binding_registry::FrameProjectionWindowAccess;

        let (host, domain) = if window == WindowId::PRIMARY {
            let host = tree.node(self.root_node).and_then(|node| tree.concrete_mount(node.id))?;
            (host, InteractionDomainId::PRIMARY)
        } else {
            let composition = self.window_compositions.get(&window.0)?;
            (composition.host.clone(), composition.domain)
        };

        // Carry the explicit concrete host into the existing physical-window access view.
        Some(FrameProjectionWindowAccess::for_retained_host(window, domain, compositor, tree, host))
    }

    pub(super) fn window_context_binding(&self, entry: &crate::runtime::actions::ActionLifetime, modal: bool) -> Option<WindowContextBinding> {
        self.context.window_views.handle(self.composition_window).map(|handle| WindowContextBinding {
            handle,
            entry: entry.clone(),
            modal,
        })
    }

    /// All borrows end before changing the explicit attachment scope. The
    /// primary public AppRoot fields retain their legacy meaning outside it.
    pub(super) fn with_window_composition<R>(
        &mut self,
        window: WindowId,
        tree: &mut WidgetTree,
        apply: impl FnOnce(&mut Self, &mut WidgetTree) -> R,
    ) -> Option<R> {
        assert_eq!(self.composition_window, WindowId::PRIMARY, "INV-411-COMPOSITION-NESTING");

        // Keep the primary path direct, without exchanging composition payload.
        if window == WindowId::PRIMARY {
            return Some(apply(self, tree));
        }

        let mut composition = self.window_compositions.remove(&window.0)?;

        // Refuse a stale concrete mount without losing its saved composition payload.
        if tree.concrete_mount(composition.host.owner()).as_ref() != Some(&composition.host) {
            self.window_compositions.insert(window.0, composition);
            return None;
        }

        // Select this attachment's composition for the synchronous callback.
        composition.exchange(self);
        self.composition_window = window;

        let result = apply(self, tree);

        // Restore primary-facing fields after normal callback completion.
        self.composition_window = WindowId::PRIMARY;
        composition.exchange(self);
        self.window_compositions.insert(window.0, composition);

        Some(result)
    }

    pub(super) fn add_window_composition(&mut self, window: WindowId, domain: InteractionDomainId, host: NodeId, tree: &WidgetTree) {
        assert_ne!(window, WindowId::PRIMARY);

        // Capture the exact concrete mount supplied for this attachment.
        let host_mount = tree
            .node(host)
            .and_then(|node| tree.concrete_mount(node.id))
            .expect("INV-411-HOST: admitted concrete ScreenHost");

        // This insertion must be fresh for the attachment identity.
        assert!(
            self.window_compositions
                .insert(
                    window.0,
                    WindowComposition {
                        host: host_mount,
                        domain,
                        screens: ScreenStack::new(),
                        modals: ModalStack::new(),
                        shortcuts: GlobalShortcuts::new(),
                        overlays: OverlayRoot::new(),
                        root: host,
                        base: None,
                        base_mount: None,
                        teardowns: Vec::new(),
                        dismiss_pointer: false,
                        dismiss_touches: HashSet::new(),
                        toast: None,
                        menu_host: None,
                        menu_bar: None,
                        menu: None,
                        menu_installed: false,
                        actions: self.context.semantic_actions.new_window_route(),
                        palette: Vec::new(),
                        chrome: None,
                    }
                )
                .is_none(),
            "INV-411-HOST: attachment already admitted"
        );
    }

    fn binding_is_current(&self, binding: &WindowContextBinding) -> bool {
        // Match the selected composition before inspecting its stack.
        if binding.handle.id != self.composition_window {
            return false;
        }

        // Lifecycle admission remains with the existing registry.
        if !self.context.window_views.lifecycle.borrow().is_window_alive(self.composition_window) {
            return false;
        }

        // Select the top entry of the binding's own Screen or modal stack.
        if binding.modal {
            self.modals.stack.last().is_some_and(|entry| entry.action_lifetime == binding.entry)
        } else {
            self.screens.stack.last().is_some_and(|entry| entry.action_lifetime == binding.entry)
        }
    }

    pub(super) fn take_local_commands(&mut self) -> Vec<WindowLocalCommand> {
        let mut commands = Vec::new();
        let pending = std::mem::take(&mut self.context.window_views.commands);

        // Inspect one taken batch; retain work belonging to other attachments.
        for command in pending {
            let binding = match &command {
                WindowLocalCommand::Navigate(binding, _) | WindowLocalCommand::Rebuild(binding, _) => binding,
            };

            // Discard work whose destination is no longer lifecycle-Alive.
            if !self.context.window_views.lifecycle.borrow().is_window_alive(binding.handle.id) {
                continue;
            }

            // Leave other live attachments' work in the existing queue.
            if binding.handle.id != self.composition_window {
                self.context.window_views.commands.push_back(command);
                continue;
            }

            commands.push(command);
        }

        commands
    }

    pub(super) fn settle_local_command(&mut self, command: WindowLocalCommand) -> Option<NavCommand> {
        let binding = match &command {
            WindowLocalCommand::Navigate(binding, _) | WindowLocalCommand::Rebuild(binding, _) => binding,
        };

        // Earlier commands in this very batch may have retired the entry.
        if !self.binding_is_current(binding) {
            return None;
        }

        match command {
            WindowLocalCommand::Navigate(_, nav) => Some(nav),
            // Rebuild updates the local entry and produces no navigation command.
            WindowLocalCommand::Rebuild(binding, modal) => {
                let entry = if modal { self.modals.stack.last_mut() } else { self.screens.stack.last_mut() };
                if let Some(entry) = entry.filter(|entry| entry.action_lifetime == binding.entry) {
                    entry.needs_rebuild = true;
                    entry.screen.mark_rebuild();
                }
                None
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn take_window_open_request(root: &mut AppRoot) -> Option<WindowOpenRequest> {
    while let Some(request) = root.context.window_views.opens.pop_front() {
        let window = request.handle.id;

        // Queued cancellation precedes this request's native acquisition and mount.
        if root.context.window_views.closes.remove(&window) {
            drop(request);
            root.context.publish_window_status(window, WindowViewStatus::Closed);
        } else if !root.window_origin_is_live(&request.origin) {
            // A retired origin cannot acquire a fresh attachment through this request.
            drop(request);
            root.context.publish_window_status(
                window,
                WindowViewStatus::Failed(WindowViewFailure {
                    kind:    WindowViewFailureKind::ParentRetired,
                    message: "origin Screen attachment retired before admission".into(),
                }),
            );
        } else {
            return Some(request);
        }
    }

    None
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn admit_retained_windows(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    topology: NodeId,
    elwt: &winit::event_loop::ActiveEventLoop,
    renderer: &mut WgpuRenderer,
    compositor: &mut crate::compositor::Compositor,
    allocator: &super::SharedSceneKeyAllocator,
    domains: &mut InteractionDomains,
    coordinator: &crate::core::navigation_application::NavigationApplicationCoordinator,
    bindings: &crate::core::frame_projection_binding_registry::FrameProjectionBindingRegistry,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    image_wake: Option<crate::platform::window::AppWakeProxy>,
) {
    use crate::core::frame_projection_binding_registry::{FrameProjectionAuthorityAccess, FrameProjectionBinding, ScreenHostProjectionKey};

    while let Some(request) = take_window_open_request(root) {
        let window_id = request.handle.id;
        let fail = |root: &mut AppRoot, kind, message: String| {
            root.context
                .publish_window_status(window_id, WindowViewStatus::Failed(WindowViewFailure { kind, message }));
        };

        // Request a hidden native window before acquiring its render target.
        let attrs = winit::window::Window::default_attributes()
            .with_title(request.options.title.clone())
            .with_inner_size(winit::dpi::LogicalSize::new(request.options.width as f64, request.options.height as f64))
            .with_resizable(true)
            .with_visible(false);
        let attrs = crate::platform::window::chrome_creation_attributes(attrs, &request.options.chrome, request.options.geometry);
        let window = match elwt.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                drop(request);
                fail(root, WindowViewFailureKind::PlatformCreation, format!("{error:?}"));
                continue;
            }
        };

        // Read native density before resolving the target's effective scale.
        let density = window.scale_factor() as f32;
        let scale = match crate::utils::coords::effective_scale_factor(density, root.context.ui_scale.admitted().get()) {
            Ok(scale) => scale,
            Err(error) => {
                drop(window);
                drop(request);
                fail(root, WindowViewFailureKind::RenderTargetCreation, format!("target metrics: {error:?}"));
                continue;
            }
        };

        let size = window.inner_size();
        let viewport = RectF::new(0.0, 0.0, size.width as f32 / scale, size.height as f32 / scale);

        // Surface acquisition stays with the renderer.
        let surface = match renderer.try_create_surface_for_window(window.clone()) {
            Ok(surface) => surface,
            Err(error) => {
                drop(window);
                drop(request);
                fail(root, WindowViewFailureKind::RenderTargetCreation, format!("{error:?}"));
                continue;
            }
        };

        // Bind compositor identity before registering the acquired render target.
        let surface_id = compositor.create_surface(1, viewport, allocator.allocate_key());
        if let Err(error) = renderer.register_render_target(surface_id, surface, (size.width, size.height), scale) {
            compositor.destroy_surface(surface_id);
            drop(window);
            drop(request);
            fail(root, WindowViewFailureKind::RenderTargetCreation, format!("{error:?}"));
            continue;
        }

        // Track acquired resources for staged retirement.
        let mut state = NativeWindowView::new(&root.context.theme);
        #[cfg(target_os = "macos")]
        {
            state.startup_presentation = Some(crate::platform::native_startup_macos::NativeStartupPresentation::install(&window, &root.context.theme));
            window.set_visible(true);
        }
        state.acquired_target = true;
        state.cache.image_wake = image_wake.clone();

        // Register interaction and lifecycle identities before installing the host.
        let domain = domains.register_window(window_id);
        state.acquired_domain = Some(domain);
        {
            let mut life = root.context.window_views.lifecycle.borrow_mut();
            assert!(life.register_window(window_id), "INV-411-ID: duplicate window lifecycle");
            assert!(life.register_domain(domain), "INV-411-ID: duplicate domain lifecycle");
        }

        // Add a fresh ScreenHost subtree below the one shared topology.
        let host = tree.add_child(topology, Box::new(crate::widgets::screen_host::ScreenHost::new()), None, 0);
        state.acquired_host = Some(host);
        tree.observe_host_allocation(host, Constraints::loose(Size::new(viewport.width, viewport.height)), scale);
        root.add_window_composition(window_id, domain, host, tree);
        root.context
            .ui_scale
            .set_target(surface_id, density, (size.width, size.height), scale, UiScaleTargetOutput::Pending);

        // Admit the existing coordinator records and physical projection binding.
        // This scope releases its transition guard before Screen callbacks run.
        let admission = (|| -> Result<(), String> {
            coordinator
                .overlay_domains()
                .register_domain(domains, domain)
                .map_err(|error| format!("{error:?}"))?;
            state.acquired_overlay_domain = true;

            coordinator
                .navigation_domains()
                .register_domain(domains, domain)
                .map_err(|error| format!("{error:?}"))?;
            state.acquired_navigation_domain = true;

            let guard = coordinator
                .overlay_domains()
                .begin_domain_transition(domain)
                .map_err(|error| format!("{error:?}"))?;
            bindings
                .install_or_replace(
                    FrameProjectionAuthorityAccess::new(domains, coordinator.overlay_domains(), &crate::core::focus_authority::FocusResolver::new()),
                    root.projection_window_access(window_id, compositor, tree)
                        .ok_or("attachment host unavailable")?,
                    ScreenHostProjectionKey::new(window_id, host),
                    FrameProjectionBinding::new(domain, Vec::new()),
                    &guard,
                )
                .map_err(|error| format!("{error:?}"))?;

            Ok(())
        })();

        // Keep partial acquisitions in the existing retirement path on refusal.
        if let Err(message) = admission {
            let failure = WindowViewFailure {
                kind: WindowViewFailureKind::AttachmentAdmission,
                message,
            };
            begin_window_retirement(&mut root.context, window_id, &mut state, Some(failure));
        } else {
            {
                let mut life = root.context.window_views.lifecycle.borrow_mut();
                assert!(life.activate_window(window_id));
                assert!(life.activate_domain(domain));
            }

            // Seed native metrics after lifecycle activation.
            root.context.window_views.seed_native_metrics(window_id, NativeTargetMetrics { size, density });

            // Keep relative-pointer ownership local to this window and domain.
            #[cfg(target_os = "macos")]
            if let Some(domain_state) = domains.state_mut(domain) {
                let platform = crate::platform::relative_pointer_macos::MacOsRelativePointerPlatform::new(window_id, window.clone());
                domain_state.relative_pointer_authority =
                    Some(Box::new(crate::core::relative_pointer_authority::RelativePointerLeaseAuthority::new(window_id, domain, platform)));
            }

            // Mount the Screen after the projection transition guard has ended.
            let mounted = root
                .with_window_composition(window_id, tree, |root, tree| {
                    root.mount_window_chrome(tree, &request.options.chrome, request.options.geometry, domain)?;
                    root.attach_ordinary_menu_host(tree);
                    root.push_screen(request.screen);
                    root.rebuild_active_view(tree);
                    root.index_screen_actions();
                    root.attach_geometry_domain(domains.state_mut(domain).expect("mounted domain"));
                    Ok::<(), WindowChromeError>(())
                })
                .expect("admitted attachment composition");

            // Typed mount refusal enters staged cleanup; Mounted is only a progress receipt.
            match mounted {
                Ok(()) => root.context.publish_window_status(window_id, WindowViewStatus::Mounted),
                Err(error) => {
                    begin_window_retirement(
                        &mut root.context,
                        window_id,
                        &mut state,
                        Some(WindowViewFailure {
                            kind:    WindowViewFailureKind::AttachmentAdmission,
                            message: error.to_string(),
                        }),
                    );
                }
            }
        }

        // Retain the window, resource identities and progress for runtime or staged cleanup.
        children.insert(
            window.id(),
            RuntimeChildWindow {
                window,
                window_id,
                parent_window_id: request.origin.handle.id,
                surface_id,
                title: request.options.title,
                platform_density: density,
                scale_factor: scale,
                physical_size: size,
                edit_buffer: String::new(),
                action_regions: Vec::new(),
                last_cursor_pos: Point::zero(),
                physical_cursor_pos: None,
                hovered_action: None,
                armed_action: None,
                retained: Some(state),
            },
        );
    }
}

/// Input/action settlement precedes close admission. A veto leaves the actual
/// lifecycle Alive and permits the close hook's ordinary local modal request.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn settle_retained_window_commands(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    domains: &mut InteractionDomains,
    renderer: &mut WgpuRenderer,
) {
    let original_scale = renderer.text_engine_mut().scale();
    let mut order: Vec<_> = children
        .iter()
        .filter(|(_, child)| child.retained.is_some())
        .map(|(key, child)| (child.window_id, *key))
        .collect();
    order.sort_by_key(|(id, _)| id.0);

    // Settle live attachments in stable WindowId order.
    for (window, key) in order {
        let child = children.get_mut(&key).expect("owned native view");
        let view = child.retained.as_mut().expect("retained native view");

        if view.closing.is_some() {
            continue;
        }

        // Resolve this window's live input domain before reducing its commands.
        let active_window = domains.active_window();
        let Some(state) = domains.resolve_window_mut(window) else {
            continue;
        };

        // Reduce under the attachment's text scale and composition.
        renderer.text_engine_mut().set_scale(child.scale_factor);
        root.with_window_composition(window, tree, |root, tree| {
            root.observe_action_window(active_window);

            // The same ordinary post-route reducer cutoff as Primary. Owned
            // form values must settle before this Screen's retained update,
            // even when no semantic command was emitted by the field edit.
            root.flush_pending_actions_with_composite_editors(tree, &mut view.router, state, renderer.text_engine_mut());
            root.process_nav_queue_with_actions(tree, &mut view.router, state, renderer.text_engine_mut());
            root.settle_chrome_commands(tree, &mut view.router, state, active_window, &child.window);

            // Ask the base Screen only after input and navigation have settled.
            if root.context.window_views.closes.remove(&window) {
                // The active base, not an incidental top modal, owns veto.
                let decision = if let Some(mut entry) = root.screens.pop_entry() {
                    let mut cx = ScreenContext {
                        window_binding:    root.window_context_binding(&entry.action_lifetime, false),
                        app:               &mut root.context,
                        screens:           &mut root.screens,
                        modals:            &mut root.modals,
                        tree:              Some(tree),
                        composite_editors: None,
                    };

                    let decision = entry.screen.window_close_requested(&mut cx);
                    root.screens.push_entry(entry);
                    decision
                } else {
                    WindowCloseDecision::Close
                };

                if decision == WindowCloseDecision::Close {
                    begin_window_retirement(&mut root.context, window, view, None);
                } else {
                    root.process_nav_queue_with_actions(tree, &mut view.router, state, renderer.text_engine_mut());
                }
            }
        });
    }

    renderer.text_engine_mut().set_scale(original_scale);
}

/// Retire the complete projection consumer set under one guard, while every
/// concrete host is still live. The guard is gone before cancellation callbacks.
fn retire_window_projections(
    root: &AppRoot,
    tree: &mut WidgetTree,
    compositor: &crate::compositor::Compositor,
    domains: &InteractionDomains,
    coordinator: &crate::core::navigation_application::NavigationApplicationCoordinator,
    bindings: &crate::core::frame_projection_binding_registry::FrameProjectionBindingRegistry,
    domain: InteractionDomainId,
) -> Result<(), String> {
    use crate::core::frame_projection_binding_registry::FrameProjectionAuthorityAccess;

    let overlay = coordinator.overlay_domains();
    let guard = overlay.begin_domain_transition(domain).map_err(|error| format!("{error:?}"))?;

    let mut keys: Vec<_> = bindings
        .domain_consumers(&guard, domain)
        .map_err(|error| format!("{error:?}"))?
        .into_iter()
        .collect();
    keys.sort_by_key(|key| (key.window_id.0, key.node_id.0));

    // Prepare every removal before committing any consumer.
    let resolver = crate::core::focus_authority::FocusResolver::new();
    let mut prepared = Vec::with_capacity(keys.len());
    for key in keys {
        let window = root
            .projection_window_access(key.window_id, compositor, tree)
            .ok_or("projection host retired")?;
        let (_, epoch) = bindings.guard_identity(key).ok_or("projection binding retired")?;
        let mutation = bindings
            .prepare_remove_or_replace_guarded(FrameProjectionAuthorityAccess::new(domains, overlay, &resolver), &window, key, epoch, None, &guard)
            .map_err(|error| format!("{error:?}"))?;
        prepared.push((key.window_id, mutation));
    }

    // Commit only after the complete domain set prepared successfully.
    for (id, mutation) in prepared {
        let mut window = root.projection_window_access(id, compositor, tree).expect("prepared host stays live");
        bindings.commit_remove_or_replace_guarded(&mut window, &guard, mutation);
    }

    Ok(())
}

/// Advance the actual attachment owners to their physical-resource cutoff.
/// No renderer or OS resource is fabricated for this boundary; native teardown
/// below invokes the same function before releasing its acquired target.
#[allow(clippy::too_many_arguments)]
pub(super) fn retire_attachment_owners(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    window: WindowId,
    view: &mut NativeWindowView,
    domains: &mut InteractionDomains,
    text_engine: &mut dyn TextEngine,
    compositor: &mut crate::compositor::Compositor,
    coordinator: &crate::core::navigation_application::NavigationApplicationCoordinator,
    registry: &mut crate::core::navigation_orchestrator::NavigationRootRegistry,
    bindings: &crate::core::frame_projection_binding_registry::FrameProjectionBindingRegistry,
    transitions: &mut TransitionLayer,
) -> Result<(), String> {
    loop {
        let stage = view.closing.as_ref().expect("closing progress").stage;
        let domain = view.acquired_domain;

        match stage {
            WindowRetirementStage::Projection => {
                if let Some(domain) = domain.filter(|_| view.acquired_overlay_domain) {
                    retire_window_projections(root, tree, compositor, domains, coordinator, bindings, domain)?;
                }

                view.closing.as_mut().unwrap().stage = WindowRetirementStage::Input;
            }
            WindowRetirementStage::Input => {
                if let Some(state) = domain.and_then(|domain| domains.state_mut(domain)) {
                    view.router
                        .cancel_all_pointer_sessions_with_tree(tree, crate::core::event::CancellationReason::SystemCancel, state);
                    view.router.interrupt_physical_keyboard_capture(
                        tree,
                        state,
                        crate::core::event::KeyboardCaptureInterruption {
                            reason: crate::core::event::KeyboardCaptureInterruptionReason::FocusLost,
                            key:    None,
                        },
                        &mut *text_engine,
                    );
                    view.router.clear_focus_with_text_engine(tree, state, Some(&mut *text_engine));
                }

                view.deferred_input.clear();
                view.closing.as_mut().unwrap().stage = WindowRetirementStage::Overlay;
            }
            WindowRetirementStage::Overlay => {
                if let Some(domain) = domain.filter(|_| view.acquired_overlay_domain) {
                    quiesce_window_overlay(domains, coordinator, domain)?;
                }

                view.closing.as_mut().unwrap().stage = WindowRetirementStage::Content;
            }
            WindowRetirementStage::Content => {
                root.with_window_composition(window, tree, leave_composition_entries);

                if let Some(host) = view.acquired_host {
                    tree.remove_node(host);
                }

                view.closing.as_mut().unwrap().stage = WindowRetirementStage::RemovedOwners;
            }
            WindowRetirementStage::RemovedOwners => {
                if let Some(composition) = root.window_compositions.get(&window.0) {
                    let removed = tree.drain_pending_removals_for_host(&composition.host, false);
                    for owner in &removed {
                        transitions.cancel_animation_owner(crate::core::animation::AnimationOwnerId::new(owner.0));
                    }

                    // Deliver removed identities while the matching domain still exists.
                    if let Some(state) = domain.and_then(|domain| domains.state_mut(domain)) {
                        view.router.on_widgets_destroyed(&removed, state);
                    }
                }

                view.closing.as_mut().unwrap().stage = WindowRetirementStage::Domain;
            }
            WindowRetirementStage::Domain => {
                if let Some(domain) = domain {
                    if view.acquired_navigation_domain {
                        coordinator
                            .prepare_domain_retirement(domains, registry, compositor, bindings, Vec::new(), domain)
                            .map_err(|error| format!("{error:?}"))?
                            .commit();
                    } else {
                        // Partial admission has no navigation-domain transaction for these owners.
                        if view.acquired_overlay_domain {
                            let overlay = coordinator.overlay_domains();
                            let guard = overlay.begin_domain_transition(domain).map_err(|error| format!("{error:?}"))?;
                            let prepared = overlay
                                .prepare_domain_unregistration_after_owner_reservations(&guard, &[], None)
                                .map_err(|error| format!("{error:?}"))?;
                            overlay.commit_domain_unregistration(&guard, prepared);
                        }

                        let prepared = domains.prepare_domain_unregistration(domain).ok_or("partial domain retirement refused")?;
                        domains.commit_domain_unregistration(prepared);
                    }
                }

                // Release composition storage and queued destinations after domain retirement.
                root.window_compositions.remove(&window.0);
                root.context.window_views.commands.retain(|command| {
                    let binding = match command {
                        WindowLocalCommand::Navigate(binding, _) | WindowLocalCommand::Rebuild(binding, _) => binding,
                    };
                    binding.handle.id != window
                });
                root.context.window_views.closes.remove(&window);
                view.closing.as_mut().unwrap().stage = WindowRetirementStage::Physical;
            }
            WindowRetirementStage::Physical => return Ok(()),
        }
    }
}

/// Ordered, resumable physical attachment teardown. Completed stages are never
/// replayed; a refused capability retains the Closing resources and diagnostic.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn retire_native_windows(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    domains: &mut InteractionDomains,
    renderer: &mut WgpuRenderer,
    compositor: &mut crate::compositor::Compositor,
    coordinator: &crate::core::navigation_application::NavigationApplicationCoordinator,
    registry: &mut crate::core::navigation_orchestrator::NavigationRootRegistry,
    bindings: &crate::core::frame_projection_binding_registry::FrameProjectionBindingRegistry,
    transitions: &mut TransitionLayer,
) {
    let mut order: Vec<_> = children
        .iter()
        .filter(|(_, child)| child.retained.as_ref().is_some_and(|view| view.closing.is_some()))
        .map(|(key, child)| (child.window_id, *key))
        .collect();
    order.sort_by_key(|(id, _)| id.0);

    // Advance closing attachments in the same stable physical-window order.
    for (window, key) in order {
        let child = children.get_mut(&key).expect("closing native view");
        let view = child.retained.as_mut().expect("closing retained view");

        // Reach the owner cutoff before releasing physical resources.
        let result = (|| -> Result<bool, String> {
            with_attachment_text_scale(renderer, child.scale_factor, |renderer| {
                retire_attachment_owners(
                    root,
                    tree,
                    window,
                    view,
                    domains,
                    renderer.text_engine_mut(),
                    compositor,
                    coordinator,
                    registry,
                    bindings,
                    transitions,
                )
            })?;

            if view.acquired_target {
                if let Some(mut staging) = view.cache.sdf_material_staging.take() {
                    drop(std::mem::take(&mut view.cache));
                    staging.retire_at_native_exit(renderer);
                }

                renderer.unregister_render_target(child.surface_id).map_err(|error| format!("{error:?}"))?;
                compositor.destroy_surface(child.surface_id);
                root.context.ui_scale.remove_target(child.surface_id);
                view.acquired_target = false;
            }

            return Ok(true);
        })();

        match result {
            Ok(true) => {
                root.context.window_views.closes.remove(&window);
                let mut child = children.remove(&key).expect("completed native attachment");
                let view = child.retained.as_mut().expect("retained attachment");
                let failure = view.closing.as_ref().unwrap().failure.clone();
                let domain = view.acquired_domain;

                #[cfg(target_os = "macos")]
                drop(view.startup_presentation.take());

                // Release the OS window after its target and authority owners,
                // and only then publish the terminal lifecycle/receipt.
                drop(child);

                let mut life = root.context.window_views.lifecycle.borrow_mut();
                if let Some(domain) = domain {
                    life.finalize_domain_teardown(domain);
                }

                life.finalize_window_teardown(window);
                drop(life);

                root.context
                    .publish_window_status(window, failure.map_or(WindowViewStatus::Closed, WindowViewStatus::Failed));
            }
            Ok(false) => {}
            Err(message) => {
                let progress = view.closing.as_mut().unwrap();
                if progress.failure.is_none() {
                    progress.failure = Some(WindowViewFailure {
                        kind: WindowViewFailureKind::Teardown,
                        message,
                    });
                    root.context.publish_window_status(
                        window,
                        WindowViewStatus::Closing {
                            failure: progress.failure.clone(),
                        },
                    );
                }
            }
        }
    }
}

fn leave_composition_entries(root: &mut AppRoot, tree: &mut WidgetTree) {
    let mut entries = Vec::new();

    // Drain entries before callbacks, keeping their authority-bearing storage alive.
    while let Some(entry) = root.modals.stack.pop() {
        entries.push((true, entry));
    }

    while let Some(entry) = root.screens.stack.pop() {
        entries.push((false, entry));
    }

    for (modal, mut entry) in entries {
        if entry.entered {
            let mut cx = ScreenContext {
                window_binding:    root.window_context_binding(&entry.action_lifetime, modal),
                app:               &mut root.context,
                screens:           &mut root.screens,
                modals:            &mut root.modals,
                tree:              Some(tree),
                composite_editors: None,
            };
            entry.screen.on_leave(&mut cx);
            entry.entered = false;
        }

        if modal {
            root.modals.stack.insert(0, entry);
        } else {
            root.screens.stack.insert(0, entry);
        }
    }
}

fn quiesce_window_overlay(
    domains: &mut InteractionDomains,
    coordinator: &crate::core::navigation_application::NavigationApplicationCoordinator,
    domain: InteractionDomainId,
) -> Result<(), String> {
    let overlay = coordinator.overlay_domains();
    let guard = overlay.begin_domain_transition(domain).map_err(|error| format!("{error:?}"))?;

    if let Some(active) = overlay.active_binding_guarded(&guard).map_err(|error| format!("{error:?}"))? {
        if overlay.owner_admission_guarded(&guard, active.owner_id).map_err(|error| format!("{error:?}"))?
            == crate::core::overlay_domain_coordinator::OverlayActivationAdmission::DomainLocal
        {
            let prepared = overlay
                .prepare_deactivation(&guard, domains, active.owner_id, crate::core::overlay_domain_coordinator::OverlayDisposition::Dismiss)
                .map_err(|error| format!("{error:?}"))?;
            overlay.commit_deactivation(&guard, prepared);
        }
    }

    Ok(())
}

/// Global Quit keeps its existing primary policy. It does not consult the
/// example's secondary dirty-draft veto. Every accepted request still obtains
/// an honest terminal receipt through the actual owners before native exit.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn shutdown_native_window_views(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    domains: &mut InteractionDomains,
    renderer: &mut WgpuRenderer,
    compositor: &mut crate::compositor::Compositor,
    coordinator: &crate::core::navigation_application::NavigationApplicationCoordinator,
    registry: &mut crate::core::navigation_orchestrator::NavigationRootRegistry,
    bindings: &crate::core::frame_projection_binding_registry::FrameProjectionBindingRegistry,
    transitions: &mut TransitionLayer,
    primary_router: &mut EventRouter,
    primary_mount: &crate::core::widget_tree::WidgetMountToken,
    primary_surface: crate::compositor::SurfaceId,
    primary_source: &mut Option<crate::core::navigation_orchestrator::NavigationSurfaceOrchestrator>,
    progress: &mut Option<WindowCloseProgress>,
    physical_primary: &NativePrimaryWindow,
) -> bool {
    if progress.is_none() {
        {
            let mut life = root.context.window_views.lifecycle.borrow_mut();
            life.begin_window_teardown(WindowId::PRIMARY);
            life.begin_domain_teardown(InteractionDomainId::PRIMARY);
        }

        *progress = Some(WindowCloseProgress {
            stage:   WindowRetirementStage::Projection,
            failure: None,
        });
        root.context
            .publish_window_status(WindowId::PRIMARY, WindowViewStatus::Closing { failure: None });
    }

    // Cancel requests that never mounted before retiring acquired attachments.
    while let Some(request) = root.context.window_views.opens.pop_front() {
        let window = request.handle.id;
        drop(request);
        root.context.publish_window_status(window, WindowViewStatus::Closed);
    }

    // Separate retained attachments from legacy scene-only children.
    let mut scene_only = Vec::new();
    for (key, child) in children.iter_mut() {
        if let Some(view) = child.retained.as_mut() {
            begin_window_retirement(&mut root.context, child.window_id, view, None);
        } else {
            scene_only.push(*key);
        }
    }

    // A target refusal must keep the scene-only child available for later cleanup.
    for key in scene_only {
        if let Some(child) = children.remove(&key) {
            let life = &root.context.window_views.lifecycle;
            life.borrow_mut().begin_window_teardown(child.window_id);

            if let Err(error) = renderer.unregister_render_target(child.surface_id) {
                tracing::error!(?error, "scene-only target shutdown refused");
                children.insert(key, child);
                return false;
            }

            compositor.destroy_surface(child.surface_id);
            root.context.ui_scale.remove_target(child.surface_id);
            life.borrow_mut().finalize_window_teardown(child.window_id);
        }
    }

    // Retained children use the same staged protocol as an ordinary close.
    retire_native_windows(root, tree, children, domains, renderer, compositor, coordinator, registry, bindings, transitions);

    if !children.is_empty() {
        return false;
    }

    // Advance the primary only after every child has left the attachment set.
    let result = (|| -> Result<(), String> {
        loop {
            match progress.as_ref().unwrap().stage {
                WindowRetirementStage::Projection => {
                    retire_window_projections(root, tree, compositor, domains, coordinator, bindings, InteractionDomainId::PRIMARY)?;
                    progress.as_mut().unwrap().stage = WindowRetirementStage::Input;
                }
                WindowRetirementStage::Input => {
                    let state = domains.primary_state_mut();
                    primary_router.cancel_all_pointer_sessions_with_tree(tree, crate::core::event::CancellationReason::SystemCancel, state);
                    primary_router.interrupt_physical_keyboard_capture(
                        tree,
                        state,
                        crate::core::event::KeyboardCaptureInterruption {
                            reason: crate::core::event::KeyboardCaptureInterruptionReason::FocusLost,
                            key:    None,
                        },
                        renderer.text_engine_mut(),
                    );
                    primary_router.clear_focus_with_text_engine(tree, state, Some(renderer.text_engine_mut()));
                    progress.as_mut().unwrap().stage = WindowRetirementStage::Overlay;
                }
                WindowRetirementStage::Overlay => {
                    quiesce_window_overlay(domains, coordinator, InteractionDomainId::PRIMARY)?;
                    progress.as_mut().unwrap().stage = WindowRetirementStage::Content;
                }
                WindowRetirementStage::Content => {
                    leave_composition_entries(root, tree);
                    tree.remove_node(root.root_node);
                    progress.as_mut().unwrap().stage = WindowRetirementStage::RemovedOwners;
                }
                WindowRetirementStage::RemovedOwners => {
                    let removed = tree.drain_pending_removals_for_host(primary_mount, true);
                    for owner in &removed {
                        transitions.cancel_animation_owner(crate::core::animation::AnimationOwnerId::new(owner.0));
                    }

                    primary_router.on_widgets_destroyed(&removed, domains.primary_state_mut());

                    let nodes = tree.drain_pending_node_removals();
                    root.context.signals.remove_subscribers(&nodes);
                    progress.as_mut().unwrap().stage = WindowRetirementStage::Domain;
                }
                WindowRetirementStage::Domain => {
                    crate::core::navigation_orchestrator::NavigationSurfaceOrchestrator::retire_standalone(primary_source, compositor)
                        .map_err(|error| format!("{error:?}"))?;

                    coordinator
                        .prepare_domain_retirement(domains, registry, compositor, bindings, Vec::new(), InteractionDomainId::PRIMARY)
                        .map_err(|error| format!("{error:?}"))?
                        .commit();

                    root.screens.stack.clear();
                    root.modals.stack.clear();
                    progress.as_mut().unwrap().stage = WindowRetirementStage::Physical;
                }
                WindowRetirementStage::Physical => {
                    renderer.unregister_render_target(primary_surface).map_err(|error| format!("{error:?}"))?;

                    // The standalone source has retired its actual navigation
                    // surface. It is not destroyed again as a physical target.
                    root.context.ui_scale.remove_target(primary_surface);

                    let failure = progress.as_ref().unwrap().failure.clone();
                    physical_primary.finish_when_released(failure.map_or(WindowViewStatus::Closed, WindowViewStatus::Failed));
                    return Ok(());
                }
            }
        }
    })();

    match result {
        Ok(()) => true,
        Err(message) => {
            let state = progress.as_mut().unwrap();
            if state.failure.is_none() {
                state.failure = Some(WindowViewFailure {
                    kind: WindowViewFailureKind::Teardown,
                    message,
                });
                root.context.publish_window_status(
                    WindowId::PRIMARY,
                    WindowViewStatus::Closing {
                        failure: state.failure.clone(),
                    },
                );
            }

            false
        }
    }
}

pub(super) fn begin_window_retirement(app: &mut AppContext, window: WindowId, view: &mut NativeWindowView, failure: Option<WindowViewFailure>) {
    if view.closing.is_some() {
        return;
    }

    // Record Closing before exposing staged owner-cleanup progress.
    {
        let mut life = app.window_views.lifecycle.borrow_mut();
        life.begin_window_teardown(window);
        if let Some(domain) = view.acquired_domain {
            life.begin_domain_teardown(domain);
        }
    }

    view.closing = Some(WindowCloseProgress {
        stage:   WindowRetirementStage::Projection,
        failure: failure.clone(),
    });

    app.window_views.native_metrics.remove(&window);
    app.publish_window_status(window, WindowViewStatus::Closing { failure });
}

/// A spatially empty persistent root. Its children are ordinary ScreenHosts;
/// the engine's one Layout dispatch supplies their target-local allocations.
pub(super) struct WindowTopologyRoot(crate::utils::id::WidgetInternalId);

impl WindowTopologyRoot {
    pub fn new() -> Self {
        Self(crate::utils::id::WidgetInternalId::new())
    }
}

impl crate::core::widget::WidgetDowncast for WindowTopologyRoot {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl crate::core::widget::Widget for WindowTopologyRoot {
    fn id(&self) -> crate::utils::id::WidgetInternalId {
        self.0
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _cx: &mut LayoutContext, _constraints: Constraints, _children: &[NodeId]) -> crate::core::layout::LayoutResult {
        panic!("INV-411-ALLOCATION: topology requires the common target allocation dispatch")
    }

    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    fn debug_type_name(&self) -> &'static str {
        "WindowTopologyRoot"
    }
}

#[derive(Clone)]
pub(super) struct WindowAllocation {
    pub window:      WindowId,
    pub host:        crate::core::widget_tree::WidgetMountToken,
    pub root:        NodeId,
    pub constraints: Constraints,
    pub scale:       f32,
    pub target:      Option<CustomRenderTargetSnapshot>,
}

/// One global Layout entry; each host uses the existing LayoutContext child
/// dispatcher, final geometry and viewport owners. No union viewport exists.
pub(super) fn layout_window_topology(
    tree: &mut WidgetTree,
    topology: NodeId,
    allocations: &[WindowAllocation],
    theme: &Theme,
    renderer: &mut WgpuRenderer,
    signals: &mut SignalStore,
) {
    let allocated = layout_window_allocations(tree, topology, allocations, |tree, allocation| {
        renderer.text_engine_mut().set_scale(allocation.scale);
        let mut cx = LayoutContext::new_with_signals(tree, renderer.text_engine_mut(), theme, signals);
        let size = cx.layout_child(allocation.root, allocation.constraints);
        cx.set_child_rect(allocation.root, RectF::new(0.0, 0.0, size.width, size.height));
    });

    if allocated && let Some(primary) = allocations.iter().find(|allocation| allocation.window == WindowId::PRIMARY) {
        renderer.text_engine_mut().set_scale(primary.scale);
    }
}

/// Shared native allocation traversal; the existing target owner supplies its
/// text backend/scale and ordinary LayoutContext child dispatcher.
pub(super) fn layout_window_allocations(
    tree: &mut WidgetTree,
    topology: NodeId,
    allocations: &[WindowAllocation],
    mut allocate: impl FnMut(&mut WidgetTree, &WindowAllocation),
) -> bool {
    let roots: Vec<_> = allocations.iter().map(|allocation| allocation.root).collect();

    if tree.node(topology).is_some_and(|node| !node.dirty_layout) && tree.reusable_layout_transition_allocations(topology, &roots) {
        return false;
    }

    let count = layout_tree_call_enter();
    assert_eq!(count, 1, "INV-411-FRAME: more than one global Layout");
    resize_profiler::inc_layout_pass();
    #[cfg(any(debug_assertions, test))]
    increment_layout_epoch();

    // Allocate only the admitted concrete mounts within this one Layout entry.
    for allocation in allocations {
        assert_eq!(tree.concrete_mount(allocation.host.owner()).as_ref(), Some(&allocation.host), "INV-411-ALLOCATION-MOUNT");

        let dirty = tree
            .node(allocation.root)
            .is_some_and(|node| node.dirty_layout || node.last_constraints != Some(allocation.constraints));
        if !dirty {
            continue;
        }

        allocate(tree, allocation);
    }

    let zero = Constraints::tight(Size::zero());
    tree.set_rect(topology, RectF::zero());
    tree.set_cached_size(topology, Size::zero());
    if let Some(node) = tree.node_mut(topology) {
        node.last_constraints = Some(zero);
        node.dirty_layout = false;
    }

    // The topology is nonspatial. Walk only the admitted forest, retaining the
    // exact forest as completion evidence rather than certifying linked Closing
    // subtrees that were deliberately excluded from this common frame.
    tree.set_absolute_xy(topology, Point::zero());
    tree.set_absolute_paint_rect(topology, RectF::zero());

    for root in &roots {
        compute_absolute_positions(tree, *root, Point::zero());
        compute_absolute_paint_rects_recursive(tree, *root, Point::zero());
    }

    tree.record_layout_transition_allocations(topology, &roots);

    for allocation in allocations {
        tree.compute_viewports(allocation.root);
    }

    true
}

pub(super) struct WindowFrameTarget<'a> {
    pub allocation:               WindowAllocation,
    pub cache:                    &'a mut RetainedSceneCache,
    pub router:                   &'a mut EventRouter,
    pub pending_focus_reveal:     Option<TreeWidgetId>,
    pub pending_tab_strip_reveal: Option<crate::core::event_router::TabStripReveal>,
    pub strip_input_root:         Option<crate::core::widget_tree::WidgetMountToken>,
    pub content_ready:            bool,
    pub requires_output:          bool,
}

/// Native target preparation shares one timed Update/G1/Layout boundary. Each
/// continuation then lowers its own retained fragments into its own SceneGraph.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn build_native_window_scenes(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    topology: NodeId,
    primary: NodeId,
    constraints: Constraints,
    theme: &Theme,
    renderer: &mut WgpuRenderer,
    icons: &crate::core::icon::IconRegistry,
    time: u64,
    dt: f32,
    transitions: &mut ActiveLayoutTransitions,
    layer: &mut TransitionLayer,
    domains: &mut InteractionDomains,
    fusion: &mut InputFusion,
    bindings: &mut CustomRenderPresentationBindings,
    primary_target: Option<CustomRenderTargetSnapshot>,
    primary_surface: SurfaceId,
    primary_scale: f32,
    primary_router: &mut EventRouter,
    primary_focus: Option<TreeWidgetId>,
    primary_strip: Option<crate::core::event_router::TabStripReveal>,
    primary_tooltips: &mut Vec<crate::model::tooltip::TooltipTrigger>,
    primary_tooltip: TooltipSceneInput<'_>,
    primary_recycled: &mut Option<RecycledSceneStorage>,
    primary_cache: &mut RetainedSceneCache,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    attempt: crate::core::frame_realization::AppFrameAttemptId,
) -> (SceneBuildOutcome, HashMap<crate::compositor::SurfaceId, SceneBuildOutcome>) {
    let mut order: Vec<_> = children
        .iter()
        .filter(|(_, child)| child.retained.as_ref().is_some_and(|view| view.closing.is_none()))
        .map(|(key, child)| (child.window_id, *key))
        .collect();
    order.sort_by_key(|(id, _)| id.0);

    let mut ready = HashMap::new();
    for (window, key) in &order {
        let view = children.get_mut(key).unwrap().retained.as_mut().unwrap();
        let content_ready = if view.startup_complete {
            Ok(true)
        } else {
            root.with_window_composition(*window, tree, |root, _| root.startup_ready()).unwrap_or(Ok(false))
        };
        match content_ready {
            Ok(value) => {
                ready.insert(*window, value);
            }
            Err(message) => begin_window_retirement(
                &mut root.context,
                *window,
                view,
                Some(WindowViewFailure {
                    kind: WindowViewFailureKind::ContentStartup,
                    message,
                }),
            ),
        }
    }

    // Build target-local allocations from each still-live ScreenHost.
    let primary_mount = tree.node(primary).and_then(|node| tree.concrete_mount(node.id)).expect("live primary host");
    let mut secondary: Vec<_> = children
        .values_mut()
        .filter(|child| child.retained.as_ref().is_some_and(|view| view.closing.is_none()))
        .collect();
    secondary.sort_by_key(|child| child.window_id.0);

    let mut targets = Vec::with_capacity(1 + secondary.len());
    let primary_input_root = tab_strip_input_root(root, tree);
    targets.push(WindowFrameTarget {
        allocation:               WindowAllocation {
            window: WindowId::PRIMARY,
            host: primary_mount,
            root: primary,
            constraints,
            scale: primary_scale,
            target: primary_target,
        },
        cache:                    primary_cache,
        router:                   primary_router,
        pending_focus_reveal:     primary_focus,
        pending_tab_strip_reveal: primary_strip,
        strip_input_root:         primary_input_root,
        content_ready:            true,
        requires_output:          root
            .context
            .ui_scale
            .status(Some(primary_surface))
            .target
            .is_some_and(|target| target.output != UiScaleTargetOutput::Submitted),
    });

    // A renderer snapshot is usable only with this secondary's current native basis.
    for child in &mut secondary {
        let composition = root.window_compositions.get(&child.window_id.0).expect("admitted attachment");
        let view = child.retained.as_mut().unwrap();

        let target = (renderer.target_has_active_extent(child.surface_id)
            && native_renderer_basis_matches(
                renderer,
                child.surface_id,
                NativeTargetMetrics {
                    size:    child.physical_size,
                    density: child.platform_density,
                },
                child.scale_factor,
            ))
        .then(|| {
            renderer
                .custom_render_target_snapshot(child.surface_id)
                .expect("registered retained target")
                .with_app_frame_attempt(attempt)
        });

        let allocation = WindowAllocation {
            window: child.window_id,
            host: composition.host.clone(),
            root: composition.root,
            constraints: Constraints::loose(Size::new(
                child.physical_size.width as f32 / child.scale_factor,
                child.physical_size.height as f32 / child.scale_factor,
            )),
            scale: child.scale_factor,
            target,
        };

        let pending_focus_reveal = view.router.geometry_pending_focus_reveal();
        let pending_tab_strip_reveal = view.router.take_pending_tab_strip_reveal();
        let strip_input_root = root
            .with_window_composition(child.window_id, tree, |root, tree| tab_strip_input_root(root, tree))
            .flatten();

        targets.push(WindowFrameTarget {
            allocation,
            cache: &mut view.cache,
            router: &mut view.router,
            pending_focus_reveal,
            pending_tab_strip_reveal,
            strip_input_root,
            content_ready: ready[&child.window_id],
            requires_output: root
                .context
                .ui_scale
                .status(Some(child.surface_id))
                .target
                .is_some_and(|target| target.output != UiScaleTargetOutput::Submitted),
        });
    }

    // Prepare the common frame before finishing any target scene.
    let continuations = prepare_window_frames(
        tree,
        topology,
        &mut targets,
        theme,
        renderer,
        time,
        dt,
        layer,
        transitions,
        domains,
        fusion,
        &mut root.context.signals,
        bindings,
        root.context.flat_viewport3d_transfers.as_deref_mut().map(|owner| (owner, Some(attempt))),
    );

    // Keep allocations for post-paint settlement, then release target borrows.
    let geometry: Vec<_> = targets.iter().map(|target| target.allocation.clone()).collect();
    drop(targets);

    // HAL-263B §7: one shared publication cutoff after all target preparation,
    // before any Paint consumes current registrations (including deferred targets).
    renderer.drain_pending_image_registrations();

    let mut continuations = continuations.into_iter();
    renderer.text_engine_mut().set_scale(primary_scale);
    let primary_outcome = finish_canonical_scene(
        continuations.next().unwrap(),
        tree,
        theme,
        renderer,
        icons,
        layer,
        primary_tooltips,
        primary_tooltip,
        primary_recycled,
        primary_cache,
        Some(prepare_canonical_sdf_materials),
    );

    // Finish secondaries with their own text scale, tooltip state and retained cache.
    let mut output = HashMap::new();
    for ((child, continuation), allocation) in secondary.into_iter().zip(continuations).zip(geometry.into_iter().skip(1)) {
        let view = child.retained.as_mut().unwrap();
        let suppressed = domains
            .domain_for_window(child.window_id)
            .and_then(|domain| domains.state(domain))
            .is_none_or(|state| state.pointer_capture_manager.is_any_captured() || state.keyboard_mode == KeyboardAuthorityMode::Capture);
        let visible = advance_tooltip_manager(&mut view.tooltip, child.last_cursor_pos, dt, time, suppressed);
        let tooltip = TooltipSceneInput::Managed {
            visible_target: visible.as_ref(),
            pointer:        child.last_cursor_pos,
            viewport:       RectF::new(0.0, 0.0, child.physical_size.width as f32 / child.scale_factor, child.physical_size.height as f32 / child.scale_factor),
        };

        renderer.text_engine_mut().set_scale(child.scale_factor);
        let mut triggers = Vec::new();
        let outcome = finish_canonical_scene(
            continuation,
            tree,
            theme,
            renderer,
            icons,
            layer,
            &mut triggers,
            tooltip,
            &mut view.recycled_scene,
            &mut view.cache,
            Some(prepare_canonical_sdf_materials),
        );
        publish_tooltip_triggers(&mut view.tooltip, triggers, child.last_cursor_pos);

        settle_retained_window_geometry(view, tree, domains, renderer, &allocation);
        root.context.ui_scale.set_output(
            child.surface_id,
            if outcome.material_pending || outcome.needs_next_frame {
                UiScaleTargetOutput::Pending
            } else {
                root.context.ui_scale.status(Some(child.surface_id)).target.unwrap().output
            },
        );

        output.insert(child.surface_id, outcome);
    }

    if let Some(node) = tree.node_mut(topology) {
        node.dirty_paint = false;
        node.dirty_composition = false;
        node.dirty_flags = crate::core::widget_tree::WidgetDirty::Unchanged;
    }

    renderer.text_engine_mut().set_scale(primary_scale);

    (primary_outcome, output)
}

/// Existing attachment/lifecycle owners supply the admission set at each
/// ordinary cutoff. Retained Closing mounts are deliberately still in the tree.
pub(super) fn admitted_window_roots(root: &AppRoot, tree: &WidgetTree) -> Vec<NodeId> {
    let life = root.context.window_views.lifecycle.borrow();
    let mut roots = Vec::with_capacity(root.window_compositions.len() + 1);

    if life.is_window_alive(WindowId::PRIMARY) && tree.node(root.root_node).is_some() {
        roots.push(root.root_node);
    }

    for (window, composition) in &root.window_compositions {
        if life.is_window_alive(WindowId(*window)) && tree.concrete_mount(composition.host.owner()).as_ref() == Some(&composition.host) {
            roots.push(composition.root);
        }
    }

    roots
}

pub(super) fn attachment_geometry_ready(tree: &WidgetTree, allocation: &WindowAllocation) -> bool {
    tree.concrete_mount(allocation.host.owner()).as_ref() == Some(&allocation.host)
        && tree.geometry_scale_for(allocation.root) == Some(allocation.scale)
        && tree
            .node(allocation.root)
            .is_some_and(|node| !node.dirty_layout && node.last_constraints == Some(allocation.constraints))
        && tree
            .get_absolute_paint_rect(allocation.root)
            .is_some_and(|rect| [rect.x, rect.y, rect.width, rect.height].iter().all(|value| value.is_finite()))
        && !tree.has_pending_widget_availability_in_root(allocation.root)
}

pub(super) fn settle_retained_window_geometry(
    view: &mut NativeWindowView,
    tree: &mut WidgetTree,
    domains: &mut InteractionDomains,
    renderer: &mut WgpuRenderer,
    allocation: &WindowAllocation,
) -> bool {
    // Wait for this concrete mount's completed allocation before admitting input geometry.
    if view.closing.is_some() || !attachment_geometry_ready(tree, allocation) {
        return false;
    }

    // The window's current input domain must still exist.
    let Some(state) = domains.resolve_window_mut(allocation.window) else {
        return false;
    };

    // Input/focus admission depends on actual completed allocation/geometry,
    // independently of GPU availability, startup pixels or frame scheduling.
    view.geometry_pending = false;
    with_attachment_text_scale(renderer, allocation.scale, |renderer| {
        apply_deferred_focus_requests_in_root(tree, &mut view.router, state, renderer.text_engine_mut(), allocation.root);
    });

    true
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn rebuild_retained_window_views(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    domains: &mut InteractionDomains,
    renderer: &mut WgpuRenderer,
    transitions: &mut TransitionLayer,
) {
    let mut order: Vec<_> = children
        .iter()
        .filter(|(_, child)| child.retained.as_ref().is_some_and(|view| view.closing.is_none()))
        .map(|(key, child)| (child.window_id, *key))
        .collect();
    order.sort_by_key(|(id, _)| id.0);

    // Reconcile retained Screens in stable WindowId order.
    for (window, key) in order {
        let child = children.get_mut(&key).unwrap();
        let view = child.retained.as_mut().unwrap();

        let Some(state) = domains.resolve_window_mut(window) else {
            continue;
        };

        with_attachment_text_scale(renderer, child.scale_factor, |renderer| {
            root.with_window_composition(window, tree, |root, tree| {
                // Signal callbacks may have enqueued local navigation. Reconcile
                // before this attachment's one retained Screen update.
                root.process_nav_queue_with_actions(tree, &mut view.router, state, renderer.text_engine_mut());
                root.rebuild_active_view(tree);

                let mount = tree
                    .node(root.root_node)
                    .and_then(|node| tree.concrete_mount(node.id))
                    .expect("live attachment host");
                let removed = tree.drain_pending_removals_for_host(&mount, false);

                if !removed.is_empty() {
                    for owner in &removed {
                        transitions.cancel_animation_owner(crate::core::animation::AnimationOwnerId::new(owner.0));
                    }

                    view.router.on_widgets_destroyed(&removed, state);

                    if state.focus_manager.focused().is_some_and(|owner| removed.contains(&owner)) {
                        let old_index = state.focus_manager.focused().and_then(|owner| state.focus_manager.focus_chain_index(owner));
                        view.router.clear_focus_with_text_engine(tree, state, Some(renderer.text_engine_mut()));
                        state.focus_manager.rebuild_focus_chain(tree, root.root_node);

                        if let Some(owner) = old_index
                            .and_then(|index| state.focus_manager.focus_chain_at(index))
                            .or_else(|| state.focus_manager.focus_chain_at(0))
                        {
                            view.router.request_focus_for_widget(tree, owner, state);
                        }
                    }
                }

                // Restore scope consistency after removed-owner cleanup.
                view.router.sync_focus_scopes(tree, &root.modal_mounted_nodes(), state);
                view.router
                    .ensure_focus_within_active_scope_with_text_engine(tree, state, Some(renderer.text_engine_mut()));
            });
        });

        apply_window_cursor(child.window.as_ref(), &mut view.router, false, EventRouter::relative_ingress_gate(state).is_some());
    }

    // Drain signal subscribers after all attachment rebuilds have reconciled removals.
    let removed = tree.drain_pending_node_removals();
    if !removed.is_empty() {
        root.context.signals.remove_subscribers(&removed);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn settle_retained_window_roles(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    domains: &mut InteractionDomains,
    renderer: &mut WgpuRenderer,
    fusion: &mut InputFusion,
) {
    let active = domains.active_window();
    let mut order: Vec<_> = children
        .iter()
        .filter(|(_, child)| child.retained.as_ref().is_some_and(|view| view.closing.is_none()))
        .map(|(key, child)| (child.window_id, *key))
        .collect();
    order.sort_by_key(|(id, _)| id.0);

    for (window, key) in order {
        let child = children.get_mut(&key).unwrap();
        let view = child.retained.as_mut().unwrap();

        let Some(state) = domains.resolve_window_mut(window) else {
            continue;
        };

        with_attachment_text_scale(renderer, child.scale_factor, |renderer| {
            root.with_window_composition(window, tree, |root, tree| {
                let frame_time = view.router.frame_time_ms();
                tree.process_composite_choice_work_in_root(&mut view.router, state, renderer.text_engine_mut(), frame_time, Some(root.root_node));

                root.observe_action_window(active);
                root.observe_action_route(tree, state);
                root.publish_action_exposures(tree);
                root.publish_menu_host(tree);

                if tree.has_pending_widget_availability_in_root(root.root_node) {
                    crate::core::widget_availability::apply_pending_widget_availability_in_root(
                        tree,
                        &mut view.router,
                        fusion,
                        state,
                        renderer.text_engine_mut(),
                        root.root_node,
                        active == Some(window),
                    );
                }
            });
        });
    }
}

/// The real common frame boundary. Timed Update/G1 and global Layout each run
/// once. Only preparation/paint continues separately for the qualified targets.
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare_window_frames(
    tree: &mut WidgetTree,
    topology: NodeId,
    targets: &mut [WindowFrameTarget<'_>],
    theme: &Theme,
    renderer: &mut WgpuRenderer,
    frame_time_ms: u64,
    frame_dt: f32,
    transition_layer: &mut TransitionLayer,
    transitions: &mut ActiveLayoutTransitions,
    domains: &mut InteractionDomains,
    fusion: &mut InputFusion,
    signals: &mut SignalStore,
    bindings: &mut CustomRenderPresentationBindings,
    transfers: FlatViewport3DFrameTransfer<'_>,
) -> Vec<SceneBuildContinuation> {
    assert!(targets.windows(2).all(|pair| pair[0].allocation.window.0 < pair[1].allocation.window.0), "INV-411-ALLOCATION-ORDER");

    // Settle target-local text handoffs and observed geometry before common Update.
    for target in targets.iter_mut() {
        let allocation = &target.allocation;
        renderer.text_engine_mut().set_scale(allocation.scale);
        tree.process_text_field_handoffs_in_root(renderer.text_engine_mut(), theme, Some(allocation.root));
        tree.observe_host_allocation(allocation.root, allocation.constraints, allocation.scale);

        if let Some(state) = domains.resolve_window_mut(allocation.window) {
            geometry_effect_checkpoint(tree, target.router, state, Some((&*transitions, &*transition_layer)), target.pending_focus_reveal);
        }
    }

    // Capture each target's appearance before Update can change its owners.
    let mut appearances: Vec<_> = targets
        .iter()
        .map(|target| {
            let allocation = &target.allocation;
            (allocation.root, FrameworkAppearanceSnapshot::capture_for_root(domains, allocation.window, tree, allocation.root), allocation.scale)
        })
        .collect();

    for (target, (_, appearance, _)) in targets.iter_mut().zip(&appearances) {
        publish_framework_appearance(tree, target.cache, appearance.as_ref());
    }

    let admitted_roots: Vec<_> = targets.iter().map(|target| target.allocation.root).collect();
    pre_layout_sync_scroll_to_lists_in_roots(tree, Some(&admitted_roots));

    // One Update guard covers all admitted allocations.
    {
        let _update = UpdateAuthorityGuard::enter();
        if let Err(error) = transitions.retire_stale_mounted(tree, topology, transition_layer) {
            tracing::debug!(?error, "HAL078 mounted retirement refused unqualified evidence");
        }

        pre_layout_update_widgets_for_allocations(tree, topology, frame_dt, transition_layer, theme, None, transfers, Some(transitions), 1.0, &appearances);

        // Refresh appearance and capture changes after the shared widget update.
        for (target, (_, appearance, _)) in targets.iter_mut().zip(&mut appearances) {
            let allocation = &target.allocation;
            if let Some(state) = domains.resolve_window_mut(allocation.window) {
                geometry_effect_checkpoint(tree, target.router, state, Some((&*transitions, &*transition_layer)), target.pending_focus_reveal);
            }

            *appearance = FrameworkAppearanceSnapshot::capture_for_root(domains, allocation.window, tree, allocation.root);

            for owner in target.router.take_geometry_capture_changes(tree) {
                if let (Some(snapshot), Some(node)) = (appearance.as_ref(), tree.find_by_id(owner)) {
                    if tree.is_descendant_or_same(node, allocation.root) {
                        if let Some(node) = tree.node_mut(node) {
                            if node.widget.absolute_drag_geometry_dependency().is_some() {
                                node.widget.settle_absolute_drag_geometry_appearance(snapshot.for_owner(owner));
                            }
                        }
                        tree.mark_paint_dirty(node);
                    }
                }
            }

            publish_framework_appearance(tree, target.cache, appearance.as_ref());

            // There is one existing inbox, consumed only by its actual host's
            // cache. A second target neither copies nor drains its requests.
            let owns_inbox = tree.presentation_inbox.as_ref().is_some_and(|inbox| {
                tree.find_by_id(inbox.configuration.owner)
                    .is_some_and(|node| tree.is_descendant_or_same(node, allocation.root))
            });

            if owns_inbox {
                let mut presentation = target.cache.presentation.take().unwrap_or_default();
                let active = tree.presentation_inbox.as_ref().is_some_and(|inbox| {
                    appearance.as_ref().is_some_and(|snapshot| {
                        let facts = snapshot.for_owner(inbox.configuration.owner);
                        facts.window_active && facts.interaction_domain_active
                    })
                });
                let captured = domains
                    .resolve_window_mut(allocation.window)
                    .is_some_and(|state| state.pointer_capture_manager.is_any_captured());

                presentation.update(
                    tree,
                    transition_layer,
                    transitions,
                    frame_time_ms,
                    active && !captured && !tree.has_blocking_overlay_in_root(allocation.root),
                );
                target.cache.presentation = Some(presentation);
            }
        }
    }

    #[cfg(debug_assertions)]
    crate::core::animation::debug_mark_layout_started();

    // One Layout guard resolves the admitted forest and its geometry-dependent requests.
    {
        let _layout = LayoutAuthorityGuard::enter();
        let allocations: Vec<_> = targets.iter().map(|target| target.allocation.clone()).collect();
        layout_window_topology(tree, topology, &allocations, theme, renderer, signals);
        tree.complete_geometry_allocation();

        tree.sync_linked_horizontal_scroll_projections_in_roots(Some(&admitted_roots));
        post_layout_populate_input_projections_in_roots(tree, Some(&admitted_roots));
        post_layout_resolve_scroll_anchors_in_roots(tree, Some(&admitted_roots));

        for target in targets.iter_mut() {
            let state = domains.state(domains.domain_for_window(target.allocation.window).expect("admitted reveal domain"));
            let context = target.strip_input_root.as_ref().map(|input_root| TabStripRevealContext {
                domains,
                window: target.allocation.window,
                input_root,
            });
            post_layout_reveal_requests(tree, target.allocation.root, target.pending_focus_reveal, target.pending_tab_strip_reveal.take(), state, context);
        }

        post_layout_sync_scroll_to_lists_in_roots(tree, Some(&admitted_roots));

        // Anchored surfaces settle against their own allocation scale.
        for allocation in &allocations {
            super::anchored_popover::settle_geometry(tree, allocation.root, allocation.scale);
        }
    }

    #[cfg(debug_assertions)]
    crate::core::animation::debug_mark_layout_ended();

    // Transition projection observes actual capture within the admitted roots.
    let captured: Vec<_> = targets
        .iter()
        .filter(|target| {
            domains
                .state(domains.domain_for_window(target.allocation.window).expect("admitted frame domain"))
                .is_some_and(|state| state.pointer_capture_manager.is_any_captured())
        })
        .map(|target| target.allocation.root)
        .collect();
    let presentation = targets.iter().find_map(|target| target.cache.presentation.as_deref());
    let interpolated =
        prepare_layout_transition_projection_scoped(tree, topology, transitions, transition_layer, false, presentation, &captured, Some(&admitted_roots));
    super::anchored_popover::qualify_interpolation(tree, &interpolated);

    // Select target continuations after the shared geometry work.
    let mut output = Vec::with_capacity(targets.len());
    for (target, (_, appearance, _)) in targets.iter_mut().zip(appearances) {
        let allocation = &target.allocation;

        // A deferred target must not suppress already-qualified peers.
        if allocation.target.is_none() || !target.content_ready {
            output.push(SceneBuildContinuation::Deferred(SceneBuildOutcome {
                scene:            None,
                visual_changed:   false,
                needs_next_frame: false,
                material_pending: false,
                plot_evidence:    Vec::new(),
            }));
            continue;
        }

        // Unsettled widget or anchored geometry requests the next ordinary frame.
        if tree.has_pending_widget_availability_in_root(allocation.root)
            || tree.node(allocation.root).is_some_and(|node| node.dirty_layout)
            || super::anchored_popover::pending_publication(tree, allocation.root)
        {
            output.push(SceneBuildContinuation::Deferred(SceneBuildOutcome {
                scene:            None,
                visual_changed:   false,
                needs_next_frame: true,
                material_pending: false,
                plot_evidence:    Vec::new(),
            }));
            continue;
        }

        let scoped_rects = interpolated
            .iter()
            .filter(|(owner, _)| tree.find_by_id(**owner).is_some_and(|node| tree.is_descendant_or_same(node, allocation.root)))
            .map(|(owner, rect)| (*owner, *rect))
            .collect();
        let state = domains
            .state(domains.domain_for_window(allocation.window).expect("admitted frame domain"))
            .expect("admitted frame domain state");
        let active_drag = state.drag_drop.session().map(RetainedDragState::capture);
        let focus = appearance.as_ref().and_then(FrameworkAppearanceSnapshot::active_focused_owner);
        let keyboard = appearance
            .as_ref()
            .map_or(KeyboardAuthorityMode::Navigation, FrameworkAppearanceSnapshot::keyboard_mode);

        // Lower only this target's qualified appearance and transition rectangles.
        renderer.text_engine_mut().set_scale(allocation.scale);
        output.push(finish_scene_preparation(
            tree,
            allocation.root,
            theme,
            transition_layer.timeline(),
            renderer.text_engine_mut(),
            frame_time_ms,
            allocation.scale,
            allocation.target,
            bindings,
            target.cache,
            appearance,
            focus,
            keyboard,
            active_drag,
            scoped_rects,
            // A prepared scene is not an output. If native acquisition was
            // occluded, the existing target wake must retry retained assembly
            // until that target really submits; a quiet submitted peer reuses.
            target.requires_output,
        ));
    }

    if let Some(primary) = targets.first().filter(|target| target.allocation.window == WindowId::PRIMARY) {
        renderer.text_engine_mut().set_scale(primary.allocation.scale);
    }

    // The global ingress capability is reconciled only after all domain work.
    let gate = domains
        .active_window()
        .and_then(|window| domains.domain_for_window(window))
        .and_then(|domain| domains.state(domain))
        .and_then(EventRouter::relative_ingress_gate);
    fusion.reconcile_relative_ingress(gate.as_ref());

    output
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn drain_native_window_input(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    primary_window: &winit::window::Window,
    primary_scale: f32,
    primary_viewport: RectF,
    primary_router: &mut EventRouter,
    primary_tooltip: &mut crate::model::tooltip::TooltipManager,
    primary_pointer: &mut Point,
    domains: &mut InteractionDomains,
    fusion: &mut InputFusion,
    renderer: &mut WgpuRenderer,
    transitions: &mut TransitionLayer,
    layout_transitions: &ActiveLayoutTransitions,
    fused: &mut Vec<SessionQualifiedInput>,
    default_cursor: &mut bool,
    #[cfg(any(target_os = "ios", test))] deferred: &mut VecDeque<DeferredAppInput>,
    geometry_pending: bool,
    #[cfg(target_os = "ios")] ios_choice: &mut crate::platform::native_choice_ios::NativeChoiceHost,
    #[cfg(all(target_os = "macos", debug_assertions))] recorder: Option<&crate::platform::relative_pointer_macos_conformance::EngineRecorder>,
) {
    loop {
        let mut pending = std::mem::take(fused).into_iter().peekable();
        let mut blocked = HashSet::new();

        // Route contiguous prefixes without regrouping later inputs by window.
        while let Some(first) = pending.next() {
            let window = first.event().window_id();
            let mut group = vec![first];
            while pending.peek().is_some_and(|input| input.event().window_id() == window) {
                group.push(pending.next().expect("peeked input"));
            }

            let window_pending = if window == WindowId::PRIMARY {
                geometry_pending || root.context.window_views.has_native_metrics(window)
            } else {
                children
                    .values()
                    .find(|child| child.window_id == window)
                    .and_then(|child| child.retained.as_ref())
                    .is_some_and(|view| view.geometry_pending)
                    || root.context.window_views.has_native_metrics(window)
            };

            if window_pending || blocked.contains(&window) {
                let state = domains.domain_for_window(window).and_then(|domain| domains.state(domain));
                group = take_native_geometry_ready_input(group, fused, state);
            }

            if group.is_empty() {
                fused.append(&mut group);
                continue;
            }

            // Borrow this destination's composition and input owners for delivery.
            let status = with_native_window_input(
                root,
                tree,
                children,
                primary_window,
                primary_scale,
                primary_viewport,
                primary_router,
                primary_tooltip,
                primary_pointer,
                domains,
                fusion,
                renderer,
                transitions,
                layout_transitions,
                window,
                window_pending,
                |delivery, cursor, _| delivery.drain_ready(&mut group, cursor),
                default_cursor,
                #[cfg(target_os = "ios")]
                ios_choice,
                #[cfg(all(target_os = "macos", debug_assertions))]
                recorder,
            )
            .unwrap_or_else(|| {
                for input in group.drain(..) {
                    input.finish_delivery(false);
                }
                AppInputDrain::Drained
            });

            // Preserve a blocked suffix; a pending global scale change ends this drain.
            if status != AppInputDrain::Drained {
                fused.append(&mut group);

                if root.context.ui_scale.pending().is_some() {
                    fused.extend(pending);
                    break;
                }

                blocked.insert(window);
            }
        }

        #[cfg(not(any(target_os = "ios", test)))]
        break;

        #[cfg(any(target_os = "ios", test))]
        {
            // The global deferred queue is FIFO. Every qualified raw prefix
            // settles through the ordinary window owner before its typed reply.
            if geometry_pending || root.context.ui_scale.pending().is_some() || !fused.is_empty() {
                break;
            }

            if matches!(deferred.front(), Some(DeferredAppInput::Raw(_) | DeferredAppInput::NativeRaw(_))) {
                fuse_deferred_raw_prefix(deferred, fused, fusion, tree, domains, primary_scale);
                fusion.flush_with_gesture_sessions(fused);
                continue;
            }

            // The typed reply retains its lease's window after the raw prefix settles.
            let target = match deferred.front() {
                Some(DeferredAppInput::HostChoice(reply)) => reply.lease.press.window,
                _ => break,
            };

            let consumed = with_native_window_input(
                root,
                tree,
                children,
                primary_window,
                primary_scale,
                primary_viewport,
                primary_router,
                primary_tooltip,
                primary_pointer,
                domains,
                fusion,
                renderer,
                transitions,
                layout_transitions,
                target,
                geometry_pending,
                |delivery, _, pending| delivery.settle_native_host_choice(deferred, pending),
                default_cursor,
                #[cfg(target_os = "ios")]
                ios_choice,
                #[cfg(all(target_os = "macos", debug_assertions))]
                recorder,
            );

            match consumed {
                Some(true) => {}
                Some(false) => break,
                None => {
                    // Its concrete native composition has retired. Do not send
                    // this lease to a live peer's router or input root.
                    deferred.pop_front();
                }
            }
        }
    }

    renderer.text_engine_mut().set_scale(primary_scale);
}

/// Keep ordinary input in its original deferred order while delivering the
/// exact active direct owner and forced focus terminal through the same router.
pub(super) fn take_native_geometry_ready_input(
    group: Vec<SessionQualifiedInput>,
    deferred: &mut Vec<SessionQualifiedInput>,
    state: Option<&crate::core::event::InteractionDomainState>,
) -> Vec<SessionQualifiedInput> {
    let mut ready = Vec::new();
    for input in group {
        if state.is_some_and(|state| native_input_bypasses_geometry(&input, state)) {
            ready.push(input);
        } else {
            deferred.push(input);
        }
    }

    ready
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn with_native_window_input<R>(
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    children: &mut HashMap<winit::window::WindowId, RuntimeChildWindow>,
    primary_window: &winit::window::Window,
    primary_scale: f32,
    primary_viewport: RectF,
    primary_router: &mut EventRouter,
    primary_tooltip: &mut crate::model::tooltip::TooltipManager,
    primary_pointer: &mut Point,
    domains: &mut InteractionDomains,
    fusion: &mut InputFusion,
    renderer: &mut WgpuRenderer,
    transitions: &mut TransitionLayer,
    layout_transitions: &ActiveLayoutTransitions,
    target: WindowId,
    geometry_pending: bool,
    body: impl FnOnce(&mut AppInputDelivery<'_>, &mut bool, bool) -> R,
    default_cursor: &mut bool,
    #[cfg(target_os = "ios")] ios_choice: &mut crate::platform::native_choice_ios::NativeChoiceHost,
    #[cfg(all(target_os = "macos", debug_assertions))] recorder: Option<&crate::platform::relative_pointer_macos_conformance::EngineRecorder>,
) -> Option<R> {
    #[cfg(test)]
    let mut browser = AppBrowserEditor::default();

    if target == WindowId::PRIMARY {
        renderer.text_engine_mut().set_scale(primary_scale);
        let mut delivery = AppInputDelivery {
            app_root: root,
            widget_tree: tree,
            event_router: primary_router,
            interaction_domains: domains,
            input_fusion: fusion,
            text_engine: renderer.text_engine_mut(),
            transition_layer: transitions,
            active_layout_transitions: layout_transitions,
            tooltip_manager: primary_tooltip,
            last_pointer_pos: primary_pointer,
            window: Some(primary_window),
            viewport: primary_viewport,
            #[cfg(test)]
            browser: &mut browser,
            #[cfg(target_os = "ios")]
            ios_choice,
            #[cfg(all(target_os = "macos", debug_assertions))]
            engine_conformance: recorder,
        };

        Some(body(&mut delivery, default_cursor, geometry_pending))
    } else {
        let child = children.values_mut().find(|child| child.window_id == target)?;
        let view = child.retained.as_mut().filter(|view| view.closing.is_none())?;

        renderer.text_engine_mut().set_scale(child.scale_factor);
        let viewport = RectF::new(0.0, 0.0, child.physical_size.width as f32 / child.scale_factor, child.physical_size.height as f32 / child.scale_factor);
        let mut cursor = false;
        let pending = geometry_pending || view.geometry_pending;

        // The secondary keeps its own router, pointer, viewport and text scale.
        root.with_window_composition(target, tree, |root, tree| {
            let mut delivery = AppInputDelivery {
                app_root: root,
                widget_tree: tree,
                event_router: &mut view.router,
                interaction_domains: domains,
                input_fusion: fusion,
                text_engine: renderer.text_engine_mut(),
                transition_layer: transitions,
                active_layout_transitions: layout_transitions,
                tooltip_manager: &mut view.tooltip,
                last_pointer_pos: &mut child.last_cursor_pos,
                window: Some(&child.window),
                viewport,
                #[cfg(test)]
                browser: &mut browser,
                #[cfg(target_os = "ios")]
                ios_choice,
                #[cfg(all(target_os = "macos", debug_assertions))]
                engine_conformance: None,
            };

            body(&mut delivery, &mut cursor, pending)
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn retained_redraw_is_live(root: &AppRoot, tree: &WidgetTree, domains: &InteractionDomains, window: WindowId, view: &NativeWindowView) -> bool {
    // INV-411-REDRAW-ORIGIN: readiness and native visibility are not attachment identity.
    if view.closing.is_some() || !view.acquired_target {
        return false;
    }

    let (Some(composition), Some(host), Some(domain)) = (root.window_compositions.get(&window.0), view.acquired_host, view.acquired_domain) else {
        return false;
    };

    composition.domain == domain
        && domains.domain_for_window(window) == Some(domain)
        && root.context.window_views.lifecycle.borrow().is_window_alive(window)
        && tree.node(host).is_some_and(|node| tree.concrete_mount(node.id).as_ref() == Some(&composition.host))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn refresh_retained_native_metrics(
    child: &mut RuntimeChildWindow,
    root: &mut AppRoot,
    _renderer: &mut WgpuRenderer,
    _compositor: &mut crate::compositor::Compositor,
) -> bool {
    // INV-411-REDRAW-CURRENT: retain the existing deferred native-metrics publication owner.
    let observed = NativeTargetMetrics::observe(&child.window);

    if observed.density == child.platform_density && observed.size == child.physical_size {
        return false;
    }

    root.context.window_views.observe_native_metrics(child.window_id, observed.size, observed.density);
    child.retained.as_mut().expect("retained metrics owner").geometry_pending = true;

    true
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub(super) fn receive_retained_window_event(
    child: &mut RuntimeChildWindow,
    event: &winit::event::WindowEvent,
    native_source: Option<crate::core::event::native_geometry::NativePointerSample>,
    root: &mut AppRoot,
    tree: &mut WidgetTree,
    domains: &mut InteractionDomains,
    fusion: &mut InputFusion,
    _renderer: &mut WgpuRenderer,
    _compositor: &mut crate::compositor::Compositor,
    fused: &mut Vec<SessionQualifiedInput>,
) {
    use winit::event::WindowEvent;

    let Some(view) = child.retained.as_mut() else {
        return;
    };

    // Closing retains cleanup owners but admits no new event delivery.
    if view.closing.is_some() {
        return;
    }

    // A native close queues application policy; it does not destroy the subtree.
    if matches!(event, WindowEvent::CloseRequested) {
        if root.context.window_views.closes.insert(child.window_id) {
            root.context.wake_window_work();
        }

        return;
    }

    // Unexpected native destruction enters the same staged owner retirement.
    if matches!(event, WindowEvent::Destroyed) {
        begin_window_retirement(
            &mut root.context,
            child.window_id,
            view,
            Some(WindowViewFailure {
                kind:    WindowViewFailureKind::Teardown,
                message: "native window destroyed before retained retirement".into(),
            }),
        );

        return;
    }

    // Reconcile this window's modifier, physical-key and focus observations
    // before native events are converted into qualified input.
    if let WindowEvent::ModifiersChanged(mods) = event {
        view.modifiers = crate::platform::window::convert_modifiers(&mods.state());
        view.modifier_keys.observe_snapshot(view.modifiers);
    }

    if let WindowEvent::KeyboardInput { event, .. } = event {
        view.modifiers = view
            .modifier_keys
            .update_key(crate::platform::window::convert_physical_key(event.physical_key), event.state == winit::event::ElementState::Pressed);
    }

    if matches!(event, WindowEvent::Focused(false)) {
        view.modifier_keys.clear();
        view.modifiers = Modifiers::default();
    }

    if let WindowEvent::Focused(focused) = event {
        view.os_focused = *focused;
    }

    // Preserve the preceding physical sample for deferred native-geometry provenance.
    let previous_physical_cursor = child.physical_cursor_pos;
    if let WindowEvent::CursorMoved { position, .. } = event {
        child.physical_cursor_pos = Some((position.x, position.y));
    }

    // Native metrics keep their existing deferred admission owner.
    if matches!(event, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
        let observed = NativeTargetMetrics::observe(&child.window);
        root.context
            .window_views
            .observe_native_metrics(child.window_id, observed.size, observed.density);
        view.geometry_pending |= observed.size != child.physical_size || observed.density != child.platform_density;
        tracing::debug!(target: "halcyon::native_geometry", window = child.window_id.0, notification = ?event, ?observed, "native target notification");
    }

    // The domain router also observes move notifications in its native basis.
    if matches!(event, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Moved(_)) {
        if let Some(state) = domains.resolve_window_mut(child.window_id) {
            view.router.observe_native_geometry_basis(tree, state, &child.window);
        }
    }

    // Keep native lifecycle and geometry events available while content startup is pending.
    if !view.startup_complete
        && !matches!(
            event,
            WindowEvent::Focused(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Moved(_)
                | WindowEvent::Occluded(_)
                | WindowEvent::RedrawRequested
                | WindowEvent::ThemeChanged(_)
        )
    {
        return;
    }

    // Convert under this window's admitted scale and input domain.
    let domain_id = view.acquired_domain.expect("mounted native domain");
    for converted in crate::platform::window::convert_window_event_at(
        event,
        child.window_id,
        child.scale_factor,
        (child.last_cursor_pos.x, child.last_cursor_pos.y),
        view.modifiers,
        Instant::now(),
    ) {
        if let crate::platform::window::HalcyonEvent::RawInput(mut raw) = converted {
            // Preserve the observed key reservation before geometry deferral.
            if let RawInputEvent::Key {
                key_code,
                modifiers,
                state,
                repeat,
                reservation,
                ..
            } = &mut raw
            {
                if let Some(observed) =
                    crate::core::event::KeyboardKeyReservation::from_observed_key(*key_code, *modifiers, *state == crate::core::event::KeyState::Down, *repeat)
                {
                    *reservation = Some(observed);
                }
            }

            // Preserve FIFO deferral while the existing direct-owner bypass stays available.
            if (view.geometry_pending || !view.deferred_input.is_empty())
                && !matches!(&raw, RawInputEvent::FocusChanged { .. } | RawInputEvent::Resize { .. } | RawInputEvent::ScaleFactorChanged { .. })
                && !domains.state(domain_id).is_some_and(|state| native_raw_bypasses_geometry(&raw, state))
            {
                view.deferred_input
                    .push_back(DeferredAppInput::native(raw, native_source.clone(), event, previous_physical_cursor, view.modifiers));
                continue;
            }

            // Fuse through this attachment's domain with the original native sample.
            if let Some(state) = domains.state_mut(domain_id) {
                let gate = EventRouter::relative_ingress_gate(state);
                fusion.process_raw_with_native_geometry(raw, domain_id, &mut state.gesture_registry, tree, gate.as_ref(), native_source.clone(), fused);
            }
        }
    }

    if let Some((x, y)) = child.physical_cursor_pos {
        child.last_cursor_pos = crate::utils::coords::physical_xy_to_logical_point(x, y, child.scale_factor.into());
    }
}
