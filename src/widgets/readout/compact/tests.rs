use super::*;

#[test]
fn compact_readout_common_control_baseline_is_metric_owned_and_content_stable() {
    use crate::{
        core::{
            app::RetainedSceneTestHarness,
            scene::{SceneNode, TextNode},
            text_engine::TextEngine,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    fn texts(nodes: &[SceneNode]) -> Vec<TextNode> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::Text(text) => vec![text.clone()],
                SceneNode::RetainedFragment(node) => texts(&node.children),
                SceneNode::Clip(node) => texts(&node.children),
                SceneNode::Scroll(node) => texts(&node.children),
                SceneNode::Layer(node) => texts(&node.children),
                _ => Vec::new(),
            })
            .collect()
    }
    for dark in [false, true] {
        for custom in [false, true] {
            let mut theme = if dark { Theme::dark() } else { Theme::light() };
            theme.typography.baseline_offset += 0.75;
            let mut widget = LabelValueReadout::new("Today", "6");
            if custom {
                let mut appearance = widget.inner.appearance(&theme);
                appearance.metrics.label_padding.top = 3.0;
                appearance.metrics.value_padding.bottom = 4.0;
                appearance.metrics.label_font_size = 13.0;
                appearance.metrics.value_font_size = 16.0;
                appearance.metrics.height = None;
                widget.set_appearance(appearance).unwrap();
            }
            let metrics = widget.inner.appearance(&theme).metrics;
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let label_binding = text_font(metrics.label_font_size, metrics.label_weight).unwrap().binding(&text.font_face_catalog().unwrap()).unwrap();
            let value_binding = text_font(metrics.value_font_size, metrics.value_weight).unwrap().binding(&text.font_face_catalog().unwrap()).unwrap();
            let label = text.metrics_bound_text(metrics.label_font_size, &label_binding).unwrap();
            let value = text.metrics_bound_text(metrics.value_font_size, &value_binding).unwrap();
            let mut tree = crate::core::widget_tree::WidgetTree::new();
            if custom {
                let natural = widget
                    .layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::loose(Size::new(400.0, 100.0)), &[])
                    .size;
                let required = label.ascent.max(value.ascent)
                    + label.descent.max(value.descent)
                    + metrics.label_padding.top.max(metrics.value_padding.top)
                    + metrics.label_padding.bottom.max(metrics.value_padding.bottom);
                assert!(natural.height >= required, "natural geometry contains the shared styled metric interval");
            }
            let root = tree.create_root(Box::new(widget), None, 0);
            let mut frames = RetainedSceneTestHarness::new_at_scale(2.0);
            for (width, height) in [(300.0, 24.0), (54.0, 12.0), (400.0, 40.0)] {
                let top = metrics.label_padding.top.max(metrics.value_padding.top);
                let bottom = metrics.label_padding.bottom.max(metrics.value_padding.bottom);
                let expected = top
                    + crate::core::text_engine::compute_control_text_baseline_y(
                        (height - top - bottom).max(0.0),
                        label.ascent.max(value.ascent),
                        label.descent.max(value.descent),
                        theme.typography.baseline_offset,
                    );
                for (caption, count) in [("Today", "6"), ("Completed", "1000"), ("Overdue", "2")] {
                    let widget = tree.node_mut(root).unwrap().widget.as_any_mut().downcast_mut::<LabelValueReadout>().unwrap();
                    widget.set_label(caption);
                    widget.set_value(count);
                    tree.mark_layout_dirty(root);
                    let frame =
                        frames.frame(&mut tree, root, Constraints::tight(Size::new(width, height)), &theme, &mut text, &crate::core::icons::builtin_registry());
                    let nodes = texts(&frame.scene_root);
                    if width > 100.0 {
                        assert_eq!(nodes.len(), 2);
                    }
                    for node in nodes {
                        let weight = if node.font_size == metrics.label_font_size { metrics.label_weight } else { metrics.value_weight };
                        let binding = if weight == metrics.label_weight && node.font_size == metrics.label_font_size { &label_binding } else { &value_binding };
                        let run = text.shape_bound_text(&node.text, node.font_size, binding).unwrap();
                        assert_eq!(node.binding.as_ref(), Some(binding), "the actual registered face reaches paint");
                        let baseline = node.position.y + run.ascent;
                        assert!(baseline.is_finite());
                        assert!((baseline - expected).abs() < 0.001, "{caption}/{count}: {baseline} != {expected}");
                    }
                }
            }
        }
    }
}

#[test]
fn compact_readout_complete_appearance_validation_and_state_geometry() {
    let mut a = default_appearance(&Theme::light(), Severity::Warning);
    a.metrics.label_padding.left = 9.0;
    a.metrics.value_padding.right = 7.0;
    a.metrics.label_font_size = 15.0;
    a.metrics.value_font_size = 16.0;
    a.metrics.label_weight = FontWeight::Bold;
    a.metrics.value_icon_size = Some(14.0);
    a.metrics.label_width = Some(80.0);
    a.metrics.value_width = Some(95.0);
    a.metrics.height = Some(30.0);
    a.metrics.value_alignment = Alignment::End;
    for (index, p) in [&mut a.resting, &mut a.hovered, &mut a.pressed, &mut a.disabled, &mut a.selected]
        .into_iter()
        .enumerate()
    {
        p.radius = index as f32;
        p.label.fill = Color::from_srgb(0.1, 0.2 + index as f32 * 0.1, 0.3, 1.0);
        p.value.fill = Color::from_srgb(0.7, 0.8, 0.9, 1.0);
    }
    a.validate().unwrap();
    let mut widget = LabelValueReadout::new("Latency", "12 ms").try_with_appearance(a.clone()).unwrap();
    assert_eq!(widget.inner.appearance(&Theme::dark()), a, "explicit appearance survives theme changes");
    let original = widget.inner.appearance.clone();
    let mut bad = a.clone();
    bad.disabled.value.fill.a = f32::NAN;
    assert!(widget.set_appearance(bad).is_err());
    assert_eq!(widget.inner.appearance, original);
    let mut bad = a.clone();
    bad.metrics.height = Some(-1.0);
    assert!(widget.set_appearance(bad).is_err());
    let mut bad = a;
    bad.focus.as_mut().unwrap().width = f32::INFINITY;
    assert!(widget.set_appearance(bad).is_err());
    for (enabled, pressed, hovered, selected, expected) in [
        (false, true, true, true, crate::core::appearance::ButtonPaintCase::Disabled),
        (true, true, true, true, crate::core::appearance::ButtonPaintCase::Pressed),
        (true, false, true, true, crate::core::appearance::ButtonPaintCase::Hovered),
        (true, false, false, true, crate::core::appearance::ButtonPaintCase::Selected),
        (true, false, false, false, crate::core::appearance::ButtonPaintCase::Resting),
    ] {
        assert_eq!(component_paint_case(enabled, pressed, hovered, selected), expected);
    }
    let badge = StatusBadge::new("").with_icon(IconId::CHECK);
    assert!(!badge.inner.label_present());
    assert!(badge.inner.value_present());
    for theme in [Theme::light(), Theme::dark()] {
        badge.inner.appearance(&theme).validate().unwrap();
    }
}

#[test]
fn compact_readout_appearance_color_change_keeps_layout_geometry() {
    use crate::{
        core::{layout::Constraints, widget_tree::WidgetTree},
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    let theme = Theme::light();
    let mut tree = WidgetTree::new();
    let mut text = FontManagerTextEngine::new_with_system_ui();
    let mut widget = LabelValueReadout::new("Total", "24");
    let geometry = widget
        .layout(&mut LayoutContext::new(&mut tree, &mut text, &theme), Constraints::loose(Size::new(300.0, 40.0)), &[])
        .size;
    let mut appearance = widget.inner.appearance(&theme);
    appearance.resting.value.content = Color::from_hex(0x194e70);
    widget.set_appearance(appearance.clone()).unwrap();
    assert!(widget.inner.paint_changed);
    assert!(!widget.inner.layout_changed, "colors are Paint dependencies only");
    assert_eq!(widget.inner.allocated, geometry);
    appearance.metrics.value_padding.right += 3.0;
    widget.set_appearance(appearance).unwrap();
    assert!(widget.inner.layout_changed, "actual metrics changes require Layout");
    assert_eq!(widget.inner.allocated, geometry, "only Layout publishes interaction geometry");
}
