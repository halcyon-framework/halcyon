//! Isolated real-macOS evidence capture for SPEC-HAL-362 §§10.1 and 12.2.
//! It deliberately bypasses capability admission; no production lease is opened.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use core_graphics::event::CGEvent;
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use serde_json::{Value, json};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, DeviceEvents, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowAttributes};

use crate::core::event::{
    FusedInputEvent, GestureCandidateId, GestureSessionId, InteractionDomainId, PointerButton,
    PointerDevice, PointerId, RawInputEvent, WindowId,
};
use crate::core::input_fusion::InputFusion;
use crate::core::math::Point;
use crate::core::relative_pointer::{
    CursorRestorePolicy, RelativePointerIngressGate, RelativePointerLeaseBinding,
    RelativePointerLeaseIdAllocator, RelativePointerNormalizationEpoch,
};
use crate::platform::relative_pointer::RelativePointerPlatform;
use crate::platform::relative_pointer_macos::{
    MacOsRelativePointerPlatform, relative_motion_from_device_event,
};
use crate::utils::id::TreeWidgetId;

#[path = "relative_pointer_macos_conformance_analysis.rs"]
mod analysis;

const WINDOW_ID: WindowId = WindowId::PRIMARY;

struct Harness {
    log: File,
    records: Vec<Value>,
    progress: analysis::CaptureProgress,
    last_guidance: String,
    started: Instant,
    sequence: u64,
    window: Option<Arc<Window>>,
    platform: Option<MacOsRelativePointerPlatform<Arc<Window>>>,
    fusion: InputFusion,
    lease_ids: RelativePointerLeaseIdAllocator,
    gate: Option<RelativePointerIngressGate>,
    anchor: Option<Point>,
    anchor_monitor: Option<MonitorHandle>,
    anchor_scale: f64,
    focused: bool,
    last_absolute: Option<Point>,
    quartz_source: Option<CGEventSource>,
    fatal: Option<String>,
}

impl Harness {
    fn new(log: File) -> Self {
        Self {
            log,
            records: Vec::new(),
            progress: analysis::CaptureProgress::default(),
            last_guidance: String::new(),
            started: Instant::now(),
            sequence: 0,
            window: None,
            platform: None,
            fusion: InputFusion::new(),
            lease_ids: RelativePointerLeaseIdAllocator::new(),
            gate: None,
            anchor: None,
            anchor_monitor: None,
            anchor_scale: 0.0,
            focused: false,
            last_absolute: None,
            quartz_source: CGEventSource::new(CGEventSourceStateID::CombinedSessionState).ok(),
            fatal: None,
        }
    }

    fn record(&mut self, kind: &str, detail: Value) {
        self.sequence += 1;
        let line = json!({
            "sequence": self.sequence,
            "elapsed_ms": self.started.elapsed().as_secs_f64() * 1000.0,
            "kind": kind,
            "detail": detail,
        });
        if let Err(error) = writeln!(self.log, "{line}") {
            let message = format!("conformance log write failed: {error}");
            eprintln!("{message}");
            self.fatal = Some(message);
        }
        let show_guidance = kind != "exit"
            && !(kind == "cleanup"
                && matches!(
                    line["detail"]["reason"].as_str(),
                    Some("shutdown" | "capture_aborted" | "event_loop_exit")
                ));
        self.progress.observe(&line);
        self.records.push(line);
        if show_guidance {
            let current_scale = self
                .window
                .as_ref()
                .and_then(|window| analysis::known_scale(window.scale_factor()));
            let next = self
                .progress
                .next_action(self.gate.is_some(), current_scale);
            let guidance = format!("COVERAGE {}\nNEXT {next}", self.progress.summary());
            if guidance != self.last_guidance {
                println!("{guidance}");
                if let Some(window) = self.window.as_ref() {
                    window.set_title(&format!("SPEC-HAL-362 | {next}"));
                }
                self.last_guidance = guidance;
            }
        }
    }

    fn display(&self) -> Value {
        let Some(window) = self.window.as_ref() else {
            return Value::Null;
        };
        let monitor = window.current_monitor().map(|monitor| {
            let position = monitor.position();
            let size = monitor.size();
            json!({
                "name": monitor.name(),
                "origin_physical": [position.x, position.y],
                "size_physical": [size.width, size.height],
                "scale": monitor.scale_factor(),
            })
        });
        json!({
            "window_scale": window.scale_factor(),
            "window_size_physical": [window.inner_size().width, window.inner_size().height],
            "monitor": monitor,
        })
    }

    fn quartz_location(&self) -> Option<[f64; 2]> {
        let event = CGEvent::new(self.quartz_source.as_ref()?.clone()).ok()?;
        let location = event.location();
        Some([location.x, location.y])
    }

    fn fused_detail(out: &[FusedInputEvent]) -> Value {
        let relative: Vec<[f32; 2]> = out
            .iter()
            .filter_map(|event| match event {
                FusedInputEvent::RelativePointerMotion { delta, .. } => {
                    Some([delta.x(), delta.y()])
                }
                _ => None,
            })
            .collect();
        let absolute_count = out
            .iter()
            .filter(|event| matches!(event, FusedInputEvent::PointerMove { .. }))
            .count();
        json!({"relative_deltas": relative, "absolute_move_count": absolute_count})
    }

    fn acquire(&mut self) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        if self.gate.is_some() {
            let result = self
                .platform
                .as_mut()
                .expect("window has platform")
                .acquire(WINDOW_ID);
            self.record(
                "lock_attempt",
                json!({
                    "result": format!("{result:?}"),
                    "already_locked": true,
                    "display": self.display(),
                }),
            );
            return;
        }
        let scale = window.scale_factor();
        let size = window.inner_size();
        let valid_anchor = self.last_absolute.is_some_and(|anchor| {
            anchor.x.is_finite()
                && anchor.y.is_finite()
                && anchor.x >= 0.0
                && anchor.y >= 0.0
                && (anchor.x as f64) < size.width as f64 / scale
                && (anchor.y as f64) < size.height as f64 / scale
        });
        if !self.focused || !valid_anchor {
            self.record(
                "lock_precondition_failed",
                json!({
                    "focused": self.focused,
                    "has_window_local_anchor": valid_anchor,
                }),
            );
            return;
        }
        let anchor = self.last_absolute.expect("valid anchor checked above");
        let monitor = window.current_monitor();
        let result = self
            .platform
            .as_mut()
            .expect("window has platform")
            .acquire(WINDOW_ID);
        self.record(
            "lock_attempt",
            json!({
                "result": format!("{result:?}"),
                "already_locked": self.gate.is_some(),
                "display": self.display(),
            }),
        );
        if result.is_err() {
            return;
        }
        let hide_result = self
            .platform
            .as_mut()
            .expect("window has platform")
            .hide_cursor(WINDOW_ID);
        self.record(
            "hide_attempt",
            json!({"result": format!("{hide_result:?}")}),
        );
        if hide_result.is_err() {
            self.cleanup("hide_failed", false);
            return;
        }

        let lease_id = self
            .lease_ids
            .mint()
            .expect("diagnostic lease ID exhausted");
        let epoch = RelativePointerNormalizationEpoch::new(1).expect("nonzero epoch");
        let session = GestureSessionId(1);
        let binding = RelativePointerLeaseBinding::try_new(
            lease_id,
            WINDOW_ID,
            InteractionDomainId::PRIMARY,
            PointerId::MOUSE,
            session,
            GestureCandidateId { session, local: 1 },
            TreeWidgetId(1),
            PointerButton::Primary,
            CursorRestorePolicy::DownAnchor,
            Some(anchor),
            epoch,
        )
        .expect("valid diagnostic ingress binding");
        self.gate = Some(RelativePointerIngressGate::from_binding(&binding));
        self.anchor = Some(anchor);
        self.anchor_monitor = monitor;
        self.anchor_scale = scale;
        self.record("lock_active", json!({
            "diagnostic_gate_only": true,
            "anchor_logical": [anchor.x, anchor.y],
            "lease_id": lease_id.get(),
            "window_scale": scale,
            "quartz_location": self.quartz_location(),
            "support": format!("{:?}", self.platform.as_ref().expect("window has platform").support(WINDOW_ID)),
        }));
    }

    fn cleanup(&mut self, reason: &str, request_restore: bool) {
        let lease_id = self.gate.map(|gate| gate.lease_id().get());
        let was_active = self.gate.take().is_some();
        let mut flushed = Vec::new();
        self.fusion.flush(&mut flushed);
        let safe_restore = request_restore
            && was_active
            && self.focused
            && self.anchor.is_some()
            && self.anchor_monitor.is_some()
            && self.window.as_ref().is_some_and(|window| {
                window.current_monitor() == self.anchor_monitor
                    && window.scale_factor() == self.anchor_scale
            });
        let mut operations = Vec::new();
        let restore = if safe_restore {
            Some(
                self.platform
                    .as_mut()
                    .expect("active lock has platform")
                    .restore_cursor(WINDOW_ID, self.anchor.expect("safe anchor")),
            )
        } else {
            None
        };
        if let Some(result) = restore.as_ref() {
            operations.push(json!({"operation": "restore", "result": format!("{result:?}")}));
        }
        let release = self
            .platform
            .as_mut()
            .map(|platform| platform.release(WINDOW_ID));
        if let Some(result) = release.as_ref() {
            operations.push(json!({"operation": "release", "result": format!("{result:?}")}));
        }
        let show = self
            .platform
            .as_mut()
            .map(|platform| platform.show_cursor(WINDOW_ID));
        if let Some(result) = show.as_ref() {
            operations.push(json!({"operation": "show", "result": format!("{result:?}")}));
        }
        self.record(
            "cleanup",
            json!({
                "reason": reason,
                "lease_id": lease_id,
                "was_active": was_active,
                "restore_requested": request_restore,
                "restore_safe": safe_restore,
                "restore_result": restore.map(|result| format!("{result:?}")),
                "release_result": release.map(|result| format!("{result:?}")),
                "show_result": show.map(|result| format!("{result:?}")),
                "operations": operations,
                "flushed": Self::fused_detail(&flushed),
                "quartz_location_after": self.quartz_location(),
                "display": self.display(),
            }),
        );
        self.anchor = None;
        self.anchor_monitor = None;
        self.anchor_scale = 0.0;
        self.last_absolute = None;
    }

    fn absolute_motion(&mut self, physical: winit::dpi::PhysicalPosition<f64>) {
        let scale = self.window.as_ref().expect("window exists").scale_factor();
        let logical = Point::new((physical.x / scale) as f32, (physical.y / scale) as f32);
        let delta = self.last_absolute.map_or((0.0, 0.0), |previous| {
            (logical.x - previous.x, logical.y - previous.y)
        });
        self.last_absolute = Some(logical);
        let mut out = Vec::new();
        self.fusion.process_raw_with_relative_ingress(
            RawInputEvent::PointerMoved {
                window_id: WINDOW_ID,
                time: Instant::now(),
                device: PointerDevice::Mouse,
                position: logical,
                delta,
            },
            self.gate.as_ref(),
            &mut out,
        );
        self.fusion.flush(&mut out);
        self.record(
            "cursor_moved",
            json!({
                "physical_window": [physical.x, physical.y],
                "logical_window": [logical.x, logical.y],
                "logical_delta": [delta.0, delta.1],
                "window_scale": scale,
                "locked": self.gate.is_some(),
                "focused": self.focused,
                "lease_id": self.gate.map(|gate| gate.lease_id().get()),
                "fused": Self::fused_detail(&out),
                "quartz_location": self.quartz_location(),
            }),
        );
    }

    fn device_motion(&mut self, delta: (f64, f64)) {
        let gate = self.gate;
        let focused_window = self.focused.then_some(WINDOW_ID);
        let raw = relative_motion_from_device_event(
            gate,
            focused_window,
            WINDOW_ID,
            delta,
            Instant::now(),
        );
        let normalized = raw.as_ref().and_then(|raw| match raw {
            RawInputEvent::RelativePointerMotion { delta, .. } => Some([delta.0, delta.1]),
            _ => None,
        });
        let mut out = Vec::new();
        if let Some(raw) = raw {
            self.fusion
                .process_raw_with_relative_ingress(raw, gate.as_ref(), &mut out);
            self.fusion.flush(&mut out);
        }
        self.record(
            "device_mouse_motion",
            json!({
                "native_delta": [delta.0, delta.1],
                "normalized_logical_delta": normalized,
                "locked": gate.is_some(),
                "lease_id": gate.map(|gate| gate.lease_id().get()),
                "focused": self.focused,
                "window_scale": self.window.as_ref().map(|window| window.scale_factor()),
                "quartz_location": self.quartz_location(),
                "last_window_absolute_logical": self.last_absolute.map(|point| [point.x, point.y]),
                "fused": Self::fused_detail(&out),
            }),
        );
    }

    fn mark_edge(&mut self, edge: &str) {
        self.record(
            "edge_probe",
            json!({
                "edge": edge,
                "locked": self.gate.is_some(),
                "lease_id": self.gate.map(|gate| gate.lease_id().get()),
                "window_scale": self.window.as_ref().map(|window| window.scale_factor()),
                "quartz_location": self.quartz_location(),
            }),
        );
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        if let Some(platform) = self.platform.as_mut() {
            let _ = platform.release(WINDOW_ID);
            let _ = platform.show_cursor(WINDOW_ID);
        }
    }
}

impl ApplicationHandler for Harness {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = WindowAttributes::default()
            .with_title("SPEC-HAL-362 macOS conformance: guided capture; Q finish, Z abort")
            .with_inner_size(PhysicalSize::new(900_u32, 600_u32));
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => {
                self.fatal = Some(format!("window creation failed: {error}"));
                self.record(
                    "window_creation_failed",
                    json!({"error": error.to_string()}),
                );
                event_loop.exit();
                return;
            }
        };
        self.platform = Some(MacOsRelativePointerPlatform::new(WINDOW_ID, window.clone()));
        self.window = Some(window);
        self.record("window_created", json!({
            "display": self.display(),
            "quartz_source_available": self.quartz_source.is_some(),
            "support": format!("{:?}", self.platform.as_ref().expect("created platform").support(WINDOW_ID)),
        }));
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        if self
            .window
            .as_ref()
            .is_none_or(|window| window.id() != window_id)
        {
            return;
        }
        match event {
            WindowEvent::CloseRequested => {
                self.cleanup("window_destroy", false);
                self.record("window_destroy", json!({}));
                self.platform = None;
                self.window = None;
                self.focused = false;
                self.resumed(event_loop);
            }
            WindowEvent::Focused(focused) => {
                let mut out = Vec::new();
                self.fusion.process_raw_with_relative_ingress(
                    RawInputEvent::FocusChanged {
                        window_id: WINDOW_ID,
                        time: Instant::now(),
                        focused,
                    },
                    self.gate.as_ref(),
                    &mut out,
                );
                self.fusion.flush(&mut out);
                self.focused = focused;
                if !focused {
                    self.last_absolute = None;
                }
                self.record(
                    "focus_changed",
                    json!({
                        "focused": focused,
                        "fused": Self::fused_detail(&out),
                    }),
                );
                if !focused {
                    self.cleanup("focus_loss_or_app_switch", false);
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.absolute_motion(position),
            WindowEvent::CursorLeft { .. } => {
                self.record("cursor_left_window", json!({"locked": self.gate.is_some()}));
                self.last_absolute = None;
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.last_absolute = None;
                self.record(
                    "scale_changed",
                    json!({
                        "new_scale": scale_factor,
                        "display": self.display(),
                    }),
                );
                if self.gate.is_some() {
                    self.cleanup("scale_changed", false);
                }
            }
            WindowEvent::Moved(position) => {
                self.last_absolute = None;
                self.record(
                    "window_moved",
                    json!({
                        "outer_position_physical": [position.x, position.y],
                        "display": self.display(),
                    }),
                );
                if self.gate.is_some()
                    && self
                        .window
                        .as_ref()
                        .is_some_and(|window| window.current_monitor() != self.anchor_monitor)
                {
                    self.cleanup("monitor_changed", false);
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyL) => self.acquire(),
                    PhysicalKey::Code(KeyCode::Digit1) => self.mark_edge("left"),
                    PhysicalKey::Code(KeyCode::Digit2) => self.mark_edge("right"),
                    PhysicalKey::Code(KeyCode::Digit3) => self.mark_edge("top"),
                    PhysicalKey::Code(KeyCode::Digit4) => self.mark_edge("bottom"),
                    PhysicalKey::Code(KeyCode::KeyR) => self.cleanup("down_anchor_restore", true),
                    PhysicalKey::Code(KeyCode::KeyU) => self.cleanup("explicit_release", false),
                    PhysicalKey::Code(KeyCode::KeyX) => {
                        self.cleanup("simulated_owner_unmount", false)
                    }
                    PhysicalKey::Code(KeyCode::KeyD) => {
                        self.cleanup("window_destroy", false);
                        self.record("window_destroy", json!({"keyboard_triggered": true}));
                        self.platform = None;
                        self.window = None;
                        self.focused = false;
                        self.resumed(event_loop);
                    }
                    PhysicalKey::Code(KeyCode::KeyQ) => {
                        if self.progress.ready_for_shutdown() && self.gate.is_some() {
                            self.cleanup("shutdown", false);
                            event_loop.exit();
                        } else {
                            let current_scale = self
                                .window
                                .as_ref()
                                .and_then(|window| analysis::known_scale(window.scale_factor()));
                            println!(
                                "Capture incomplete. NEXT {}",
                                self.progress
                                    .next_action(self.gate.is_some(), current_scale)
                            );
                        }
                    }
                    PhysicalKey::Code(KeyCode::KeyZ) => {
                        self.cleanup("capture_aborted", false);
                        event_loop.exit();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta } = event {
            self.device_motion(delta);
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.cleanup("suspended", false);
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.cleanup("event_loop_exit", false);
        self.record("exit", json!({"fatal": self.fatal}));
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let directory = std::env::current_dir()?.join("target/relative_pointer_macos_conformance");
    fs::create_dir_all(&directory)?;
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let path: PathBuf = directory.join(format!("{timestamp}.jsonl"));
    let log = File::create(&path)?;
    println!("SPEC-HAL-362 native evidence: {}", path.display());
    println!(
        "Follow COVERAGE/NEXT in this terminal. L lock; 1-4 mark left/right/top/bottom edges; R restore; U release; X simulated unmount; D destroy/recreate; Cmd-Tab focus switch; Q finish when covered; Z abort incomplete capture."
    );

    let event_loop = EventLoop::new()?;
    event_loop.listen_device_events(DeviceEvents::Always);
    let mut harness = Harness::new(log);
    harness.record("start", json!({
        "spec": "SPEC-HAL-362",
        "native_backend": "macOS/winit 0.30.12",
        "production_capability_enabled": false,
        "quartz_location_unit": "CGEvent global display coordinates; recorded without conversion",
    }));
    event_loop.run_app(&mut harness)?;
    let verdicts = analysis::analyze(&harness.records);
    let report_path = path.with_extension("verdict.json");
    fs::write(&report_path, serde_json::to_vec_pretty(&verdicts)?)?;
    println!("SPEC-HAL-362 verdict: {}", report_path.display());
    let failures: Vec<_> = verdicts
        .iter()
        .filter(|verdict| verdict.status == "FAIL")
        .map(|verdict| verdict.requirement)
        .collect();
    if failures.is_empty() {
        println!("Automated checks found no FAIL.");
    } else {
        println!("Automated FAIL: {}", failures.join(", "));
    }
    if harness.progress.complete() {
        println!("Recorded coverage complete. Human observations still required:");
        println!(
            "- Confirm the 1-4 markers were placed at the intended edges and motion continued beyond each."
        );
        println!(
            "- Confirm the cursor stayed visible and usable after cleanup, including across displays."
        );
        println!(
            "- Native OS denial and a real engine unmount need separate native/owner evidence; Cmd-Tab was recorded only as focus loss."
        );
    } else {
        println!("Capture INCOMPLETE; the report records the evidence obtained so far.");
    }
    if let Some(message) = harness.fatal.as_ref() {
        return Err(Box::new(io::Error::other(message.clone())));
    }
    if !harness.progress.complete() {
        return Err(Box::new(io::Error::other(
            "required recorded coverage is incomplete",
        )));
    }
    Ok(())
}
