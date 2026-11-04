//! Opt-in, App-owned native resize diagnostics. No receipt storage or rendering authority.

use crate::compositor::SurfaceId;
use crate::core::frame_realization::{
    AppFrameAttemptId, AppFrameCompileOutcome, AppFrameRealization,
};
use crate::core::layout::Constraints;
use crate::core::math::RectF;
use crate::core::widget_tree::NodeId;
use crate::renderer::{MultiTargetDrawPlan, SurfaceTextRealization};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::panic::Location;

const FLAG: &str = "HAL_TRACE_NATIVE_RESIZE";
const ATTEMPTS_PER_CHANGE: u32 = 32;
const RECORD_LIMIT: usize = 4096;
const BYTE_LIMIT: usize = 4 * 1024 * 1024;
const RECORD_BYTES: usize = 4096;
const TERMINAL_RESERVE: usize = 1024;

#[derive(Clone, Copy)]
struct Observation {
    sequence: u64,
    generation: u64,
    extent: (u32, u32),
    origin: &'static str,
}

/// One primary window, owned by its existing App::run invocation.
pub(crate) struct NativeResizeTrace {
    window: String,
    surface: SurfaceId,
    native: bool,
    writer: RefCell<Box<dyn Write>>,
    records: Cell<usize>,
    bytes: Cell<usize>,
    stopped: Cell<bool>,
    last_extent: (u32, u32),
    sequence: u64,
    generation: u64,
    pending: Option<Observation>,
    applied: Option<Observation>,
    remaining: u32,
}

impl NativeResizeTrace {
    pub(crate) fn from_env(
        window: impl std::fmt::Debug,
        surface: SurfaceId,
        extent: (u32, u32),
    ) -> Option<Self> {
        if !cfg!(target_os = "macos") || !flag_enabled(std::env::var_os(FLAG).as_deref()) {
            return None;
        }
        Some(Self::new(
            format!("{window:?}"),
            surface,
            extent,
            true,
            Box::new(std::io::stderr()),
        ))
    }

    fn new(
        window: String,
        surface: SurfaceId,
        extent: (u32, u32),
        native: bool,
        writer: Box<dyn Write>,
    ) -> Self {
        let trace = Self {
            window,
            surface,
            native,
            writer: RefCell::new(writer),
            records: Cell::new(0),
            bytes: Cell::new(0),
            stopped: Cell::new(false),
            last_extent: extent,
            sequence: 0,
            generation: 0,
            pending: None,
            applied: None,
            remaining: 0,
        };
        trace.emit(
            "enabled",
            json!({
                "initial_extent": [extent.0, extent.1],
                "attempts_per_physical_change": ATTEMPTS_PER_CHANGE,
                "record_limit_including_truncation": RECORD_LIMIT,
                "byte_limit_including_truncation": BYTE_LIMIT,
                "record_byte_limit": RECORD_BYTES,
                "public_observer_automatically_enabled": false,
                "gpu_completion_observed": false, "display_completion_observed": false,
            }),
        );
        trace
    }

    /// Called only at the actual primary native event owner. No synthetic event is minted.
    #[track_caller]
    pub(crate) fn observed(&mut self, extent: (u32, u32), origin: &'static str) {
        if self.stopped.get() {
            return;
        }
        let changed = extent != self.last_extent;
        self.sequence += 1; // The finite process record budget bounds these counters.
        if changed {
            self.generation += 1;
            self.remaining = ATTEMPTS_PER_CHANGE;
        }
        self.last_extent = extent;
        self.pending = Some(Observation {
            sequence: self.sequence,
            generation: self.generation,
            extent,
            origin,
        });
        self.emit(
            "native_resize_observed",
            json!({
                "observation_sequence": self.sequence, "resize_generation": self.generation,
                "origin": origin, "physical_extent": [extent.0, extent.1],
                "physical_change": changed,
            }),
        );
    }

    #[track_caller]
    pub(crate) fn applied(
        &mut self,
        extent: (u32, u32),
        scale: f32,
        logical: RectF,
        configured: bool,
    ) {
        if self.stopped.get() {
            return;
        }
        // Only the exact most-recent pending observation can certify this application.
        self.applied = self.pending.take().filter(|event| event.extent == extent);
        self.emit(
            "resize_applied",
            json!({
                "observation_sequence": self.applied.map(|v| v.sequence),
                "resize_generation": self.applied.map(|v| v.generation),
                "origin": self.applied.map(|v| v.origin),
                "physical_extent": [extent.0, extent.1], "scale": scale,
                "logical_bounds": rect_value(Some(logical)),
                "resize_call_succeeded": configured,
                "positive_extent": extent.0 > 0 && extent.1 > 0,
            }),
        );
    }

    #[track_caller]
    pub(crate) fn configured(
        &self,
        surface: SurfaceId,
        extent: (u32, u32),
        result: &'static str,
        error: Option<&crate::renderer::render_target::RenderTargetError>,
        config: Option<&wgpu::SurfaceConfiguration>,
    ) {
        if surface != self.surface || self.stopped.get() {
            return;
        }
        let observation = self.pending.filter(|v| v.extent == extent);
        self.emit(
            "surface_configuration",
            json!({
                "observation_sequence": observation.map(|v| v.sequence),
                "resize_generation": observation.map(|v| v.generation),
                "physical_extent": [extent.0, extent.1], "result": result,
                "error": error.map(|v| format!("{v:?}")),
                "configuration": config.map(|config| json!({
                    "width": config.width, "height": config.height,
                    "format": format!("{:?}", config.format),
                    "present_mode": format!("{:?}", config.present_mode),
                    "alpha_mode": format!("{:?}", config.alpha_mode),
                    "desired_maximum_frame_latency": config.desired_maximum_frame_latency,
                })),
            }),
        );
    }

    #[track_caller]
    pub(crate) fn begin_attempt(
        &mut self,
        id: AppFrameAttemptId,
        extent: (u32, u32),
        scale: f32,
        constraints: Constraints,
        target_active: bool,
        root: NodeId,
    ) -> Option<NativeResizeAttempt<'_>> {
        if self.stopped.get() || self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let attempt = NativeResizeAttempt {
            trace: self,
            id,
            applied: self.applied,
            compile: Cell::new("not_observed"),
            compile_error: Cell::new(None),
            text: Cell::new(None),
            produced: Cell::new(false),
            submitted: Cell::new(false),
            presented: Cell::new(false),
            acquisition: Cell::new(None),
        };
        attempt.emit(
            "attempt_begin",
            json!({
                "physical_extent": [extent.0, extent.1], "scale": scale,
                "target_active": target_active,
                "active_root": format!("{root:?}"),
                "intended_root_constraints": {
                    "min_width": constraints.min_width, "min_height": constraints.min_height,
                    "max_width": constraints.max_width, "max_height": constraints.max_height,
                },
                "custom_viewport_metrics_observed": false,
                "custom_viewport_metrics_owner": "consumer_public_target_status",
            }),
        );
        Some(attempt)
    }

    fn record(&self, event: &str, fields: Value, location: &Location<'_>) -> Vec<u8> {
        let mut line = serde_json::to_vec(&json!({
            "trace": "hal.native_resize.v1", "event": event,
            "record_sequence": self.records.get() + 1,
            "halcyon_version": env!("CARGO_PKG_VERSION"),
            "window_id": self.window, "surface_id": self.surface.raw(),
            "native_app_observation": self.native,
            "source": {"file": location.file(), "line": location.line()},
            "fields": fields,
        }))
        .expect("native resize diagnostic contains only JSON values");
        line.push(b'\n');
        line
    }

    fn write(&self, line: &[u8]) {
        if self.writer.borrow_mut().write_all(line).is_err() {
            // A closed diagnostic pipe cannot alter rendering or create another writer.
            self.stopped.set(true);
            return;
        }
        self.records.set(self.records.get() + 1);
        self.bytes.set(self.bytes.get() + line.len());
    }

    #[track_caller]
    fn emit(&self, event: &str, fields: Value) {
        if self.stopped.get() {
            return;
        }
        let location = Location::caller();
        let line = self.record(event, fields, location);
        let reason = if self.records.get() >= RECORD_LIMIT - 1 {
            Some("record_budget")
        } else if line.len() > RECORD_BYTES {
            Some("record_size")
        } else if self.bytes.get() + line.len() > BYTE_LIMIT - TERMINAL_RESERVE {
            Some("byte_budget")
        } else {
            None
        };
        if let Some(reason) = reason {
            let terminal = self.record(
                "truncated",
                json!({
                    "reason": reason, "last_recorded_sequence": self.records.get(),
                    "complete_trace": false, "restart_required_for_more_diagnostics": true,
                }),
                location,
            );
            debug_assert!(terminal.len() <= TERMINAL_RESERVE);
            self.write(&terminal);
            self.stopped.set(true);
        } else {
            self.write(&line);
        }
    }
}

fn flag_enabled(value: Option<&std::ffi::OsStr>) -> bool {
    value.is_some_and(|value| value == "1")
}

/// Borrowed only through the synchronous canonical render call stack, never stored in renderer.
pub(crate) struct NativeResizeAttempt<'a> {
    trace: &'a NativeResizeTrace,
    id: AppFrameAttemptId,
    applied: Option<Observation>,
    compile: Cell<&'static str>,
    compile_error: Cell<Option<&'static str>>,
    text: Cell<Option<SurfaceTextRealization>>,
    produced: Cell<bool>,
    submitted: Cell<bool>,
    presented: Cell<bool>,
    acquisition: Cell<Option<&'static str>>,
}

impl NativeResizeAttempt<'_> {
    #[track_caller]
    fn emit(&self, event: &str, mut fields: Value) {
        if self.trace.stopped.get() {
            return;
        }
        let fields = fields.as_object_mut().expect("diagnostic event object");
        fields.insert("attempt_id".into(), json!(format!("{:?}", self.id)));
        fields.insert("attempt_sequence".into(), json!(self.id.sequence()));
        fields.insert(
            "applied_observation_sequence".into(),
            json!(self.applied.map(|v| v.sequence)),
        );
        fields.insert(
            "applied_resize_generation".into(),
            json!(self.applied.map(|v| v.generation)),
        );
        self.trace
            .emit(event, Value::Object(std::mem::take(fields)));
    }

    #[track_caller]
    pub(crate) fn layout(&self, rect: Option<RectF>, absolute: Option<RectF>, clip: Option<RectF>) {
        self.emit("root_after_scene_build", json!({
            "final_geometry_observed": rect.is_some() && absolute.is_some() && clip.is_some(),
            "root_layout_rect": rect_value(rect), "root_absolute_paint_rect": rect_value(absolute),
            "root_viewport": rect_value(clip),
        }));
    }

    #[track_caller]
    pub(crate) fn compiled(&self, plan: &MultiTargetDrawPlan) {
        self.compile.set("Compiled");
        self.text
            .set(plan.text_realization(self.trace.surface).copied());
        self.emit(
            "compile",
            json!({
                "primary_target_in_plan": plan.get_target(self.trace.surface).is_some(),
                "text_result": text_value(self.text.get()),
            }),
        );
    }

    pub(crate) fn unavailable(&self, outcome: &AppFrameCompileOutcome) {
        self.compile.set(match outcome {
            AppFrameCompileOutcome::Compiled => "Compiled",
            AppFrameCompileOutcome::SceneUnchanged => "SceneUnchanged",
            AppFrameCompileOutcome::LayoutDeferred => "LayoutDeferred",
            AppFrameCompileOutcome::NoTargets => "NoTargets",
            AppFrameCompileOutcome::Failed(error) => {
                self.compile_error.set(Some(surface_error(error)));
                "Failed"
            }
        });
    }

    #[track_caller]
    pub(crate) fn acquire(&self, surface: SurfaceId, result: Result<(), &wgpu::SurfaceError>) {
        if surface != self.trace.surface {
            return;
        }
        let result = match result {
            Ok(()) => "Success",
            Err(error) => surface_error(error),
        };
        self.acquisition.set(Some(result));
        self.emit("surface_acquire", json!({"result": result}));
    }

    #[track_caller]
    pub(crate) fn stage(&self, surface: Option<SurfaceId>, stage: &'static str) {
        if surface.is_some_and(|surface| surface != self.trace.surface) {
            return;
        }
        self.emit(
            "output_stage",
            json!({
                "stage": stage, "scope": if surface.is_some() { "surface" } else { "attempt" },
            }),
        );
    }

    #[track_caller]
    pub(crate) fn produced(&self, surface: SurfaceId) {
        if surface != self.trace.surface {
            return;
        }
        self.produced.set(true);
        self.emit("output_produced", json!({"output_produced": true}));
    }

    #[track_caller]
    pub(crate) fn submitted(&self, surface: SurfaceId) {
        if surface != self.trace.surface {
            return;
        }
        self.submitted.set(true);
        self.presented.set(true);
        self.emit(
            "submit_present_called",
            json!({
                "submitted": true, "presented_called": true,
                "gpu_completion_observed": false, "display_completion_observed": false,
            }),
        );
    }

    #[track_caller]
    pub(crate) fn finish(&self, receipt: Option<&AppFrameRealization>) {
        // Observe the existing receipt only when the caller actually created it.
        // HAL361 observer availability/absence and latest-only publication are untouched.
        let canonical = receipt.map(|receipt| {
            json!({
                "attempt_id": format!("{:?}", receipt.attempt_id()),
                "compile_outcome": format!("{:?}", receipt.compile_outcome()),
                "surface": receipt.surface(self.trace.surface).map(|surface| json!({
                    "text_result": text_value(surface.text_realization().copied()),
                    "output_produced": surface.output_produced(), "submitted": surface.submitted(),
                    "presented_called": surface.presented_called(),
                })),
            })
        });
        self.emit(
            "attempt_end",
            json!({
                "compile_outcome": self.compile.get(), "compile_error": self.compile_error.get(),
                "text_result": text_value(self.text.get()), "acquisition": self.acquisition.get(),
                "output_produced": self.produced.get(), "submitted": self.submitted.get(),
                "presented_called": self.presented.get(),
                "canonical_receipt_observed": receipt.is_some(), "canonical_receipt": canonical,
                "gpu_completion_observed": false, "display_completion_observed": false,
            }),
        );
    }
}

fn rect_value(rect: Option<RectF>) -> Value {
    rect.map_or(Value::Null, |rect| {
        json!({
            "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height,
            "finite": ([rect.x, rect.y, rect.width, rect.height].iter().all(|v| v.is_finite())),
        })
    })
}

fn text_value(text: Option<SurfaceTextRealization>) -> Value {
    text.map_or(Value::Null, |text| {
        json!({
            "surface_id": text.surface_id().raw(), "frame_epoch": text.frame_epoch().value(),
            "outcome": format!("{:?}", text.outcome()),
        })
    })
}

fn surface_error(error: &wgpu::SurfaceError) -> &'static str {
    match error {
        wgpu::SurfaceError::Lost => "Lost",
        wgpu::SurfaceError::Outdated => "Outdated",
        wgpu::SurfaceError::Timeout => "Timeout",
        wgpu::SurfaceError::OutOfMemory => "OutOfMemory",
        wgpu::SurfaceError::Other => "Other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::frame_realization::{AppFrameAttempts, AppFrameRecorder};
    use std::rc::Rc;

    #[derive(Clone, Default)]
    struct Capture(Rc<RefCell<Vec<u8>>>);

    impl Write for Capture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl Capture {
        fn records(&self) -> Vec<Value> {
            self.0
                .borrow()
                .split(|byte| *byte == b'\n')
                .filter(|line| !line.is_empty())
                .map(|line| serde_json::from_slice(line).unwrap())
                .collect()
        }
    }

    fn fixture() -> (NativeResizeTrace, Capture, SurfaceId) {
        let capture = Capture::default();
        let surface = SurfaceId::test_id(361);
        let trace = NativeResizeTrace::new(
            "unit-test-not-a-native-window".into(),
            surface,
            (800, 600),
            false,
            Box::new(capture.clone()),
        );
        (trace, capture, surface)
    }

    fn begin(
        trace: &mut NativeResizeTrace,
        id: AppFrameAttemptId,
    ) -> Option<NativeResizeAttempt<'_>> {
        trace.begin_attempt(
            id,
            (1200, 800),
            2.0,
            Constraints::new(600.0, 600.0, 400.0, 400.0),
            true,
            NodeId(0),
        )
    }

    fn apply(trace: &mut NativeResizeTrace, extent: (u32, u32)) {
        trace.applied(
            extent,
            2.0,
            RectF::new(0.0, 0.0, extent.0 as f32 / 2.0, extent.1 as f32 / 2.0),
            true,
        );
    }

    #[test]
    fn native_resize_trace_requires_exact_opt_in_and_real_extent_change() {
        for value in [None, Some("0"), Some("true"), Some("01"), Some("1 ")] {
            assert!(!flag_enabled(value.map(std::ffi::OsStr::new)));
        }
        assert!(flag_enabled(Some(std::ffi::OsStr::new("1"))));
        let (mut trace, capture, _) = fixture();
        let mut attempts = AppFrameAttempts::new();
        assert!(begin(&mut trace, attempts.next()).is_none());
        trace.observed((800, 600), "unit_test_same_size");
        apply(&mut trace, (800, 600));
        assert!(begin(&mut trace, attempts.next()).is_none());
        let records = capture.records();
        assert!(!records.iter().any(|r| r["event"] == "attempt_begin"));
        assert!(records.iter().all(|r| r["native_app_observation"] == false));
        assert_eq!(
            records[0]["fields"]["public_observer_automatically_enabled"],
            false
        );
    }

    #[test]
    fn native_resize_trace_coalesces_exact_event_generation_and_bounds_attempts() {
        let (mut trace, capture, _) = fixture();
        let mut attempts = AppFrameAttempts::new();
        trace.observed((1000, 700), "unit_test_resize");
        trace.observed((1200, 800), "unit_test_resize");
        apply(&mut trace, (1200, 800));
        for index in 0..ATTEMPTS_PER_CHANGE {
            if index == 1 {
                trace.observed((1200, 800), "unit_test_duplicate");
                apply(&mut trace, (1200, 800));
            }
            let attempt = begin(&mut trace, attempts.next()).unwrap();
            attempt.unavailable(&AppFrameCompileOutcome::SceneUnchanged);
            attempt.finish(None);
        }
        assert!(begin(&mut trace, attempts.next()).is_none());
        trace.observed((800, 600), "unit_test_restore");
        apply(&mut trace, (800, 600));
        begin(&mut trace, attempts.next()).unwrap().finish(None);
        let records = capture.records();
        let frames: Vec<_> = records
            .iter()
            .filter(|r| r["event"] == "attempt_begin")
            .collect();
        assert_eq!(frames.len(), 33);
        assert_eq!(frames[0]["fields"]["applied_observation_sequence"], 2);
        assert_eq!(frames[0]["fields"]["applied_resize_generation"], 2);
        assert_eq!(frames[1]["fields"]["applied_observation_sequence"], 3);
        assert_eq!(frames[1]["fields"]["applied_resize_generation"], 2);
        assert_eq!(frames[32]["fields"]["applied_resize_generation"], 3);
        assert_eq!(frames[0]["fields"]["scale"], 2.0);
        assert_eq!(
            frames[0]["fields"]["intended_root_constraints"]["max_width"],
            600.0
        );
        assert!(
            records
                .iter()
                .filter(|r| r["event"] == "native_resize_observed")
                .all(|r| r["fields"].get("attempt_id").is_none())
        );
        for (index, record) in records.iter().enumerate() {
            assert_eq!(record["record_sequence"], index + 1);
            assert!(record["source"]["line"].as_u64().unwrap() > 0);
        }
    }

    #[test]
    fn native_resize_trace_zero_positive_configuration_and_no_invented_association() {
        let (mut trace, capture, surface) = fixture();
        trace.observed((0, 600), "unit_test_zero");
        trace.configured(surface, (0, 600), "zero_extent_not_configured", None, None);
        apply(&mut trace, (0, 600));
        trace.observed((1200, 800), "unit_test_positive");
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Bgra8UnormSrgb,
            width: 1200,
            height: 800,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        trace.configured(surface, (1200, 800), "configured", None, Some(&config));
        apply(&mut trace, (1200, 800));
        // A mismatching application cannot borrow some older event's identity.
        apply(&mut trace, (1199, 800));
        let mut attempts = AppFrameAttempts::new();
        begin(&mut trace, attempts.next()).unwrap().finish(None);
        let records = capture.records();
        let configurations: Vec<_> = records
            .iter()
            .filter(|r| r["event"] == "surface_configuration")
            .collect();
        assert_eq!(configurations.len(), 2);
        assert_eq!(
            configurations[0]["fields"]["result"],
            "zero_extent_not_configured"
        );
        assert!(configurations[0]["fields"]["configuration"].is_null());
        assert_eq!(
            configurations[1]["fields"]["configuration"]["format"],
            "Bgra8UnormSrgb"
        );
        assert_eq!(configurations[1]["fields"]["resize_generation"], 2);
        assert!(records.last().unwrap()["fields"]["applied_resize_generation"].is_null());
    }

    #[test]
    fn native_resize_trace_acquisition_tags_and_existing_receipt_preserve_exact_attempt() {
        let (mut trace, capture, surface) = fixture();
        let other = SurfaceId::test_id(362);
        trace.observed((1200, 800), "unit_test_resize");
        apply(&mut trace, (1200, 800));
        let mut attempts = AppFrameAttempts::new();
        for (result, expected) in [
            (Ok(()), "Success"),
            (Err(wgpu::SurfaceError::Lost), "Lost"),
            (Err(wgpu::SurfaceError::Outdated), "Outdated"),
            (Err(wgpu::SurfaceError::Timeout), "Timeout"),
            (Err(wgpu::SurfaceError::OutOfMemory), "OutOfMemory"),
            (Err(wgpu::SurfaceError::Other), "Other"),
        ] {
            let id = attempts.next();
            let attempt = begin(&mut trace, id).unwrap();
            attempt.acquire(other, Ok(()));
            attempt.produced(other);
            attempt.submitted(other);
            attempt.stage(Some(other), "must_not_be_attributed_to_primary");
            attempt.acquire(surface, result.as_ref().map(|_| ()));
            let outcome = AppFrameCompileOutcome::SceneUnchanged;
            attempt.unavailable(&outcome);
            let mut recorder = AppFrameRecorder::new(id, [surface, other].into_iter());
            recorder.unavailable(outcome);
            let receipt = recorder.finish();
            attempt.finish(Some(&receipt));
            let records = capture.records();
            let end = records.last().unwrap();
            assert_eq!(end["fields"]["acquisition"], expected);
            assert_eq!(end["fields"]["attempt_id"], format!("{id:?}"));
            assert_eq!(
                end["fields"]["canonical_receipt"]["attempt_id"],
                end["fields"]["attempt_id"]
            );
            for flag in ["output_produced", "submitted", "presented_called"] {
                assert_eq!(end["fields"][flag], false);
                assert_eq!(end["fields"]["canonical_receipt"]["surface"][flag], false);
            }
            assert!(end["fields"]["text_result"].is_null());
            assert_eq!(receipt.attempt_id(), id);
            assert_eq!(receipt.surfaces().len(), 2);
        }
        assert_eq!(
            capture
                .records()
                .iter()
                .filter(|r| r["event"] == "surface_acquire")
                .count(),
            6
        );
        assert!(
            !capture
                .records()
                .iter()
                .any(|r| r["event"] == "output_stage")
        );
    }

    #[test]
    fn native_resize_trace_absence_and_submission_do_not_claim_completion() {
        let context = crate::core::app::AppContext::new(crate::core::theme::Theme::default());
        assert!(context.frame_realization_observer().is_none());
        let (mut trace, capture, surface) = fixture();
        trace.observed((1200, 800), "unit_test_resize");
        apply(&mut trace, (1200, 800));
        let id = AppFrameAttempts::new().next();
        let attempt = begin(&mut trace, id).unwrap();
        attempt.layout(None, None, None);
        attempt.produced(surface);
        attempt.stage(Some(surface), "submission_rejected");
        attempt.finish(None);
        let rejected = capture.records().last().unwrap().clone();
        assert_eq!(rejected["fields"]["output_produced"], true);
        assert_eq!(rejected["fields"]["submitted"], false);
        attempt.submitted(surface);
        attempt.finish(None);
        let records = capture.records();
        let end = records.last().unwrap();
        assert_eq!(end["fields"]["submitted"], true);
        assert_eq!(end["fields"]["presented_called"], true);
        assert_eq!(end["fields"]["canonical_receipt_observed"], false);
        assert!(end["fields"]["canonical_receipt"].is_null());
        assert_eq!(end["fields"]["gpu_completion_observed"], false);
        assert_eq!(end["fields"]["display_completion_observed"], false);
        assert!(context.frame_realization_observer().is_none());
    }

    #[test]
    fn native_resize_trace_total_record_byte_and_record_size_limits_truncate_once() {
        for (size, expected) in [
            (0, "record_budget"),
            (2800, "byte_budget"),
            (4096, "record_size"),
        ] {
            let (trace, capture, _) = fixture();
            for _ in 0..RECORD_LIMIT + 2 {
                if trace.stopped.get() {
                    break;
                }
                trace.emit("unit_test_budget", json!({"payload": "x".repeat(size)}));
            }
            assert!(trace.stopped.get());
            let before = capture.0.borrow().len();
            trace.emit("must_not_write", json!({}));
            assert_eq!(capture.0.borrow().len(), before);
            assert!(before <= BYTE_LIMIT);
            let records = capture.records();
            assert!(records.len() <= RECORD_LIMIT);
            assert_eq!(
                records.iter().filter(|r| r["event"] == "truncated").count(),
                1
            );
            let last = records.last().unwrap();
            assert_eq!(last["fields"]["reason"], expected);
            assert_eq!(last["fields"]["complete_trace"], false);
            assert_eq!(trace.records.get(), records.len());
            assert_eq!(trace.bytes.get(), before);
            assert!(
                capture
                    .0
                    .borrow()
                    .split(|b| *b == b'\n')
                    .all(|line| line.len() < RECORD_BYTES)
            );
        }
    }

    #[test]
    fn native_resize_trace_closed_stderr_disables_only_diagnostics() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let mut trace = NativeResizeTrace::new(
            "unit-test".into(),
            SurfaceId::test_id(361),
            (800, 600),
            false,
            Box::new(Closed),
        );
        trace.observed((1200, 800), "unit_test_resize");
        assert!(trace.stopped.get());
        assert_eq!(trace.records.get(), 0);
        assert!(begin(&mut trace, AppFrameAttempts::new().next()).is_none());
    }

    #[test]
    fn native_resize_trace_real_renderer_zero_positive_and_error_keep_untraced_contract() {
        let mut renderer =
            pollster::block_on(crate::renderer::wgpu_renderer::WgpuRenderer::new_headless())
                .expect("resize diagnostic owner proof requires the existing GPU test interface");
        let (mut trace, capture, surface) = fixture();
        let control = SurfaceId::test_id(362);
        for id in [surface, control] {
            renderer
                .register_headless_render_target(id, (800, 600), 2.0)
                .unwrap();
        }
        for extent in [(0, 600), (1200, 800), (800, 600)] {
            trace.observed(extent, "unit_test_headless_not_winit");
            renderer
                .resize_render_target_traced(surface, extent, Some(&trace))
                .unwrap();
            renderer.resize_render_target(control, extent).unwrap();
            apply(&mut trace, extent);
            let positive = extent.0 > 0 && extent.1 > 0;
            for id in [surface, control] {
                assert_eq!(renderer.target_has_active_extent(id), positive);
                assert_eq!(renderer.custom_render_target_snapshot(id).is_ok(), positive);
            }
        }
        renderer.unregister_render_target(surface).unwrap();
        let error = renderer.resize_render_target_traced(surface, (800, 600), Some(&trace));
        assert!(
            matches!(error, Err(crate::renderer::render_target::RenderTargetError::NotRegistered { surface_id }) if surface_id == surface)
        );
        let records = capture.records();
        let configurations: Vec<_> = records
            .iter()
            .filter(|r| r["event"] == "surface_configuration")
            .collect();
        assert_eq!(configurations.len(), 4);
        assert_eq!(
            configurations[0]["fields"]["result"],
            "zero_extent_not_configured"
        );
        assert_eq!(configurations[1]["fields"]["result"], "configured");
        assert_eq!(configurations[1]["fields"]["configuration"]["width"], 1200);
        assert_eq!(configurations[1]["fields"]["configuration"]["height"], 800);
        assert_eq!(configurations[2]["fields"]["configuration"]["width"], 800);
        assert_eq!(configurations[3]["fields"]["result"], "observe_size_failed");
        assert!(!records.iter().any(|r| r["event"] == "surface_acquire"));
        assert!(records.iter().all(|r| r["native_app_observation"] == false));
    }
}
