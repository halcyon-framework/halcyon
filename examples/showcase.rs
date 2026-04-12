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
use halcyon::widgets::linear_gauge::{LinearGauge, LinearGaugeConfig, LinearGaugeOrientation};
use halcyon::widgets::panel::Panel;
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::sparkline::{Sparkline, SparklineConfig};
use halcyon::widgets::tab_bar::{TabBar, TabId};
use std::collections::VecDeque;
use std::sync::Arc;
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
    // Fake demo metrics for radial gauges
    alpha: Metric,
    beta: Metric,
    gamma: Metric,
    delta: Metric,
    omega: Metric,

    // Fake per-core metrics (32 vertical gauges)
    cores: Vec<Metric>,

    // Fake sparkline-only metrics
    spark_a: Metric,
    spark_b: Metric,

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
}

impl DataEngine {
    fn new() -> Self {
        let now = Instant::now();

        Self {
            alpha: Metric::new(45.0, 0.0, 100.0, 0xDEAD_BEEF, 37, true),
            beta: Metric::new(60.0, 0.0, 100.0, 0xCAFE_BABE, 62, true),
            gamma: Metric::new(30.0, 0.0, 100.0, 0x1337_C0DE, 100, true),
            delta: Metric::new(15.0, 0.0, 100.0, 0xBAAD_F00D, 80, true),
            omega: Metric::new(75.0, 0.0, 100.0, 0xFACE_CAFE, 120, false),
            cores: (0..32)
                .map(|i| {
                    Metric::new(
                        30.0 + (i as f64 * 2.0),
                        0.0,
                        100.0,
                        0xC001_0000 + i as u64,
                        40 + (i as u64 * 7 % 60),
                        false,
                    )
                })
                .collect(),
            spark_a: Metric::new(500.0, 0.0, 1000.0, 0xB001_0001, 33, true),
            spark_b: Metric::new(200.0, 0.0, 500.0, 0xB001_0002, 55, true),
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
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();

        // ALL metrics use fake SpringDamper data
        let dt = now.duration_since(self.last_frame).as_secs_f64().min(0.1);
        self.last_frame = now;
        for core in &mut self.cores {
            core.tick(dt);
        }
        self.alpha.tick(dt);
        self.beta.tick(dt);
        self.gamma.tick(dt);
        self.delta.tick(dt);
        self.omega.tick(dt);
        self.spark_a.tick(dt);
        self.spark_b.tick(dt);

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
    needs_rebuild: bool,
    // Pre-allocated formatter closures (avoid per-frame Arc allocation)
    fmt_pct: Arc<dyn Fn(f64) -> String>,
    fmt_pct1: Arc<dyn Fn(f64) -> String>,
    fmt_val: Arc<dyn Fn(f64) -> String>,
    fmt_ms: Arc<dyn Fn(f64) -> String>,
    fmt_int: Arc<dyn Fn(f64) -> String>,
    // Retained widget NodeIds for data updates (avoid rebuild)
    gauge_ids: Vec<NodeId>,
    core_ids: Vec<NodeId>,
    linear_gauge_ids: Vec<NodeId>,
    sparkline_ids: Vec<NodeId>,
    spark_value_label_ids: Vec<NodeId>,
    progress_ids: Vec<NodeId>,
    fps_label_id: Option<NodeId>,
    uptime_label_id: Option<NodeId>,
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
            needs_rebuild: true,
            fmt_pct: Arc::new(|v: f64| format!("{:.1}%", v)),
            fmt_pct1: Arc::new(|v: f64| format!("{:.0}%", v)),
            fmt_val: Arc::new(|v: f64| format!("{:.1}", v)),
            fmt_ms: Arc::new(|v: f64| format!("{:.0}ms", v)),
            fmt_int: Arc::new(|v: f64| format!("{:.0}", v)),
            gauge_ids: Vec::new(),
            core_ids: Vec::new(),
            linear_gauge_ids: Vec::new(),
            sparkline_ids: Vec::new(),
            spark_value_label_ids: Vec::new(),
            progress_ids: Vec::new(),
            fps_label_id: None,
            uptime_label_id: None,
        }
    }
}

impl ShowcaseScreen {
    fn build_dashboard(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        self.gauge_ids.clear();
        self.core_ids.clear();
        self.linear_gauge_ids.clear();
        self.sparkline_ids.clear();
        self.spark_value_label_ids.clear();
        self.progress_ids.clear();
        // ScrollArea → Flex::column (content is direct child of scroll)
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let dashboard_col =
            cx.tree
                .add_child(scroll, Box::new(Flex::column().with_spacing(4.0)), None, 0);
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(dashboard_col));

        // ─── Section: System Gauges ──────────────────────
        let gauges_box = cx.tree.add_child(
            dashboard_col,
            Box::new(GroupBox::new(NodeId(0), "System Gauges")),
            None,
            0,
        );
        let gauge_grid = FlowGrid::new(110.0).with_spacing(8.0);
        let gauge_flex = gauge_grid.item_flex_params();
        let gauge_grid_id = cx.tree.add_child(gauges_box, Box::new(gauge_grid), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            gauges_box,
            GroupBox::new(gauge_grid_id, "System Gauges")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Demo gauges — all fake data, various styles
        let gauge_specs: &[(&str, &Metric, Color, GaugeFillStyle, GaugeMode, f32, f64)] = &[
            (
                "ALPHA",
                &self.engine.alpha,
                Color::from_hex(0x3498DB),
                GaugeFillStyle::ZoneColored,
                GaugeMode::Fill,
                270.0,
                0.0,
            ),
            (
                "BETA",
                &self.engine.beta,
                Color::from_hex(0x3498DB),
                GaugeFillStyle::IntensityRamp,
                GaugeMode::Fill,
                270.0,
                0.0,
            ),
            (
                "GAMMA",
                &self.engine.gamma,
                Color::from_hex(0xE67E22),
                GaugeFillStyle::Solid,
                GaugeMode::Needle,
                180.0,
                0.0,
            ),
            (
                "DELTA",
                &self.engine.delta,
                Color::from_hex(0xE74C3C),
                GaugeFillStyle::Solid,
                GaugeMode::Fill,
                270.0,
                0.0,
            ),
            (
                "OMEGA",
                &self.engine.omega,
                Color::from_hex(0x1ABC9C),
                GaugeFillStyle::IntensityRamp,
                GaugeMode::Fill,
                270.0,
                50.0,
            ),
        ];

        let zones = vec![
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
        ];

        for (i, &(label, metric, color, fill_style, mode, arc_deg, origin)) in
            gauge_specs.iter().enumerate()
        {
            let g = Gauge::new()
                .with_config(GaugeConfig {
                    min: 0.0,
                    max: 100.0,
                    origin,
                    arc_degrees: arc_deg,
                    zones: if matches!(fill_style, GaugeFillStyle::ZoneColored) {
                        zones.clone()
                    } else {
                        Vec::new()
                    },
                    mode,
                    label: Some(label.to_string()),
                    fill_color: Some(color),
                    fill_style,
                    show_pointer: matches!(mode, GaugeMode::Fill),
                    thickness: if matches!(mode, GaugeMode::Needle) {
                        0.12
                    } else {
                        0.15
                    },
                    formatter: Some(self.fmt_val.clone()),
                    tick_marks: GaugeTickMarks {
                        major_divisions: 5,
                        minor_per_major: if matches!(mode, GaugeMode::Needle) {
                            0
                        } else {
                            1
                        },
                        show_labels: true,
                        ..Default::default()
                    },
                    live: true,
                    ..Default::default()
                })
                .with_value(metric.value);
            let g_id = cx
                .tree
                .add_child(gauge_grid_id, Box::new(g), None, i as i16);
            cx.tree.set_flex(g_id, gauge_flex);
            self.gauge_ids.push(g_id);
        }
        // ─── Combined row: CPU Cores (left) + Metrics History (right) ───
        let combined_box = cx.tree.add_child(
            dashboard_col,
            Box::new(GroupBox::new(NodeId(0), "CPU Cores / Metrics")),
            None,
            1,
        );
        let combined_row = cx.tree.add_child(
            combined_box,
            Box::new(
                Flex::row()
                    .with_wrap()
                    .with_spacing(8.0)
                    .with_align_items(halcyon::core::layout::Alignment::Start),
            ),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            combined_box,
            GroupBox::new(combined_row, "CPU Cores / Metrics")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Left: CPU Cores — single row of vertical bars
        let cores_col = cx.tree.add_child(
            combined_row,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            0,
        );
        cx.tree.set_flex(
            cores_col,
            FlexParams {
                grow: 1.0,
                shrink: 1.0,
                basis: 250.0,
            },
        );

        let cores_row =
            cx.tree
                .add_child(cores_col, Box::new(Flex::row().with_spacing(1.0)), None, 0);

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
        for i in 0..self.engine.cores.len() {
            let color = core_palette[i % core_palette.len()];
            let lg = LinearGauge::new(LinearGaugeConfig {
                min: 0.0,
                max: 100.0,
                orientation: LinearGaugeOrientation::Vertical,
                fill_color: Some(color),
                bar_height: 8.0,
                live: true,
                ..Default::default()
            })
            .with_value(self.engine.cores[i].value);
            let lg_id = cx.tree.add_child(cores_row, Box::new(lg), None, i as i16);
            cx.tree.set_flex(lg_id, FlexParams::flexible(1.0));
            self.core_ids.push(lg_id);
        }

        // Middle: Horizontal linear gauges
        let linear_col = cx.tree.add_child(
            combined_row,
            Box::new(Flex::column().with_spacing(2.0)),
            None,
            1,
        );
        cx.tree.set_flex(
            linear_col,
            FlexParams {
                grow: 1.0,
                shrink: 1.0,
                basis: 250.0,
            },
        );

        let linear_specs: &[(&str, &Metric, Color)] = &[
            ("Alpha", &self.engine.alpha, Color::from_hex(0x2ECC71)),
            ("Beta", &self.engine.beta, Color::from_hex(0x3498DB)),
            ("Gamma", &self.engine.gamma, Color::from_hex(0x00BCD4)),
            ("Delta", &self.engine.delta, Color::from_hex(0xF39C12)),
            ("Omega", &self.engine.omega, Color::from_hex(0x1ABC9C)),
        ];

        for (i, (_label, metric, color)) in linear_specs.iter().enumerate() {
            let lg = LinearGauge::new(LinearGaugeConfig {
                min: 0.0,
                max: 100.0,
                orientation: LinearGaugeOrientation::Horizontal,
                fill_color: Some(*color),
                label: None,
                show_value: true,
                formatter: Some(self.fmt_val.clone()),
                bar_height: 18.0,
                live: true,
                ..Default::default()
            })
            .with_value(metric.value);
            let lg_id = cx.tree.add_child(linear_col, Box::new(lg), None, i as i16);
            self.linear_gauge_ids.push(lg_id);
        }

        // Right: Metrics History
        let metrics_col = cx.tree.add_child(
            combined_row,
            Box::new(Flex::column().with_spacing(4.0)),
            None,
            2,
        );
        cx.tree.set_flex(
            metrics_col,
            FlexParams {
                grow: 1.0,
                shrink: 1.0,
                basis: 250.0,
            },
        );

        let spark_grid = FlowGrid::new(130.0).with_spacing(4.0);
        let spark_flex = spark_grid.item_flex_params();
        let spark_grid_id = cx
            .tree
            .add_child(metrics_col, Box::new(spark_grid), None, 0);

        let sparkline_specs: &[(&str, &Metric, Color)] = &[
            ("Alpha", &self.engine.alpha, Color::from_hex(0x2ECC71)),
            ("Beta", &self.engine.beta, Color::from_hex(0x3498DB)),
            ("Gamma", &self.engine.gamma, Color::from_hex(0x00BCD4)),
            ("Delta", &self.engine.delta, Color::from_hex(0xF39C12)),
            ("Spark A", &self.engine.spark_a, Color::from_hex(0x9B59B6)),
            ("Spark B", &self.engine.spark_b, Color::from_hex(0xE74C3C)),
        ];

        for (i, (name, metric, color)) in sparkline_specs.iter().enumerate() {
            let item_col = cx.tree.add_child(
                spark_grid_id,
                Box::new(Flex::column().with_spacing(2.0)),
                None,
                i as i16,
            );
            cx.tree.set_flex(item_col, spark_flex);

            // Row: name + value on one line
            let name_val_row =
                cx.tree
                    .add_child(item_col, Box::new(Flex::row().with_spacing(4.0)), None, 0);
            cx.tree.add_child(
                name_val_row,
                Box::new(Label::new(*name).with_size(11.0)),
                None,
                0,
            );
            let spacer = cx
                .tree
                .add_child(name_val_row, Box::new(FlexSpacer::new()), None, 1);
            cx.tree.set_flex(spacer, FlexParams::flexible(1.0));
            let val_text = format!("{:.1}", metric.value);
            let val_label_id = cx.tree.add_child(
                name_val_row,
                Box::new(Label::new(&val_text).with_size(11.0)),
                None,
                2,
            );
            self.spark_value_label_ids.push(val_label_id);

            // Sparkline below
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
            let spark_id = cx.tree.add_child(item_col, Box::new(spark), None, 1);
            self.sparkline_ids.push(spark_id);
        }

        // ─── Section: System Status ──────────────────────
        let status_box = cx.tree.add_child(
            dashboard_col,
            Box::new(GroupBox::new(NodeId(0), "System Status")),
            None,
            2,
        );
        let status_row = cx.tree.add_child(
            status_box,
            Box::new(Flex::row().with_wrap().with_spacing(16.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            status_box,
            GroupBox::new(status_row, "System Status")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        let pb1 = ProgressBar::new()
            .with_value((self.engine.beta.value / 100.0) as f32)
            .with_label("Log Disk")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        let pb1_id = cx.tree.add_child(status_row, Box::new(pb1), None, 0);
        cx.tree.set_flex(pb1_id, FlexParams::flexible(1.0));
        self.progress_ids.push(pb1_id);

        let pb2 = ProgressBar::new()
            .with_value((self.engine.omega.value / 100.0) as f32)
            .with_label("Cache Hit")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        let pb2_id = cx.tree.add_child(status_row, Box::new(pb2), None, 1);
        cx.tree.set_flex(pb2_id, FlexParams::flexible(1.0));
        self.progress_ids.push(pb2_id);

        // Bottom padding
        cx.tree
            .add_child(dashboard_col, Box::new(FixedSpacer::vertical(4.0)), None, 3);
    }

    fn update_values(&self, tree: &mut halcyon::core::widget_tree::WidgetTree) {
        use halcyon::core::widget_tree::WidgetDirty;
        use halcyon::widgets::gauge::Gauge;
        use halcyon::widgets::linear_gauge::LinearGauge;
        use halcyon::widgets::sparkline::Sparkline;

        // Update main gauges
        let gauge_metrics = [
            &self.engine.alpha,
            &self.engine.beta,
            &self.engine.gamma,
            &self.engine.delta,
            &self.engine.omega,
        ];
        for (&node_id, metric) in self.gauge_ids.iter().zip(gauge_metrics.iter()) {
            if let Some(node) = tree.node_mut(node_id) {
                if let Some(gauge) = node.widget.as_any_mut().downcast_mut::<Gauge>() {
                    gauge.set_value(metric.value);
                }
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }

        // Update core gauges
        for (i, &node_id) in self.core_ids.iter().enumerate() {
            if i < self.engine.cores.len() {
                if let Some(node) = tree.node_mut(node_id) {
                    if let Some(lg) = node.widget.as_any_mut().downcast_mut::<LinearGauge>() {
                        lg.set_value(self.engine.cores[i].value);
                    }
                    node.dirty_flags = WidgetDirty::PaintOnly;
                }
            }
        }

        // Update horizontal linear gauges
        let linear_metrics: Vec<&Metric> = vec![
            &self.engine.alpha,
            &self.engine.beta,
            &self.engine.gamma,
            &self.engine.delta,
            &self.engine.omega,
        ];
        for (&node_id, metric) in self.linear_gauge_ids.iter().zip(linear_metrics.iter()) {
            if let Some(node) = tree.node_mut(node_id) {
                if let Some(lg) = node.widget.as_any_mut().downcast_mut::<LinearGauge>() {
                    lg.set_value(metric.value);
                }
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }

        // Update sparklines
        let spark_metrics: Vec<&Metric> = vec![
            &self.engine.alpha,
            &self.engine.beta,
            &self.engine.gamma,
            &self.engine.delta,
            &self.engine.spark_a,
            &self.engine.spark_b,
        ];
        for (&node_id, metric) in self.sparkline_ids.iter().zip(spark_metrics.iter()) {
            if let Some(node) = tree.node_mut(node_id) {
                if let Some(spark) = node.widget.as_any_mut().downcast_mut::<Sparkline>() {
                    if let Some(hist) = &metric.history {
                        spark.set_data(hist.iter().copied().collect());
                    }
                }
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }

        // Update sparkline value labels
        let spark_label_metrics: Vec<&Metric> = vec![
            &self.engine.alpha,
            &self.engine.beta,
            &self.engine.gamma,
            &self.engine.delta,
            &self.engine.spark_a,
            &self.engine.spark_b,
        ];
        for (&node_id, metric) in self
            .spark_value_label_ids
            .iter()
            .zip(spark_label_metrics.iter())
        {
            if let Some(node) = tree.node_mut(node_id) {
                if let Some(label) = node.widget.as_any_mut().downcast_mut::<Label>() {
                    label.set_text(format!("{:.1}", metric.value));
                }
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }

        // Update progress bars
        let pb_values = [
            (self.engine.beta.value / 100.0) as f32,
            (self.engine.omega.value / 100.0) as f32,
        ];
        for (&node_id, &val) in self.progress_ids.iter().zip(pb_values.iter()) {
            if let Some(node) = tree.node_mut(node_id) {
                if let Some(pb) = node
                    .widget
                    .as_any_mut()
                    .downcast_mut::<halcyon::widgets::progress_bar::ProgressBar>()
                {
                    pb.set_value(val);
                }
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }

        // Update FPS label
        if let Some(node_id) = self.fps_label_id {
            if let Some(node) = tree.node_mut(node_id) {
                if let Some(label) = node.widget.as_any_mut().downcast_mut::<Label>() {
                    label.set_text(format!("{:.0} fps", self.fps));
                }
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }

        // Update uptime label
        if let Some(node_id) = self.uptime_label_id {
            let uptime = self.engine.uptime();
            if let Some(node) = tree.node_mut(node_id) {
                if let Some(label) = node.widget.as_any_mut().downcast_mut::<Label>() {
                    label.set_text(format!(
                        "uptime: {:02}:{:02}:{:02}",
                        uptime.as_secs() / 3600,
                        (uptime.as_secs() % 3600) / 60,
                        uptime.as_secs() % 60,
                    ));
                }
                node.dirty_flags = WidgetDirty::PaintOnly;
            }
        }
    }
}

impl Screen for ShowcaseScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        // Clear retained IDs — tree is being rebuilt
        self.gauge_ids.clear();
        self.core_ids.clear();
        self.linear_gauge_ids.clear();
        self.sparkline_ids.clear();
        self.spark_value_label_ids.clear();
        self.progress_ids.clear();
        self.fps_label_id = None;
        self.uptime_label_id = None;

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
                    self.engine.alpha.value,
                    self.engine.beta.value,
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
        let fps_id = cx
            .tree
            .add_child(status_row, Box::new(Label::new(&fps_str)), None, 1);
        self.fps_label_id = Some(fps_id);
        cx.tree
            .add_child(status_row, Box::new(Label::new("\u{2502}")), None, 2);
        let uptime_id = cx
            .tree
            .add_child(status_row, Box::new(Label::new(&uptime_str)), None, 3);
        self.uptime_label_id = Some(uptime_id);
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
                self.needs_rebuild = true;
            }
        }

        // Poll breadcrumb sink — clicking "Halcyon Ops" goes to Dashboard
        if let Some(crumb_id) = self.breadcrumb_sink.take() {
            if crumb_id == CrumbId(0) {
                self.current_section = Section::Dashboard;
                self.needs_rebuild = true;
            }
        }

        // Demo Law: never consume input, never consume Escape
        false
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::replace(&mut self.needs_rebuild, false)
    }

    fn update(&mut self, tree: &mut halcyon::core::widget_tree::WidgetTree) {
        self.engine.tick();
        if !self.gauge_ids.is_empty() {
            self.update_values(tree);
        }

        self.frame_count += 1;
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_fps_update).as_secs_f64();
        if elapsed >= 0.5 {
            self.fps = self.frame_count as f64 / elapsed;
            self.frame_count = 0;
            self.last_fps_update = now;
        }
    }

    fn mark_rebuild(&mut self) {}

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}
}

fn main() {
    let app = App::new(AppConfig::new("Halcyon Ops \u{2014} Showcase").with_size(1400.0, 900.0));
    app.run(ShowcaseScreen::new());
}
