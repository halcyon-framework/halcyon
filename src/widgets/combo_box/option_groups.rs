//! SPEC-HAL-401 grouped-choice presentation for existing ComboBox options.
//!
//! Validates authored boundaries and derives nonselectable heading rows without
//! changing real-option identities or the resolver's input list.

use crate::model::selection_resolver::OptionId;
use std::collections::HashSet;

/// A nonselectable heading before a real option in a grouped [`super::ComboBox`] projection.
///
/// The caller supplies ordered boundaries with a first index of zero, nonempty
/// titles, and strictly increasing indexes inside a nonempty option list.
/// Headings carry no option identity and never enter resolver input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionGroupBoundary<'a> {
    /// Index of the first real option in this group, not a display-row index.
    pub start_index: usize,

    /// Already prepared heading, copied when the grouped projection is accepted.
    /// An empty string is refused; whitespace is retained as supplied.
    pub title: &'a str,
}

/// Failure to admit a grouped projection; the previous complete projection remains installed.
///
/// Validation checks the items, boundaries in supplied order, and then option-ID
/// uniqueness. Index payloads identify the offending real-option boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GroupedProjectionError {
    /// The real-option list is empty.
    #[error("a grouped projection needs at least one option")]
    EmptyItems,

    /// No group boundary was supplied.
    #[error("a grouped projection needs at least one boundary")]
    MissingBoundaries,

    /// The first boundary does not start at real-option index zero.
    #[error("the first group must start at option index 0")]
    FirstGroupStartsAfterZero,

    /// The supplied real-option index lies outside the option list.
    #[error("group boundary {0} is outside the option list")]
    BoundaryOutOfRange(usize),

    /// The supplied index is not greater than its preceding boundary.
    #[error("group boundary {0} must be greater than its predecessor")]
    BoundariesNotIncreasing(usize),

    /// The boundary at the supplied real-option index has an empty title.
    #[error("the group starting at option index {0} needs a title")]
    EmptyTitle(usize),

    /// The supplied option ID occurs more than once in the real-option list.
    #[error("duplicate option ID {0:?}")]
    DuplicateOption(OptionId),
}

/// The index of a heading or real item in the same immutable projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChoiceDisplayRow {
    Header(usize),
    Item(usize),
}

/// Owned headings and display-row mappings built only after complete validation.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChoiceGroups {
    /// Real-option starts and copied titles, in the caller's order.
    boundaries: Vec<(usize, String)>,

    /// Presentation-only rows; headers never acquire an OptionId.
    display_rows: Vec<ChoiceDisplayRow>,

    /// Display-row position for each original real-option index.
    item_rows: Vec<usize>,
}

impl ChoiceGroups {
    /// Validate the full grouped offer before copying titles or building row mappings.
    pub(super) fn new(items: &[(OptionId, &str)], boundaries: &[OptionGroupBoundary<'_>]) -> Result<Self, GroupedProjectionError> {
        use GroupedProjectionError::*;
        // Grouped admission requires real items and an initial boundary at zero.
        if items.is_empty() {
            return Err(EmptyItems);
        }

        if boundaries.first().ok_or(MissingBoundaries)?.start_index != 0 {
            return Err(FirstGroupStartsAfterZero);
        }

        let mut previous = None;
        for boundary in boundaries {
            let index = boundary.start_index;
            // Each boundary must be in range, advance, and name its group.
            if index >= items.len() {
                return Err(BoundaryOutOfRange(index));
            }

            if previous.is_some_and(|previous| index <= previous) {
                return Err(BoundariesNotIncreasing(index));
            }

            if boundary.title.is_empty() {
                return Err(EmptyTitle(index));
            }

            previous = Some(index);
        }

        // Distinct real IDs keep display rows unambiguous for resolver selection.
        let mut ids = HashSet::with_capacity(items.len());
        for (id, _) in items {
            if !ids.insert(*id) {
                return Err(DuplicateOption(*id));
            }
        }

        // Derive display rows without adding headings to the real option list.
        let mut display_rows = Vec::with_capacity(items.len() + boundaries.len());
        let mut item_rows = Vec::with_capacity(items.len());
        let mut headings = boundaries.iter().enumerate().peekable();
        for item in 0..items.len() {
            if let Some(&(heading, boundary)) = headings.peek()
                && boundary.start_index == item
            {
                headings.next();
                display_rows.push(ChoiceDisplayRow::Header(heading));
            }

            item_rows.push(display_rows.len());
            display_rows.push(ChoiceDisplayRow::Item(item));
        }

        Ok(Self {
            boundaries: boundaries.iter().map(|boundary| (boundary.start_index, boundary.title.to_owned())).collect(),
            display_rows,
            item_rows,
        })
    }

    /// Borrow the accepted real-option boundaries for host-choice projection.
    pub(crate) fn boundaries(&self) -> &[(usize, String)] {
        &self.boundaries
    }

    /// Borrow a heading by its validated heading index.
    pub(crate) fn title(&self, heading: usize) -> &str {
        &self.boundaries[heading].1
    }

    /// The group in view at the leading display row and its real item count.
    pub(super) fn context_at(&self, first_row: usize) -> Option<(&str, usize)> {
        let heading = match self.row(first_row)? {
            ChoiceDisplayRow::Header(heading) => heading,
            ChoiceDisplayRow::Item(item) => self.boundaries.partition_point(|(start, _)| *start <= item) - 1,
        };

        let (start, title) = &self.boundaries[heading];
        let end = self.boundaries.get(heading + 1).map_or(self.item_rows.len(), |(start, _)| *start);

        Some((title, end - start))
    }

    /// Count headings and real items in the derived display-row order.
    pub(crate) fn row_count(&self) -> usize {
        self.display_rows.len()
    }

    /// Resolve a display row without treating a heading as an option.
    pub(crate) fn row(&self, index: usize) -> Option<ChoiceDisplayRow> {
        self.display_rows.get(index).copied()
    }

    /// Map a validated real-option index to its display-row position.
    pub(crate) fn item_row(&self, index: usize) -> usize {
        self.item_rows[index]
    }
}
