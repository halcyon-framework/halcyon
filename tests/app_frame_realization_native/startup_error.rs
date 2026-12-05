//! Actual App refusal, one entry/event loop per owned native process.
use halcyon::{
    core::{
        app::{App, AppConfig, AppEvent, AppStartupError, Screen, ScreenContext, ScreenFrameContext},
        event::FusedInputEvent,
        text_engine::TextInputError,
        widget::Widget,
        widget_tree::WidgetTree,
    },
    platform::font_manager::{FontAsset, FontWeight},
    widgets::label::Label,
};
use objc2_app_kit::NSApplication;
use objc2_foundation::MainThreadMarker;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    error::Error,
    fs::OpenOptions,
    os::unix::fs::OpenOptionsExt,
    process::{Command, Stdio},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tracing_subscriber::prelude::*;

const ROUTES: [&str; 12] = [
    "on_enter",
    "on_leave",
    "mount",
    "build",
    "startup_ready",
    "handle_app_event",
    "handle_input",
    "flush_pending_actions",
    "update",
    "mark_rebuild",
    "take_rebuild_flag",
    "action_definitions",
];

#[derive(Default)]
struct State {
    routes:      RefCell<BTreeMap<&'static str, u32>>,
    drops:       Cell<u32>,
    typed_calls: Cell<u32>,
    gpu_calls:   Cell<u32>,
    error:       RefCell<Option<AppStartupError>>,
}
impl State {
    fn entered(&self, route: &'static str) {
        *self.routes.borrow_mut().entry(route).or_default() += 1;
    }
}
struct UnstartedScreen {
    state:  Rc<State>,
    legacy: Label,
}
impl Drop for UnstartedScreen {
    fn drop(&mut self) {
        self.state.drops.set(self.state.drops.get() + 1);
    }
}
impl Screen for UnstartedScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.state.entered("mount");
        cx.mount_child(Box::new(Label::new("Unexpected startup")));
    }
    fn build<'a>(&'a mut self, _cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        self.state.entered("build");
        &mut self.legacy
    }
    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {
        self.state.entered("on_enter");
    }
    fn on_leave(&mut self, _cx: &mut ScreenContext<'_>) {
        self.state.entered("on_leave");
    }
    fn startup_ready(&self) -> Result<bool, String> {
        self.state.entered("startup_ready");
        Ok(true)
    }
    fn handle_app_event(&mut self, _: &AppEvent, _: &mut ScreenContext<'_>) {
        self.state.entered("handle_app_event");
    }
    fn handle_input(&mut self, _: &FusedInputEvent, _: &mut ScreenContext<'_>) -> bool {
        self.state.entered("handle_input");
        false
    }
    fn flush_pending_actions(&mut self, _: &mut ScreenContext<'_>) {
        self.state.entered("flush_pending_actions");
    }
    fn update(&mut self, _: &mut WidgetTree) {
        self.state.entered("update");
    }
    fn mark_rebuild(&mut self) {
        self.state.entered("mark_rebuild");
    }
    fn take_rebuild_flag(&mut self) -> bool {
        self.state.entered("take_rebuild_flag");
        false
    }
    fn action_definitions(&self) -> &[halcyon::runtime::actions::ActionDefinition] {
        self.state.entered("action_definitions");
        &[]
    }
}

pub(super) fn run_child(case: &str) {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .without_time()
                .with_ansi(false)
                .with_writer(std::io::stderr)
                .with_filter(tracing_subscriber::filter::filter_fn(|metadata| matches!(metadata.target(), "halcyon::native_startup" | "halcyon::core::app"))),
        )
        .init();
    let title = format!("Font refusal {case} {}", std::process::id());
    let asset = FontAsset {
        family_name: "Invalid application font".into(),
        weight:      FontWeight::Regular,
        italic:      false,
        data:        Arc::new(Vec::new()),
    };
    let state = Rc::new(State::default());
    let screen = UnstartedScreen {
        state:  Rc::clone(&state),
        legacy: Label::new("Unused legacy root"),
    };
    let app = App::new(AppConfig::new(&title).with_font_assets(vec![asset]));
    match case {
        "typed" => {
            let observed = Rc::clone(&state);
            app.run_with_startup_error_handler(screen, move |error| {
                observed.typed_calls.set(observed.typed_calls.get() + 1);
                *observed.error.borrow_mut() = Some(error);
            });
        }
        "default" => app.run(screen),
        "legacy" => {
            let observed = Rc::clone(&state);
            app.run_with_gpu_init_error_handler(screen, move |_| {
                observed.gpu_calls.set(observed.gpu_calls.get() + 1);
            });
        }
        _ => panic!("unknown startup fixture case"),
    }
    // All assertions are after App::run returns, outside AppKit callbacks.
    println!("FONT_STARTUP app_return case={case}");
    for route in ROUTES {
        let count = state.routes.borrow().get(route).copied().unwrap_or(0);
        println!("FONT_STARTUP route={route} count={count}");
        assert_eq!(count, 0, "refused startup entered {route}");
    }
    assert_eq!(state.drops.get(), 1);
    assert_eq!(state.gpu_calls.get(), 0);
    assert_eq!(state.typed_calls.get(), u32::from(case == "typed"));
    if case == "typed" {
        let borrow = state.error.borrow();
        let error = borrow.as_ref().expect("actual delivered startup error");
        assert!(matches!(error, AppStartupError::FontAdmission(TextInputError::FontUnavailable)));
        assert_eq!(error.source().unwrap().downcast_ref::<TextInputError>(), Some(&TextInputError::FontUnavailable));
    }
    let marker = MainThreadMarker::new().expect("native App returned on main thread");
    let app = NSApplication::sharedApplication(marker);
    let owned_windows = app.windows().iter_retained().filter(|w| w.title().to_string() == title).count();
    assert_eq!(owned_windows, 0, "owned startup NSWindow survived refusal");
    println!("FONT_STARTUP complete case={case} drop=1 typed={} gpu=0 owned_windows={owned_windows}", state.typed_calls.get());
}

pub(super) fn run_parent() {
    let root =
        std::env::temp_dir().join(format!("halcyon-font-startup-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()));
    std::fs::create_dir(&root).expect("exclusive native evidence directory");
    let executable = std::env::current_exe().unwrap();
    let mut failures = Vec::new();
    for case in ["typed", "default", "legacy"] {
        let path = root.join(format!("{case}.log"));
        let log = OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).unwrap();
        let mut child = Command::new(&executable)
            .args(["font_startup_errors_child", case])
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break Some(status);
            }
            if Instant::now() >= deadline {
                child.kill().unwrap();
                child.wait().unwrap();
                break None;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let output = std::fs::read_to_string(&path).unwrap();
        let reports = output.matches("Application font admission failed").count();
        let valid = status.is_some_and(|s| s.success())
            && output.matches("FONT_STARTUP app_return").count() == 1
            && output.matches("FONT_STARTUP complete").count() == 1
            && output.matches("loading_retired").count() == 1
            && reports == usize::from(case != "typed")
            && !output.contains("panicked");
        println!("FONT_STARTUP case={case} status={status:?} valid={valid} evidence={}", path.display());
        if !valid {
            failures.push(case);
        }
    }
    assert!(failures.is_empty(), "font startup failed {failures:?}; {}", root.display());
}
