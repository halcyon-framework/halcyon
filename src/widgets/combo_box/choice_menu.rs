//! Copied popup-only menu metadata and its single display-row basis.

use super::{ChoiceDisplayRow, ComboBox, CompositeEditOutcome, CompositeEditReply, HostSelectedOption, OptionId, OptionSnapshot, ROW_HEIGHT};
use std::collections::HashSet;

/// One authored popup row. Only `Item` supplies a real resolver identity.
/// Labels and passive details are copied by [`ComboBox::set_menu_projection`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceMenuRow<'a> {
    /// An ordinary offered option; `trailing` is popup-only display text.
    Item {
        id:       OptionId,
        label:    &'a str,
        trailing: Option<&'a str>,
    },
    /// An unavailable display row with no identity or activation.
    Unavailable { label: &'a str },
    /// An inert six-pixel divider interval between display rows.
    Separator,
}

/// A refused menu projection. Validation completes before replacing the offer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ChoiceMenuError {
    /// A menu needs a positive visible-row bound.
    #[error("menu capacity must be positive")]
    ZeroCapacity,
    /// At least one real option is required.
    #[error("menu needs a real option")]
    NoItems,
    /// Real identities must be unique; duplicate captions remain legal.
    #[error("duplicate menu option {0:?}")]
    DuplicateOption(OptionId),
    /// An unavailable row needs visible authored content.
    #[error("unavailable menu label must not be empty")]
    EmptyUnavailable,
    /// A separator cannot lead, trail or immediately follow another separator.
    #[error("invalid menu separator position")]
    InvalidSeparator,
}

pub(super) struct MenuSlot {
    pub item:        Option<usize>,
    pub unavailable: Option<String>,
    pub trailing:    Option<String>,
    pub top:         f32,
    pub separator:   bool,
}

pub(super) struct MenuProjection {
    pub slots: Vec<MenuSlot>,
    item_rows: Vec<usize>,
}

impl MenuProjection {
    fn copy(rows: &[ChoiceMenuRow<'_>], capacity: usize) -> Result<OptionSnapshot, ChoiceMenuError> {
        if capacity == 0 {
            return Err(ChoiceMenuError::ZeroCapacity);
        }
        let mut ids = HashSet::new();
        let mut items = Vec::new();
        let mut slots = Vec::new();
        let mut item_rows = Vec::new();
        let mut separator = false;
        let mut top = 0.0;
        for row in rows {
            if matches!(row, ChoiceMenuRow::Separator) {
                if slots.is_empty() || separator {
                    return Err(ChoiceMenuError::InvalidSeparator);
                }
                separator = true;
                continue;
            }
            let (item, unavailable, trailing) = match *row {
                ChoiceMenuRow::Item { id, label, trailing } => {
                    if !ids.insert(id) {
                        return Err(ChoiceMenuError::DuplicateOption(id));
                    }
                    let item = items.len();
                    items.push((id, label.to_owned()));
                    item_rows.push(slots.len());
                    (Some(item), None, trailing.map(str::to_owned))
                }
                ChoiceMenuRow::Unavailable { label } => {
                    if label.is_empty() {
                        return Err(ChoiceMenuError::EmptyUnavailable);
                    }
                    (None, Some(label.to_owned()), None)
                }
                ChoiceMenuRow::Separator => unreachable!(),
            };
            if separator {
                top += 6.0;
            }
            slots.push(MenuSlot {
                item,
                unavailable,
                trailing,
                top,
                separator,
            });
            top += ROW_HEIGHT;
            separator = false;
        }
        if separator {
            return Err(ChoiceMenuError::InvalidSeparator);
        }
        if items.is_empty() {
            return Err(ChoiceMenuError::NoItems);
        }
        Ok(OptionSnapshot {
            items,
            groups: None,
            presentations: None,
            menu: Some(Self { slots, item_rows }),
            match_ranges: Vec::new(),
            highlight_hint: None,
            min_visible_rows: 0,
            max_visible_rows: capacity,
        })
    }

    pub fn row_count(&self) -> usize {
        self.slots.len()
    }
    pub fn row(&self, row: usize) -> Option<ChoiceDisplayRow> {
        self.slots.get(row)?.item.map(ChoiceDisplayRow::Item)
    }
    pub fn item_row(&self, item: usize) -> usize {
        self.item_rows[item]
    }
    pub fn origin(&self, first: usize) -> f32 {
        // A divider separates two displayed rows, never the window's first row.
        self.slots.get(first).map_or(0.0, |slot| slot.top)
    }
    pub fn offset(&self, first: usize, row: usize) -> f32 {
        4.0 + self.slots[row].top - self.origin(first)
    }
    pub fn height(&self, first: usize, count: usize) -> f32 {
        if count == 0 {
            return 0.0;
        }
        self.slots
            .get(first + count - 1)
            .map_or(0.0, |last| 8.0 + last.top + ROW_HEIGHT - self.origin(first))
    }
}

impl ComboBox {
    /// Install one complete copied menu offer, preserving the current editor and
    /// selection policy. Only real items enter resolver/search/native offers.
    /// Details, unavailable rows and dividers apply to popup presentation only.
    /// Mounted callers must report ordinary Layout invalidation after success.
    ///
    /// # Errors
    /// Returns [`ChoiceMenuError`] without replacing any previous snapshot for
    /// zero capacity, no items, duplicate IDs, empty unavailable labels or an
    /// invalid separator position. Duplicate captions are accepted.
    pub fn set_menu_projection(&mut self, rows: &[ChoiceMenuRow<'_>], max_visible_rows: usize) -> Result<(), ChoiceMenuError> {
        let snapshot = MenuProjection::copy(rows, max_visible_rows)?;
        self.replace_snapshot(snapshot);
        Ok(())
    }

    pub(super) fn menu_active(&self) -> bool {
        self.desktop_menu_layout || self.snapshot.menu.is_some()
    }
    pub(super) fn menu_row_offset(&self, first: usize, row: usize) -> f32 {
        self.snapshot
            .menu
            .as_ref()
            .map_or(4.0 + (row - first) as f32 * ROW_HEIGHT, |menu| menu.offset(first, row))
    }
    pub(super) fn menu_height(&self, first: usize, count: usize) -> f32 {
        if count == 0 {
            return 0.0;
        }
        self.snapshot
            .menu
            .as_ref()
            .map_or(8.0 + count as f32 * ROW_HEIGHT, |menu| menu.height(first, count))
    }
    pub(super) fn popup_scroll_offset(&self, row: usize) -> f32 {
        if self.menu_active() {
            self.snapshot.menu.as_ref().map_or(row as f32 * ROW_HEIGHT, |menu| menu.origin(row))
        } else {
            row as f32 * ROW_HEIGHT
        }
    }
    pub(super) fn popup_scroll_row_at(&self, offset: f32, max: usize) -> usize {
        if !self.menu_active() {
            return (offset / ROW_HEIGHT).round().clamp(0.0, max as f32) as usize;
        }
        let (mut low, mut high) = (0, max);
        while low < high {
            let mid = low + (high - low).div_ceil(2);
            if self.popup_scroll_offset(mid) <= offset {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        if low < max && offset - self.popup_scroll_offset(low) > self.popup_scroll_offset(low + 1) - offset {
            low + 1
        } else {
            low
        }
    }
    pub(super) fn menu_row_at_offset(&self, first: usize, count: usize, y: f32, revealed_height: f32) -> Option<ChoiceDisplayRow> {
        // Binary search the prepared monotonic row starts. Dividers and padding
        // remain outside every row; a partially revealed row has no target.
        let (mut low, mut high) = (first, first + count);
        while low < high {
            let mid = low + (high - low) / 2;
            if self.menu_row_offset(first, mid) <= y {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let row = low.checked_sub(1)?;
        if row < first {
            return None;
        }
        let top = self.menu_row_offset(first, row);
        (y < top + ROW_HEIGHT && top + ROW_HEIGHT <= revealed_height - 1.0)
            .then(|| self.snapshot.display_row(row))
            .flatten()
    }

    pub(crate) fn composite_selection_caption(&self, id: OptionId) -> Result<String, CompositeEditOutcome> {
        if self.text_input_enabled {
            return Err(CompositeEditOutcome::Unavailable);
        }
        let mut offered = self.snapshot.items.iter().filter(|(candidate, _)| *candidate == id);
        let caption = offered.next().ok_or(CompositeEditOutcome::Unavailable)?.1.clone();
        if offered.next().is_some() {
            return Err(CompositeEditOutcome::Unavailable);
        }
        Ok(caption)
    }

    pub(crate) fn composite_bind_selection(&mut self, id: OptionId, reply: &CompositeEditReply) -> Result<bool, CompositeEditOutcome> {
        self.composite_selection_caption(id)?;
        if !self.composite_observe(reply) {
            return Err(CompositeEditOutcome::Unavailable);
        }
        let revision = self.text_field.snapshot.as_ref().ok_or(CompositeEditOutcome::Unavailable)?.revision;
        let unchanged = matches!(self.host_selected_option, Some(HostSelectedOption::Observed(current, seen)) if current == id && seen == revision);
        self.host_selected_option = Some(HostSelectedOption::Observed(id, revision));
        Ok(!unchanged)
    }
}
