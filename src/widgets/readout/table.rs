//! One resolved geometry and text basis for ordinary and explicitly dense tables.

use super::*;
use crate::{core::paragraph::TextAlign, widgets::list_view::cell_painter::ValuePresentation};

#[cfg(test)]
mod tests;

pub(super) fn text_origin(rect: RectF, width: f32, alignment: TextAlign) -> f32 {
    match alignment {
        TextAlign::Right => rect.right() - width,
        TextAlign::Center => rect.center().x - width / 2.0,
        TextAlign::Left => rect.x,
    }
}

impl ReadoutColumn {
    /// Declare a numeric column, including trailing-aligned heading and values.
    /// This does not parse cell strings or infer units.
    pub fn numeric(title: impl Into<String>, width: f32) -> Self {
        Self {
            title: title.into(),
            width,
            numeric: true,
        }
    }
}

impl ReadoutCell {
    /// Supply an authored numeric reading using the stock ValuePresentation roles.
    /// Direction, precision and semantic material stay independent of adjacent cells.
    pub fn reading(value: ValuePresentation) -> Self {
        Self {
            text:    value.display_text().to_owned(),
            strong:  true,
            reading: Some(value),
        }
    }
}

pub(super) struct TableGeometry {
    columns: Vec<(f32, f32)>,
    header:  f32,
    row:     f32,
    dense:   bool,
}

struct TableTextRegion<'a> {
    key:       u64,
    rect:      RectF,
    text:      &'a str,
    font:      UiText,
    alignment: TextAlign,
    numeric:   Option<ValueDirection>,
}

impl TableGeometry {
    pub fn height(&self, count: usize) -> f32 {
        self.header + self.row * count as f32 + if self.dense { 0.0 } else { 2.0 }
    }

    fn cell(&self, column: usize, row: Option<usize>) -> RectF {
        let (x, width) = self.columns[column];
        let (y, height) = row.map_or((0.0, self.header), |row| (self.header + row as f32 * self.row + if self.dense { 0.0 } else { 1.0 }, self.row));
        RectF::new(x, y, width, height)
    }

    fn text(&self, cell: RectF, header: bool) -> RectF {
        if self.dense {
            let inset = 6.0_f32.min(cell.width * 0.5).max(0.0);
            RectF::new(cell.x + inset, cell.y, (cell.width - inset * 2.0).max(0.0), cell.height)
        } else {
            let y = if header { 3.0 } else { 2.0 };
            RectF::new(cell.x, cell.y + y, (cell.width - 4.0).max(0.0), (cell.height - 2.0 * y).max(0.0))
        }
    }
}

impl ReadoutTable {
    /// Opt in to the stock density recipe with no external gutter.
    ///
    /// ```
    /// use halcyon::{core::theme::DensityMode, widgets::{readout::{ReadoutTable, ReadoutColumn, ReadoutCell},
    ///     list_view::cell_painter::{ValuePresentation, ValueDirection, ValueTone}}};
    /// let table = ReadoutTable::new(vec![ReadoutColumn::new("Channel", 120.0), ReadoutColumn::numeric("Reading", 80.0)],
    ///     vec![vec![ReadoutCell::plain("Station C"), ReadoutCell::reading(ValuePresentation::new("18.2", ValueDirection::Above, ValueTone::Warning))]])
    ///     .with_density(DensityMode::Compact);
    /// ```
    pub fn with_density(mut self, density: crate::core::theme::DensityMode) -> Self {
        self.density = Some(density);
        self.row_height = crate::core::theme::Theme::dark_with_density(density).list_geom.row_height;
        self
    }

    pub(super) fn table_geometry(&self, width: f32) -> TableGeometry {
        let dense = self.density.is_some();
        let padding = if dense { 0.0 } else { 8.0 };
        let total: f32 = self.columns.iter().map(|column| column.width.max(0.0)).sum();
        let available = (width - 2.0 * padding).max(0.0);
        let scale = if total > 0.0 && total.is_finite() {
            (available / total).max(if dense { 0.0 } else { 0.35 })
        } else {
            0.0
        };
        let mut x = padding;
        let columns = self
            .columns
            .iter()
            .map(|column| {
                let width = if column.width.is_finite() { (column.width * scale).max(0.0) } else { 0.0 };
                let result = (x, width);
                x += width;
                result
            })
            .collect();
        TableGeometry {
            columns,
            header: if dense { self.row_height } else { 24.0 },
            row: self.row_height,
            dense,
        }
    }

    fn region(&self, geometry: &TableGeometry, column: usize, row: Option<usize>) -> TableTextRegion<'_> {
        let cell = geometry.cell(column, row);
        let text_rect = geometry.text(cell, row.is_none());
        let (text, font) = if let Some(row) = row {
            let cell = &self.rows[row][column];
            let font = if let Some(value) = &cell.reading {
                self.value_fonts[usize::from(value.font_role() == DesktopFont::SemiBold)]
            } else {
                self.cell_font
            };
            (&cell.text, font)
        } else {
            (&self.columns[column].title, self.header_font)
        };
        let key = readout_table_key(usize::from(row.is_some()), row.unwrap_or(0), column);
        TableTextRegion {
            key,
            rect: text_rect,
            text,
            font,
            alignment: if self.columns[column].numeric { TextAlign::Right } else { TextAlign::Left },
            numeric: row.and_then(|row| self.rows[row][column].reading.as_ref().map(ValuePresentation::direction)),
        }
    }

    pub(super) fn resolved_region_matching(&self, mut matches: impl FnMut(u64, RectF) -> bool) -> Option<ReadoutTextRegion> {
        let geometry = self.table_geometry(self.layout_size.width);
        let allocation = RectF::new(0.0, 0.0, self.layout_size.width, self.layout_size.height);
        for row in std::iter::once(None).chain((0..self.rows.len()).map(Some)) {
            let count = row.map_or(self.columns.len(), |row| self.rows[row].len().min(self.columns.len()));
            for column in 0..count {
                let key = readout_table_key(usize::from(row.is_some()), row.unwrap_or(0), column);
                let rect = geometry.text(geometry.cell(column, row), row.is_none());
                if let Some(visible) = rect.intersection(&allocation) {
                    if matches(key, visible) {
                        let source = self.region(&geometry, column, row);
                        let mut region = ReadoutTextRegion::new(source.key, source.rect, source.text, source.font, self.overflow);
                        region.alignment = source.alignment;
                        region.numeric = source.numeric;
                        return Some(region);
                    }
                }
            }
        }
        None
    }

    pub(super) fn paint_resolved_table(&self, cx: &mut PaintContext, rect: RectF) {
        if rect.width <= 0.0 || rect.height <= 0.0 || ![rect.x, rect.y, rect.right(), rect.bottom()].into_iter().all(f32::is_finite) {
            return;
        }
        let geometry = self.table_geometry(rect.width);
        let colors = &cx.theme.colors;
        let rule_x = rect.x + if geometry.dense { 0.0 } else { 1.0 };
        let rule_width = (rect.width - if geometry.dense { 0.0 } else { 2.0 }).max(0.0);
        cx.scene.begin_clip(rect, None);
        cx.scene.push_rect(rect, colors.surfaces.base0, 1, None);
        readout_border(cx, rect, colors.borders.subtle, 4);
        let header = RectF::new(
            rect.x + if geometry.dense { 0.0 } else { 1.0 },
            rect.y + if geometry.dense { 0.0 } else { 1.0 },
            (rect.width - if geometry.dense { 0.0 } else { 2.0 }).max(0.0),
            geometry.header,
        );
        cx.scene.push_rect(header, colors.surfaces.level2, 2, None);
        readout_horizontal_rule(cx, rule_x, rect.y + geometry.header - if geometry.dense { 1.0 } else { 0.0 }, rule_width, colors.borders.default, 4);
        for row in std::iter::once(None).chain((0..self.rows.len()).map(Some)) {
            let count = row.map_or(self.columns.len(), |row| self.rows[row].len().min(self.columns.len()));
            if let Some(index) = row {
                let y = rect.y + geometry.header + index as f32 * geometry.row + if geometry.dense { 0.0 } else { 1.0 };
                let fill = if index % 2 == 0 { colors.surfaces.level1 } else { colors.surfaces.base0 };
                cx.scene
                    .push_rect(RectF::new(rect.x + 1.0, y, (rect.width - 2.0).max(0.0), geometry.row), fill, 1, None);
                readout_horizontal_rule(cx, rule_x, y + geometry.row - 1.0, rule_width, colors.borders.subtle, if geometry.dense { 4 } else { 3 });
            }
            for column in 0..count {
                let mut region = self.region(&geometry, column, row);
                let local = geometry.cell(column, row);
                let cell_rect = RectF::new(rect.x + local.x, rect.y + local.y, local.width, local.height);
                region.rect.x += rect.x;
                region.rect.y += rect.y;
                let mut ink = if row.is_some_and(|row| self.rows[row][column].strong) || (row.is_none() && !geometry.dense) {
                    colors.typography.primary
                } else {
                    colors.typography.secondary
                };
                if let Some(value) = row.and_then(|row| self.rows[row][column].reading.as_ref()) {
                    let (face, color) = value.colors(cx.theme, false);
                    if let Some(face) = face {
                        cx.scene.push_rect(cell_rect, face, 2, None);
                    }
                    ink = color;
                }
                draw_region(cx, &region, self.overflow, ink, self.selection_for_key(region.key), geometry.dense);
                if geometry.dense {
                    cx.scene
                        .push_rect(RectF::new(cell_rect.right() - 1.0, cell_rect.y, 1.0, cell_rect.height), colors.borders.subtle, 4, None);
                }
            }
        }
        cx.scene.end_clip();
    }
}

fn draw_region(
    cx: &mut PaintContext,
    region: &TableTextRegion<'_>,
    overflow: ReadoutTextOverflow,
    ink: Color,
    selection: Option<&ReadOnlyTextSelection>,
    stock: bool,
) {
    if let Some(direction) = region.numeric {
        let fitted = fit_readout_text_measured(region.text, region.rect.width, overflow, |candidate, source_len| {
            numeric::PreparedNumeric::shape(cx.text_engine, candidate, region.font, direction, source_len).width
        });
        let run = numeric::PreparedNumeric::shape(cx.text_engine, &fitted.display, region.font, direction, fitted.source_len);
        let baseline = if stock {
            region.rect.y
                + crate::core::text_engine::compute_control_text_baseline_y(
                    region.rect.height,
                    run.metrics.ascent,
                    run.metrics.descent,
                    cx.theme.typography.baseline_offset,
                )
        } else {
            region.rect.y + ((region.rect.height - run.value.height) * 0.5).max(0.0) + run.value.ascent
        };
        let x = text_origin(region.rect, run.width, region.alignment);
        let selected = selection.filter(|selection| selection.has_selection()).map(ReadOnlyTextSelection::range);
        cx.scene.begin_clip(region.rect, None);
        run.paint(cx, x, baseline, ink, selected, crate::core::paint::LAYER_CONTENT + 1);
        cx.scene.end_clip();

        return;
    }

    let fitted = fit_readout_text(cx.text_engine, region.text, region.font, region.rect.width, overflow);
    let run = region.font.shape(cx.text_engine, &fitted.display);
    let spans = selection
        .filter(|selection| selection.has_selection())
        .map(|selection| {
            let (start, end) = selection.range();
            selection_spans(&run, start.min(fitted.source_len), end.min(fitted.source_len), run.height, 0.0, cx.theme.text_selection_color())
        })
        .unwrap_or_default();
    let y = if stock {
        let metrics = region.font.run_metrics(cx.text_engine, &run, None).unwrap_or_else(|_| run.metrics());
        region.rect.y
            + crate::core::text_engine::compute_control_text_baseline_y(
                region.rect.height,
                metrics.ascent,
                metrics.descent,
                cx.theme.typography.baseline_offset,
            )
            - run.ascent
    } else {
        region.rect.y + ((region.rect.height - run.height) * 0.5).max(0.0)
    };
    let x = text_origin(region.rect, run.width, region.alignment);
    cx.scene.begin_clip(region.rect, None);
    cx.text_engine
        .draw_with_backgrounds(&run, x, y, ink, spans, crate::core::paint::LAYER_CONTENT + 1, cx.scene);
    cx.scene.end_clip();
}
