//! Prepared model facts bound to the public immutable range/line presenters.

use super::{
    super::model::{CHANNEL_POINTS, Model, PointField},
    PointColumn,
};
use halcyon::{
    core::{layout::Padding, math::RectF, text_engine::GlyphRun, widget::PaintContext},
    widgets::{
        linear_gauge::{RangeMarkerInk, RangePresentation},
        list_view::cell_painter::{CellPainter, DefaultCellPainter, ValueDirection, ValuePresentation, ValueTone},
        sparkline::{LinePresentation, LineSeries, SeriesInk, SeriesStyle},
        tabular_view::{
            column::ColumnId,
            data_adapter::{CellValue, ValueState},
            row::RowId,
        },
    },
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[derive(Clone, PartialEq)]
struct Row {
    value:       ValuePresentation,
    reading:     Option<f64>,
    unit:        &'static str,
    range:       RangePresentation,
    range_key:   (f64, f64, Option<f64>, bool),
    history:     LinePresentation,
    history_key: (u64, f64, f64, bool),
    dirty:       bool,
    current:     bool,
}

pub(crate) struct Prepared {
    rows:               HashMap<u64, Row>,
    revision:           (u64, u64),
    pub history_builds: u64,
    pub range_builds:   u64,
}

fn padded_domain(low: f64, high: f64) -> (f64, f64) {
    let span = high - low;
    let padding = if span.is_finite() { span.max(0.01) * 0.2 } else { high * 0.2 - low * 0.2 };
    let padded = (low - padding, high + padding);

    // Limits are authoritative. Padding is optional when its endpoints cannot
    // be represented, including ordered limits on opposite finite extremes.
    if padded.0.is_finite() && padded.1.is_finite() && padded.0 < padded.1 {
        padded
    } else {
        (low, high)
    }
}

impl Prepared {
    pub fn new(model: &Model) -> Self {
        let mut prepared = Self {
            rows:           HashMap::new(),
            revision:       (0, 0),
            history_builds: 0,
            range_builds:   0,
        };
        prepared.update(model);
        prepared
    }

    pub fn range(&self, id: u64) -> Option<&RangePresentation> {
        self.rows.get(&id).map(|row| &row.range)
    }
    pub fn line(&self, id: u64) -> Option<&LinePresentation> {
        self.rows.get(&id).map(|row| &row.history)
    }

    pub fn update(&mut self, model: &Model) -> Vec<u64> {
        let revision = (model.data_revision, model.telemetry.revision);
        if self.revision == revision {
            return Vec::new();
        }

        let end = model.telemetry.samples.back().expect("seeded history").seconds;
        let mut next = HashMap::with_capacity(model.points.len());
        let mut changed = Vec::new();
        for point in &model.points {
            let id = point.id.0;
            let old = self.rows.get(&id);
            let alarm = point.alarm();
            let direction = if !alarm {
                ValueDirection::None
            } else if point.value < point.low {
                ValueDirection::Below
            } else {
                ValueDirection::Above
            };
            let reading = point.available.then_some(point.value);
            let tone = if alarm { ValueTone::Warning } else { ValueTone::Neutral };
            let value = if let Some(old) = old.filter(|row| row.reading == reading && row.unit == point.unit && row.value.direction() == direction && row.value.tone() == tone) {
                old.value.clone()
            } else {
                let text = if !point.available {
                    "—".to_owned()
                } else if matches!(point.unit, "°C" | "m³/h") {
                    format!("{:.1}", point.value)
                } else {
                    format!("{:.2}", point.value)
                };
                ValuePresentation::new(text, direction, tone).with_subdued(!point.available)
            };
            let low = point.number(PointField::Low);
            let high = point.number(PointField::High);
            let range_key = (low, high, point.available.then_some(point.value), alarm);
            let range = if let Some(old) = old.filter(|row| row.range_key == range_key) {
                old.range.clone()
            } else {
                self.range_builds += 1;
                RangePresentation::new(padded_domain(low, high), Some((low, high)), range_key.2)
                    .expect("validated point interval")
                    .with_marker_ink(if alarm { RangeMarkerInk::Warning } else { RangeMarkerInk::Primary })
                    .expect("stock marker role")
                    .with_insets(Padding {
                        left:   10.0,
                        right:  10.0,
                        top:    0.0,
                        bottom: 0.0,
                    })
                    .expect("cell range insets")
            };
            let history_key = (model.telemetry.revision, point.signal_origin, point.signal_span, point.available);
            let ink = if alarm { SeriesInk::Warning } else { SeriesInk::Secondary };
            let history = if let Some(old) = old.filter(|row| row.history_key == history_key) {
                if old.history.style().ink == ink {
                    old.history.clone()
                } else {
                    let mut style = old.history.style().clone();
                    style.ink = ink;
                    old.history.restyled(style).expect("stock line ink")
                }
            } else {
                let series = if !point.available {
                    LineSeries::empty()
                } else if let Some(channel) = CHANNEL_POINTS.iter().position(|candidate| *candidate == point.id) {
                    model.telemetry.series[channel].clone()
                } else {
                    LineSeries::new(model.point_history(point)).expect("finite ordered point history")
                };
                self.history_builds += 1;
                LinePresentation::new(
                    series,
                    SeriesStyle {
                        domain: Some((end - 1800.0, end)),
                        width: 1.0,
                        ink,
                        insets: Padding {
                            left:   10.0,
                            right:  10.0,
                            top:    4.0,
                            bottom: 4.0,
                        },
                        ..SeriesStyle::default()
                    },
                )
                .expect("cell line presentation")
            };
            let row = Row {
                value,
                reading,
                unit: point.unit,
                range,
                range_key,
                history,
                history_key,
                dirty: !point.draft.is_empty() || model.inspector.dirty(point.id),
                current: model.selected_point == Some(point.id),
            };
            if old != Some(&row) {
                changed.push(id);
            }
            next.insert(id, row);
        }
        self.rows = next;
        self.revision = revision;
        changed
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
        // Cached decorations never override the table's current admission result.
        if !matches!(&value, ValueState::Ready(_)) {
            DefaultCellPainter.paint_cell(cx, rect, row, column, value, None, selected, font_size, padding);
            return;
        }

        let cache = self.prepared.borrow();
        let Some(prepared) = cache.rows.get(&row.raw()) else {
            DefaultCellPainter.paint_cell(cx, rect, row, column, value, shaped, selected, font_size, padding);
            return;
        };
        if prepared.current && !selected {
            cx.scene.push_rect(rect, cx.theme.colors.list.row_selected, 1, None);
        }
        match self.columns.get(&column) {
            Some(PointColumn::Value) if matches!((&value, prepared.reading),
                (ValueState::Ready(CellValue::Float(actual)), Some(expected)) if *actual == expected)
                || matches!((&value, prepared.reading), (ValueState::Ready(CellValue::Null), None)) => {
                prepared.value.paint(cx, rect, selected, font_size, padding);
            }
            Some(PointColumn::Range) if matches!(&value, ValueState::Ready(CellValue::Null)) => {
                prepared.range.paint(cx, rect, halcyon::core::paint::LAYER_CONTENT);
            }
            Some(PointColumn::Trend) if matches!(&value, ValueState::Ready(CellValue::Null)) => {
                prepared.history.paint(cx, rect, halcyon::core::paint::LAYER_CONTENT);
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
