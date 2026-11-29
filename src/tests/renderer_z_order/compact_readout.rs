use super::*;
use crate::core::{
    appearance::{
        AppearanceStroke, ReadoutAppearance, ReadoutMetrics, ReadoutPaintValues, ReadoutRegionPaint,
    },
    event::InteractionDomains,
    layout::{Alignment, EdgeInsets},
    paint::Color as PaintColor,
};
use crate::engines::cell_source::Severity;
use crate::widgets::readout::{LabelValueReadout, StatusBadge};

fn custom() -> ReadoutAppearance {
    let paint = |label, value, radius| ReadoutPaintValues {
        label: ReadoutRegionPaint {
            fill: PaintColor::from_hex(label),
            content: PaintColor::from_hex(0x183648),
        },
        value: ReadoutRegionPaint {
            fill: PaintColor::from_hex(value),
            content: PaintColor::from_hex(0x183648),
        },
        radius,
        border: Some(AppearanceStroke {
            color: PaintColor::from_hex(0x7197ad),
            width: 1.0,
        }),
        seam: Some(AppearanceStroke {
            color: PaintColor::from_hex(0x7197ad),
            width: 1.0,
        }),
    };
    ReadoutAppearance {
        metrics: ReadoutMetrics {
            label_padding: crate::core::layout::Padding {
                left: 7.0,
                right: 7.0,
                top: 2.0,
                bottom: 2.0,
            },
            height: Some(24.0),
            label_icon_size: Some(14.0),
            value_icon_size: Some(12.0),
            value_alignment: Alignment::End,
            ..Default::default()
        },
        resting: paint(0xdfe9ee, 0xf5f8fa, 6.0),
        hovered: paint(0xc6dfef, 0xe7f2fa, 6.0),
        pressed: paint(0xacc9df, 0xcde3f2, 6.0),
        disabled: paint(0xe5e5e5, 0xf1f1f1, 6.0),
        selected: paint(0xbad6e6, 0xdeedf5, 6.0),
        focus: Some(AppearanceStroke {
            color: PaintColor::from_hex(0x1672b4),
            width: 1.0,
        }),
    }
}

#[test]
fn compact_readout_real_metal_states_icons_split_contour_light_dark_1x_2x() {
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/qualification/compact-readout-metal")
        .join(format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    std::fs::create_dir_all(&artifact).unwrap();
    for (dark, scale) in [(false, 1.0), (false, 2.0), (true, 1.0), (true, 2.0)] {
        let (mut renderer, compositor, surface) =
            setup_with_size_and_scale(640, 220, scale).expect("actual Metal required");
        assert_eq!(
            renderer.gpu_resources().adapter.get_info().backend,
            wgpu::Backend::Metal
        );
        let theme = if dark {
            Theme::dark_with_density(crate::core::theme::DensityMode::Regular)
        } else {
            Theme::light_with_density(crate::core::theme::DensityMode::Regular)
        };
        let icons = builtin_registry();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(12.0))
                    .with_spacing(10.0)
                    .with_align_items(Alignment::Start),
            ),
            None,
            0,
        );
        let calls = Rc::new(Cell::new(0));
        let sink = calls.clone();
        let badge = tree.add_child(
            root,
            Box::new(
                StatusBadge::new("Ready")
                    .with_icon(IconId::CHECK)
                    .with_severity(Severity::Success)
                    .on_click(move || sink.set(sink.get() + 1)),
            ),
            None,
            0,
        );
        let sink = calls.clone();
        let readout = tree.add_child(
            root,
            Box::new(
                LabelValueReadout::new("Latency", "17 ms")
                    .with_icons(Some(IconId::WARNING), Some(IconId::CHECK))
                    .try_with_appearance(custom())
                    .unwrap()
                    .on_click(move || sink.set(sink.get() + 1)),
            ),
            None,
            0,
        );
        tree.add_child(
            root,
            Box::new(
                StatusBadge::new("Unavailable")
                    .with_icon(IconId::WARNING)
                    .with_severity(Severity::Warning)
                    .with_enabled(false),
            ),
            None,
            0,
        );
        tree.add_child(
            root,
            Box::new(
                LabelValueReadout::new("Selected", "Report")
                    .try_with_appearance(custom())
                    .unwrap()
                    .with_selected(true),
            ),
            None,
            0,
        );
        let summary = tree.add_child(root, Box::new(Flex::row().with_spacing(8.0)), None, 0);
        for (name, value, role) in [
            ("Total", "24", Severity::Neutral),
            ("Today", "6", Severity::Warning),
            ("Overdue", "2", Severity::Error),
            ("Completed", "10", Severity::Success),
        ] {
            tree.add_child(
                summary,
                Box::new(LabelValueReadout::new(name, value).with_severity(role)),
                None,
                0,
            );
        }
        let mut domains = InteractionDomains::new();
        let mut router = EventRouter::new();
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let constraints = Constraints::tight(Size::new(640.0, 220.0));
        let render = |tree: &mut WidgetTree,
                      text: &mut FontManagerTextEngine,
                      frames: &mut RetainedSceneTestHarness,
                      domains: &InteractionDomains,
                      renderer: &mut WgpuRenderer,
                      name: &str| {
            let frame = frames.frame_with_appearance(
                tree,
                root,
                constraints,
                &theme,
                text,
                &icons,
                domains,
                WindowId::PRIMARY,
            );
            let mut builder = SceneBuilder::new();
            builder.set_clear_color(theme.colors.surfaces.base0.into());
            builder.push_retained_fragment(frame.scene_root.into());
            let plan = DrawPlanBuilder::new()
                .build_multi(
                    &HashMap::from([(surface, builder.build())]),
                    compositor.snapshot_multi(),
                    &mut MeshCache::new(),
                    |_| scale,
                    0,
                )
                .unwrap();
            let compiled = renderer
                .compile_multi(&plan)
                .unwrap()
                .expect_ready("compact readout Compile");
            let pixels = read_compiled_surface(renderer, &compiled, surface)
                .expect("real compact readout submission/readback");
            std::fs::write(
                artifact.join(format!(
                    "{}-{}x-{name}.rgba",
                    if dark { "dark" } else { "light" },
                    scale
                )),
                &pixels,
            )
            .unwrap();
            pixels
        };
        let before = render(
            &mut tree,
            &mut text,
            &mut frames,
            &domains,
            &mut renderer,
            "resting",
        );
        let badge_rect = tree.get_absolute_paint_rect(badge).unwrap();
        let readout_rect = tree.get_absolute_paint_rect(readout).unwrap();
        assert_eq!(badge_rect.height, 20.0);
        assert_eq!(readout_rect.height, 24.0);
        for node in tree.children(summary) {
            assert_eq!(tree.get_absolute_paint_rect(node).unwrap().height, 24.0);
        }
        let point = |r: RectF| Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
        let route = |tree: &mut WidgetTree,
                     text: &mut FontManagerTextEngine,
                     domains: &mut InteractionDomains,
                     router: &mut EventRouter,
                     event| {
            router.route_input_event(
                tree,
                event,
                Some(root),
                text,
                None,
                domains.primary_state_mut(),
                &mut BindingRegistry::new(),
            );
        };
        for (node, rect, prefix) in [
            (badge, badge_rect, "badge"),
            (readout, readout_rect, "readout"),
        ] {
            let pos = point(rect);
            route(
                &mut tree,
                &mut text,
                &mut domains,
                &mut router,
                FusedInputEvent::PointerMove {
                    window_id: WindowId::PRIMARY,
                    time: web_time::Instant::now(),
                    pos,
                    delta: (0.0, 0.0),
                    device: PointerDevice::Mouse,
                    buttons: Default::default(),
                },
            );
            let hover = render(
                &mut tree,
                &mut text,
                &mut frames,
                &domains,
                &mut renderer,
                &format!("{prefix}-hover"),
            );
            assert_ne!(before, hover);
            route(
                &mut tree,
                &mut text,
                &mut domains,
                &mut router,
                FusedInputEvent::PointerDown {
                    window_id: WindowId::PRIMARY,
                    time: web_time::Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                    click_count: 1,
                },
            );
            let pressed = render(
                &mut tree,
                &mut text,
                &mut frames,
                &domains,
                &mut renderer,
                &format!("{prefix}-pressed"),
            );
            assert_ne!(hover, pressed);
            assert_eq!(tree.get_absolute_paint_rect(node), Some(rect));
            route(
                &mut tree,
                &mut text,
                &mut domains,
                &mut router,
                FusedInputEvent::PointerUp {
                    window_id: WindowId::PRIMARY,
                    time: web_time::Instant::now(),
                    pos,
                    device: PointerDevice::Mouse,
                    button: PointerButton::Primary,
                },
            );
        }
        assert_eq!(calls.get(), 2);
        render(
            &mut tree,
            &mut text,
            &mut frames,
            &domains,
            &mut renderer,
            "released",
        );
    }
    std::fs::write(artifact.join("dimensions.json"), r#"{"logical":[640,220],"scales":[1,2],"format":"rgba8","backend":"Metal","input":"routed synthesized"}"#).unwrap();
    println!(
        "compact readout actual GPU evidence: {}",
        artifact.display()
    );
}
