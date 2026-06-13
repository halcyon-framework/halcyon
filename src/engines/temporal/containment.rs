// =============================================================================
// SPEC-HAL-340: Temporal Containment — Parent/Child Structure
// =============================================================================
//
// A parent/child relation over identity-keyed intervals, with an enforced
// range-nesting discipline, consumed by drill-in / level-of-detail projections
// (SPEC-HAL-341). Substrate-level and reusable. Purely additive to SPEC-HAL-335:
// IntervalDescriptor, IntervalSource, and every existing invariant are unchanged
// (FORBID-340-1).
//
// INV-340-C1: children_of returns exactly the DIRECT children of `parent` —
//             never transitive descendants. Bounded realization (SPEC-HAL-341
//             INV-341-V2) rests entirely on this.
// INV-340-C2: Under ContainmentPolicy::Enforced, every interval whose parent is
//             P satisfies range ⊆ P.range (half-open, SPEC-HAL-334 INV-334-3).
// INV-340-C4: Source purity — TimeRange and IntervalId are the only query
//             vocabulary that crosses this trait (extends INV-335-D1).
// INV-340-C6: Containment is keyed on IntervalId (INV-335-ID1); a reference to
//             an absent id resolves as no parent / no child, never positionally.
// =============================================================================

use crate::model::time::TimeRange;

use super::descriptors::{
    IntervalDescriptor, IntervalId, TemporalDescriptors, TemporalInvalidationEvent,
};

/// Containment discipline declared by a [`ContainmentSource`]. SPEC-HAL-340 §3.
///
/// Per the mandatory-policy discipline (SPEC-HAL-337 §2): a structural subsystem
/// declares its policy before implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainmentPolicy {
    /// `child.range ⊆ parent.range` is a substrate invariant, validated
    /// (INV-340-C2/C3). The drill-in projection (SPEC-HAL-341) requires this.
    Enforced,
    /// Topology asserts parent/child; ranges are unconstrained. Specified for a
    /// future schedule-shaped consumer; not realized by v1.
    Emergent,
}

/// Parent/child structure over the temporal substrate. SPEC-HAL-340 §4.
///
/// Independent of [`super::IntervalSource`]: a source may implement both, but a
/// containment-bearing source is not forced to implement the flat range+rows
/// `collect`, and a flat source is not forced to implement containment
/// (FORBID-340-1). Object-safe, mirroring `IntervalSource`.
pub trait ContainmentSource {
    /// The containment discipline this source guarantees.
    fn policy(&self) -> ContainmentPolicy;

    /// Append the DIRECT children of `parent` (`None` = top-level roots)
    /// intersecting `range`. Exactly one level — never transitive descendants
    /// (INV-340-C1, FORBID-340-2). Over-returning within the level is permitted;
    /// the projection culls precisely (INV-335-D2).
    fn children_of(
        &self,
        parent: Option<IntervalId>,
        range: TimeRange,
        out: &mut TemporalDescriptors,
    );

    /// Parent of `id`, for ancestry / root-path resolution. `None` at a root.
    fn parent_of(&self, id: IntervalId) -> Option<IntervalId>;

    /// Does `id` have at least one child? Drives the enterable affordance in
    /// SPEC-HAL-341. One level only.
    fn has_children(&self, id: IntervalId) -> bool;

    /// Full descriptor for `id`, regardless of visibility — the projection needs
    /// the ViewRoot's range to set the frame and ancestors' labels for the
    /// breadcrumb, neither of which the culled snapshot can answer.
    fn interval(&self, id: IntervalId) -> Option<IntervalDescriptor>;

    /// Invalidation events since the last drain. Frame-driven; data changes
    /// never force a frame (INV-335-D3, SPEC-HAL-002).
    fn drain_invalidation_events(&mut self) -> Vec<TemporalInvalidationEvent>;
}
