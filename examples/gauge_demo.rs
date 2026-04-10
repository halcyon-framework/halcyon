// Gauge Demo — Three animated radial arc meters

use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
use halcyon::core::event::FusedInputEvent;
use halcyon::core::paint::Color;
use halcyon::core::widget::Widget;
use halcyon::core::widget_tree::NodeId;
use halcyon::prelude::*;
use halcyon::widgets::gauge::{Gauge, GaugeConfig, GaugeMode, GaugeZone};

fn main() {
    let app = App::new(AppConfig::new("Gauge Demo").with_size(800.0, 600.0));
    app.run(GaugeScreen::new());
}

struct GaugeScreen {
    needs_rebuild: bool,
    built: bool,
    placeholder: Label,
    start_time: std::time::Instant,
    gauge_nodes: [Option<NodeId>; 3],
}

impl GaugeScreen {
    fn new() -> Self {
        Self {
            needs_rebuild: true,
            built: false,
            placeholder: Label::new(""),
            start_time: std::time::Instant::now(),
            gauge_nodes: [None; 3],
        }
    }
}

impl Screen for GaugeScreen {
    fn build<'a>(&'a mut self, cx: &'a mut ScreenFrameContext<'a>) -> &'a mut dyn Widget {
        if self.built {
            return &mut self.placeholder;
        }
        self.built = true;

        let row = Flex::row().with_spacing(24.0);
        let row_id = cx.mount_child(Box::new(row));

        // 1. Traditional 270° gauge with zones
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
                label: Some("RPM".to_string()),
                ..Default::default()
            })
            .with_value(50.0);
        self.gauge_nodes[0] = Some(cx.tree.add_child(row_id, Box::new(g1), None, 0));

        // 2. 180° semicircle needle gauge
        let g2 = Gauge::new()
            .with_config(GaugeConfig {
                min: 0.0,
                max: 100.0,
                origin: 0.0,
                arc_degrees: 180.0,
                mode: GaugeMode::Needle,
                label: Some("TEMP".to_string()),
                ..Default::default()
            })
            .with_value(50.0);
        self.gauge_nodes[1] = Some(cx.tree.add_child(row_id, Box::new(g2), None, 0));

        // 3. 360° progress ring
        let g3 = Gauge::new()
            .with_config(GaugeConfig {
                min: 0.0,
                max: 100.0,
                origin: 0.0,
                arc_degrees: 360.0,
                mode: GaugeMode::Fill,
                thickness: 0.08,
                label: Some("PROGRESS".to_string()),
                ..Default::default()
            })
            .with_value(50.0);
        self.gauge_nodes[2] = Some(cx.tree.add_child(row_id, Box::new(g3), None, 0));

        &mut self.placeholder
    }

    fn handle_input(&mut self, event: &FusedInputEvent, cx: &mut ScreenContext<'_>) -> bool {
        if let FusedInputEvent::Tick { .. } = event {
            let elapsed = self.start_time.elapsed().as_secs_f64();
            let values = [
                50.0 + 45.0 * (elapsed * 0.8).sin(),
                50.0 + 40.0 * (elapsed * 1.3).sin(),
                50.0 + 50.0 * (elapsed * 0.5).sin(),
            ];

            if let Some(tree) = cx.tree.as_mut() {
                for (i, node_id) in self.gauge_nodes.iter().enumerate() {
                    if let Some(nid) = node_id {
                        if let Some(node) = tree.node_mut(*nid) {
                            if let Some(gauge) = node.widget.as_any_mut().downcast_mut::<Gauge>() {
                                gauge.set_value(values[i]);
                            }
                        }
                    }
                }
            }
            return false;
        }
        false
    }

    fn on_enter(&mut self, _cx: &mut ScreenContext<'_>) {}

    fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}
