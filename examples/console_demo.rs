// Console Widget Demo — scrolling log output
// RFC-HAL-305 Phase 1+2

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::widget::Widget;
use halcyon::prelude::*;
use halcyon::widgets::console::{Console, ConsoleLevel, ConsoleLine, ConsoleSpan, ConsoleStyle};
use halcyon::widgets::scroll_area::ScrollArea;
use std::time::Instant;

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let app = App::new(
        AppConfig::new("Console Demo \u{2014} RFC-HAL-305").with_size(800.0, 600.0),
    );
    app.run(ConsoleDemoScreen::new());
}

struct ConsoleDemoScreen {
    needs_rebuild: bool,
    placeholder: Label,
    console_id: Option<NodeId>,
    last_line: Instant,
    start_time: Instant,
    seed: u64,
}

impl ConsoleDemoScreen {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            needs_rebuild: true,
            placeholder: Label::new(""),
            console_id: None,
            last_line: now,
            start_time: now,
            seed: 0xDEAD_BEEF,
        }
    }

    fn next_rand(&mut self) -> u64 {
        self.seed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.seed
    }
}

impl Screen for ConsoleDemoScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        let console = Console::new().with_capacity(5000);
        let body = console.create_body();

        // Push initial lines
        for i in 0..20 {
            console.push_text(
                &format!("System initialized (step {})", i + 1),
                Some(ConsoleLevel::Info),
            );
        }

        // Wire tree: Console → ScrollArea → ConsoleBody
        let console_node = cx.mount_child(Box::new(console));
        self.console_id = Some(console_node);

        let scroll_area = ScrollArea::new_unwired().with_scrollbars(true);
        let sa_id = cx.tree.add_child(console_node, Box::new(scroll_area), None, 0);

        let body_id = cx.tree.add_child(sa_id, Box::new(body), None, 0);

        // Wire ScrollArea content
        if let Some(node) = cx.tree.node_mut(sa_id) {
            if let Some(sa) = node.widget.as_any_mut().downcast_mut::<ScrollArea>() {
                sa.wire_content(body_id);
            }
        }

        // Tell Console about ScrollArea for auto-scroll
        if let Some(node) = cx.tree.node_mut(console_node) {
            if let Some(c) = node.widget.as_any_mut().downcast_mut::<Console>() {
                c.set_scroll_area(sa_id);
            }
        }

        &mut self.placeholder
    }

    fn update(&mut self, tree: &mut halcyon::core::widget_tree::WidgetTree) {
        // Add a new log line every 200ms
        let now = Instant::now();
        if now.duration_since(self.last_line).as_millis() < 200 {
            return;
        }
        self.last_line = now;

        let r = self.next_rand();
        let level = match r % 10 {
            0..=5 => ConsoleLevel::Info,
            6..=7 => ConsoleLevel::Warn,
            8 => ConsoleLevel::Error,
            _ => ConsoleLevel::Debug,
        };

        let messages = [
            "Connection accepted from 10.0.3.42",
            "Health check passed",
            "Cache miss on key user:1234",
            "Slow query: 2.3s on SELECT",
            "Worker pool resized to 12",
            "TLS handshake completed",
            "Request timeout after 30s",
            "Disk usage: 78%",
            "Config reload: 3 services updated",
            "Rate limit hit: client batch-07",
        ];
        let msg = messages[(r >> 20) as usize % messages.len()];

        // Timestamp from real elapsed time
        let elapsed = now.duration_since(self.start_time);
        let secs = elapsed.as_secs();
        let ts = format!(
            "{:02}:{:02}:{:02}",
            secs / 3600,
            (secs % 3600) / 60,
            secs % 60
        );

        if let Some(console_id) = self.console_id {
            if let Some(node) = tree.node_mut(console_id) {
                if let Some(console) = node.widget.as_any_mut().downcast_mut::<Console>() {
                    console.push_line(ConsoleLine {
                        spans: vec![
                            ConsoleSpan {
                                text: format!("[{}] ", ts),
                                style: ConsoleStyle {
                                    fg: Some(halcyon::core::paint::Color::from_hex(0x888888)),
                                    dim: true,
                                    ..Default::default()
                                },
                            },
                            ConsoleSpan {
                                text: format!("{:5} ", level.tag()),
                                style: ConsoleStyle {
                                    fg: match level {
                                        ConsoleLevel::Warn => {
                                            Some(halcyon::core::paint::Color::from_hex(0xF39C12))
                                        }
                                        ConsoleLevel::Error => {
                                            Some(halcyon::core::paint::Color::from_hex(0xE74C3C))
                                        }
                                        _ => None,
                                    },
                                    bold: matches!(level, ConsoleLevel::Warn | ConsoleLevel::Error),
                                    ..Default::default()
                                },
                            },
                            ConsoleSpan {
                                text: msg.to_string(),
                                style: ConsoleStyle::default(),
                            },
                        ],
                        level: Some(level),
                    });
                }
                node.dirty_flags = halcyon::core::widget_tree::WidgetDirty::PaintOnly;
            }
        }
    }

    fn handle_input(&mut self, _event: &FusedInputEvent, _cx: &mut ScreenContext<'_>) -> bool {
        false
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}
}
