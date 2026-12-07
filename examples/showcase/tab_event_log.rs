// Showcase — Event Log tab content.
//
// EventLog configures pinned severity, Time, Source and Message columns for
// 200 deterministic entries. The standard ListView recipe mounts that view.
// Enter toggles the focused row's detail. MultiExpand lets other details stay open.

use super::ShowcaseScreen;
use halcyon::{
    core::{
        app::ScreenFrameContext,
        composition::{list_view, mount},
        layout::FlexParams,
        widget_tree::NodeId,
    },
    model::tabular::row_expansion::ExpansionPolicy,
    widgets::event_log::{EventLog, EventLogConfig, EventLogEntry, EventLogLevel},
};

// Footer height (matches the standalone demo).
const FOOTER_HEIGHT: f32 = 24.0;

fn generate_entries(count: usize) -> Vec<EventLogEntry> {
    let sources = ["engine", "broker", "ui", "net"];
    let levels = [
        EventLogLevel::Trace,
        EventLogLevel::Debug,
        EventLogLevel::Info,
        EventLogLevel::Warning,
        EventLogLevel::Error,
        EventLogLevel::Critical,
    ];

    let messages: &[&str] = &[
        "Connection established to primary endpoint",
        "Processing batch of 1024 records",
        "Cache miss for key 'session_token_42'",
        "Heartbeat timeout — retrying in 5s",
        "Failed to parse response: unexpected EOF at byte 1337",
        "Fatal: consensus quorum lost, entering degraded mode",
        "Loaded configuration from /etc/halcyon/config.toml",
        "Websocket handshake completed in 12ms",
        "Memory usage at 78% — approaching threshold",
        "Disk write latency spike: 450ms (avg: 2ms)",
        "Authentication succeeded for user admin@example.com",
        "Rate limiter engaged: 1000 req/s exceeded",
        "Snapshot checkpoint written to /data/snapshots/2026-04-16",
        "TLS certificate expires in 14 days",
        "Order matched: BUY 100 @ 42850.00",
        "Market data feed reconnected after 3.2s gap",
        "Schema migration v47 applied successfully",
        "Deadlock detected in pool thread #7 — recovering",
        "Gradient descent converged after 847 iterations",
        "GPU memory allocation failed: 0 bytes free of 8GB",
    ];

    let mut entries = Vec::with_capacity(count);
    // Base timestamp: 2026-04-16 09:30:00.000 UTC in epoch-ms.
    let base_ts: i64 = 1_776_508_200_000;

    for i in 0..count {
        let level = levels[i % levels.len()];
        let source = sources[i % sources.len()];
        let message = messages[i % messages.len()];
        let ts = base_ts + (i as i64 * 150); // 150ms apart

        let detail = format!(
            "Event #{i} — {source}/{level:?}\n\
             Timestamp: {ts} ms (UTC)\n\
             Correlation ID: evt-{i:06}\n\
             Subsystem: {source}\n\
             \n\
             {message}\n\
             \n\
             Upstream status: nominal — no anomalies detected in \
             preceding pipeline stages. All health checks passed \
             within expected thresholds. The monitoring subsystem \
             confirmed zero packet loss across all three redundant \
             network paths. Latency remained below the 99th percentile \
             target of 2.5ms throughout the observation window.\n\
             \n\
             Downstream impact assessment: No cascading effects \
             observed. All dependent services acknowledged the event \
             within their configured timeout windows. The circuit \
             breaker remained in closed state. Message queue depth \
             stayed within normal operating range (12/10000 capacity). \
             Retry budget: 847 of 1000 remaining.\n\
             \n\
             Diagnostic payload: request_id=req-{i:08x} trace_id=\
             trc-{i:012x} span_id=spn-{i:06x} parent_span=none \
             sampling_rate=0.01 flags=0x0042 baggage=region:eu-west-1,\
             dc:fra-2,rack:r14,slot:s07 user_agent=halcyon-engine/\
             0.42.0 protocol=grpc content_length=4096 \
             compression=zstd"
        );
        let entry = EventLogEntry::new(level, ts, source.to_string(), message.to_string()).with_detail(detail);
        entries.push(entry);
    }
    entries
}

impl ShowcaseScreen {
    /// Mount the configured log in the supplied tab content.
    pub(super) fn build_event_log(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        // MultiExpand: several detail panels may be open at once.
        let mut config = EventLogConfig::default();
        config.expansion_policy = ExpansionPolicy::MultiExpand;
        let mut event_log = EventLog::new(config);

        for entry in generate_entries(200) {
            event_log.push(entry);
        }

        event_log.list_view_mut().set_footer_height(FOOTER_HEIGHT);

        mount(
            cx.tree,
            parent,
            list_view(event_log.take_list_view())
                .with_horizontal_scrollbar(true)
                .with_flex(FlexParams::flexible(1.0)),
        )
        .expect("Showcase Event Log list");
    }
}
