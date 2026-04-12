// Halcyon Ops — Showcase App
// Single-screen demo with tabbed navigation, breadcrumbs, and status bar.
// Content for each section is added in subsequent tasks.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::paint::Color;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::model::breadcrumbs::{BreadcrumbsSink, breadcrumbs_sink};
use halcyon::model::tab_bar::{TabBarSink, tab_bar_sink};
use halcyon::prelude::*;
use halcyon::widgets::breadcrumbs::{Breadcrumbs, CrumbId};
use halcyon::widgets::divider::Divider;
use halcyon::widgets::flow_grid::FlowGrid;
use halcyon::widgets::gauge::{
    Gauge, GaugeConfig, GaugeFillStyle, GaugeMode, GaugeTickMarks, GaugeZone,
};
use halcyon::widgets::groupbox::GroupBox;
use halcyon::widgets::panel::Panel;
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::section_header::SectionHeader;
use halcyon::widgets::sparkline::{Sparkline, SparklineConfig};
use halcyon::widgets::tab_bar::{TabBar, TabId};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use sysinfo::System;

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

        // Substep for numerical stability at low frame rates.
        // Explicit Euler diverges with stiffness=400 when dt > ~0.01.
        let max_sub_dt = 0.004;
        let substeps = ((dt / max_sub_dt).ceil() as usize).max(1);
        let sub_dt = dt / substeps as f64;

        let stiffness = 400.0;
        let damping = 40.0;

        for _ in 0..substeps {
            let diff = self.target - self.position;
            let force = diff * stiffness - self.velocity * damping;
            self.velocity += force * sub_dt;
            self.position += self.velocity * sub_dt;
        }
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
    fn new(
        initial: f64,
        min: f64,
        max: f64,
        seed: u64,
        interval_ms: u64,
        keep_history: bool,
    ) -> Self {
        Self {
            jump: JumpGenerator::new(initial, min, max, seed, interval_ms),
            spring: SpringDamper::new(initial),
            value: initial,
            history: if keep_history {
                Some(VecDeque::with_capacity(360))
            } else {
                None
            },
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

    fn push(&mut self, val: f64) {
        self.value = val;
        if let Some(ref mut hist) = self.history {
            hist.push_back(val);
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
    (
        "Failed to reach upstream service: timeout after 30s",
        LogLevel::Error,
    ),
    (
        "Out of memory on worker-03: OOM killer invoked",
        LogLevel::Error,
    ),
    ("TLS certificate expires in 7 days", LogLevel::Warning),
    ("Backup completed: 2.3 GB compressed", LogLevel::Info),
    (
        "Slow query detected: 4.2s on SELECT inventory",
        LogLevel::Warning,
    ),
    ("Authentication failure from 192.168.1.99", LogLevel::Error),
    ("Scheduled maintenance window begins in 2h", LogLevel::Info),
    (
        "Replica lag exceeds threshold: 12s behind primary",
        LogLevel::Error,
    ),
    (
        "Config reload successful: 3 services updated",
        LogLevel::Info,
    ),
    (
        "Rate limit triggered: 429 responses to client batch-07",
        LogLevel::Warning,
    ),
];

const ALERT_MESSAGES: &[(&str, LogLevel)] = &[
    ("CPU usage critical: 95%", LogLevel::Error),
    ("Memory pressure high: swapping detected", LogLevel::Warning),
    ("Node node-03 unreachable", LogLevel::Error),
    ("Disk IOPS saturated", LogLevel::Warning),
    ("Service mesh route flap detected", LogLevel::Warning),
    (
        "Automated failover triggered for db-primary",
        LogLevel::Error,
    ),
];

struct DataEngine {
    sys: System,

    // Dashboard gauges (radial)
    cpu: Metric,
    memory: Metric,
    network_io: Metric,
    disk_latency: Metric,
    health_score: Metric,

    // Dashboard gauges — per-core CPU (one per logical CPU)
    cpu_cores: Vec<Metric>,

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

    // Timing
    last_frame: Instant,
    last_data_tick: Instant,
    data_interval: Duration,
}

impl DataEngine {
    fn new() -> Self {
        let now = Instant::now();

        // Prime sysinfo baseline — needs two reads with a gap for meaningful CPU %
        let mut sys = System::new_all();
        sys.refresh_cpu_usage();
        std::thread::sleep(Duration::from_millis(200));
        sys.refresh_cpu_usage();

        Self {
            sys,
            cpu: Metric::new(45.0, 0.0, 100.0, 0xDEAD_BEEF, 37, true),
            memory: Metric::new(60.0, 0.0, 100.0, 0xCAFE_BABE, 62, true),
            network_io: Metric::new(30.0, 0.0, 100.0, 0x1337_C0DE, 100, true),
            disk_latency: Metric::new(15.0, 0.0, 100.0, 0xBAAD_F00D, 80, true),
            health_score: Metric::new(75.0, 0.0, 100.0, 0xFACE_CAFE, 120, false),
            cpu_cores: (0..4)
                .map(|i| {
                    Metric::new(
                        30.0,
                        0.0,
                        100.0,
                        0xA001_0000 + i as u64,
                        45 + (i as u64 % 30),
                        false,
                    )
                })
                .collect(),
            packets_per_sec: Metric::new(500.0, 0.0, 1000.0, 0xB001_0001, 33, true),
            disk_iops: Metric::new(200.0, 0.0, 500.0, 0xB001_0002, 55, true),
            logs: VecDeque::with_capacity(500),
            log_seed: 0xF00D_FACE,
            log_interval: Duration::from_millis(300),
            last_log: now,
            pending_alerts: Vec::new(),
            alert_seed: 0xDECA_FBAD,
            alert_interval: Duration::from_secs(3),
            last_alert: now,
            start_time: now,
            last_frame: now,
            last_data_tick: now - Duration::from_secs(2), // trigger immediate first update
            data_interval: Duration::from_millis(100),
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();

        // Sysinfo refresh at 1Hz (needs ~1s between CPU reads for accuracy)
        if now.duration_since(self.last_data_tick) >= self.data_interval {
            self.last_data_tick = now;

            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();

            let cpus = self.sys.cpus();
            if !cpus.is_empty() {
                let cpu_total: f64 =
                    cpus.iter().map(|c| c.cpu_usage() as f64).sum::<f64>() / cpus.len() as f64;
                self.cpu.push(cpu_total);
                for (i, cpu) in cpus.iter().enumerate().take(self.cpu_cores.len()) {
                    self.cpu_cores[i].push(cpu.cpu_usage() as f64);
                }
            }

            let total_mem = self.sys.total_memory();
            if total_mem > 0 {
                let mem_pct = (self.sys.used_memory() as f64 / total_mem as f64) * 100.0;
                self.memory.push(mem_pct);
            }
        }

        // Fake metrics tick every frame with frame-rate dt
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        self.network_io.tick(dt);
        self.disk_latency.tick(dt);
        self.health_score.tick(dt);
        self.packets_per_sec.tick(dt);
        self.disk_iops.tick(dt);

        // Generate log lines (on their own timers)
        if now.duration_since(self.last_log) >= self.log_interval {
            self.last_log = now;
            self.log_seed = self
                .log_seed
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
            self.alert_seed = self
                .alert_seed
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
            timestamp: format!(
                "{:02}:{:02}:{:02}",
                secs / 3600,
                (secs % 3600) / 60,
                secs % 60
            ),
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
    // Pre-allocated formatter closures (avoid per-frame Arc allocation)
    fmt_pct: Arc<dyn Fn(f64) -> String>,
    fmt_pct1: Arc<dyn Fn(f64) -> String>,
    fmt_val: Arc<dyn Fn(f64) -> String>,
    fmt_ms: Arc<dyn Fn(f64) -> String>,
    fmt_int: Arc<dyn Fn(f64) -> String>,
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
            fmt_pct: Arc::new(|v: f64| format!("{:.1}%", v)),
            fmt_pct1: Arc::new(|v: f64| format!("{:.0}%", v)),
            fmt_val: Arc::new(|v: f64| format!("{:.1}", v)),
            fmt_ms: Arc::new(|v: f64| format!("{:.0}ms", v)),
            fmt_int: Arc::new(|v: f64| format!("{:.0}", v)),
        }
    }
}

impl ShowcaseScreen {
    fn build_dashboard(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        // ScrollArea → Flex::column (content is direct child of scroll)
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let dashboard_col =
            cx.tree
                .add_child(scroll, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(dashboard_col));

        // ─── Section: System Gauges ──────────────────────
        let gauges_box = cx
            .tree
            .add_child(dashboard_col, Box::new(Label::new("")), None, 0);
        let gauge_grid = FlowGrid::new(130.0).with_spacing(8.0);
        let gauge_flex = gauge_grid.item_flex_params();
        let gauge_grid_id = cx.tree.add_child(gauges_box, Box::new(gauge_grid), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            gauges_box,
            GroupBox::new(gauge_grid_id, "System Gauges")
        );

        // 1. CPU (270°, ZoneColored)
        let g1 = Gauge::new()
            .with_config(GaugeConfig {
                min: 0.0,
                max: 100.0,
                origin: 0.0,
                arc_degrees: 270.0,
                zones: vec![
                    GaugeZone {
                        start: 0.0,
                        end: 60.0,
                        color: Color::from_hex(0x2ECC71),
                    },
                    GaugeZone {
                        start: 60.0,
                        end: 85.0,
                        color: Color::from_hex(0xF39C12),
                    },
                    GaugeZone {
                        start: 85.0,
                        end: 100.0,
                        color: Color::from_hex(0xE74C3C),
                    },
                ],
                mode: GaugeMode::Fill,
                label: Some("CPU".to_string()),
                fill_color: Some(Color::from_hex(0x3498DB)),
                fill_style: GaugeFillStyle::ZoneColored,
                show_pointer: true,
                formatter: Some(self.fmt_pct.clone()),
                tick_marks: GaugeTickMarks {
                    major_divisions: 5,
                    minor_per_major: 1,
                    show_labels: true,
                    ..Default::default()
                },
                live: true,
                ..Default::default()
            })
            .with_value(self.engine.cpu.value);
        let g1_id = cx.tree.add_child(gauge_grid_id, Box::new(g1), None, 0);
        cx.tree.set_flex(g1_id, gauge_flex);

        // 2. Memory (270°, IntensityRamp)
        let g2 = Gauge::new()
            .with_config(GaugeConfig {
                min: 0.0,
                max: 100.0,
                origin: 0.0,
                arc_degrees: 270.0,
                mode: GaugeMode::Fill,
                label: Some("MEMORY".to_string()),
                fill_color: Some(Color::from_hex(0x3498DB)),
                fill_style: GaugeFillStyle::IntensityRamp,
                show_pointer: true,
                formatter: Some(self.fmt_pct.clone()),
                tick_marks: GaugeTickMarks {
                    major_divisions: 5,
                    minor_per_major: 1,
                    show_labels: true,
                    ..Default::default()
                },
                live: true,
                ..Default::default()
            })
            .with_value(self.engine.memory.value);
        let g2_id = cx.tree.add_child(gauge_grid_id, Box::new(g2), None, 1);
        cx.tree.set_flex(g2_id, gauge_flex);

        // 3. Network I/O (180°, Needle)
        let g3 = Gauge::new()
            .with_config(GaugeConfig {
                min: 0.0,
                max: 100.0,
                origin: 0.0,
                arc_degrees: 180.0,
                mode: GaugeMode::Needle,
                thickness: 0.12,
                label: Some("NETWORK".to_string()),
                fill_color: Some(Color::from_hex(0xE67E22)),
                formatter: Some(self.fmt_val.clone()),
                tick_marks: GaugeTickMarks {
                    major_divisions: 5,
                    minor_per_major: 0,
                    show_labels: true,
                    ..Default::default()
                },
                live: true,
                ..Default::default()
            })
            .with_value(self.engine.network_io.value);
        let g3_id = cx.tree.add_child(gauge_grid_id, Box::new(g3), None, 2);
        cx.tree.set_flex(g3_id, gauge_flex);

        // 4. Disk Latency (270°, Solid + Pointer)
        let g4 = Gauge::new()
            .with_config(GaugeConfig {
                min: 0.0,
                max: 100.0,
                origin: 0.0,
                arc_degrees: 270.0,
                mode: GaugeMode::Fill,
                label: Some("DISK".to_string()),
                fill_color: Some(Color::from_hex(0xE74C3C)),
                fill_style: GaugeFillStyle::Solid,
                show_pointer: true,
                formatter: Some(self.fmt_ms.clone()),
                tick_marks: GaugeTickMarks {
                    major_divisions: 5,
                    minor_per_major: 1,
                    show_labels: true,
                    ..Default::default()
                },
                live: true,
                ..Default::default()
            })
            .with_value(self.engine.disk_latency.value);
        let g4_id = cx.tree.add_child(gauge_grid_id, Box::new(g4), None, 3);
        cx.tree.set_flex(g4_id, gauge_flex);

        // 5. Health Score (270°, bidirectional origin=50)
        let g5 = Gauge::new()
            .with_config(GaugeConfig {
                min: 0.0,
                max: 100.0,
                origin: 50.0,
                arc_degrees: 270.0,
                mode: GaugeMode::Fill,
                label: Some("HEALTH".to_string()),
                fill_color: Some(Color::from_hex(0x1ABC9C)),
                fill_style: GaugeFillStyle::IntensityRamp,
                show_pointer: true,
                formatter: Some(self.fmt_int.clone()),
                tick_marks: GaugeTickMarks {
                    major_divisions: 5,
                    minor_per_major: 1,
                    show_labels: true,
                    ..Default::default()
                },
                live: true,
                ..Default::default()
            })
            .with_value(self.engine.health_score.value);
        let g5_id = cx.tree.add_child(gauge_grid_id, Box::new(g5), None, 4);
        cx.tree.set_flex(g5_id, gauge_flex);

        // ─── Combined row: CPU Cores (left) + Metrics History (right) ───
        let combined_box = cx
            .tree
            .add_child(dashboard_col, Box::new(Label::new("")), None, 1);
        let combined_row = cx.tree.add_child(
            combined_box,
            Box::new(Flex::row().with_spacing(16.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            combined_box,
            GroupBox::new(combined_row, "CPU Cores / Metrics")
        );

        // Left: CPU Cores
        let cores_col = cx.tree.add_child(
            combined_row,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        cx.tree
            .add_child(cores_col, Box::new(SectionHeader::new("Cores")), None, 0);

        let cores_grid = FlowGrid::new(100.0).with_spacing(4.0);
        let cores_flex = cores_grid.item_flex_params();
        let cores_grid_id = cx.tree.add_child(cores_col, Box::new(cores_grid), None, 1);

        let core_palette = [
            Color::from_hex(0x2ECC71),
            Color::from_hex(0x3498DB),
            Color::from_hex(0xF39C12),
            Color::from_hex(0xE74C3C),
            Color::from_hex(0x9B59B6),
            Color::from_hex(0x1ABC9C),
            Color::from_hex(0xE67E22),
            Color::from_hex(0x00BCD4),
        ];
        for i in 0..self.engine.cpu_cores.len() {
            let color = core_palette[i % core_palette.len()];
            let label = format!("C{}", i);
            let g = Gauge::new()
                .with_config(GaugeConfig {
                    min: 0.0,
                    max: 100.0,
                    fill_color: Some(color),
                    show_value: true,
                    label: Some(label),
                    formatter: Some(self.fmt_pct1.clone()),
                    thickness: 0.20,
                    live: true,
                    ..Default::default()
                })
                .with_value(self.engine.cpu_cores[i].value);
            let g_id = cx
                .tree
                .add_child(cores_grid_id, Box::new(g), None, i as i16);
            cx.tree.set_flex(g_id, cores_flex);
        }

        // Right: Metrics History (flex=1 fills remaining space)
        let metrics_col = cx.tree.add_child(
            combined_row,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            1,
        );
        cx.tree.set_flex(metrics_col, FlexParams::flexible(1.0));
        cx.tree.add_child(
            metrics_col,
            Box::new(SectionHeader::new("Metrics History")),
            None,
            0,
        );

        let spark_grid = FlowGrid::new(160.0).with_spacing(4.0);
        let spark_flex = spark_grid.item_flex_params();
        let spark_grid_id = cx
            .tree
            .add_child(metrics_col, Box::new(spark_grid), None, 1);

        let sparkline_specs: &[(&str, &Metric, Color)] = &[
            ("CPU", &self.engine.cpu, Color::from_hex(0x2ECC71)),
            ("Memory", &self.engine.memory, Color::from_hex(0x3498DB)),
            (
                "Network",
                &self.engine.network_io,
                Color::from_hex(0x00BCD4),
            ),
            (
                "Disk Lat",
                &self.engine.disk_latency,
                Color::from_hex(0xF39C12),
            ),
            (
                "Packets/s",
                &self.engine.packets_per_sec,
                Color::from_hex(0x9B59B6),
            ),
            ("IOPS", &self.engine.disk_iops, Color::from_hex(0xE74C3C)),
        ];

        for (i, (name, metric, color)) in sparkline_specs.iter().enumerate() {
            let item_col = cx.tree.add_child(
                spark_grid_id,
                Box::new(Flex::column().with_spacing(2.0)),
                None,
                i as i16,
            );
            cx.tree.set_flex(item_col, spark_flex);
            cx.tree
                .add_child(item_col, Box::new(Label::new(*name)), None, 0);

            let data: Vec<f64> = metric
                .history
                .as_ref()
                .map(|h| h.iter().copied().collect())
                .unwrap_or_default();
            let spark = Sparkline::new()
                .with_config(SparklineConfig {
                    width: 80.0,
                    height: 16.0,
                    color: Some(*color),
                    fill: true,
                    live: true,
                })
                .with_data(data);
            cx.tree.add_child(item_col, Box::new(spark), None, 1);

            let val_text = format!("{:.1}", metric.value);
            cx.tree
                .add_child(item_col, Box::new(Label::new(&val_text)), None, 2);
        }

        // ─── Section: System Status ──────────────────────
        let status_box = cx
            .tree
            .add_child(dashboard_col, Box::new(Label::new("")), None, 2);
        let status_row = cx.tree.add_child(
            status_box,
            Box::new(Flex::row().with_spacing(16.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            status_box,
            GroupBox::new(status_row, "System Status")
        );

        let pb1 = ProgressBar::new()
            .with_value((self.engine.memory.value / 100.0) as f32)
            .with_label("Log Disk");
        let pb1_id = cx.tree.add_child(status_row, Box::new(pb1), None, 0);
        cx.tree.set_flex(pb1_id, FlexParams::flexible(1.0));

        let pb2 = ProgressBar::new()
            .with_value((self.engine.health_score.value / 100.0) as f32)
            .with_label("Cache Hit");
        let pb2_id = cx.tree.add_child(status_row, Box::new(pb2), None, 1);
        cx.tree.set_flex(pb2_id, FlexParams::flexible(1.0));

        // Bottom padding
        cx.tree
            .add_child(dashboard_col, Box::new(FixedSpacer::vertical(4.0)), None, 3);
    }
}

impl Screen for ShowcaseScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        self.engine.tick();

        // BG prepass: Panel as root (bare Flex causes INV-BG-PREPASS crash)
        let panel_node = cx.mount_child(Box::new(Label::new("")));
        let outer = cx
            .tree
            .add_child(panel_node, Box::new(Flex::column()), None, 0);
        halcyon::replace_widget!(cx.tree, panel_node, Panel::new(outer).with_padding(0.0));

        // slot 0: top padding
        cx.tree
            .add_child(outer, Box::new(FixedSpacer::vertical(4.0)), None, 0);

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
            .add_child(outer, Box::new(FixedSpacer::vertical(2.0)), None, 2);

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
            .add_child(outer, Box::new(FixedSpacer::vertical(4.0)), None, 5);

        // slot 6: content area — always fills available space
        let content_node = cx.tree.add_child(outer, Box::new(Flex::column()), None, 6);
        cx.tree.set_flex(content_node, FlexParams::flexible(1.0));

        match self.current_section {
            Section::Dashboard => self.build_dashboard(cx, content_node),
            _ => {
                let content_text = format!(
                    "{} \u{2014} CPU: {:.1}%  MEM: {:.1}%",
                    self.current_section.label(),
                    self.engine.cpu.value,
                    self.engine.memory.value,
                );
                cx.tree
                    .add_child(content_node, Box::new(Label::new(&content_text)), None, 0);
            }
        }

        // slot 7: divider
        cx.tree
            .add_child(outer, Box::new(Divider::horizontal()), None, 7);

        // slot 8: status bar row
        let uptime = self.engine.uptime();
        let uptime_str = format!(
            "uptime: {:02}:{:02}:{:02}",
            uptime.as_secs() / 3600,
            (uptime.as_secs() % 3600) / 60,
            uptime.as_secs() % 60,
        );
        let fps_str = format!("{:.0} fps", self.fps);

        let status_row =
            cx.tree
                .add_child(outer, Box::new(Flex::row().with_spacing(16.0)), None, 8);
        let status_spacer = cx
            .tree
            .add_child(status_row, Box::new(FlexSpacer::new()), None, 0);
        cx.tree.set_flex(status_spacer, FlexParams::flexible(1.0));
        cx.tree
            .add_child(status_row, Box::new(Label::new(&fps_str)), None, 1);
        cx.tree
            .add_child(status_row, Box::new(Label::new("\u{2502}")), None, 2);
        cx.tree
            .add_child(status_row, Box::new(Label::new(&uptime_str)), None, 3);
        cx.tree
            .add_child(status_row, Box::new(Label::new("\u{2502}")), None, 4);
        cx.tree
            .add_child(status_row, Box::new(Label::new("GPU: active")), None, 5);

        // slot 9: bottom padding
        cx.tree
            .add_child(outer, Box::new(FixedSpacer::vertical(4.0)), None, 9);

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
    let app = App::new(
        AppConfig::new("Halcyon Ops \u{2014} Showcase")
            .with_size(1400.0, 900.0)
            .with_theme(halcyon::core::theme::Theme::light()),
    );
    app.run(ShowcaseScreen::new());
}
