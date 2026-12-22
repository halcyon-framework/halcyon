use halcyon::{
    core::{
        animation::Timeline,
        app::{layout_tree, paint_tree},
        event::KeyboardAuthorityMode,
        icon::IconRegistry,
        layout::{Alignment, Constraints},
        layout_transition::InterpolatedVisualRects,
        math::RectF,
        paint::Color,
        rect_authority::LayoutAuthorityGuard,
        scene::{Color as SceneColor, SceneNode},
        theme::Theme,
        widget::Widget,
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{fixed_spacer::FixedSpacer, flex::Flex, flow_grid::FlowGrid},
};

#[test]
fn flow_grid_builders_preserve_background_and_spacing() {
    let background = Color::from_hex(0x224466);
    let replaced_background = Color::from_hex(0x995522);
    let mut tree = WidgetTree::new();
    let theme = Theme::default();
    let mut text_engine = FontManagerTextEngine::new();
    let root = tree.create_root(Box::new(Flex::column().with_align_items(Alignment::Stretch)), None, 0);
    let mut grids = Vec::new();

    // Compare all three chains in one ordinary tree and one Layout pass.
    for order in 0..3 {
        let grid = FlowGrid::new(100.0);
        let original_id = grid.id();
        let grid = match order {
            0 => grid.with_background(background).with_spacing(8.0),
            1 => grid.with_spacing(8.0).with_background(background),
            _ => grid
                .with_spacing(3.0)
                .with_background(replaced_background)
                .with_spacing(12.0)
                .with_background(background)
                .with_spacing(8.0),
        };

        assert_eq!(grid.id(), original_id, "builder chain {order} replaced the public widget identity");

        let node = tree.add_child(root, Box::new(grid), None, 0);
        let children: [_; 3] = std::array::from_fn(|_| tree.add_child(node, Box::new(FixedSpacer::new(100.0, 20.0)), None, 0));
        grids.push((node, children));
    }

    {
        let _authority = LayoutAuthorityGuard::enter();
        layout_tree(&mut tree, root, Constraints::new(250.0, 250.0, 0.0, f32::INFINITY), &theme, &mut text_engine, None);
    }

    // The existing preset grows each row, wraps the third item, and retains both gaps.
    for &(node, children) in &grids {
        let rect = tree.get_rect(node).expect("mounted FlowGrid allocation");
        assert_eq!((rect.width, rect.height), (250.0, 48.0));
        assert_eq!(tree.get_content_size(node).expect("FlowGrid content extent").height, 48.0);
        assert_eq!(tree.get_rect(children[0]), Some(RectF::new(0.0, 0.0, 121.0, 20.0)));
        assert_eq!(tree.get_rect(children[1]), Some(RectF::new(129.0, 0.0, 121.0, 20.0)));
        assert_eq!(tree.get_rect(children[2]), Some(RectF::new(0.0, 28.0, 250.0, 20.0)));
    }

    tree.recompute_dirty_flags();

    let (scene, _) = paint_tree(
        &tree,
        root,
        &theme,
        &mut text_engine,
        &IconRegistry::new(&[]),
        0,
        &Timeline::new(),
        &InterpolatedVisualRects::default(),
        1.0,
        None,
        &mut Vec::new(),
        None,
        None,
        KeyboardAuthorityMode::default(),
    );

    let fills: Vec<_> = scene
        .root
        .iter()
        .filter_map(|node| match node {
            SceneNode::Rect(fill) => Some(fill),
            _ => None,
        })
        .collect();
    let expected_color: SceneColor = background.into();

    // Only the three grids paint; their nonpainting children cannot fake this fill.
    assert_eq!(fills.len(), grids.len());

    for ((node, _), fill) in grids.iter().zip(fills) {
        assert_eq!(fill.rect, tree.get_absolute_paint_rect(*node).expect("current FlowGrid paint allocation"));
        assert_eq!(fill.color, expected_color);
    }
}
