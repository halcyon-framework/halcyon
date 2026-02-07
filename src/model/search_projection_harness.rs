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

    /// Produce a projection from a query string.
    ///
    /// Uses case-insensitive prefix matching for highlight bias (same logic
    /// as the legacy update_search_highlight). Returns all items — no filtering,
    /// no narrowing. Highlight hint is set to the first prefix match, if any.
    pub fn query(&self, text: &str) -> ProjectionOutput {
        let highlight_hint = if text.is_empty() {
            None
        } else {
            let lower = text.to_lowercase();
            self.options
                .iter()
                .zip(self.options_lower.iter())
                .find(|(_, label_lower)| label_lower.starts_with(&lower))
                .map(|((id, _), _)| *id)
        };

        ProjectionOutput {
            items: self.options.clone(),
            highlight_hint,
            min_visible_rows: self.min_visible_rows,
            max_visible_rows: self.max_visible_rows,
        }
    }
}
