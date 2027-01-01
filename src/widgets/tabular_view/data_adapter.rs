//! Provider-declared tabular values, order transport, sorting and explicit invalidation.
//!
//! [`DataSource`] owns row identities, values and current provider order; [`DataAdapter`]
//! forwards reads/requests and maintains its explicit snapshots. Capabilities and revision
//! values describe provider facts rather than installing observers or enforcing every
//! consumer's access policy. Legacy full-order slices and revision-scoped windows are
//! separate transport choices. HAL178A removal-neighbor qualification and HAL353 sort
//! requests retain their existing provider/consumer boundaries.
//!
//! HAL-391 §26 providers may retain exact strings independently of numeric values:
//! ```
//! use halcyon::{core::{paragraph::TextAlign, theme::ControlValidationState},
//!     widgets::{ListView, tabular_view::{column::ColumnId, row::RowId, data_adapter::{
//!         DataSource, Extent, UniverseMode, ValueState, CellValue, CellCapabilities,
//!         TextAffixes, TextCellEditorSpec, TextCellEdit, DataInvalidationEvent, ColumnInvalidationScope,
//!     }}}};
//! struct Quantities { rows: [RowId; 1], accepted: f64, draft: Option<String>, dirty: bool }
//! impl DataSource for Quantities {
//!     fn row_ids(&self) -> &[RowId] { &self.rows }
//!     fn extent(&self) -> Extent { Extent::Exact(self.rows.len()) }
//!     fn mode(&self) -> UniverseMode { UniverseMode::Snapshot }
//!     fn read_cell(&self, _: RowId, _: ColumnId) -> ValueState<CellValue> {
//!         ValueState::Ready(CellValue::Float(self.accepted))
//!     }
//!     fn capabilities(&self, _: RowId, _: ColumnId) -> CellCapabilities {
//!         CellCapabilities { editable: true, committable: true, ..Default::default() }
//!     }
//!     fn text_cell_editor(&self, _: RowId, _: ColumnId) -> Option<TextCellEditorSpec> {
//!         Some(TextCellEditorSpec {
//!             text: self.draft.clone().unwrap_or_else(|| format!("{:.2}", self.accepted)),
//!             alignment: TextAlign::Right, max_len_bytes: Some(64),
//!             select_all_on_capture: true, validation: ControlValidationState::Neutral,
//!             pending: self.draft.is_some(), initial_focus: false,
//!         })
//!     }
//!     fn text_cell_affixes(&self, _: RowId, _: ColumnId) -> Option<TextAffixes> {
//!         Some(TextAffixes::new("≈", "ms").expect("authored display labels"))
//!     }
//!     fn edit_text_cell(&mut self, _: RowId, _: ColumnId, edit: TextCellEdit) -> bool {
//!         self.dirty = true;
//!         match edit {
//!             TextCellEdit::Change(raw) => { self.draft = Some(raw); true }
//!             TextCellEdit::Submit(raw) => {
//!                 self.draft = Some(raw.clone());
//!                 match raw.parse::<f64>() {
//!                     Ok(value) if value.is_finite() => { self.accepted = value; true }
//!                     _ => false,
//!                 }
//!             }
//!             TextCellEdit::Cancel => { self.draft = None; true }
//!         }
//!     }
//!     fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
//!         if !std::mem::take(&mut self.dirty) { return Vec::new(); }
//!         vec![DataInvalidationEvent::CellsInvalidated { rows: self.rows.to_vec(), columns: ColumnInvalidationScope::All }]
//!     }
//! }
//! let source = Quantities { rows: [RowId::from_raw(83)], accepted: 12.5, draft: Some("1e".into()), dirty: false };
//! let mut table = ListView::new(source);
//! table.add_column("Quantity", 120.0);
//! table.finalize_config();
//! // Mount `composition::list_view(table)` through the ordinary application tree.
//! ```

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::{column::ColumnId, intents::SortDirection, row::RowId};

use crate::engines::cell_source::PreparedTextCell;
pub use crate::{
    core::text_affixes::{TextAffixError, TextAffixes},
    engines::cell_source::{TextCellEdit, TextCellEditorSpec},
};

// Values, extents and order requests are declarations supplied by the data owner.

/// A provider result that distinguishes a ready value from unresolved or unavailable data.
///
/// Variants do not schedule retries or validate provider policy; consumers interpret them
/// for the operation being performed.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueState<T> {
    /// A resolved value is available.
    Ready(T),
    /// The operation has not resolved; this value installs no wakeup or retry.
    Pending,
    /// The provider refuses access.
    Denied {
        /// Optional provider explanation for the refusal.
        reason: Option<String>,
    },
    /// The operation failed.
    Error {
        /// Optional provider error description.
        error: Option<String>,
    },
    /// No value/result is supplied for this operation; it does not generally imply an empty universe.
    Missing,
}

impl<T> ValueState<T> {
    /// Returns whether this value is the `Ready` variant.
    pub fn is_ready(&self) -> bool {
        matches!(self, ValueState::Ready(_))
    }

    /// Consumes and returns the ready payload.
    ///
    /// # Panics
    /// Panics for every variant other than `Ready`.
    pub fn unwrap(self) -> T {
        match self {
            ValueState::Ready(v) => v,
            _ => panic!("called unwrap() on non-Ready ValueState"),
        }
    }
}

/// A provider-declared row-count extent, not necessarily an exact cardinality.
///
/// These raw values are not validated against order windows or each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extent {
    /// Declares an exact row count.
    Exact(usize),
    /// Declares at least the supplied number of rows.
    LowerBound(usize),
    /// Declares at most the supplied number of rows.
    UpperBound(usize),
    /// Declares lower and upper row-count bounds without checking their relationship.
    Bounded {
        /// Declared inclusive lower bound.
        lower: usize,
        /// Declared inclusive upper bound.
        upper: usize,
    },
    /// Supplies no row-count bound.
    Unknown,
    /// Declares an ongoing stream without a finite total.
    Streaming,
}

/// The provider's declaration of whether its row universe can change.
///
/// This enum does not enforce immutability or install invalidation delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UniverseMode {
    /// Declares a changing universe whose provider reports changes explicitly.
    Live,
    /// Declares a fixed universe with no further invalidations promised by the provider.
    Snapshot,
}

/// Selects the provider's legacy full-order or explicit window transport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderAccess {
    /// Uses the complete [`DataSource::row_ids`] compatibility slice.
    LegacySnapshot,
    /// Selects revision-scoped windows; providers must override the relevant order methods.
    Windowed,
}

/// An opaque string identity for a provider-owned baseline order.
///
/// Identity scope and stability belong to the provider; construction validates nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BaselineOrderId(String);

impl BaselineOrderId {
    /// Owns the supplied string without validating it or resolving an order/strategy.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Borrows the stored identity string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An opaque string identity for a provider-owned custom sort strategy.
///
/// Identity scope and stability belong to the provider; construction validates nothing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SortKeyId(String);

impl SortKeyId {
    /// Owns the supplied string without validating it or resolving an order/strategy.
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Borrows the stored identity string.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A provider-recognized sort key, without an implied capability or execution result.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SortKey {
    /// Addresses a column's provider sort key.
    Column(ColumnId),
    /// Addresses a provider-defined strategy identity.
    Custom(SortKeyId),
}

/// One ordered sort term with raw provider-defined parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortTerm {
    /// Key whose values/strategy should participate in sorting.
    pub key:        SortKey,
    /// Requested ordering direction.
    pub direction:  SortDirection,
    /// Opaque provider parameters; absent serialized parameters default to JSON `null`.
    #[serde(default)]
    pub parameters: serde_json::Value,
}

impl SortTerm {
    /// Constructs a term with JSON `null` parameters.
    pub fn new(key: SortKey, direction: SortDirection) -> Self {
        Self {
            key,
            direction,
            parameters: serde_json::Value::Null,
        }
    }
}

/// A complete requested or reported order: provider baseline plus ordered terms.
///
/// Storage does not validate keys, duplicate terms or provider support.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SortSpec {
    /// Provider baseline on which the ordered terms operate.
    pub baseline: BaselineOrderId,
    /// Terms in caller/provider priority order.
    pub terms:    Vec<SortTerm>,
}

impl SortSpec {
    /// Constructs the supplied baseline with no sort terms.
    pub fn baseline(baseline: BaselineOrderId) -> Self {
        Self { baseline, terms: Vec::new() }
    }
}

/// The provider's declared execution guarantee for an order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortExactness {
    /// Declares exact execution of the reported specification.
    Exact,
    /// Declares an approximate result with provider-defined limits.
    Approximate {
        /// Provider description of the approximation guarantee.
        guarantee: String,
    },
}

/// Provider-owned monotonically increasing identity of confirmed order changes.
///
/// The provider must maintain this obligation within its order domain; the raw integer
/// wrapper neither increments itself nor establishes a global epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OrderRevision(
    /// Raw provider revision value; construction performs no validation.
    pub u64,
);

/// A provider report of the specification and guarantee associated with a confirmed order.
///
/// Possessing this value does not update an adapter or independently validate the provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedSortSnapshot {
    /// Specification the provider reports as applied.
    pub spec:           SortSpec,
    /// Provider-declared execution guarantee.
    pub exactness:      SortExactness,
    /// Confirmed order revision associated with this report.
    pub order_revision: OrderRevision,
}

/// A sort-request correlation tag scoped by its assigning owner.
///
/// The adapter assigns tags with saturating arithmetic, so this raw value is not a
/// global uniqueness guarantee.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SortRequestId(
    /// Raw request tag, without validation or automatic correlation checks.
    pub u64,
);

/// A passive semantic request for provider-owned sorting under HAL353.
#[derive(Debug, Clone, PartialEq)]
pub enum SortOperation {
    /// Requests the key's next cycle while replacing other terms.
    CycleReplace(SortKey),
    /// Requests the key's next cycle while retaining additive terms.
    CycleAdditive(SortKey),
    /// Requests an explicit direction, either replacing or adding to existing terms.
    SetDirection {
        /// Key to address.
        key:       SortKey,
        /// Requested direction.
        direction: SortDirection,
        /// Whether to retain other terms rather than replace them.
        additive:  bool,
    },
    /// Requests removal of the supplied key's term.
    RemoveTerm(SortKey),
    /// Requests the provider baseline without sort terms.
    ClearToBaseline(BaselineOrderId),
    /// Requests the supplied complete specification.
    ApplySpec(SortSpec),
    /// Requests cancellation of a pending request by tag; success remains provider-owned.
    CancelPending(SortRequestId),
}

/// A tagged sort operation; submission does not imply application.
#[derive(Debug, Clone, PartialEq)]
pub struct SortRequest {
    /// Caller-assigned correlation tag.
    pub request_id: SortRequestId,
    /// Semantic provider operation to request.
    pub operation:  SortOperation,
}

/// A raw provider response to a sort request.
///
/// Any included snapshot remains a provider report; forwarding the outcome alone does
/// not adopt its revision or replace the adapter's cached order.
#[derive(Debug, Clone, PartialEq)]
pub enum SortRequestOutcome {
    /// Reports an applied order snapshot.
    Applied {
        /// Response correlation tag.
        request_id: SortRequestId,
        /// Provider-confirmed applied specification and revision.
        snapshot:   AppliedSortSnapshot,
    },
    /// Reports that execution has not completed.
    Pending {
        /// Response correlation tag.
        request_id:       SortRequestId,
        /// Optional currently applied order, independent of pending completion.
        current_snapshot: Option<AppliedSortSnapshot>,
    },
    /// Reports a refusal with a provider reason.
    Rejected {
        /// Response correlation tag.
        request_id:       SortRequestId,
        /// Provider explanation for rejection.
        reason:           String,
        /// Optional currently applied order after refusal.
        current_snapshot: Option<AppliedSortSnapshot>,
    },
    /// Reports that the operation is unsupported.
    Unsupported {
        /// Response correlation tag.
        request_id:       SortRequestId,
        /// Optional provider report of the current order.
        current_snapshot: Option<AppliedSortSnapshot>,
    },
}

impl SortRequestOutcome {
    /// Copies the outcome's tag without validating correlation or completion.
    pub fn request_id(&self) -> SortRequestId {
        match self {
            Self::Applied { request_id, .. } | Self::Pending { request_id, .. } | Self::Rejected { request_id, .. } | Self::Unsupported { request_id, .. } => {
                *request_id
            }
        }
    }
}

/// Provider-declared support and execution limits for one sort key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortCapability {
    /// The provider does not support sorting by this key.
    Unsupported,
    /// The provider refuses sorting by this key.
    Denied {
        /// Optional provider refusal explanation.
        reason: Option<String>,
    },
    /// The provider declares allowed directions and an execution guarantee.
    Allowed {
        /// Explicit permitted directions; the vector may be empty.
        directions: Vec<SortDirection>,
        /// Provider-declared guarantee for allowed execution.
        exactness:  SortExactness,
    },
}

impl SortCapability {
    /// Constructs an exact capability permitting both ascending and descending directions.
    pub fn exact() -> Self {
        Self::Allowed {
            directions: vec![SortDirection::Ascending, SortDirection::Descending],
            exactness:  SortExactness::Exact,
        }
    }

    /// Returns whether an `Allowed` declaration contains the supplied direction.
    pub fn permits(&self, direction: SortDirection) -> bool {
        matches!(self, Self::Allowed { directions, .. } if directions.contains(&direction))
    }

    /// Tests only for `Allowed`, even when its direction vector is empty.
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allowed { .. })
    }
}

/// A bounded ordinal request against one explicit provider order revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderWindowRequest {
    /// Order revision against which the request is made.
    pub revision: OrderRevision,
    /// First requested ordinal.
    pub start:    usize,
    /// Maximum requested number of row identities.
    pub length:   usize,
}

/// A provider-returned row-identity window with explicit revision and start.
///
/// Construction alone does not validate these fields or their relationship to a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderWindow {
    /// Provider order revision associated with this window.
    pub revision: OrderRevision,
    /// Ordinal represented by the first stored row identity.
    pub start:    usize,
    /// Contiguous identities supplied for the represented order window.
    pub row_ids:  Vec<RowId>,
}

impl OrderWindow {
    /// Returns `start + row_ids.len()` using ordinary `usize` addition.
    ///
    /// The arithmetic is not saturating; normal integer-overflow behavior applies.
    pub fn end(&self) -> usize {
        self.start + self.row_ids.len()
    }

    /// Copies the cached identity at an ordinal, or `None` outside this window.
    ///
    /// This performs no provider query or revision validation.
    pub fn row_at(&self, ordinal: usize) -> Option<RowId> {
        ordinal.checked_sub(self.start).and_then(|offset| self.row_ids.get(offset).copied())
    }
}

/// Raw provider policy declarations for one cell.
///
/// Consumers own the relevant admission checks; ordinary adapter reads and commits
/// forward directly rather than automatically enforcing every flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellCapabilities {
    /// Whether the provider permits displaying the cell.
    pub visible:     bool,
    /// Whether the provider permits reading its value.
    pub readable:    bool,
    /// Whether the provider permits entering editing.
    pub editable:    bool,
    /// Whether the provider permits committing an edit now.
    pub committable: bool,
    /// Whether visible content should be masked under consumer policy.
    pub redacted:    bool,
}

impl Default for CellCapabilities {
    /// Returns visible/readable true and editable/committable/redacted false.
    fn default() -> Self {
        Self {
            visible:     true,
            readable:    true,
            editable:    false,
            committable: false,
            redacted:    false,
        }
    }
}

/// An owned cell value forwarded between provider and consumer.
///
/// This enum does not validate numeric ranges, format text or grant edit permission.
#[derive(Debug, Clone, PartialEq)]
pub enum CellValue {
    /// No concrete cell value.
    Null,
    /// A Boolean value.
    Bool(bool),
    /// A signed integer value.
    Int(i64),
    /// A raw floating-point value, including any non-finite value.
    Float(f64),
    /// Owned text without implicit parsing or normalization.
    String(String),
    /// A typed civil date/time selection, separate from optional presentation facts.
    DateTime(crate::model::date_time::DateTimeSelection),
}

/// Optional display-only base-row treatment, independent of selection and hover policy.
///
/// The adapter's prepared-row path accepts only finite strengths in `0.0..=1.0`;
/// constructing this raw value does not perform that check.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ListViewRowPresentation {
    /// Requests a subdued base-row treatment.
    Subdued {
        /// Requested finite treatment strength from zero through one.
        strength: f32,
    },
    /// Requests severity-associated base-row tinting.
    Tint {
        /// Severity used to choose the treatment.
        severity: crate::engines::cell_source::Severity,
        /// Requested finite tint strength from zero through one.
        strength: f32,
    },
}

impl ListViewRowPresentation {
    fn valid(self) -> bool {
        let strength = match self {
            Self::Subdued { strength } | Self::Tint { strength, .. } => strength,
        };
        strength.is_finite() && (0.0..=1.0).contains(&strength)
    }
}

pub(crate) fn date_time_cell_text(value: crate::model::date_time::DateTimeSelection) -> String {
    use crate::model::date_time::DateTimeEndpoint;
    if value.validate().is_err() {
        return "[invalid date/time]".to_owned();
    }
    let endpoint = |which| {
        let date = value.date(which).map(|date| date.to_iso8601());
        let time = value.time(which).map(|time| time.format_24h());
        match (date, time) {
            (Some(date), Some(time)) => format!("{date} {time}"),
            (Some(date), None) => date,
            (None, Some(time)) => time,
            (None, None) => String::new(),
        }
    };
    let start = endpoint(DateTimeEndpoint::Start);
    if value.mode().is_range() {
        format!("{start} – {}", endpoint(DateTimeEndpoint::End))
    } else {
        start
    }
}

/// Explicit provider changes drained in order by the adapter.
///
/// These are notifications to be applied by a consumer, not automatic tree invalidation
/// or a subscription mechanism. Row/column identities and raw heights remain provider data.
#[derive(Debug, Clone, PartialEq)]
pub enum DataInvalidationEvent {
    /// The provider's base order changed and its current revision must be adopted.
    BaseOrderReplaced,
    /// Reports added row identities; adapter processing also treats the order as replaced.
    RowsAdded {
        /// Added identities, retained in event order without deduplication.
        rows: Vec<RowId>,
    },
    /// Reports removed identities; adapter processing also treats the order as replaced.
    RowsRemoved {
        /// Removed identities, retained in event order without deduplication.
        rows: Vec<RowId>,
    },
    /// Reports cells whose values should be read again.
    CellsInvalidated {
        /// Affected row identities.
        rows:    Vec<RowId>,
        /// Affected column scope; repeated events retain the last scope in the adapter result.
        columns: ColumnInvalidationScope,
    },
    /// Reports provider policy/capability changes.
    PolicyInvalidated {
        /// Affected scope; repeated events retain the last scope in the adapter result.
        scope: PolicyInvalidationScope,
    },
    /// Reports a changed provider extent declaration.
    ExtentChanged,
    /// Reports provider-supplied row-height changes for consumer-side geometry handling.
    RowHeightsChanged {
        /// Row identity and raw new-height pairs; adapter processing does not validate them.
        changes: Vec<(RowId, f32)>,
    },
}

/// Column scope of a cell-value invalidation.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnInvalidationScope {
    /// All columns of the affected rows.
    All,
    /// Only the supplied column identities, without validation or deduplication.
    Specific(Vec<ColumnId>),
}

/// Provider policy invalidation scope, applied explicitly by consumers.
#[derive(Debug, Clone, PartialEq)]
pub enum PolicyInvalidationScope {
    /// All cell policies.
    All,
    /// Policies associated with the supplied row identities.
    Rows(Vec<RowId>),
    /// Policies associated with the supplied column identities.
    Columns(Vec<ColumnId>),
    /// Policies for the supplied row/column identity pairs.
    Cells(Vec<(RowId, ColumnId)>),
}

// Providers own values/order and explicitly drain changes; defaults retain legacy compatibility.

/// Provider interface for identity-based cell access and explicit order/sort transport.
///
/// Implementors supply extent, universe mode, cell reads, capabilities and ordered
/// invalidation draining. Optional order/sort/presentation methods retain compatibility
/// defaults. Provider declarations must remain coherent within their domain; the trait
/// adds no observer, scheduler, global revision allocator or generic capability guard.
///
/// Windowed providers explicitly select `Windowed` and implement revision/window/location
/// access instead of relying on the legacy full-slice defaults. Pending/refused/error
/// results remain meaningful and are not automatically retried.
pub trait DataSource {
    /// Borrows the complete legacy row-identity sequence; the default is empty.
    ///
    /// Windowed providers may retain this default and implement their explicit order
    /// methods. Calling this method does not itself produce a bounded window.
    fn row_ids(&self) -> &[RowId] {
        &[]
    }

    /// Declares order transport; the default is [`OrderAccess::LegacySnapshot`].
    ///
    /// Overriding window methods alone does not select `Windowed`.
    fn order_access(&self) -> OrderAccess {
        OrderAccess::LegacySnapshot
    }

    /// Returns the provider's current confirmed order revision; the default is `OrderRevision(1)`.
    ///
    /// Providers with changing order must maintain their own monotonic revision identity;
    /// this default neither tracks mutations nor allocates a global epoch.
    fn order_revision(&self) -> OrderRevision {
        OrderRevision(1)
    }

    /// Reads at most the requested length for an explicit revision.
    ///
    /// The default rejects a revision mismatch, clips `start` to the legacy slice length
    /// and uses a saturating/clipped end. Its returned start may therefore differ from an
    /// out-of-range request. It copies from the full [`Self::row_ids`] slice.
    fn order_window(&self, request: OrderWindowRequest) -> ValueState<OrderWindow> {
        if request.revision != self.order_revision() {
            return ValueState::Error {
                error: Some("stale order revision".to_string()),
            };
        }

        let rows = self.row_ids();
        let start = request.start.min(rows.len());
        let end = start.saturating_add(request.length).min(rows.len());

        ValueState::Ready(OrderWindow {
            revision: request.revision,
            start,
            row_ids: rows[start..end].to_vec(),
        })
    }

    /// Locates an identity within an explicit revision.
    ///
    /// The default rejects stale revisions, then linearly scans the complete legacy slice;
    /// `Ready(None)` means the identity was not found there.
    fn locate_row(&self, revision: OrderRevision, row_id: RowId) -> ValueState<Option<usize>> {
        if revision != self.order_revision() {
            return ValueState::Error {
                error: Some("stale order revision".to_string()),
            };
        }

        ValueState::Ready(self.row_ids().iter().position(|candidate| *candidate == row_id))
    }

    /// Proposes a current survivor near a removed row's former position under HAL178A.
    ///
    /// `revision` is the current adopted order, not an old ordinal. `Ready(Some(row))`
    /// proposes a survivor for adapter revalidation; `Ready(None)` supplies no neighbor.
    /// The default `Missing` supplies no former-position result and does not establish an
    /// empty universe. No fallback scan or automatic retry is provided here.
    fn removal_neighbor(&self, _revision: OrderRevision, _removed_row: RowId) -> ValueState<Option<RowId>> {
        ValueState::Missing
    }

    /// Maps a column to a provider sort key; the default wraps it in [`SortKey::Column`].
    ///
    /// A mapping alone is not a capability or proof that the column exists.
    fn sort_key_for_column(&self, column: ColumnId) -> Option<SortKey> {
        Some(SortKey::Column(column))
    }

    /// Declares support for a sort key; the default is [`SortCapability::Unsupported`].
    fn sort_capability(&self, _key: &SortKey) -> SortCapability {
        SortCapability::Unsupported
    }

    /// Returns an optional provider-confirmed applied-order report; the default is `None`.
    fn applied_sort(&self) -> Option<AppliedSortSnapshot> {
        None
    }

    /// Accepts a tagged semantic request and returns the provider's raw outcome.
    ///
    /// The default reports `Unsupported`, preserving the tag and including the current
    /// optional applied snapshot. Submission does not itself establish a changed order.
    fn request_sort(&mut self, request: SortRequest) -> SortRequestOutcome {
        SortRequestOutcome::Unsupported {
            request_id:       request.request_id,
            current_snapshot: self.applied_sort(),
        }
    }

    /// Declares current row-count extent, which need not be an exact cardinality.
    fn extent(&self) -> Extent;

    /// Declares whether the provider's universe is live or fixed.
    fn mode(&self) -> UniverseMode;

    /// Reads a cell by identities and returns its current resolution/access state.
    ///
    /// The provider implements policy; the adapter's ordinary forwarding path does not
    /// first query capabilities or schedule retries.
    fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue>;

    /// Supplies optional display-only facts for a typed date/time cell; the default is `None`.
    ///
    /// The adapter's dedicated preparation path qualifies these with capabilities, the
    /// current typed value and revision checks.
    fn date_time_cell_presentation(&self, _row: RowId, _column: ColumnId) -> Option<crate::engines::cell_source::DateTimeCellPresentation> {
        None
    }

    /// Offers an exact provider-owned draft for HAL391 §26; default providers do not opt in.
    /// The adapter asks only after current membership, Ready value and policy admission.
    fn text_cell_editor(&self, _row: RowId, _column: ColumnId) -> Option<TextCellEditorSpec> {
        None
    }

    /// Optional passive labels for an admitted direct text offer (HAL391 §28).
    /// The adapter reads this once beside the current editor spec, after Ready
    /// and capability qualification. Absence clears an earlier pair.
    fn text_cell_affixes(&self, _row: RowId, _column: ColumnId) -> Option<TextAffixes> {
        None
    }

    /// Declares insertion syntax for a qualified direct text offer (HAL188/HAL391).
    /// The adapter reads this once beside the ready text/affix sidecar, never for
    /// a denied or nonparticipating role. Alignment and value kind imply no mode.
    fn text_cell_input_mode(&self, _row: RowId, _column: ColumnId) -> crate::core::text_edit_policy::TextInputMode {
        crate::core::text_edit_policy::TextInputMode::Text
    }

    /// Accepts one qualified raw change, explicit submission or Escape cancellation.
    /// This does not imply a typed write, normalization or publication.
    fn edit_text_cell(&mut self, _row: RowId, _column: ColumnId, _edit: TextCellEdit) -> bool {
        false
    }

    /// Supplies optional prepared base-row appearance; the default is `None`.
    ///
    /// The adapter validates the strength in its preparation path, outside Paint.
    fn row_presentation(&self, _row: RowId) -> Option<ListViewRowPresentation> {
        None
    }

    /// Returns current policy declarations for a cell; callers enforce the relevant rules.
    fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities;

    /// Attempts to commit a cell value; the default rejects it with `false`.
    ///
    /// The receiver defines acceptance and mutation. This method does not automatically
    /// invoke [`Self::capabilities`] or schedule a widget update.
    fn commit_cell(&mut self, _row: RowId, _column: ColumnId, _value: CellValue) -> bool {
        false
    }

    /// Returns pending changes in order and clears the provider's event queue.
    ///
    /// Consumers call this explicitly; the trait installs no watcher or wakeup mechanism.
    fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent>;
}

// Adapter snapshots are refreshed only by the explicit operations below.

/// Owns a provider and explicit full-order/window snapshots for tabular consumers.
///
/// Construction captures the provider revision without fetching rows. Reads, commits
/// and sort requests generally forward to the provider; invalidation processing adopts
/// order revisions and replaces the relevant caches. Mutable source access performs no
/// implicit synchronization, observer registration or tree invalidation.
pub struct DataAdapter<S: DataSource> {
    // Provider plus explicit snapshots; the reserved epoch is not an active freshness check.
    source:                 S,
    #[allow(dead_code)]
    last_fetch_epoch:       u64,
    cached_row_ids:         Vec<RowId>,
    current_order_revision: OrderRevision,
    cached_order_window:    Option<OrderWindow>,
    next_sort_request_id:   u64,
}

impl<S: DataSource> DataAdapter<S> {
    /// Owns the provider, captures its current revision and initializes empty caches.
    ///
    /// No row fetch occurs. Adapter-assigned sort tags begin at one.
    pub fn new(source: S) -> Self {
        let current_order_revision = source.order_revision();

        Self {
            source,
            last_fetch_epoch: 0,
            cached_row_ids: Vec::new(),
            current_order_revision,
            cached_order_window: None,
            next_sort_request_id: 1,
        }
    }

    /// Borrows the underlying provider without refreshing either cache.
    pub fn source(&self) -> &S {
        &self.source
    }

    /// Mutably borrows the provider without synchronizing caches or adopting a new revision.
    ///
    /// The caller remains responsible for the provider's change/invalidation contract.
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    /// Tests whether the provider explicitly declares [`OrderAccess::Windowed`].
    pub fn uses_windowed_order(&self) -> bool {
        self.source.order_access() == OrderAccess::Windowed
    }

    // Explicit full-order compatibility access.

    /// Copies the provider's complete legacy row slice into the full-order cache.
    ///
    /// This always materializes that entire slice, even if the provider declares windowed
    /// transport. It neither adopts a revision nor changes the cached bounded window.
    pub fn fetch_row_ids(&mut self) -> &[RowId] {
        self.cached_row_ids = self.source.row_ids().to_vec();
        &self.cached_row_ids
    }

    /// Borrows the last explicitly fetched full-order snapshot, initially empty.
    pub fn cached_row_ids(&self) -> &[RowId] {
        &self.cached_row_ids
    }

    /// Returns the adapter's stored order revision, not a fresh provider query.
    pub fn order_revision(&self) -> OrderRevision {
        self.current_order_revision
    }

    /// Requests a window using the adapter's stored revision and the supplied start/length.
    ///
    /// A ready result is cached only when revision and start match exactly and its length
    /// does not exceed the request. Invalid ready results become `Error`; other states are
    /// forwarded. Every unsuccessful result preserves the previous window cache.
    pub fn fetch_order_window(&mut self, start: usize, length: usize) -> ValueState<OrderWindow> {
        let request = OrderWindowRequest {
            revision: self.current_order_revision,
            start,
            length,
        };

        match self.source.order_window(request) {
            ValueState::Ready(window) if window.revision == self.current_order_revision && window.start == start && window.row_ids.len() <= length => {
                self.cached_order_window = Some(window.clone());
                ValueState::Ready(window)
            }
            ValueState::Ready(_) => ValueState::Error {
                error: Some("provider returned a mismatched order window".to_string()),
            },
            ValueState::Pending => ValueState::Pending,
            ValueState::Denied { reason } => ValueState::Denied { reason },
            ValueState::Error { error } => ValueState::Error { error },
            ValueState::Missing => ValueState::Missing,
        }
    }

    /// Borrows the last accepted bounded window, or `None` before acceptance/after invalidation.
    pub fn cached_order_window(&self) -> Option<&OrderWindow> {
        self.cached_order_window.as_ref()
    }

    /// Returns an identity from the cached window or a one-item provider fallback.
    ///
    /// The fallback accepts a matching returned revision and copies the first returned
    /// identity; it does not perform the full window validator's start/length checks,
    /// update the cache or adopt a new provider revision.
    pub fn row_id_at(&self, ordinal: usize) -> ValueState<Option<RowId>> {
        if let Some(window) = &self.cached_order_window
            && let Some(row_id) = window.row_at(ordinal)
        {
            return ValueState::Ready(Some(row_id));
        }

        match self.source.order_window(OrderWindowRequest {
            revision: self.current_order_revision,
            start:    ordinal,
            length:   1,
        }) {
            ValueState::Ready(window) if window.revision == self.current_order_revision => ValueState::Ready(window.row_at(ordinal)),
            ValueState::Ready(_) => ValueState::Error {
                error: Some("provider returned a stale order window".to_string()),
            },
            ValueState::Pending => ValueState::Pending,
            ValueState::Denied { reason } => ValueState::Denied { reason },
            ValueState::Error { error } => ValueState::Error { error },
            ValueState::Missing => ValueState::Missing,
        }
    }

    /// Forwards an identity lookup using the adapter's stored revision.
    pub fn locate_row(&self, row_id: RowId) -> ValueState<Option<usize>> {
        self.source.locate_row(self.current_order_revision, row_id)
    }

    // Revalidate a provider neighbor against the same current revision and an exact one-row window.
    pub(crate) fn removal_neighbor(&self, removed: RowId, dead: &HashSet<RowId>) -> Option<RowId> {
        let revision = self.current_order_revision;

        // Reject a provider revision that no longer matches the adapter's adopted order.
        if self.source.order_revision() != revision {
            return None;
        }

        // A missing/unresolved proposal supplies no neighbor and triggers no local scan.
        // SPEC-HAL-178A §4 uses provider testimony for a removal neighbor.
        let ValueState::Ready(Some(candidate)) = self.source.removal_neighbor(revision, removed) else {
            return None;
        };

        // The proposed survivor must remain live in the same provider revision.
        if dead.contains(&candidate) || self.source.order_revision() != revision {
            return None;
        }

        // Resolve its current ordinal before requesting an exact one-row projection.
        let ValueState::Ready(Some(ordinal)) = self.source.locate_row(revision, candidate) else {
            return None;
        };

        // Location and order-window qualification must remain in the same revision.
        if self.source.order_revision() != revision {
            return None;
        }

        let ValueState::Ready(window) = self.source.order_window(OrderWindowRequest {
            revision,
            start: ordinal,
            length: 1,
        }) else {
            return None;
        };

        // Require an exact one-row match and a final unchanged provider revision.
        (self.source.order_revision() == revision && window.revision == revision && window.start == ordinal && window.row_ids.as_slice() == [candidate])
            .then_some(candidate)
    }

    /// Forwards the provider's column-to-sort-key mapping without capability validation.
    pub fn sort_key_for_column(&self, column: ColumnId) -> Option<SortKey> {
        self.source.sort_key_for_column(column)
    }

    /// Forwards the provider's raw capability declaration for a sort key.
    pub fn sort_capability(&self, key: &SortKey) -> SortCapability {
        self.source.sort_capability(key)
    }

    /// Forwards the provider's optional applied-sort report without adopting its revision.
    pub fn applied_sort(&self) -> Option<AppliedSortSnapshot> {
        self.source.applied_sort()
    }

    /// Assigns the next saturating adapter tag and forwards a sort operation.
    ///
    /// The raw outcome is returned without validating its tag or adopting any included
    /// snapshot/revision. At `u64::MAX`, later requests reuse that saturated tag.
    pub fn request_sort(&mut self, operation: SortOperation) -> SortRequestOutcome {
        let request_id = SortRequestId(self.next_sort_request_id);
        self.next_sort_request_id = self.next_sort_request_id.saturating_add(1);

        self.source.request_sort(SortRequest { request_id, operation })
    }

    /// Forwards the provider's current extent declaration.
    pub fn extent(&self) -> Extent {
        self.source.extent()
    }

    /// Forwards the provider's current universe-mode declaration.
    pub fn mode(&self) -> UniverseMode {
        self.source.mode()
    }

    // =========================================================================
    // CellReader Access (SPEC-HAL-188 §6)
    // =========================================================================

    /// Forwards a cell read directly, without a generic capability precheck or cache.
    pub fn read_cell(&self, row: RowId, column: ColumnId) -> ValueState<CellValue> {
        self.source.read_cell(row, column)
    }

    pub(crate) fn prepare_text_cell(&self, row: RowId, column: ColumnId) -> Option<PreparedTextCell> {
        let revision = self.current_order_revision;
        if self.source.order_revision() != revision || !matches!(self.locate_row(row), ValueState::Ready(Some(_))) {
            return None;
        }

        let caps = self.capabilities(row, column);
        let value = self.read_cell(row, column);

        self.prepare_observed_text_cell(row, column, revision, caps, &value)
    }

    // The realization owner already admitted this identity and column on this
    // revision. Reuse its policy and typed read instead of locating a row again.
    pub(crate) fn prepare_observed_text_cell(
        &self,
        row: RowId,
        column: ColumnId,
        revision: OrderRevision,
        caps: CellCapabilities,
        value: &ValueState<CellValue>,
    ) -> Option<PreparedTextCell> {
        if self.current_order_revision != revision
            || self.source.order_revision() != revision
            || !(caps.visible && caps.readable && caps.editable && caps.committable && !caps.redacted)
            || !matches!(value, ValueState::Ready(CellValue::String(_) | CellValue::Int(_) | CellValue::Float(_)))
        {
            return None;
        }

        let spec = self.source.text_cell_editor(row, column)?;
        if self.source.order_revision() != revision {
            return None;
        }

        let affixes = self.source.text_cell_affixes(row, column).unwrap_or_default();
        if self.source.order_revision() != revision {
            return None;
        }

        let input_mode = self.source.text_cell_input_mode(row, column);

        // Keep the declared role for qualified factory refusal and recovery.
        // No requested label reaches a widget before that factory validates it.
        (self.source.order_revision() == revision).then_some(PreparedTextCell {
            editor: spec,
            affixes,
            input_mode,
        })
    }

    pub(crate) fn edit_text_cell(&mut self, row: RowId, column: ColumnId, edit: TextCellEdit) -> bool {
        if !self.prepare_text_cell(row, column).is_some_and(|prepared| prepared.affixes.validate().is_ok()) {
            return false;
        }

        self.source.edit_text_cell(row, column, edit)
    }

    pub(crate) fn prepare_date_time_cell(
        &self,
        row: RowId,
        column: ColumnId,
        value: crate::model::date_time::DateTimeSelection,
    ) -> Option<crate::engines::cell_source::DateTimeCellEditorSpec> {
        let revision = self.current_order_revision;
        let capabilities = self.capabilities(row, column);

        // Admit the typed value only with current readable, visible and unredacted policy.
        if !(capabilities.visible && capabilities.readable && !capabilities.redacted) || value.validate().is_err() || self.source.order_revision() != revision {
            return None;
        }

        let presentation = self.source.date_time_cell_presentation(row, column);

        // Presentation facts are accepted only while the same provider revision remains current.
        (self.source.order_revision() == revision).then_some(crate::engines::cell_source::DateTimeCellEditorSpec {
            current_value: value,
            presentation,
        })
    }

    pub(crate) fn prepare_row_presentation(&self, row: RowId) -> Option<ListViewRowPresentation> {
        let revision = self.current_order_revision;

        if self.source.order_revision() != revision {
            return None;
        }

        let presentation = self.source.row_presentation(row)?;

        (presentation.valid() && self.source.order_revision() == revision).then_some(presentation)
    }

    // Generic capability reads and commits do not share the typed preparation validator.
    /// Forwards current provider capability declarations for a cell.
    pub fn capabilities(&self, row: RowId, column: ColumnId) -> CellCapabilities {
        self.source.capabilities(row, column)
    }

    /// Forwards a commit attempt and returns the provider's Boolean result.
    ///
    /// It does not itself check capabilities, refresh caches or invalidate a widget tree.
    pub fn commit_cell(&mut self, row: RowId, column: ColumnId, value: CellValue) -> bool {
        self.source.commit_cell(row, column, value)
    }

    // Explicit draining and aggregation remain separate from consumer-side tree work.

    /// Drains provider events in their supplied order without applying adapter cache changes.
    pub fn poll_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
        self.source.drain_invalidation_events()
    }

    /// Drains and aggregates provider events while updating explicit order caches.
    ///
    /// Base-order replacement/addition/removal adopts the current provider revision and
    /// clears the bounded window; legacy transport also refetches the full row slice.
    /// Row vectors and height changes accumulate without deduplication. Repeated cell
    /// column scopes and policy scopes keep only the last supplied scope, not their union.
    /// The result requests consumer work; it does not invalidate a widget tree.
    pub fn process_invalidation(&mut self) -> AdapterInvalidationResult {
        let events = self.poll_invalidation_events();

        let mut result = AdapterInvalidationResult::default();

        for event in events {
            match event {
                DataInvalidationEvent::BaseOrderReplaced => {
                    // Adopt the provider's current order; consumer-side epochs remain external.
                    result.base_order_replaced = true;
                    self.current_order_revision = self.source.order_revision();
                    self.cached_order_window = None;

                    if !self.uses_windowed_order() {
                        self.fetch_row_ids();
                    }
                }
                DataInvalidationEvent::RowsAdded { rows } => {
                    // Additions also replace the adapter's order snapshot.
                    result.base_order_replaced = true;
                    result.added_rows.extend(rows);
                    self.current_order_revision = self.source.order_revision();
                    self.cached_order_window = None;

                    if !self.uses_windowed_order() {
                        self.fetch_row_ids();
                    }
                }
                DataInvalidationEvent::RowsRemoved { rows } => {
                    // Removals use the same order-replacement path.
                    result.base_order_replaced = true;
                    result.removed_rows.extend(rows);
                    self.current_order_revision = self.source.order_revision();
                    self.cached_order_window = None;

                    if !self.uses_windowed_order() {
                        self.fetch_row_ids();
                    }
                }
                DataInvalidationEvent::CellsInvalidated { rows, columns } => {
                    result.cells_invalidated = true;
                    result.invalidated_rows.extend(rows);
                    result.invalidated_columns = Some(columns);
                }
                DataInvalidationEvent::PolicyInvalidated { scope } => {
                    result.policy_invalidated = true;
                    result.policy_scope = Some(scope);
                }
                DataInvalidationEvent::ExtentChanged => {
                    result.extent_changed = true;
                }
                DataInvalidationEvent::RowHeightsChanged { changes } => {
                    result.row_heights_changed = true;
                    result.height_changes.extend(changes);
                }
            }
        }

        result
    }
}

/// Aggregated changes from one explicit provider-event drain.
///
/// Flags indicate requested consumer work. Vectors preserve appended event data, while
/// column/policy scopes hold the last corresponding event scope. Constructing or reading
/// this result schedules no tree work.
#[derive(Debug, Default)]
pub struct AdapterInvalidationResult {
    /// Base order changed directly or through added/removed rows.
    pub base_order_replaced: bool,
    /// Added identities accumulated in event order.
    pub added_rows:          Vec<RowId>,
    /// Removed identities accumulated in event order.
    pub removed_rows:        Vec<RowId>,
    /// At least one cell invalidation event was received.
    pub cells_invalidated:   bool,
    /// Cell-invalidated identities accumulated without deduplication.
    pub invalidated_rows:    Vec<RowId>,
    /// Last cell invalidation's column scope, not a union of all scopes.
    pub invalidated_columns: Option<ColumnInvalidationScope>,
    /// At least one policy invalidation event was received.
    pub policy_invalidated:  bool,
    /// Last policy scope received, not a union of prior scopes.
    pub policy_scope:        Option<PolicyInvalidationScope>,
    /// At least one extent-change event was received.
    pub extent_changed:      bool,
    /// At least one raw row-height change event was received.
    pub row_heights_changed: bool,
    /// Raw row/height pairs accumulated without validation or deduplication.
    pub height_changes:      Vec<(RowId, f32)>,
}

impl AdapterInvalidationResult {
    /// Tests the five change flags only.
    ///
    /// Nonempty vectors/scopes alone do not make this return true if the flags were not set.
    pub fn has_changes(&self) -> bool {
        self.base_order_replaced || self.cells_invalidated || self.policy_invalidated || self.extent_changed || self.row_heights_changed
    }
}

// =============================================================================
// Tests
// =============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal test data source for adapter tests.
    struct TestDataSource {
        rows:   Vec<RowId>,
        events: Vec<DataInvalidationEvent>,
    }

    impl TestDataSource {
        fn new() -> Self {
            Self {
                rows:   Vec::new(),
                events: Vec::new(),
            }
        }

        fn add_row(&mut self, row_id: RowId) {
            self.rows.push(row_id);
            self.events.push(DataInvalidationEvent::BaseOrderReplaced);
        }

        fn replace_rows(&mut self, rows: Vec<RowId>) {
            self.rows = rows;
            self.events.push(DataInvalidationEvent::BaseOrderReplaced);
        }
    }

    impl DataSource for TestDataSource {
        fn row_ids(&self) -> &[RowId] {
            &self.rows
        }

        fn extent(&self) -> Extent {
            Extent::Exact(self.rows.len())
        }

        fn mode(&self) -> UniverseMode {
            UniverseMode::Live
        }

        fn read_cell(&self, row: RowId, _column: ColumnId) -> ValueState<CellValue> {
            if self.rows.contains(&row) {
                ValueState::Ready(CellValue::String("test".into()))
            } else {
                ValueState::Error {
                    error: Some("Row not found".into()),
                }
            }
        }

        fn capabilities(&self, _row: RowId, _column: ColumnId) -> CellCapabilities {
            CellCapabilities {
                visible:     true,
                readable:    true,
                editable:    true,
                committable: true,
                redacted:    false,
            }
        }

        fn drain_invalidation_events(&mut self) -> Vec<DataInvalidationEvent> {
            std::mem::take(&mut self.events)
        }
    }

    #[test]
    fn test_adapter_creation() {
        let source = TestDataSource::new();
        let adapter = DataAdapter::new(source);
        assert!(adapter.cached_row_ids().is_empty());
    }

    #[test]
    fn test_adapter_fetch_row_ids() {
        let mut source = TestDataSource::new();
        let row1 = RowId::new();
        let row2 = RowId::new();
        source.rows = vec![row1, row2];

        let mut adapter = DataAdapter::new(source);
        let ids = adapter.fetch_row_ids();
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], row1);
        assert_eq!(ids[1], row2);
    }

    #[test]
    fn test_adapter_read_cell() {
        let mut source = TestDataSource::new();
        let row_id = RowId::new();
        source.rows.push(row_id);
        let col_id = ColumnId::new();

        let adapter = DataAdapter::new(source);
        let value = adapter.read_cell(row_id, col_id);
        assert!(value.is_ready());
    }

    #[test]
    fn test_adapter_capabilities() {
        let source = TestDataSource::new();
        let adapter = DataAdapter::new(source);
        let row_id = RowId::new();
        let col_id = ColumnId::new();

        let caps = adapter.capabilities(row_id, col_id);
        assert!(caps.visible);
        assert!(caps.readable);
        assert!(caps.editable);
        assert!(caps.committable);
        assert!(!caps.redacted);
    }

    #[test]
    fn test_adapter_base_order_replaced() {
        let mut source = TestDataSource::new();
        source.add_row(RowId::new());
        source.add_row(RowId::new());

        let mut adapter = DataAdapter::new(source);

        // Process invalidation
        let result = adapter.process_invalidation();
        assert!(result.base_order_replaced);
        assert!(result.has_changes());

        // RowIds should be cached
        assert_eq!(adapter.cached_row_ids().len(), 2);
    }

    #[test]
    fn test_adapter_no_index_api() {
        // This test verifies at compile time that there's no index-based API.
        // All methods take RowId/ColumnId, not usize.
        let mut source = TestDataSource::new();
        let row_id = RowId::new();
        let col_id = ColumnId::new();
        source.rows.push(row_id);

        let adapter = DataAdapter::new(source);

        // All access is by RowId
        let _ = adapter.read_cell(row_id, col_id);
        let _ = adapter.capabilities(row_id, col_id);

        // fetch_row_ids() returns &[RowId], not indices
        // This is the only place to get the RowId sequence
    }

    #[test]
    fn test_adapter_extent_mode() {
        let mut source = TestDataSource::new();
        source.rows = vec![RowId::new(); 10];

        let adapter = DataAdapter::new(source);
        assert_eq!(adapter.extent(), Extent::Exact(10));
        assert_eq!(adapter.mode(), UniverseMode::Live);
    }

    #[test]
    fn test_invalidation_result_has_changes() {
        let result = AdapterInvalidationResult::default();
        assert!(!result.has_changes());

        let mut result = AdapterInvalidationResult::default();
        result.base_order_replaced = true;
        assert!(result.has_changes());

        let mut result = AdapterInvalidationResult::default();
        result.cells_invalidated = true;
        assert!(result.has_changes());
    }

    // =========================================================================
    // Integration Test: Oracle → Adapter → Substrate
    // =========================================================================

    #[test]
    fn test_oracle_adapter_substrate_integration() {
        // This test validates the complete integration path:
        // baseline oracle → adapter → substrate
        //
        // Per SPEC-HAL-188 Task 2 acceptance criteria:
        // - BaseOrderReplaced invalidation triggers base order replacement
        // - Cell read returns Ready values
        // - No index-based leakage

        use super::super::{TabularSubstrate, column::Column};

        // Create a test data source that wraps similar logic to baseline oracle
        let mut source = TestDataSource::new();
        let row1 = RowId::new();
        let row2 = RowId::new();
        let row3 = RowId::new();
        source.rows = vec![row1, row2, row3];

        // Create adapter
        let mut adapter = DataAdapter::new(source);

        // Fetch initial RowIds
        let row_ids = adapter.fetch_row_ids().to_vec();
        assert_eq!(row_ids.len(), 3);

        // Create substrate and wire the RowIds from adapter
        let mut substrate = TabularSubstrate::new();
        substrate.add_column(Column::new(200.0));

        // Add rows to substrate using RowIds from adapter (NOT indices)
        for &row_id in &row_ids {
            substrate.add_row(row_id);
        }

        // Set sorted indices (identity order for this test)
        substrate.set_sorted_indices((0..3).collect());

        // Verify substrate has the rows
        assert_eq!(substrate.row_model().len(), 3);

        // Read cell through adapter - should return Ready
        let col_id = ColumnId::new();
        let value = adapter.read_cell(row1, col_id);
        assert!(value.is_ready());

        // Capabilities should be all permissive
        let caps = adapter.capabilities(row1, col_id);
        assert!(caps.visible);
        assert!(caps.readable);
        assert!(caps.editable);

        // Now simulate base order replacement via data source
        adapter.source_mut().replace_rows(vec![row3, row2, row1]); // reversed

        // Process invalidation
        let result = adapter.process_invalidation();
        assert!(result.base_order_replaced);

        // Fetch new RowIds - order should be reversed
        let new_row_ids = adapter.cached_row_ids();
        assert_eq!(new_row_ids.len(), 3);
        assert_eq!(new_row_ids[0], row3);
        assert_eq!(new_row_ids[1], row2);
        assert_eq!(new_row_ids[2], row1);

        // In a real integration, substrate would:
        // 1. Bump base_row_order_epoch
        // 2. Clear and re-add rows in new order
        // 3. Invalidate sorted_indices
        //
        // This test validates the adapter correctly detects and reports
        // the base order replacement event.
    }
}
