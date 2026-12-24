//! Column identity, order, width-preference, visibility and pin snapshots.
//!
//! [`ColumnConfigurationState`] copies the model selected by the caller;
//! it does not recover an original reset baseline or resolve layout slots.
//! Stored fields remain raw preferences. Applying, persisting and scheduling
//! their effects belongs to the existing model and view owners.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::column::{ColumnId, ColumnModel, ColumnScrollDomain};

/// Serializable raw column preferences: identities/order, preferred widths, visibility and pins.
///
/// Construction does not validate uniqueness, widths or disjoint pin sets. These
/// are preferences rather than resolved geometry; the model owner applies them
/// under its current configuration and lock rules.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColumnConfigurationState {
    /// Caller-supplied column identity sequence, preserved without normalization.
    pub column_order:     Vec<ColumnId>,
    /// Raw preferred widths by column identity; serde supplies an empty map when absent.
    #[serde(default)]
    pub preferred_widths: HashMap<ColumnId, f32>,
    /// Column identities requested hidden.
    pub hidden:           HashSet<ColumnId>,
    /// Identities requested in the left pinned domain.
    pub pinned_left:      HashSet<ColumnId>,
    /// Identities requested in the right pinned domain.
    pub pinned_right:     HashSet<ColumnId>,
}

impl ColumnConfigurationState {
    /// Copies current model order, preferred widths, visibility and scroll domains into owned collections.
    pub fn from_model(model: &ColumnModel) -> Self {
        let mut column_order = Vec::with_capacity(model.len());
        let mut preferred_widths = HashMap::with_capacity(model.len());
        let mut hidden = HashSet::new();
        let mut pinned_left = HashSet::new();
        let mut pinned_right = HashSet::new();

        for col in model.columns() {
            column_order.push(col.id);
            preferred_widths.insert(col.id, col.preferred_width);
            if !col.visible {
                hidden.insert(col.id);
            }
            match col.scroll_domain {
                ColumnScrollDomain::PinnedLeft => {
                    pinned_left.insert(col.id);
                }
                ColumnScrollDomain::PinnedRight => {
                    pinned_right.insert(col.id);
                }
                ColumnScrollDomain::Scrollable => {}
            }
        }

        Self {
            column_order,
            preferred_widths,
            hidden,
            pinned_left,
            pinned_right,
        }
    }

    /// Copies the model exactly as it is now, through [`Self::from_model`].
    ///
    /// The caller selects which snapshot to retain as a reset baseline; this alias
    /// does not reconstruct historical or original defaults.
    pub fn default_from_model(model: &ColumnModel) -> Self {
        Self::from_model(model)
    }

    /// Resolves the stored pin sets with left precedence, then right, otherwise Scrollable.
    ///
    /// An identity in both sets resolves left; an unknown identity resolves Scrollable.
    pub fn domain_for(&self, id: ColumnId) -> ColumnScrollDomain {
        if self.pinned_left.contains(&id) {
            ColumnScrollDomain::PinnedLeft
        } else if self.pinned_right.contains(&id) {
            ColumnScrollDomain::PinnedRight
        } else {
            ColumnScrollDomain::Scrollable
        }
    }

    /// Returns whether the identity is absent from `hidden`; unknown identities are visible by this test.
    pub fn is_visible(&self, id: ColumnId) -> bool {
        !self.hidden.contains(&id)
    }

    /// Copies the raw stored preferred width, or `None`; no finite/positive-width check is performed.
    pub fn preferred_width_for(&self, id: ColumnId) -> Option<f32> {
        self.preferred_widths.get(&id).copied()
    }
}

/// Owned display metadata for one column in the configuration panel.
#[derive(Debug, Clone)]
pub struct ColumnMetaSnapshot {
    /// Column identity represented by this row.
    pub id:          ColumnId,
    /// Owned panel display title.
    pub title:       String,
    /// Current supplied visibility fact.
    pub visible:     bool,
    /// Current supplied scroll/pin domain.
    pub domain:      ColumnScrollDomain,
    /// Supplied position in the column sequence; this value is not resolved layout geometry.
    pub order_index: usize,
}
