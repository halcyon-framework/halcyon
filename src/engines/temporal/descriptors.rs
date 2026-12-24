//! Source-owned interval identities, passive temporal descriptors and pull queries.
//!
//! Records carry time, row, identity and requested appearance data, including existing
//! paint colors; they do not resolve pixel geometry or apply UI/domain effects. Providers
//! append query results explicitly. Invalidation events and identity-liveness queries
//! are separate inputs to the external temporal frame/selection owners.

use crate::{
    core::paint::Color,
    model::time::{TimeRange, Timestamp},
};

/// A stable interval identity supplied and maintained by its source.
///
/// The source owns identity meaning and uniqueness. This raw wrapper generates/reserves
/// nothing and supplies no membership or generation credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IntervalId(
    /// Raw source-assigned identity, without uniqueness or membership checks.
    pub u64,
);

/// Layer order used by current canonical projection sorting and painting, back to front.
///
/// Derived ordering follows this declaration order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntervalLayer {
    /// Background/baseline layer before Primary.
    Baseline,
    /// Ordinary primary interval layer.
    Primary,
    /// Preview layer after Primary.
    Preview,
}

/// Requested interval appearance, separate from the raw time range.
///
/// Current projection point-culls any empty interval independently of this style; the
/// style value itself neither validates duration nor performs painting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntervalStyle {
    /// Requests a filled interval appearance.
    Solid,
    /// Requests a hatched interval appearance.
    Hatched,
    /// Requests an outlined interval appearance.
    Hollow,
    /// Requests a row-anchored milestone, intended for a zero-duration interval.
    ///
    /// The style does not enforce an empty range. [`MarkerDescriptor`] remains row-independent.
    Milestone,
}

/// Endpoint selector for an interval relationship; it resolves no identity or geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntervalEdge {
    /// The interval's start endpoint.
    Start,
    /// The interval's end endpoint.
    End,
}

/// Requested appearance of a row-independent timestamp marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerStyle {
    /// Requests a vertical-line marker.
    VerticalLine,
    /// Requests a diamond marker.
    Diamond,
    /// Requests a flag marker.
    Flag,
}

/// Owned provider data for one interval and its requested presentation.
///
/// This record does not validate identities/ranges/progress/lanes or compute pixel
/// geometry. Row and lane interpretation belongs to the consuming projection/layout.
#[derive(Debug, Clone, PartialEq)]
pub struct IntervalDescriptor {
    /// Stable source-owned interval identity.
    pub id:       IntervalId,
    /// Source row identity; ignored by the consumer in free mode.
    pub row:      u64,
    /// Raw absolute range, conventionally ordered and half-open.
    pub range:    TimeRange,
    /// Requested interval color.
    pub color:    Color,
    /// Optional owned label text.
    pub label:    Option<String>,
    /// Raw progress fraction, conventionally `0.0..=1.0`; this record does not clamp it.
    pub progress: f32,
    /// Requested interval appearance, without duration validation.
    pub style:    IntervalStyle,
    /// Requested canonical layer.
    pub layer:    IntervalLayer,
    /// Optional requested explicit lane; consumer LanePolicy owns its interpretation and validation.
    pub lane:     Option<u8>,
}

/// Row-scoped background time/color data without an interval identity.
///
/// It can describe working/capacity windows beneath intervals; this passive record
/// contains no calendar policy or pixel-geometry calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowBandDescriptor {
    /// Source row identity for the band.
    pub row:   u64,
    /// Raw absolute time span associated with that row.
    pub range: TimeRange,
    /// Requested background color.
    pub color: Color,
}

/// An interval-to-interval endpoint relationship with raw appearance hints.
///
/// The consumer resolves surviving identities and geometry; this record creates no
/// pixel path and verifies neither endpoint's existence.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowDescriptor {
    /// Source interval identity at the relationship's origin.
    pub from:      IntervalId,
    /// Origin endpoint selector.
    pub from_edge: IntervalEdge,
    /// Target interval identity.
    pub to:        IntervalId,
    /// Target endpoint selector.
    pub to_edge:   IntervalEdge,
    /// Raw critical/emphasis hint for the consumer.
    pub critical:  bool,
    /// Optional explicit color; `None` leaves color choice to the consumer.
    pub color:     Option<Color>,
}

/// Row-independent timestamp annotation data, separate from row-anchored milestones.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkerDescriptor {
    /// Raw absolute marker timestamp.
    pub ts:    Timestamp,
    /// Requested marker color.
    pub color: Color,
    /// Optional owned marker label.
    pub label: Option<String>,
    /// Requested row-independent marker appearance.
    pub style: MarkerStyle,
}

/// Four owned append buffers used by [`IntervalSource::collect`].
///
/// Derived Default starts them empty. Clearing or filling them does not itself mutate
/// external selection, invalidate a tree, notify observers or schedule a frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TemporalDescriptors {
    /// Owned interval records supplied for the query.
    pub intervals: Vec<IntervalDescriptor>,
    /// Owned row-background records.
    pub bands:     Vec<RowBandDescriptor>,
    /// Owned interval-relationship records.
    pub arrows:    Vec<ArrowDescriptor>,
    /// Owned row-independent marker records.
    pub markers:   Vec<MarkerDescriptor>,
}

impl TemporalDescriptors {
    /// Empties all four vectors while retaining their capacities.
    ///
    /// Does not clear external state, notify/invalidate consumers or schedule collection.
    pub fn clear(&mut self) {
        self.intervals.clear();
        self.bands.clear();
        self.arrows.clear();
        self.markers.clear();
    }
}

/// Passive source changes consumed by the ordinary temporal frame owner.
///
/// An event does not itself start a frame, recollect descriptors or prune selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemporalInvalidationEvent {
    /// Reports changed interval values/geometry for explicit consumer recollection.
    IntervalsChanged,
    /// Reports wholesale set replacement.
    ///
    /// The ordinary frame owner uses source liveness to prune selection, focus and anchors;
    /// this value does not perform pruning or substitute snapshot membership for liveness.
    SetReplaced,
}

/// Pull-based provider contract over source rows and absolute time, not pixel viewports.
///
/// Consumers own frame scheduling, query preparation, output-buffer clearing, projection
/// culling and selection maintenance. This trait installs no reactive observer or implicit
/// model mutation.
pub trait IntervalSource {
    /// Appends descriptors for the supplied row/time query into caller-provided buffers.
    ///
    /// `rows = None` is free mode; `Some(empty)` remains a distinct bound query. Over-returning
    /// is permitted because the current projection culls exact rows/time. Callers manage
    /// buffer clearing; returned records do not certify domain availability or completed effects.
    fn collect(&self, rows: Option<&[u64]>, range: TimeRange, out: &mut TemporalDescriptors);

    /// Drains the source's pending invalidation events for explicit consumer processing.
    ///
    /// The ordinary frame owner decides when to call, recollect and resolve geometry; this
    /// method supplies no automatic wakeup or frame.
    fn drain_invalidation_events(&mut self) -> Vec<TemporalInvalidationEvent>;

    /// Reports whether an identity currently exists in the source, regardless of visibility.
    ///
    /// This is the liveness query used for replacement pruning. A culled projection snapshot
    /// cannot substitute for it because selection may survive culling.
    fn interval_exists(&self, id: IntervalId) -> bool;
}
