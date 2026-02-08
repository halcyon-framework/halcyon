//! Search projection harness for demos and tests.
//!
//! Mediates between search intent and projection output. Holds a master
//! option list and produces projections in response to text queries.
//! All text → meaning logic lives here, nowhere else.
//!
//! This is a deliberate harness — not a stopgap, not embedded widget logic.
//! When real data providers exist, they replace this harness without
//! touching ComboBox internals.

use crate::model::selection_resolver::OptionId;

/// Output of a search projection query.
pub struct ProjectionOutput {
    pub items: Vec<(OptionId, String)>,
    pub highlight_hint: Option<OptionId>,
    pub min_visible_rows: usize,
    pub max_visible_rows: usize,
}

/// Search projection harness for demos and tests.
///
/// Pure object: no widget state, no side effects.
/// Receives a query string, produces a projection.
/// Reusable by combo_box_demo and future ComboBox tests.
pub struct SearchProjectionHarness {
    options: Vec<(OptionId, String)>,
    options_lower: Vec<String>,
    min_visible_rows: usize,
    max_visible_rows: usize,
}

impl SearchProjectionHarness {
    pub fn new(options: &[(OptionId, &str)]) -> Self {
        Self {
            options: options
                .iter()
                .map(|(id, label)| (*id, label.to_string()))
                .collect(),
            options_lower: options
                .iter()
                .map(|(_, label)| label.to_lowercase())
                .collect(),
            min_visible_rows: 0,
            max_visible_rows: 8,
        }
    }

    /// Produce a filtered projection from a query string.
    ///
    /// Empty query returns all items (no filter). Non-empty query filters
    /// by case-insensitive prefix match. Highlight hint is the first match.
    pub fn query(&self, text: &str) -> ProjectionOutput {
        if text.is_empty() {
            return ProjectionOutput {
                items: self.options.clone(),
                highlight_hint: None,
                min_visible_rows: self.min_visible_rows,
                max_visible_rows: self.max_visible_rows,
            };
        }

        let lower = text.to_lowercase();
        let filtered: Vec<(OptionId, String)> = self
            .options
            .iter()
            .zip(self.options_lower.iter())
            .filter(|(_, label_lower)| label_lower.starts_with(&lower))
            .map(|((id, label), _)| (*id, label.clone()))
            .collect();
        let highlight_hint = filtered.first().map(|(id, _)| *id);

        ProjectionOutput {
            items: filtered,
            highlight_hint,
            min_visible_rows: self.min_visible_rows,
            max_visible_rows: self.max_visible_rows,
        }
    }
}
