use crate::{
    core::{
        animation::Easing,
        math::{Point, RectF},
    },
    utils::id::TreeWidgetId,
};

use super::{PendingPresentationCapability, PresentationFailure};

/// Addresses a paint source; none of these addresses creates an input identity.
///
/// Actual source custody is established later by the retained owner. Member addresses
/// remain representable while their current admission returns the corresponding
/// [`PendingPresentationCapability::MemberSource`] reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresentationSource {
    /// The local paint scope of the supplied widget identity.
    Widget(TreeWidgetId),

    /// The composed paint scope rooted at the supplied widget identity.
    Subtree(TreeWidgetId),

    /// A logical member address carried as request data; current admission is pending.
    Member {
        /// Existing semantic producer or substrate owner.
        owner: TreeWidgetId,

        /// Stable logical member key supplied by that producer.
        key: u64,

        /// Producer-supplied member lifetime, distinct from a recycled row slot.
        lifetime: u64,
    },
}

impl PresentationSource {
    pub(crate) fn owner(self) -> TreeWidgetId {
        match self {
            Self::Widget(owner) | Self::Subtree(owner) | Self::Member { owner, .. } => owner,
        }
    }
}

/// Axis used by the existing one-dimensional Exchange recipe calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationAxis {
    /// Use logical paint X coordinates and widths.
    Horizontal,

    /// Use logical paint Y coordinates and heights.
    Vertical,
}

/// A recipe requests choreography. It is lowered into ordinary occurrence
/// projections; it owns neither playback nor canonical geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct ExchangeRecipe {
    /// Replacement source, ordered before the displaced participants.
    pub replacement: PresentationSource,

    /// Ordered displaced source addresses participating in the same requested group.
    pub displaced: Vec<PresentationSource>,

    /// Coordinate axis used for the shared replacement/displacement path.
    pub axis: PresentationAxis,
}

/// Requested paint projection, separate from canonical layout and input geometry.
/// Representability does not establish execution admission.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PresentationTransform {
    /// Leave the source at its canonical paint position.
    Identity,

    /// Logical paint-offset endpoints; the current gate requires a zero final offset.
    Translation {
        /// Offset at the beginning of the requested interval.
        from: Point,

        /// Final offset; current admission requires `Point::zero()`.
        to: Point,
    },

    /// Stored affine endpoints; current admission reports the Affine pending capability.
    Affine {
        /// Requested initial coefficients, retained without an executable matrix convention.
        from: [f32; 6],

        /// Requested final coefficients, retained without an executable matrix convention.
        to: [f32; 6],
    },
}

/// Additional paint-only coverage request; it does not replace authoritative clipping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PresentationMask {
    /// Apply no additional presentation mask.
    None,

    /// Interpolated binary rectangular restriction in the presentation host's paint basis.
    HardRect {
        /// Initial nonnegative finite rectangle.
        from: RectF,

        /// Final rectangle; current preparation requires the complete host rectangle.
        to: RectF,
    },

    /// Stored rounded-mask request; current admission reports the SoftMask pending capability.
    RoundedRect {
        /// Requested initial rectangle.
        from: RectF,

        /// Requested final rectangle.
        to: RectF,

        /// Requested radius, carried as data while this coverage family remains pending.
        radius: f32,
    },
}

/// One source and its requested transform, coverage and optional isolated opacity.
/// The current gate refuses affine, rounded/soft-mask and isolated-opacity work.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresentationProjection {
    /// Paint source address resolved by the existing retained owner.
    pub source: PresentationSource,

    /// Paint-offset or represented affine endpoints for this source.
    pub transform: PresentationTransform,

    /// Additional presentation-only coverage endpoints.
    pub mask: PresentationMask,

    /// Optional initial/final isolated opacity; any `Some` currently remains pending.
    pub isolated_opacity: Option<(f32, f32)>,
}

/// Finite values only. General operators stay representable even when their
/// execution profile is not admitted by the current renderer.
///
/// Construction does not validate numeric values; the existing ingress/preparation
/// gates perform the checks for the currently supported profile.
#[derive(Debug, Clone, PartialEq)]
pub enum PresentationComposition {
    /// Request the existing replacement/displacement recipe over its finite source set.
    Exchange(ExchangeRecipe),

    /// Request the listed source projections in their supplied order.
    Projections(Vec<PresentationProjection>),
}

impl PresentationComposition {
    fn retained_bytes(&self) -> Option<usize> {
        match self {
            Self::Exchange(value) => value.displaced.capacity().checked_mul(std::mem::size_of::<PresentationSource>()),
            Self::Projections(values) => values.capacity().checked_mul(std::mem::size_of::<PresentationProjection>()),
        }
    }
    fn source_count(&self) -> Option<usize> {
        match self {
            Self::Exchange(value) => value.displaced.len().checked_add(1),
            Self::Projections(values) => Some(values.len()),
        }
    }
    pub(crate) fn is_canonical_identity(&self) -> bool {
        matches!(self, Self::Projections(values) if !values.is_empty() && values.iter().all(|value| {
            (matches!(value.transform, PresentationTransform::Identity)
                || matches!(value.transform, PresentationTransform::Translation { from, to } if from == Point::zero() && to == Point::zero()))
                && value.mask == PresentationMask::None && value.isolated_opacity.is_none()
        }))
    }
    pub(crate) fn sources(&self) -> Vec<PresentationSource> {
        match self {
            Self::Exchange(recipe) => std::iter::once(recipe.replacement).chain(recipe.displaced.iter().copied()).collect(),
            Self::Projections(values) => values.iter().map(|value| value.source).collect(),
        }
    }

    pub(crate) fn preliminary_admission(&self) -> Result<(), PresentationFailure> {
        use PendingPresentationCapability as Pending;

        // Reject unadmitted source vocabulary before interpreting supported values.
        if self.sources().iter().any(|source| matches!(source, PresentationSource::Member { .. })) {
            return Err(PresentationFailure::PendingCapability(Pending::MemberSource));
        }

        if let Self::Projections(values) = self {
            for value in values {
                // Each unsupported mechanism retains its own capability reason.
                if matches!(value.transform, PresentationTransform::Affine { .. }) {
                    return Err(PresentationFailure::PendingCapability(Pending::Affine));
                }

                if value.isolated_opacity.is_some() {
                    return Err(PresentationFailure::PendingCapability(Pending::IsolatedOpacity));
                }

                if matches!(value.mask, PresentationMask::RoundedRect { .. }) {
                    return Err(PresentationFailure::PendingCapability(Pending::SoftMask));
                }

                // Supported translations must be finite and end at canonical placement.
                if let PresentationTransform::Translation { from, to } = value.transform {
                    if ![from.x, from.y, to.x, to.y].iter().all(|value| value.is_finite()) {
                        return Err(PresentationFailure::RefusedSource);
                    }

                    if to != Point::zero() {
                        return Err(PresentationFailure::RefusedOwnership);
                    }
                }
            }
        }

        Ok(())
    }
}

/// Runtime limits are supplied explicitly by the owning policy. There are no
/// framework timing, reduced-motion or historical-retention defaults.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresentationLimits {
    /// Maximum simultaneously retained reserved/active group-control records.
    pub groups: usize,

    /// Maximum queued requests and retained receipt records in the owner's inbox.
    pub queued_requests: usize,

    /// Maximum configured or requested source-address count.
    pub sources: usize,

    /// Maximum widget membership collected for captures and the requested source set.
    pub source_widgets: usize,

    /// Bound on allocated occurrence identities and materialized frame occurrences.
    pub occurrences: usize,

    /// Maximum distinct source generations retained by prepared groups and the frame.
    pub generations: usize,

    /// Maximum accumulated scene-node charge, including preparation coexistence.
    pub nodes: usize,

    /// Maximum admitted paint nesting and source/host traversal depth.
    pub depth: usize,

    /// Maximum accumulated dependency-edge charge.
    pub dependency_edges: usize,

    /// Maximum accounted retained CPU storage and preparation peak, in bytes.
    pub cpu_bytes: usize,

    /// Maximum accumulated UTF-8 text-byte charge.
    pub text_bytes: usize,

    /// Maximum retained font-generation backing charge, in bytes.
    pub font_bytes: usize,

    /// Resource-byte policy bound; resource-backed source admission remains pending.
    pub resource_bytes: usize,

    /// Frame admission also compares its accumulated CPU-byte charge against this bound.
    pub in_flight_bytes: usize,

    /// Bounds capture visits and combined capture/materialization node work per frame.
    pub capture_nodes_per_frame: usize,

    /// Finite positive request-duration ceiling in seconds; no default is supplied.
    pub max_duration_secs: f32,

    /// Historical-lineage age limit in milliseconds; greater elapsed ages settle canonically.
    pub max_historical_age_ms: u64,
}

impl PresentationLimits {
    pub(crate) fn validate(&self) -> Result<(), PresentationFailure> {
        if [
            self.groups,
            self.queued_requests,
            self.sources,
            self.source_widgets,
            self.occurrences,
            self.generations,
            self.nodes,
            self.depth,
            self.dependency_edges,
            self.cpu_bytes,
            self.text_bytes,
            self.font_bytes,
            self.capture_nodes_per_frame,
        ]
        .contains(&0)
            || !self.max_duration_secs.is_finite()
            || self.max_duration_secs <= 0.0
            || self.max_historical_age_ms == 0
        {
            return Err(PresentationFailure::RefusedBudget);
        }

        Ok(())
    }
}

/// Explicit owner policy consumed at the existing Update/presentation boundary.
/// Changing these values does not itself create a Timeline or alter semantic state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PresentationMotionPolicy {
    /// Whether the owner enables the requested presentation interval.
    pub enabled: bool,

    /// Explicit owner disposition of a reduced-motion preference.
    /// A false value disables nonessential presentation motion in the current Update gate.
    pub allow_nonessential_motion: bool,

    /// Explicit finite count, storage, work and lifetime limits for this policy.
    pub limits: PresentationLimits,
}

/// Opt-in custody of the finite source set starts at the next legal Update.
/// It is needed before replacement so previous paint is certified when produced.
#[derive(Debug, Clone, PartialEq)]
pub struct PresentationConfiguration {
    /// Existing owning widget identity whose subtree bounds source custody.
    pub owner: TreeWidgetId,

    /// Finite unique source addresses configured for that owner.
    pub sources: Vec<PresentationSource>,

    /// Explicit motion and budget policy; no policy defaults are inferred.
    pub policy: PresentationMotionPolicy,
}

impl PresentationConfiguration {
    pub(crate) fn validate(&self) -> Result<(), PresentationFailure> {
        self.policy.limits.validate()?;

        if self.sources.is_empty() || self.sources.len() > self.policy.limits.sources {
            return Err(PresentationFailure::RefusedBudget);
        }

        // Charge configured source capacity before retaining the new configuration.
        if self
            .sources
            .capacity()
            .checked_mul(std::mem::size_of::<PresentationSource>())
            .is_none_or(|bytes| bytes > self.policy.limits.cpu_bytes)
        {
            return Err(PresentationFailure::RefusedBudget);
        }

        for (index, source) in self.sources.iter().enumerate() {
            if self.sources[..index].contains(source) {
                return Err(PresentationFailure::RefusedSource);
            }

            if matches!(source, PresentationSource::Member { .. }) {
                return Err(PresentationFailure::PendingCapability(PendingPresentationCapability::MemberSource));
            }
        }

        Ok(())
    }
}

/// Opaque identity of a queued presentation attempt, distinct from widget or frame identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PresentationRequestId(pub(crate) u64);

/// Opaque presentation-group identity used by the explicit replacement relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PresentationGroupId(pub(crate) u64);

/// Finite causal request queued through the tree's existing deferred presentation inbox.
/// A returned ticket precedes Update reservation, source preparation and execution evidence.
#[derive(Debug, Clone, PartialEq)]
pub struct PresentationRequest {
    /// Monotonic within the configured owner/policy revision.
    /// Nonzero owner cause; an exact repeat of the latest request reuses its ticket,
    /// while a different request must advance the cause within the current configuration revision.
    pub cause: u64,

    /// Requested source recipe or ordered projection set.
    pub composition: PresentationComposition,

    /// Finite duration from zero through the configured ceiling, in seconds.
    /// After ingress admission, zero selects canonical settlement during Update.
    pub duration_secs: f32,

    /// Curve passed to the existing animation when Update reserves a Timeline handle.
    pub easing: Easing,

    /// Replace this live group, or start from canonical content if its bounded
    /// latest receipt already proves completion. Unknown groups are refused.
    /// Update also requires an executed continuation for a live group replacement.
    pub replaces: Option<PresentationGroupId>,

    /// Explicit terminal policy; Canonical is the only represented settlement.
    pub settlement: PresentationSettlement,
}

/// Declared terminal presentation policy, separate from semantic or layout settlement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationSettlement {
    /// Finish with ordinary current canonical presentation.
    Canonical,
}

/// Request/group identities returned by deferred ingress; this is not rendering evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationTicket {
    /// Identity of this causal request attempt.
    pub request: PresentationRequestId,

    /// Identity of the group reserved for this attempt.
    pub group: PresentationGroupId,
}

/// Retained lifecycle outcome reported by the existing presentation owner.
/// Reservation, prepared execution and physical display remain different observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationOutcome {
    /// Update reserved timing/control state; no scene or output success is implied.
    Reserved,

    /// Update reconciled a prepared candidate with a matching App execution association.
    Admitted,

    /// The terminal candidate was reconciled with execution evidence.
    Completed,

    /// The queued request or live control group was cancelled.
    Cancelled,

    /// Update selected ordinary canonical presentation for the interval.
    SettledCanonical,

    /// The explicit motion policy disabled the requested or active interval.
    Disabled,

    /// The current gate recognized a nonempty identity projection with no mask or opacity.
    NoOp,

    /// The attempt failed with its specific admission, source, resource or execution reason.
    Refused(PresentationFailure),
}

/// Bounded latest retained outcome for one ticket.
/// Existing ticket records update in place; records can be evicted by the inbox bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationReceipt {
    /// Request/group identity to which this outcome belongs.
    pub ticket: PresentationTicket,

    /// Latest retained lifecycle result for that ticket.
    pub outcome: PresentationOutcome,
}

/// The existing tree's deferred ingress. Playback/control stays in App Update.
pub(crate) struct PresentationInbox {
    pub configuration: PresentationConfiguration,
    pub revision:      u64,
    pub requests:      Vec<(PresentationTicket, PresentationRequest)>,
    pub receipts:      Vec<PresentationReceipt>,
    last_request:      Option<(PresentationTicket, PresentationRequest)>,
}

impl PresentationInbox {
    pub(crate) fn retained_bytes(&self) -> Result<usize, PresentationFailure> {
        let mut bytes = std::mem::size_of::<Self>();

        for (capacity, size) in [
            (self.configuration.sources.capacity(), 2 * std::mem::size_of::<PresentationSource>()),
            (self.requests.capacity(), std::mem::size_of::<(PresentationTicket, PresentationRequest)>()),
            (self.receipts.capacity(), std::mem::size_of::<PresentationReceipt>()),
        ] {
            bytes = capacity
                .checked_mul(size)
                .and_then(|value| bytes.checked_add(value))
                .ok_or(PresentationFailure::RefusedBudget)?;
        }

        // Queued payloads and the idempotence cache can coexist.
        for request in self
            .requests
            .iter()
            .map(|(_, request)| request)
            .chain(self.last_request.iter().map(|(_, request)| request))
        {
            bytes = request
                .composition
                .retained_bytes()
                .and_then(|value| bytes.checked_add(value))
                .ok_or(PresentationFailure::RefusedBudget)?;
        }

        Ok(bytes)
    }

    pub(crate) fn new(configuration: PresentationConfiguration) -> Result<Self, PresentationFailure> {
        configuration.validate()?;

        Ok(Self {
            configuration,
            revision: 1,
            requests: Vec::new(),
            receipts: Vec::new(),
            last_request: None,
        })
    }

    pub(crate) fn configure(&mut self, configuration: PresentationConfiguration) -> Result<(), PresentationFailure> {
        configuration.validate()?;

        if self.configuration == configuration {
            return Ok(());
        }

        // Check revision capacity before discarding pending requests.
        let revision = self.revision.checked_add(1).ok_or(PresentationFailure::RefusedBudget)?;

        for (ticket, _) in std::mem::take(&mut self.requests) {
            self.record(PresentationReceipt {
                ticket,
                outcome: PresentationOutcome::Cancelled,
            });
        }

        self.configuration = configuration;
        let surplus = self.receipts.len().saturating_sub(self.configuration.policy.limits.queued_requests);
        self.receipts.drain(..surplus);
        self.revision = revision;
        self.last_request = None;

        Ok(())
    }

    pub(crate) fn request(&mut self, request: PresentationRequest) -> Result<PresentationTicket, PresentationFailure> {
        if let Some((ticket, previous)) = &self.last_request {
            // An exact replay retains its already-issued ticket.
            if request == *previous {
                return Ok(*ticket);
            }

            // Different data must advance the owner cause.
            if request.cause <= previous.cause {
                return Err(PresentationFailure::RefusedSource);
            }
        }

        // Bound queue/control storage before allocating either new identity.
        let limits = self.configuration.policy.limits;
        if self.requests.len() >= limits.queued_requests {
            return Err(PresentationFailure::RefusedBudget);
        }

        if request.composition.source_count().is_none_or(|count| count == 0 || count > limits.sources) {
            return Err(PresentationFailure::RefusedBudget);
        }

        let control_peak = request
            .composition
            .retained_bytes()
            .and_then(|bytes| bytes.checked_mul(2))
            .and_then(|bytes| bytes.checked_add(2 * std::mem::size_of::<(PresentationTicket, PresentationRequest)>()))
            .and_then(|bytes| self.retained_bytes().ok().and_then(|retained| bytes.checked_add(retained)));

        if control_peak.is_none_or(|bytes| bytes > limits.cpu_bytes) {
            return Err(PresentationFailure::RefusedBudget);
        }

        request.composition.preliminary_admission()?;
        let sources = request.composition.sources();
        if sources.is_empty() || sources.len() > limits.sources {
            return Err(PresentationFailure::RefusedBudget);
        }

        // Every address must belong to this explicit source configuration.
        if sources.iter().any(|source| !self.configuration.sources.contains(source)) {
            return Err(PresentationFailure::RefusedOwnership);
        }

        // Duplicate addresses would claim the same source twice.
        if sources.iter().enumerate().any(|(index, source)| sources[..index].contains(source)) {
            return Err(PresentationFailure::RefusedOwnership);
        }

        if request.cause == 0 || !request.duration_secs.is_finite() || request.duration_secs < 0.0 || request.duration_secs > limits.max_duration_secs {
            return Err(PresentationFailure::RefusedSource);
        }

        let ticket = PresentationTicket {
            request: PresentationRequestId(super::next_value_id()?),
            group:   PresentationGroupId(super::next_value_id()?),
        };

        self.last_request = Some((ticket, request.clone()));
        self.requests.push((ticket, request));
        Ok(ticket)
    }

    pub(crate) fn record(&mut self, receipt: PresentationReceipt) {
        if let Some(old) = self.receipts.iter_mut().find(|value| value.ticket == receipt.ticket) {
            *old = receipt;
            return;
        }

        // A new ticket evicts the oldest retained record only when the bound is full.
        if self.receipts.len() >= self.configuration.policy.limits.queued_requests {
            self.receipts.remove(0);
        }

        self.receipts.push(receipt);
    }
}
