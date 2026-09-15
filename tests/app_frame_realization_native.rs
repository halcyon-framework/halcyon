//! Native public-API proof. Run this test executable with --run-native.
//! The normal test suite builds it without opening OS windows.

use halcyon::compositor::SurfaceId;
use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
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

#[derive(Default)]
struct ProbeState {
    requested: u8,
    prepared: Option<(AppFrameAttemptId, SurfaceId, u8)>,
    done: bool,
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
}

impl Screen for ProbeScreen {
    fn on_enter(&mut self, cx: &mut ScreenContext<'_>) {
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
        assert_eq!(receipt.attempt_id(), attempt);
        assert_eq!(candidate, self.stage);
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
        if self.stage == 2 {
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

fn main() {
    if !std::env::args().any(|arg| arg == "--run-native") {
        println!(
            "app_frame_realization_native: native execution skipped; pass --run-native to this executable"
        );
        return;
    }
    let (config, observer) = AppConfig::new("Frame realization public API proof")
        .with_size(320.0, 180.0)
        .with_frame_realization_observer();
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
    };
    App::new(config).run(screen);
    assert!(
        state.lock().unwrap().done,
        "native proof exited before all cases"
    );
    println!(
        "app_frame_realization_native: PASS (submit/present calls, not GPU/display completion)"
    );
}
