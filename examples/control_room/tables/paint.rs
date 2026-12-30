//! Prepared facts delegate every visible role to stock immutable cell presenters.

use super::*;
use halcyon::{
    core::{math::RectF, text_engine::GlyphRun, widget::PaintContext},
    engines::cell_source::Severity,
    widgets::{
        list_view::cell_painter::{CellCaptionPresentation, CellPainter, DefaultCellPainter, ValuePresentation},
        readout::StatusMarkerPresentation,
    },
};

#[derive(Clone, PartialEq)]
enum Presentation {
    Caption(CellCaptionPresentation),
    Value(ValuePresentation),
}

pub(super) struct Facts {
    entries:  std::rc::Rc<HashMap<RowId, Vec<Entry>>>,
    columns:  Vec<ColumnId>,
    prepared: HashMap<(RowId, ColumnId), (CellValue, Presentation)>,
}

impl Facts {
    pub fn new(entries: std::rc::Rc<HashMap<RowId, Vec<Entry>>>, columns: Vec<ColumnId>) -> Self {
        Self {
            entries,
            columns,
            prepared: HashMap::new(),
        }
    }

    pub fn project(&mut self, model: &Model) -> bool {
        let mut next = HashMap::new();
        for (row, cells) in self.entries.iter() {
            for (index, entry) in cells.iter().enumerate() {
                let Some(value) = entry.value(model) else { continue };
                let presentation = match entry {
                    Entry::Reading {
                        text,
                        direction,
                        tone,
                        subdued,
                        ..
                    } => Presentation::Value(ValuePresentation::new(text.clone(), *direction, *tone).with_subdued(*subdued)),
                    Entry::Number(number) => Presentation::Value(ValuePresentation::new(format!("{number:.2}"), ValueDirection::None, ValueTone::Neutral)),
                    Entry::GoalReading { current, limit, at_least } => {
                        let Some(comparison) = super::super::model::compare_goal(model, *current, *limit, *at_least) else {
                            continue;
                        };
                        let met = comparison == super::super::model::GoalComparison::Met;
                        Presentation::Value(ValuePresentation::new(
                            format!("{:.1} Gy", model.fields[current].value.number()),
                            match comparison {
                                super::super::model::GoalComparison::Met => ValueDirection::None,
                                super::super::model::GoalComparison::Below => ValueDirection::Below,
                                super::super::model::GoalComparison::Above => ValueDirection::Above,
                            },
                            if met { ValueTone::Neutral } else { ValueTone::Warning },
                        ))
                    }
                    Entry::GoalResult { current, limit, at_least } => {
                        let Some(comparison) = super::super::model::compare_goal(model, *current, *limit, *at_least) else {
                            continue;
                        };
                        let met = comparison == super::super::model::GoalComparison::Met;
                        let marker = StatusMarkerPresentation::new(if met { Severity::Success } else { Severity::Warning }).with_outline(!met);
                        Presentation::Caption(CellCaptionPresentation::new(if met { "Met" } else { "Not met" }).with_leading(CellCaptionMark::Status(marker)))
                    }
                    Entry::Caption { text, ink, mark } => {
                        let caption = CellCaptionPresentation::new(text.clone()).with_ink(*ink);
                        Presentation::Caption(if let Some(mark) = mark { caption.with_leading(*mark) } else { caption })
                    }
                    Entry::Text(text) => Presentation::Caption(CellCaptionPresentation::new(text.clone())),
                    Entry::GoalLimit { .. } => {
                        let CellValue::String(text) = &value else { continue };
                        Presentation::Value(ValuePresentation::new(text.clone(), ValueDirection::None, ValueTone::Neutral))
                    }
                    _ => continue,
                };
                next.insert((*row, self.columns[index]), (value, presentation));
            }
        }
        if next == self.prepared {
            return false;
        }
        self.prepared = next;
        true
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
        rect: RectF,
        row: RowId,
        column: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&GlyphRun>,
        selected: bool,
        size: f32,
        padding: f32,
    ) {
        let facts = self.facts.borrow();
        if let ValueState::Ready(actual) = &value {
            if let Some((_, presentation)) = facts.prepared.get(&(row, column)).filter(|(expected, _)| actual == expected) {
                match presentation {
                    Presentation::Caption(caption) => caption.paint(cx, rect, selected, size, padding),
                    Presentation::Value(value) => value.paint(cx, rect, selected, size, padding),
                }
                return;
            }
        }
        DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, size, padding);
    }
}
