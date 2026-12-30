use super::*;
use crate::{
    platform::font_manager::DesktopFont,
    widgets::list_view::cell_painter::{CellPainter, DefaultCellPainter, ValueDirection, ValuePresentation, ValueTone},
};

struct Readout {
    column: ColumnId,
    value:  ValuePresentation,
}

impl CellPainter for Readout {
    fn paint_cell(
        &self,
        cx: &mut crate::core::widget::PaintContext,
        rect: RectF,
        row: RowId,
        column: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&crate::core::text_engine::GlyphRun>,
        selected: bool,
        size: f32,
        padding: f32,
    ) {
        if column == self.column && matches!(value, ValueState::Ready(_)) {
            self.value.paint(cx, rect, selected, size, padding);
        } else {
            DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, size, padding);
        }
    }
}

fn find_text<'a>(nodes: &'a [SceneNode], caption: &str) -> Option<&'a crate::core::scene::TextNode> {
    for node in nodes {
        let children: &[SceneNode] = match node {
            SceneNode::Text(text) if text.text == caption => return Some(text),
            SceneNode::Clip(node) => &node.children,
            SceneNode::Scroll(node) => &node.children,
            SceneNode::Layer(node) => &node.children,
            SceneNode::RetainedFragment(node) => &node.children,
            _ => continue,
        };
        if let Some(text) = find_text(children, caption) {
            return Some(text);
        }
    }
    None
}

#[test]
fn stock_value_presentation_uses_the_same_right_aligned_readout_for_independent_table_data() {
    for theme in [Theme::dark(), Theme::light()] {
        for (direction, tone, caption) in [
            (ValueDirection::None, ValueTone::Neutral, "7.125"),
            (ValueDirection::Above, ValueTone::Warning, "▲ 7.125"),
            (ValueDirection::Below, ValueTone::Error, "▼ 7.125"),
        ] {
            let mut f = MountedList::new();
            let column = {
                let list = f
                    .tree
                    .node_mut(f.root)
                    .unwrap()
                    .widget
                    .as_any_mut()
                    .downcast_mut::<ListView<Provider>>()
                    .unwrap();
                let column = list.add_column("Reading", 120.0);
                list.set_cell_painter(Box::new(Readout {
                    column,
                    value: ValuePresentation::new("7.125", direction, tone),
                }));
                column
            };
            f.view_width = 300.0;
            f.tree.mark_layout_dirty(f.root);
            f.tree.mark_layout_dirty(f.body);
            f.settle();
            let frame = f.compose_with_theme(&theme);
            let nodes = f.published_nodes(&frame);
            let text = find_text(&nodes, caption).expect("the actual ListView invokes its stock value presenter");
            let font = theme.ui_text(theme.typography.font_size, if tone == ValueTone::Neutral { DesktopFont::Medium } else { DesktopFont::SemiBold });
            let width = font.measure(&mut f.text, caption).0;
            let core = f.list().test_core_weak().upgrade().unwrap();
            let core = core.borrow();
            let slot = core.cms.hts().column_layout().body_slots().find(|slot| slot.column_id == column).unwrap();
            let expected = slot.x + slot.width - theme.data_view_text_padding();
            assert!((text.position.x + width - expected).abs() < 0.01, "caption end {}, allocated end {expected}", text.position.x + width);
            if tone == ValueTone::Warning {
                assert_eq!(text.color, crate::core::paint::Color::BLACK.into());
            } else if tone == ValueTone::Error {
                assert_eq!(text.color, crate::core::paint::Color::WHITE.into());
            }
        }
    }
}
