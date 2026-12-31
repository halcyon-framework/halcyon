//! Expansion membership and requested height policies for tabular components.
//!
//! [`RowExpansion`] stores row IDs and policies. The owning substrate coordinates
//! intent processing, while retained body owners mount and measure expanded
//! children. This model does not hold widgets, factories or resolved geometry.

use std::collections::HashSet;

use crate::widgets::tabular_view::row::RowId;

/// Policy consulted by expansion operations.
///
/// Changing a stored policy does not reconcile existing membership. The owner
/// must collapse incompatible old rows when switching policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpansionPolicy {
    /// Makes `toggle`, `expand` and `collapse` no-ops; explicit cleanup operations still work.
    Disabled,

    /// Clears prior members before adding a new row; toggling an existing row only removes that row.
    SingleExpand,

    /// Adds or removes individual members independently.
    MultiExpand,
}

impl Default for ExpansionPolicy {
    /// Selects [`Disabled`](Self::Disabled).
    fn default() -> Self {
        ExpansionPolicy::Disabled
    }
}

/// Raw requested added-height policy for expanded content.
///
/// The consuming body owns measurement, child mounting and scroll containment.
/// These values do not resolve geometry or modify the row-height oracle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExpandedHeightPolicy {
    /// Requests the supplied constant added height.
    Fixed(f32),

    /// Supplies a cap to the expanded-content sizing and mounting owner.
    Cap(f32),

    /// Requests the child's natural added height without a cap.
    Natural,
}

impl Default for ExpandedHeightPolicy {
    /// Requests [`Fixed`](Self::Fixed) added height of `72.0`.
    fn default() -> Self {
        ExpandedHeightPolicy::Fixed(72.0)
    }
}

/// Expansion membership and configuration for the owning substrate.
///
/// Membership uses the existing row-ID namespace. Policy setters do not reconcile
/// members or advance the membership version. The owner coordinates lawful intent
/// processing and the resulting retained-child/layout work; queries and mutations
/// here do not mount children, emit callbacks or schedule a frame.
#[derive(Debug)]
pub struct RowExpansion {
    // SPEC-HAL-313 FORBID-313-WIDGET-FACTORY-IN-MODEL-1 keeps mounted children and their factory outside the membership model.
    // Membership persists across policy changes; only membership operations bump version.
    expanded:      HashSet<RowId>,
    policy:        ExpansionPolicy,
    height_policy: ExpandedHeightPolicy,
    version:       u64,
}

impl RowExpansion {
    /// Creates empty membership with the supplied expansion policy, default fixed height `72.0` and version zero.
    pub fn new(policy: ExpansionPolicy) -> Self {
        Self {
            expanded: HashSet::new(),
            policy,
            height_policy: ExpandedHeightPolicy::default(),
            version: 0,
        }
    }

    /// Creates empty membership with both supplied policies and version zero.
    ///
    /// Height values are stored without validation or child measurement.
    pub fn with_height_policy(policy: ExpansionPolicy, height_policy: ExpandedHeightPolicy) -> Self {
        Self {
            expanded: HashSet::new(),
            policy,
            height_policy,
            version: 0,
        }
    }

    /// Copies the expansion policy.
    pub fn policy(&self) -> ExpansionPolicy {
        self.policy
    }

    /// Copies the requested added-height policy.
    pub fn height_policy(&self) -> ExpandedHeightPolicy {
        self.height_policy
    }

    /// Tests membership for the supplied row ID.
    pub fn is_expanded(&self, row_id: RowId) -> bool {
        self.expanded.contains(&row_id)
    }

    /// Returns the number of stored expanded row IDs.
    pub fn expanded_count(&self) -> usize {
        self.expanded.len()
    }

    /// Iterates copied expanded row IDs in unspecified `HashSet` order.
    pub fn expanded_rows(&self) -> impl Iterator<Item = RowId> + '_ {
        self.expanded.iter().copied()
    }

    /// Copies the membership mutation counter.
    ///
    /// Policy-only setters do not increment it; membership-changing operations follow
    /// their individual rules.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Replaces the expansion policy without clearing members or incrementing the version.
    ///
    /// The caller reconciles existing membership when the new policy requires it.
    pub fn set_policy(&mut self, policy: ExpansionPolicy) {
        self.policy = policy;
    }

    /// Replaces the raw height policy without changing membership or its version.
    pub fn set_height_policy(&mut self, policy: ExpandedHeightPolicy) {
        self.height_policy = policy;
    }

    /// Toggles a row under the current policy and returns `(RowId, expanded)` changes.
    ///
    /// Disabled returns an empty vector. Single mode removes an existing member alone,
    /// or reports prior members as collapsed before adding a new row. Multi mode
    /// toggles only the requested member. A membership change increments the version
    /// once. Prior-member order follows the unspecified set iteration order.
    pub fn toggle(&mut self, row_id: RowId) -> Vec<(RowId, bool)> {
        match self.policy {
            ExpansionPolicy::Disabled => Vec::new(),

            ExpansionPolicy::SingleExpand => {
                if self.expanded.contains(&row_id) {
                    // Collapse the currently expanded row.
                    self.expanded.remove(&row_id);
                    self.version += 1;
                    vec![(row_id, false)]
                } else {
                    // Collapse previous (if any), expand new.
                    let mut changes = Vec::new();
                    let prev_ids: Vec<RowId> = self.expanded.iter().copied().collect();
                    for prev in prev_ids {
                        changes.push((prev, false));
                    }
                    self.expanded.clear();
                    self.expanded.insert(row_id);
                    changes.push((row_id, true));
                    self.version += 1;

                    changes
                }
            }

            ExpansionPolicy::MultiExpand => {
                if self.expanded.remove(&row_id) {
                    self.version += 1;
                    vec![(row_id, false)]
                } else {
                    self.expanded.insert(row_id);
                    self.version += 1;
                    vec![(row_id, true)]
                }
            }
        }
    }

    /// Adds a row under the current policy and returns membership changes.
    ///
    /// Disabled or already-present rows return no changes. Single mode first reports
    /// and removes prior members, then adds the requested row. The version increments
    /// once; prior-member order is unspecified.
    pub fn expand(&mut self, row_id: RowId) -> Vec<(RowId, bool)> {
        if self.policy == ExpansionPolicy::Disabled {
            return Vec::new();
        }

        if self.expanded.contains(&row_id) {
            return Vec::new();
        }

        let mut changes = Vec::new();

        // SingleExpand: collapse previous first.
        if self.policy == ExpansionPolicy::SingleExpand {
            for &prev in self.expanded.iter() {
                changes.push((prev, false));
            }
            self.expanded.clear();
        }

        self.expanded.insert(row_id);
        changes.push((row_id, true));
        self.version += 1;

        changes
    }

    /// Removes a present row and reports `(row_id, false)` unless policy is disabled.
    ///
    /// Missing rows and disabled policy return no changes. A removal increments the
    /// version once; disabled policy leaves any retained membership untouched.
    pub fn collapse(&mut self, row_id: RowId) -> Vec<(RowId, bool)> {
        if self.policy == ExpansionPolicy::Disabled {
            return Vec::new();
        }

        if self.expanded.remove(&row_id) {
            self.version += 1;
            vec![(row_id, false)]
        } else {
            Vec::new()
        }
    }

    /// Clears membership regardless of policy and reports each old row as collapsed.
    ///
    /// Returns an empty vector without incrementing when already empty. Otherwise
    /// increments once; result order follows the unspecified set iteration order.
    pub fn collapse_all(&mut self) -> Vec<(RowId, bool)> {
        if self.expanded.is_empty() {
            return Vec::new();
        }

        let changes: Vec<_> = self.expanded.iter().map(|&id| (id, false)).collect();

        self.expanded.clear();
        self.version += 1;

        changes
    }

    /// Removes a row regardless of the current expansion policy.
    ///
    /// Returns `true` and increments the version when a member was removed; otherwise
    /// returns `false`. The owning component performs any retained-child cleanup.
    pub fn remove_row(&mut self, row_id: RowId) -> bool {
        if self.expanded.remove(&row_id) {
            self.version += 1;
            true
        } else {
            false
        }
    }
}

impl Default for RowExpansion {
    /// Creates empty membership with disabled expansion, fixed added height `72.0` and version zero.
    fn default() -> Self {
        Self::new(ExpansionPolicy::default())
    }
}
