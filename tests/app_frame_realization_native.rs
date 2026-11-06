//! Native public-API proofs: --run-native, --run-ui-scale-native, --run-startup-native,
//! --run-flat-viewport3d-transfer-native, or --run-pbr-object-reveal-native
//! or --run-r027-mrt4-native [--samples-one] (PBR modes require test-harness).
//! --run-idle-wake-native requires test-harness and observes a wake-only N4->N1 update.
//! Each mode uses canonical App::run.
//! The normal test suite builds it without opening OS windows.

use halcyon::compositor::SurfaceId;
use halcyon::core::app::{
    App, AppConfig, Screen, ScreenContext, ScreenFrameContext, UiWakeError, UiWakeHandle,
};
use halcyon::core::frame_realization::{
    AppFrameAttemptId, AppFrameCompileOutcome, AppFrameObserver, AppFrameRealization,
};
use halcyon::core::layout::{Constraints, LayoutResult};
use halcyon::core::math::{RectF, Size};
use halcyon::core::paint::Color;
use halcyon::core::widget::{LayoutContext, PaintContext, Widget, WidgetDowncast};
use halcyon::core::widget_tree::NodeId;
use halcyon::renderer::PhysicalRect;
use halcyon::renderer::custom_render_pass::CustomRenderPass;
use halcyon::renderer::wgpu_renderer::GpuResources;
use halcyon::renderer::{
    CustomRenderActivity, CustomRenderAdmission, CustomRenderParticipant,
    CustomRenderPreparationOutcome, CustomRenderTargetMetrics, TextRealizationFailureReason,
    TextRealizationOutcome,
};
use halcyon::utils::id::WidgetInternalId;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(feature = "test-harness")]
#[path = "../examples/pbr_loading_presence.rs"]
mod loading_presence_example;

#[cfg(feature = "test-harness")]
#[path = "../examples/pbr_selection_outline.rs"]
mod selection_outline_example;

const PROBE_TITLE: &str = "Frame realization public API proof";

#[derive(Default)]
struct ProbeState {
    requested: u8,
    prepared: Option<(AppFrameAttemptId, SurfaceId, u8)>,
    done: bool,
    ui_waker: Option<UiWakeHandle>,
    wake_worker: Option<std::thread::JoinHandle<Result<(), UiWakeError>>>,
}

struct ProbeWidget {
    id: WidgetInternalId,
    state: Arc<Mutex<ProbeState>>,
    gpu: Option<GpuResources>,
    admission: Option<CustomRenderAdmission>,
    pass: Option<CustomRenderPass>,
    published: Option<u8>,
}

impl ProbeWidget {
    fn new(state: Arc<Mutex<ProbeState>>, gpu: Option<GpuResources>) -> Self {
        let admission = gpu.as_ref().map(CustomRenderAdmission::from_gpu_resources);
        Self {
            id: WidgetInternalId::new(),
            state,
            gpu,
            admission,
            pass: None,
            published: None,
        }
    }
}

impl Drop for ProbeWidget {
    fn drop(&mut self) {
        if let Some(pass) = self.pass.take() {
            pass.destroy_deferred().expect("retire probe front");
        }
    }
}

impl WidgetDowncast for ProbeWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ProbeWidget {
    fn layout(
        &mut self,
        _: &mut LayoutContext,
        constraints: Constraints,
        _: &[NodeId],
    ) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.push_rect(rect, Color::BLACK, 0, None);
        cx.scene.push_target_bound_image(
            rect,
            self.admission.as_ref().unwrap().presentation_id(),
            RectF::new(0.0, 0.0, 1.0, 1.0),
            Color::WHITE,
            1,
            None,
        );
        let text = if self.state.lock().unwrap().requested == 1 {
            "A\u{10ffff}"
        } else {
            "A A"
        };
        let run = cx.text_engine.shape(text, 18.0);
        cx.text_engine
            .draw(&run, rect.x + 8.0, rect.y + 8.0, Color::WHITE, 2, cx.scene);
    }

    fn needs_update(&self) -> bool {
        !self.state.lock().unwrap().done
    }
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn custom_render_admission(&self) -> Option<&CustomRenderAdmission> {
        self.admission.as_ref()
    }
    fn custom_render_participant_mut(&mut self) -> Option<&mut dyn CustomRenderParticipant> {
        Some(self)
    }
}

impl CustomRenderParticipant for ProbeWidget {
    fn prepare_custom_render(
        &mut self,
        metrics: &CustomRenderTargetMetrics,
    ) -> CustomRenderPreparationOutcome {
        let mut state = self.state.lock().unwrap();
        let attempt = metrics
            .app_frame_attempt
            .expect("canonical App attempt before preparation");
        state.prepared = Some((attempt, metrics.surface_id, state.requested));
        let CustomRenderActivity::Active {
            physical_render_extent,
            ..
        } = metrics.activity
        else {
            return CustomRenderPreparationOutcome::default();
        };
        let rect = PhysicalRect {
            x: 0,
            y: 0,
            width: physical_render_extent.width,
            height: physical_render_extent.height,
        };
        if self.pass.is_none() {
            self.pass = Some(
                CustomRenderPass::new(self.id.raw(), self.gpu.as_ref().unwrap().clone(), rect)
                    .unwrap(),
            );
        }
        let pass = self.pass.as_mut().unwrap();
        let resized = pass.physical_rect() != rect;
        if resized {
            pass.resize(rect).unwrap();
        }
        let changed = resized || self.published != Some(state.requested);
        if changed {
            let mut frame = pass
                .begin_frame(Some("app-frame-realization-native"))
                .unwrap();
            {
                let (encoder, view) = frame.encoder_and_view();
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("generic candidate"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color {
                                r: 0.1,
                                g: 0.2,
                                b: 0.3,
                                a: 1.0,
                            }),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
            }
            pass.submit_and_swap(frame).unwrap();
            self.published = Some(state.requested);
        }
        CustomRenderPreparationOutcome::with_presentation_binding(
            changed,
            self.admission
                .as_ref()
                .unwrap()
                .presentation_binding(pass.texture_id()),
        )
    }
}

struct ProbeScreen {
    state: Arc<Mutex<ProbeState>>,
    observer: AppFrameObserver,
    stub: ProbeWidget,
    node: Option<NodeId>,
    stage: u8,
    first: Option<Arc<AppFrameRealization>>,
    started: Instant,
    scale_proof: bool,
    #[cfg(windows)]
    inactive: Option<(AppFrameAttemptId, u64)>,
}

impl Screen for ProbeScreen {
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
        let waker = cx.app.ui_waker().expect("native Screen sees its App proxy");
        let worker_waker = waker.clone();
        let worker = std::thread::spawn(move || {
            // Only the public send-only handle crosses the CPU boundary.
            for _ in 0..4 {
                worker_waker.wake()?;
            }
            Ok(())
        });
        {
            let mut state = self.state.lock().unwrap();
            state.ui_waker = Some(waker);
            state.wake_worker = Some(worker);
        }
        assert!(
            cx.app
                .frame_realization_observer()
                .unwrap()
                .latest()
                .is_none()
        );
        cx.request_child_window("Frame receipt second surface", 160, 100, "");
    }

    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let widget = ProbeWidget::new(
            self.state.clone(),
            Some(cx.app.gpu_resources().unwrap().clone()),
        );
        self.node = Some(cx.mount_child(Box::new(widget)));
        &mut self.stub
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        assert!(
            self.started.elapsed() < Duration::from_secs(20),
            "native frame receipt proof timed out"
        );
        if !self
            .state
            .lock()
            .unwrap()
            .wake_worker
            .as_ref()
            .expect("one native send worker")
            .is_finished()
        {
            return;
        }
        let Some(receipt) = cx.app.frame_realization_observer().unwrap().latest() else {
            return;
        };
        assert!(Arc::ptr_eq(&receipt, &self.observer.latest().unwrap()));
        if receipt.compile_outcome() != &AppFrameCompileOutcome::Compiled
            || receipt.surfaces().len() != 2
        {
            return;
        }
        let mut state = self.state.lock().unwrap();
        let (attempt, primary, candidate) = state.prepared.expect("preparation evidence");
        let main = receipt.surface(primary).unwrap();
        let secondary = receipt
            .surfaces()
            .iter()
            .find(|surface| surface.surface_id() != primary)
            .unwrap();
        assert!(
            secondary
                .text_realization()
                .unwrap()
                .outcome()
                .is_complete()
        );
        assert!(
            secondary.output_produced() && secondary.submitted() && secondary.presented_called()
        );
        #[cfg(windows)]
        if self.scale_proof && self.stage == 3 {
            use halcyon::core::app::UiScaleTargetOutput;
            let primary_status = cx.app.ui_scale_status(Some(primary));
            let target = primary_status.target.unwrap();
            if target.output != UiScaleTargetOutput::Inactive {
                return;
            }
            let effective = target.effective.unwrap();
            assert!(effective.physical_size.0 == 0 || effective.physical_size.1 == 0);
            assert_eq!(primary_status.admitted.get(), 1.6);
            assert_eq!(primary_status.admitted_revision, 1);
            assert_eq!(effective.admitted_revision, 1);
            assert_eq!(
                effective.effective_scale_factor,
                effective.platform_density * 1.6
            );
            assert!(main.text_realization().is_none());
            assert!(!main.output_produced() && !main.submitted() && !main.presented_called());
            assert!(receipt.attempt_id().sequence() > attempt.sequence());
            let child = cx.app.ui_scale_status(Some(secondary.surface_id()));
            let child_target = child.target.unwrap();
            let child_metrics = child_target.effective.unwrap();
            assert_eq!(child.admitted.get(), 1.6);
            assert_eq!(child.admitted_revision, 1);
            assert_eq!(child_metrics.admitted_revision, 1);
            assert_eq!(
                child_metrics.effective_scale_factor,
                child_metrics.platform_density * 1.6
            );
            assert!(child_metrics.physical_size.0 > 0 && child_metrics.physical_size.1 > 0);
            assert_eq!(child_target.output, UiScaleTargetOutput::Submitted);
            let first = self.first.as_ref().unwrap();
            assert_eq!(
                receipt
                    .surfaces()
                    .iter()
                    .map(|surface| surface.surface_id())
                    .collect::<Vec<_>>(),
                first
                    .surfaces()
                    .iter()
                    .map(|surface| surface.surface_id())
                    .collect::<Vec<_>>(),
            );
            println!(
                "ui_scale_native: inactive attempt={} primary={primary:?} P={:?} metrics_revision={} secondary={:?} P={:?} primary_output=false secondary_submitted=true S=1.6 revision=1",
                receipt.attempt_id().sequence(),
                effective.physical_size,
                effective.metrics_revision,
                secondary.surface_id(),
                child_metrics.physical_size,
            );
            self.inactive = Some((receipt.attempt_id(), effective.metrics_revision));
            self.stage = 4;
            state.requested = self.stage;
            cx.tree
                .as_deref_mut()
                .unwrap()
                .mark_paint_dirty(self.node.unwrap());
            drop(state);
            startup_native_proof::set_primary_minimized(PROBE_TITLE, false);
            return;
        }
        #[cfg(windows)]
        if self.scale_proof && self.stage == 4 {
            let target = cx.app.ui_scale_status(Some(primary)).target.unwrap();
            let effective = target.effective.unwrap();
            if effective.physical_size.0 == 0 || effective.physical_size.1 == 0 || !main.submitted()
            {
                return;
            }
            let (inactive_attempt, inactive_metrics) = self.inactive.unwrap();
            assert!(receipt.attempt_id().sequence() > inactive_attempt.sequence());
            assert!(effective.metrics_revision > inactive_metrics);
            assert_eq!(
                self.first.as_ref().unwrap().surfaces()[0].surface_id(),
                primary
            );
            println!(
                "ui_scale_native: restored attempt={} primary={primary:?} P={:?} metrics_revision={} primary_submitted=true secondary_submitted=true",
                receipt.attempt_id().sequence(),
                effective.physical_size,
                effective.metrics_revision,
            );
        }
        assert_eq!(receipt.attempt_id(), attempt);
        assert_eq!(candidate, self.stage);
        if self.scale_proof {
            let expected = if self.stage == 0 { 1.25 } else { 1.6 };
            for surface in [primary, secondary.surface_id()] {
                let status = cx.app.ui_scale_status(Some(surface));
                assert_eq!(status.admitted.get(), expected);
                assert_eq!(status.admitted_revision, u64::from(self.stage > 0));
                let effective = status.target.unwrap().effective.unwrap();
                assert_eq!(effective.admitted_revision, status.admitted_revision);
                assert_eq!(
                    effective.effective_scale_factor,
                    effective.platform_density * expected
                );
                assert!(effective.physical_size.0 > 0 && effective.physical_size.1 > 0);
                println!(
                    "ui_scale_native: stage={} surface={surface:?} D={} P={:?} S={} E={} revision={}",
                    self.stage,
                    effective.platform_density,
                    effective.physical_size,
                    expected,
                    effective.effective_scale_factor,
                    effective.admitted_revision
                );
            }
            if self.stage == 0 {
                let next = halcyon::core::app::UiScale::try_from(1.6).unwrap();
                assert!(matches!(
                    cx.app.request_ui_scale(next),
                    Ok(halcyon::core::app::UiScaleReceipt::Queued { .. })
                ));
                assert_eq!(cx.app.ui_scale_status(None).admitted.get(), 1.25);
            }
        }
        if self.stage == 1 {
            assert!(matches!(main.text_realization().unwrap().outcome(),
                TextRealizationOutcome::Unavailable(failure) if failure.reason == TextRealizationFailureReason::MissingGlyph));
            assert!(!main.output_produced() && !main.submitted() && !main.presented_called());
        } else {
            assert!(main.text_realization().unwrap().outcome().is_complete());
            assert!(main.output_produced() && main.submitted() && main.presented_called());
        }
        if let Some(first) = &self.first {
            assert_ne!(first.attempt_id(), receipt.attempt_id());
            assert!(first.attempt_id().sequence() < receipt.attempt_id().sequence());
            assert!(first.surface(primary).unwrap().submitted());
        } else {
            self.first = Some(receipt.clone());
        }
        println!(
            "app_frame_realization_native: candidate={} attempt={} surfaces=2 primary_output={} secondary_output=true",
            candidate,
            attempt.sequence(),
            main.output_produced()
        );
        #[cfg(windows)]
        if self.scale_proof && self.stage == 2 {
            self.stage = 3;
            drop(state);
            startup_native_proof::set_primary_minimized(PROBE_TITLE, true);
            return;
        }
        if self.stage >= 2 {
            state.done = true;
            cx.request_exit();
        } else {
            self.stage += 1;
            state.requested = self.stage;
            cx.tree
                .as_deref_mut()
                .unwrap()
                .mark_paint_dirty(self.node.unwrap());
        }
    }
}

#[cfg(windows)]
mod startup_native_proof {
    use super::*;
    use halcyon::renderer::image_binding::{
        ImageBinding, ImageBindingIdentity, ImageBindingRequest,
    };
    use std::ffi::c_void;

    const IMAGE: u64 = 263_361_990;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> *mut c_void;
        fn ShowWindow(window: *mut c_void, command: i32) -> i32;
        fn IsIconic(window: *mut c_void) -> i32;
        fn IsWindowVisible(window: *mut c_void) -> i32;
        fn GetClientRect(window: *mut c_void, rect: *mut ClientRect) -> i32;
        fn GetDC(window: *mut c_void) -> *mut c_void;
        fn ReleaseDC(window: *mut c_void, dc: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetPixel(dc: *mut c_void, x: i32, y: i32) -> u32;
    }

    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmFlush() -> i32;
    }

    #[repr(C)]
    #[derive(Default)]
    struct ClientRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    fn primary_window(title: &str) -> *mut c_void {
        let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let window = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        assert!(!window.is_null(), "startup proof primary HWND must exist");
        window
    }

    fn primary_window_visible(title: &str) -> bool {
        let window = primary_window(title);
        unsafe { IsWindowVisible(window) != 0 }
    }

    pub(super) fn set_primary_minimized(title: &str, minimized: bool) {
        const SW_MINIMIZE: i32 = 6;
        const SW_RESTORE: i32 = 9;
        let window = primary_window(title);
        unsafe {
            ShowWindow(window, if minimized { SW_MINIMIZE } else { SW_RESTORE });
        }
        assert_eq!(unsafe { IsIconic(window) != 0 }, minimized);
    }

    fn assert_first_visible_pixels(title: &str) {
        let window = primary_window(title);
        assert!(unsafe { IsWindowVisible(window) != 0 });
        assert!(unsafe { DwmFlush() } >= 0, "DWM composition flush failed");
        let mut rect = ClientRect::default();
        assert!(unsafe { GetClientRect(window, &mut rect) } != 0);
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        assert!(width >= 4 && height >= 4);
        let dc = unsafe { GetDC(window) };
        assert!(!dc.is_null(), "startup proof primary client DC unavailable");
        let positions = [
            (rect.left + width / 4, rect.top + height / 4),
            (rect.left + 3 * width / 4, rect.top + height / 4),
            (rect.left + width / 4, rect.top + 3 * height / 4),
            (rect.left + 3 * width / 4, rect.top + 3 * height / 4),
        ];
        let samples = positions.map(|(x, y)| unsafe { GetPixel(dc, x, y) });
        assert!(unsafe { ReleaseDC(window, dc) } != 0);
        let colors = samples.map(|sample| {
            assert_ne!(
                sample,
                u32::MAX,
                "primary client GDI pixel observation unavailable"
            );
            [
                (sample & 0xff) as u8,
                ((sample >> 8) & 0xff) as u8,
                ((sample >> 16) & 0xff) as u8,
            ]
        });
        println!("app_frame_realization_startup_native: first_visible_client_rgb={colors:?}");
        let expected = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0]];
        for (index, (actual, expected)) in colors.into_iter().zip(expected).enumerate() {
            assert!(
                actual
                    .into_iter()
                    .zip(expected)
                    .all(|(channel, expected)| channel.abs_diff(expected) <= 24),
                "first visible primary client sample {index} was {actual:?}, expected near {expected:?}; GDI alone cannot distinguish flip-model observation failure from incorrect visible pixels",
            );
        }
    }

    #[derive(Default)]
    struct StartupState {
        binding: Option<ImageBinding>,
        painted_binding: Option<ImageBindingIdentity>,
        entered_hidden: bool,
        pending_flushes: usize,
        done: bool,
    }

    struct ImageProbe {
        id: WidgetInternalId,
        state: Arc<Mutex<StartupState>>,
    }

    impl ImageProbe {
        fn new(state: Arc<Mutex<StartupState>>) -> Self {
            Self {
                id: WidgetInternalId::new(),
                state,
            }
        }
    }

    impl WidgetDowncast for ImageProbe {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for ImageProbe {
        fn layout(
            &mut self,
            _: &mut LayoutContext,
            constraints: Constraints,
            _: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
        }

        fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
            cx.scene.push_rect(rect, Color::BLACK, 0, None);
            let mut state = self.state.lock().unwrap();
            if let Some(binding) = state.binding.as_ref() {
                binding
                    .availability()
                    .expect("startup image remains admitted");
                cx.scene.push_admitted_image(
                    rect,
                    binding,
                    RectF::new(0.0, 0.0, 1.0, 1.0),
                    Color::WHITE,
                    1,
                    None,
                );
                state.painted_binding = Some(binding.identity());
            }
        }

        fn needs_update(&self) -> bool {
            !self.state.lock().unwrap().done
        }

        fn id(&self) -> WidgetInternalId {
            self.id
        }
    }

    struct StartupScreen {
        title: String,
        state: Arc<Mutex<StartupState>>,
        observer: AppFrameObserver,
        request: Option<ImageBindingRequest>,
        node: Option<NodeId>,
        stub: ImageProbe,
        fullscreen: bool,
    }

    impl Screen for StartupScreen {
        fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
            assert!(
                !primary_window_visible(&self.title),
                "on_enter must run hidden"
            );
            assert!(self.observer.latest().is_none());
            self.state.lock().unwrap().entered_hidden = true;
            self.request = Some(
                cx.app
                    .gpu_resources()
                    .expect("startup probe GPU resources")
                    .queue_image_rgba8_srgb(
                        IMAGE,
                        2,
                        2,
                        vec![
                            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255,
                        ],
                    )
                    .expect("queue startup image pixels"),
            );
        }

        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            self.node = Some(cx.mount_child(Box::new(ImageProbe::new(self.state.clone()))));
            &mut self.stub
        }

        fn take_rebuild_flag(&mut self) -> bool {
            false
        }

        fn startup_ready(&self) -> Result<bool, String> {
            let state = self.state.lock().unwrap();
            match &state.binding {
                Some(binding) => binding
                    .availability()
                    .map(|()| true)
                    .map_err(|failure| format!("startup image unavailable: {failure:?}")),
                None => Ok(false),
            }
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            let mut state = self.state.lock().unwrap();
            if state.done {
                return;
            }
            if state.binding.is_none() {
                assert!(
                    !primary_window_visible(&self.title),
                    "primary window became visible before ordinary image admission settled"
                );
                match self
                    .request
                    .as_ref()
                    .expect("on_enter queued startup image")
                    .try_resolve()
                    .expect("startup image admission failed")
                {
                    None => {
                        state.pending_flushes += 1;
                        return;
                    }
                    Some(binding) => {
                        assert!(
                            state.pending_flushes > 0,
                            "ordinary pending frame must precede admission"
                        );
                        assert_eq!(binding.identity().texture_id(), IMAGE);
                        binding
                            .availability()
                            .expect("startup image admission availability");
                        state.binding = Some(binding);
                        cx.tree
                            .as_deref_mut()
                            .unwrap()
                            .mark_paint_dirty(self.node.expect("startup image probe mounted"));
                        return;
                    }
                }
            }

            assert!(
                primary_window_visible(&self.title),
                "the completed ready frame must reveal the actual primary HWND"
            );
            let receipt = self
                .observer
                .latest()
                .expect("ready frame published its receipt");
            assert!(Arc::ptr_eq(
                &receipt,
                &cx.app
                    .frame_realization_observer()
                    .unwrap()
                    .latest()
                    .unwrap(),
            ));
            assert_eq!(receipt.compile_outcome(), &AppFrameCompileOutcome::Compiled);
            assert_eq!(
                receipt.surfaces().len(),
                1,
                "startup proof owns only the primary surface"
            );
            let primary = &receipt.surfaces()[0];
            assert!(primary.text_realization().unwrap().outcome().is_complete());
            assert!(primary.output_produced());
            assert!(primary.submitted());
            assert!(primary.presented_called());
            assert_eq!(
                state.painted_binding,
                Some(state.binding.as_ref().unwrap().identity()),
                "ready frame must paint the exact admitted image binding",
            );
            assert_first_visible_pixels(&self.title);
            println!(
                "app_frame_realization_startup_native: fullscreen={} pending_flushes={} attempt={} primary_visible=true primary_output=true submitted=true present_called=true",
                self.fullscreen,
                state.pending_flushes,
                receipt.attempt_id().sequence(),
            );
            state.done = true;
            cx.request_exit();
        }
    }

    pub fn run(fullscreen: bool) {
        let title = format!(
            "Halcyon startup native proof {} fullscreen={fullscreen}",
            std::process::id(),
        );
        let (config, observer) = AppConfig::new(&title)
            .with_size(320.0, 180.0)
            .with_fullscreen(fullscreen)
            .with_frame_realization_observer();
        let state = Arc::new(Mutex::new(StartupState::default()));
        let screen = StartupScreen {
            title,
            state: state.clone(),
            observer,
            request: None,
            node: None,
            stub: ImageProbe::new(state.clone()),
            fullscreen,
        };
        App::new(config).run(screen);
        let state = state.lock().unwrap();
        assert!(state.entered_hidden);
        assert!(state.pending_flushes > 0);
        assert!(
            state.done,
            "startup proof exited before visibility and frame evidence"
        );
        println!(
            "app_frame_realization_startup_native: PASS (HWND visibility and primary submit/present ordering)"
        );
    }
}

mod flat_viewport3d_transfer_native {
    use super::*;
    use halcyon::core::widget::UpdateContext;
    use halcyon::three_d::{
        AppearanceMode, AppearanceSourceDescriptor, Context3D, DrawPacketDescriptor,
        FlatViewport3DLinkId, FlatViewport3DPublicationStatus, FlatViewport3DTransferOutcome,
        FlatViewport3DTransferStage, GeometryIndices, GeometrySemantics, GeometrySourceDescriptor,
        LocalPoint3, ModelPlacement3, ModelRevision, ModelState, ModelStateDescriptor,
        Orientation3, PerspectiveProjection, PositiveScale3, RasterMode, RenderSnapshot,
        RenderSnapshotDescriptor, RigidPose3, SampleCount3D, StructuralRevision, ViewDescriptor3,
        Viewport3D, Viewport3DError, Viewport3DLifecycleState, Viewport3DRequestSerial,
        Viewport3DViewRevision, WorldPoint3,
    };
    use halcyon::utils::id::TreeWidgetId;
    use halcyon::widgets::screen_host::ScreenHost;
    use std::num::NonZeroUsize;

    fn view_at(x: f64) -> ViewDescriptor3 {
        ViewDescriptor3::new(
            RigidPose3::new(
                WorldPoint3::try_new(x, 0.0, 0.0).unwrap(),
                Orientation3::identity(),
            ),
            PerspectiveProjection::try_finite(std::f32::consts::FRAC_PI_2, 0.1, 10.0)
                .unwrap()
                .into(),
        )
    }

    fn request_values(context: &Context3D) -> (RenderSnapshot, ModelState) {
        let geometry = context
            .register_geometry(
                GeometrySourceDescriptor::try_new(
                    vec![
                        LocalPoint3::try_new(-0.78, -0.74, 0.0).unwrap(),
                        LocalPoint3::try_new(0.82, -0.66, 0.0).unwrap(),
                        LocalPoint3::try_new(-0.07, 0.79, 0.0).unwrap(),
                    ],
                    None,
                    None,
                    None,
                    GeometryIndices::Unindexed,
                )
                .unwrap(),
            )
            .unwrap();
        let appearance = context
            .register_appearance(
                AppearanceSourceDescriptor::try_new_with_mode(
                    r#"
fn halcyon_appearance(
    position_render_relative: vec3<f32>,
    normal_world_interpolated: vec3<f32>,
    view_direction_world: vec3<f32>,
    uv: vec2<f32>,
    vertex_color_linear: vec4<f32>,
    front_facing: bool,
    color_factor_linear: vec4<f32>,
    appearance_texture: texture_2d<f32>,
    appearance_sampler: sampler,
) -> vec3<f32> {
    return vec3<f32>(0.3, 0.7, 1.0);
}
"#,
                    GeometrySemantics::NONE,
                    AppearanceMode::Opaque,
                )
                .unwrap(),
            )
            .unwrap();
        let snapshot = context
            .admit_render_snapshot(RenderSnapshotDescriptor::new(
                StructuralRevision::new(1),
                vec![DrawPacketDescriptor::new(
                    geometry.handle().clone(),
                    appearance.handle().clone(),
                    RasterMode::SingleSided,
                    0,
                )],
            ))
            .unwrap();
        let model = context
            .admit_model_state(
                &snapshot,
                ModelStateDescriptor::new(
                    ModelRevision::new(1),
                    vec![
                        ModelPlacement3::try_new(
                            WorldPoint3::try_new(0.0, 0.0, -1.0).unwrap(),
                            Orientation3::identity(),
                            PositiveScale3::one(),
                        )
                        .unwrap(),
                    ],
                ),
            )
            .unwrap();
        (snapshot, model)
    }

    #[derive(Clone)]
    struct PublicationEvidence {
        correlation: u64,
        dt: f32,
        revision: Viewport3DViewRevision,
        view: ViewDescriptor3,
    }

    struct TimedProducer {
        id: WidgetInternalId,
        link: Option<FlatViewport3DLinkId>,
        snapshot: RenderSnapshot,
        model: ModelState,
        view: ViewDescriptor3,
        revision: Viewport3DViewRevision,
        next_publication: Option<bool>,
        publication: Option<PublicationEvidence>,
        finished: bool,
    }

    impl TimedProducer {
        fn new(snapshot: RenderSnapshot, model: ModelState) -> Self {
            Self {
                id: WidgetInternalId::new(),
                link: None,
                snapshot,
                model,
                view: view_at(0.0),
                revision: Viewport3DViewRevision::new(1),
                next_publication: Some(true),
                publication: None,
                finished: false,
            }
        }
    }

    impl WidgetDowncast for TimedProducer {
        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    }

    impl Widget for TimedProducer {
        fn layout(
            &mut self,
            _: &mut LayoutContext,
            constraints: Constraints,
            _: &[NodeId],
        ) -> LayoutResult {
            LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
        }

        fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}

        fn update(&mut self, dt: f32, cx: &mut UpdateContext) {
            let Some(changed) = self.next_publication else {
                return;
            };
            assert!(dt.is_finite() && dt >= 0.0, "canonical frame delta");
            if changed && dt == 0.0 {
                return;
            }
            if changed {
                self.revision = self.revision.checked_next().unwrap();
                self.view = view_at(0.05 + f64::from(dt).min(0.25));
            }
            let correlation = if changed { 1 } else { 2 };
            let admission = cx
                .publish_flat_viewport3d_request(
                    self.link
                        .as_ref()
                        .expect("application supplied this producer's link"),
                    correlation,
                    self.revision,
                    self.view,
                    self.snapshot.clone(),
                    self.model.clone(),
                    SampleCount3D::ONE,
                )
                .expect("own timed Update admits the complete immutable request");
            assert_eq!(
                admission,
                FlatViewport3DPublicationStatus::AcceptedForCutoff
            );
            self.publication = Some(PublicationEvidence {
                correlation,
                dt,
                revision: self.revision,
                view: self.view,
            });
            self.next_publication = None;
        }

        fn needs_update(&self) -> bool {
            !self.finished
        }

        fn hit_testable(&self) -> bool {
            false
        }

        fn id(&self) -> WidgetInternalId {
            self.id
        }
    }

    struct TransferScreen {
        stub: ScreenHost,
        link: Option<FlatViewport3DLinkId>,
        source: Option<TreeWidgetId>,
        target: Option<TreeWidgetId>,
        observer: AppFrameObserver,
        first_serial: Option<Viewport3DRequestSerial>,
        stage: u8,
        started: Instant,
        done: Arc<Mutex<bool>>,
    }

    impl Screen for TransferScreen {
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            let context = Arc::new(
                Context3D::new(cx.app.gpu_resources().expect("canonical App GPU").clone())
                    .expect("explicit public 3D context"),
            );
            let (snapshot, model) = request_values(&context);
            let root = cx.mount_child(Box::new(ScreenHost::new()));
            let source = cx.tree.add_child(
                root,
                Box::new(TimedProducer::new(snapshot.clone(), model.clone())),
                None,
                0,
            );
            let target = cx.tree.add_child(
                root,
                Box::new(
                    Viewport3D::new(
                        context,
                        Viewport3DViewRevision::new(1),
                        view_at(0.0),
                        snapshot,
                        model,
                        SampleCount3D::ONE,
                    )
                    .unwrap(),
                ),
                None,
                0,
            );
            let source_id = cx.tree.node(source).unwrap().id();
            let target_id = cx.tree.node(target).unwrap().id();
            assert_ne!(source_id, target_id);
            let link = cx
                .app
                .admit_flat_viewport3d_link(cx.tree, source_id, target_id)
                .expect("separate ordinary mounted producer and flat viewport");
            cx.tree
                .node_mut(source)
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<TimedProducer>()
                .unwrap()
                .link = Some(link.clone());
            self.source = Some(source_id);
            self.target = Some(target_id);
            self.link = Some(link);
            &mut self.stub
        }

        fn take_rebuild_flag(&mut self) -> bool {
            false
        }

        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            assert!(
                self.started.elapsed() < Duration::from_secs(20),
                "native flat transfer proof timed out"
            );
            let Some(link) = self.link.as_ref() else {
                return;
            };
            let Some(result) = cx
                .app
                .flat_viewport3d_link_result(link)
                .expect("exact original application link identity")
            else {
                return;
            };
            if matches!(
                &result.stage,
                FlatViewport3DTransferStage::AcceptedForCutoff
            ) {
                return;
            }
            let expected_stage = FlatViewport3DTransferStage::Settled(if self.stage == 0 {
                FlatViewport3DTransferOutcome::Transferred
            } else {
                FlatViewport3DTransferOutcome::Unchanged
            });
            assert_eq!(result.stage, expected_stage);
            assert_eq!(result.link, *link);
            assert_eq!(result.source, self.source.unwrap());
            assert_eq!(result.target, self.target.unwrap());

            // The scoped tree borrows end before application receipt consumption.
            let (evidence, snapshot, model, surface, metrics, status) = {
                let tree = cx.tree.as_deref().expect("ordinary Screen tree boundary");
                let producer = tree
                    .node(tree.find_by_id(self.source.unwrap()).unwrap())
                    .unwrap()
                    .widget()
                    .as_any()
                    .downcast_ref::<TimedProducer>()
                    .unwrap();
                let evidence = producer.publication.clone().unwrap();
                let viewport = tree
                    .node(tree.find_by_id(self.target.unwrap()).unwrap())
                    .unwrap()
                    .widget()
                    .as_any()
                    .downcast_ref::<Viewport3D>()
                    .unwrap();
                let prepared = viewport
                    .target_statuses()
                    .next()
                    .expect("ordinary target preparation");
                (
                    evidence,
                    producer.snapshot.clone(),
                    producer.model.clone(),
                    prepared.surface_id(),
                    prepared.metrics().expect("prepared final target metrics"),
                    prepared.status().clone(),
                )
            };
            assert_eq!(result.correlation, evidence.correlation);
            assert_eq!(result.view_revision, evidence.revision);
            assert_eq!(result.cutoff_frame, metrics.app_frame_attempt);
            let cutoff = result
                .cutoff_frame
                .expect("canonical cutoff carries frame identity");
            assert_eq!(status.state(), Viewport3DLifecycleState::Committed);
            let requested = status.requested().unwrap();
            let committed = status.committed().unwrap();
            assert_eq!(requested.view_revision(), evidence.revision);
            assert_eq!(committed.view_revision(), evidence.revision);
            assert_eq!(requested.view(), evidence.view);
            assert_eq!(committed.view(), evidence.view);
            assert!(committed.snapshot().same_identity(&snapshot));
            assert!(committed.model().same_identity(&model));
            assert_eq!(committed.sample_count(), SampleCount3D::ONE);
            assert_eq!(requested.request_serial(), committed.request_serial());
            if self.stage == 0 {
                let realized = self
                    .observer
                    .latest()
                    .expect("canonical App completed the frame");
                assert_eq!(realized.attempt_id(), cutoff);
                let output = realized
                    .surface(surface)
                    .expect("same realized target surface");
                assert!(evidence.dt > 0.0);
                assert_ne!(evidence.view, view_at(0.0));
                assert!(
                    output.output_produced() && output.submitted() && output.presented_called()
                );
            } else {
                assert_eq!(Some(committed.request_serial()), self.first_serial);
            }

            let direct = {
                let tree = cx.tree.as_deref_mut().unwrap();
                tree.node_mut(tree.find_by_id(self.target.unwrap()).unwrap())
                    .unwrap()
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<Viewport3D>()
                    .unwrap()
                    .set_request(
                        evidence.revision,
                        evidence.view,
                        snapshot.clone(),
                        model.clone(),
                        SampleCount3D::ONE,
                    )
            };
            assert_eq!(direct, Err(Viewport3DError::LinkedWriterExclusive));
            let taken = cx
                .app
                .take_flat_viewport3d_link_result(link)
                .unwrap()
                .expect("terminal receipt is explicitly consumable");
            assert_eq!(taken.link, result.link);
            assert_eq!(taken.correlation, result.correlation);
            assert_eq!(taken.stage, result.stage);
            assert_eq!(taken.cutoff_frame, result.cutoff_frame);
            assert!(cx.app.flat_viewport3d_link_result(link).unwrap().is_none());
            println!(
                "flat_viewport3d_transfer_native: correlation={} dt={} cutoff_attempt={} prepared_attempt={} exact_view=true request_serial={:?} stage={:?}",
                evidence.correlation,
                evidence.dt,
                cutoff.sequence(),
                metrics.app_frame_attempt.unwrap().sequence(),
                committed.request_serial(),
                taken.stage,
            );

            if self.stage == 0 {
                self.first_serial = Some(committed.request_serial());
                self.stage = 1;
                let tree = cx.tree.as_deref_mut().unwrap();
                tree.node_mut(tree.find_by_id(self.source.unwrap()).unwrap())
                    .unwrap()
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<TimedProducer>()
                    .unwrap()
                    .next_publication = Some(false);
                return;
            }
            cx.app.retire_flat_viewport3d_link(link).unwrap();
            let tree = cx.tree.as_deref_mut().unwrap();
            tree.node_mut(tree.find_by_id(self.target.unwrap()).unwrap())
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<Viewport3D>()
                .unwrap()
                .set_request(
                    evidence.revision,
                    evidence.view,
                    snapshot,
                    model,
                    SampleCount3D::ONE,
                )
                .expect("direct requests resume after lawful retirement");
            tree.node_mut(tree.find_by_id(self.source.unwrap()).unwrap())
                .unwrap()
                .widget_mut()
                .as_any_mut()
                .downcast_mut::<TimedProducer>()
                .unwrap()
                .finished = true;
            *self.done.lock().unwrap() = true;
            cx.request_exit();
        }
    }

    pub(super) fn run() {
        let (config, observer) = AppConfig::new("Halcyon public flat viewport transfer proof")
            .with_size(320.0, 180.0)
            .with_flat_viewport3d_transfer_capacity(NonZeroUsize::new(1).unwrap())
            .with_frame_realization_observer();
        let done = Arc::new(Mutex::new(false));
        let screen = TransferScreen {
            stub: ScreenHost::new(),
            link: None,
            source: None,
            target: None,
            observer,
            first_serial: None,
            stage: 0,
            started: Instant::now(),
            done: done.clone(),
        };
        App::new(config).run(screen);
        assert!(
            *done.lock().unwrap(),
            "public G1 proof exited before both stages"
        );
        println!(
            "flat_viewport3d_transfer_native: PASS (canonical mounted transfer and presentation calls; no GPU/display completion claim)"
        );
    }
}

#[cfg(feature = "test-harness")]
mod pbr_object_reveal_native {
    use super::*;
    use halcyon::three_d::*;
    use halcyon::utils::id::TreeWidgetId;
    use halcyon::widgets::screen_host::ScreenHost;
    use std::sync::atomic::{AtomicBool, Ordering};

    type Completion = Result<PbrObjectRevealExtentCpuResult3D, PbrObjectRevealExtentCpuError3D>;

    fn source(context: &Context3D, samples: SampleCount3D, precision: bool) -> PbrScene3D {
        let identity = PbrOriginalIdentity3D {
            source: 372,
            revision: 1,
            node: 0,
            mesh: 0,
            primitive: 0,
        };
        let positions = [
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [-1.0, 1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ];
        let uv = [
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [1.0, 0.0],
            [1.0, 1.0],
            [0.0, 1.0],
        ];
        let geometry = context
            .admit_pbr_geometry(
                PbrGeometryDescriptor3D {
                    original: PbrOriginalGeometry3D {
                        identity,
                        vertices: (0..6)
                            .map(|i| PbrOriginalVertex3D {
                                position: positions[i],
                                normal: [0.0, 0.0, 1.0],
                                uv0: Some(uv[i]),
                                color: Some([255; 4]),
                            })
                            .collect(),
                        indices: GeometryIndices::Unindexed,
                        signed_tangents: Arc::from([[1.0, 0.0, 0.0, 1.0]; 6]),
                        tangent_provenance: PbrTangentProvenance3D::Authored,
                    },
                    render: (0..6)
                        .map(|i| PbrVertex3D {
                            position: positions[i],
                            normal: [0.0, 0.0, 1.0],
                            uv0: uv[i],
                            color: [255; 4],
                            tangent: [1.0, 0.0, 0.0, 1.0],
                        })
                        .collect(),
                    render_indices: GeometryIndices::Unindexed,
                    render_vertex_sources: Arc::from([0, 1, 2, 3, 4, 5]),
                    triangles: (0..2)
                        .map(|triangle| PbrTriangleCertificate3D {
                            original: identity,
                            triangle,
                            certificate_identity: 37200 + triangle as u64,
                            certificate_revision: 1,
                            frame: PbrFrameCertificate3D::NormalOnly {
                                separator: [0.0, 0.0, 1.0],
                                lower: [0.5; 3],
                            },
                        })
                        .collect(),
                    mapped: false,
                    maximum_certificate_bytes: 65536,
                    maximum_verification_items: 1000,
                },
                None,
            )
            .unwrap();
        let mut material = PbrMaterialDescriptor3D::new(372, 1, PbrSamplingFamily3D::V1);
        material.emissive_rgb = if precision {
            [2f32.powi(-26); 3]
        } else {
            [1.0, 0.25, 0.05]
        };
        let material = context.admit_pbr_material(material, None).unwrap();
        let snapshot = context
            .admit_pbr_snapshot(
                StructuralRevision::new(1),
                vec![PbrDrawPacket3D {
                    geometry,
                    material,
                    raster: RasterMode::SingleSided,
                    stable_ordinal: 0,
                }],
            )
            .unwrap();
        let model = context
            .admit_pbr_model(
                &snapshot,
                ModelRevision::new(1),
                vec![
                    ModelPlacement3::try_new(
                        WorldPoint3::origin(),
                        Orientation3::identity(),
                        PositiveScale3::one(),
                    )
                    .unwrap(),
                ],
            )
            .unwrap();
        context
            .admit_pbr_scene(PbrSceneDescriptor3D {
                snapshot,
                model,
                hdr: PbrHdrSource3D {
                    identity: 372,
                    revision: 1,
                    exposure_ev: if precision { 16.0 } else { 0.0 },
                    maximum_rgb: [1.0; 3],
                },
                samples,
                direct: None,
                indirect: None,
            })
            .unwrap()
    }

    struct RevealScreen {
        stub: ScreenHost,
        context: Option<Arc<Context3D>>,
        source: Option<PbrScene3D>,
        target: Option<TreeWidgetId>,
        pending: Option<PbrObjectRevealExtentPending3D>,
        completion: Arc<Mutex<Option<Completion>>>,
        cancel: Arc<AtomicBool>,
        worker: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
        waker: Option<UiWakeHandle>,
        observer: AppFrameObserver,
        stage: u8,
        hidden: bool,
        partial: bool,
        started: Instant,
        done: Arc<AtomicBool>,
        samples: SampleCount3D,
        precision: bool,
    }

    impl Screen for RevealScreen {
        fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
            self.waker = cx.app.ui_waker();
        }
        fn on_leave(&mut self, _: &mut ScreenContext<'_>) {
            self.cancel.store(true, Ordering::Release);
        }
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            let context =
                Arc::new(Context3D::new(cx.app.gpu_resources().unwrap().clone()).unwrap());
            let source = source(&context, self.samples, self.precision);
            assert_eq!(
                cx.app.gpu_resources().unwrap().device.features(),
                wgpu::Features::empty()
            );
            let view = ViewDescriptor3::new(
                RigidPose3::new(
                    WorldPoint3::try_new(0.0, 0.0, 3.0).unwrap(),
                    Orientation3::identity(),
                ),
                OrthographicProjection::try_new(2.0, 0.1, 10.0)
                    .unwrap()
                    .into(),
            );
            let node = cx.mount_child(Box::new(
                Viewport3D::new_pbr(
                    context.clone(),
                    source.clone(),
                    Viewport3DViewRevision::new(1),
                    view,
                )
                .unwrap(),
            ));
            self.target = Some(cx.tree.node(node).unwrap().id());
            self.context = Some(context);
            self.source = Some(source);
            &mut self.stub
        }
        fn take_rebuild_flag(&mut self) -> bool {
            false
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            assert!(
                self.started.elapsed() < Duration::from_secs(20),
                "native Object Reveal deadline"
            );
            let Some(id) = self.target else {
                return;
            };
            let context = self.context.as_ref().unwrap();
            let source = self.source.as_ref().unwrap();
            if self.stage == 1 {
                let result = self.completion.lock().unwrap().take();
                if let Some(result) = result {
                    let extent = context
                        .finish_pbr_object_reveal_extent(
                            self.pending.take().unwrap(),
                            result.unwrap(),
                            source,
                        )
                        .unwrap();
                    let tree = cx.tree.as_deref_mut().unwrap();
                    tree.node_mut(tree.find_by_id(id).unwrap())
                        .unwrap()
                        .widget_mut()
                        .as_any_mut()
                        .downcast_mut::<Viewport3D>()
                        .unwrap()
                        .request_pbr_object_reveal(PbrObjectRevealRequest3D {
                            source: source.clone(),
                            request_revision: 1,
                            duration: Duration::from_millis(160),
                            enabled: true,
                            extent: Some(extent),
                        })
                        .unwrap();
                    self.stage = 2;
                    return;
                }
            }
            let tree = cx.tree.as_deref().unwrap();
            let viewport = tree
                .node(tree.find_by_id(id).unwrap())
                .unwrap()
                .widget()
                .as_any()
                .downcast_ref::<Viewport3D>()
                .unwrap();
            let Some(target) = viewport.current_prepared_target() else {
                return;
            };
            let Some(metrics) = target.metrics() else {
                return;
            };
            let Some(tuple) = target.status().pbr_committed() else {
                return;
            };
            let Some(receipt) = self.observer.latest() else {
                return;
            };
            if Some(receipt.attempt_id()) != metrics.app_frame_attempt {
                return;
            }
            let output = receipt.surface(target.surface_id()).unwrap();
            assert!(output.output_produced() && output.submitted() && output.presented_called());
            assert!(tuple.source().same_identity(source));
            assert_eq!(tuple.target_key().sample_count(), self.samples);
            if self.stage == 0 {
                if self.precision {
                    let extent = tuple.target_key().physical_render_extent();
                    let pixel = viewport
                        .pbr_front_pixel_for_test_harness(
                            target.surface_id(),
                            [extent.width / 2, extent.height / 2],
                        )
                        .unwrap();
                    assert!(pixel.source.same_identity(source));
                    assert_eq!(pixel.rgba[3], 1.0);
                    for c in &pixel.rgba[..3] {
                        assert!(*c > 0.0 && (f64::from(*c) - 1.0 / 1025.0).abs() <= 2f64.powi(-20));
                    }
                    println!(
                        "r027_mrt4_native N{} initial: attempt={} source=2^-26 EV16 final={:?}; Features::empty; output/submitted/presented_called=true",
                        self.samples.value(),
                        receipt.attempt_id().sequence(),
                        pixel.rgba
                    );
                }
                assert!(
                    !viewport.needs_update(),
                    "ordinary baseline has no effect demand"
                );
                let (job, pending) = context
                    .begin_pbr_object_reveal_extent(source, 1 << 20)
                    .unwrap();
                self.pending = Some(pending);
                let completion = self.completion.clone();
                let cancel = self.cancel.clone();
                let waker = self.waker.clone().expect("canonical native wake");
                *self.worker.lock().unwrap() = Some(std::thread::spawn(move || {
                    let result = job.verify(cancel);
                    *completion.lock().unwrap() = Some(result);
                    waker
                        .wake()
                        .expect("publish-before-wake while native owner is live");
                }));
                self.stage = 1;
                return;
            }
            if self.stage != 2 {
                return;
            }
            let extent = tuple.target_key().physical_render_extent();
            let bottom = viewport
                .pbr_front_pixel_for_test_harness(
                    target.surface_id(),
                    [extent.width / 2, extent.height * 3 / 4],
                )
                .unwrap();
            let top = viewport
                .pbr_front_pixel_for_test_harness(
                    target.surface_id(),
                    [extent.width / 2, extent.height / 4],
                )
                .unwrap();
            assert!(bottom.source.same_identity(source) && top.source.same_identity(source));
            if bottom.rgba[3] == 0.0 && top.rgba[3] == 0.0 {
                if !self.hidden {
                    println!(
                        "pbr_native N{} p0: attempt={} image={} hidden={:?}/{:?}",
                        self.samples.value(),
                        receipt.attempt_id().sequence(),
                        bottom.image_id,
                        bottom.rgba,
                        top.rgba
                    );
                }
                self.hidden = true;
            } else if self.hidden && bottom.rgba[3] == 1.0 && top.rgba[3] == 0.0 {
                if !self.partial {
                    println!(
                        "pbr_native N{} partial: attempt={} image={} retained={:?} hidden={:?}",
                        self.samples.value(),
                        receipt.attempt_id().sequence(),
                        bottom.image_id,
                        bottom.rgba,
                        top.rgba
                    );
                }
                self.partial = true;
            } else if self.hidden
                && !viewport.needs_update()
                && bottom.rgba[3] == 1.0
                && top.rgba[3] == 1.0
            {
                assert!(
                    self.partial,
                    "actual native progression must include a partial front"
                );
                println!(
                    "pbr_native N{} terminal: attempt={} image={} complete={:?}/{:?} effect_needs_update=false; same source, target and ordinary submit/present calls",
                    self.samples.value(),
                    receipt.attempt_id().sequence(),
                    bottom.image_id,
                    bottom.rgba,
                    top.rgba
                );
                self.done.store(true, Ordering::Release);
                self.stage = 3;
                cx.request_exit();
            }
        }
    }

    pub(super) fn run_idle_wake() {
        idle_wake::run();
    }

    mod idle_wake {
        use super::*;
        use std::sync::{atomic::AtomicU8, mpsc};

        fn observe_quiet(
            receiver: &mpsc::Receiver<u8>,
            observer: &AppFrameObserver,
            inputs: &std::sync::atomic::AtomicU64,
        ) -> Result<(), String> {
            let deadline = Instant::now() + Duration::from_secs(2);
            loop {
                let before = observer.latest().unwrap().attempt_id();
                let input = inputs.load(Ordering::Acquire);
                // Observe real startup/retirement completion. This worker
                // sends no event and provides no cadence while observing.
                match receiver.recv_timeout(Duration::from_millis(80)) {
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    result => return Err(format!("unexpected quiet-window message {result:?}")),
                }
                if inputs.load(Ordering::Acquire) != input {
                    return Err("external input invalidated quiet observation".into());
                }
                let after = observer.latest().unwrap().attempt_id();
                if after == before {
                    println!(
                        "native_idle_wake:80ms genuine quiet at attempt{}; no observation wake or input",
                        after.sequence()
                    );
                    return Ok(());
                }
                println!(
                    "native_idle_wake: prior in-flight/Timeline work completed attempts{}->{}; not yet quiet",
                    before.sequence(),
                    after.sequence()
                );
                if Instant::now() >= deadline {
                    return Err("no quiet native interval after bounded real Timeline/retirement completion".into());
                }
            }
        }

        struct WakeScreen {
            stub: ScreenHost,
            observer: AppFrameObserver,
            target: Option<TreeWidgetId>,
            sources: Option<[PbrScene3D; 2]>,
            view: Option<ViewDescriptor3>,
            desired: Arc<AtomicU8>,
            progress: mpsc::Sender<u8>,
            receive: Option<mpsc::Receiver<u8>>,
            worker: Arc<Mutex<Option<std::thread::JoinHandle<Result<(), String>>>>>,
            stage: u8,
            switch_attempt: u64,
            switched: bool,
            done: Arc<AtomicBool>,
            inputs: Arc<std::sync::atomic::AtomicU64>,
            input_baseline: u64,
            observed_front_attempt: Arc<std::sync::atomic::AtomicU64>,
        }
        impl Screen for WakeScreen {
            fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
                let waker = cx.app.ui_waker().expect("actual App native proxy");
                let receiver = self.receive.take().unwrap();
                let desired = self.desired.clone();
                let observer = self.observer.clone();
                let inputs = self.inputs.clone();
                let observed_front_attempt = self.observed_front_attempt.clone();
                *self.worker.lock().unwrap() = Some(std::thread::spawn(move || {
                    let proof = (|| -> Result<(), String> {
                        if receiver
                            .recv_timeout(Duration::from_secs(10))
                            .map_err(|e| format!("initial N4: {e}"))?
                            != 0
                        {
                            return Err("wrong initial stage".into());
                        }
                        observe_quiet(&receiver, &observer, &inputs)?;
                        let before = observer.latest().unwrap().attempt_id();
                        desired.store(1, Ordering::Release);
                        // Deliver one source intent. No test wake follows its
                        // settlement until a genuinely new completed AppFrame
                        // has independently been observed.
                        waker.wake().map_err(|e| e.to_string())?;
                        if receiver
                            .recv_timeout(Duration::from_secs(10))
                            .map_err(|e| format!("UI source admission: {e}"))?
                            != 2
                        {
                            return Err("wrong source admission stage".into());
                        }
                        // Passive, bounded test observation only: no event,
                        // timer, redraw or polling is delivered to the UI.
                        let reported = match receiver.recv_timeout(Duration::from_secs(1)) {
                            Ok(1) => true,
                            Err(mpsc::RecvTimeoutError::Timeout) => false,
                            result => return Err(format!("unexpected completion {result:?}")),
                        };
                        if !reported {
                            let after = observer.latest().ok_or("missing completed AppFrame")?;
                            if after.attempt_id().sequence() <= before.sequence()
                                || !after.surfaces().iter().any(|surface| {
                                    surface.output_produced()
                                        && surface.submitted()
                                        && surface.presented_called()
                                })
                            {
                                return Err(format!(
                                    "no genuine successor output after settlement: before={before:?}, after={after:?}"
                                ));
                            }
                            println!(
                                "native_idle_wake: independent observer advanced {before:?}->{:?} before any post-settlement test wake; submitted/presented_called=true",
                                after.attempt_id()
                            );
                            observed_front_attempt
                                .store(after.attempt_id().sequence(), Ordering::Release);
                            // Observation only, after the liveness fact is
                            // already proven. UI must validate the SAME prior
                            // registered front, not a frame rescued by this wake.
                            waker.wake().map_err(|e| e.to_string())?;
                            if receiver
                                .recv_timeout(Duration::from_secs(10))
                                .map_err(|e| format!("registered N1 observation: {e}"))?
                                != 1
                            {
                                return Err("wrong completion stage".into());
                            }
                        }
                        observe_quiet(&receiver, &observer, &inputs)?;
                        Ok(())
                    })();
                    // Watchdog wake only exits a FAILED test; its delayed frame
                    // can never count as a successful render/liveness receipt.
                    desired.store(if proof.is_ok() { 2 } else { 3 }, Ordering::Release);
                    if let Err(e) = waker.wake() {
                        return Err(format!("test shutdown wake: {e}"));
                    }
                    proof
                }));
            }
            fn take_rebuild_flag(&mut self) -> bool {
                false
            }
            fn handle_input(
                &mut self,
                _: &halcyon::core::event::FusedInputEvent,
                _: &mut ScreenContext<'_>,
            ) -> bool {
                self.inputs.fetch_add(1, Ordering::AcqRel);
                false
            }
            fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
                let context =
                    Arc::new(Context3D::new(cx.app.gpu_resources().unwrap().clone()).unwrap());
                assert!(cx.app.gpu_resources().unwrap().device.features().is_empty());
                // Original HAL-owned certified fixture, independent of external assets.
                let a = source(&context, SampleCount3D::FOUR, false);
                let b = context
                    .admit_pbr_scene(PbrSceneDescriptor3D {
                        snapshot: a.snapshot(),
                        model: a.model(),
                        hdr: PbrHdrSource3D {
                            revision: 2,
                            ..a.hdr()
                        },
                        samples: SampleCount3D::ONE,
                        direct: None,
                        indirect: None,
                    })
                    .unwrap();
                let view = ViewDescriptor3::new(
                    RigidPose3::new(
                        WorldPoint3::try_new(0., 0., 3.).unwrap(),
                        Orientation3::identity(),
                    ),
                    OrthographicProjection::try_new(2., 0.1, 10.)
                        .unwrap()
                        .into(),
                );
                let node = cx.mount_child(Box::new(
                    Viewport3D::new_pbr(context, a.clone(), Viewport3DViewRevision::new(4), view)
                        .unwrap(),
                ));
                self.target = Some(cx.tree.node(node).unwrap().id());
                self.sources = Some([a, b]);
                self.view = Some(view);
                &mut self.stub
            }
            fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
                if self.done.load(Ordering::Acquire) {
                    return;
                }
                let desired = self.desired.load(Ordering::Acquire);
                if desired >= 2 {
                    self.done.store(desired == 2, Ordering::Release);
                    cx.request_exit();
                    return;
                }
                let Some(tree) = cx.tree.as_deref_mut() else {
                    return;
                };
                let Some(node) = self.target.and_then(|id| tree.find_by_id(id)) else {
                    return;
                };
                let viewport = tree
                    .node_mut(node)
                    .unwrap()
                    .widget_mut()
                    .as_any_mut()
                    .downcast_mut::<Viewport3D>()
                    .unwrap();
                assert!(
                    !viewport.needs_update() && !viewport.needs_animation(),
                    "quiet PBR has no animation/update escape from idle throttle"
                );
                if desired == 1 && !self.switched {
                    self.switch_attempt = self.observer.latest().unwrap().attempt_id().sequence();
                    assert_eq!(
                        self.inputs.load(Ordering::Acquire),
                        self.input_baseline,
                        "no OS input may deliver the changed source"
                    );
                    let changed = viewport
                        .request_pbr_scene(
                            self.sources.as_ref().unwrap()[1].clone(),
                            Viewport3DViewRevision::new(5),
                            self.view.unwrap(),
                        )
                        .unwrap();
                    assert!(changed);
                    assert!(!viewport.needs_update());
                    self.switched = true;
                    tree.mark_paint_dirty(node);
                    assert!(tree.node(node).unwrap().dirty_paint);
                    assert!(!tree.node(node).unwrap().dirty_layout);
                    println!(
                        "native_idle_wake: accepted original source N4->N1, view5, changed=true, needs_update=false, paint-only dirty, after attempt{}",
                        self.switch_attempt
                    );
                    self.progress.send(2).unwrap();
                    return;
                }
                let Some(target) = viewport.current_prepared_target() else {
                    return;
                };
                let Some(metrics) = target.metrics() else {
                    return;
                };
                let Some(receipt) = self
                    .observer
                    .latest()
                    .filter(|r| Some(r.attempt_id()) == metrics.app_frame_attempt)
                else {
                    return;
                };
                let Some(tuple) = target.status().pbr_committed() else {
                    return;
                };
                let expected = if self.switched { 1 } else { 0 };
                if !tuple
                    .source()
                    .same_identity(&self.sources.as_ref().unwrap()[expected])
                {
                    return;
                }
                let output = receipt.surface(target.surface_id()).unwrap();
                assert!(
                    output.output_produced() && output.submitted() && output.presented_called()
                );
                let extent = tuple.target_key().physical_render_extent();
                let pixel = viewport
                    .pbr_front_pixel_for_test_harness(
                        target.surface_id(),
                        [extent.width / 2, extent.height / 2],
                    )
                    .unwrap();
                assert!(pixel.source.same_identity(&tuple.source()));
                assert_eq!(pixel.rgba[3], 1.);
                assert_eq!(
                    tuple.target_key().sample_count(),
                    if expected == 0 {
                        SampleCount3D::FOUR
                    } else {
                        SampleCount3D::ONE
                    }
                );
                if self.stage == 0 && expected == 0 {
                    self.input_baseline = self.inputs.load(Ordering::Acquire);
                    self.stage = 1;
                    println!(
                        "native_idle_wake: original registered N4 matched at attempt{}",
                        receipt.attempt_id().sequence()
                    );
                    self.progress.send(0).unwrap();
                } else if self.stage == 1 && expected == 1 {
                    assert!(receipt.attempt_id().sequence() > self.switch_attempt);
                    let independently_observed =
                        self.observed_front_attempt.load(Ordering::Acquire);
                    if independently_observed != 0 {
                        assert_eq!(
                            receipt.attempt_id().sequence(),
                            independently_observed,
                            "the observation wake cannot substitute a newer rescued frame"
                        );
                    }
                    assert_eq!(tuple.view_revision(), Viewport3DViewRevision::new(5));
                    assert_eq!(self.inputs.load(Ordering::Acquire), self.input_baseline);
                    self.stage = 2;
                    println!(
                        "native_idle_wake: registered source-matched N1, request{}, attempt{}, F={:?}, no OS input",
                        pixel.request_serial.value(),
                        receipt.attempt_id().sequence(),
                        pixel.rgba
                    );
                    self.progress.send(1).unwrap();
                }
            }
        }
        pub(super) fn run() {
            let _ = tracing_subscriber::fmt()
                .with_max_level(tracing::Level::INFO)
                .try_init();
            let (config, observer) = AppConfig::new("Native wake-only PBR source regression")
                .with_size(384., 384.)
                .with_frame_realization_observer();
            let (progress, receive) = mpsc::channel();
            let worker = Arc::new(Mutex::new(None));
            let done = Arc::new(AtomicBool::new(false));
            App::new(config).run(WakeScreen {
                stub: ScreenHost::new(),
                observer,
                target: None,
                sources: None,
                view: None,
                desired: Arc::new(AtomicU8::new(0)),
                progress,
                receive: Some(receive),
                worker: worker.clone(),
                stage: 0,
                switch_attempt: 0,
                switched: false,
                done: done.clone(),
                inputs: Arc::new(std::sync::atomic::AtomicU64::new(0)),
                input_baseline: 0,
                observed_front_attempt: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            });
            worker
                .lock()
                .unwrap()
                .take()
                .unwrap()
                .join()
                .unwrap()
                .unwrap();
            assert!(done.load(Ordering::Acquire));
            println!(
                "native_idle_wake PASS: actual App::run/UiWakeHandle, one source-intent wake, no post-settlement rescue, qualified HAL PBR N4->N1 view5 registered current front, no OS input/resize/debugger, settled quiet. Fabiana original-asset qualification and physical display remain separate."
            );
        }
    }

    pub(super) fn run(samples: SampleCount3D, precision: bool) {
        let (config, observer) = AppConfig::new("Halcyon source-qualified PBR Object Reveal")
            .with_size(384.0, 384.0)
            .with_frame_realization_observer();
        let done = Arc::new(AtomicBool::new(false));
        let worker = Arc::new(Mutex::new(None));
        let screen = RevealScreen {
            stub: ScreenHost::new(),
            context: None,
            source: None,
            target: None,
            pending: None,
            completion: Arc::new(Mutex::new(None)),
            cancel: Arc::new(AtomicBool::new(false)),
            worker: worker.clone(),
            waker: None,
            observer,
            stage: 0,
            hidden: false,
            partial: false,
            started: Instant::now(),
            done: done.clone(),
            samples,
            precision,
        };
        App::new(config).run(screen);
        if let Some(worker) = worker.lock().unwrap().take() {
            worker.join().unwrap();
        }
        assert!(done.load(Ordering::Acquire));
        println!(
            "pbr_native: PASS canonical App::run + caller CPU extent/wake + actual N{} FP16 fronts + submit/present; low-radiance oracle={precision}; physical display/input/JC acceptance not observed",
            samples.value()
        );
    }
}

#[cfg(feature = "test-harness")]
mod loading_presence_native {
    use super::*;
    use halcyon::three_d::{PbrScene3D, SampleCount3D, Viewport3D};
    use std::sync::atomic::{AtomicBool, Ordering};

    struct NativePresence {
        inner: loading_presence_example::PresenceScreen,
        observer: AppFrameObserver,
        stage: usize,
        partial: [bool; 3],
        a: Option<PbrScene3D>,
        started: Instant,
        done: Arc<AtomicBool>,
        samples: SampleCount3D,
    }
    impl Screen for NativePresence {
        fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
            self.inner.on_enter(cx);
        }
        fn on_leave(&mut self, cx: &mut ScreenContext<'_>) {
            self.inner.on_leave(cx);
        }
        fn take_rebuild_flag(&mut self) -> bool {
            self.inner.take_rebuild_flag()
        }
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            self.inner.build(cx)
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            assert!(
                self.started.elapsed() < Duration::from_secs(30),
                "HAL381 native proof deadline, stage {}",
                self.stage
            );
            self.inner.flush_pending_actions(cx);
            let Some(id) = self.inner.viewport else {
                return;
            };
            let Some(viewport) = cx
                .tree
                .as_deref()
                .and_then(|t| t.node(id))
                .and_then(|n| n.widget().as_any().downcast_ref::<Viewport3D>())
            else {
                return;
            };
            assert!(
                viewport.loading_presence_error().is_none(),
                "{:?}",
                viewport.loading_presence_error()
            );
            let Some(target) = viewport.current_prepared_target() else {
                return;
            };
            let Some(metrics) = target.metrics() else {
                return;
            };
            let Some(receipt) = self
                .observer
                .latest()
                .filter(|r| Some(r.attempt_id()) == metrics.app_frame_attempt)
            else {
                return;
            };
            let output = receipt
                .surface(target.surface_id())
                .expect("actual native surface receipt");
            assert!(output.output_produced() && output.submitted() && output.presented_called());
            let Some((weight, terminal)) =
                viewport.loading_presence_progress_for_test_harness(target.surface_id())
            else {
                return;
            };
            if self.stage % 2 == 0 {
                if target.status().pbr_requested().is_some() {
                    return;
                }
                assert_eq!(weight, 0.0);
                assert!(!terminal);
                println!(
                    "hal381_native N{} stage={} ghost: attempt={} source_request=PENDING_FULL output/submitted/presented_called=true; programmatic consumer intent, not OS input",
                    self.samples.value(),
                    self.stage,
                    receipt.attempt_id().sequence()
                );
                self.inner.complete = true;
                self.stage += 1;
                return;
            }
            let Some(tuple) = target.status().pbr_committed() else {
                return;
            };
            assert_eq!(tuple.target_key().sample_count(), self.samples);
            let iteration = self.stage / 2;
            if weight > 0.0 && weight < 1.0 {
                if !self.partial[iteration] {
                    println!(
                        "hal381_native N{} materialization {}: weight={weight} attempt={}",
                        self.samples.value(),
                        iteration,
                        receipt.attempt_id().sequence()
                    );
                }
                self.partial[iteration] = true;
            }
            if !terminal || viewport.needs_update() {
                return;
            }
            assert!(
                self.partial[iteration],
                "actual native frames must include an intermediate materialization output"
            );
            let extent = tuple.target_key().physical_render_extent();
            let pixel = viewport
                .pbr_front_pixel_for_test_harness(
                    target.surface_id(),
                    [extent.width / 2, extent.height / 2],
                )
                .unwrap();
            assert!(pixel.source.same_identity(&tuple.source()));
            assert_eq!(pixel.rgba[3], 1.0);
            assert!(pixel.rgba[..3].iter().all(|v| v.is_finite() && *v >= 0.0));
            if iteration == 0 {
                self.a = Some(tuple.source().clone());
            }
            if iteration == 2 {
                assert!(
                    self.a.as_ref().unwrap().same_identity(&tuple.source()),
                    "A/B/A reuses the actual immutable A source"
                );
            }
            println!(
                "hal381_native N{} terminal {}: attempt={} canonical_image={} F={:?}; pin/registered=true, animation_demand=false",
                self.samples.value(),
                iteration,
                receipt.attempt_id().sequence(),
                pixel.image_id,
                pixel.rgba
            );
            if iteration == 2 {
                self.done.store(true, Ordering::Release);
                self.stage = 6;
                cx.request_exit();
            } else {
                self.inner.desired = if iteration == 0 { 1 } else { 0 };
                self.stage += 1;
            }
        }
    }
    pub(super) fn run(samples: halcyon::three_d::SampleCount3D) {
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .try_init();
        let (config, observer) = AppConfig::new("HAL381 native source-qualified loading proof")
            .with_size(900.0, 650.0)
            .with_frame_realization_observer();
        let done = Arc::new(AtomicBool::new(false));
        App::new(config).run(NativePresence {
            inner: loading_presence_example::PresenceScreen::with_samples(samples),
            observer,
            stage: 0,
            partial: [false; 3],
            a: None,
            started: Instant::now(),
            done: done.clone(),
            samples,
        });
        assert!(done.load(Ordering::Acquire));
        println!(
            "hal381_native N{} PASS: real App::run, one example-owned CPU worker + UiWakeHandle, original/proxy A/B/A, real registered PBR pin, intermediate+terminal frames, no permanent demand. Physical scanout/keyboard/JC review UNOBSERVED.",
            samples.value()
        );
    }
}

#[cfg(feature = "test-harness")]
mod selection_outline_native {
    use super::*;
    use halcyon::three_d::{SampleCount3D, Viewport3D};
    use std::sync::atomic::{AtomicBool, Ordering};

    struct NativeOutline {
        inner: selection_outline_example::OutlineScreen,
        observer: AppFrameObserver,
        stage: usize,
        last_image: Option<u64>,
        candidate: Option<(u64, u64)>,
        started: Instant,
        done: Arc<AtomicBool>,
        samples: SampleCount3D,
    }
    impl Screen for NativeOutline {
        fn take_rebuild_flag(&mut self) -> bool {
            self.inner.take_rebuild_flag()
        }
        fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
            self.inner.build(cx)
        }
        fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
            if self.done.load(Ordering::Acquire) {
                return;
            }
            assert!(
                self.started.elapsed() < Duration::from_secs(30),
                "HAL374 native bounded deadline stage{}",
                self.stage
            );
            self.inner.flush_pending_actions(cx);
            let Some(viewport) = cx
                .tree
                .as_deref()
                .and_then(|t| {
                    self.inner
                        .viewport
                        .and_then(|id| t.find_by_id(id))
                        .and_then(|n| t.node(n))
                })
                .and_then(|n| n.widget().as_any().downcast_ref::<Viewport3D>())
            else {
                return;
            };
            let Some(target) = viewport.current_prepared_target() else {
                return;
            };
            let Some(metrics) = target.metrics() else {
                return;
            };
            let Some(receipt) = self
                .observer
                .latest()
                .filter(|r| Some(r.attempt_id()) == metrics.app_frame_attempt)
            else {
                return;
            };
            let output = receipt
                .surface(target.surface_id())
                .expect("actual canonical native surface receipt");
            assert!(
                output.output_produced() && output.submitted() && output.presented_called(),
                "stage={} receipt={receipt:?} committed={} pbr_failure={:?} outline_error={:?}",
                self.stage,
                target.status().pbr_committed().is_some(),
                viewport.pbr_failure(target.surface_id()),
                viewport.pbr_outline_error(target.surface_id())
            );
            assert!(
                viewport.pbr_failure(target.surface_id()).is_none(),
                "{:?}",
                viewport.pbr_failure(target.surface_id())
            );
            assert!(
                viewport.pbr_outline_error(target.surface_id()).is_none(),
                "{:?}",
                viewport.pbr_outline_error(target.surface_id())
            );
            let Some(tuple) = target.status().pbr_committed() else {
                return;
            };
            assert_eq!(tuple.target_key().sample_count(), self.samples);
            let original = viewport
                .pbr_front_pixel_for_test_harness(target.surface_id(), [0, 0])
                .unwrap();
            let private = viewport
                .pbr_outline_pixel_for_test_harness(target.surface_id(), [0, 0])
                .unwrap();
            let selected = self.stage != 2;
            if selected && private.is_none() {
                return;
            }
            if !selected {
                assert!(
                    private.is_none(),
                    "None must bypass private output entirely"
                );
            }
            if viewport.needs_update() {
                return;
            }
            let image = private.as_ref().map_or(original.image_id, |p| p.image_id);
            match self.candidate {
                Some((expected, attempt))
                    if expected == image && receipt.attempt_id().sequence() > attempt => {}
                Some((expected, _)) if expected == image => return,
                _ => {
                    // Require a COMPLETE subsequent real frame while this
                    // registered generation is eligible. An old receipt from
                    // before the consumer changed selection is insufficient.
                    self.candidate = Some((image, receipt.attempt_id().sequence()));
                    cx.app
                        .ui_waker()
                        .expect("actual native loop")
                        .wake()
                        .expect("bounded native proof stimulus");
                    return;
                }
            }
            if let Some(private) = private {
                assert!(private.source.same_identity(&original.source));
                assert_eq!(private.request_serial, original.request_serial);
                assert_eq!(private.target_key, original.target_key);
                assert_ne!(
                    private.image_id, original.image_id,
                    "private output cannot masquerade as canonical F"
                );
                if let Some(previous) = self.last_image {
                    assert_ne!(
                        private.image_id, previous,
                        "retargeted occurrence must retire old output"
                    );
                }
                assert_eq!(
                    private.rgba, original.rgba,
                    "uncovered corner retains exact original F"
                );
                self.last_image = Some(private.image_id);
                // Project the exact example cube's eight original corners.
                // The leftmost A / rightmost B silhouette is outside the
                // independent foreground. Read a bounded3x3 neighborhood of
                // that TRUE source vertex, never a guessed screen rectangle.
                let extent = tuple.target_key().physical_render_extent();
                let rotation =
                    glam::Quat::from_rotation_x(0.38) * glam::Quat::from_rotation_y(-0.54);
                let scale = if self.stage == 0 { 1.1 } else { 1. };
                let x = if self.stage == 0 { -0.7 } else { 0.7 };
                let mut corners = Vec::new();
                for a in [-0.5, 0.5] {
                    for b in [-0.5, 0.5] {
                        for c in [-0.5, 0.5] {
                            let p = rotation * (glam::Vec3::new(a, b, c) * scale)
                                + glam::Vec3::new(x, 0., 0.);
                            let reciprocal =
                                1. / ((5. - p.z) * (std::f32::consts::FRAC_PI_8).tan());
                            corners.push([
                                (p.x * reciprocal * extent.height as f32 / extent.width as f32
                                    * 0.5
                                    + 0.5)
                                    * extent.width as f32,
                                (0.5 - p.y * reciprocal * 0.5) * extent.height as f32,
                            ]);
                        }
                    }
                }
                corners.sort_by(|a, b| a[0].total_cmp(&b[0]));
                let q = if self.stage == 0 {
                    corners[0]
                } else {
                    corners[7]
                };
                let sx = (q[0] + if self.stage == 0 { -1. } else { 1. }).floor() as i32;
                let sy = q[1].floor() as i32;
                let mut witness = None;
                'pixels: for dy in -1..=1 {
                    for dx in -1..=1 {
                        let p = [sx + dx, sy + dy];
                        if p[0] < 0
                            || p[1] < 0
                            || p[0] >= extent.width as i32
                            || p[1] >= extent.height as i32
                        {
                            continue;
                        }
                        let p = p.map(|v| v as u32);
                        let f = viewport
                            .pbr_front_pixel_for_test_harness(target.surface_id(), p)
                            .unwrap();
                        let c = viewport
                            .pbr_outline_pixel_for_test_harness(target.surface_id(), p)
                            .unwrap()
                            .expect("same registered generation");
                        if c.rgba[3] > f.rgba[3] {
                            witness = Some((p, c.rgba, f.rgba));
                            break 'pixels;
                        }
                    }
                }
                assert!(
                    witness.is_some(),
                    "actual native-selected source silhouette must contribute visible premult stroke pixels"
                );
                println!(
                    "hal374_native N{} source-vertex outer-stroke readback {:?}",
                    self.samples.value(),
                    witness.unwrap()
                );
            }
            println!(
                "hal374_native N{} stage{} PASS: registered source/current/pinned output, attempt{}, submitted/presented_called, static no animation demand; stimulus is programmatic, not OS keyboard",
                self.samples.value(),
                self.stage,
                receipt.attempt_id().sequence()
            );
            if self.stage == 2 {
                self.done.store(true, Ordering::Release);
                cx.request_exit();
            } else {
                self.stage += 1;
                self.inner.desired = self.stage;
                self.candidate = None;
                cx.app
                    .ui_waker()
                    .expect("actual native loop")
                    .wake()
                    .expect("native consumer notification");
            }
        }
    }
    pub(super) fn run(samples: SampleCount3D) {
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .try_init();
        let (config, observer) = AppConfig::new("HAL374 original PBR selection native proof")
            .with_size(900., 650.)
            .with_frame_realization_observer();
        let done = Arc::new(AtomicBool::new(false));
        App::new(config).run(NativeOutline {
            inner: selection_outline_example::OutlineScreen::with_samples(samples),
            observer,
            stage: 0,
            last_image: None,
            candidate: None,
            started: Instant::now(),
            done: done.clone(),
            samples,
        });
        assert!(done.load(Ordering::Acquire));
        println!(
            "hal374_native N{} PASS: real App::run + original 3D shared-geometry occurrences + A/B/None + registered private/ordinary F + settled input-driven frames. Physical scanout/keyboard/JC review UNOBSERVED.",
            samples.value()
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let startup = args.iter().any(|arg| arg == "--run-startup-native");
    let flat_transfer = args
        .iter()
        .any(|arg| arg == "--run-flat-viewport3d-transfer-native");
    let reveal = args
        .iter()
        .any(|arg| arg == "--run-pbr-object-reveal-native");
    let mrt4 = args.iter().any(|arg| arg == "--run-r027-mrt4-native");
    let presence = args
        .iter()
        .any(|arg| arg == "--run-loading-presence-native");
    let outline = args
        .iter()
        .any(|arg| arg == "--run-selection-outline-native");
    let idle_wake = args.iter().any(|arg| arg == "--run-idle-wake-native");
    let scale_proof = args.iter().any(|arg| arg == "--run-ui-scale-native");
    let native = scale_proof || args.iter().any(|arg| arg == "--run-native");
    assert!(
        [
            startup,
            native,
            flat_transfer,
            reveal,
            mrt4,
            presence,
            outline,
            idle_wake
        ]
        .into_iter()
        .filter(|v| *v)
        .count()
            <= 1,
        "choose one native proof mode per process"
    );
    if idle_wake {
        #[cfg(feature = "test-harness")]
        pbr_object_reveal_native::run_idle_wake();
        #[cfg(not(feature = "test-harness"))]
        panic!("native wake observation requires the existing test-harness feature");
        return;
    }
    if outline {
        #[cfg(feature = "test-harness")]
        selection_outline_native::run(if args.iter().any(|a| a == "--samples-one") {
            halcyon::three_d::SampleCount3D::ONE
        } else {
            halcyon::three_d::SampleCount3D::FOUR
        });
        #[cfg(not(feature = "test-harness"))]
        panic!("native HAL374 observation requires the existing test-harness feature");
        return;
    }
    if presence {
        #[cfg(feature = "test-harness")]
        loading_presence_native::run(if args.iter().any(|a| a == "--samples-one") {
            halcyon::three_d::SampleCount3D::ONE
        } else {
            halcyon::three_d::SampleCount3D::FOUR
        });
        #[cfg(not(feature = "test-harness"))]
        panic!("native HAL381 observation requires the existing test-harness feature");
        return;
    }
    if reveal || mrt4 {
        #[cfg(feature = "test-harness")]
        pbr_object_reveal_native::run(
            if mrt4 && args.iter().any(|arg| arg == "--samples-one") {
                halcyon::three_d::SampleCount3D::ONE
            } else {
                halcyon::three_d::SampleCount3D::FOUR
            },
            mrt4,
        );
        #[cfg(not(feature = "test-harness"))]
        panic!("--run-pbr-object-reveal-native requires the existing test-harness feature");
        return;
    }
    if flat_transfer {
        flat_viewport3d_transfer_native::run();
        return;
    }
    if startup {
        #[cfg(windows)]
        startup_native_proof::run(args.iter().any(|arg| arg == "--fullscreen"));
        #[cfg(not(windows))]
        panic!("--run-startup-native requires Windows HWND visibility observation");
        return;
    }
    if !native {
        println!(
            "app_frame_realization_native: native execution skipped; pass --run-native, --run-startup-native or --run-flat-viewport3d-transfer-native to this executable"
        );
        return;
    }
    let (mut config, observer) = AppConfig::new(PROBE_TITLE)
        .with_size(320.0, 180.0)
        .with_frame_realization_observer();
    if scale_proof {
        config.ui_scale = halcyon::core::app::UiScale::try_from(1.25).unwrap();
    }
    assert!(observer.latest().is_none());
    let state = Arc::new(Mutex::new(ProbeState::default()));
    let screen = ProbeScreen {
        stub: ProbeWidget::new(state.clone(), None),
        state: state.clone(),
        observer,
        node: None,
        stage: 0,
        first: None,
        started: Instant::now(),
        scale_proof,
        #[cfg(windows)]
        inactive: None,
    };
    App::new(config).run(screen);
    let (worker, waker) = {
        let mut state = state.lock().unwrap();
        (
            state.wake_worker.take().unwrap(),
            state.ui_waker.take().unwrap(),
        )
    };
    // Joining is after the UI loop returns, never on its running callback path.
    assert_eq!(worker.join().expect("CPU wake sender"), Ok(()));
    assert_eq!(waker.wake(), Err(UiWakeError::EventLoopClosed));
    println!(
        "hal373_ui_waker_native: Screen Some, CPU enqueue x4, post-loop Closed; idle/hidden wake not established by this continuously updating receipt fixture"
    );
    assert!(
        state.lock().unwrap().done,
        "native proof exited before all cases"
    );
    println!(
        "app_frame_realization_native: PASS (submit/present calls, not GPU/display completion)"
    );
}
