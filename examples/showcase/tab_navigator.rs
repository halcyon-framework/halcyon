// Showcase - Navigator tab.

use halcyon::{
    core::{
        app::ScreenFrameContext,
        layout::FlexParams,
        math::RectF,
        paint::{Color, LAYER_CONTENT},
        widget::PaintContext,
    },
    widgets::{
        navigator::{
            data_source::NavigatorDataSource,
            item_painter::ItemPainter,
            navigator::{Navigator, NavigatorConfig, NavigatorPolicy, NavigatorViewMode},
        },
        scroll_area::ScrollArea,
        tabular_view::{
            ColumnId, RowId,
            data_adapter::{CellCapabilities, CellValue, DataInvalidationEvent, DataSource, Extent, UniverseMode, ValueState},
        },
    },
};
use std::rc::Rc;

use super::*;

struct AssetGridSource {
    row_ids:  Vec<RowId>,
    name_col: ColumnId,
}

impl DataSource for AssetGridSource {
    fn row_ids(&self) -> &[RowId] {
        &self.row_ids
    }

    fn extent(&self) -> Extent {
        Extent::Exact(self.row_ids.len())
    }

    fn mode(&self) -> UniverseMode {
        UniverseMode::Snapshot
    }

    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        if column == self.name_col {
            let n = row.raw() % 10_000;
            ValueState::Ready(CellValue::String(format!("frame_{n:04}.exr")))
        } else {
            ValueState::Missing
        }
    }

    fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
        CellCapabilities::default()
    }

    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        Vec::new()
    }
}

impl NavigatorDataSource for AssetGridSource {}

struct AssetTilePainter {
    name_col: ColumnId,
}

impl ItemPainter for AssetTilePainter {
    fn paint_item(&self, cx: &mut PaintContext, rect: RectF, row_id: RowId, selected: bool, hovered: bool, focused: bool, data: &dyn DataSource) {
        let base = cx.theme.colors.surfaces.level1;
        let accent = cx.theme.colors.accents.primary;
        let bg = if selected {
            Color::from_srgb(base.r * 0.90 + accent.r * 0.10, base.g * 0.90 + accent.g * 0.10, base.b * 0.90 + accent.b * 0.10, base.a)
        } else if hovered {
            cx.theme.colors.surfaces.level2
        } else {
            base
        };
        cx.scene.push_rect(rect, bg, LAYER_CONTENT, None);

        let swatch = RectF::new(rect.x + 8.0, rect.y + 26.0, rect.width - 16.0, 16.0);
        let tone = ((row_id.raw() % 5) as f32) * 0.08;
        cx.scene
            .push_rect(swatch, Color::from_srgb(0.18 + tone, 0.25 + tone, 0.36 + tone, 1.0), LAYER_CONTENT + 1, None);

        let stripe_color = if focused || selected { accent } else { Color::from_srgb(0.42, 0.46, 0.50, 0.65) };
        cx.scene
            .push_rect(RectF::new(rect.x, rect.y, 3.0, rect.height), stripe_color, LAYER_CONTENT + 2, None);

        let name = match data.read_cell(row_id, self.name_col) {
            ValueState::Ready(CellValue::String(s)) => s,
            _ => "asset".to_string(),
        };
        let run = cx.text_engine.shape(&name, 12.0);
        cx.text_engine
            .draw(&run, rect.x + 8.0, rect.y + 8.0, cx.theme.colors.typography.primary, LAYER_CONTENT + 3, cx.scene);

        let meta = format!("v{}  {:.1} MB", row_id.raw() % 7 + 1, 12.0 + (row_id.raw() % 90) as f64);
        let meta_run = cx.text_engine.shape(&meta, 10.0);
        cx.text_engine
            .draw(&meta_run, rect.x + 8.0, rect.y + 46.0, cx.theme.colors.typography.secondary, LAYER_CONTENT + 3, cx.scene);
    }
}

impl ShowcaseScreen {
    pub(super) fn build_navigator(&self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) {
        let name_col = ColumnId::new();
        let source = AssetGridSource {
            row_ids: (0..50_000).map(|_| RowId::new()).collect(),
            name_col,
        };
        let painter: Rc<dyn ItemPainter> = Rc::new(AssetTilePainter { name_col });

        let navigator = Navigator::new(source, painter)
            .with_policy(NavigatorPolicy::multi_select())
            .with_config(NavigatorConfig {
                fill_width: true,
                ..NavigatorConfig::for_mode(NavigatorViewMode::Tile)
            });
        let body = navigator.create_body();

        let navigator_id = cx.tree.add_child(parent, Box::new(navigator), None, 0);
        cx.tree.set_flex(navigator_id, FlexParams::flexible(1.0));

        let scroll = cx
            .tree
            .add_child(navigator_id, Box::new(ScrollArea::new_unwired().with_content_owned_vertical_translation()), None, 0);
        let body = cx.tree.add_child(scroll, Box::new(body), None, 0);
        cx.tree
            .node_mut(scroll)
            .expect("mounted Showcase Navigator ScrollArea")
            .widget_mut()
            .as_any_mut()
            .downcast_mut::<ScrollArea>()
            .expect("Showcase Navigator ScrollArea type")
            .wire_content(body);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use halcyon::{
        core::{
            app::{AppContext, Screen},
            scroll_link::ScrollAxis,
            widget_tree::WidgetTree,
        },
        widgets::{navigator::body::NavigatorBody, screen_host::ScreenHost, scroll_area::ScrollArea},
    };

    #[test]
    fn showcase_navigator_mounts_the_original_body_in_its_vertical_scroll_area() {
        let mut app = AppContext::new(showcase_app_config(std::iter::empty()).theme);
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(ScreenHost::new()), None, 0);
        let mut screen = ShowcaseScreen::new();
        screen.current_section = Section::Navigator;
        Screen::mount(
            &mut screen,
            &mut ScreenFrameContext {
                app:         &mut app,
                tree:        &mut tree,
                parent_node: root,
            },
        );

        let mut navigators = tree.iter_nodes().filter(|(_, node)| node.widget().as_any().is::<Navigator<AssetGridSource>>());
        let (navigator_id, navigator) = navigators.next().expect("mounted Showcase Navigator");
        assert!(navigators.next().is_none());
        assert_eq!(navigator.flex, FlexParams::flexible(1.0));
        assert_eq!(navigator.z_order, 0);

        let [scroll_id]: [NodeId; 1] = tree.children(navigator_id).try_into().expect("Navigator has one direct scroll area");
        assert_eq!(tree.parent(scroll_id), Some(navigator_id));
        let scroll_node = tree.node(scroll_id).unwrap();
        let scroll = scroll_node.widget().as_any().downcast_ref::<ScrollArea>().unwrap();
        assert_eq!(scroll.supported_scroll_axis(), ScrollAxis::Vertical);

        let body_id = scroll.content();
        assert_eq!(tree.children(scroll_id), [body_id]);
        assert_eq!(tree.parent(body_id), Some(scroll_id));
        let body = tree.node(body_id).unwrap();
        assert!(body.widget().as_any().is::<NavigatorBody<AssetGridSource>>());
        assert_eq!(
            tree.iter_nodes()
                .filter(|(_, node)| node.widget().as_any().is::<NavigatorBody<AssetGridSource>>())
                .count(),
            1
        );
        for node in [scroll_node, body] {
            assert_eq!(node.flex, FlexParams::default());
            assert_eq!(node.z_order, 0);
        }
    }
}
