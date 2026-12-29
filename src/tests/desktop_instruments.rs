//! Shared stock roles, retained values and immutable built-in icon selection.

use crate::{
    core::{
        app::RetainedSceneTestHarness,
        icon::{BUILTIN_ICON_SIZES, IconId, IconRegistry},
        icons::builtin_registry,
        layout::{Alignment, Constraints, EdgeInsets},
        math::Size,
        paint::Color,
        scene::{SceneNode, TextNode},
        theme::{DensityMode, Theme, TypographySpec},
        widget_tree::WidgetTree,
    },
    platform::font_manager_text_engine::FontManagerTextEngine,
    widgets::{
        busy_indicator::BusyIndicator,
        flex::Flex,
        progress_bar::ProgressBar,
        readout::{KeyValueItem, KeyValueStrip, LabelValueReadout, StatusBadge, StatusGrid, StatusGridCell},
    },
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

#[test]
fn desktop_instrument_roles_density_and_authored_progress() {
    assert_eq!(TypographySpec::default().baseline_offset, -1.0);
    for (density, text) in [(DensityMode::Compact, 12.0), (DensityMode::Regular, 13.0), (DensityMode::Comfortable, 14.0)] {
        let dark = Theme::dark_with_density(density);
        let light = Theme::light_with_density(density);
        assert_eq!(dark.geometry, light.geometry);
        assert_eq!(dark.typography, light.typography);
        assert_eq!(dark.typography.font_size, text);
        for theme in [&dark, &light] {
            assert_eq!(theme.geometry.progress_bar.track_thickness, 6.0);
            assert_eq!(theme.geometry.busy_indicator.track_thickness, 6.0);
            assert_eq!(theme.progress_colors(), (theme.colors.gauge.fill, theme.colors.gauge.fill));
            assert_eq!(theme.colors.plot.background, theme.colors.surfaces.content);
            assert_eq!(theme.colors.plot.grid, theme.colors.borders.subtle.with_alpha(0.65));
        }
        assert_eq!(dark.colors.gauge.fill, Color::from_hex(0x9a9fa3));
        assert_eq!(light.colors.gauge.fill, Color::from_hex(0x383b3d));
        assert_eq!(dark.colors.gauge.track, Color::from_hex(0x151617));
        assert_eq!(light.colors.gauge.track, Color::from_hex(0xc5c5c5));
        assert_eq!(dark.desktop_warning_ink(), Color::from_hex(0xeab648));
        assert_eq!(light.desktop_warning_ink(), Color::from_hex(0x7a5100));
        assert_eq!(dark.desktop_error_ink(), Color::from_hex(0xf08078));
        assert_eq!(light.desktop_error_ink(), Color::from_hex(0xa9231d));
        let a = dark.spatial_visual_policy();
        let b = light.spatial_visual_policy();
        assert_eq!(a.active_guide.stroke_width, b.active_guide.stroke_width);
        assert_eq!(a.route_selected.stroke_width, b.route_selected.stroke_width);
        assert_eq!(a.hud_edge_padding, b.hud_edge_padding);
        assert_eq!(a.canvas_background, dark.colors.surfaces.content);
        assert_eq!(b.canvas_background, light.colors.surfaces.content);
    }
    let mut authored = Theme::dark();
    let start = Color::from_hex(0x874125);
    let end = Color::from_hex(0xc79862);
    authored.colors.accents.primary = start;
    authored.colors.accents.hover = end;
    assert_eq!(authored.progress_colors(), (start, end));
    authored.colors.gauge.fill = Color::from_hex(0x258742);
    assert_eq!(authored.progress_colors(), (start, end));
    authored.colors.semantic.warning = start;
    authored.colors.semantic.error = end;
    assert_eq!(authored.desktop_warning_ink(), start);
    assert_eq!(authored.desktop_error_ink(), end);
    let ansi = crate::widgets::console::parse_ansi("\u{1b}[38;2;23;47;89mcolored\u{1b}[0m plain");
    assert_eq!(ansi[0].style.fg, Some(Color::from_srgb(23.0 / 255.0, 47.0 / 255.0, 89.0 / 255.0, 1.0)));
    assert_eq!(ansi[1].style.fg, None);
}

#[test]
fn desktop_instrument_authored_progress_inputs_remain_with_their_owners() {
    use crate::{
        core::paint::TrackDisplayStyle,
        widgets::sparkline::{Sparkline, SparklineConfig},
    };

    fn leaves(nodes: &[SceneNode]) -> Vec<&SceneNode> {
        nodes
            .iter()
            .flat_map(|node| match node {
                SceneNode::RetainedFragment(node) => leaves(&node.children),
                SceneNode::Clip(node) => leaves(&node.children),
                SceneNode::Scroll(node) => leaves(&node.children),
                SceneNode::Layer(node) => leaves(&node.children),
                _ => vec![node],
            })
            .collect()
    }

    fn assert_indicator(nodes: &[SceneNode], style: TrackDisplayStyle, start: Color, end: Color, track: Color, gradient: bool) {
        let nodes = leaves(nodes);
        if style == TrackDisplayStyle::Radial {
            let ring = nodes
                .iter()
                .find_map(|node| match node {
                    SceneNode::RadialGauge(node) => Some(node),
                    _ => None,
                })
                .unwrap();
            assert_eq!(ring.track_color, [track.r, track.g, track.b, track.a]);
            assert_eq!(ring.fill_color, [start.r, start.g, start.b, start.a]);
            return;
        }
        let solid = |color: crate::core::scene::Color| {
            nodes.iter().any(|node| match node {
                SceneNode::Rect(node) => node.color == color,
                SceneNode::RoundedRect(node) => node.color == color,
                _ => false,
            })
        };
        assert!(solid(track.into()), "{style:?} keeps its authored track surface");
        if gradient && style == TrackDisplayStyle::Track {
            if let Some(fill) = nodes.iter().find_map(|node| match node {
                SceneNode::GradientRect(node) => Some(node),
                _ => None,
            }) {
                assert_eq!(fill.gradient.stops.first().unwrap().color, start);
                assert_eq!(fill.gradient.stops.last().unwrap().color, end);
            } else {
                assert_eq!(start, end);
                assert!(solid(start.into()));
            }
        } else {
            assert!(solid(start.into()), "{style:?} keeps its authored primary accent");
        }
    }

    let accent = Color::from_hex(0x874125);
    let hover = Color::from_hex(0xc79862);
    let surface = Color::from_hex(0x123947);
    let series = Color::from_hex(0xbc417e);
    let icons = builtin_registry();
    for (base, neutral, track) in [
        (Theme::dark(), Color::from_hex(0x9a9fa3), Color::from_hex(0x151617)),
        (Theme::light(), Color::from_hex(0x383b3d), Color::from_hex(0xc5c5c5)),
    ] {
        let mut gauge = base.clone();
        gauge.colors.gauge.fill = Color::from_hex(0x258742);
        gauge.colors.gauge.track = Color::from_hex(0x602171);
        let mut conflict = gauge.clone();
        conflict.colors.accents.primary = accent;
        conflict.colors.accents.hover = hover;
        conflict.colors.surfaces.content = surface;
        let mut primary_only = gauge.clone();
        primary_only.colors.accents.primary = accent;
        let mut hover_only = gauge.clone();
        hover_only.colors.accents.hover = hover;
        let mut surface_only = gauge.clone();
        surface_only.colors.surfaces.content = surface;
        let cases = [
            (base, neutral, neutral, track),
            (gauge, neutral, neutral, track),
            (conflict, accent, hover, surface),
            (primary_only, accent, neutral, track),
            (hover_only, neutral, hover, track),
            (surface_only, neutral, neutral, surface),
        ];
        for style in [
            TrackDisplayStyle::Track,
            TrackDisplayStyle::Bar,
            TrackDisplayStyle::Pill,
            TrackDisplayStyle::Radial,
        ] {
            let mut tree = WidgetTree::new();
            let root = tree.create_root(Box::new(Flex::column().with_spacing(8.0).with_align_items(Alignment::Start)), None, 0);
            let progress = tree.add_child(root, Box::new(ProgressBar::new().with_value(0.5).with_display_style(style)), None, 0);
            let busy = tree.add_child(root, Box::new(BusyIndicator::new().with_display_style(style)), None, 0);
            let spark = tree.add_child(root, Box::new(Sparkline::new().with_data(vec![1.0, 3.0, 2.0])), None, 0);
            let explicit = tree.add_child(
                root,
                Box::new(
                    Sparkline::new()
                        .with_config(SparklineConfig {
                            color: Some(series),
                            ..Default::default()
                        })
                        .with_data(vec![1.0, 3.0, 2.0]),
                ),
                None,
                0,
            );
            let identities: Vec<_> = [progress, busy, spark, explicit]
                .map(|node| (node, tree.widget_id_for_node(node).unwrap()))
                .into();
            let mut text = FontManagerTextEngine::new_with_system_ui();
            let mut frames = RetainedSceneTestHarness::new();
            let mut previous_rects = None;
            let mut published = cases[0].0.clone();
            for (theme, start, end, background) in &cases {
                assert_eq!(theme.progress_colors(), (*start, *end));
                assert_eq!(theme.progress_track_color(), *background);
                // The retained frame helper starts after App's theme-publication cutoff.
                if published != *theme {
                    tree.invalidate_theme(root, &published, theme);
                    published = theme.clone();
                }
                frames.frame(&mut tree, root, Constraints::tight(Size::new(400.0, 320.0)), &published, &mut text, &icons);
                assert_indicator(&frames.local_fragment(identities[0].1).unwrap(), style, *start, *end, *background, true);
                assert_indicator(&frames.local_fragment(identities[1].1).unwrap(), style, *start, *end, *background, false);
                for (owner, expected) in [(identities[2].1, *start), (identities[3].1, series)] {
                    let local = frames.local_fragment(owner).unwrap();
                    let colors: Vec<_> = leaves(&local)
                        .into_iter()
                        .filter_map(|node| match node {
                            SceneNode::Path(node) => Some(node.color),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(colors, [crate::core::scene::Color::from(expected)]);
                }
                let rects: Vec<_> = identities
                    .iter()
                    .map(|(node, identity)| {
                        assert_eq!(tree.widget_id_for_node(*node), Some(*identity));
                        tree.get_absolute_paint_rect(*node).unwrap()
                    })
                    .collect();
                if let Some(previous) = &previous_rects {
                    assert_eq!(&rects, previous);
                }
                previous_rects = Some(rects);
            }
        }
    }
}

#[test]
fn desktop_instrument_mounted_readout_fonts_values_and_palette_retention() {
    let icons = builtin_registry();
    for density in [DensityMode::Compact, DensityMode::Regular, DensityMode::Comfortable] {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(
            Box::new(
                Flex::column()
                    .with_padding(EdgeInsets::all(8.0))
                    .with_spacing(6.0)
                    .with_align_items(Alignment::Start),
            ),
            None,
            0,
        );
        let badge = tree.add_child(root, Box::new(StatusBadge::new("Ready")), None, 0);
        let readout = tree.add_child(root, Box::new(LabelValueReadout::new("Count", "24")), None, 0);
        let progress = tree.add_child(root, Box::new(ProgressBar::new().with_value(0.25).with_label("Progress")), None, 0);
        let mut busy = BusyIndicator::new().with_label("Working");
        busy.set_disabled(true);
        tree.add_child(root, Box::new(busy), None, 0);
        tree.add_child(root, Box::new(StatusGrid::new(vec![StatusGridCell::new("Queue", "36")])), None, 0);
        tree.add_child(root, Box::new(KeyValueStrip::new(vec![KeyValueItem::new("Rate", "48")])), None, 0);
        let badge_handle = tree.widget_handle::<StatusBadge>(badge).unwrap();
        let readout_handle = tree.widget_handle::<LabelValueReadout>(readout).unwrap();
        let progress_handle = tree.widget_handle::<ProgressBar>(progress).unwrap();
        let identities: Vec<_> = tree.children(root).into_iter().map(|id| (id, tree.widget_id_for_node(id).unwrap())).collect();
        let mut text = FontManagerTextEngine::new_with_system_ui();
        let mut frames = RetainedSceneTestHarness::new();
        let bounds = Constraints::tight(Size::new(640.0, 360.0));
        let mut previous_rects = None;
        for theme in [
            Theme::dark_with_density(density),
            Theme::light_with_density(density),
            Theme::dark_with_density(density),
        ] {
            let frame = frames.frame(&mut tree, root, bounds, &theme, &mut text, &icons);
            let nodes = texts(&frame.scene_root);
            let catalog = crate::core::text_engine::TextEngine::font_face_catalog(&text).unwrap();
            for (caption, font) in [
                ("Queue", theme.ui_body(theme.typography.font_size - 1.0)),
                ("Rate", theme.ui_body(theme.typography.font_size - 1.0)),
                ("36", theme.ui_value(theme.typography.font_size)),
                ("48", theme.ui_value(theme.typography.font_size)),
                ("Progress", theme.ui_body(theme.typography.font_size)),
            ] {
                let node = nodes.iter().find(|node| node.text == caption).unwrap();
                assert_eq!(node.font_size, font.size, "{caption}");
                assert_eq!(node.binding, font.binding(&catalog), "{caption} uses its measured registered role");
            }
            let disabled = nodes.iter().find(|node| node.text == "Working").unwrap();
            assert_eq!(disabled.color, theme.disabled_control_ink().into());
            assert_eq!(tree.get_absolute_paint_rect(badge).unwrap().height, 18.0);
            assert_eq!(tree.get_absolute_paint_rect(readout).unwrap().height, 24.0);
            let rects: Vec<_> = identities
                .iter()
                .map(|(id, identity)| {
                    assert_eq!(tree.widget_id_for_node(*id), Some(*identity));
                    tree.get_absolute_paint_rect(*id).unwrap()
                })
                .collect();
            if let Some(previous) = &previous_rects {
                assert_eq!(previous, &rects);
            }
            previous_rects = Some(rects);
        }
        assert!(tree.set_progress_value(&progress_handle, 0.75).unwrap());
        assert!(!tree.set_progress_value(&progress_handle, 0.75).unwrap());
        assert!(tree.set_readout_value(&readout_handle, "42").unwrap());
        assert!(!tree.set_readout_value(&readout_handle, "42").unwrap());
        assert!(tree.set_status_badge_text(&badge_handle, "Saved").unwrap());
        let theme = Theme::dark_with_density(density);
        let frame = frames.frame(&mut tree, root, bounds, &theme, &mut text, &icons);
        let nodes = texts(&frame.scene_root);
        assert!(nodes.iter().any(|node| node.text == "42"));
        assert!(nodes.iter().any(|node| node.text == "Saved"));
        assert_eq!(tree.resolve_widget(&progress_handle), Ok(progress));
        assert_eq!(tree.resolve_widget(&readout_handle), Ok(readout));
    }
}

#[test]
fn desktop_instrument_icon_outlines_preserve_raw_registry_and_custom_identity() {
    fn covers(definition: &crate::core::icon::IconDefinition, point: [f32; 2]) -> bool {
        let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        definition.layers.iter().any(|layer| {
            let mesh = layer.path.to_mesh();
            mesh.indices.chunks_exact(3).any(|indices| {
                let [a, b, c] = [0, 1, 2].map(|index| mesh.vertices[indices[index] as usize]);
                let area = cross(a, b, c);
                area != 0.0
                    && [cross(a, b, point), cross(b, c, point), cross(c, a, point)]
                        .iter()
                        .all(|side| side * area >= 0.0)
            })
        })
    }

    let registry = builtin_registry();
    let ids: Vec<_> = registry.iter().map(|definition| definition.id).collect();
    assert_eq!(ids.len(), 24);
    for raw in registry.iter() {
        assert!(std::ptr::eq(registry.get(raw.id).unwrap(), raw));
        for size in BUILTIN_ICON_SIZES {
            let outline = registry.get_for_size(raw.id, size).unwrap();
            assert_eq!((outline.id, outline.name), (raw.id, raw.name));
            assert_eq!(outline.viewbox_width, raw.viewbox_width);
            for layer in &outline.layers {
                let bounds = layer.path.bounds();
                assert!(bounds.x.is_finite() && bounds.y.is_finite() && bounds.width.is_finite() && bounds.height.is_finite());
                assert!(bounds.x >= -0.001 && bounds.y >= -0.001, "{} at {size}: {bounds:?}", raw.name);
                assert!(
                    bounds.x + bounds.width <= raw.viewbox_width + 0.001 && bounds.y + bounds.height <= raw.viewbox_height + 0.001,
                    "{} at {size}: {bounds:?}",
                    raw.name
                );
            }
        }
    }
    for size in BUILTIN_ICON_SIZES {
        let sun = registry.get_for_size(IconId::SUN, size).unwrap();
        let rays = sun.layers[2].path.bounds();
        let half = 1.8 * 24.0 / size * 0.5;
        let lower = (2.0 - half).max(0.0);
        let upper = (22.0 + half).min(24.0);
        assert!((rays.x - lower).abs() < 0.0001 && (rays.y - lower).abs() < 0.0001, "sun rays at {size}: {rays:?}");
        assert!((rays.right() - upper).abs() < 0.0001 && (rays.bottom() - upper).abs() < 0.0001, "sun rays at {size}: {rays:?}");
        assert!(covers(sun, [12.0, 2.0]) && covers(sun, [22.0, 12.0]), "axial rays remain ink at {size}");
        assert!(!covers(sun, [12.0, 12.0]), "sun center remains open at {size}");
        assert!(!covers(registry.get_for_size(IconId::SEARCH, size).unwrap(), [10.0, 10.0]), "search center remains open at {size}");
        if size >= 12.0 {
            assert!(!covers(registry.get_for_size(IconId::TRASH, size).unwrap(), [12.0, 14.0]), "trash ribs remain separate at {size}");
        }
    }
    for size in [12.0, 14.0, 16.0] {
        let minus = registry.get_for_size(IconId::MINUS, size).unwrap();
        let actual = minus.layers[0].path.bounds().height * size / minus.viewbox_height;
        assert!((actual - 1.8).abs() < 0.0001, "actual stock stroke {actual}");
    }
    assert_ne!(registry.get_for_size(IconId::CHECK, 12.0).unwrap().path_hash, registry.get(IconId::CHECK).unwrap().path_hash);
    let raw = registry.get(IconId::CHECK).unwrap();
    let authored = crate::core::icon::IconDefinition {
        id:             raw.id,
        name:           "authored-check",
        layers:         raw.layers.clone(),
        viewbox_width:  raw.viewbox_width,
        viewbox_height: raw.viewbox_height,
        default_mode:   raw.default_mode,
        role:           raw.role,
        path_hash:      raw.path_hash,
    };
    let definitions = Box::leak(vec![authored].into_boxed_slice());
    let custom = IconRegistry::new(definitions);
    for size in BUILTIN_ICON_SIZES {
        assert!(std::ptr::eq(custom.get_for_size(IconId::CHECK, size).unwrap(), &definitions[0]));
        assert!(std::ptr::eq(registry.presentation(&definitions[0], size), &definitions[0]));
    }
    assert_eq!(registry.iter().map(|definition| definition.id).collect::<Vec<_>>(), ids);
}
