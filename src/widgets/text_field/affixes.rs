//! HAL101 passive labels share the ordinary field's one value viewport.
//! Layout prepares the complete runs and reservations; paint only consumes them.

use super::*;

#[derive(Default)]
pub(super) struct AffixGeometry {
    pub runs:          Option<Box<AffixRuns>>,
    pub prefix_extent: f32,
    pub suffix_extent: f32,
    pub inset:         f32,
}

pub(super) struct AffixRuns {
    prefix: Option<GlyphRun>,
    suffix: Option<GlyphRun>,
}

impl AffixRuns {
    pub fn measure(pair: &TextAffixes, theme: &crate::core::theme::Theme, engine: &mut dyn TextEngine) -> Option<Self> {
        if pair.is_empty() {
            return None;
        }

        let font = theme.ui_body((theme.typography.font_size - 1.0).max(10.0));
        let run = |engine: &mut dyn TextEngine, text: &str| {
            if text.is_empty() {
                None
            } else {
                let run = font.shape(engine, text);
                (run.width.is_finite() && run.width >= 0.0 && run.ascent.is_finite()).then_some(run)
            }
        };

        Some(Self {
            prefix: run(engine, &pair.prefix),
            suffix: run(engine, &pair.suffix),
        })
    }

    pub fn natural_extent(&self, gap: f32) -> f32 {
        self.prefix.as_ref().map_or(0.0, |run| run.width + gap) + self.suffix.as_ref().map_or(0.0, |run| run.width + gap)
    }
}

impl AffixGeometry {
    pub fn active(&self) -> bool {
        self.runs.is_some()
    }

    /// Ordinary fields own no run storage; an existing allocation survives relayout.
    pub fn install(&mut self, measured: Option<AffixRuns>) {
        match (self.runs.as_mut(), measured) {
            (Some(current), Some(measured)) => **current = measured,
            (None, Some(measured)) => self.runs = Some(Box::new(measured)),
            (_, None) => self.runs = None,
        }
    }

    pub fn prefix(&self) -> Option<&GlyphRun> {
        self.runs.as_deref()?.prefix.as_ref().filter(|_| self.prefix_extent > 0.0)
    }

    pub fn suffix(&self) -> Option<&GlyphRun> {
        self.runs.as_deref()?.suffix.as_ref().filter(|_| self.suffix_extent > 0.0)
    }

    pub fn fit(&mut self, width: f32, padding: f32, icon: f32, gap: f32, caret: f32) {
        self.inset = padding.min((width - caret.max(0.0).min(width)).max(0.0) * 0.5).max(0.0);
        let available = (width - self.inset * 2.0 - icon).max(0.0);
        let capacity = (available - caret.max(0.0).min(available)).max(0.0);
        let runs = self.runs.as_deref();
        let mut prefix = runs.and_then(|runs| runs.prefix.as_ref()).map_or(0.0, |run| run.width + gap);
        let mut suffix = runs.and_then(|runs| runs.suffix.as_ref()).map_or(0.0, |run| run.width + gap);

        // A complete suffix has precedence over a complete prefix under pressure.
        if prefix + suffix > capacity {
            prefix = 0.0;
        }

        if suffix > capacity {
            suffix = 0.0;
        }

        self.prefix_extent = prefix;
        self.suffix_extent = suffix;
    }
}

impl TextField {
    /// Installs passive labels without adding them to the document (HAL101).
    ///
    /// ```
    /// use halcyon::widgets::text_field::{TextAffixes, TextField};
    /// let mut field = TextField::new().with_text("12.5")
    ///     .with_affixes(TextAffixes::new("≈", "ms")?)?;
    /// assert_eq!(field.text(), "12.5");
    /// assert_eq!(field.affixes().suffix, "ms");
    /// assert!(!field.set_affixes(TextAffixes::new("≈", "ms")?)?);
    /// assert!(field.clear_affixes());
    /// # Ok::<(), halcyon::widgets::text_field::TextAffixError>(())
    /// ```
    pub fn with_affixes(mut self, pair: TextAffixes) -> Result<Self, TextAffixError> {
        self.set_affixes(pair)?;

        Ok(self)
    }

    /// Returns the authored pair, including labels omitted by a constrained allocation.
    pub fn affixes(&self) -> &TextAffixes {
        &self.affixes
    }

    /// Atomically replaces a valid pair, preserving the entire editing session.
    /// A changed pair requests local Layout and Paint; an equal pair is inert.
    pub fn set_affixes(&mut self, pair: TextAffixes) -> Result<bool, TextAffixError> {
        pair.validate()?;

        if self.affixes == pair {
            return Ok(false);
        }

        self.affixes = pair;
        self.affix_content_dirty = true;

        Ok(true)
    }

    /// Removes both labels without changing text, selection, history or focus.
    pub fn clear_affixes(&mut self) -> bool {
        if self.affixes.is_empty() {
            return false;
        }

        self.affixes = TextAffixes::default();
        self.affix_content_dirty = true;

        true
    }

    pub(super) fn text_origin_x(&self) -> f32 {
        let inset = if self.affix_geometry.active() { self.affix_geometry.inset } else { self.padding_x };

        inset + self.leading_width + self.affix_geometry.prefix_extent
    }

    pub(super) fn pointer_value_x(&self, local: f32) -> f32 {
        let viewport = self.text_viewport(RectF::new(0.0, 0.0, self.cached_paint_rect_width.get(), 0.0));
        let local = if self.affix_geometry.active() && local >= 0.0 && local < self.cached_paint_rect_width.get() {
            local.clamp(viewport.x, viewport.x + viewport.width)
        } else {
            local
        };

        local - viewport.x
    }

    pub(super) fn paint_affixes(&self, cx: &mut PaintContext, rect: RectF, baseline: f32, layer: u32, disabled_ink: Color) {
        let ink = if self.config.is_enabled { cx.theme.colors.typography.secondary } else { disabled_ink };
        let suffix = self.affix_geometry.suffix();
        for (run, x) in [
            (self.affix_geometry.prefix(), rect.x + self.affix_geometry.inset + self.leading_width),
            (suffix, rect.x + rect.width - self.affix_geometry.inset - suffix.map_or(0.0, |run| run.width)),
        ] {
            if let Some(run) = run {
                let clip = RectF::new(x, rect.y, run.width, rect.height);
                if let Some(clip) = clip.intersection(&rect) {
                    cx.scene.begin_clip(clip, None);
                    cx.text_engine.draw(run, x, baseline - run.ascent, ink, layer, cx.scene);
                    cx.scene.end_clip();
                }
            }
        }
    }
}
