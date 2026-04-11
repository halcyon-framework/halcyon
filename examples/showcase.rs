// Halcyon Ops — Showcase App
// Single-screen demo with tabbed navigation, breadcrumbs, and status bar.
// Content for each section is added in subsequent tasks.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::widget::Widget;
use halcyon::model::breadcrumbs::{BreadcrumbsSink, breadcrumbs_sink};
use halcyon::model::tab_bar::{TabBarSink, tab_bar_sink};
use halcyon::prelude::*;
use halcyon::widgets::breadcrumbs::{Breadcrumbs, CrumbId};
use halcyon::widgets::busy_indicator::BusyIndicator;
use halcyon::widgets::divider::Divider;
use halcyon::widgets::panel::Panel;
use halcyon::widgets::tab_bar::{TabBar, TabId};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

// ─── Section enum ────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Dashboard,
    Processes,
    Configuration,
    Logs,
    Network,
    About,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Section::Dashboard => "Dashboard",
            Section::Processes => "Processes",
            Section::Configuration => "Configuration",
            Section::Logs => "Logs",
            Section::Network => "Network",
            Section::About => "About",
        }
    }

    fn tab_id(self) -> TabId {
        TabId(self as u32 + 1)
    }

    fn from_tab_id(id: TabId) -> Option<Self> {
        match id.0 {
            1 => Some(Section::Dashboard),
            2 => Some(Section::Processes),
            3 => Some(Section::Configuration),
            4 => Some(Section::Logs),
            5 => Some(Section::Network),
            6 => Some(Section::About),
            _ => None,
        }
    }

    fn all() -> &'static [Section] {
        &[
            Section::Dashboard,
            Section::Processes,
            Section::Configuration,
            Section::Logs,
            Section::Network,
            Section::About,
        ]
    }
}

// ─── Random target generator ─────────────────────────────

struct JumpGenerator {
    value: f64,
    min: f64,
    max: f64,
    seed: u64,
    interval: Duration,
    last_jump: Instant,
}

impl JumpGenerator {
    fn new(initial: f64, min: f64, max: f64, seed: u64, interval_ms: u64) -> Self {
        Self {
            value: initial,
            min,
            max,
            seed,
            interval: Duration::from_millis(interval_ms),
            last_jump: Instant::now(),
        }
    }

    fn poll(&mut self) -> Option<f64> {
        let now = Instant::now();
        if now.duration_since(self.last_jump) >= self.interval {
            self.last_jump = now;
            self.seed = self
                .seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let rand_norm = ((self.seed >> 33) as f64) / (u32::MAX as f64);
            self.value = self.min + rand_norm * (self.max - self.min);
            Some(self.value)
        } else {
            None
        }
    }
}

// ─── Spring-damper ───────────────────────────────────────

struct SpringDamper {
    position: f64,
    velocity: f64,
    target: f64,
}

impl SpringDamper {
    fn new(initial: f64) -> Self {
        Self {
            position: initial,
            velocity: 0.0,
            target: initial,
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn step(&mut self, dt: f64) -> f64 {
        let diff = self.target - self.position;

        if diff.abs() < 0.01 && self.velocity.abs() < 0.01 {
            self.position = self.target;
            self.velocity = 0.0;
            return self.position;
        }

        let stiffness = 400.0;
        let damping = 40.0;

        let force = diff * stiffness - self.velocity * damping;
        self.velocity += force * dt;
        self.position += self.velocity * dt;
        self.position
    }
}

// ─── Metric ──────────────────────────────────────────────

struct Metric {
    jump: JumpGenerator,
    spring: SpringDamper,
    value: f64,
    history: Option<VecDeque<f64>>,
}

impl Metric {
    fn new(initial: f64, min: f64, max: f64, seed: u64, interval_ms: u64, keep_history: bool) -> Self {
        Self {
            jump: JumpGenerator::new(initial, min, max, seed, interval_ms),
            spring: SpringDamper::new(initial),
            value: initial,
            history: if keep_history { Some(VecDeque::with_capacity(360)) } else { None },
        }
    }

    fn tick(&mut self, dt: f64) {
        if let Some(new_val) = self.jump.poll() {
            self.spring.set_target(new_val);
        }
        self.value = self.spring.step(dt);
        if let Some(ref mut hist) = self.history {
            hist.push_back(self.value);
            if hist.len() > 360 {
                hist.pop_front();
            }
        }
    }
}

// ─── Log / Alert entries ─────────────────────────────────

struct LogEntry {
    timestamp: String,
    level: LogLevel,
    message: String,
}

#[derive(Clone, Copy)]
enum LogLevel {
    Info,
    Warning,
    Error,
}

impl LogLevel {
    fn tag(self) -> &'static str {
        match self {
            LogLevel::Info => "INFO",
            LogLevel::Warning => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

struct AlertEntry {
    message: String,
    level: LogLevel,
}

// ─── DataEngine ──────────────────────────────────────────

const LOG_MESSAGES: &[(&str, LogLevel)] = &[
    ("Connection accepted from 10.0.3.42:8080", LogLevel::Info),
    ("Worker thread pool resized to 8", LogLevel::Info),
    ("Health check passed: all services nominal", LogLevel::Info),
    ("Cache hit ratio dropped below 80%", LogLevel::Warning),
    ("Disk usage on /var/log exceeds 85%", LogLevel::Warning),
    ("Request latency spike: p99 > 500ms", LogLevel::Warning),
    ("Failed to reach upstream service: timeout after 30s", LogLevel::Error),
    ("Out of memory on worker-03: OOM killer invoked", LogLevel::Error),
    ("TLS certificate expires in 7 days", LogLevel::Warning),
    ("Backup completed: 2.3 GB compressed", LogLevel::Info),
    ("Slow query detected: 4.2s on SELECT inventory", LogLevel::Warning),
    ("Authentication failure from 192.168.1.99", LogLevel::Error),
    ("Scheduled maintenance window begins in 2h", LogLevel::Info),
    ("Replica lag exceeds threshold: 12s behind primary", LogLevel::Error),
    ("Config reload successful: 3 services updated", LogLevel::Info),
    ("Rate limit triggered: 429 responses to client batch-07", LogLevel::Warning),
];

const ALERT_MESSAGES: &[(&str, LogLevel)] = &[
    ("CPU usage critical: 95%", LogLevel::Error),
    ("Memory pressure high: swapping detected", LogLevel::Warning),
    ("Node node-03 unreachable", LogLevel::Error),
    ("Disk IOPS saturated", LogLevel::Warning),
    ("Service mesh route flap detected", LogLevel::Warning),
    ("Automated failover triggered for db-primary", LogLevel::Error),
];

struct DataEngine {
    // Dashboard gauges (radial)
    cpu: Metric,
    memory: Metric,
    network_io: Metric,
    disk_latency: Metric,
    health_score: Metric,

    // Dashboard gauges (linear) — per-core CPU
    cpu_cores: [Metric; 4],

    // Extra sparkline-only metrics
    packets_per_sec: Metric,
    disk_iops: Metric,

    // Log generator
    logs: VecDeque<LogEntry>,
    log_seed: u64,
    log_interval: Duration,
    last_log: Instant,

    // Alert generator
    pending_alerts: Vec<AlertEntry>,
    alert_seed: u64,
    alert_interval: Duration,
    last_alert: Instant,

    // Uptime tracking
    start_time: Instant,
    last_tick: Instant,
}

impl DataEngine {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            cpu:          Metric::new(45.0,  0.0, 100.0, 0xDEAD_BEEF, 37,  true),
            memory:       Metric::new(60.0,  0.0, 100.0, 0xCAFE_BABE, 62,  true),
            network_io:   Metric::new(30.0,  0.0, 100.0, 0x1337_C0DE, 100, true),
            disk_latency: Metric::new(15.0,  0.0, 100.0, 0xBAAD_F00D, 80,  true),
            health_score: Metric::new(75.0,  0.0, 100.0, 0xFACE_CAFE, 120, false),
            cpu_cores: [
                Metric::new(40.0, 0.0, 100.0, 0xA001_0001, 45, false),
                Metric::new(55.0, 0.0, 100.0, 0xA001_0002, 52, false),
                Metric::new(30.0, 0.0, 100.0, 0xA001_0003, 38, false),
                Metric::new(70.0, 0.0, 100.0, 0xA001_0004, 67, false),
            ],
            packets_per_sec: Metric::new(500.0, 0.0, 1000.0, 0xB001_0001, 33, true),
            disk_iops:       Metric::new(200.0, 0.0, 500.0,  0xB001_0002, 55, true),
            logs: VecDeque::with_capacity(500),
            log_seed: 0xF00D_FACE,
            log_interval: Duration::from_millis(300),
            last_log: now,
            pending_alerts: Vec::new(),
            alert_seed: 0xDECA_FBAD,
            alert_interval: Duration::from_secs(3),
            last_alert: now,
            start_time: now,
            last_tick: now,
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f64().min(0.1);
        self.last_tick = now;

        // Tick all metrics
        self.cpu.tick(dt);
        self.memory.tick(dt);
        self.network_io.tick(dt);
        self.disk_latency.tick(dt);
        self.health_score.tick(dt);
        for core in &mut self.cpu_cores {
            core.tick(dt);
        }
        self.packets_per_sec.tick(dt);
        self.disk_iops.tick(dt);

        // Generate log lines
        if now.duration_since(self.last_log) >= self.log_interval {
            self.last_log = now;
            self.log_seed = self.log_seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let entry = self.generate_log();
            self.logs.push_back(entry);
            if self.logs.len() > 500 {
                self.logs.pop_front();
            }
            // Randomize next interval (200-800ms)
            let rand_norm = ((self.log_seed >> 33) as f64) / (u32::MAX as f64);
            self.log_interval = Duration::from_millis(200 + (rand_norm * 600.0) as u64);
        }

        // Generate alerts
        if now.duration_since(self.last_alert) >= self.alert_interval {
            self.last_alert = now;
            self.alert_seed = self.alert_seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let alert = self.generate_alert();
            self.pending_alerts.push(alert);
            // Randomize next interval (2-6s)
            let rand_norm = ((self.alert_seed >> 33) as f64) / (u32::MAX as f64);
            self.alert_interval = Duration::from_secs(2 + (rand_norm * 4.0) as u64);
        }
    }

    fn take_alerts(&mut self) -> Vec<AlertEntry> {
        std::mem::take(&mut self.pending_alerts)
    }

    fn uptime(&self) -> Duration {
        self.start_time.elapsed()
    }

    fn generate_log(&self) -> LogEntry {
        let idx = ((self.log_seed >> 40) as usize) % LOG_MESSAGES.len();
        let (msg, level) = LOG_MESSAGES[idx];
        let uptime = self.start_time.elapsed();
        let secs = uptime.as_secs();
        LogEntry {
            timestamp: format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60),
            level,
            message: msg.to_string(),
        }
    }

    fn generate_alert(&self) -> AlertEntry {
        let idx = ((self.alert_seed >> 40) as usize) % ALERT_MESSAGES.len();
        let (msg, level) = ALERT_MESSAGES[idx];
        AlertEntry {
            message: msg.to_string(),
            level,
        }
    }
}

// ─── Screen ──────────────────────────────────────────────

struct ShowcaseScreen {
    placeholder: Label,
    current_section: Section,
    tab_sink: TabBarSink,
    breadcrumb_sink: BreadcrumbsSink,
    engine: DataEngine,
    frame_count: u64,
    last_fps_update: Instant,
    fps: f64,
}

impl ShowcaseScreen {
    fn new() -> Self {
        Self {
            placeholder: Label::new(""),
            current_section: Section::Dashboard,
            tab_sink: tab_bar_sink(),
            breadcrumb_sink: breadcrumbs_sink(),
            engine: DataEngine::new(),
            frame_count: 0,
            last_fps_update: Instant::now(),
            fps: 0.0,
        }
    }
}

impl Screen for ShowcaseScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        self.engine.tick();

        // BG prepass: Panel as root (bare Flex causes INV-BG-PREPASS crash)
        let panel_node = cx.mount_child(Box::new(Label::new("")));
        let outer = cx.tree.add_child(
            panel_node,
            Box::new(Flex::column()),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            panel_node,
            Panel::new(outer).with_padding(0.0)
        );

        // slot 0: top padding
        cx.tree
            .add_child(outer, Box::new(FixedSpacer::vertical(8.0)), None, 0);

        // slot 1: breadcrumbs
        let mut breadcrumbs = Breadcrumbs::new(self.breadcrumb_sink.clone());
        breadcrumbs.set_crumbs(&[
            (CrumbId(0), "Halcyon Ops", true),
            (
                CrumbId(self.current_section as u32 + 1),
                self.current_section.label(),
                true,
            ),
        ]);
        breadcrumbs.set_current_crumb(Some(CrumbId(self.current_section as u32 + 1)));
        cx.tree.add_child(outer, Box::new(breadcrumbs), None, 1);

        // slot 2: spacer
        cx.tree
            .add_child(outer, Box::new(FixedSpacer::vertical(4.0)), None, 2);

        // slot 3: tab bar
        let mut tab_bar = TabBar::new(self.tab_sink.clone());
        let tabs: Vec<(TabId, &str, bool)> = Section::all()
            .iter()
            .map(|s| (s.tab_id(), s.label(), true))
            .collect();
        tab_bar.set_tabs(&tabs);
        tab_bar.set_active_tab(Some(self.current_section.tab_id()));
        cx.tree.add_child(outer, Box::new(tab_bar), None, 3);

        // slot 4: divider
        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 4);

        // slot 5: spacer
        cx.tree
            .add_child(outer, Box::new(FixedSpacer::vertical(8.0)), None, 5);

        // slot 6: content placeholder
        let content_text = format!(
            "{} \u{2014} CPU: {:.1}%  MEM: {:.1}%",
            self.current_section.label(),
            self.engine.cpu.value,
            self.engine.memory.value,
        );
        cx.tree
            .add_child(outer, Box::new(Label::new(&content_text)), None, 6);

        // slot 7: flex spacer (pushes status bar to bottom)
        let spacer_node = cx
            .tree
            .add_child(outer, Box::new(FlexSpacer::new()), None, 7);
        cx.tree.set_flex(spacer_node, FlexParams::flexible(1.0));

        // slot 8: divider
        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 8);

        // slot 9: status bar row
        let uptime = self.engine.uptime();
        let uptime_str = format!(
            "uptime: {:02}:{:02}:{:02}",
            uptime.as_secs() / 3600,
            (uptime.as_secs() % 3600) / 60,
            uptime.as_secs() % 60,
        );
        let fps_str = format!("{:.0} fps", self.fps);

        let status_row = cx.tree.add_child(
            outer,
            Box::new(Flex::row().with_spacing(16.0)),
            None,
            9,
        );
        cx.tree
            .add_child(status_row, Box::new(BusyIndicator::new()), None, 0);
        cx.tree.add_child(
            status_row,
            Box::new(Label::new("Halcyon Showcase")),
            None,
            1,
        );
        let status_spacer = cx
            .tree
            .add_child(status_row, Box::new(FlexSpacer::new()), None, 2);
        cx.tree
            .set_flex(status_spacer, FlexParams::flexible(1.0));
        cx.tree
            .add_child(status_row, Box::new(Label::new(&fps_str)), None, 3);
        cx.tree
            .add_child(status_row, Box::new(Label::new("\u{2502}")), None, 4);
        cx.tree
            .add_child(status_row, Box::new(Label::new(&uptime_str)), None, 5);

        // slot 10: bottom padding
        cx.tree
            .add_child(outer, Box::new(FixedSpacer::vertical(4.0)), None, 10);

        &mut self.placeholder
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        // Poll tab sink
        if let Some(id) = self.tab_sink.take() {
            if let Some(section) = Section::from_tab_id(id) {
                self.current_section = section;
            }
        }

        // Poll breadcrumb sink — clicking "Halcyon Ops" goes to Dashboard
        if let Some(crumb_id) = self.breadcrumb_sink.take() {
            if crumb_id == CrumbId(0) {
                self.current_section = Section::Dashboard;
            }
        }

        // Demo Law: never consume input, never consume Escape
        false
    }

    fn take_rebuild_flag(&mut self) -> bool {
        // Continuous rendering — always rebuild
        // Update FPS counter
        self.frame_count += 1;
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_fps_update).as_secs_f64();
        if elapsed >= 0.5 {
            self.fps = self.frame_count as f64 / elapsed;
            self.frame_count = 0;
            self.last_fps_update = now;
        }
        true
    }

    fn mark_rebuild(&mut self) {
        // No-op — always rebuilds
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}
}

fn main() {
    let app = App::new(AppConfig::new("Halcyon Ops \u{2014} Showcase").with_size(1400.0, 900.0));
    app.run(ShowcaseScreen::new());
}
