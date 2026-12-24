//! Selection-commit inputs, policy decisions and opaque resolver delegation.
//!
//! Under HAL002's explicit-commit boundary, interpretation belongs to application/adapter
//! policy and consumers apply the returned decision. [`ResolverHandle`] wraps that policy
//! without owning widget state or domain persistence. Convenience constructors may supply
//! a mechanical highlighted-ID policy.
//!
//! Raw text, highlight and commit source remain separate inputs. This family does not
//! claim ownership of every consumer's search, filtering or presentation hints.

// Caller-provided opaque option identities.

/// A stable opaque option identity supplied by its caller/adapter.
///
/// This wrapper does not generate IDs, reserve zero, enforce uniqueness or encode a
/// provider generation. The owner must maintain the identity meaning of its snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OptionId(u64);

impl OptionId {
    /// Wraps any caller-provided `u64` without generation, allocation or uniqueness checks.
    pub const fn from_raw(id: u64) -> Self {
        OptionId(id)
    }

    /// Copies the raw stored identity value.
    pub const fn raw(&self) -> u64 {
        self.0
    }
}

// Borrowed option labels and the compatibility display cache.

/// A borrowed ID/label view of one option.
///
/// Constructing or copying the view does not copy label storage. Resolver implementations
/// may allocate matching strings; the baseline policy lowercases input and labels.
#[derive(Debug, Clone, Copy)]
pub struct OptionEntry<'a> {
    /// Caller-supplied option identity, without uniqueness or membership validation.
    pub id:    OptionId,
    /// Borrowed label storage owned outside this view.
    pub label: &'a str,
}

// Display-only lowercase labels mirror the caller's current ordered option snapshot.
// The owner must replace this cache with that snapshot; queries leave cached labels intact.
#[derive(Default)]
pub(crate) struct LegacyPrefixPreview {
    lowered_labels: Vec<String>,
}

impl LegacyPrefixPreview {
    // Replace the entire ordered label cache; option identities remain in caller storage.
    pub(crate) fn replace_options(&mut self, options: &[(OptionId, String)]) {
        self.lowered_labels.clear();
        self.lowered_labels.extend(options.iter().map(|(_, label)| label.to_lowercase()));
    }

    pub(crate) fn first_highlight(&self, options: &[(OptionId, String)], query: &str) -> Option<OptionId> {
        if query.is_empty() {
            return None;
        }

        // Equal counts are only a debug check; snapshot identity/order remains a caller obligation.
        debug_assert_eq!(options.len(), self.lowered_labels.len());
        let query = query.to_lowercase();

        options
            .iter()
            .zip(&self.lowered_labels)
            .find(|(_, lowered)| lowered.starts_with(&query))
            .map(|((id, _), _)| *id)
    }

    pub(crate) fn ghost_suffix(&self, options: &[(OptionId, String)], query: &str, highlighted: Option<OptionId>) -> Option<String> {
        let highlighted = highlighted?;
        if query.is_empty() {
            return None;
        }

        // The zipped snapshot lookup keeps the first matching raw ID, with only a debug count check.
        debug_assert_eq!(options.len(), self.lowered_labels.len());
        let ((_, label), lowered) = options.iter().zip(&self.lowered_labels).find(|((id, _), _)| *id == highlighted)?;

        if !lowered.starts_with(&query.to_lowercase()) {
            return None;
        }

        // Preserve the compatibility offset in original Unicode scalars, even
        // when lowercasing changes the length of the matched prefix.
        let suffix: String = label.chars().skip(query.chars().count()).collect();
        (!suffix.is_empty()).then_some(suffix)
    }
}

// Explicit source and independent raw input signals.

/// The caller's explicit commit source, independent of raw text and highlight.
///
/// The resolver chooses how this source governs interpretation; the handle infers no precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitSource {
    /// An explicit option-selection commit request.
    Selection,
    /// An explicit typed-input confirmation request.
    InputConfirm,
}

// The caller supplies one borrowed input snapshot.

/// Independent raw signals and borrowed ordered options for one resolution call.
///
/// No text/highlight disambiguation, normalization, membership check or state mutation
/// occurs when this value is constructed.
#[derive(Debug, Clone, Copy)]
pub struct ResolverInput<'a> {
    /// Raw optional input text; absence is distinct from an absent highlight.
    pub input_text:     Option<&'a str>,
    /// Optional highlighted identity, independent of text and without a membership check.
    pub highlighted_id: Option<OptionId>,
    /// Explicit source governing the chosen resolver policy.
    pub commit_source:  CommitSource,
    /// Read-only borrowed option view in caller-supplied matching order.
    pub options:        &'a [OptionEntry<'a>],
}

// Decisions are return data; consumers own subsequent commit effects.

/// A value chosen for consumer-side commit handling.
///
/// Returning it does not write application state or certify domain/persistence success.
#[derive(Debug, Clone, PartialEq)]
pub enum CommittedValue {
    /// An existing-option identity selected by policy, without automatic membership validation.
    ExistingOption(OptionId),
    /// An owned custom value chosen by policy; downstream validation and persistence remain external.
    CustomValue(String),
}

/// Policy refusal data returned without committing consumer state.
#[derive(Debug, Clone, PartialEq)]
pub enum RejectionReason {
    /// The policy could not choose a permitted match or selection.
    NoMatch,
    /// Input required by the policy is absent or empty.
    EmptyInput,
    /// An owned refusal explanation supplied by a custom policy.
    Custom(String),
}

/// The result of explicit commit resolution, to be consumed by the control/application.
///
/// A decision itself performs no widget mutation, domain action or persistence.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolverDecision {
    /// Chooses a value for the consumer's commit continuation.
    Commit(CommittedValue),
    /// Refuses the requested commit with a reason.
    Reject(RejectionReason),
}

// Interpretation obligations belong to the resolver implementation.

/// Application/adapter policy for explicit selection-commit resolution.
///
/// Implementations must be pure, deterministic and side-effect free: no I/O, mutation,
/// logging, UI-state access or dependence on call ordering/history. The supplied option
/// list must not be mutated. These remain implementor obligations; neither `&self` nor
/// [`ResolverHandle`] mechanically enforces them.
///
/// Application glue or convenience construction supplies a policy; controls consume its
/// decision through their existing commit path.
pub trait SelectionResolver {
    /// Decides from the explicit input under this policy's purity/determinism obligations.
    ///
    /// Returns commit/refusal data only; the implementation must not perform consumer UI,
    /// application mutation or persistence effects.
    fn resolve(&self, input: &ResolverInput<'_>) -> ResolverDecision;
}

// Consumers delegate through one owned opaque resolver.

/// Owns one boxed resolver behind an opaque consumer-facing delegation API.
///
/// Application glue or convenience construction supplies the policy. The handle adds
/// no matching, validation, history or commit effects and no thread-safety guarantee.
pub struct ResolverHandle {
    inner: Box<dyn SelectionResolver>,
}

impl ResolverHandle {
    /// Boxes a `'static` resolver implementation once, without inspecting its policy.
    pub fn new(resolver: impl SelectionResolver + 'static) -> Self {
        Self { inner: Box::new(resolver) }
    }

    /// Delegates exactly once to the stored resolver and returns its decision unchanged.
    ///
    /// No normalization, fallback, membership filtering or consumer-state mutation is added.
    pub fn resolve(&self, input: &ResolverInput<'_>) -> ResolverDecision {
        self.inner.resolve(input)
    }
}
