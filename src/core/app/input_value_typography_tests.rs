use super::*;
use crate::core::layout::EdgeInsets;
use crate::core::scene::{SceneNode, TextNode};
use crate::core::text_engine::compute_control_text_baseline_y;
use crate::runtime::actions::ActionId;
use crate::widgets::{
    button::Button, combo_box::ComboBox, flex::Flex, label::Label, slider::Slider,
    spin_box::SpinBox, text_area::TextArea, text_edit::TextEdit, text_field::TextField,
};

fn texts(nodes: &[SceneNode]) -> Vec<TextNode> {
    nodes
        .iter()
        .flat_map(|node| match node {
            SceneNode::Text(text) => vec![text.clone()],
            SceneNode::RetainedFragment(fragment) => texts(&fragment.children),
            SceneNode::Clip(clip) => texts(&clip.children),
            SceneNode::Scroll(scroll) => texts(&scroll.children),
            _ => Vec::new(),
        })
        .collect()
}

#[test]
fn input_value_typography_preserves_control_geometry_and_editor_alignment() {
    for (dark, scale) in [(false, 1.0), (false, 2.0), (true, 1.0), (true, 2.0)] {
        let theme = if dark { Theme::dark() } else { Theme::light() };
        assert_eq!(theme.typography.font_size, 13.0);
        assert_eq!(theme.typography.input_font_size, 14.0);
        assert_eq!(theme.typography.line_height, 20.0);
        assert_eq!(theme.geometry.text_field.height, 30.0);
        let mut renderer =
            pollster::block_on(WgpuRenderer::new_headless()).expect("real text engine");
        let bounds = RectF::new(0.0, 0.0, 640.0, 720.0);
        let mut compositor = crate::compositor::Compositor::new(bounds);
        let surface = compositor.create_surface(0, bounds, crate::compositor::SceneKey::BASE);
        renderer
            .register_headless_render_target(
                surface,
                ((640.0 * scale) as u32, (720.0 * scale) as u32),
                scale,
            )
            .unwrap();
        let target = renderer.custom_render_target_snapshot(surface).unwrap();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(12.0))
                    .with_spacing(6.0),
            ),
            None,
            0,
        );
        let mut host = TextField::new().with_text("edge-router-07.ops.local");
        host.set_select_all_on_capture(true);
        let host = tree.add_child(root, Box::new(host), None, 0);
        let placeholder = tree.add_child(
            root,
            Box::new(TextField::new().with_placeholder("Target node")),
            None,
            0,
        );
        let password = tree.add_child(
            root,
            Box::new(TextField::new().with_text("secret").with_password(true)),
            None,
            0,
        );
        let spin = tree.add_child(
            root,
            Box::new(SpinBox::new().with_value(9443).with_label("Control port")),
            None,
            0,
        );
        let slider = tree.add_child(
            root,
            Box::new(
                Slider::new(0.0, 100.0)
                    .with_value(42.0)
                    .with_label("Overlay alpha")
                    .with_value_display(),
            ),
            None,
            0,
        );
        let mut choice = ComboBox::simple(vec!["Choice".into()]);
        choice.set_input_text("Choice".into());
        let combo = tree.add_child(root, Box::new(choice), None, 0);
        let mut choice = ComboBox::simple(vec!["Static choice".into()]);
        choice.set_input_text("Static choice".into());
        choice.set_text_input_enabled(false);
        let selection = tree.add_child(root, Box::new(choice), None, 0);
        let area = tree.add_child(
            root,
            Box::new(
                TextArea::new()
                    .with_text("profile = canary\ntimeout_ms = 1200")
                    .with_fixed_height(100.0),
            ),
            None,
            0,
        );
        let edit = tree.add_child(
            root,
            Box::new(TextEdit::with_text("Compatibility editor").with_fixed_height(60.0)),
            None,
            0,
        );
        let label = tree.add_child(root, Box::new(Label::new("Field label")), None, 0);
        let button = tree.add_child(root, Box::new(Button::with_text("Apply")), None, 0);
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut harness = RetainedSceneTestHarness::new();
        let icons = crate::core::icons::builtin_registry();
        let constraints = Constraints::tight(Size::new(640.0, 720.0));
        let frame = harness.frame_with_scene_inputs(
            &mut tree,
            root,
            constraints,
            &theme,
            renderer.text_engine_mut(),
            &icons,
            Some(target),
            Some((&domains, WindowId::PRIMARY)),
            TooltipSceneInput::Explicit(None),
        );
        assert!(frame.scene_built);
        let local = |harness: &RetainedSceneTestHarness, tree: &WidgetTree, node| {
            texts(&harness.local_fragment(tree.node(node).unwrap().id).unwrap())
        };
        for node in [host, placeholder, password, spin, slider, combo, selection] {
            assert_eq!(
                tree.get_rect(node).unwrap().height,
                30.0,
                "same logical field height at {scale}x"
            );
        }
        assert_eq!(tree.get_rect(area).unwrap().height, 100.0);
        assert_eq!(tree.get_rect(edit).unwrap().height, 60.0);
        for (node, value) in [
            (host, "edge-router-07.ops.local"),
            (placeholder, "Target node"),
            (spin, "9443"),
            (slider, "42.0"),
            (combo, "Choice"),
        ] {
            let output = local(&harness, &tree, node);
            let value = output.iter().find(|text| text.text == value).unwrap();
            assert_eq!(value.font_size, 14.0);
            let rect = tree.get_absolute_paint_rect(node).unwrap();
            let metrics = renderer.text_engine_mut().font_metrics(14.0);
            let expected = rect.y
                + compute_control_text_baseline_y(
                    rect.height,
                    metrics.ascent,
                    metrics.descent,
                    theme.typography.baseline_offset,
                )
                - metrics.ascent;
            assert!((value.position.y - expected).abs() < 0.001);
            assert!(value.position.y >= rect.y);
            assert!(value.position.y + metrics.ascent + metrics.descent <= rect.bottom());
        }
        for (node, caption) in [
            (spin, "Control port"),
            (slider, "Overlay alpha"),
            (selection, "Static choice"),
            (label, "Field label"),
            (button, "Apply"),
        ] {
            assert_eq!(
                local(&harness, &tree, node)
                    .iter()
                    .find(|text| text.text == caption)
                    .unwrap()
                    .font_size,
                13.0
            );
        }
        for node in [area, edit] {
            assert!(
                local(&harness, &tree, node)
                    .iter()
                    .all(|text| text.font_size == 14.0)
            );
            assert!(!local(&harness, &tree, node).is_empty());
        }
        let masks = local(&harness, &tree, password);
        assert_eq!(masks.len(), 6);
        assert!(
            masks
                .iter()
                .all(|mask| mask.font_size == 14.0 && mask.text != "secret")
        );
        for pair in masks.windows(2) {
            let advance = (pair[1].position.x - pair[0].position.x) * scale;
            assert!(
                (advance - advance.round()).abs() < 0.001,
                "password slots retain physical phase"
            );
        }
        let peer = harness
            .local_fragment(tree.node(label).unwrap().id)
            .unwrap();
        assert!(router.handle_engine_action(
            &mut tree,
            ActionId::FOCUS_NEXT,
            Some(root),
            domains.primary_state_mut(),
            renderer.text_engine_mut(),
            None
        ));
        assert_eq!(
            domains.primary_state().focus_manager.focused(),
            Some(tree.node(host).unwrap().id)
        );
        assert!(router.handle_engine_action(
            &mut tree,
            ActionId::ENTER_WIDGET,
            Some(root),
            domains.primary_state_mut(),
            renderer.text_engine_mut(),
            None
        ));
        harness.frame_with_scene_inputs(
            &mut tree,
            root,
            constraints,
            &theme,
            renderer.text_engine_mut(),
            &icons,
            Some(target),
            Some((&domains, WindowId::PRIMARY)),
            TooltipSceneInput::Explicit(None),
        );
        let selected = local(&harness, &tree, host);
        let metrics = renderer.text_engine_mut().font_metrics(14.0);
        assert!(
            selected.iter().any(|text| text
                .backgrounds
                .iter()
                .any(|background| background.width > 20.0
                    && (background.height - metrics.ascent - metrics.descent).abs() < 0.001)),
            "selection follows the enlarged cache metrics"
        );
        assert!(
            selected
                .iter()
                .any(
                    |text| text.backgrounds.iter().any(|background| (background.width
                        - theme.typography.caret_thickness)
                        .abs()
                        < 0.001
                        && (background.height - metrics.ascent - metrics.descent).abs() < 0.001)
                ),
            "captured caret shares value metrics"
        );
        assert!(Arc::ptr_eq(
            &peer,
            &harness
                .local_fragment(tree.node(label).unwrap().id)
                .unwrap()
        ));
        println!(
            "INPUT TYPOGRAPHY {} {scale}x: value14, captions13; field30, baseline/placeholder/password/caret/selection and retained peer PASS",
            if dark { "dark" } else { "light" }
        );
    }
}
