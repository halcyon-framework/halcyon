//! Prepared range and history glyphs. Paint never queries or mutates a provider.

use super::{
    super::model::{Model, PointField},
    PointColumn,
};
use halcyon::{
    core::{math::RectF, text_engine::GlyphRun, widget::PaintContext},
    widgets::{
        list_view::cell_painter::{CellPainter, DefaultCellPainter},
        tabular_view::{
            column::ColumnId,
            data_adapter::{CellValue, ValueState},
            row::RowId,
        },
    },
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// A point form uses only the existing read-only range/history presentation.
/// Actual editors and input are separate ordinary mounted controls.
pub(crate) struct PointMarks {
    pub id:      halcyon::utils::id::WidgetInternalId,
    pub painter: Rc<PointPainter>,
    pub row:     RowId,
    pub column:  ColumnId,
}

impl halcyon::core::widget::WidgetDowncast for PointMarks {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl halcyon::core::widget::Widget for PointMarks {
    fn id(&self) -> halcyon::utils::id::WidgetInternalId {
        self.id
    }

    fn hit_testable(&self) -> bool {
        false
    }

    fn layout(
        &mut self,
        _: &mut halcyon::core::widget::LayoutContext,
        constraints: halcyon::core::layout::Constraints,
        _: &[halcyon::core::widget_tree::NodeId],
    ) -> halcyon::core::layout::LayoutResult {
        halcyon::core::layout::LayoutResult::fit(constraints.constrain(halcyon::core::math::Size::new(208.0, 24.0)))
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[halcyon::core::widget_tree::NodeId]) {
        // The ListView caller supplies a cell clip. These standalone form marks
        // supply the same bounded scope around their own actual allocation.
        cx.scene.begin_clip(rect, None);
        self.painter
            .paint_cell(cx, rect, self.row, self.column, ValueState::Missing, None, false, cx.theme.typography.font_size, 8.0);
        cx.scene.end_clip();
    }
}

#[derive(PartialEq)]
pub(super) struct Row {
    value:   f32,
    low:     f32,
    high:    f32,
    history: Vec<(f64, f64)>,
    dirty:   bool,
    alarm:   bool,
    current: bool,
}

pub(crate) struct Prepared {
    rows: HashMap<u64, Row>,
}

impl Prepared {
    pub fn changed_rows(&self, next: &Self) -> Vec<u64> {
        next.rows
            .iter()
            .filter_map(|(id, row)| (self.rows.get(id) != Some(row)).then_some(*id))
            .collect()
    }

    pub fn new(model: &Model) -> Self {
        Self {
            rows: model
                .points
                .iter()
                .map(|point| {
                    (
                        point.id.0,
                        Row {
                            value:   point.number(PointField::Value) as f32,
                            low:     point.number(PointField::Low) as f32,
                            high:    point.number(PointField::High) as f32,
                            history: model.point_history(point),
                            dirty:   !point.draft.is_empty() || model.inspector.dirty(point.id),
                            alarm:   point.alarm(),
                            current: model.selected_point == Some(point.id),
                        },
                    )
                })
                .collect(),
        }
    }
}

pub(crate) struct PointPainter {
    pub columns:  HashMap<ColumnId, PointColumn>,
    pub prepared: Rc<RefCell<Prepared>>,
}

impl CellPainter for PointPainter {
    fn paint_cell(
        &self,
        cx: &mut PaintContext,
        rect: RectF,
        row: RowId,
        column: ColumnId,
        value: ValueState<CellValue>,
        shaped: Option<&GlyphRun>,
        selected: bool,
        font_size: f32,
        padding: f32,
    ) {
        let cache = self.prepared.borrow();
        let Some(prepared) = cache.rows.get(&row.raw()) else { return };
        // The application current record is explicit model state. This does not
        // seed framework focus, Capture or an inline editor session.
        if prepared.current && !selected {
            cx.scene.push_rect(rect, cx.theme.colors.list.row_selected, 1, None);
        }

        match self.columns.get(&column) {
            Some(PointColumn::Value) if row.raw() == 4 && prepared.alarm => {
                // Retain the stock value font and contrasting palette ink in
                // both the prepared and fallback routes. The tint belongs only
                // to this actual alarm value, not its unrelated cells.
                cx.scene.push_rect(rect, cx.theme.colors.semantic.warning.with_alpha(0.18), 2, None);
                DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, font_size, padding);
            }

            Some(PointColumn::Range) => {
                let track = RectF::new(rect.x + 10.0, rect.center().y - 5.0, (rect.width - 20.0).max(0.0), 10.0);
                cx.scene
                    .push_rect(track, cx.theme.colors.surfaces.content, halcyon::core::paint::LAYER_CONTENT, None);
                cx.scene
                    .push_border_rect(track, cx.theme.colors.borders.subtle, 1.0, halcyon::core::paint::LAYER_CONTENT + 1, None);
                let span = (prepared.high - prepared.low).max(0.01);
                let domain = (prepared.low - span * 0.2, prepared.high + span * 0.2);
                let x = |value: f32| track.x + 1.0 + ((value - domain.0) / (domain.1 - domain.0)).clamp(0.0, 1.0) * (track.width - 2.0).max(0.0);
                cx.scene.push_rect(
                    RectF::new(x(prepared.low), track.y + 2.0, x(prepared.high) - x(prepared.low), 6.0),
                    cx.theme.colors.typography.muted.with_alpha(0.35),
                    halcyon::core::paint::LAYER_CONTENT + 1,
                    None,
                );
                cx.scene.push_rect(
                    RectF::new((x(prepared.value) - 1.5).clamp(track.x + 1.0, (track.right() - 4.0).max(track.x + 1.0)), rect.center().y - 4.0, 3.0, 8.0),
                    if prepared.alarm { cx.theme.colors.semantic.warning } else { cx.theme.colors.typography.primary },
                    halcyon::core::paint::LAYER_CONTENT + 2,
                    None,
                );
            }

            Some(PointColumn::Trend) => {
                if prepared.history.len() < 2 {
                    return;
                }

                let low = prepared.history.iter().map(|sample| sample.1).fold(f64::INFINITY, f64::min);
                let high = prepared.history.iter().map(|sample| sample.1).fold(f64::NEG_INFINITY, f64::max);
                let span = (high - low).max(0.01);
                let width = (rect.width - 20.0).max(0.0);
                let height = (rect.height - 8.0).max(0.0);
                let color = if prepared.alarm { cx.theme.colors.semantic.warning } else { cx.theme.colors.typography.secondary };
                let start = prepared.history.first().expect("two history samples").0;
                let duration = (prepared.history.last().expect("two history samples").0 - start).max(1.0);
                let mut stroke = Vec::new();
                for pair in prepared.history.windows(2) {
                    let x = rect.x + 10.0 + width * ((pair[0].0 - start) / duration) as f32;
                    let next_x = rect.x + 10.0 + width * ((pair[1].0 - start) / duration) as f32;
                    let y = rect.bottom() - 4.0 - ((pair[0].1 - low) / span) as f32 * height;
                    let next_y = rect.bottom() - 4.0 - ((pair[1].1 - low) / span) as f32 * height;
                    let steps = ((next_x - x).max((next_y - y).abs()).ceil() as usize).max(1);
                    for step in 0..=steps {
                        let t = step as f32 / steps as f32;
                        stroke.push(RectF::new(x + (next_x - x) * t, y + (next_y - y) * t, 1.0, 1.0));
                    }
                }

                cx.scene.push_rect_mesh(&stroke, color, halcyon::core::paint::LAYER_CONTENT);
            }

            _ => {
                if prepared.current && matches!(self.columns.get(&column), Some(PointColumn::Tag)) {
                    cx.scene
                        .push_rect(RectF::new(rect.x, rect.y, 3.0, rect.height), cx.theme.colors.typography.primary, 3, None);
                }

                if prepared.dirty && matches!(self.columns.get(&column), Some(PointColumn::Tag)) {
                    cx.scene
                        .push_rect(RectF::new(rect.x + 1.0, rect.y + 2.0, 3.0, (rect.height - 4.0).max(0.0)), cx.theme.colors.borders.focus, 3, None);
                }

                DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, font_size, padding);
            }
        }
    }
}
