//! Passive, projection-owned contents for HAL-421's ordinary choice surface.
use super::GroupedProjectionError;
use crate::{
    core::{
        icon::IconId,
        math::{RectF, snap_to_physical},
        paint::{Color, RoundedCorners, ZIndex},
        text_engine::TextEngine,
        theme::Theme,
        widget::PaintContext,
    },
    model::selection_resolver::OptionId,
};
use std::collections::HashMap;

/// A passive mark's placement relative to the original option label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceMarkPlacement {
    Leading,
    Trailing,
}

/// Display-only data. None of these payloads introduces an input target.
#[derive(Clone, Debug, PartialEq)]
pub enum ChoiceMarkPayload {
    Icon(IconId),
    Swatch(Color),
    Status(String),
}

/// One passive mark, optionally carrying a meaningful textual name.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceMark {
    placement: ChoiceMarkPlacement,
    payload:   ChoiceMarkPayload,
    name:      Option<String>,
}

impl ChoiceMark {
    pub fn decorative(placement: ChoiceMarkPlacement, payload: ChoiceMarkPayload) -> Self {
        Self {
            placement,
            payload,
            name: None,
        }
    }

    pub fn meaningful(placement: ChoiceMarkPlacement, payload: ChoiceMarkPayload, name: impl Into<String>) -> Result<Self, ChoicePresentationError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(ChoicePresentationError::EmptyMarkName);
        }
        Ok(Self {
            placement,
            payload,
            name: Some(name),
        })
    }

    pub fn placement(&self) -> ChoiceMarkPlacement {
        self.placement
    }

    pub fn payload(&self) -> &ChoiceMarkPayload {
        &self.payload
    }

    /// Meaningful names remain distinct from the label used for selection/search.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// Immutable ordered marks supplied with an option projection.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceItemPresentation {
    marks: Vec<ChoiceMark>,
}

impl ChoiceItemPresentation {
    pub fn new(marks: Vec<ChoiceMark>) -> Self {
        Self { marks }
    }

    pub fn marks(&self) -> &[ChoiceMark] {
        &self.marks
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChoicePresentationError {
    #[error("a meaningful choice mark needs a textual name")]
    EmptyMarkName,
    #[error("duplicate option ID {0:?} in a rich projection")]
    DuplicateOption(OptionId),
    #[error("presentation refers to missing option ID {0:?}")]
    MissingOption(OptionId),
    #[error("conflicting presentations for option ID {0:?}")]
    ConflictingPresentation(OptionId),
    #[error(transparent)]
    Grouped(#[from] GroupedProjectionError),
}

/// Constructed atomically with the offered snapshot. Row access uses the
/// actual item index; selected access uses the same snapshot's ID index.
pub(super) struct ChoicePresentations {
    pub(super) by_item: Vec<Option<ChoiceItemPresentation>>,
    indices:            HashMap<OptionId, usize>,
}

impl ChoicePresentations {
    pub(super) fn new(items: &[(OptionId, String)], associations: &[(OptionId, ChoiceItemPresentation)]) -> Result<Option<Self>, ChoicePresentationError> {
        let mut indices = HashMap::with_capacity(items.len());
        for (index, (id, _)) in items.iter().enumerate() {
            if indices.insert(*id, index).is_some() {
                return Err(ChoicePresentationError::DuplicateOption(*id));
            }
        }
        let mut by_item = vec![None; items.len()];
        for (id, presentation) in associations {
            let index = *indices.get(id).ok_or(ChoicePresentationError::MissingOption(*id))?;
            match &by_item[index] {
                Some(previous) if previous != presentation => return Err(ChoicePresentationError::ConflictingPresentation(*id)),
                Some(_) => {}
                None => by_item[index] = Some(presentation.clone()),
            }
        }
        Ok(by_item
            .iter()
            .flatten()
            .any(|entry| !entry.marks.is_empty())
            .then_some(Self { by_item, indices }))
    }

    pub(super) fn item_index(&self, id: OptionId) -> Option<usize> {
        self.indices.get(&id).copied()
    }

    pub(super) fn get(&self, index: usize) -> Option<&ChoiceItemPresentation> {
        self.by_item.get(index)?.as_ref().filter(|entry| !entry.marks.is_empty())
    }
}

/// Layout-owned mark widths. Paint uses these widths and current clipping;
/// shaping a status for drawing never changes the allocated text area.
pub(super) struct MeasuredChoiceItem {
    pub(super) label_width: f32,
    widths:                 Vec<f32>,
    font_size:              f32,
    gap:                    f32,
    total_width:            f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ChoiceMarkSlots {
    pub(super) leading:  f32,
    pub(super) trailing: f32,
    leading_count:       usize,
    trailing_count:      usize,
}

impl ChoiceMarkSlots {
    pub(super) fn label_rect(self, content: RectF) -> RectF {
        RectF::new(content.x + self.leading.min(content.width), content.y, (content.width - self.leading - self.trailing).max(0.0), content.height)
    }
}

impl MeasuredChoiceItem {
    pub(super) fn measure(presentation: &ChoiceItemPresentation, label_width: f32, text: &mut dyn TextEngine, theme: &Theme) -> Self {
        let font_size = theme.typography.font_size;
        let icon_size = theme.geometry.text_field.icon_size;
        let gap = theme.geometry.text_field.padding_x * 0.5;
        let widths: Vec<_> = presentation
            .marks
            .iter()
            .map(|mark| match &mark.payload {
                ChoiceMarkPayload::Icon(_) | ChoiceMarkPayload::Swatch(_) => icon_size,
                ChoiceMarkPayload::Status(value) => text.measure(value, font_size).0,
            })
            .collect();
        let total_width = widths.iter().map(|width| width + gap).sum();
        Self {
            label_width,
            widths,
            font_size,
            gap,
            total_width,
        }
    }

    pub(super) fn preferred_width(&self) -> f32 {
        self.label_width + self.total_width
    }

    /// Give the original label first claim on the content width. Whole marks
    /// that fit retain their order on each side; the disclosure is outside it.
    pub(super) fn fit(&self, presentation: &ChoiceItemPresentation, width: f32, label_width: f32) -> ChoiceMarkSlots {
        let mut slots = ChoiceMarkSlots::default();
        let mut available = (width - label_width).max(0.0);
        for placement in [ChoiceMarkPlacement::Leading, ChoiceMarkPlacement::Trailing] {
            let (occupied, count) = match placement {
                ChoiceMarkPlacement::Leading => (&mut slots.leading, &mut slots.leading_count),
                ChoiceMarkPlacement::Trailing => (&mut slots.trailing, &mut slots.trailing_count),
            };
            for (_, width) in presentation.marks.iter().zip(&self.widths).filter(|(mark, _)| mark.placement == placement) {
                let slot = *width + self.gap;
                if slot > available {
                    break;
                }
                *occupied += slot;
                *count += 1;
                available -= slot;
            }
        }
        slots
    }

    pub(super) fn paint(
        &self,
        cx: &mut PaintContext,
        presentation: &ChoiceItemPresentation,
        content: RectF,
        slots: ChoiceMarkSlots,
        color: Color,
        layer: ZIndex,
    ) {
        if slots.leading_count == 0 && slots.trailing_count == 0 {
            return;
        }
        cx.scene.begin_clip(content, None);
        for (placement, count, mut x) in [
            (ChoiceMarkPlacement::Leading, slots.leading_count, content.x),
            (ChoiceMarkPlacement::Trailing, slots.trailing_count, content.right() - slots.trailing + self.gap),
        ] {
            for (mark, &width) in presentation
                .marks
                .iter()
                .zip(&self.widths)
                .filter(|(mark, _)| mark.placement == placement)
                .take(count)
            {
                let size = width.min(content.height);
                let y = content.y + (content.height - size) * 0.5;
                let mark_x = x + (width - size) * 0.5;
                match &mark.payload {
                    ChoiceMarkPayload::Icon(id) => {
                        if let Some(definition) = cx.icon_registry.get(*id) {
                            cx.scene
                                .push_icon(definition, snap_to_physical(mark_x, cx.scale_factor), snap_to_physical(y, cx.scale_factor), size, color, layer);
                        }
                    }
                    ChoiceMarkPayload::Swatch(value) => {
                        let rect = RectF::new(mark_x, y, size, size);
                        let corners = RoundedCorners::uniform(0.0);
                        cx.scene.push_rect(rect, *value, layer, None);
                        cx.scene
                            .push_border_rounded_rect(rect, cx.theme.colors.borders.strong, cx.one_px(), corners, layer + 1, None);
                    }
                    ChoiceMarkPayload::Status(text) => {
                        let run = cx.text_engine.shape(text, self.font_size);
                        cx.text_engine
                            .draw(&run, x, content.y + (content.height - run.height) * 0.5, color, layer, cx.scene);
                    }
                }
                x += width + self.gap;
            }
        }
        cx.scene.end_clip();
    }
}
