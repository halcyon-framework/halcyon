//! Read-only time-aligned application plots, using bounded real sample history.

use halcyon::{
    core::{
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetHandle},
    },
    utils::id::WidgetInternalId,
    widgets::label::{Label, LabelColorRole},
};

use super::model::Sample;

/// Axis captions follow the chart's resolved allocation, not the header's
/// independently sized buttons. Ordinary Labels own the active text runs.
pub(super) struct TimeAxis {
    id:     WidgetInternalId,
    chart:  WidgetHandle<Trend>,
    labels: [Label; 7],
    bounds: [RectF; 7],
    count:  usize,
}

impl TimeAxis {
    pub fn new(chart: WidgetHandle<Trend>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            chart,
            labels: std::array::from_fn(|_| Label::new("").with_size(12.0).with_color_role(LabelColorRole::Secondary)),
            bounds: [RectF::new(0.0, 0.0, 0.0, 0.0); 7],
            count: 7,
        }
    }

    pub fn set_window(&mut self, end: f64, window: f64) -> bool {
        let count = if window == 300.0 { 6 } else { 7 };
        let mut changed = self.count != count;
        self.count = count;
        for (index, label) in self.labels.iter_mut().enumerate() {
            let text = if index < count {
                let seconds = (end - window * (count - 1 - index) as f64 / (count - 1) as f64).max(0.0) as u32;
                format!("{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
            } else {
                String::new()
            };
            if label.text != text {
                label.set_text(text);
                changed = true;
            }
        }
        changed
    }
}

impl WidgetDowncast for TimeAxis {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for TimeAxis {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn hit_testable(&self) -> bool {
        false
    }
    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let size = constraints.constrain(Size::new(652.0, 24.0));
        let chart_node = cx.tree.resolve_widget(&self.chart).expect("current chart identity");
        let chart = cx.tree.get_rect(chart_node).expect("current preceding chart allocation");
        self.bounds.fill(RectF::new(0.0, 0.0, 0.0, 0.0));
        let measured: Vec<_> = self
            .labels
            .iter_mut()
            .take(self.count)
            .map(|label| label.layout(cx, Constraints::new(0.0, size.width, 0.0, size.height), &[]).size)
            .collect();
        let half = measured.iter().map(|size| size.width * 0.5).fold(0.0, f32::max);
        let right = (size.width - half).max(half);
        let start = chart.x.clamp(half, right);
        let end = chart.right().clamp(start, right);
        for (index, measured) in measured.into_iter().enumerate() {
            let center = start + (end - start) * index as f32 / (self.count - 1) as f32;
            self.bounds[index] = RectF::new(center - measured.width * 0.5, (size.height - measured.height) * 0.5, measured.width, measured.height);
        }
        LayoutResult::fit(size)
    }
    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        for (label, bounds) in self.labels.iter().zip(self.bounds).take(self.count) {
            label.paint(cx, RectF::new(rect.x + bounds.x, rect.y + bounds.y, bounds.width, bounds.height), &[]);
        }
    }
}

#[cfg(test)]
mod axis_tests {
    use super::*;
    use crate::{
        commands::Actions,
        model::{Model, Page},
        sheets,
    };
    use halcyon::{
        core::{
            app::{EngineTicker, layout_tree},
            rect_authority::LayoutAuthorityGuard,
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::flex::Flex,
    };
    use std::rc::Rc;

    #[test]
    fn control_room_window_fit_time_axis_has_distinct_minutes_and_equal_spacing() {
        let shared = Model::shared(Page::Console);
        let actions: Actions = Rc::new(|_| {});
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let mut ui = sheets::mount(&mut tree, root, &shared, &actions);
        let snapshot = shared.lock().unwrap().clone();
        ui.project(&mut tree, &snapshot);
        let node = tree
            .iter_nodes()
            .find_map(|(id, node)| node.widget().as_any().is::<TimeAxis>().then_some(id))
            .unwrap();
        let handle = tree.widget_handle::<TimeAxis>(node).unwrap();
        let identity = tree.widget_id_for_node(node);
        let mut text = FontManagerTextEngine::new();
        let mut ticker = EngineTicker::new(web_time::Instant::now());
        for theme in [Theme::dark(), Theme::light()] {
            for size in [Size::new(1440.0, 896.0), Size::new(1920.0, 1016.0), Size::new(3008.0, 1566.0)] {
                for (window, expected) in [
                    (300.0, vec!["12:50", "12:51", "12:52", "12:53", "12:54", "12:55"]),
                    (1800.0, vec!["12:25", "12:30", "12:35", "12:40", "12:45", "12:50", "12:55"]),
                    (7200.0, vec!["10:55", "11:15", "11:35", "11:55", "12:15", "12:35", "12:55"]),
                ] {
                    tree.update_widget(&handle, |axis, effects| {
                        axis.set_window(46500.0, window);
                        effects.invalidate_layout();
                    })
                    .unwrap();
                    ticker.begin_frame();
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(size), &theme, &mut text, None);
                    tree.read_widget(&handle, |axis| {
                        assert_eq!(axis.labels.iter().take(axis.count).map(|label| label.text.as_str()).collect::<Vec<_>>(), expected);
                        let bounds = &axis.bounds[..axis.count];
                        let spacing = bounds[1].center().x - bounds[0].center().x;
                        for pair in bounds.windows(2) {
                            assert!(pair[0].right() < pair[1].x, "actual timestamp ink has a distinct slot");
                            assert!(((pair[1].center().x - pair[0].center().x) - spacing).abs() < 0.002);
                        }
                    })
                    .unwrap();
                    assert_eq!(tree.widget_id_for_node(node), identity);
                }
            }
        }
    }
}

pub(super) fn series_color(theme: &halcyon::core::theme::Theme, channel: usize) -> halcyon::core::paint::Color {
    halcyon::core::paint::Color::from_hex(if theme.is_dark() {
        [0xe0a526, 0x7fb0c8, 0x62b077, 0xa393c7][channel]
    } else {
        [0x986700, 0x276b88, 0x28733d, 0x72519b][channel]
    })
}

pub(super) struct Trend {
    id:            WidgetInternalId,
    pub samples:   Vec<Sample>,
    pub channel:   usize,
    pub window:    f64,
    pub low:       f64,
    pub high:      f64,
    pub threshold: Option<f64>,
}

impl Trend {
    pub fn new(samples: Vec<Sample>, channel: usize, window: f64, low: f64, high: f64, threshold: Option<f64>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            samples,
            channel,
            window,
            low,
            high,
            threshold,
        }
    }
}

impl WidgetDowncast for Trend {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Trend {
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(440.0, 85.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        cx.scene.push_rect(rect, cx.theme.colors.surfaces.content, 0, None);
        for index in 0..=4 {
            let x = rect.x + rect.width * index as f32 / 4.0;
            let y = rect.y + rect.height * index as f32 / 4.0;
            cx.scene
                .push_rect(RectF::new(x, rect.y, 1.0, rect.height), cx.theme.colors.borders.subtle.with_alpha(0.5), 1, None);
            cx.scene
                .push_rect(RectF::new(rect.x, y, rect.width, 1.0), cx.theme.colors.borders.subtle.with_alpha(0.5), 1, None);
        }

        let low = self.samples.iter().map(|sample| sample.values[self.channel]).fold(self.low, f64::min);
        let high = self.samples.iter().map(|sample| sample.values[self.channel]).fold(self.high, f64::max);
        let y = |value: f64| rect.bottom() - 1.3 - (((value - low) / (high - low)).clamp(0.0, 1.0) as f32 * (rect.height - 2.6).max(0.0));
        if let Some(limit) = self.threshold {
            let mut x = rect.x;
            while x < rect.right() {
                cx.scene
                    .push_rect(RectF::new(x, y(limit), 4.0_f32.min(rect.right() - x), 1.0), cx.theme.colors.semantic.warning, 2, None);
                x += 8.0;
            }
        }

        let Some(last) = self.samples.last() else { return };
        let start = last.seconds - self.window;
        let color = series_color(cx.theme, self.channel);
        let mut stroke = Vec::new();
        for pair in self.samples.windows(2).filter(|pair| pair[1].seconds >= start) {
            let x0 = rect.x + (((pair[0].seconds - start) / self.window).clamp(0.0, 1.0) as f32) * rect.width;
            let x1 = rect.x + (((pair[1].seconds - start) / self.window).clamp(0.0, 1.0) as f32) * rect.width;
            let y0 = y(pair[0].values[self.channel]);
            let y1 = y(pair[1].values[self.channel]);
            let steps = ((x1 - x0).abs().max((y1 - y0).abs()).ceil() as usize).max(1);
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                stroke.push(RectF::new(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, 1.3, 1.3));
            }
        }

        cx.scene.push_rect_mesh(&stroke, color, 3);
    }

    fn debug_type_name(&self) -> &'static str {
        "ControlRoomTrend"
    }
}
