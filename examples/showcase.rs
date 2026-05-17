// Halcyon — Showcase App
// Single-screen demo with tabbed navigation, breadcrumbs, and status bar.
// Content for each section is added in subsequent tasks.

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::layout::FlexParams;
use halcyon::core::paint::Color;
use halcyon::core::scroll_container::HorizontalScrollLink;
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
use halcyon::widgets::linear_gauge::{
    LinearGauge, LinearGaugeConfig, LinearGaugeOrientation, paint_linear_gauge,
};
use halcyon::widgets::list_view::{CellPainter, DefaultCellPainter, ListView};
use halcyon::widgets::panel::Panel;
use halcyon::widgets::progress_bar::ProgressBar;
use halcyon::widgets::scroll_area::ScrollArea;
use halcyon::widgets::sparkline::{Sparkline, SparklineConfig};
use halcyon::widgets::tab_bar::{TabBar, TabId};
use halcyon::widgets::tabular_view::Column;
use halcyon::widgets::tabular_view::column::ColumnId;
use halcyon::widgets::tabular_view::data_adapter::{
    CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode,
    ValueState,
};
use halcyon::widgets::tabular_view::row::RowId;
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ─── Section enum ────────────────────────────────────────
//
// Seven honest widget categories. Each variant maps to one tab.
// Tab order = enum declaration order (tab_id derives from discriminant).
// Per-tab content is built by a dedicated `build_<section>` method;
// tabs without a dedicated method fall through to the placeholder
// Label in `build()`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Indicators,
    Controls,
    Text,
    Tables,
    LiveData,
    Plot,
    Overlays,
}

impl Section {
    fn label(self) -> &'static str {
        match self {
            Section::Indicators => "Indicators",
            Section::Controls => "Controls",
            Section::Text => "Text",
            Section::Tables => "Tables",
            Section::LiveData => "Live Data",
            Section::Plot => "Plot",
            Section::Overlays => "Overlays",
        }
    }

    fn tab_id(self) -> TabId {
        TabId(self as u32 + 1)
    }

    fn from_tab_id(id: TabId) -> Option<Self> {
        match id.0 {
            1 => Some(Section::Indicators),
            2 => Some(Section::Controls),
            3 => Some(Section::Text),
            4 => Some(Section::Tables),
            5 => Some(Section::LiveData),
            6 => Some(Section::Plot),
            7 => Some(Section::Overlays),
            _ => None,
        }
    }

    fn all() -> &'static [Section] {
        &[
            Section::Indicators,
            Section::Controls,
            Section::Text,
            Section::Tables,
            Section::LiveData,
            Section::Plot,
            Section::Overlays,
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
            let rand_norm = ((self.seed >> 32) as f64) / (u32::MAX as f64);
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
            omega: Metric::new(0.0, -100.0, 100.0, 0xFACE_CAFE, 120, true),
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

// ─── Processes (ListView consumer) ─────────────────────

/// Single process row's data — typed, not stringly-typed.
struct ProcessRow {
    pid: i64,
    name: String,
    /// CPU usage percentage, 0.0–100.0.
    cpu: f64,
    /// Memory usage in megabytes (1 GB == 1024.0 MB).
    mem_mb: f64,
    status: String,
}

/// Column-id lookup populated after `ListView::add_column` calls return.
#[derive(Default)]
struct ProcessesColumns {
    pid: Option<ColumnId>,
    name: Option<ColumnId>,
    cpu: Option<ColumnId>,
    mem: Option<ColumnId>,
    status: Option<ColumnId>,
}

/// SPEC-HAL-188 `DataSource` for the Processes table.
///
/// Snapshot mode: six static mock rows, no invalidations. RowIds are
/// freshly generated per construction (each tab switch yields a fresh
/// substrate epoch, which is acceptable for showcase mock data).
struct ProcessesDataSource {
    rows: Vec<RowId>,
    data: Vec<ProcessRow>,
    columns: ProcessesColumns,
    pending_events: Vec<DataInvalidationEvent>,
}

impl ProcessesDataSource {
    fn new() -> Self {
        let data = vec![
            ProcessRow {
                pid: 1234,
                name: "halcyon".into(),
                cpu: 12.5,
                mem_mb: 245.0,
                status: "Running".into(),
            },
            ProcessRow {
                pid: 1456,
                name: "rustc".into(),
                cpu: 85.2,
                mem_mb: 1228.8,
                status: "Running".into(),
            },
            ProcessRow {
                pid: 892,
                name: "wgpu-server".into(),
                cpu: 3.1,
                mem_mb: 180.0,
                status: "Sleeping".into(),
            },
            ProcessRow {
                pid: 5678,
                name: "node".into(),
                cpu: 45.8,
                mem_mb: 512.0,
                status: "Running".into(),
            },
            ProcessRow {
                pid: 4321,
                name: "Code Helper".into(),
                cpu: 8.3,
                mem_mb: 320.0,
                status: "Running".into(),
            },
            ProcessRow {
                pid: 2109,
                name: "firefox".into(),
                cpu: 22.1,
                mem_mb: 1843.2,
                status: "Running".into(),
            },
        ];
        let rows: Vec<RowId> = data.iter().map(|_| RowId::new()).collect();
        Self {
            rows,
            data,
            columns: ProcessesColumns::default(),
            pending_events: Vec::new(),
        }
    }

    fn set_columns(
        &mut self,
        pid: ColumnId,
        name: ColumnId,
        cpu: ColumnId,
        mem: ColumnId,
        status: ColumnId,
    ) {
        self.columns = ProcessesColumns {
            pid: Some(pid),
            name: Some(name),
            cpu: Some(cpu),
            mem: Some(mem),
            status: Some(status),
        };
    }

    fn row_index(&self, row_id: RowId) -> Option<usize> {
        self.rows.iter().position(|&r| r == row_id)
    }
}

impl DataSource for ProcessesDataSource {
    fn row_ids(&self) -> &[RowId] {
        &self.rows
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.rows.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        let Some(idx) = self.row_index(row) else {
            return ValueState::Missing;
        };
        let r = &self.data[idx];
        if Some(column) == self.columns.pid {
            ValueState::Ready(CellValue::Int(r.pid))
        } else if Some(column) == self.columns.name {
            ValueState::Ready(CellValue::String(r.name.clone()))
        } else if Some(column) == self.columns.cpu {
            ValueState::Ready(CellValue::Float(r.cpu))
        } else if Some(column) == self.columns.mem {
            ValueState::Ready(CellValue::Float(r.mem_mb))
        } else if Some(column) == self.columns.status {
            ValueState::Ready(CellValue::String(r.status.clone()))
        } else {
            ValueState::Missing
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

/// SPEC-HAL-310 `CellPainter` for the Processes table.
///
/// CPU% and Mem columns paint a horizontal bar gauge via
/// `paint_linear_gauge` (SPEC-HAL-311). Other columns delegate to
/// `DefaultCellPainter` (text rendering). Mirrors the EventLog pattern
/// at `src/widgets/event_log/severity_painter.rs`.
///
/// Configs are built once and reused across paint calls (no per-frame
/// allocation). `show_value` is `false` because the 24-pixel substrate
/// row height does not accommodate both a 12-pixel bar and a line of
/// value text. The bar fill itself communicates the value.
struct ProcessesCellPainter {
    cpu_column: ColumnId,
    mem_column: ColumnId,
    cpu_config: LinearGaugeConfig,
    mem_config: LinearGaugeConfig,
    default: DefaultCellPainter,
}

impl ProcessesCellPainter {
    fn new(cpu_column: ColumnId, mem_column: ColumnId) -> Self {
        let cpu_config = LinearGaugeConfig {
            min: 0.0,
            max: 100.0,
            bar_height: 12.0,
            corner_radius: 2.0,
            show_value: false,
            ..Default::default()
        };
        let mem_config = LinearGaugeConfig {
            min: 0.0,
            max: 2048.0,
            bar_height: 12.0,
            corner_radius: 2.0,
            show_value: false,
            ..Default::default()
        };
        Self {
            cpu_column,
            mem_column,
            cpu_config,
            mem_config,
            default: DefaultCellPainter,
        }
    }
}

impl CellPainter for ProcessesCellPainter {
    fn paint_cell(
        &self,
        cx: &mut halcyon::core::widget::PaintContext,
        rect: halcyon::core::math::RectF,
        row_id: RowId,
        column_id: ColumnId,
        value: ValueState<CellValue>,
        selected: bool,
        font_size: f32,
        text_padding: f32,
    ) {
        if column_id == self.cpu_column || column_id == self.mem_column {
            let v = match value {
                ValueState::Ready(CellValue::Float(f)) => f,
                _ => return,
            };
            let cfg = if column_id == self.cpu_column {
                &self.cpu_config
            } else {
                &self.mem_config
            };
            // Center the bar vertically inside the row cell and inset
            // horizontally so the bar sits comfortably within the column
            // boundaries.
            let bar_h = cfg.bar_height;
            let bar_y = rect.y + (rect.height - bar_h) / 2.0;
            let inset = 4.0;
            let bar_w = (rect.width - 2.0 * inset).max(0.0);
            let bar_rect = halcyon::core::math::RectF::new(rect.x + inset, bar_y, bar_w, bar_h);
            paint_linear_gauge(cx, bar_rect, cfg, v);
        } else {
            self.default.paint_cell(
                cx,
                rect,
                row_id,
                column_id,
                value,
                selected,
                font_size,
                text_padding,
            );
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
            current_section: Section::Indicators,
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
            sparkline_ids: Vec::new(),
            spark_value_label_ids: Vec::new(),
            progress_ids: Vec::new(),
            fps_label_id: None,
            uptime_label_id: None,
        }
    }
}

impl ShowcaseScreen {
    fn build_indicators(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        self.gauge_ids.clear();
        self.core_ids.clear();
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
        let gauge_col = cx.tree.add_child(
            gauges_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        let gauge_row1 =
            cx.tree
                .add_child(gauge_col, Box::new(Flex::row().with_spacing(8.0)), None, 0);
        let gauge_row2 =
            cx.tree
                .add_child(gauge_col, Box::new(Flex::row().with_spacing(8.0)), None, 1);
        halcyon::replace_widget!(
            cx.tree,
            gauges_box,
            GroupBox::new(gauge_col, "System Gauges")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Demo gauges — all fake data, various styles
        let gauge_specs: &[(&str, &Metric, Color, GaugeFillStyle, GaugeMode, f32, f64)] = &[
            (
                "CPU",
                &self.engine.alpha,
                Color::from_hex(0x3498DB),
                GaugeFillStyle::ZoneColored,
                GaugeMode::Fill,
                270.0,
                0.0,
            ),
            (
                "MEMORY",
                &self.engine.beta,
                Color::from_hex(0x3498DB),
                GaugeFillStyle::IntensityRamp,
                GaugeMode::Fill,
                270.0,
                0.0,
            ),
            (
                "DISK I/O",
                &self.engine.gamma,
                Color::from_hex(0x00BCD4),
                GaugeFillStyle::Solid,
                GaugeMode::Needle,
                270.0,
                0.0,
            ),
            (
                "NETWORK",
                &self.engine.delta,
                Color::from_hex(0xE74C3C),
                GaugeFillStyle::Solid,
                GaugeMode::Fill,
                360.0,
                0.0,
            ),
        ];

        let zones = vec![
            GaugeZone {
                start: 0.0,
                end: 30.0,
                color: Color::from_hex(0x3498DB), // blue — idle
            },
            GaugeZone {
                start: 30.0,
                end: 60.0,
                color: Color::from_hex(0x2ECC71), // green — normal
            },
            GaugeZone {
                start: 60.0,
                end: 85.0,
                color: Color::from_hex(0xF39C12), // orange — warning
            },
            GaugeZone {
                start: 85.0,
                end: 100.0,
                color: Color::from_hex(0xE74C3C), // red — critical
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
            let (parent, order) = if i < 3 {
                (gauge_row1, i as i16)
            } else {
                (gauge_row2, (i - 3) as i16)
            };
            let g_id = cx.tree.add_child(parent, Box::new(g), None, order);
            cx.tree.set_flex(g_id, FlexParams::flexible(1.0));
            self.gauge_ids.push(g_id);
        }

        // GPU: Bidirectional sentiment gauge (origin at center = 0)
        let gpu_gauge = Gauge::new()
            .with_config(GaugeConfig {
                min: -100.0,
                max: 100.0,
                origin: 0.0,
                arc_degrees: 270.0,
                zones: Vec::new(),
                mode: GaugeMode::Fill,
                label: Some("GPU".to_string()),
                fill_color: Some(Color::from_hex(0x2ECC71)),
                fill_color_negative: Some(Color::from_hex(0xE74C3C)),
                fill_style: GaugeFillStyle::IntensityRamp,
                show_pointer: true,
                thickness: 0.15,
                formatter: Some(self.fmt_val.clone()),
                tick_marks: GaugeTickMarks {
                    major_divisions: 4,
                    minor_per_major: 1,
                    show_labels: true,
                    ..Default::default()
                },
                live: true,
                ..Default::default()
            })
            .with_value(0.0);
        let gpu_id = cx.tree.add_child(gauge_row2, Box::new(gpu_gauge), None, 1);
        cx.tree.set_flex(gpu_id, FlexParams::flexible(1.0));
        self.gauge_ids.push(gpu_id);

        // ─── Combined row: CPU Cores (left) + Metrics History (right) ───
        // ─── Section: Metrics ──────────────────────
        let metrics_box = cx.tree.add_child(
            dashboard_col,
            Box::new(GroupBox::new(NodeId(0), "Metrics")),
            None,
            1,
        );
        let metrics_grid = FlowGrid::new(180.0).with_spacing(8.0);
        let metrics_flex = metrics_grid.item_flex_params();
        let metrics_grid_id = cx
            .tree
            .add_child(metrics_box, Box::new(metrics_grid), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            metrics_box,
            GroupBox::new(metrics_grid_id, "System Metrics")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        let metric_specs: &[(&str, &Metric, Color)] = &[
            ("CPU", &self.engine.alpha, Color::from_hex(0x2ECC71)),
            ("Memory", &self.engine.beta, Color::from_hex(0x3498DB)),
            ("Disk I/O", &self.engine.gamma, Color::from_hex(0x00BCD4)),
            ("Network", &self.engine.delta, Color::from_hex(0xF39C12)),
            ("GPU", &self.engine.omega, Color::from_hex(0x1ABC9C)),
            (
                "Requests/s",
                &self.engine.spark_a,
                Color::from_hex(0x9B59B6),
            ),
            ("Latency", &self.engine.spark_b, Color::from_hex(0xE74C3C)),
        ];

        for (i, (name, metric, color)) in metric_specs.iter().enumerate() {
            let card = cx.tree.add_child(
                metrics_grid_id,
                Box::new(Flex::column().with_spacing(2.0)),
                None,
                i as i16,
            );
            cx.tree.set_flex(card, metrics_flex);

            // Row 1: name + value
            let header = cx.tree.add_child(card, Box::new(Flex::row()), None, 0);
            cx.tree
                .add_child(header, Box::new(Label::new(*name).with_size(11.0)), None, 0);
            cx.tree
                .add_child(header, Box::new(FixedSpacer::horizontal(6.0)), None, 1);
            let val_label_id = cx.tree.add_child(
                header,
                Box::new(Label::new(&format!("{:.1}", metric.value)).with_size(11.0)),
                None,
                2,
            );
            self.spark_value_label_ids.push(val_label_id);

            // Row 2: horizontal bar
            let lg = LinearGauge::new(LinearGaugeConfig {
                min: 0.0,
                max: match *name {
                    "Requests/s" => 1000.0,
                    "Latency" => 500.0,
                    _ => 100.0,
                },
                orientation: LinearGaugeOrientation::Horizontal,
                fill_color: Some(*color),
                bar_height: 6.0,
                corner_radius: 3.0,
                show_value: false,
                live: true,
                ..Default::default()
            })
            .with_value(metric.value);
            let lg_id = cx.tree.add_child(card, Box::new(lg), None, 1);
            self.core_ids.push(lg_id);

            // Row 3: sparkline
            let data: Vec<f64> = metric
                .history
                .as_ref()
                .map(|h| h.iter().copied().collect())
                .unwrap_or_default();
            let spark = Sparkline::new()
                .with_config(SparklineConfig {
                    width: 160.0,
                    height: 20.0,
                    color: Some(*color),
                    fill: true,
                    live: true,
                })
                .with_data(data);
            let spark_id = cx.tree.add_child(card, Box::new(spark), None, 2);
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
            .with_label("Disk Usage")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        let pb1_id = cx.tree.add_child(status_row, Box::new(pb1), None, 0);
        cx.tree.set_flex(pb1_id, FlexParams::flexible(1.0));
        self.progress_ids.push(pb1_id);

        let pb2 = ProgressBar::new()
            .with_value((self.engine.omega.value / 100.0) as f32)
            .with_label("Memory Pool")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        let pb2_id = cx.tree.add_child(status_row, Box::new(pb2), None, 1);
        cx.tree.set_flex(pb2_id, FlexParams::flexible(1.0));
        self.progress_ids.push(pb2_id);

        // Bottom padding
        cx.tree
            .add_child(dashboard_col, Box::new(FixedSpacer::vertical(4.0)), None, 3);
    }

    fn build_controls(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let scroll = cx
            .tree
            .add_child(parent, Box::new(ScrollArea::new(NodeId(0))), None, 0);
        cx.tree.set_flex(scroll, FlexParams::flexible(1.0));

        let col = cx
            .tree
            .add_child(scroll, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(cx.tree, scroll, ScrollArea::new(col));

        // ─── GroupBox: Text Input ───
        let text_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Text Input")),
            None,
            0,
        );
        let text_col = cx.tree.add_child(
            text_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            text_box,
            GroupBox::new(text_col, "Text Input")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // TextField
        let tf =
            halcyon::widgets::text_field::TextField::new().with_placeholder("Enter hostname...");
        cx.tree.add_child(text_col, Box::new(tf), None, 0);

        // TextField with initial value
        let tf2 = halcyon::widgets::text_field::TextField::new()
            .with_text("192.168.1.100")
            .with_placeholder("IP Address");
        cx.tree.add_child(text_col, Box::new(tf2), None, 1);

        // SpinBox
        let sb = halcyon::widgets::spin_box::SpinBox::new()
            .with_label("Port")
            .with_value(8080)
            .with_min(1)
            .with_max(65535)
            .with_step(1);
        cx.tree.add_child(text_col, Box::new(sb), None, 2);

        // TextArea
        let ta = halcyon::widgets::text_area::TextArea::new()
            .with_text("# Server Configuration\nmax_connections = 1024\ntimeout_ms = 5000\nlog_level = info")
            .with_min_height(80.0);
        cx.tree.add_child(text_col, Box::new(ta), None, 3);

        // ─── GroupBox: Selection ───
        let sel_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Selection")),
            None,
            1,
        );
        let sel_col =
            cx.tree
                .add_child(sel_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sel_box,
            GroupBox::new(sel_col, "Selection")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Checkbox row
        let check_row = cx.tree.add_child(
            sel_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            0,
        );
        let cb1 = halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Enable logging");
        cx.tree.add_child(check_row, Box::new(cb1), None, 0);
        let cb2 = halcyon::widgets::checkbox::Checkbox::new().with_label("Verbose output");
        cx.tree.add_child(check_row, Box::new(cb2), None, 1);
        let cb3 = halcyon::widgets::checkbox::Checkbox::checked(true).with_label("Auto-restart");
        cx.tree.add_child(check_row, Box::new(cb3), None, 2);

        // Switch row
        let switch_row = cx.tree.add_child(
            sel_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            1,
        );
        let sw1 = halcyon::widgets::switch::Switch::new().with_label("Dark mode");
        cx.tree.add_child(switch_row, Box::new(sw1), None, 0);
        let sw2 = halcyon::widgets::switch::Switch::on(true).with_label("Notifications");
        cx.tree.add_child(switch_row, Box::new(sw2), None, 1);

        // SegmentedControl
        let sc = halcyon::widgets::segmented_control::SegmentedControl::new(
            vec![
                halcyon::widgets::segmented_control::Segment::new("Overview"),
                halcyon::widgets::segmented_control::Segment::new("Details"),
                halcyon::widgets::segmented_control::Segment::new("History"),
                halcyon::widgets::segmented_control::Segment::new("Settings"),
            ],
            0,
        );
        cx.tree.add_child(sel_col, Box::new(sc), None, 2);

        // ─── GroupBox: Range ───
        let range_box =
            cx.tree
                .add_child(col, Box::new(GroupBox::new(NodeId(0), "Range")), None, 2);
        let range_col = cx.tree.add_child(
            range_box,
            Box::new(Flex::column().with_spacing(8.0)),
            None,
            0,
        );
        halcyon::replace_widget!(
            cx.tree,
            range_box,
            GroupBox::new(range_col, "Range")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Slider
        let sl = halcyon::widgets::slider::Slider::new(0.0, 1.0)
            .with_label("Volume")
            .with_value(0.7);
        cx.tree.add_child(range_col, Box::new(sl), None, 0);

        // Slider with different value
        let sl2 = halcyon::widgets::slider::Slider::new(0.0, 1.0)
            .with_label("Brightness")
            .with_value(0.45);
        cx.tree.add_child(range_col, Box::new(sl2), None, 1);

        // RangeSlider
        let rs = halcyon::widgets::range_slider::RangeSlider::new(0.0, 1000.0, 200.0, 800.0)
            .with_label("Price range");
        cx.tree.add_child(range_col, Box::new(rs), None, 2);

        // ─── GroupBox: Buttons & Actions ───
        let btn_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Buttons & Actions")),
            None,
            3,
        );
        let btn_col =
            cx.tree
                .add_child(btn_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            btn_box,
            GroupBox::new(btn_col, "Buttons & Actions")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Button row
        let btn_row = cx.tree.add_child(
            btn_col,
            Box::new(Flex::row().with_spacing(8.0).with_wrap()),
            None,
            0,
        );

        let b1 = cx.tree.add_child(
            btn_row,
            Box::new(Button::new(NodeId(0)).with_padding(8.0)),
            None,
            0,
        );
        let b1_label = cx
            .tree
            .add_child(b1, Box::new(Label::new("Apply")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b1,
            Button::new(b1_label).with_padding(8.0).on_click(|| {
                println!("Apply clicked");
            })
        );

        let b2 = cx.tree.add_child(
            btn_row,
            Box::new(Button::new(NodeId(0)).with_padding(8.0)),
            None,
            1,
        );
        let b2_label = cx
            .tree
            .add_child(b2, Box::new(Label::new("Reset")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b2,
            Button::new(b2_label).with_padding(8.0).on_click(|| {
                println!("Reset clicked");
            })
        );

        let b3 = cx.tree.add_child(
            btn_row,
            Box::new(Button::new(NodeId(0)).with_padding(8.0)),
            None,
            2,
        );
        let b3_label = cx
            .tree
            .add_child(b3, Box::new(Label::new("Cancel")), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            b3,
            Button::new(b3_label).with_padding(8.0).on_click(|| {
                println!("Cancel clicked");
            })
        );

        // Progress bars in different styles
        let pb_row = cx.tree.add_child(
            btn_col,
            Box::new(Flex::row().with_spacing(16.0).with_wrap()),
            None,
            1,
        );
        let pb2 = ProgressBar::new()
            .with_value(0.45)
            .with_label("Bar")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Bar);
        cx.tree.add_child(pb_row, Box::new(pb2), None, 0);

        let pb3 = ProgressBar::new()
            .with_value(0.80)
            .with_label("Pill")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        cx.tree.add_child(pb_row, Box::new(pb3), None, 1);

        // ─── GroupBox: Dropdowns & Pickers ───
        let dp_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Dropdowns & Pickers")),
            None,
            4,
        );
        let dp_col = cx
            .tree
            .add_child(dp_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            dp_box,
            GroupBox::new(dp_col, "Dropdowns & Pickers")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Single row: Environment | Start Date | Schedule Time | Theme Color
        let dp_row = cx
            .tree
            .add_child(dp_col, Box::new(Flex::row().with_spacing(12.0)), None, 0);

        // Environment (grow=0)
        let env_col =
            cx.tree
                .add_child(dp_row, Box::new(Flex::column().with_spacing(2.0)), None, 0);
        cx.tree
            .add_child(env_col, Box::new(Label::new("Environment")), None, 0);
        let cb = halcyon::widgets::combo_box::ComboBox::simple(vec![
            "Production".into(),
            "Staging".into(),
            "Development".into(),
            "Testing".into(),
            "Canary".into(),
        ]);
        cx.tree.add_child(env_col, Box::new(cb), None, 1);

        // Start Date (grow=0)
        let sd_col = cx
            .tree
            .add_child(dp_row, Box::new(Flex::column().with_spacing(2.0)), None, 1);
        cx.tree
            .add_child(sd_col, Box::new(Label::new("Start Date")), None, 0);
        let dpf = halcyon::widgets::date_picker_field::DatePickerField::new();
        cx.tree.add_child(sd_col, Box::new(dpf), None, 1);

        // Schedule Time (grow=0)
        let st_col = cx.tree.add_child(
            dp_row,
            Box::new(
                Flex::column()
                    .with_spacing(2.0)
                    .with_align_items(halcyon::core::layout::Alignment::Start),
            ),
            None,
            2,
        );
        cx.tree
            .add_child(st_col, Box::new(Label::new("Schedule Time")), None, 0);
        let tp = halcyon::widgets::time_picker::TimePicker::new(
            halcyon::widgets::time_picker::TimeValue::new(14, 30, None),
        );
        cx.tree.add_child(st_col, Box::new(tp), None, 1);

        // Theme Color (grow=0)
        let tc_col = cx.tree.add_child(
            dp_row,
            Box::new(
                Flex::column()
                    .with_spacing(2.0)
                    .with_align_items(halcyon::core::layout::Alignment::Start),
            ),
            None,
            3,
        );
        cx.tree
            .add_child(tc_col, Box::new(Label::new("Theme Color")), None, 0);
        let cpf = halcyon::widgets::color_picker_field::ColorPickerField::new()
            .with_color(Color::from_hex(0xFF0000));
        cx.tree.add_child(tc_col, Box::new(cpf), None, 1);

        // ─── GroupBox: Radio & Tags ───
        let rt_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Radio & Tags")),
            None,
            5,
        );
        let rt_col = cx
            .tree
            .add_child(rt_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            rt_box,
            GroupBox::new(rt_col, "Radio & Tags")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // RadioGroup — Size selection
        let rg_options = [
            (halcyon::widgets::radio_group::RadioId(0), "Small"),
            (halcyon::widgets::radio_group::RadioId(1), "Medium"),
            (halcyon::widgets::radio_group::RadioId(2), "Large"),
            (halcyon::widgets::radio_group::RadioId(3), "Custom"),
        ];
        let rg = halcyon::widgets::radio_group_widget::RadioGroup::with_labeled_options(
            halcyon::widgets::radio_group_widget::RadioGroupId(1),
            &rg_options,
        );
        cx.tree.add_child(rt_col, Box::new(rg), None, 0);

        // TagInput — pre-populated with rust/gpu/wgpu
        let tag_items = vec![
            halcyon::widgets::tag_input::TagItem {
                id: 0,
                label: "rust".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 1,
                label: "gpu".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 2,
                label: "wgpu".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 3,
                label: "wgsl".to_string(),
                group: None,
                enabled: true,
            },
            halcyon::widgets::tag_input::TagItem {
                id: 4,
                label: "shaders".to_string(),
                group: None,
                enabled: true,
            },
        ];
        let ti = halcyon::widgets::tag_input::TagInput::new()
            .with_items(tag_items)
            .with_selection(&[0, 1, 2]);
        cx.tree.add_child(rt_col, Box::new(ti), None, 1);

        // ─── GroupBox: Indicators ───
        let ind_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Indicators")),
            None,
            6,
        );
        let ind_col =
            cx.tree
                .add_child(ind_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            ind_box,
            GroupBox::new(ind_col, "Indicators")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // LinearGauge: Disk Usage
        let lg1 = LinearGauge::new(LinearGaugeConfig {
            min: 0.0,
            max: 100.0,
            label: Some("Disk Usage".to_string()),
            ..Default::default()
        })
        .with_value(72.0);
        cx.tree.add_child(ind_col, Box::new(lg1), None, 0);

        // LinearGauge: Network Load
        let lg2 = LinearGauge::new(LinearGaugeConfig {
            min: 0.0,
            max: 100.0,
            label: Some("Network Load".to_string()),
            ..Default::default()
        })
        .with_value(35.0);
        cx.tree.add_child(ind_col, Box::new(lg2), None, 1);

        // BusyIndicator
        let bi =
            halcyon::widgets::busy_indicator::BusyIndicator::new().with_label("Indexing files...");
        cx.tree.add_child(ind_col, Box::new(bi), None, 2);

        // Divider between sections
        cx.tree
            .add_child(ind_col, Box::new(Divider::horizontal()), None, 3);

        // SectionHeader
        let sh = halcyon::widgets::section_header::SectionHeader::new("Status Overview")
            .with_secondary("All systems operational");
        cx.tree.add_child(ind_col, Box::new(sh), None, 4);

        // ─── GroupBox: Sliders (Advanced) ───
        let sla_box = cx.tree.add_child(
            col,
            Box::new(GroupBox::new(NodeId(0), "Sliders (Advanced)")),
            None,
            7,
        );
        let sla_col =
            cx.tree
                .add_child(sla_box, Box::new(Flex::column().with_spacing(8.0)), None, 0);
        halcyon::replace_widget!(
            cx.tree,
            sla_box,
            GroupBox::new(sla_col, "Sliders (Advanced)")
                .with_background(Color::from_srgb(0.0, 0.0, 0.0, 0.015))
        );

        // Slider with editable value display (right side, default)
        let sl_val = halcyon::widgets::slider::Slider::new(0.0, 100.0)
            .with_value(42.0)
            .with_label("Opacity")
            .with_value_display();
        cx.tree.add_child(sla_col, Box::new(sl_val), None, 0);

        // Slider with value field on left side
        let sl_left = halcyon::widgets::slider::Slider::new(0.0, 100.0)
            .with_value(75.0)
            .with_label("Temperature")
            .with_value_display()
            .with_value_field_side(halcyon::widgets::slider::ValueFieldSide::Left);
        cx.tree.add_child(sla_col, Box::new(sl_left), None, 1);

        // Bottom padding
        cx.tree
            .add_child(col, Box::new(FixedSpacer::vertical(8.0)), None, 8);
    }

    fn build_tables(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        // SPEC-HAL-187/188 ListView consumer (TabularSubstrate projection).
        // Column geometry is owned by the substrate (INV-164-2): one
        // resolved width per column, shared by header / body / footer.
        // CPU% and Mem cells render horizontal bar gauges via a custom
        // CellPainter that calls paint_linear_gauge (SPEC-HAL-310 +
        // SPEC-HAL-311). Other columns delegate to DefaultCellPainter.

        let source = ProcessesDataSource::new();
        let mut list_view = ListView::new(source);

        let col_pid = list_view.add_column_raw("PID", Column::new(80.0).with_reorderable(false));
        let col_name = list_view.add_column_raw("Name", Column::new(200.0).with_flex(1.0));
        let col_cpu = list_view.add_column("CPU%", 160.0);
        let col_mem = list_view.add_column("Mem", 160.0);
        let col_status = list_view.add_column_raw(
            "Status",
            Column::new(100.0)
                .with_resizable(false)
                .with_reorderable(false),
        );

        list_view
            .adapter_mut()
            .source_mut()
            .set_columns(col_pid, col_name, col_cpu, col_mem, col_status);

        list_view.set_cell_painter(Box::new(ProcessesCellPainter::new(col_cpu, col_mem)));

        // Horizontal-scroll link binds header/body/footer to body scroll
        // (zero scroll here since columns fit, but wired per canonical
        // pattern in examples/listview.rs).
        let hscroll_link = HorizontalScrollLink::new();
        let hscroll_freeze = Rc::new(Cell::new(false));
        list_view.set_horizontal_scroll_link(hscroll_link.clone(), hscroll_freeze.clone());

        // Create body and footer widgets BEFORE moving list_view into the
        // tree — they share Rc<RefCell<ListViewCore>> state with it.
        let body_widget = list_view.create_body_widget();
        let footer_widget = list_view.create_footer_widget();

        // Tree:
        //   parent
        //     └─ ListView (flexible 1.0)
        //          ├─ ScrollArea (unwired, h-scrollbar on, link wired)
        //          │     └─ ListViewBody  ← scroll_area.wire_content(body_id)
        //          └─ ListViewFooter (0-height; required for resize completeness)
        let lv_id = cx.tree.add_child(parent, Box::new(list_view), None, 0);
        cx.tree.set_flex(lv_id, FlexParams::flexible(1.0));

        let scroll_area = ScrollArea::new_unwired()
            .enable_horizontal_scrollbar(true)
            .with_horizontal_scroll_link(hscroll_link)
            .with_horizontal_freeze(hscroll_freeze);
        let sa_id = cx.tree.add_child(lv_id, Box::new(scroll_area), None, 0);
        let body_id = cx.tree.add_child(sa_id, Box::new(body_widget), None, 0);
        if let Some(node) = cx.tree.node_mut(sa_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }
        cx.tree.add_child(lv_id, Box::new(footer_widget), None, 0);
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
        let core_bar_metrics = [
            &self.engine.alpha,
            &self.engine.beta,
            &self.engine.gamma,
            &self.engine.delta,
            &self.engine.omega,
            &self.engine.spark_a,
            &self.engine.spark_b,
        ];
        for (&node_id, metric) in self.core_ids.iter().zip(core_bar_metrics.iter()) {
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
            &self.engine.omega,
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
            &self.engine.omega,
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
        self.sparkline_ids.clear();
        self.spark_value_label_ids.clear();
        self.progress_ids.clear();
        self.fps_label_id = None;
        self.uptime_label_id = None;

        // BG prepass: Panel as root (bare Flex causes INV-BG-PREPASS crash)
        let panel_node = cx.mount_child(Box::new(Label::new("")));
        let outer = cx.tree.add_child(
            panel_node,
            Box::new(Flex::column().with_background(cx.app.theme.colors.surfaces.base0)),
            None,
            0,
        );
        halcyon::replace_widget!(cx.tree, panel_node, Panel::new(outer).with_padding(0.0));

        // slot 0: top padding
        cx.tree
            .add_child(outer, Box::new(FixedSpacer::vertical(4.0)), None, 0);

        // slot 1: breadcrumbs
        let mut breadcrumbs = Breadcrumbs::new(self.breadcrumb_sink.clone());
        breadcrumbs.set_crumbs(&[
            (CrumbId(0), "Halcyon Showcase", true),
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
            Section::Indicators => self.build_indicators(cx, content_node),
            Section::Controls => self.build_controls(cx, content_node),
            Section::Tables => self.build_tables(cx, content_node),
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
        // Demo Law: never consume input, never consume Escape
        false
    }

    fn flush_pending_actions(&mut self, _cx: &mut ScreenContext<'_>) {
        // Poll selection sinks once per frame, after all events have routed.
        // Doing this in handle_input (per-event, before dispatch) misses
        // single-event activations like `i` (TextInput only, no follow-up
        // KeyUp) that set the sink during dispatch_engine_action.
        if let Some(id) = self.tab_sink.take() {
            if let Some(section) = Section::from_tab_id(id) {
                self.current_section = section;
                self.needs_rebuild = true;
            }
        }

        // Poll breadcrumb sink — clicking "Halcyon Ops" goes to Dashboard
        if let Some(crumb_id) = self.breadcrumb_sink.take() {
            if crumb_id == CrumbId(0) {
                self.current_section = Section::Indicators;
                self.needs_rebuild = true;
            }
        }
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
    let app = App::new(AppConfig::new("Halcyon \u{2014} Showcase").with_size(780.0, 900.0));
    app.run(ShowcaseScreen::new());
}
