//! Typed table decorations are prepared from authored entries outside Paint.

use super::*;
use halcyon::{
    core::{math::RectF, text_engine::GlyphRun, widget::PaintContext},
    widgets::list_view::cell_painter::{CellPainter, DefaultCellPainter},
};

#[derive(Clone, Copy)]
enum GoalCell {
    Current,
    Result,
}

pub(super) struct Facts {
    goals: Vec<(FieldKey, FieldKey, bool)>,
    cells: HashMap<(u64, ColumnId), (usize, GoalCell)>,
    met:   Vec<bool>,
}

impl Facts {
    pub fn new(rows: &[Vec<Entry>], columns: &[ColumnId]) -> Self {
        let mut result = Self {
            goals: Vec::new(),
            cells: HashMap::new(),
            met:   Vec::new(),
        };
        for (row, entries) in rows.iter().enumerate() {
            for (column, entry) in entries.iter().enumerate() {
                let key = (row as u64 + 1, columns[column]);
                match entry {
                    Entry::GoalCurrent { current, limit, at_least } | Entry::GoalResult { current, limit, at_least } => {
                        let index = result.goals.len();
                        result.goals.push((*current, *limit, *at_least));
                        result
                            .cells
                            .insert(key, (index, if matches!(entry, Entry::GoalCurrent { .. }) { GoalCell::Current } else { GoalCell::Result }));
                    }

                    _ => {}
                }
            }
        }

        result.met.resize(result.goals.len(), false);

        result
    }

    pub fn project(&mut self, model: &super::super::model::Model) {
        for (index, (key, limit, at_least)) in self.goals.iter().enumerate() {
            let value = model.fields[key].value.number();
            let limit = model.fields[limit].value.number();
            self.met[index] = if *at_least { value >= limit } else { value <= limit };
        }
    }
}

pub(super) struct Painter {
    facts: std::rc::Rc<std::cell::RefCell<Facts>>,
}

impl Painter {
    pub fn new(facts: std::rc::Rc<std::cell::RefCell<Facts>>) -> Self {
        Self { facts }
    }
}

impl CellPainter for Painter {
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        mut rect: RectF,
        row: RowId,
        column: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&GlyphRun>,
        selected: bool,
        size: f32,
        padding: f32,
    ) {
        let facts = self.facts.borrow();
        let key = (row.raw(), column);
        if let Some((index, role)) = facts.cells.get(&key) {
            let met = facts.met[*index];
            match role {
                GoalCell::Current if !met => {
                    cx.scene.push_rect(rect, cx.theme.colors.semantic.warning.with_alpha(0.22), 2, None);
                }

                GoalCell::Result => {
                    let color = if met { cx.theme.colors.semantic.success } else { cx.theme.colors.semantic.warning };
                    let mark = RectF::new(rect.x + 8.0, rect.center().y - 4.0, 8.0, 8.0);
                    cx.scene.push_rect(mark, color, 3, None);
                    if !met {
                        cx.scene
                            .push_rect(RectF::new(mark.x + 1.0, mark.y + 1.0, 6.0, 6.0), cx.theme.colors.list.row_background, 4, None);
                    }

                    rect.x += 16.0;
                    rect.width = (rect.width - 16.0).max(0.0);
                }

                _ => {}
            }
        }

        DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, size, padding);
    }
}
