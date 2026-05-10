// SPEC-HAL-319: DevOps Dashboard composition script.
//
// Comprehensive wireframe example that exercises ALL widget types,
// SplitPane, TabLayout, FormSection assemblies, and complex nesting.
//
// Designed to stress-test wireframe designer mode with:
// - SplitPane (sidebar + main content)
// - TabLayout (4 tabs with different content)
// - GroupBox sections with diverse inputs
// - Every input widget: TextField, TextArea, ComboBox, Checkbox,
//   Switch, Slider, SpinBox, RadioGroup, SegmentedControl,
//   RangeSlider, TimePicker, DatePickerField, ColorPickerField
// - Every display widget: ProgressBar, Gauge, LinearGauge,
//   Sparkline, BusyIndicator, Divider, SectionHeader
//
// Usage:
//   Terminal 1: cargo run --example wireframe
//   Terminal 2: cargo run --example compose_dashboard

use std::time::Duration;
use tungstenite::Message;
use tungstenite::client::connect;
use tungstenite::stream::MaybeTlsStream;

const WS_URL: &str = "ws://localhost:9317";

type WsSocket = tungstenite::WebSocket<MaybeTlsStream<std::net::TcpStream>>;

fn main() {
    println!("=== DevOps Dashboard Composer ===");

    let (mut ws, _) = connect(WS_URL).expect("Failed to connect to Halcyon wireframe");
    println!("[Composer] Connected to wireframe");

    if let MaybeTlsStream::Plain(stream) = ws.get_ref() {
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
    }

    std::thread::sleep(Duration::from_millis(300));

    // Resize window for dashboard layout
    send(&mut ws, r#"{"SetWindowSize":{"width":1400,"height":900}}"#);
    std::thread::sleep(Duration::from_millis(100));

    let root_id = query_root_id(&mut ws);
    println!("[Composer] Root container ID: {}", root_id);

    // ================================================================
    // SPLIT LAYOUT: Sidebar (left) | Main Content (right)
    // ================================================================
    println!("\n[Composer] Creating split layout...");
    let (leading_id, trailing_id) = create_split_layout(&mut ws, root_id, "horizontal", 0.22);

    // ================================================================
    // LEFT SIDEBAR
    // ================================================================
    println!("\n[Composer] Building sidebar...");
    build_sidebar(&mut ws, leading_id);

    // ================================================================
    // RIGHT MAIN CONTENT — Tabbed
    // ================================================================
    println!("\n[Composer] Creating tab layout...");
    let tab_content_ids = create_tab_layout(
        &mut ws,
        trailing_id,
        &["Configuration", "Monitoring", "Deployment", "Schedule"],
    );

    // Tab 1: Configuration — exercises all input widgets
    if let Some(&config_tab) = tab_content_ids.get(0) {
        println!("\n[Composer] Building Configuration tab...");
        build_configuration_tab(&mut ws, config_tab);
    }

    // Tab 2: Monitoring — exercises all display widgets
    if let Some(&monitor_tab) = tab_content_ids.get(1) {
        println!("\n[Composer] Building Monitoring tab...");
        build_monitoring_tab(&mut ws, monitor_tab);
    }

    // Tab 3: Deployment — mixed interactive + display
    if let Some(&deploy_tab) = tab_content_ids.get(2) {
        println!("\n[Composer] Building Deployment tab...");
        build_deployment_tab(&mut ws, deploy_tab);
    }

    // Tab 4: Schedule — time-based widgets
    if let Some(&schedule_tab) = tab_content_ids.get(3) {
        println!("\n[Composer] Building Schedule tab...");
        build_schedule_tab(&mut ws, schedule_tab);
    }

    // ================================================================
    // FINAL: Query tree and snapshot
    // ================================================================
    println!("\n[Composer] Querying widget tree...");
    if let Some(tree) = query(&mut ws, r#"{"query":"widget_tree"}"#) {
        let count = count_widgets(&tree);
        println!("[Composer] {} widgets in tree", count);
    }

    println!("\n[Composer] Taking blueprint snapshot...");
    send(
        &mut ws,
        r#"{"Snapshot":{"name":"dashboard_v1","format":"compact"}}"#,
    );
    std::thread::sleep(Duration::from_millis(500));

    println!("[Composer] Done. Check the wireframe window.");
}

// ====================================================================
// SIDEBAR
// ====================================================================

fn build_sidebar(ws: &mut WsSocket, parent_id: u64) {
    // Service selector
    add_widget(
        ws,
        parent_id,
        "SectionHeader",
        r#"{"text":"Services","secondary":"3 active"}"#,
        None,
    );

    add_widget(
        ws,
        parent_id,
        "ComboBox",
        r#"{"options":["api-gateway","auth-service","data-pipeline","cache-layer","worker-pool"],"allow_empty":true}"#,
        Some("Select a service to configure."),
    );

    add_widget(ws, parent_id, "FixedSpacer", r#"{"height":8.0}"#, None);
    add_widget(ws, parent_id, "Divider", r#"{}"#, None);
    add_widget(ws, parent_id, "FixedSpacer", r#"{"height":8.0}"#, None);

    // Quick status
    add_widget(ws, parent_id, "SectionHeader", r#"{"text":"Health"}"#, None);

    // CPU gauge
    add_labeled_field(
        ws,
        parent_id,
        "CPU Usage",
        "LinearGauge",
        r#"{"min":0,"max":100,"value":67,"label":"%"}"#,
        "Current CPU utilization.",
    );

    // Memory gauge
    add_labeled_field(
        ws,
        parent_id,
        "Memory",
        "LinearGauge",
        r#"{"min":0,"max":16384,"value":11200,"label":"MB"}"#,
        "Memory consumption in MB.",
    );

    // Request rate sparkline
    add_labeled_field(
        ws,
        parent_id,
        "Request Rate (5m)",
        "Sparkline",
        r#"{"data":[120,135,142,128,156,178,165,190,210,198,225,240,235,250,268]}"#,
        "Requests per second over last 5 minutes.",
    );

    add_widget(ws, parent_id, "FixedSpacer", r#"{"height":8.0}"#, None);
    add_widget(ws, parent_id, "Divider", r#"{}"#, None);
    add_widget(ws, parent_id, "FixedSpacer", r#"{"height":8.0}"#, None);

    // Quick actions
    add_widget(
        ws,
        parent_id,
        "SectionHeader",
        r#"{"text":"Actions"}"#,
        None,
    );

    let btn_row = add_widget(
        ws,
        parent_id,
        "Flex",
        r#"{"direction":"column","spacing":4.0}"#,
        None,
    );
    add_widget(
        ws,
        btn_row,
        "Button",
        r#"{"text":"Restart Service"}"#,
        Some("Restart the selected service."),
    );
    add_widget(
        ws,
        btn_row,
        "Button",
        r#"{"text":"View Logs"}"#,
        Some("Open log viewer for selected service."),
    );
    add_widget(
        ws,
        btn_row,
        "Button",
        r#"{"text":"Scale Up"}"#,
        Some("Add an instance to the service pool."),
    );
}

// ====================================================================
// TAB 1: CONFIGURATION
// ====================================================================

fn build_configuration_tab(ws: &mut WsSocket, parent_id: u64) {
    // --- Service Identity ---
    let identity = create_form_section(ws, parent_id, "Service Identity");

    add_labeled_field(
        ws,
        identity,
        "Service name",
        "TextField",
        r#"{"placeholder":"e.g. api-gateway"}"#,
        "Unique service identifier.",
    );

    let row1 = add_widget(
        ws,
        identity,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        row1,
        "Environment",
        "ComboBox",
        r#"{"options":["Development","Staging","Production","Canary"]}"#,
        "Target deployment environment.",
    );
    add_labeled_field_row(
        ws,
        row1,
        "Region",
        "ComboBox",
        r#"{"options":["us-east-1","us-west-2","eu-west-1","ap-southeast-1","eu-central-1"]}"#,
        "AWS region for deployment.",
    );

    add_labeled_field(
        ws,
        identity,
        "Description",
        "TextArea",
        r#"{}"#,
        "Service description and purpose documentation.",
    );

    // --- Resource Limits ---
    let resources = create_form_section(ws, parent_id, "Resource Limits");

    let res_row1 = add_widget(
        ws,
        resources,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row_with_grow(
        ws,
        res_row1,
        "CPU Cores",
        "SpinBox",
        r#"{"min":1,"max":64,"step":1,"value":4}"#,
        "Number of CPU cores allocated.",
        0.0,
    );
    add_labeled_field_row_with_grow(
        ws,
        res_row1,
        "Memory (GB)",
        "SpinBox",
        r#"{"min":1,"max":512,"step":1,"value":8}"#,
        "Memory allocation in gigabytes.",
        0.0,
    );
    add_labeled_field_row_with_grow(
        ws,
        res_row1,
        "Replicas",
        "SpinBox",
        r#"{"min":1,"max":100,"step":1,"value":3}"#,
        "Number of service replicas.",
        0.0,
    );

    let res_row2 = add_widget(
        ws,
        resources,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        res_row2,
        "CPU Threshold",
        "Slider",
        r#"{"min":10,"max":95,"value":75,"show_value":true}"#,
        "Auto-scale CPU threshold percentage.",
    );
    add_labeled_field_row(
        ws,
        res_row2,
        "Memory Threshold",
        "Slider",
        r#"{"min":10,"max":95,"value":80,"show_value":true}"#,
        "Auto-scale memory threshold percentage.",
    );

    // --- Network & Security ---
    let network = create_form_section(ws, parent_id, "Network & Security");

    let net_row1 = add_widget(
        ws,
        network,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row_with_grow(
        ws,
        net_row1,
        "Port",
        "SpinBox",
        r#"{"min":1,"max":65535,"step":1,"value":8080}"#,
        "Service listen port.",
        0.0,
    );
    add_labeled_field_row_with_grow(
        ws,
        net_row1,
        "Protocol",
        "SegmentedControl",
        r#"{"options":["HTTP","gRPC","WebSocket","TCP"],"selected":0}"#,
        "Network protocol.",
        0.0,
    );

    add_labeled_field(
        ws,
        network,
        "Allowed Origins",
        "TextField",
        r#"{"placeholder":"*.example.com, api.partner.io"}"#,
        "CORS allowed origins (comma-separated).",
    );

    let sec_flags = add_widget(
        ws,
        network,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        None,
    );
    add_widget(
        ws,
        sec_flags,
        "Checkbox",
        r#"{"label":"Enable TLS"}"#,
        Some("Terminate TLS at the service."),
    );
    add_widget(
        ws,
        sec_flags,
        "Checkbox",
        r#"{"label":"Mutual TLS"}"#,
        Some("Require client certificates."),
    );
    add_widget(
        ws,
        sec_flags,
        "Checkbox",
        r#"{"label":"Rate Limiting"}"#,
        Some("Enable request rate limiting."),
    );

    let rate_row = add_widget(
        ws,
        network,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row_with_grow(
        ws,
        rate_row,
        "Rate Limit (req/s)",
        "SpinBox",
        r#"{"min":10,"max":100000,"step":100,"value":5000}"#,
        "Maximum requests per second.",
        0.0,
    );
    add_labeled_field_row_with_grow(
        ws,
        rate_row,
        "Burst Size",
        "SpinBox",
        r#"{"min":10,"max":10000,"step":50,"value":500}"#,
        "Burst allowance above rate limit.",
        0.0,
    );

    // --- Logging & Observability ---
    let logging = create_form_section(ws, parent_id, "Logging & Observability");

    let log_row = add_widget(
        ws,
        logging,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        log_row,
        "Log Level",
        "ComboBox",
        r#"{"options":["Trace","Debug","Info","Warn","Error","Fatal"]}"#,
        "Minimum log level to emit.",
    );
    add_labeled_field_row_with_grow(
        ws,
        log_row,
        "Log Format",
        "SegmentedControl",
        r#"{"options":["JSON","Text","Compact"],"selected":0}"#,
        "Log output format.",
        0.0,
    );

    let obs_flags = add_widget(
        ws,
        logging,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        None,
    );
    add_widget(
        ws,
        obs_flags,
        "Switch",
        r#"{"label":"OpenTelemetry Tracing"}"#,
        Some("Enable distributed tracing."),
    );
    add_widget(
        ws,
        obs_flags,
        "Switch",
        r#"{"label":"Prometheus Metrics"}"#,
        Some("Expose /metrics endpoint."),
    );

    let retention_row = add_widget(
        ws,
        logging,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        retention_row,
        "Log Retention (days)",
        "RangeSlider",
        r#"{"min":1,"max":90,"low":7,"high":30,"label":"days"}"#,
        "Minimum and maximum log retention period.",
    );
    add_labeled_field_row(
        ws,
        retention_row,
        "Sample Rate",
        "Slider",
        r#"{"min":0.01,"max":1.0,"value":0.1,"show_value":true}"#,
        "Trace sampling rate (0.01 = 1%).",
    );
}

// ====================================================================
// TAB 2: MONITORING
// ====================================================================

fn build_monitoring_tab(ws: &mut WsSocket, parent_id: u64) {
    // --- Service Health ---
    let health = create_form_section(ws, parent_id, "Service Health");

    let gauge_row = add_widget(
        ws,
        health,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        gauge_row,
        "CPU",
        "Gauge",
        r#"{"min":0,"max":100,"value":67,"label":"%"}"#,
        "Current CPU usage.",
    );
    add_labeled_field_row(
        ws,
        gauge_row,
        "Memory",
        "Gauge",
        r#"{"min":0,"max":100,"value":72,"label":"%"}"#,
        "Current memory usage.",
    );
    add_labeled_field_row(
        ws,
        gauge_row,
        "Disk I/O",
        "Gauge",
        r#"{"min":0,"max":100,"value":34,"label":"%"}"#,
        "Disk I/O utilization.",
    );
    add_labeled_field_row(
        ws,
        gauge_row,
        "Network",
        "Gauge",
        r#"{"min":0,"max":1000,"value":456,"label":"Mbps"}"#,
        "Network throughput.",
    );

    // --- Linear Gauges ---
    let linear = create_form_section(ws, parent_id, "Resource Consumption");

    add_labeled_field(
        ws,
        linear,
        "Heap Used / Allocated",
        "LinearGauge",
        r#"{"min":0,"max":8192,"value":5800,"label":"MB"}"#,
        "JVM heap memory usage.",
    );
    add_labeled_field(
        ws,
        linear,
        "Connection Pool",
        "LinearGauge",
        r#"{"min":0,"max":200,"value":142,"label":"active"}"#,
        "Database connection pool usage.",
    );
    add_labeled_field(
        ws,
        linear,
        "Thread Pool",
        "LinearGauge",
        r#"{"min":0,"max":500,"value":89,"label":"threads"}"#,
        "Worker thread pool usage.",
    );

    // --- Sparklines ---
    let trends = create_form_section(ws, parent_id, "Traffic Trends (15m)");

    add_labeled_field(
        ws,
        trends,
        "Requests/sec",
        "Sparkline",
        r#"{"data":[120,135,142,128,156,178,165,190,210,198,225,240,235,250,268,272,260,245,280,295]}"#,
        "Request rate over 15 minutes.",
    );
    add_labeled_field(
        ws,
        trends,
        "Error Rate",
        "Sparkline",
        r#"{"data":[2,1,3,2,1,4,8,12,6,3,2,1,2,1,3,2,1,1,2,1]}"#,
        "Errors per second over 15 minutes.",
    );
    add_labeled_field(
        ws,
        trends,
        "Latency p99 (ms)",
        "Sparkline",
        r#"{"data":[45,48,52,47,55,62,58,70,65,60,55,50,48,52,56,54,51,49,53,50]}"#,
        "99th percentile latency.",
    );

    // --- Progress indicators ---
    let progress = create_form_section(ws, parent_id, "Background Tasks");

    add_labeled_field(
        ws,
        progress,
        "Cache Warm-up",
        "ProgressBar",
        r#"{"value":0.78}"#,
        "Cache pre-loading progress.",
    );
    add_labeled_field(
        ws,
        progress,
        "Data Migration",
        "ProgressBar",
        r#"{"value":0.45}"#,
        "Schema migration progress.",
    );

    add_widget(
        ws,
        progress,
        "BusyIndicator",
        r#"{"label":"Reindexing search corpus..."}"#,
        Some("Background reindexing in progress."),
    );
}

// ====================================================================
// TAB 3: DEPLOYMENT
// ====================================================================

fn build_deployment_tab(ws: &mut WsSocket, parent_id: u64) {
    // --- Deploy Configuration ---
    let deploy_cfg = create_form_section(ws, parent_id, "Deploy Configuration");

    let deploy_row1 = add_widget(
        ws,
        deploy_cfg,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        deploy_row1,
        "Branch",
        "ComboBox",
        r#"{"options":["main","develop","release/2.4","hotfix/auth-bypass","feature/new-api"]}"#,
        "Git branch to deploy.",
    );
    add_labeled_field_row_with_grow(
        ws,
        deploy_row1,
        "Strategy",
        "SegmentedControl",
        r#"{"options":["Rolling","Blue-Green","Canary"],"selected":0}"#,
        "Deployment strategy.",
        0.0,
    );

    let deploy_row2 = add_widget(
        ws,
        deploy_cfg,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        deploy_row2,
        "Canary Weight",
        "Slider",
        r#"{"min":1,"max":50,"value":10,"show_value":true}"#,
        "Percentage of traffic routed to canary.",
    );
    add_labeled_field_row_with_grow(
        ws,
        deploy_row2,
        "Rollout Timeout (min)",
        "SpinBox",
        r#"{"min":1,"max":120,"step":5,"value":15}"#,
        "Maximum time for rollout before auto-rollback.",
        0.0,
    );

    let deploy_flags = add_widget(
        ws,
        deploy_cfg,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        None,
    );
    add_widget(
        ws,
        deploy_flags,
        "Checkbox",
        r#"{"label":"Run migrations"}"#,
        Some("Execute pending database migrations."),
    );
    add_widget(
        ws,
        deploy_flags,
        "Checkbox",
        r#"{"label":"Smoke tests"}"#,
        Some("Run smoke test suite after deploy."),
    );
    add_widget(
        ws,
        deploy_flags,
        "Checkbox",
        r#"{"label":"Auto-rollback"}"#,
        Some("Automatically rollback on health check failure."),
    );

    // --- Current Deployment Status ---
    let status = create_form_section(ws, parent_id, "Current Deployment");

    add_labeled_field(
        ws,
        status,
        "Rollout Progress",
        "ProgressBar",
        r#"{"value":0.65}"#,
        "Current deployment rollout progress.",
    );

    let status_row = add_widget(
        ws,
        status,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        status_row,
        "Healthy Pods",
        "LinearGauge",
        r#"{"min":0,"max":10,"value":7,"label":"/ 10"}"#,
        "Number of healthy pods.",
    );
    add_labeled_field_row(
        ws,
        status_row,
        "Error Rate",
        "Sparkline",
        r#"{"data":[0,0,1,0,0,2,1,0,0,0,1,0,0,0,0]}"#,
        "Error rate during deployment.",
    );

    // --- Deployment Log ---
    let log_section = create_form_section(ws, parent_id, "Deployment Log");

    add_widget(
        ws,
        log_section,
        "TextArea",
        r#"{}"#,
        Some("Live deployment log output."),
    );

    // Action buttons
    add_widget(ws, parent_id, "FixedSpacer", r#"{"height":8.0}"#, None);
    let action_row = add_widget(
        ws,
        parent_id,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_widget(ws, action_row, "FlexSpacer", r#"{}"#, None);
    add_widget(
        ws,
        action_row,
        "Button",
        r#"{"text":"Rollback"}"#,
        Some("Rollback to previous version."),
    );
    add_widget(
        ws,
        action_row,
        "Button",
        r#"{"text":"Deploy"}"#,
        Some("Start deployment."),
    );
}

// ====================================================================
// TAB 4: SCHEDULE
// ====================================================================

fn build_schedule_tab(ws: &mut WsSocket, parent_id: u64) {
    // --- Maintenance Window ---
    let maintenance = create_form_section(ws, parent_id, "Maintenance Window");

    let time_row = add_widget(
        ws,
        maintenance,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row_with_grow(
        ws,
        time_row,
        "Start Time",
        "TimePicker",
        r#"{"hour":2,"minute":0,"show_seconds":false}"#,
        "Maintenance window start (UTC).",
        0.0,
    );
    add_labeled_field_row_with_grow(
        ws,
        time_row,
        "Duration (hours)",
        "SpinBox",
        r#"{"min":1,"max":8,"step":1,"value":2}"#,
        "Maintenance window duration.",
        0.0,
    );
    add_labeled_field_row(
        ws,
        time_row,
        "Repeat",
        "ComboBox",
        r#"{"options":["Once","Daily","Weekly","Monthly"]}"#,
        "Recurrence pattern.",
    );

    let date_row = add_widget(
        ws,
        maintenance,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        date_row,
        "Start Date",
        "DatePickerField",
        r#"{}"#,
        "First maintenance date.",
    );
    add_labeled_field_row(
        ws,
        date_row,
        "End Date",
        "DatePickerField",
        r#"{}"#,
        "Last maintenance date (leave empty for indefinite).",
    );

    let maint_flags = add_widget(
        ws,
        maintenance,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        None,
    );
    add_widget(
        ws,
        maint_flags,
        "Switch",
        r#"{"label":"Drain connections"}"#,
        Some("Gracefully drain before maintenance."),
    );
    add_widget(
        ws,
        maint_flags,
        "Switch",
        r#"{"label":"Notify stakeholders"}"#,
        Some("Send email notifications before window."),
    );

    // --- Scaling Schedule ---
    let scaling = create_form_section(ws, parent_id, "Auto-Scaling Schedule");

    let scale_row = add_widget(
        ws,
        scaling,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        scale_row,
        "Peak Hours",
        "RangeSlider",
        r#"{"min":0,"max":23,"low":8,"high":18,"label":"h"}"#,
        "Expected peak traffic hours (UTC).",
    );
    add_labeled_field_row_with_grow(
        ws,
        scale_row,
        "Peak Replicas",
        "SpinBox",
        r#"{"min":1,"max":50,"step":1,"value":10}"#,
        "Replica count during peak hours.",
        0.0,
    );

    let off_row = add_widget(
        ws,
        scaling,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row_with_grow(
        ws,
        off_row,
        "Off-Peak Replicas",
        "SpinBox",
        r#"{"min":1,"max":50,"step":1,"value":2}"#,
        "Replica count during off-peak.",
        0.0,
    );
    add_labeled_field_row_with_grow(
        ws,
        off_row,
        "Scale-Up Time (sec)",
        "SpinBox",
        r#"{"min":10,"max":600,"step":10,"value":60}"#,
        "Time to provision new replicas.",
        0.0,
    );

    // --- Alerting ---
    let alerts = create_form_section(ws, parent_id, "Alert Configuration");

    add_labeled_field(
        ws,
        alerts,
        "Alert Color",
        "ColorPickerField",
        r#"{}"#,
        "Color for alert badges in dashboard.",
    );

    let alert_row = add_widget(
        ws,
        alerts,
        "Flex",
        r#"{"direction":"row","spacing":8.0}"#,
        None,
    );
    add_labeled_field_row(
        ws,
        alert_row,
        "Error Rate Threshold (%)",
        "Slider",
        r#"{"min":0.1,"max":10.0,"value":2.0,"show_value":true}"#,
        "Alert when error rate exceeds this.",
    );
    add_labeled_field_row_with_grow(
        ws,
        alert_row,
        "Latency Threshold (ms)",
        "SpinBox",
        r#"{"min":10,"max":5000,"step":50,"value":500}"#,
        "Alert when p99 latency exceeds this.",
        0.0,
    );

    let alert_channels = add_widget(
        ws,
        alerts,
        "Flex",
        r#"{"direction":"row","spacing":16.0}"#,
        None,
    );
    add_widget(
        ws,
        alert_channels,
        "Checkbox",
        r#"{"label":"Slack"}"#,
        Some("Send alerts to Slack."),
    );
    add_widget(
        ws,
        alert_channels,
        "Checkbox",
        r#"{"label":"PagerDuty"}"#,
        Some("Route to PagerDuty on-call."),
    );
    add_widget(
        ws,
        alert_channels,
        "Checkbox",
        r#"{"label":"Email"}"#,
        Some("Email alert digest."),
    );
    add_widget(
        ws,
        alert_channels,
        "Checkbox",
        r#"{"label":"Webhook"}"#,
        Some("POST to custom webhook URL."),
    );
}

// ====================================================================
// ASSEMBLY HELPERS
// ====================================================================

fn create_split_layout(
    ws: &mut WsSocket,
    parent_id: u64,
    orientation: &str,
    ratio: f32,
) -> (u64, u64) {
    let action = format!(
        r#"{{"CreateSplitLayout":{{"parent_id":{},"orientation":"{}","ratio":{}}}}}"#,
        parent_id, orientation, ratio
    );
    send(ws, &action);

    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("AssemblyResult") {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                        let ids = parsed
                            .get("kind")
                            .and_then(|k| k.get("AssemblyResult"))
                            .and_then(|ar| ar.get("ids"));
                        let leading = ids
                            .and_then(|i| i.get("leading_id"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        let trailing = ids
                            .and_then(|i| i.get("trailing_id"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        println!("  Split: leading={}, trailing={}", leading, trailing);
                        return (leading, trailing);
                    }
                }
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            _ => break,
        }
    }
    eprintln!("  ! TIMEOUT: CreateSplitLayout");
    (0, 0)
}

fn create_tab_layout(ws: &mut WsSocket, parent_id: u64, tabs: &[&str]) -> Vec<u64> {
    let tabs_json: Vec<String> = tabs.iter().map(|t| format!("\"{}\"", t)).collect();
    let action = format!(
        r#"{{"CreateTabLayout":{{"parent_id":{},"tabs":[{}]}}}}"#,
        parent_id,
        tabs_json.join(",")
    );
    send(ws, &action);

    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("AssemblyResult") {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                        let ids = parsed
                            .get("kind")
                            .and_then(|k| k.get("AssemblyResult"))
                            .and_then(|ar| ar.get("ids"));
                        let content_ids: Vec<u64> = ids
                            .and_then(|i| i.get("content_ids"))
                            .and_then(|v| v.as_array())
                            .map(|arr| arr.iter().filter_map(|id| id.as_u64()).collect())
                            .unwrap_or_default();
                        println!("  Tabs: content_ids={:?}", content_ids);
                        return content_ids;
                    }
                }
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            _ => break,
        }
    }
    eprintln!("  ! TIMEOUT: CreateTabLayout");
    Vec::new()
}

fn create_form_section(ws: &mut WsSocket, parent_id: u64, title: &str) -> u64 {
    let action = format!(
        r#"{{"CreateFormSection":{{"parent_id":{},"title":"{}"}}}}"#,
        parent_id, title
    );
    send(ws, &action);

    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("AssemblyResult") {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                        let ids = parsed
                            .get("kind")
                            .and_then(|k| k.get("AssemblyResult"))
                            .and_then(|ar| ar.get("ids"));
                        let content_id = ids
                            .and_then(|i| i.get("content_id"))
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        println!("  FormSection \"{}\": content_id={}", title, content_id);
                        return content_id;
                    }
                }
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            _ => break,
        }
    }
    eprintln!("  ! TIMEOUT: CreateFormSection \"{}\"", title);
    0
}

// ====================================================================
// BASIC HELPERS (same as compose_settings)
// ====================================================================

fn send(ws: &mut WsSocket, json: &str) {
    ws.send(Message::Text(json.to_string().into()))
        .expect("send failed");
}

fn query(ws: &mut WsSocket, query_json: &str) -> Option<serde_json::Value> {
    let action = format!(r#"{{"Query":{}}}"#, query_json);
    send(ws, &action);
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("QueryResult") {
                    let parsed: serde_json::Value = serde_json::from_str(&text).ok()?;
                    return parsed
                        .get("kind")
                        .and_then(|k| k.get("QueryResult"))
                        .and_then(|qr| qr.get("data"))
                        .cloned();
                }
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            _ => break,
        }
    }
    None
}

fn query_root_id(ws: &mut WsSocket) -> u64 {
    let tree = query(ws, r#"{"query":"visible_widgets"}"#);
    if let Some(serde_json::Value::Array(widgets)) = tree {
        for w in &widgets {
            let wtype = w.get("widget_type").and_then(|v| v.as_str()).unwrap_or("");
            if wtype == "Flex" {
                return w.get("id").and_then(|v| v.as_u64()).unwrap_or(2);
            }
        }
    }
    2
}

fn add_widget(
    ws: &mut WsSocket,
    parent_id: u64,
    widget_type: &str,
    config_json: &str,
    hint: Option<&str>,
) -> u64 {
    let config: serde_json::Value = serde_json::from_str(config_json).unwrap_or_default();
    let hint_json = hint
        .map(|h| format!(r#","hint":"{}""#, h))
        .unwrap_or_default();
    let action = format!(
        r#"{{"AddWidget":{{"parent_id":{},"widget_type":"{}","config":{}{}}} }}"#,
        parent_id,
        widget_type,
        serde_json::to_string(&config).unwrap(),
        hint_json,
    );
    send(ws, &action);
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        match ws.read() {
            Ok(Message::Text(text)) => {
                if text.contains("CompositionResult") {
                    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                        let widget_id = parsed
                            .pointer("/kind/CompositionResult/widget_id")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(0);
                        let success = parsed
                            .pointer("/kind/CompositionResult/success")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        if success {
                            let label = hint.unwrap_or(widget_type);
                            println!("  + [{}] {} — {}", widget_id, widget_type, label);
                        } else {
                            let msg = parsed
                                .pointer("/kind/CompositionResult/message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("unknown error");
                            eprintln!("  ! FAILED: {} — {}", widget_type, msg);
                        }
                        return widget_id;
                    }
                }
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            _ => break,
        }
    }
    eprintln!("  ! TIMEOUT: {} — no response", widget_type);
    0
}

fn add_labeled_field(
    ws: &mut WsSocket,
    parent_id: u64,
    label_text: &str,
    widget_type: &str,
    config_json: &str,
    hint: &str,
) -> u64 {
    let col = add_widget(
        ws,
        parent_id,
        "Flex",
        r#"{"direction":"column","spacing":2.0,"align_items":"stretch"}"#,
        None,
    );
    add_widget(
        ws,
        col,
        "Label",
        &format!(r#"{{"text":"{}"}}"#, label_text),
        None,
    );
    add_widget(ws, col, widget_type, config_json, Some(hint))
}

fn add_labeled_field_row(
    ws: &mut WsSocket,
    parent_id: u64,
    label_text: &str,
    widget_type: &str,
    config_json: &str,
    hint: &str,
) -> u64 {
    add_labeled_field_row_with_grow(
        ws,
        parent_id,
        label_text,
        widget_type,
        config_json,
        hint,
        1.0,
    )
}

fn add_labeled_field_row_with_grow(
    ws: &mut WsSocket,
    parent_id: u64,
    label_text: &str,
    widget_type: &str,
    config_json: &str,
    hint: &str,
    grow: f32,
) -> u64 {
    let col = add_widget(
        ws,
        parent_id,
        "Flex",
        &format!(
            r#"{{"direction":"column","spacing":2.0,"grow":{},"align_items":"stretch"}}"#,
            grow
        ),
        None,
    );
    add_widget(
        ws,
        col,
        "Label",
        &format!(r#"{{"text":"{}"}}"#, label_text),
        None,
    );
    add_widget(ws, col, widget_type, config_json, Some(hint))
}

fn count_widgets(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::Object(obj) => {
            let mut count = if obj.contains_key("id") { 1 } else { 0 };
            for (_, v) in obj {
                count += count_widgets(v);
            }
            count
        }
        serde_json::Value::Array(arr) => arr.iter().map(count_widgets).sum(),
        _ => 0,
    }
}
