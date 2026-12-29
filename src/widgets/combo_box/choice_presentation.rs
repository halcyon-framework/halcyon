//! SPEC-HAL-421 choice presentation: passive marks copied with an accepted
//! ComboBox projection.
//!
//! Marks describe an existing option; they add neither selection identities nor
//! input targets. The original option label remains the selection/search name.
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

/// Side of the original option label on which a passive mark is placed.
///
/// Relative order is preserved within each side; the disclosure area is separate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceMarkPlacement {
    /// Reserve space before the option label.
    Leading,

    /// Reserve space after the option label.
    Trailing,
}

/// Display contents of a passive mark, with no independent action or focus target.
///
/// The payload is copied with its presentation; it does not replace the option's
/// label or identity in search and resolver input.
#[derive(Clone, Debug, PartialEq)]
pub enum ChoiceMarkPayload {
    /// An icon looked up in the current icon registry.
    Icon(IconId),

    /// A color swatch painted with an ordinary border.
    Swatch(Color),

    /// A textual status shaped with the current option font size.
    Status(String),
}

/// One immutable passive mark with an optional meaningful textual name.
///
/// Use [`Self::meaningful`] when the mark conveys information; decorative marks
/// have no name. Neither form changes the option label or commit semantics.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceMark {
    /// Side used for measuring and painting the mark.
    placement: ChoiceMarkPlacement,

    /// Owned display contents; never a separately routed control.
    payload: ChoiceMarkPayload,

    /// Caller-authored meaning, retained verbatim after nonempty validation.
    name: Option<String>,
}

impl ChoiceMark {
    /// Create an unnamed decorative mark without validating or transforming its payload.
    pub fn decorative(placement: ChoiceMarkPlacement, payload: ChoiceMarkPayload) -> Self {
        Self {
            placement,
            payload,
            name: None,
        }
    }

    /// Create a named mark, retaining the supplied name and payload verbatim.
    ///
    /// # Errors
    ///
    /// Returns [`ChoicePresentationError::EmptyMarkName`] if the name is empty after
    /// trimming. Trimming is only a validation check; the stored name is not trimmed.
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

    /// Return the requested side of the original option label.
    pub fn placement(&self) -> ChoiceMarkPlacement {
        self.placement
    }

    /// Borrow the immutable display payload.
    pub fn payload(&self) -> &ChoiceMarkPayload {
        &self.payload
    }

    /// Borrow the meaningful name, or `None` for a decorative mark.
    ///
    /// This name is distinct from the original label used for selection and search.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// An owned ordered list of passive marks for one offered option.
///
/// An empty or default presentation is text-only. Order within each placement is
/// preserved; measurement gives the original label first claim on available width.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChoiceItemPresentation {
    // Replaced with the option projection, not maintained as domain state.
    marks: Vec<ChoiceMark>,
}

impl ChoiceItemPresentation {
    /// Retain the supplied marks in order without changing their payloads or names.
    pub fn new(marks: Vec<ChoiceMark>) -> Self {
        Self { marks }
    }

    /// Borrow the ordered marks, including marks that may not fit the current allocation.
    pub fn marks(&self) -> &[ChoiceMark] {
        &self.marks
    }
}

/// Refusal of a mark name or rich projection before it replaces the current offer.
///
/// Rich projections require unique real option IDs and associations with existing
/// IDs. Identical repeated associations are accepted; conflicting ones are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChoicePresentationError {
    /// A meaningful mark's name is empty or consists only of whitespace.
    #[error("a meaningful choice mark needs a textual name")]
    EmptyMarkName,

    /// The supplied option ID occurs more than once in a rich projection.
    #[error("duplicate option ID {0:?} in a rich projection")]
    DuplicateOption(OptionId),

    /// An association names an option ID absent from the offered real items.
    #[error("presentation refers to missing option ID {0:?}")]
    MissingOption(OptionId),

    /// Different presentations were associated with the same option ID.
    #[error("conflicting presentations for option ID {0:?}")]
    ConflictingPresentation(OptionId),

    /// The grouped part failed its existing validation; retains that exact cause.
    #[error(transparent)]
    Grouped(#[from] GroupedProjectionError),
}

/// Constructed atomically with the offered snapshot. Row access uses the
/// actual item index; selected access uses the same snapshot's ID index.
pub(super) struct ChoicePresentations {
    /// Copied mark associations indexed by original real-item position.
    pub(super) by_item: Vec<Option<ChoiceItemPresentation>>,

    /// Current option identity to original real-item position.
    indices: HashMap<OptionId, usize>,
}

impl ChoicePresentations {
    /// Validate every identity and association before returning a copied rich presentation.
    pub(super) fn new(items: &[(OptionId, String)], associations: &[(OptionId, ChoiceItemPresentation)]) -> Result<Option<Self>, ChoicePresentationError> {
        // Reject ambiguous real IDs before accepting any association.
        let mut indices = HashMap::with_capacity(items.len());
        for (index, (id, _)) in items.iter().enumerate() {
            if indices.insert(*id, index).is_some() {
                return Err(ChoicePresentationError::DuplicateOption(*id));
            }
        }

        // Equal repeated associations coalesce; missing or conflicting ones refuse.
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

    /// Resolve an identity only within this accepted projection.
    pub(super) fn item_index(&self, id: OptionId) -> Option<usize> {
        self.indices.get(&id).copied()
    }

    /// Borrow a nonempty mark list for an original real-item index.
    pub(super) fn get(&self, index: usize) -> Option<&ChoiceItemPresentation> {
        self.by_item.get(index)?.as_ref().filter(|entry| !entry.marks.is_empty())
    }
}

/// Layout-owned mark widths. Paint uses these widths and current clipping;
/// shaping a status for drawing never changes the allocated text area.
pub(super) struct MeasuredChoiceItem {
    /// Width of the option's original label, in logical units.
    pub(super) label_width: f32,

    /// Logical payload widths in original mark order.
    widths: Vec<f32>,

    /// Font size used for textual status marks.
    font_size: f32,

    /// Logical gap reserved beside each admitted mark.
    gap: f32,

    /// Sum of all mark widths and their gaps.
    total_width: f32,
}

/// Layout allocation for whole marks on each side of the label.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ChoiceMarkSlots {
    /// Logical width reserved before the label.
    pub(super) leading: f32,

    /// Logical width reserved after the label.
    pub(super) trailing: f32,

    /// Number of leading marks admitted in their original order.
    leading_count: usize,

    /// Number of trailing marks admitted in their original order.
    trailing_count: usize,
}

impl ChoiceMarkSlots {
    /// Remove the reserved mark slots from the label's existing content rectangle.
    pub(super) fn label_rect(self, content: RectF) -> RectF {
        RectF::new(content.x + self.leading.min(content.width), content.y, (content.width - self.leading - self.trailing).max(0.0), content.height)
    }
}

impl MeasuredChoiceItem {
    /// Measure all marks with current typography and icon metrics for this layout.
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

    /// Return the uncompressed label-plus-mark width in logical units.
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

    /// Paint only the admitted whole marks under the existing content clip.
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
                        if let Some(definition) = cx.icon_registry.get_for_size(*id, size) {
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
