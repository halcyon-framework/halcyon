// Showcase — Indicators tab content.
// Method body moved from examples/showcase.rs:770-1090 (HEAD cb61e7e2).

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext},
        composition::{build, flex, group_box, mount, scroll_area, widget},
        event::{Event, EventPhase, FusedInputEvent},
        layout::{Constraints, FlexParams, LayoutResult},
        math::{Point, RectF, Size},
        paint::{Color, LAYER_CONTENT, RoundedCorners},
        scroll_container::HorizontalScrollLink,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::{NodeId, WidgetHandle},
    },
    model::{
        breadcrumbs::{BreadcrumbsSink, breadcrumbs_sink},
        tab_bar::{TabBarSink, tab_bar_sink},
    },
    prelude::*,
    utils::id::WidgetInternalId,
    widgets::{
        breadcrumbs::{Breadcrumbs, CrumbId},
        divider::Divider,
        flow_grid::FlowGrid,
        gauge::{Gauge, GaugeConfig, GaugeFillStyle, GaugeMode, GaugeTickMarks, GaugeZone},
        linear_gauge::{LinearGauge, LinearGaugeConfig, LinearGaugeOrientation, paint_linear_gauge},
        list_view::{CellPainter, DefaultCellPainter, ListView},
        panel::Panel,
        progress_bar::ProgressBar,
        sparkline::{Sparkline, SparklineConfig},
        tab_bar::{TabBar, TabId},
        tabular_view::{
            Column,
            column::ColumnId,
            data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
            row::RowId,
        },
    },
};
use std::{cell::Cell, collections::VecDeque, rc::Rc, sync::Arc};
use web_time::{Duration, Instant};

use super::*;

pub(super) struct MountedMetricCard {
    pub(super) value_label: WidgetHandle<Label>,
    pub(super) gauge:       WidgetHandle<LinearGauge>,
    pub(super) sparkline:   WidgetHandle<Sparkline>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            app::{AppContext, EngineTicker, ModalStack, ScreenStack, build_scene},
            event::KeyboardAuthorityMode,
            layout::Axis,
            layout_transition::ActiveLayoutTransitions,
            scene::{RadialGaugeNode, SceneGraph, SceneNode},
            scroll_link::ScrollAxis,
            text_engine::TextEngine,
            transition::TransitionLayer,
            widget_tree::{WidgetAccessError, WidgetTree},
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
        widgets::{groupbox::GroupBox, screen_host::ScreenHost, scroll_area::ScrollArea},
    };

    fn scene_facts(nodes: &[SceneNode], gauges: &mut Vec<RadialGaugeNode>, text: &mut Vec<String>) {
        for node in nodes {
            match node {
                SceneNode::RadialGauge(gauge) => gauges.push(gauge.clone()),
                SceneNode::Text(label) => text.push(label.text.clone()),
                SceneNode::RetainedFragment(fragment) => scene_facts(&fragment.children, gauges, text),
                SceneNode::Clip(clip) => scene_facts(&clip.children, gauges, text),
                SceneNode::Scroll(scroll) => scene_facts(&scroll.children, gauges, text),
                SceneNode::Layer(layer) => scene_facts(&layer.children, gauges, text),
                _ => {}
            }
        }
    }

    fn metric_and_status_handles(screen: &ShowcaseScreen) -> impl Iterator<Item = WidgetHandle<dyn Widget>> + '_ {
        screen
            .metric_cards
            .iter()
            .flat_map(|card| [card.value_label.erase(), card.gauge.erase(), card.sparkline.erase()])
            .chain(screen.status_bars.iter().map(WidgetHandle::erase))
    }

    const WIDE_METRIC_VALUES: [f64; 7] = [100.0, 88.8, 98.8, 99.9, -100.0, 1000.0, 488.8];

    fn set_metric_values(screen: &mut ShowcaseScreen, values: [f64; 7]) {
        let metrics = [
            &mut screen.engine.alpha,
            &mut screen.engine.beta,
            &mut screen.engine.gamma,
            &mut screen.engine.delta,
            &mut screen.engine.omega,
            &mut screen.engine.spark_a,
            &mut screen.engine.spark_b,
        ];
        for (metric, value) in metrics.into_iter().zip(values) {
            metric.value = value;
        }
    }

    fn assert_live_metric_value_widths(
        tree: &mut WidgetTree,
        screen: &mut ShowcaseScreen,
        run_widths: [f32; 7],
        frame: impl FnOnce(&mut WidgetTree) -> SceneGraph,
    ) -> [RectF; 7] {
        let mounted: [(NodeId, RectF); 7] = std::array::from_fn(|index| {
            let node = tree.resolve_widget(&screen.metric_cards[index].value_label).unwrap();
            (node, tree.get_absolute_paint_rect(node).unwrap())
        });
        set_metric_values(screen, WIDE_METRIC_VALUES);
        screen.update_values(tree);
        for (node, _) in mounted {
            let entry = tree.node(node).unwrap();
            assert!(entry.dirty_paint);
            assert!(!entry.dirty_layout);
        }

        let updated = frame(tree);
        let mut labels = Vec::new();
        scene_facts(&updated.root, &mut Vec::new(), &mut labels);
        for ((node, rect), (value, run_width)) in mounted.into_iter().zip(WIDE_METRIC_VALUES.into_iter().zip(run_widths)) {
            assert_eq!(tree.get_absolute_paint_rect(node).unwrap(), rect);
            let readout = format!("{value:.1}");
            assert!(labels.contains(&readout), "missing live metric value {readout}");
            assert!(run_width <= rect.width, "metric value {readout} needs {run_width} in an allocation of {}", rect.width);
        }

        mounted.map(|(_, rect)| rect)
    }

    #[test]
    fn scoped_system_gauges_preserve_configuration_and_mounts() {
        let theme = Theme::light();
        let mut app = AppContext::new(theme.clone());
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut screen = ShowcaseScreen::new();
        screen.current_section = Section::Display;
        let content = {
            let mut cx = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            screen.mount(&mut cx, root)
        };
        let handles = screen.gauge_ids.clone();
        assert_eq!(handles.len(), 5);
        let nodes: Vec<_> = handles.iter().map(|h| tree.resolve_widget(h).unwrap()).collect();
        let row1 = tree.parent(nodes[0]).unwrap();
        let row2 = tree.parent(nodes[3]).unwrap();
        assert_eq!(tree.children(row1), nodes[..3]);
        assert_eq!(tree.children(row2), nodes[3..]);
        let column = tree.parent(row1).unwrap();
        assert_eq!(tree.children(column), [row1, row2]);
        let gauges_box = tree.parent(column).unwrap();
        assert!(tree.node(gauges_box).unwrap().widget().as_any().is::<GroupBox>());
        let dashboard = tree.parent(gauges_box).unwrap();
        let scroll = tree.parent(dashboard).unwrap();
        let scroll_node = tree.node(scroll).unwrap();
        let area = scroll_node.widget().as_any().downcast_ref::<ScrollArea>().unwrap();
        assert_eq!(area.supported_scroll_axis(), ScrollAxis::Vertical);
        assert_eq!(area.content(), dashboard);
        assert_eq!(tree.children(scroll), [dashboard]);
        assert_eq!(scroll_node.flex, FlexParams::flexible(1.0));
        assert_eq!(scroll_node.z_order, 0);
        let body_node = tree.node(dashboard).unwrap();
        let body = body_node.widget().as_any().downcast_ref::<Flex>().unwrap();
        assert_eq!(body.axis(), Axis::Vertical);
        assert_eq!(body.spacing(), 4.0);
        assert_eq!(body_node.flex, FlexParams::default());
        assert_eq!(body_node.z_order, 0);
        for (node, z) in [(row1, 0), (row2, 1)] {
            assert_eq!(tree.node(node).unwrap().z_order, z);
            let layout = tree.node(node).unwrap().widget().as_any().downcast_ref::<Flex>().unwrap();
            assert_eq!(layout.spacing(), 8.0);
        }
        assert_eq!(tree.node(column).unwrap().widget().as_any().downcast_ref::<Flex>().unwrap().spacing(), 8.0);
        assert_eq!(nodes.iter().map(|&n| tree.node(n).unwrap().z_order).collect::<Vec<_>>(), [0, 1, 2, 0, 1]);
        for (node, handle) in nodes.iter().zip(&handles) {
            assert_eq!(tree.node(*node).unwrap().flex, FlexParams::flexible(1.0));
            assert!(tree.read_widget(handle, |g| !g.hit_testable() && g.needs_animation()).unwrap());
        }

        assert_eq!(screen.metric_cards.len(), 7);
        assert_eq!(screen.status_bars.len(), 2);
        let first_gauge = tree.resolve_widget(&screen.metric_cards[0].gauge).unwrap();
        let first_card = tree.parent(first_gauge).unwrap();
        let grid = tree.parent(first_card).unwrap();
        let grid_widget = tree.node(grid).unwrap().widget().as_any().downcast_ref::<FlowGrid>().unwrap();
        let card_nodes = tree.children(grid);
        assert_eq!(card_nodes.len(), 7);
        assert_eq!(tree.children(tree.parent(grid).unwrap()), [grid]);
        for (i, (&node, card)) in card_nodes.iter().zip(&screen.metric_cards).enumerate() {
            let value = tree.resolve_widget(&card.value_label).unwrap();
            let gauge = tree.resolve_widget(&card.gauge).unwrap();
            let sparkline = tree.resolve_widget(&card.sparkline).unwrap();
            let header = tree.parent(value).unwrap();
            assert_eq!(tree.children(node), [header, gauge, sparkline]);
            assert_eq!(tree.children(header).len(), 3);
            assert_eq!(tree.children(header)[2], value);
            let card_node = tree.node(node).unwrap();
            assert_eq!(card_node.z_order, i as i16);
            assert_eq!(card_node.flex, grid_widget.item_flex_params());
            for (child, z) in [(header, 0), (gauge, 1), (sparkline, 2)] {
                let entry = tree.node(child).unwrap();
                assert_eq!(entry.z_order, z);
                assert_eq!(entry.flex, FlexParams::default());
            }
            let value_node = tree.node(value).unwrap();
            assert_eq!(value_node.z_order, 2);
            assert_eq!(value_node.flex, FlexParams::flexible(1.0));
        }

        let status_nodes: Vec<_> = screen.status_bars.iter().map(|handle| tree.resolve_widget(handle).unwrap()).collect();
        let status_row = tree.parent(status_nodes[0]).unwrap();
        assert_eq!(tree.children(status_row).len(), 3);
        assert_eq!(tree.children(status_row)[..2], status_nodes);
        assert_eq!(tree.children(tree.parent(status_row).unwrap()), [status_row]);
        for (i, &node) in status_nodes.iter().enumerate() {
            let entry = tree.node(node).unwrap();
            assert_eq!(entry.z_order, i as i16);
            assert_eq!(entry.flex, FlexParams::flexible(1.0));
        }

        let [gauges_group, metrics_group, shapes_group, status_group, _] = <[NodeId; 5]>::try_from(tree.children(dashboard)).unwrap();
        assert_eq!(gauges_group, gauges_box);
        let shapes = tree.children(shapes_group)[0];
        let background = Some(Color::from_srgb(0.0, 0.0, 0.0, 0.015));
        for (z, (group, title, body)) in [
            (gauges_group, "System Gauges", column),
            (metrics_group, "System Metrics", grid),
            (shapes_group, "Shape Primitives", shapes),
            (status_group, "System Status", status_row),
        ]
        .into_iter()
        .enumerate()
        {
            let group_node = tree.node(group).unwrap();
            let widget = group_node.widget().as_any().downcast_ref::<GroupBox>().unwrap();
            assert_eq!(widget.label, title);
            assert_eq!(widget.background, background, "{title} background");
            assert_eq!(widget.content, Some(body));
            assert_eq!(tree.children(group), [body]);
            assert_eq!(group_node.flex, FlexParams::default());
            assert_eq!(group_node.z_order, z as i16);
            let body_node = tree.node(body).unwrap();
            assert_eq!(body_node.flex, FlexParams::default());
            assert_eq!(body_node.z_order, 0);
        }
        assert_eq!(grid_widget.item_flex_params().basis, 180.0);
        for (body, axis, spacing) in [
            (column, Axis::Vertical, 8.0),
            (shapes, Axis::Vertical, 6.0),
            (status_row, Axis::Horizontal, 16.0),
        ] {
            let flex = tree.node(body).unwrap().widget().as_any().downcast_ref::<Flex>().unwrap();
            assert_eq!(flex.axis(), axis);
            assert_eq!(flex.spacing(), spacing);
        }
        let [caption, preview] = <[NodeId; 2]>::try_from(tree.children(shapes)).unwrap();
        assert_eq!(tree.node(caption).unwrap().widget().as_any().downcast_ref::<Label>().unwrap().text, "SPEC-R-003 primitives through PaintSink");
        assert!(tree.node(preview).unwrap().widget().as_any().is::<ShapePrimitivePreview>());

        let projected_handles: Vec<_> = metric_and_status_handles(&screen).collect();
        let projected_nodes: Vec<_> = projected_handles.iter().map(|handle| tree.resolve_widget(handle).unwrap()).collect();
        let seed_values = [
            screen.engine.alpha.value,
            screen.engine.beta.value,
            screen.engine.gamma.value,
            screen.engine.delta.value,
            screen.engine.omega.value,
            screen.engine.spark_a.value,
            screen.engine.spark_b.value,
        ];
        let mut text_engine = FontManagerTextEngine::new_with_system_ui();
        let mut measure = |value: f64| text_engine.shape_styled(&format!("{value:.1}"), None, 11.0).unwrap().width;
        let seed_widths = seed_values.map(&mut measure);
        let run_widths = WIDE_METRIC_VALUES.map(&mut measure);
        // These two runs exceeded the intrinsic seed widths and Label's clip threshold.
        for index in [4, 5] {
            assert!(run_widths[index] > seed_widths[index] + 0.5);
        }

        let icons = halcyon::core::icons::builtin_registry();
        let mut transitions = TransitionLayer::default();
        let mut active = ActiveLayoutTransitions::default();
        let mut ticker = EngineTicker::new(Instant::now());
        let mut frame = |tree: &mut WidgetTree, width| -> SceneGraph {
            ticker.begin_frame();
            build_scene(
                tree,
                root,
                Constraints::tight(Size::new(width, 900.0)),
                &theme,
                &mut text_engine,
                &icons,
                0,
                0.016,
                &mut transitions,
                &mut active,
                None,
                1.0,
                None,
                None,
                false,
                &mut Vec::new(),
                None,
                None,
                KeyboardAuthorityMode::Navigation,
            )
        };
        let initial = frame(&mut tree, 780.0);
        let gauges_box_rect = tree.get_rect(gauges_box).unwrap();
        assert!(gauges_box_rect.width > 0.0 && gauges_box_rect.height > 0.0);
        assert_eq!((gauges_box_rect.x, gauges_box_rect.y), (0.0, 0.0));
        let first_card_rect = tree.get_rect(card_nodes[0]).unwrap();
        let second_card_rect = tree.get_rect(card_nodes[1]).unwrap();
        assert!((second_card_rect.x - first_card_rect.right() - 8.0).abs() < 0.5);

        let mut gauges = Vec::new();
        let mut labels = Vec::new();
        scene_facts(&initial.root, &mut gauges, &mut labels);
        assert_eq!(gauges.len(), 5);
        let geometry: Vec<_> = nodes.iter().map(|&n| tree.get_absolute_paint_rect(n).unwrap()).collect();
        let projected_geometry: Vec<_> = projected_nodes.iter().map(|&node| tree.get_absolute_paint_rect(node).unwrap()).collect();
        for (i, (caption, mode, style, sweep, origin, thickness, major, minor)) in [
            ("CPU", 2, 1, 0.75, 0.0, 0.15, 5, 1),
            ("MEMORY", 2, 3, 0.75, 0.0, 0.15, 5, 1),
            ("DISK I/O", 1, 0, 0.75, 0.0, 0.12, 5, 0),
            ("NETWORK", 2, 0, 1.0, 0.0, 0.15, 5, 1),
            ("GPU", 2, 3, 0.75, 0.5, 0.15, 4, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let g = gauges.iter().find(|g| g.rect == geometry[i]).unwrap();
            assert!(labels.iter().any(|label| label == caption));
            assert_eq!(
                (g.mode, g.fill_style, g.sweep_angle, g.origin_fill, g.thickness, g.major_divisions, g.minor_per_major),
                (mode, style, sweep, origin, thickness, major, minor)
            );
            assert_eq!(g.zone_count, if i == 0 { 4 } else { 0 });
            let color = Color::from_hex([0x3498DB, 0x3498DB, 0x00BCD4, 0xE74C3C, 0x2ECC71][i]);
            assert_eq!(g.fill_color, [color.r, color.g, color.b, color.a]);
            assert!(g.rect.width > 0.0 && g.rect.height > 0.0);
        }
        let cpu = gauges.iter().find(|g| g.rect == geometry[0]).unwrap();
        assert_eq!(cpu.zones.map(|(start, end, _)| (start, end)), [(0.0, 0.3), (0.3, 0.6), (0.6, 0.85), (0.85, 1.0)]);
        let negative = Color::from_hex(0xE74C3C);
        assert_eq!(gauges.iter().find(|g| g.rect == geometry[4]).unwrap().fill_color_negative, [negative.r, negative.g, negative.b, negative.a]);
        let standard_readouts = assert_live_metric_value_widths(&mut tree, &mut screen, run_widths, |tree| frame(tree, 780.0));
        screen.engine.alpha.value = 25.0;
        screen.engine.beta.value = 75.0;
        screen.engine.gamma.value = 40.0;
        screen.engine.delta.value = 90.0;
        screen.engine.omega.value = -50.0;
        screen.engine.spark_a.value = 612.3;
        screen.engine.spark_b.value = 321.7;
        screen.engine.alpha.history = None;
        let cpu_sparkline = tree.resolve_widget(&screen.metric_cards[0].sparkline).unwrap();
        assert!(!tree.node(cpu_sparkline).unwrap().dirty_paint);
        let clamped = status_nodes[1];
        assert_eq!(tree.read_widget(&screen.status_bars[1], ProgressBar::value).unwrap(), 0.0);
        assert!(!tree.node(clamped).unwrap().dirty_paint && !tree.node(clamped).unwrap().dirty_layout);
        screen.update_values(&mut tree);
        for &node in &nodes {
            assert!(tree.node(node).unwrap().dirty_paint);
            assert!(!tree.node(node).unwrap().dirty_layout);
        }
        for &node in &projected_nodes {
            let entry = tree.node(node).unwrap();
            // The second status bar goes from -1 to -0.5. Both clamp to zero
            // (SPEC-HAL-407 INV-407-PROPERTY-EFFECTIVE, INV-407-PROPERTY-QUIET).
            assert_eq!(entry.dirty_paint, node != clamped);
            assert!(!entry.dirty_layout);
        }

        assert_eq!(tree.read_widget(&screen.status_bars[0], ProgressBar::value).unwrap(), 0.75);
        assert_eq!(tree.read_widget(&screen.status_bars[1], ProgressBar::value).unwrap(), 0.0);
        let changed = frame(&mut tree, 780.0);
        let mut gauges = Vec::new();
        let mut labels = Vec::new();
        scene_facts(&changed.root, &mut gauges, &mut labels);
        for (i, fill) in [0.25, 0.75, 0.4, 0.9, 0.25].into_iter().enumerate() {
            assert_eq!(gauges.iter().find(|g| g.rect == geometry[i]).unwrap().fill, fill);
            assert_eq!(tree.get_absolute_paint_rect(nodes[i]).unwrap(), geometry[i]);
            assert_eq!(tree.widget_handle::<Gauge>(nodes[i]).unwrap(), handles[i]);
            let value = [25.0, 75.0, 40.0, 90.0, -50.0][i];
            assert!(labels.contains(&(screen.fmt_val)(value)), "actual configured formatter");
        }
        assert!(labels.iter().any(|label| label == "612.3"));
        assert!(labels.iter().any(|label| label == "321.7"));
        for ((handle, &node), &rect) in projected_handles.iter().zip(&projected_nodes).zip(&projected_geometry) {
            assert_eq!(tree.resolve_widget(handle).unwrap(), node);
            assert_eq!(tree.get_absolute_paint_rect(node).unwrap(), rect);
        }

        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        screen.tab_sink.set(Some(Section::InputsAndControls.tab_id()));
        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
            screen.flush_pending_actions(&mut cx);
        }
        assert_eq!(screen.current_section, Section::InputsAndControls);
        assert!(screen.take_rebuild_flag());
        tree.remove_node(content);
        let left = {
            let mut cx = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            screen.mount(&mut cx, root)
        };
        assert!(screen.gauge_ids.is_empty());
        assert!(handles.iter().all(|h| tree.resolve_widget(h) == Err(WidgetAccessError::RetiredMount)));
        assert!(screen.metric_cards.is_empty());
        assert!(screen.status_bars.is_empty());
        assert!(
            projected_handles
                .iter()
                .all(|handle| tree.resolve_widget(handle) == Err(WidgetAccessError::RetiredMount))
        );
        screen.tab_sink.set(Some(Section::Display.tab_id()));
        {
            let mut cx = ScreenContext::new(&mut app, &mut screens, &mut modals, None);
            screen.flush_pending_actions(&mut cx);
        }
        tree.remove_node(left);
        {
            let mut cx = ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            };
            screen.mount(&mut cx, root);
        }
        assert_eq!(screen.gauge_ids.len(), 5);
        assert!(screen.gauge_ids.iter().zip(&handles).all(|(fresh, old)| fresh != old));
        assert!(handles.iter().all(|h| tree.resolve_widget(h) == Err(WidgetAccessError::RetiredMount)));
        assert_eq!(screen.metric_cards.len(), 7);
        assert_eq!(screen.status_bars.len(), 2);
        assert!(
            metric_and_status_handles(&screen).zip(&projected_handles).all(|(fresh, old)| {
                fresh != *old && tree.resolve_widget(&fresh).is_ok() && tree.resolve_widget(old) == Err(WidgetAccessError::RetiredMount)
            })
        );
        screen.engine.omega.value = 65.0;
        screen.update_values(&mut tree);
        assert_eq!(tree.read_widget(&screen.status_bars[0], ProgressBar::value).unwrap(), 0.75);
        assert_eq!(tree.read_widget(&screen.status_bars[1], ProgressBar::value).unwrap(), 0.65);
        let restored = frame(&mut tree, 780.0);
        let mut gauges = Vec::new();
        let mut labels = Vec::new();
        scene_facts(&restored.root, &mut gauges, &mut labels);
        assert_eq!(gauges.len(), 5);

        set_metric_values(&mut screen, seed_values);
        screen.update_values(&mut tree);
        frame(&mut tree, 430.0);
        let disk_bar = tree.resolve_widget(&screen.status_bars[0]).unwrap();
        let status = tree.parent(disk_bar).unwrap();
        let busy = tree.children(status)[2];
        assert!(tree.get_rect(busy).unwrap().y > tree.get_rect(disk_bar).unwrap().y);
        let narrow_readouts = assert_live_metric_value_widths(&mut tree, &mut screen, run_widths, |tree| frame(tree, 430.0));
        assert_eq!(standard_readouts[2].y, standard_readouts[0].y);
        assert!(narrow_readouts[2].y > narrow_readouts[0].y);
    }
}

struct ShapePrimitivePreview {
    id: WidgetInternalId,
}

impl ShapePrimitivePreview {
    fn new() -> Self {
        Self { id: WidgetInternalId::new() }
    }
}

impl WidgetDowncast for ShapePrimitivePreview {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for ShapePrimitivePreview {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        let width = if constraints.max_width.is_finite() { constraints.max_width } else { 520.0 };
        LayoutResult::fit(Size::new(width.max(constraints.min_width), 148.0))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        cx.scene
            .push_rounded_rect(rect, cx.theme.colors.surfaces.level1, RoundedCorners::uniform(4.0), 1, None);

        let left = rect.x + 18.0;
        let mid_y = rect.y + 58.0;
        let label_y = rect.y + rect.height - 28.0;
        let green = Color::from_hex(0x2ECC71);
        let blue = Color::from_hex(0x3498DB);
        let amber = Color::from_hex(0xE3A322);
        let red = Color::from_hex(0xE74C3C);

        cx.scene.push_circle(Point::new(left + 34.0, mid_y), 24.0, green, 2, None);
        cx.scene.push_ellipse(Point::new(left + 116.0, mid_y), Point::new(36.0, 22.0), blue, 2, None);
        cx.scene
            .push_line(Point::new(left + 184.0, mid_y + 24.0), Point::new(left + 268.0, mid_y - 24.0), 4.0, amber, 2, None);
        cx.scene.push_polyline(
            vec![
                Point::new(left + 322.0, mid_y + 18.0),
                Point::new(left + 352.0, mid_y - 22.0),
                Point::new(left + 386.0, mid_y + 10.0),
                Point::new(left + 428.0, mid_y - 18.0),
                Point::new(left + 468.0, mid_y + 18.0),
            ],
            3.0,
            red,
            2,
            None,
        );

        for (i, label) in ["circle", "ellipse", "line", "polyline"].iter().enumerate() {
            let x = left + [14.0, 91.0, 200.0, 348.0][i];
            let run = cx.text_engine.shape(label, 11.0);
            cx.text_engine
                .draw(&run, x, label_y, cx.theme.colors.typography.secondary, LAYER_CONTENT + 1, cx.scene);
        }
    }

    fn handle_event(&mut self, _cx: &mut EventContext, _event: &Event, _phase: EventPhase) -> bool {
        false
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn debug_type_name(&self) -> &'static str {
        "ShapePrimitivePreview"
    }
}

impl ShowcaseScreen {
    pub(super) fn build_display(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        self.gauge_ids.clear();
        self.metric_cards.clear();
        self.status_bars.clear();
        let body = Flex::column().with_spacing(4.0);
        let (dashboard, ()) =
            mount(cx.tree, parent, scroll_area(flex(body, ()).capture()).with_flex(FlexParams::flexible(1.0))).expect("Showcase Gauges scroll area");

        let dashboard_col = cx.tree.resolve_widget(&dashboard).expect("Showcase Gauges dashboard");
        let group_background = Color::from_srgb(0.0, 0.0, 0.0, 0.015);

        // ─── Section: System Gauges ──────────────────────
        // Demo gauges — all fake data, various styles
        let gauge_specs: &[(&str, &Metric, Color, GaugeFillStyle, GaugeMode, f32, f64)] = &[
            ("CPU", &self.engine.alpha, Color::from_hex(0x3498DB), GaugeFillStyle::ZoneColored, GaugeMode::Fill, 270.0, 0.0),
            ("MEMORY", &self.engine.beta, Color::from_hex(0x3498DB), GaugeFillStyle::IntensityRamp, GaugeMode::Fill, 270.0, 0.0),
            ("DISK I/O", &self.engine.gamma, Color::from_hex(0x00BCD4), GaugeFillStyle::Solid, GaugeMode::Needle, 270.0, 0.0),
            ("NETWORK", &self.engine.delta, Color::from_hex(0xE74C3C), GaugeFillStyle::Solid, GaugeMode::Fill, 360.0, 0.0),
        ];

        let zones = vec![
            GaugeZone {
                start: 0.0,
                end:   30.0,
                color: Color::from_hex(0x3498DB), // blue — idle
            },
            GaugeZone {
                start: 30.0,
                end:   60.0,
                color: Color::from_hex(0x2ECC71), // green — normal
            },
            GaugeZone {
                start: 60.0,
                end:   85.0,
                color: Color::from_hex(0xF39C12), // orange — warning
            },
            GaugeZone {
                start: 85.0,
                end:   100.0,
                color: Color::from_hex(0xE74C3C), // red — critical
            },
        ];

        let make_gauge = |spec: &(&str, &Metric, Color, GaugeFillStyle, GaugeMode, f32, f64)| {
            let &(label, metric, color, fill_style, mode, arc_deg, origin) = spec;
            Gauge::new()
                .with_config(GaugeConfig {
                    min: 0.0,
                    max: 100.0,
                    origin,
                    arc_degrees: arc_deg,
                    zones: if matches!(fill_style, GaugeFillStyle::ZoneColored) { zones.clone() } else { Vec::new() },
                    mode,
                    label: Some(label.to_string()),
                    fill_color: Some(color),
                    fill_style,
                    show_pointer: matches!(mode, GaugeMode::Fill),
                    thickness: if matches!(mode, GaugeMode::Needle) { 0.12 } else { 0.15 },
                    formatter: Some(self.fmt_val.clone()),
                    tick_marks: GaugeTickMarks {
                        major_divisions: 5,
                        minor_per_major: if matches!(mode, GaugeMode::Needle) { 0 } else { 1 },
                        show_labels: true,
                        ..Default::default()
                    },
                    live: true,
                    ..Default::default()
                })
                .with_value(metric.value)
        };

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
        let gauges = mount(
            cx.tree,
            dashboard_col,
            group_box(
                "System Gauges",
                flex(
                    Flex::column().with_spacing(8.0),
                    build(|column| {
                        let mut gauges = column.mount(
                            flex(
                                Flex::row().with_spacing(8.0),
                                build(|row| {
                                    let mut gauges = Vec::with_capacity(3);
                                    for (i, spec) in gauge_specs[..3].iter().enumerate() {
                                        gauges.push(row.mount(widget(make_gauge(spec)).with_flex(FlexParams::flexible(1.0)).with_z_order(i as i16).capture())?);
                                    }
                                    Ok(gauges)
                                }),
                            )
                            .with_z_order(0),
                        )?;
                        let (network, gpu) = column.mount(
                            flex(
                                Flex::row().with_spacing(8.0),
                                (
                                    widget(make_gauge(&gauge_specs[3]))
                                        .with_flex(FlexParams::flexible(1.0))
                                        .with_z_order(0)
                                        .capture(),
                                    widget(gpu_gauge).with_flex(FlexParams::flexible(1.0)).with_z_order(1).capture(),
                                ),
                            )
                            .with_z_order(1),
                        )?;
                        gauges.extend([network, gpu]);
                        Ok(gauges)
                    }),
                ),
            )
            .with_background(group_background),
        )
        .expect("System Gauges composition");
        self.gauge_ids = gauges;

        // ─── Combined row: CPU Cores (left) + Metrics History (right) ───
        // ─── Section: Metrics ──────────────────────
        let metrics_grid = FlowGrid::new(180.0).with_spacing(8.0);
        let metrics_flex = metrics_grid.item_flex_params();
        let metrics_grid = mount(
            cx.tree,
            dashboard_col,
            group_box("System Metrics", widget(metrics_grid).capture())
                .with_background(group_background)
                .with_z_order(1),
        )
        .expect("System Metrics composition");

        let metrics_grid_id = cx.tree.resolve_widget(&metrics_grid).expect("new System Metrics content");

        let metric_specs: &[(&str, &Metric, Color)] = &[
            ("CPU", &self.engine.alpha, Color::from_hex(0x2ECC71)),
            ("Memory", &self.engine.beta, Color::from_hex(0x3498DB)),
            ("Disk I/O", &self.engine.gamma, Color::from_hex(0x00BCD4)),
            ("Network", &self.engine.delta, Color::from_hex(0xF39C12)),
            ("GPU", &self.engine.omega, Color::from_hex(0x1ABC9C)),
            ("Requests/s", &self.engine.spark_a, Color::from_hex(0x9B59B6)),
            ("Latency", &self.engine.spark_b, Color::from_hex(0xE74C3C)),
        ];

        for (i, (name, metric, color)) in metric_specs.iter().enumerate() {
            let gauge = LinearGauge::new(LinearGaugeConfig {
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

            let data: Vec<f64> = metric.history.as_ref().map(|h| h.iter().copied().collect()).unwrap_or_default();
            let sparkline = Sparkline::new()
                .with_config(SparklineConfig {
                    width:  160.0,
                    height: 20.0,
                    color:  Some(*color),
                    fill:   true,
                    live:   true,
                })
                .with_data(data);

            let card = mount(
                cx.tree,
                metrics_grid_id,
                flex(
                    Flex::column().with_spacing(2.0),
                    build(|card| {
                        let ((), (), value_label) = card.mount(flex(
                            Flex::row(),
                            (
                                widget(Label::new(*name).with_size(11.0)),
                                widget(FixedSpacer::horizontal(6.0)).with_z_order(1),
                                widget(Label::new(format!("{:.1}", metric.value)).with_size(11.0))
                                    .with_flex(FlexParams::flexible(1.0))
                                    .with_z_order(2)
                                    .capture(),
                            ),
                        ))?;
                        let gauge = card.mount(widget(gauge).with_z_order(1).capture())?;
                        let sparkline = card.mount(widget(sparkline).with_z_order(2).capture())?;
                        Ok(MountedMetricCard { value_label, gauge, sparkline })
                    }),
                )
                .with_flex(metrics_flex)
                .with_z_order(i as i16),
            )
            .expect("System Metrics card composition");
            self.metric_cards.push(card);
        }

        // ─── Section: Shape Primitives ──────────────────────
        let (shapes, ()) = mount(
            cx.tree,
            dashboard_col,
            group_box("Shape Primitives", flex(Flex::column().with_spacing(6.0), ()).capture())
                .with_background(group_background)
                .with_z_order(2),
        )
        .expect("Shape Primitives composition");

        let shapes_col = cx.tree.resolve_widget(&shapes).expect("new Shape Primitives content");
        cx.tree
            .add_child(shapes_col, Box::new(Label::new("SPEC-R-003 primitives through PaintSink")), None, 0);
        cx.tree.add_child(shapes_col, Box::new(ShapePrimitivePreview::new()), None, 1);

        // ─── Section: System Status ──────────────────────
        let (status, ()) = mount(
            cx.tree,
            dashboard_col,
            group_box("System Status", flex(Flex::row().with_wrap().with_spacing(16.0), ()).capture())
                .with_background(group_background)
                .with_z_order(3),
        )
        .expect("System Status composition");

        let status_row = cx.tree.resolve_widget(&status).expect("new System Status content");

        let disk_usage = ProgressBar::new()
            .with_value((self.engine.beta.value / 100.0) as f32)
            .with_label("Disk Usage")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        let disk_usage = mount(cx.tree, status_row, widget(disk_usage).with_flex(FlexParams::flexible(1.0)).capture()).expect("Disk Usage progress bar");

        let memory_pool = ProgressBar::new()
            .with_value((self.engine.omega.value / 100.0) as f32)
            .with_label("Memory Pool")
            .with_display_style(halcyon::core::paint::TrackDisplayStyle::Pill);
        let memory_pool =
            mount(cx.tree, status_row, widget(memory_pool).with_flex(FlexParams::flexible(1.0)).with_z_order(1).capture()).expect("Memory Pool progress bar");
        self.status_bars.extend([disk_usage, memory_pool]);

        // BusyIndicator — completes locked Display spec
        // (label / progress / busy / gauge / linear gauge / sparkline).
        let bi = halcyon::widgets::busy_indicator::BusyIndicator::new().with_label("Indexing files...");
        cx.tree.add_child(status_row, Box::new(bi), None, 2);

        // Bottom padding
        cx.tree.add_child(dashboard_col, Box::new(FixedSpacer::vertical(4.0)), None, 4);
    }
}
