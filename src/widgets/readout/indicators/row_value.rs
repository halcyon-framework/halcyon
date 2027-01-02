//! Measured scalar rows, sharing the stock numeric face with prepared cells.

use super::*;

impl ValueReadout {
    /// Use a body-sized trailing reading with a separately measured optional unit.
    /// The existing three large sizes remain unchanged without this option.
    ///
    /// ```
    /// use halcyon::widgets::readout::{ValueReadout, ValueDirection, ValueEmphasis};
    /// let mut value = ValueReadout::new("18.20", "kPa").unwrap().with_row();
    /// assert!(value.set_direction(ValueDirection::Below));
    /// assert!(!value.set_direction(ValueDirection::Below));
    /// value.set_emphasis(ValueEmphasis::Warning);
    /// let keyed = ValueReadout::new("241", "rpm").unwrap()
    ///     .with_row_caption("Auxiliary drive").unwrap();
    /// assert_eq!(keyed.row_caption(), Some("Auxiliary drive"));
    /// ```
    pub fn with_row(mut self) -> Self {
        self.row = true;
        self
    }

    /// Reserve a trailing unit column in the row arrangement, even without a unit.
    ///
    /// The column is at least 44 logical pixels, expanding for actual unit text.
    /// A present value keeps its six-pixel gap to that column. Empty units are
    /// never shaped or painted. This option does not select row mode and has no
    /// effect on non-row displays; use with [`Self::with_row`] or
    /// [`Self::with_row_caption`]. Without it, an absent unit reserves no space.
    pub fn with_unit_column(mut self) -> Self {
        self.unit_column = true;
        self
    }

    /// Add a separately authored key and one bottom seam to the row treatment.
    pub fn with_row_caption(mut self, key: impl Into<String>) -> Result<Self, ReadoutContentError> {
        let key = key.into();
        validate_text(&key)?;
        self.row = true;
        self.row_caption = Some(key);
        Ok(self)
    }

    /// The complete retained key, without any fitting or inferred meaning.
    pub fn row_caption(&self) -> Option<&str> {
        self.row_caption.as_deref()
    }

    /// Whether this scalar uses the dense row arrangement.
    pub fn is_row(&self) -> bool {
        self.row
    }

    /// Change the independent directional cue without changing the value.
    pub fn set_direction(&mut self, direction: ValueDirection) -> bool {
        if !self.presentation.set_direction(direction) {
            return false;
        }
        self.content_dirty = true;
        true
    }

    /// The authored cue, independent of tone, priority and the value string.
    pub fn direction(&self) -> ValueDirection {
        self.presentation.direction()
    }

    fn row_unit_slot(&self, runs: &ValueReadoutRuns, available_width: f32) -> (f32, f32) {
        let present = self.unit_column || runs.unit.is_some();
        let width = if self.unit_column {
            runs.unit.as_ref().map_or(44.0, |run| run.run.width.max(44.0))
        } else {
            runs.unit.as_ref().map_or(0.0, |run| run.run.width + 6.0)
        };
        let width = width.min(available_width);
        let gap = if present && runs.value.is_some() { 6.0_f32.min((available_width - width).max(0.0)) } else { 0.0 };
        (width, gap)
    }

    pub(super) fn layout_row(&mut self, cx: &mut LayoutContext, constraints: Constraints) -> LayoutResult {
        let runs = self.runs(cx.theme, cx.text_engine);
        let (ascent, descent) = runs.common_metrics();
        let value = runs.value.as_ref().map_or(0.0, |run| run.run.width + 12.0);
        let (unit, gap) = self.row_unit_slot(&runs, f32::INFINITY);
        let key = runs.key.as_ref().map_or(0.0, |run| run.run.width + 6.0);
        let seam = if self.row_caption.is_some() { 1.0 } else { 0.0 };
        let height = (ascent + descent + 2.0 * cx.theme.typography.baseline_offset.abs() + seam).max((cx.theme.list_geom.row_height - 2.0).max(0.0));
        self.fixed = constraints.min_width == constraints.max_width && constraints.min_height == constraints.max_height;
        self.content_dirty = false;
        LayoutResult::fit(constraints.constrain(Size::new(key + value + gap + unit, height)))
    }

    pub(super) fn paint_row(&self, cx: &mut PaintContext, rect: RectF) {
        if rect.width <= 0.0 || rect.height <= 0.0 || ![rect.x, rect.y, rect.right(), rect.bottom()].into_iter().all(f32::is_finite) {
            return;
        }
        let runs = self.runs(cx.theme, cx.text_engine);
        let (ascent, descent) = runs.common_metrics();
        let (unit_width, gap) = self.row_unit_slot(&runs, rect.width);
        let available = (rect.width - unit_width - gap).max(0.0);
        let width = if self.row_caption.is_some() {
            runs.value.as_ref().map_or(0.0, |run| (run.run.width + 12.0).min(available))
        } else {
            available
        };
        let seam = if self.row_caption.is_some() { 1.0_f32.min(rect.height) } else { 0.0 };
        let content_height = (rect.height - seam).max(0.0);
        let baseline = rect.y + compute_control_text_baseline_y(content_height, ascent, descent, cx.theme.typography.baseline_offset);
        let value_rect = RectF::new(rect.right() - unit_width - gap - width, rect.y, width, content_height);
        let key_rect = RectF::new(rect.x, rect.y, (value_rect.x - rect.x - 6.0).max(0.0), content_height);
        let unit_rect = RectF::new(rect.right() - unit_width, rect.y, unit_width, content_height);
        cx.scene.begin_clip(rect, None);
        if let Some(key) = runs.key
            && key_rect.width > 0.0
        {
            cx.scene.begin_clip(key_rect, None);
            cx.scene
                .push_text_with_backgrounds(&key.run, key_rect.x, baseline - key.run.ascent, cx.theme.colors.typography.secondary, vec![], 3, None);
            cx.scene.end_clip();
        }
        if let Some(value) = runs.value {
            self.presentation
                .paint_prepared(cx, value_rect, false, 6.0, &value.run, baseline, Some(cx.theme.colors.typography.primary));
        }
        if let Some(unit) = runs.unit
            && unit_rect.width > 0.0
        {
            cx.scene.begin_clip(unit_rect, None);
            cx.scene
                .push_text_with_backgrounds(&unit.run, unit_rect.x, baseline - unit.run.ascent, cx.theme.colors.typography.secondary, vec![], 3, None);
            cx.scene.end_clip();
        }
        if seam > 0.0 {
            cx.scene
                .push_rect(RectF::new(rect.x, rect.bottom() - seam, rect.width, seam), cx.theme.colors.borders.subtle, 1, None);
        }
        cx.scene.end_clip();
    }
}
