//! SPEC-HAL-265: Icon Gallery Demo
//!
//! Displays the installed built-in icon registry at S (12), L (16), and XL (20)
//! logical pixels in a 760 × 460 logical-pixel window.
//!
//! Run with: cargo run --locked --example icon_gallery

use halcyon::{
    core::{
        app::{App, AppConfig, Screen, ScreenFrameContext},
        composition::widget,
        icon::IconSize,
        layout::{Constraints, LayoutResult},
        math::{RectF, Size},
        paint::LAYER_CONTENT,
        widget::{EventContext, LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    prelude::{Event, EventPhase},
    utils::id::WidgetInternalId,
};

const WINDOW_SIZE: Size = Size::new(760.0, 460.0);
const SIZES: [IconSize; 3] = [IconSize::S, IconSize::L, IconSize::XL];

fn main() {
    println!("=== SPEC-HAL-265: Icon Gallery ===");
    println!("Displays the installed icon registry at S/L/XL sizes (12/16/20 logical pixels).");
    println!("Close the window to exit.");
    println!("=================================\n");

    let app = App::new(AppConfig::new("Icon Gallery (SPEC-HAL-265)").with_size(WINDOW_SIZE.width, WINDOW_SIZE.height));
    app.run(IconGalleryScreen);
}

struct IconGalleryScreen;

impl Screen for IconGalleryScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        cx.mount(widget(IconGalleryWidget::new())).expect("icon gallery construction");
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}

struct SampleGrid {
    rect:          RectF,
    columns:       usize,
    rows_per_size: usize,
    x_pitch:       f32,
    y_pitch:       f32,
}

impl SampleGrid {
    fn new(rect: RectF, count: usize) -> Option<Self> {
        if count == 0 {
            return None;
        }

        let columns = count.div_ceil(2).clamp(1, 12);
        let rows_per_size = count.div_ceil(columns);
        let total_rows = rows_per_size * SIZES.len();
        let x_pitch = ((rect.width - 60.0) / columns as f32).floor().clamp(24.0, 70.0);
        let y_pitch = ((rect.height - 80.0) / total_rows as f32).floor().clamp(24.0, 63.0);

        Some(Self {
            rect,
            columns,
            rows_per_size,
            x_pitch,
            y_pitch,
        })
    }

    fn icon_rect(&self, size_index: usize, icon_index: usize) -> RectF {
        let column = icon_index % self.columns;
        let row = size_index * self.rows_per_size + icon_index / self.columns;
        let size = SIZES[size_index].logical_px();

        RectF::new(self.rect.x + 30.0 + column as f32 * self.x_pitch, self.rect.y + 50.0 + row as f32 * self.y_pitch, size, size)
    }
}

struct IconGalleryWidget {
    id: WidgetInternalId,
}

impl IconGalleryWidget {
    fn new() -> Self {
        Self { id: WidgetInternalId::new() }
    }
}

impl WidgetDowncast for IconGalleryWidget {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for IconGalleryWidget {
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(Size::new(constraints.max_width, constraints.max_height))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _children: &[NodeId]) {
        let Some(grid) = SampleGrid::new(rect, cx.icon_registry.len()) else {
            return;
        };

        let color = cx.theme.colors.icons.primary;
        for size_index in 0..SIZES.len() {
            for (icon_index, definition) in cx.icon_registry.iter().enumerate() {
                let dest = grid.icon_rect(size_index, icon_index);
                cx.scene.push_icon(definition, dest.x, dest.y, dest.width, color, LAYER_CONTENT);
            }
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
        "IconGalleryWidget"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            animation::Timeline,
            event::KeyboardAuthorityMode,
            icon::{IconDefinition, IconId, IconRegistry, IconRenderMode, IconRole},
            icon_builder::IconBuilder,
            icons::builtin_registry,
            scene::{Color, SceneBuilder, SceneNode},
            theme::Theme,
            widget_tree::WidgetTree,
        },
        platform::font_manager_text_engine::FontManagerTextEngine,
    };
    use std::collections::{HashMap, HashSet};

    #[test]
    fn gallery_lists_each_registered_builtin_in_order() {
        let registry = builtin_registry();
        assert_eq!(registry.len(), 24);
        assert!(registry.iter().take(20).map(|definition| definition.id.0).eq(1..=20));
        assert!(
            registry
                .iter()
                .skip(20)
                .map(|definition| definition.id)
                .eq([IconId::CHEVRON_LEFT, IconId::SUN, IconId::MOON, IconId::TRASH])
        );
        for definition in registry.iter() {
            assert!(std::ptr::eq(registry.get(definition.id).unwrap(), definition));
            assert!(!definition.layers.is_empty(), "{} has no geometry", definition.name);
        }
    }

    fn viewport(x: f32, y: f32) -> RectF {
        RectF::new(x, y, WINDOW_SIZE.width, WINDOW_SIZE.height)
    }

    fn assert_within(viewport: RectF, rect: RectF) {
        assert!(rect.x >= viewport.x && rect.right() <= viewport.right(), "{rect:?} outside {viewport:?}");
        assert!(rect.y >= viewport.y && rect.bottom() <= viewport.bottom(), "{rect:?} outside {viewport:?}");
    }

    #[test]
    fn gallery_fits_20_24_and_25_entries_at_the_allocated_origin() {
        let viewport = viewport(11.0, 23.0);
        let old_grid = SampleGrid::new(viewport, 20).unwrap();
        assert_eq!(old_grid.icon_rect(0, 0), RectF::new(41.0, 73.0, 12.0, 12.0));
        assert_eq!(old_grid.icon_rect(2, 19), RectF::new(671.0, 388.0, 20.0, 20.0));
        assert!(SampleGrid::new(viewport, 0).is_none());

        for (count, sample_count) in [(20, 60), (24, 72), (25, 75)] {
            let grid = SampleGrid::new(viewport, count).unwrap();
            let mut origins = HashSet::new();
            let mut samples: Vec<RectF> = Vec::new();

            for (size_index, expected_size) in [12.0, 16.0, 20.0].into_iter().enumerate() {
                for icon_index in 0..count {
                    let dest = grid.icon_rect(size_index, icon_index);
                    assert_eq!((dest.width, dest.height), (expected_size, expected_size));
                    assert_within(viewport, dest);
                    assert!(origins.insert((dest.x.to_bits(), dest.y.to_bits())));
                    assert!(
                        samples
                            .iter()
                            .all(|other| { dest.right() <= other.x || other.right() <= dest.x || dest.bottom() <= other.y || other.bottom() <= dest.y })
                    );
                    samples.push(dest);
                }
            }

            assert_eq!(origins.len(), sample_count);
        }
    }

    fn paint(widget: &IconGalleryWidget, registry: &IconRegistry, theme: &Theme, viewport: RectF) -> Vec<SceneNode> {
        let tree = WidgetTree::new();
        let mut scene = SceneBuilder::new();
        let mut text_engine = FontManagerTextEngine::new();
        let timeline = Timeline::new();
        let rects = HashMap::new();
        let mut overlays = Vec::new();
        let mut tooltips = Vec::new();
        let mut cx = PaintContext::new(
            &tree,
            &mut scene,
            theme,
            &mut text_engine,
            registry,
            0,
            &timeline,
            &rects,
            &mut overlays,
            &mut tooltips,
            1.0,
            None,
            KeyboardAuthorityMode::Navigation,
        );

        widget.paint(&mut cx, viewport, &[]);

        scene.build().root
    }

    fn assert_painted_layers(nodes: &[SceneNode], registry: &IconRegistry, theme: &Theme, viewport: RectF) {
        let layers_per_size: usize = registry.iter().map(|definition| definition.layers.len()).sum();
        assert_eq!(nodes.len(), layers_per_size * SIZES.len());

        let grid = SampleGrid::new(viewport, registry.len()).unwrap();
        let color: Color = theme.colors.icons.primary.into();
        let mut nodes = nodes.iter();

        for size_index in 0..SIZES.len() {
            for (icon_index, definition) in registry.iter().enumerate() {
                let dest = grid.icon_rect(size_index, icon_index);
                let scale = dest.width / definition.viewbox_width;

                for layer in &definition.layers {
                    let Some(SceneNode::Path(node)) = nodes.next() else {
                        panic!("expected a path layer for {}", definition.name);
                    };
                    let expected = layer.path.transformed(scale, dest.x, dest.y);
                    assert_eq!(node.path.content_hash(), expected.content_hash(), "{} at {}", definition.name, dest.width);
                    assert_eq!(node.path.bounds(), expected.bounds());
                    assert_within(viewport, node.path.bounds());
                    assert_eq!(node.fill_rule, layer.fill_rule);
                    assert_eq!(node.z_index, LAYER_CONTENT);
                    assert_eq!((node.color.r, node.color.g, node.color.b, node.color.a), layer.role.resolve(color.r, color.g, color.b, color.a));
                }
            }
        }

        assert!(nodes.next().is_none());
    }

    #[test]
    fn gallery_paints_each_builtin_layer_in_light_and_dark() {
        let registry = builtin_registry();
        let widget = IconGalleryWidget::new();
        assert!(!widget.hit_testable());

        for (theme, viewport) in [(Theme::light(), viewport(0.0, 0.0)), (Theme::dark(), viewport(11.0, 23.0))] {
            let nodes = paint(&widget, &registry, &theme, viewport);
            assert_painted_layers(&nodes, &registry, &theme, viewport);
        }
    }

    #[test]
    fn gallery_paint_reuses_widget_with_a_different_registry_and_empty_registry() {
        let viewport = viewport(11.0, 23.0);
        let theme = Theme::light();
        let widget = IconGalleryWidget::new();
        let first = builtin_registry();
        assert!(!paint(&widget, &first, &theme, viewport).is_empty());

        let empty = IconRegistry::new(&[]);
        assert!(paint(&widget, &empty, &theme, viewport).is_empty());

        let definitions: [IconDefinition; 25] = std::array::from_fn(|index| {
            IconBuilder::new(24.0).rect(2.0, 3.0, 6.0 + index as f32 * 0.5, 14.0).build(
                IconId(1000 - 7 * index as u32),
                "independent-icon",
                IconRole::Action,
                IconRenderMode::Fill,
            )
        });
        let custom = IconRegistry::new(Box::leak(Box::new(definitions)));
        let nodes = paint(&widget, &custom, &theme, viewport);
        assert_eq!(nodes.len(), 75);
        assert_painted_layers(&nodes, &custom, &theme, viewport);
    }
}
