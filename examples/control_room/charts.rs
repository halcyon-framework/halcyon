//! Application data, caption formatting and composition for the stock displays.

use super::{
    model::{CHANNEL_POINTS, DISPLAY_DOMAINS, Model},
    ui::Ui,
};
use halcyon::{
    core::{layout::Padding, paint::Color, theme::Theme, widget_tree::WidgetHandle},
    widgets::sparkline::{AxisCaption, AxisLabels, LineChart, LinePresentation, LineSeries, SeriesInk, SeriesReference, SeriesStyle},
};

pub(super) const READOUT_WIDTH: f32 = 197.0;
pub(super) const TRAILING_INSET: f32 = 14.0;

const CHANNEL_INKS: [(u32, u32); 4] = [(0xe0a526, 0x986700), (0x7fb0c8, 0x276b88), (0x62b077, 0x28733d), (0xa393c7, 0x72519b)];

pub(super) fn series_color(theme: &Theme, channel: usize) -> Color {
    let (dark, light) = CHANNEL_INKS[channel];
    Color::from_hex(if theme.is_dark() { dark } else { light })
}

pub(super) fn series_ink(channel: usize) -> SeriesInk {
    let (dark, light) = CHANNEL_INKS[channel];
    SeriesInk::Palette {
        dark:  Color::from_hex(dark),
        light: Color::from_hex(light),
    }
}

pub(super) fn presentation(model: &Model, channel: usize, window: f64) -> LinePresentation {
    let point = model.point(CHANNEL_POINTS[channel]).filter(|point| point.available);
    let samples = if point.is_some() { model.telemetry.series[channel].clone() } else { LineSeries::empty() };
    let end = model.telemetry.samples.back().expect("seeded local time").seconds;
    let mut style = SeriesStyle {
        domain: Some((end - window, end)),
        vertical_extent: Some(DISPLAY_DOMAINS[channel]),
        width: 1.3,
        ink: series_ink(channel),
        surface: true,
        grid: Some((4, 4)),
        insets: Padding {
            left:   0.0,
            right:  0.0,
            top:    1.3,
            bottom: 1.3,
        },
        ..SeriesStyle::default()
    };
    if matches!(channel, 0 | 3)
        && let Some(point) = point
    {
        style.references.push(SeriesReference {
            value: point.high,
            width: 1.0,
            ink:   SeriesInk::Warning,
            dash:  Some((4.0, 4.0)),
        });
    }

    LinePresentation::new(samples, style).expect("validated local series and window")
}

pub(super) fn bind(ui: &mut Ui, handle: WidgetHandle<LineChart>, channel: usize, visible: fn(&Model) -> bool) {
    let mut last = None;
    ui.projections.push(Box::new(move |tree, model| {
        if !visible(model) {
            return;
        }

        let point = model.point(CHANNEL_POINTS[channel]).filter(|point| point.available);
        let key = (
            model.telemetry.series[channel].clone(),
            model.telemetry.window_seconds,
            matches!(channel, 0 | 3).then(|| point.map(|point| point.high)).flatten(),
            point.is_some(),
        );
        if last.as_ref() == Some(&key) {
            return;
        }

        let next = presentation(model, channel, model.telemetry.window_seconds);
        tree.update_widget(&handle, |chart, effects| {
            if chart.set_presentation(next) {
                effects.invalidate_paint();
            }
        })
        .expect("retained stock line chart");
        last = Some(key);
    }));
}

pub(super) fn axis_captions(end: f64, window: f64) -> Vec<AxisCaption> {
    let count = if window == 300.0 { 6 } else { 7 };
    (0..count)
        .map(|index| {
            let t = index as f64 / (count - 1) as f64;
            let seconds = (end - window * (1.0 - t)).max(0.0) as u32;
            AxisCaption::new(t, format!("{:02}:{:02}", seconds / 3600, seconds / 60 % 60))
        })
        .collect()
}

pub(super) fn bind_axis(ui: &mut Ui, handle: WidgetHandle<AxisLabels>) {
    let mut last = None;
    ui.projections.push(Box::new(move |tree, model| {
        let end = model.telemetry.samples.back().expect("seeded local time").seconds;
        let key = (end, model.telemetry.window_seconds);
        if last == Some(key) {
            return;
        }

        let captions = axis_captions(key.0, key.1);
        tree.update_widget(&handle, |axis, effects| {
            if axis.set_captions(captions).expect("ordered local timestamps") {
                effects.invalidate_layout();
            }
        })
        .expect("retained stock axis captions");
        last = Some(key);
    }));
}

#[cfg(test)]
mod axis_tests {
    use super::{
        super::{
            commands::Actions,
            model::{Model, Page},
            sheets,
        },
        *,
    };
    use halcyon::{
        core::{
            app::{EngineTicker, layout_tree},
            layout::Constraints,
            math::Size,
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
            .find_map(|(id, node)| node.widget().as_any().is::<AxisLabels>().then_some(id))
            .unwrap();
        let handle = tree.widget_handle::<AxisLabels>(node).unwrap();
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
                        axis.set_captions(axis_captions(46500.0, window)).unwrap();
                        effects.invalidate_layout();
                    })
                    .unwrap();
                    ticker.begin_frame();
                    let _layout = LayoutAuthorityGuard::enter();
                    layout_tree(&mut tree, root, Constraints::tight(size), &theme, &mut text, None);
                    tree.read_widget(&handle, |axis| {
                        assert_eq!(axis.captions().iter().map(|label| label.text.as_str()).collect::<Vec<_>>(), expected);
                        let bounds: Vec<_> = axis.label_bounds().iter().flatten().copied().collect();
                        assert_eq!(bounds.len(), expected.len());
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
