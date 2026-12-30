use super::*;
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        composition::{list_view, mount},
        icon::IconRegistry,
        layout::Padding,
        math::Point,
        scene::{PolylineNode, SceneNode},
        theme::Theme,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{
        flex::Flex,
        linear_gauge::{RangeIndicator, RangeMarkerInk, RangePresentation},
        list_view::{CellPainter, ListView},
        tabular_view::{
            column::ColumnId,
            data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
            row::RowId,
        },
    },
};
use std::{cell::RefCell, rc::Rc};

fn visit(nodes: &[SceneNode], each: &mut impl FnMut(&SceneNode)) {
    for node in nodes {
        each(node);
        match node {
            SceneNode::Clip(node) => visit(&node.children, each),
            SceneNode::Layer(node) => visit(&node.children, each),
            SceneNode::Scroll(node) => visit(&node.children, each),
            SceneNode::RetainedFragment(node) => visit(&node.children, each),
            _ => {}
        }
    }
}

fn lines(nodes: &[SceneNode], width: f32) -> Vec<PolylineNode> {
    let mut result = Vec::new();
    visit(nodes, &mut |node| {
        if let SceneNode::Polyline(node) = node
            && node.width == width
        {
            result.push(node.clone());
        }
    });
    result
}

fn render(widget: impl Widget + 'static, size: Size, theme: &Theme) -> Vec<SceneNode> {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(widget), None, 0);
    RetainedSceneTestHarness::new()
        .frame(&mut tree, root, Constraints::tight(size), theme, &mut FontManagerTextEngine::new(), &IconRegistry::new(&[]))
        .scene_root
}

fn irregular() -> LineSeries {
    LineSeries::new(vec![(1_000_000_000_000.0, 2.0), (1_000_000_000_000.25, 6.0), (1_000_000_000_002.0, 4.0)]).unwrap()
}

#[test]
fn sparkline_sampled_window_precision_validation_and_retained_noop() {
    let series = irregular();
    let style = SeriesStyle {
        domain: Some((1_000_000_000_000.125, 1_000_000_000_001.125)),
        width: 1.3,
        ..Default::default()
    };
    let presentation = LinePresentation::new(series.clone(), style.clone()).unwrap();
    let mut chart = LineChart::new(presentation.clone());
    let identity = chart.id();
    assert!(!chart.set_series(series.clone()).unwrap());
    assert!(!chart.set_style(style.clone()).unwrap());
    assert!(!chart.focusable() && !chart.hit_testable() && !chart.needs_animation());

    let mut invalid = style.clone();
    invalid.width = f32::NAN;
    assert!(chart.set_style(invalid).is_err());
    assert_eq!(chart.presentation(), &presentation);
    assert_eq!(chart.id(), identity);
    for data in [vec![(0.0, 1.0), (0.0, 2.0)], vec![(1.0, 1.0), (0.0, 2.0)], vec![(0.0, f64::INFINITY)]] {
        assert!(LineSeries::new(data).is_err());
    }

    let scene = render(chart, Size::new(201.3, 81.3), &Theme::dark());
    let strokes = lines(&scene, 1.3);
    assert_eq!(strokes.len(), 1);
    let points = &strokes[0].points;
    assert_eq!(points.len(), 3);
    // Both clipped endpoints are interpolated, while the actual irregular knot
    // stays at one eighth of the authored window, not halfway across it.
    assert!((points[0].x - 0.65).abs() < 0.001);
    assert!((points[1].x - 25.65).abs() < 0.001);
    assert!((points[2].x - 200.65).abs() < 0.001);
    assert!((points[1].y - 0.65).abs() < 0.001);
    assert!((points[0].y - 80.65).abs() < 0.001);
    assert!((points[2].y - 40.65).abs() < 0.001);

    for data in [vec![], vec![(1.0, 2.0)], vec![(1.0, 3.0), (2.0, 3.0)]] {
        let line = LinePresentation::new(LineSeries::new(data.clone()).unwrap(), SeriesStyle::default()).unwrap();
        let scene = render(LineChart::new(line), Size::new(100.0, 20.0), &Theme::light());
        let strokes = lines(&scene, 1.0);
        assert_eq!(strokes.len(), usize::from(data.len() >= 2));
        for point in strokes.iter().flat_map(|stroke| &stroke.points) {
            assert_eq!(point.y, 10.0, "a constant series is centered");
        }
    }

    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(LineChart::new(presentation)), None, 0);
    let mut harness = RetainedSceneTestHarness::new();
    let mut text = FontManagerTextEngine::new();
    let icons = IconRegistry::new(&[]);
    harness.frame(&mut tree, root, Constraints::tight(Size::new(200.0, 80.0)), &Theme::dark(), &mut text, &icons);
    let idle = harness.frame(&mut tree, root, Constraints::tight(Size::new(200.0, 80.0)), &Theme::dark(), &mut text, &icons);
    assert!(!idle.visual_changed && !idle.needs_next_frame);
}

struct Source([RowId; 1]);

impl DataSource for Source {
    fn row_ids(&self) -> &[RowId] {
        &self.0
    }
    fn extent(&self) -> Extent {
        Extent::Exact(1)
    }
    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }
    fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
        ValueState::Ready(CellValue::String("actual cell".into()))
    }
    fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
        CellCapabilities {
            visible: true,
            readable: true,
            ..Default::default()
        }
    }
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

struct DisplayCells {
    line:        LinePresentation,
    range:       RangePresentation,
    line_column: ColumnId,
    allocations: Rc<RefCell<Vec<(ColumnId, RectF)>>>,
}

impl CellPainter for DisplayCells {
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        _: RowId,
        column: ColumnId,
        _: ValueState<CellValue>,
        _: Option<&crate::core::text_engine::GlyphRun>,
        _: bool,
        _: f32,
        _: f32,
    ) {
        self.allocations.borrow_mut().push((column, rect));
        if column == self.line_column {
            self.line.paint(cx, rect, 4);
        } else {
            self.range.paint(cx, rect, 4);
        }
    }
}

#[test]
fn sparkline_and_range_indicator_real_cells_share_widget_geometry_both_palettes() {
    let line = LinePresentation::new(
        irregular(),
        SeriesStyle {
            width: 1.3,
            insets: Padding::all(2.0),
            ..Default::default()
        },
    )
    .unwrap();
    let marker_ink = Color::from_hex(0xaa44ee);
    let range = RangePresentation::new((-5.0, 15.0), Some((-2.0, 8.0)), Some(4.0))
        .unwrap()
        .with_marker_ink(RangeMarkerInk::Explicit(marker_ink))
        .unwrap();
    let mut geometries = Vec::new();
    let mut inks = Vec::new();
    for theme in [Theme::dark(), Theme::light()] {
        let mut list = ListView::new(Source([RowId::from_raw(71)]));
        let line_column = list.add_column("History", 210.0);
        let range_column = list.add_column("Range", 210.0);
        let allocations = Rc::new(RefCell::new(Vec::new()));
        list.set_cell_painter(Box::new(DisplayCells {
            line: line.clone(),
            range: range.clone(),
            line_column,
            allocations: allocations.clone(),
        }));
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        mount(&mut tree, root, list_view(list)).unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let mut text = FontManagerTextEngine::new();
        let icons = IconRegistry::new(&[]);
        let frame = harness.frame(&mut tree, root, Constraints::tight(Size::new(440.0, 160.0)), &theme, &mut text, &icons);
        let slots = allocations.borrow();
        let cell = slots
            .iter()
            .find(|(column, _)| *column == line_column)
            .expect("ordinary ListView actually calls the painter")
            .1;
        let range_cell = slots.iter().find(|(column, _)| *column == range_column).unwrap().1;
        let actual = lines(&frame.scene_root, 1.3);
        assert_eq!(actual.len(), 1);
        let standalone = render(LineChart::new(line.clone()), Size::new(cell.width, cell.height), &theme);
        let ordinary = lines(&standalone, 1.3);
        assert_eq!(ordinary.len(), 1);
        let relative: Vec<_> = actual[0].points.iter().map(|point| Point::new(point.x - cell.x, point.y - cell.y)).collect();
        assert_eq!(relative, ordinary[0].points);
        geometries.push(relative);
        inks.push(actual[0].color);

        let mut cell_marks = Vec::new();
        visit(&frame.scene_root, &mut |node| {
            if let SceneNode::Rect(node) = node
                && node.color == marker_ink.into()
            {
                cell_marks.push(node.rect.translate(-range_cell.x, -range_cell.y));
            }
        });
        let standalone = render(RangeIndicator::new(range.clone()), Size::new(range_cell.width, range_cell.height), &theme);
        let mut ordinary_marks = Vec::new();
        visit(&standalone, &mut |node| {
            if let SceneNode::Rect(node) = node
                && node.color == marker_ink.into()
            {
                ordinary_marks.push(node.rect);
            }
        });
        assert_eq!(cell_marks.len(), 1);
        assert_eq!(ordinary_marks.len(), 1);
        for (cell, ordinary) in cell_marks.iter().zip(&ordinary_marks) {
            assert!((cell.x - ordinary.x).abs() < 0.0001, "translation roundoff stays far below a physical pixel");
            assert_eq!((cell.y, cell.width, cell.height), (ordinary.y, ordinary.width, ordinary.height));
        }
        assert_eq!(cell_marks[0].width, 3.0);
    }
    assert_eq!(geometries[0], geometries[1]);
    assert_ne!(inks[0], inks[1]);

    let narrow = render(LineChart::new(line.clone()), Size::new(64.0, 24.0), &Theme::dark());
    let wide = render(LineChart::new(line), Size::new(1400.0, 24.0), &Theme::dark());
    assert_eq!(lines(&narrow, 1.3)[0].points.len(), lines(&wide, 1.3)[0].points.len());
}

struct Boundary {
    id:    WidgetInternalId,
    line:  LinePresentation,
    range: RangePresentation,
}

impl WidgetDowncast for Boundary {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for Boundary {
    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn layout(&mut self, _: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(constraints.constrain(Size::new(240.0, 100.0)))
    }
    fn paint(&self, cx: &mut PaintContext, _: RectF, _: &[NodeId]) {
        self.line.paint(cx, RectF::new(17.0, 9.0, f32::MAX * 0.5, 65.0), u32::MAX);
        self.range.paint(cx, RectF::new(17.0, 77.0, f32::MAX * 0.5, 10.0), u32::MAX);
    }
}

#[test]
fn sparkline_range_indicator_public_paint_bounds_extremes_and_layers() {
    let line = LinePresentation::new(
        LineSeries::new(vec![(-f64::MAX, -f64::MAX), (0.0, 0.0), (f64::MAX, f64::MAX)]).unwrap(),
        SeriesStyle {
            vertical_extent: Some((-f64::MAX, f64::MAX)),
            grid: Some((4, 4)),
            references: vec![SeriesReference {
                value: 0.0,
                width: f32::MAX,
                ink:   SeriesInk::Warning,
                dash:  Some((4.0, 4.0)),
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let range = RangePresentation::new((-f64::MAX, f64::MAX), Some((-1.7e308, 1.7e308)), Some(1.7e308)).unwrap();
    let scene = render(
        Boundary {
            id: WidgetInternalId::new(),
            line,
            range,
        },
        Size::new(240.0, 100.0),
        &Theme::dark(),
    );
    let mut decorations = 0;
    visit(&scene, &mut |node| match node {
        SceneNode::Polyline(node) => {
            assert!(node.width.is_finite());
            assert!(node.points.iter().all(|point| point.x.is_finite() && point.y.is_finite()));
        }
        SceneNode::Rect(node) => {
            decorations += 1;
            assert!(
                [node.rect.x, node.rect.y, node.rect.right(), node.rect.bottom()]
                    .into_iter()
                    .all(f32::is_finite)
            );
            assert!(node.rect.width <= 240.0);
        }
        _ => {}
    });
    assert!(decorations > 0 && decorations < 64, "decoration work follows the visible target, not the oversized allocation");

    for domain in [(1.0, 1.0), (2.0, 1.0), (0.0, f64::INFINITY)] {
        assert!(RangePresentation::new(domain, None, None).is_err());
    }
    assert!(RangePresentation::new((0.0, 1.0), Some((0.7, 0.2)), None).is_err());
    let range = RangePresentation::new((0.0, 10.0), Some((11.0, 14.0)), Some(18.0)).unwrap();
    assert_eq!(range.value(), Some(18.0));
    let mut widget = RangeIndicator::new(range.clone());
    assert!(!widget.set_presentation(range));
    assert!(!widget.hit_testable() && !widget.focusable() && !widget.needs_animation());
    for size in [Size::new(0.0, 0.0), Size::new(1.0, 1.0), Size::new(132.0, 10.0)] {
        render(RangeIndicator::new(widget.presentation().clone()), size, &Theme::light());
    }
}

#[test]
fn axis_labels_independent_narrow_resize_and_atomic_replacement() {
    let captions = vec![
        AxisCaption::new(0.0, "Begin"),
        AxisCaption::new(0.17, "First"),
        AxisCaption::new(0.65, "Second"),
        AxisCaption::new(1.0, "End"),
    ];
    let mut axis = AxisLabels::new(captions.clone()).unwrap();
    assert!(!axis.set_captions(captions.clone()).unwrap());
    assert!(axis.set_captions(vec![AxisCaption::new(0.0, "x"), AxisCaption::new(0.0, "y")]).is_err());
    assert_eq!(axis.captions(), captions);
    assert!(!axis.hit_testable() && !axis.focusable() && !axis.needs_animation());
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(axis), None, 0);
    let handle = tree.widget_handle::<AxisLabels>(root).unwrap();
    let identity = tree.widget_id_for_node(root);
    let mut harness = RetainedSceneTestHarness::new();
    for theme in [Theme::dark(), Theme::light()] {
        for width in [400.0, 85.0, 12.0, 400.0] {
            harness.frame(&mut tree, root, Constraints::tight(Size::new(width, 24.0)), &theme, &mut FontManagerTextEngine::new(), &IconRegistry::new(&[]));
            tree.read_widget(&handle, |axis| {
                let bounds: Vec<_> = axis.label_bounds().iter().flatten().copied().collect();
                assert!(bounds.iter().all(|rect| rect.x >= 0.0 && rect.right() <= width));
                assert!(bounds.windows(2).all(|pair| pair[0].right() < pair[1].x));
                if width == 400.0 {
                    assert_eq!(bounds.len(), captions.len(), "actual outer and intermediate allocations: {:?}", axis.label_bounds());
                }
            })
            .unwrap();
            assert_eq!(tree.widget_id_for_node(root), identity);
        }
    }
}
