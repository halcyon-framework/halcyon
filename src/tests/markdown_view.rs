//! HAL390 integration at the existing retained/native text/Metal owners.
#![cfg(all(target_os = "macos", debug_assertions))]
use super::renderer_z_order::{read_compiled_surface, setup_with_size_and_scale};
use crate::{
    core::{
        app::RetainedSceneTestHarness,
        event::{
            FusedInputEvent, InteractionDomainState, Modifiers, PointerButton, PointerDevice,
            WindowId,
        },
        event_router::EventRouter,
        icon::IconRegistry,
        layout::{Constraints, FlexParams},
        math::{Point, Size},
        scene::{Color, SceneGraph, SceneNode, TextNode},
        text_selection::TextSelectionPolicy,
        theme::Theme,
        widget_tree::{NodeId, WidgetTree},
    },
    platform::font_manager::{FontAsset, FontManager, FontWeight},
    renderer::{DrawPlanBuilder, TextRealizationOutcome, mesh_cache::MeshCache},
    runtime::binding_registry::BindingRegistry,
    widgets::{
        flex::Flex,
        markdown::{MarkdownDocument, MarkdownLimits, MarkdownStyle, MarkdownView},
        scroll_area::ScrollArea,
        text_field::TextField,
    },
};
use std::{collections::HashMap, sync::Arc, time::Instant};

pub(crate) fn fonts() -> Vec<FontAsset> {
    let mut manager = FontManager::new();
    let mut assets = Vec::new();
    for (file, family, weight, italic) in [
        ("Arial.ttf", "Arial", FontWeight::Regular, false),
        ("Arial Bold.ttf", "Arial", FontWeight::Bold, false),
        ("Arial Italic.ttf", "Arial", FontWeight::Regular, true),
        ("Arial Bold Italic.ttf", "Arial", FontWeight::Bold, true),
        ("Courier New.ttf", "Courier New", FontWeight::Regular, false),
        (
            "Courier New Bold.ttf",
            "Courier New",
            FontWeight::Bold,
            false,
        ),
        (
            "Courier New Italic.ttf",
            "Courier New",
            FontWeight::Regular,
            true,
        ),
        (
            "Courier New Bold Italic.ttf",
            "Courier New",
            FontWeight::Bold,
            true,
        ),
        (
            "Arial Unicode.ttf",
            "Arial Unicode MS",
            FontWeight::Regular,
            false,
        ),
    ] {
        let id = manager
            .load_font_file(&format!("/System/Library/Fonts/Supplemental/{file}"))
            .unwrap();
        let face = manager.get_face(id).unwrap();
        let parsed = ttf_parser::Face::parse(&face.data, 0).unwrap();
        let actual_family = parsed
            .names()
            .into_iter()
            .filter(|n| n.name_id == ttf_parser::name_id::FAMILY)
            .find_map(|n| n.to_string())
            .expect("actual Unicode family metadata");
        assert_eq!(
            (
                actual_family.as_str(),
                FontWeight::from_value(parsed.weight().to_number()),
                parsed.is_italic()
            ),
            (family, weight, italic)
        );
        assets.push(FontAsset {
            family_name: actual_family,
            weight: face.weight,
            italic: face.italic,
            data: face.data.clone(),
        });
    }
    assets
}
fn style() -> MarkdownStyle {
    MarkdownStyle::new("Arial", "Courier New")
        .unwrap()
        .with_size(16.0)
        .unwrap()
}
fn document(source: &str) -> Arc<MarkdownDocument> {
    MarkdownDocument::parse(source.into(), MarkdownLimits::default()).unwrap()
}
fn collect<'a>(nodes: &'a [SceneNode], out: &mut Vec<&'a TextNode>) {
    for node in nodes {
        match node {
            SceneNode::Text(t) => out.push(t),
            SceneNode::RetainedFragment(f) => collect(&f.children, out),
            SceneNode::Clip(c) => collect(&c.children, out),
            SceneNode::Scroll(s) => collect(&s.children, out),
            SceneNode::Layer(l) => collect(&l.children, out),
            _ => {}
        }
    }
}
fn assemble(
    source: &str,
    with_input: bool,
) -> (WidgetTree, NodeId, NodeId, NodeId, Option<NodeId>) {
    let mut tree = WidgetTree::new();
    let root = tree.create_root(Box::new(Flex::column()), None, 0);
    let input = with_input.then(|| {
        let node = tree.add_child(root, Box::new(TextField::new()), None, 0);
        tree.set_flex(node, FlexParams::fixed(40.0));
        node
    });
    let scroll = tree.add_child(
        root,
        Box::new(ScrollArea::new_unwired().enable_horizontal_scrollbar(true)),
        None,
        0,
    );
    tree.set_flex(scroll, FlexParams::flexible(1.0));
    let view = tree.add_child(
        scroll,
        Box::new(
            MarkdownView::new(document(source), style())
                .with_selection_policy(TextSelectionPolicy::Enabled),
        ),
        None,
        0,
    );
    tree.node_mut(scroll)
        .unwrap()
        .widget
        .as_any_mut()
        .downcast_mut::<ScrollArea>()
        .unwrap()
        .wire_content(view);
    (tree, root, scroll, view, input)
}
fn scene(frame: &crate::core::app::RetainedSceneTestFrame) -> SceneGraph {
    let mut scene = SceneGraph::new();
    scene.root = frame.scene_root.clone();
    scene.clear_color = Color::TRANSPARENT;
    scene
}
fn root_fragment(frame: &crate::core::app::RetainedSceneTestFrame) -> &Arc<[SceneNode]> {
    match &frame.scene_root[0] {
        SceneNode::RetainedFragment(fragment) => &fragment.children,
        other => panic!(
            "expected original retained root, got {}",
            other.kind() as u8
        ),
    }
}
fn heading_fragment(nodes: &[SceneNode]) -> Option<&Arc<[SceneNode]>> {
    for node in nodes {
        let children = match node {
            SceneNode::RetainedFragment(fragment) => {
                if fragment
                    .children
                    .iter()
                    .any(|n| matches!(n,SceneNode::Text(t) if t.text=="Heading"))
                {
                    return Some(&fragment.children);
                }
                &fragment.children[..]
            }
            SceneNode::Scroll(scroll) => &scroll.children[..],
            SceneNode::Clip(clip) => &clip.children[..],
            SceneNode::Layer(layer) => &layer.children[..],
            _ => continue,
        };
        if let Some(found) = heading_fragment(children) {
            return Some(found);
        }
    }
    None
}
fn evidence(name: &str, pixels: &[u8], width: u32, height: u32) {
    use sha2::{Digest, Sha256};
    let dir = std::path::PathBuf::from("target/evidence/hal390")
        .join(format!("metal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.rgba")), pixels).unwrap();
    let mut ppm = format!("P6\n{width} {height}\n255\n").into_bytes();
    for p in pixels.chunks_exact(4) {
        ppm.extend_from_slice(&p[..3]);
    }
    std::fs::write(dir.join(format!("{name}.ppm")), ppm).unwrap();
    println!(
        "HAL390 {name} physical={width}x{height} RGBA8 SHA256={:x}",
        Sha256::digest(pixels)
    );
}

#[test]
fn markdown_native_retained_styles_and_metal_1x_2x() {
    let source = "# Heading\n\nPlain **bold**, *italic*, ***both***, ~~strike~~ and `inline` 看龍 אבג é.\n\n> Quote\n\n- [x] Native\n- [ ] Passive\n\n```rs\na\tb\n```\n\n| left | center | right |\n| :--- | :---: | ---: |\n| A | 看 | אבג |\n\n![alt](file:inert) [label](javascript:inert)";
    let assets = fonts();
    for scale in [1.0_f32, 2.0] {
        let (mut renderer, compositor, surface) =
            setup_with_size_and_scale(680, 600, scale).expect("HAL390 real Metal required");
        renderer.admit_font_assets(&assets).unwrap();
        renderer.text_engine_mut().set_scale(scale);
        assert_eq!(
            renderer.gpu_resources().adapter.get_info().backend,
            wgpu::Backend::Metal
        );
        let (mut tree, root, _, view, _) = assemble(source, false);
        let mut harness = RetainedSceneTestHarness::new();
        let icons = IconRegistry::new(&[]);
        let theme = Theme::default();
        let c = Constraints::tight(Size::new(680.0, 600.0));
        let frame = harness.frame(
            &mut tree,
            root,
            c,
            &theme,
            renderer.text_engine_mut(),
            &icons,
        );
        assert!(
            tree.node(view)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<MarkdownView>()
                .unwrap()
                .layout_failure()
                .is_none()
        );
        let mut texts = Vec::new();
        collect(&frame.scene_root, &mut texts);
        let bindings: Vec<_> = texts.iter().filter_map(|t| t.binding.as_ref()).collect();
        assert!(bindings.iter().any(|b| b.face().family_name() == "Arial"
            && b.face().weight() == FontWeight::Bold
            && !b.face().italic()));
        assert!(
            bindings
                .iter()
                .any(|b| b.face().family_name() == "Arial" && b.face().italic())
        );
        assert!(
            bindings
                .iter()
                .any(|b| b.face().family_name() == "Courier New")
        );
        assert!(
            bindings
                .iter()
                .any(|b| b.face().family_name() == "Arial Unicode MS")
        );
        assert!(
            !texts
                .iter()
                .any(|t| t.text.contains("**") || t.text.contains("javascript:"))
        );
        let plan = DrawPlanBuilder::new()
            .build_multi(
                &HashMap::from([(surface, scene(&frame))]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                |_| scale,
                0,
            )
            .unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().unwrap();
        assert!(
            compiled
                .text_realization(surface)
                .unwrap()
                .outcome()
                .is_complete()
        );
        let pixels = read_compiled_surface(&renderer, &compiled, surface).unwrap();
        let heading_ink = (0..(36.0 * scale) as usize)
            .flat_map(|y| {
                (0..(160.0 * scale) as usize).map(move |x| (y * (680.0 * scale) as usize + x) * 4)
            })
            .filter(|index| pixels[*index + 3] > 0)
            .count();
        assert!(
            heading_ink > 100,
            "real foreground glyph pixels in a region containing no background decoration"
        );
        let ink = pixels
            .chunks_exact(4)
            .filter(|p| p[3] > 0 && p[..3].iter().any(|v| *v > 100))
            .count();
        assert!(
            ink > 500,
            "actual glyph/geometry output, not compile metadata"
        );
        evidence(
            &format!("markdown-{scale}x"),
            &pixels,
            (680.0 * scale) as u32,
            (600.0 * scale) as u32,
        );
        let again = harness.frame(
            &mut tree,
            root,
            c,
            &theme,
            renderer.text_engine_mut(),
            &icons,
        );
        assert!(
            Arc::ptr_eq(
                heading_fragment(&frame.scene_root).unwrap(),
                heading_fragment(&again.scene_root).unwrap()
            ),
            "unchanged document reuses its exact local scene even while ancestor scrollbar composition changes"
        );
        println!(
            "HAL390 Metal={} DPR={scale} bound_text_nodes={} visible_ink={ink}",
            renderer.gpu_resources().adapter.get_info().name,
            texts.len()
        );
    }
}

#[test]
fn markdown_wide_code_table_scroll_and_resize() {
    let source = format!(
        "Prose wraps at the viewport width and never inherits the wide code extent.\n\n```\n\t{}\n```\n\n| {} | B | C |\n|---|---|---|\n| data | data | data |\n\nend",
        "abcdefghij".repeat(20),
        "LONG".repeat(20)
    );
    let assets = fonts();
    let (mut renderer, compositor, surface) = setup_with_size_and_scale(300, 220, 1.0).unwrap();
    renderer.admit_font_assets(&assets).unwrap();
    let (mut tree, root, scroll, view, _) = assemble(&source, false);
    let mut harness = RetainedSceneTestHarness::new();
    let theme = Theme::default();
    let icons = IconRegistry::new(&[]);
    let frame = harness.frame(
        &mut tree,
        root,
        Constraints::tight(Size::new(300.0, 220.0)),
        &theme,
        renderer.text_engine_mut(),
        &icons,
    );
    let before = tree.get_content_size(view).unwrap();
    assert!(
        before.width > 1500.0 && before.height > 220.0,
        "natural code/table extent must reach scroll owner: {before:?}"
    );
    let mut router = EventRouter::new();
    let mut domains = InteractionDomainState::new();
    let mut bindings = BindingRegistry::new();
    router.route_input_event(
        &mut tree,
        FusedInputEvent::Scroll {
            window_id: WindowId::PRIMARY,
            time: Instant::now(),
            pos: Point::new(120.0, 100.0),
            delta: (-5000.0, -5000.0),
            source: crate::core::event::ScrollSource::Wheel,
        },
        Some(root),
        renderer.text_engine_mut(),
        None,
        &mut domains,
        &mut bindings,
    );
    let scroll_widget = tree
        .node(scroll)
        .unwrap()
        .widget
        .as_any()
        .downcast_ref::<ScrollArea>()
        .unwrap();
    assert!(
        scroll_widget.target_scroll_x() > 1000.0 && scroll_widget.target_scroll_y() > 0.0,
        "both actual scroll axes remain reachable"
    );
    let after = harness.frame(
        &mut tree,
        root,
        Constraints::tight(Size::new(300.0, 220.0)),
        &theme,
        renderer.text_engine_mut(),
        &icons,
    );
    let plan = DrawPlanBuilder::new()
        .build_multi(
            &HashMap::from([(surface, scene(&after))]),
            compositor.snapshot_multi(),
            &mut MeshCache::new(),
            |_| 1.0,
            0,
        )
        .unwrap();
    let compiled = renderer.compile_multi(&plan).unwrap().unwrap();
    assert!(
        compiled
            .text_realization(surface)
            .unwrap()
            .outcome()
            .is_complete()
    );
    assert!(read_compiled_surface(&renderer, &compiled, surface).is_some());
    assert!(!Arc::ptr_eq(root_fragment(&frame), root_fragment(&after)));
    harness.frame(
        &mut tree,
        root,
        Constraints::tight(Size::new(500.0, 220.0)),
        &theme,
        renderer.text_engine_mut(),
        &icons,
    );
    assert!(
        tree.node(view)
            .unwrap()
            .widget
            .as_any()
            .downcast_ref::<MarkdownView>()
            .unwrap()
            .layout_failure()
            .is_none()
    );
}

#[test]
fn markdown_degraded_keeps_same_surface_routed_input() {
    let assets = fonts();
    for scale in [1.0_f32, 2.0] {
        let (mut renderer, compositor, surface) =
            setup_with_size_and_scale(360, 220, scale).unwrap();
        renderer.admit_font_assets(&assets).unwrap();
        renderer.text_engine_mut().set_scale(scale);
        let (mut tree, root, _, _, input) = assemble(
            "# Healthy\n\nUncovered \u{10ffff} and **supported** source.",
            true,
        );
        let input = input.unwrap();
        let mut harness = RetainedSceneTestHarness::new();
        let theme = Theme::default();
        let icons = IconRegistry::new(&[]);
        let c = Constraints::tight(Size::new(360.0, 220.0));
        let first = harness.frame(
            &mut tree,
            root,
            c,
            &theme,
            renderer.text_engine_mut(),
            &icons,
        );
        let point = tree.get_absolute_paint_rect(input).unwrap();
        let mut router = EventRouter::new();
        let mut domains = InteractionDomainState::new();
        let mut bindings = BindingRegistry::new();
        for event in [
            FusedInputEvent::PointerDown {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                pos: Point::new(point.x + 10.0, point.y + point.height * 0.5),
                device: PointerDevice::Mouse,
                button: PointerButton::Primary,
                click_count: 1,
            },
            FusedInputEvent::TextInput {
                window_id: WindowId::PRIMARY,
                time: Instant::now(),
                text: "x".into(),
                modifiers: Modifiers::default(),
            },
        ] {
            router.route_input_event(
                &mut tree,
                event,
                Some(root),
                renderer.text_engine_mut(),
                None,
                &mut domains,
                &mut bindings,
            );
        }
        assert_eq!(
            tree.node(input)
                .unwrap()
                .widget
                .as_any()
                .downcast_ref::<TextField>()
                .unwrap()
                .text(),
            "x"
        );
        let next = harness.frame(
            &mut tree,
            root,
            c,
            &theme,
            renderer.text_engine_mut(),
            &icons,
        );
        assert!(!Arc::ptr_eq(root_fragment(&first), root_fragment(&next)));
        let plan = DrawPlanBuilder::new()
            .build_multi(
                &HashMap::from([(surface, scene(&next))]),
                compositor.snapshot_multi(),
                &mut MeshCache::new(),
                |_| scale,
                0,
            )
            .unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().unwrap();
        let outcome = compiled.text_realization(surface).unwrap().outcome();
        assert!(
            matches!(outcome,TextRealizationOutcome::Degraded {missing_cluster_count,..} if *missing_cluster_count==1)
        );
        assert!(!outcome.is_complete() && outcome.is_renderable());
        let pixels = read_compiled_surface(&renderer, &compiled, surface).unwrap();
        assert!(pixels.chunks_exact(4).filter(|p| p[3] > 0).count() > 300);
        evidence(
            &format!("markdown-degraded-input-{scale}x"),
            &pixels,
            (360.0 * scale) as u32,
            (220.0 * scale) as u32,
        );
    }
}
