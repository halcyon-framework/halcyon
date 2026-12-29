use super::*;
use crate::{
    core::{
        icon::{IconRenderMode, IconSpec},
        layout::{Alignment, EdgeInsets},
        text_engine::TextEngine,
    },
    engines::cell_source::Severity,
    widgets::{
        busy_indicator::BusyIndicator,
        fixed_spacer::FixedSpacer,
        gauge::{Gauge, GaugeConfig},
        progress_bar::ProgressBar,
        readout::{LabelValueReadout, StatusBadge},
        sparkline::Sparkline,
    },
};

#[test]
fn desktop_instrument_stock_icons_and_surfaces_real_metal_1x_2x() {
    const W: u32 = 720;
    const H: u32 = 520;
    let artifact = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/qualification/desktop-instruments-metal")
        .join(format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&artifact).unwrap();
    let icons = builtin_registry();
    std::fs::write(artifact.join("icons.txt"), icons.iter().map(|entry| format!("{} {}\n", entry.id.0, entry.name)).collect::<String>()).unwrap();
    for (dark, scale) in [(true, 1.0), (true, 2.0), (false, 1.0), (false, 2.0)] {
        let (mut renderer, compositor, surface) = setup_with_size_and_scale(W, H, scale).expect("actual Metal required");
        assert_eq!(renderer.gpu_resources().adapter.get_info().backend, wgpu::Backend::Metal);
        let theme = if dark { Theme::dark() } else { Theme::light() };
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(12.0))
                    .with_spacing(8.0)
                    .with_align_items(Alignment::Start),
            ),
            None,
            0,
        );
        tree.add_child(root, Box::new(FixedSpacer::new(0.0, 290.0)), None, 0);
        let row = tree.add_child(root, Box::new(Flex::row().with_spacing(24.0).with_align_items(Alignment::Start)), None, 0);
        tree.add_child(
            row,
            Box::new(
                Gauge::new()
                    .with_config(GaugeConfig {
                        label: Some("Load".into()),
                        ..Default::default()
                    })
                    .with_value(63.0),
            ),
            None,
            0,
        );
        let column = tree.add_child(row, Box::new(Flex::column().with_spacing(8.0).with_align_items(Alignment::Start)), None, 0);
        tree.add_child(column, Box::new(ProgressBar::new().with_value(0.55).with_label("Copy")), None, 0);
        tree.add_child(column, Box::new(BusyIndicator::new().with_label("Working")), None, 0);
        tree.add_child(column, Box::new(LabelValueReadout::new("Samples", "9443").with_selected(true)), None, 0);
        tree.add_child(column, Box::new(Sparkline::new().with_data(vec![3.0, 5.0, 4.0, 7.0, 6.0])), None, 0);
        let statuses = tree.add_child(row, Box::new(Flex::column().with_spacing(8.0).with_align_items(Alignment::Start)), None, 0);
        for (caption, severity) in [("Ready", Severity::Success), ("Warning", Severity::Warning), ("Error", Severity::Error)] {
            tree.add_child(statuses, Box::new(StatusBadge::new(caption).with_icon(IconId::CHECK).with_severity(severity)), None, 0);
        }
        tree.add_child(statuses, Box::new(StatusBadge::new("Unavailable").with_enabled(false)), None, 0);
        let mut frames = RetainedSceneTestHarness::new_at_scale(scale);
        let frame = frames.frame(&mut tree, root, Constraints::tight(Size::new(W as f32, H as f32)), &theme, &mut text, &icons);
        let mut builder = SceneBuilder::new();
        builder.set_clear_color(theme.colors.surfaces.level1.into());
        let heading = theme
            .ui_body(13.0)
            .shape(&mut text, "Built-in symbols · original registry order · primary / muted");
        text.draw(&heading, 12.0, 8.0, theme.colors.typography.primary, 1, &mut builder);
        let mut tiles = Vec::new();
        for (row_index, (size, muted)) in [
            (10.0, false),
            (10.0, true),
            (12.0, false),
            (12.0, true),
            (14.0, false),
            (14.0, true),
            (16.0, false),
            (16.0, true),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 40.0 + row_index as f32 * 30.0;
            let label = theme
                .ui_body(11.0)
                .shape(&mut text, &format!("{size}px {}", if muted { "muted" } else { "primary" }));
            text.draw(&label, 12.0, y, theme.colors.typography.secondary, 1, &mut builder);
            for (index, definition) in icons.iter().enumerate() {
                let x = 120.0 + index as f32 * 24.0;
                let spec = IconSpec {
                    id: definition.id,
                    size,
                    color: (if muted { theme.colors.icons.muted } else { theme.colors.icons.primary }).into(),
                    stroke_width: None,
                    mode: IconRenderMode::Fill,
                };
                assert!(builder.push_icon_spec(&spec, &icons, x, y, 2));
                tiles.push((definition.name, RectF::new(x, y, size, size)));
            }
        }
        builder.push_retained_fragment(frame.scene_root.into());
        let plan = DrawPlanBuilder::new()
            .build_multi(&HashMap::from([(surface, builder.build())]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| scale, 0)
            .unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("instrument sheet Compile");
        let pixels = read_compiled_surface(&renderer, &compiled, surface).expect("actual Metal readback");
        let width = (W as f32 * scale) as usize;
        let background = &pixels[..4];
        for (name, tile) in tiles {
            let mut ink = 0;
            for y in (tile.y * scale) as usize..((tile.y + tile.height) * scale) as usize {
                for x in (tile.x * scale) as usize..((tile.x + tile.width) * scale) as usize {
                    let pixel = &pixels[(y * width + x) * 4..(y * width + x) * 4 + 4];
                    ink += usize::from(pixel != background);
                }
            }
            assert!(ink >= 4, "{name} remains visible at {scale}x");
        }
        std::fs::write(artifact.join(format!("{}-{scale}x.rgba", if dark { "dark" } else { "light" })), pixels).unwrap();
    }
    std::fs::write(artifact.join("dimensions.json"), r#"{"logical":[720,520],"scales":[1,2],"format":"rgba8","backend":"Metal","input":"none"}"#).unwrap();
    println!("desktop instrument Metal evidence: {}", artifact.display());
}
