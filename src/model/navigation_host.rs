//! Restorable semantic navigation mechanics and consultative guards (HAL228/HAL231).
//!
//! [`NavigationHost`] owns one path/history cursor and checked mechanics generation.
//! Snapshots, structural resolution, application authorization and exclusive preparation
//! are separate stages. Guards consult on exact candidates outside guarded domain tokens;
//! application policy and compound surface/focus/frame effects remain external.
//!
//! Entries preserve complete restoration identity. Structural retreat is distinct from
//! chronological history traversal. Control projections are caller-delivered value data,
//! not subscriptions, permission seals or widget mutation authority.

use std::{
    any::Any,
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

/// A raw application route identity, distinct from a complete restorable destination.
///
/// This wrapper performs no route registration, lookup or validity check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NavigationNodeId(
    /// Raw caller-supplied route value; no registry or generation credential is implied.
    pub u32,
);

/// Complete restorable identity for a semantic destination.
///
/// Equality, ordering and hashing include the node ID, optional restoration key and
/// sorted unique-by-key parameter list. The same node ID with different restoration
/// data is a distinct entry. Construction does not validate a route graph or URL.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NavigationEntry {
    node_id:         NavigationNodeId,
    restoration_key: Option<String>,
    parameters:      Vec<(String, String)>,
}

impl NavigationEntry {
    /// Constructs an entry with the raw node ID, no restoration key and no parameters.
    pub fn new(node_id: NavigationNodeId) -> Self {
        Self {
            node_id,
            restoration_key: None,
            parameters: Vec::new(),
        }
    }

    /// Replaces the restoration key with the supplied owned string, including an empty string.
    ///
    /// `Some("")` remains distinct from an absent key; no normalization is performed.
    pub fn with_restoration_key(mut self, restoration_key: impl Into<String>) -> Self {
        self.restoration_key = Some(restoration_key.into());
        self
    }

    /// Owns a key/value pair, replacing an exact existing key or inserting it in sorted key order.
    ///
    /// Keys use ordinary String ordering, with no route/schema validation or normalization.
    pub fn with_parameter(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        let key = key.into();
        let value = value.into();

        match self.parameters.binary_search_by(|(existing, _)| existing.cmp(&key)) {
            Ok(index) => self.parameters[index].1 = value,
            Err(index) => self.parameters.insert(index, (key, value)),
        }

        self
    }

    /// Copies this entry's route identity without its restoration data.
    pub fn node_id(&self) -> NavigationNodeId {
        self.node_id
    }

    /// Borrows the optional restoration key.
    pub fn restoration_key(&self) -> Option<&str> {
        self.restoration_key.as_deref()
    }

    /// Borrows the canonical key-sorted parameter pairs.
    pub fn parameters(&self) -> &[(String, String)] {
        &self.parameters
    }
}

impl From<NavigationNodeId> for NavigationEntry {
    /// Constructs the same empty-restoration entry as [`Self::new`].
    fn from(node_id: NavigationNodeId) -> Self {
        Self::new(node_id)
    }
}

/// A passive semantic request for one host's path or chronological history.
///
/// Receiving a request alone performs no widget, surface, focus or application-model effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationIntent {
    /// Requests an exact entry: current equality is a no-op, an exact ancestor truncates the path,
    /// and another entry appends. Route registration and adjacency are not checked here.
    NavigateTo(NavigationEntry),
    /// Requests a nonempty path with the same exact root and no repeated exact entries.
    ///
    /// An identical path is a no-op. No route-graph or parent-adjacency validation is implied.
    NavigatePath(Vec<NavigationEntry>),
    /// Requests removal of one trailing path entry; the root has no structural parent here.
    NavigateUp,
    /// Requests the preceding retained chronological state, independently of structural ancestry.
    HistoryBack,
    /// Requests the following retained chronological state, when one exists.
    HistoryForward,
    /// Legacy spelling of [`Self::NavigateUp`]: structural retreat, never chronological history.
    #[deprecated(note = "use NavigationIntent::NavigateUp")]
    NavigateBack,
}

/// A semantic nonempty path whose current entry is derived from its final element.
///
/// The private constructor maintains the path invariant. Values can represent committed
/// or prospective states; there is no independently mutable current-entry field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationState {
    path: Vec<NavigationEntry>,
}

impl NavigationState {
    fn from_valid_path(path: Vec<NavigationEntry>) -> Self {
        debug_assert!(!path.is_empty());
        Self { path }
    }

    /// Borrows the final path entry under the internal nonempty-path invariant.
    pub fn current(&self) -> &NavigationEntry {
        self.path.last().expect("NavigationState paths are never empty")
    }

    /// Borrows the complete restorable path in order.
    pub fn path(&self) -> &[NavigationEntry] {
        &self.path
    }
}

/// Host-local mechanics generation, starting at one and advancing only on commit.
///
/// Successor computation is checked, so exhaustion prevents preparation rather than
/// wrapping/reusing the marker. It is not application guard-context state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NavigationMechanicsGeneration(u64);

impl NavigationMechanicsGeneration {
    /// Copies the raw stored mechanics-generation marker.
    pub fn get(self) -> u64 {
        self.0
    }

    fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

/// An optional application-owned marker bound to guard authorization.
///
/// The caller must choose meaningful, nonreused values for relevant policy-context changes.
/// This wrapper stores a raw value and neither observes application state nor revokes an
/// authorization when the guard object changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NavigationGuardContextGeneration(u64);

impl NavigationGuardContextGeneration {
    /// Stores a caller-chosen raw marker without validation or automatic increment.
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    /// Copies the caller-supplied marker.
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Owned value data copied coherently by [`NavigationHost::control_projection`].
///
/// Its fields are public and can be constructed or changed by callers; replace the record
/// coherently rather than treating it as sealed authority. Availability reflects mechanical
/// bounds, not guard permission. No subscriber registry or automatic control update is created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationControlProjection {
    /// Complete restorable path represented by this record.
    pub path:                Vec<NavigationEntry>,
    /// Current restorable entry; caller construction/mutation must keep it coherent with path.
    pub current:             NavigationEntry,
    /// Whether the structural path has more than its root.
    pub can_navigate_up:     bool,
    /// Whether a preceding chronological cursor exists.
    pub can_history_back:    bool,
    /// Whether a following retained chronological cursor exists.
    pub can_history_forward: bool,
}

/// Application policy response to one fully resolved candidate, without host mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardDecision {
    /// Allows this evaluated candidate under the policy's authorization contract.
    Allow,
    /// Refuses this candidate without committing its prospective mechanics.
    Deny,
    /// Requests resolution of another intent from the same snapshot, preserving the original request.
    ReplaceWith(NavigationIntent),
}

/// Consultative application permission policy, separate from host mechanics.
///
/// Evaluation must occur outside guarded domain tokens and must not directly navigate or
/// mutate the host. The callback receives exact from/to states and caller-owned opaque
/// context; it owns policy meaning, not surfaces, focus or routing. These obligations are
/// not statically enforced by the trait, and host authorization does not catch callback panics.
pub trait NavigationGuard {
    /// Evaluates one resolved candidate while the original request stays invariant.
    ///
    /// `evaluated_intent` can change after a replacement; `requested_intent` remains the
    /// initial request. The optional Any context is passed through without interpretation.
    /// Return Allow, Deny or a replacement request; perform no navigation/host mutation here.
    fn evaluate(
        &self,
        requested_intent: &NavigationIntent,
        evaluated_intent: &NavigationIntent,
        from: &NavigationState,
        to: &NavigationState,
        context: Option<&dyn Any>,
    ) -> GuardDecision;
}

/// Final standalone semantic execution result, without compound application effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationOutcome {
    /// The prepared semantic history/cursor/generation write completed.
    Committed {
        /// Whether at least one guard replacement occurred, not whether final and original targets differ.
        redirected: bool,
    },
    /// Application policy refused the request, including exhaustion of the replacement bound.
    Denied,
    /// Structural/history resolution could not supply a requested target.
    Unavailable,
    /// Resolution found no semantic change to commit.
    NoOp,
}

/// Compatibility mapping of the legacy standalone execution outcome.
///
/// Unlike a consultative guard response, Allow/Redirect here describe a completed semantic
/// commit. Compound surface/focus/frame work remains external.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationDecision {
    /// Semantic execution committed without a guard replacement.
    Allow,
    /// The guard denied execution.
    Deny,
    /// Semantic execution committed after at least one guard replacement.
    Redirect,
    /// The requested structural/history target was unavailable.
    Unavailable,
    /// No semantic write was needed.
    NoOp,
    /// Standalone execution could not complete its current admission/preparation path.
    Retry,
}

/// Snapshot-acquisition error vocabulary.
///
/// The current [`NavigationHost::snapshot`] implementation returns Ok on a lawful borrow
/// and does not explicitly return Retry or translate RefCell conflicts into this enum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationSnapshotError {
    /// Represents a retryable snapshot-acquisition refusal; the caller owns any retry policy.
    Retry,
}

/// Admission failure before an exclusive prepared mechanics write is returned.
///
/// Refusal leaves committed mechanics unchanged; the enum installs no automatic retry loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationPreparationError {
    /// The authorization candidate belongs to a different host.
    WrongHost,
    /// Live mechanics or the candidate does not match the caller's expected generation.
    StaleGeneration,
    /// The supplied current optional guard-context marker differs from the authorized marker.
    StaleGuardContext,
    /// Current or pending compound participation requires the owning frame path's credential.
    FrameProjectionGuardRequired,
    /// The supplied private participation identity/claim does not match the required binding.
    FrameProjectionGuardMismatch,
    /// Another exclusive host preparation is live.
    Busy,
    /// A checked generation, identity or participation count cannot advance.
    Exhausted,
}

/// Compressed refusal vocabulary for standalone execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationExecutionError {
    /// A returned snapshot/preparation error or authorization Retry prevented completion.
    ///
    /// Detailed preparation errors are compressed to this variant; no retry is performed automatically.
    Retry,
}

// Committed mechanics and private compound participation remain separate lanes.
#[derive(Debug, Clone)]
struct NavigationMechanics {
    history:    Vec<NavigationState>,
    cursor:     usize,
    generation: NavigationMechanicsGeneration,
}

impl NavigationMechanics {
    fn current_state(&self) -> &NavigationState {
        &self.history[self.cursor]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NavigationCommitParticipationIdentity {
    coordinator_identity:  u64,
    interaction_domain_id: u64,
}

impl NavigationCommitParticipationIdentity {
    pub(crate) const fn new(coordinator_identity: u64, interaction_domain_id: u64) -> Self {
        Self {
            coordinator_identity,
            interaction_domain_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavigationCommitParticipationDelta {
    Add,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NavigationCommitParticipation {
    identity:      NavigationCommitParticipationIdentity,
    binding_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingNavigationCommitParticipation {
    identity: NavigationCommitParticipationIdentity,
    delta:    NavigationCommitParticipationDelta,
}

#[derive(Debug, Default)]
struct NavigationCommitParticipationState {
    current: Option<NavigationCommitParticipation>,
    pending: HashMap<u64, PendingNavigationCommitParticipation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NavigationCommitParticipationError {
    Busy,
    GuardRequired,
    GuardMismatch,
    MissingClaim,
    Exhausted,
}

// Current and pending claims bind this host to compound frame custody, not application permission.
#[derive(Debug, Clone)]
pub(crate) struct NavigationCommitParticipationGate {
    state:                 Rc<RefCell<NavigationCommitParticipationState>>,
    live_host_preparation: Rc<Cell<Option<u64>>>,
}

impl NavigationCommitParticipationGate {
    fn effective_identity_and_count(
        state: &NavigationCommitParticipationState,
    ) -> Result<(Option<NavigationCommitParticipationIdentity>, usize), NavigationCommitParticipationError> {
        let mut identity = state.current.map(|current| current.identity);
        let mut count = state.current.map_or(0, |current| current.binding_count);

        // Fold pending records in the current map iteration order, keeping count operations checked.
        for pending in state.pending.values() {
            if identity.is_some_and(|identity| identity != pending.identity) {
                return Err(NavigationCommitParticipationError::GuardMismatch);
            }

            identity = Some(pending.identity);
            count = match pending.delta {
                NavigationCommitParticipationDelta::Add => count.checked_add(1).ok_or(NavigationCommitParticipationError::Exhausted)?,
                NavigationCommitParticipationDelta::Remove => count.checked_sub(1).ok_or(NavigationCommitParticipationError::MissingClaim)?,
            };
        }

        Ok((identity, count))
    }

    pub(crate) fn validate(
        &self,
        supplied: Option<NavigationCommitParticipationIdentity>,
    ) -> Result<Option<NavigationCommitParticipationIdentity>, NavigationCommitParticipationError> {
        let state = self.state.borrow();
        let (required, _) = Self::effective_identity_and_count(&state)?;

        // Presence of an effective identity requires custody even when its effective count is zero.
        let Some(required) = required else {
            return Ok(None);
        };

        // Required participation must be supplied before identity comparison.
        let Some(supplied) = supplied else {
            return Err(NavigationCommitParticipationError::GuardRequired);
        };

        if supplied != required {
            return Err(NavigationCommitParticipationError::GuardMismatch);
        }

        Ok(Some(required))
    }

    pub(crate) fn prepare_add(
        &self,
        preparation_identity: u64,
        identity: NavigationCommitParticipationIdentity,
    ) -> Result<(), NavigationCommitParticipationError> {
        self.prepare_change(preparation_identity, identity, NavigationCommitParticipationDelta::Add)
    }

    pub(crate) fn prepare_remove(
        &self,
        preparation_identity: u64,
        identity: NavigationCommitParticipationIdentity,
    ) -> Result<(), NavigationCommitParticipationError> {
        self.prepare_change(preparation_identity, identity, NavigationCommitParticipationDelta::Remove)
    }

    fn prepare_change(
        &self,
        preparation_identity: u64,
        identity: NavigationCommitParticipationIdentity,
        delta: NavigationCommitParticipationDelta,
    ) -> Result<(), NavigationCommitParticipationError> {
        if self.live_host_preparation.get().is_some() {
            return Err(NavigationCommitParticipationError::Busy);
        }

        let mut state = self.state.borrow_mut();
        let (effective_identity, effective_count) = Self::effective_identity_and_count(&state)?;

        // Pending claims participate in the effective identity before this delta is staged.
        if effective_identity.is_some_and(|current| current != identity) {
            return Err(NavigationCommitParticipationError::GuardMismatch);
        }

        match delta {
            NavigationCommitParticipationDelta::Add => {
                effective_count.checked_add(1).ok_or(NavigationCommitParticipationError::Exhausted)?;
            }
            NavigationCommitParticipationDelta::Remove if effective_count == 0 => {
                return Err(NavigationCommitParticipationError::MissingClaim);
            }
            NavigationCommitParticipationDelta::Remove => {}
        }

        // Stage this preparation's delta; the post-insertion assertion requires a fresh ID.
        let previous = state
            .pending
            .insert(preparation_identity, PendingNavigationCommitParticipation { identity, delta });
        assert!(previous.is_none());

        Ok(())
    }

    pub(crate) fn commit(&self, preparation_identity: u64) {
        let mut state = self.state.borrow_mut();
        let pending = state
            .pending
            .remove(&preparation_identity)
            .expect("prepared navigation commit participation disappeared");

        // Apply only the removed claim; pending siblings remain untouched.
        match pending.delta {
            NavigationCommitParticipationDelta::Add => {
                let binding_count = match state.current {
                    Some(current) => {
                        assert_eq!(current.identity, pending.identity);
                        current.binding_count.checked_add(1).expect("navigation commit participation count exhausted")
                    }
                    None => 1,
                };

                state.current = Some(NavigationCommitParticipation {
                    identity: pending.identity,
                    binding_count,
                });
            }
            NavigationCommitParticipationDelta::Remove => {
                let current = state.current.expect("navigation commit participation claim disappeared");
                assert_eq!(current.identity, pending.identity);
                assert!(current.binding_count > 0);

                state.current = if current.binding_count == 1 {
                    None
                } else {
                    Some(NavigationCommitParticipation {
                        identity:      current.identity,
                        binding_count: current.binding_count - 1,
                    })
                };
            }
        }
    }

    pub(crate) fn abort(&self, preparation_identity: u64) {
        self.state.borrow_mut().pending.remove(&preparation_identity);
    }
}

/// An owned snapshot of one host's complete committed history, cursor and generation.
///
/// It is bound to the creating host identity and can retain precommit state while a prepared
/// lease exists. Resolving it does not imply it is still the newest live mechanics.
#[derive(Debug, Clone)]
pub struct NavigationMechanicsSnapshot {
    host_identity: u64,
    history:       Vec<NavigationState>,
    cursor:        usize,
    generation:    NavigationMechanicsGeneration,
}

impl NavigationMechanicsSnapshot {
    /// Copies the mechanics generation captured by this snapshot.
    pub fn generation(&self) -> NavigationMechanicsGeneration {
        self.generation
    }

    /// Borrows the captured state at this snapshot's history cursor.
    pub fn state(&self) -> &NavigationState {
        &self.history[self.cursor]
    }

    /// Returns the number of captured chronological states.
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// Returns the captured chronological cursor.
    pub fn history_cursor(&self) -> usize {
        self.cursor
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn history_state(&self, cursor: usize) -> Option<&NavigationState> {
        self.history.get(cursor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NavigationCandidateIdentity(u64);

/// Opaque, nonclone prospective mechanics resolved from one host snapshot.
///
/// It retains candidate/host/generation identity, original and evaluated intents, from/to
/// states and prospective full history/cursor. It is neither permission nor committed
/// state; dropping it changes no committed mechanics.
#[derive(Debug)]
pub struct ResolvedNavigationCandidate {
    identity:             NavigationCandidateIdentity,
    host_identity:        u64,
    mechanics_generation: NavigationMechanicsGeneration,
    requested_intent:     NavigationIntent,
    evaluated_intent:     NavigationIntent,
    from:                 NavigationState,
    to:                   NavigationState,
    prospective_history:  Vec<NavigationState>,
    prospective_cursor:   usize,
}

impl ResolvedNavigationCandidate {
    /// Copies the source snapshot's mechanics generation.
    pub fn mechanics_generation(&self) -> NavigationMechanicsGeneration {
        self.mechanics_generation
    }

    /// Borrows the invariant original requested intent.
    pub fn requested_intent(&self) -> &NavigationIntent {
        &self.requested_intent
    }

    /// Borrows the currently resolved intent, which can differ after guard replacement.
    pub fn evaluated_intent(&self) -> &NavigationIntent {
        &self.evaluated_intent
    }

    /// Borrows the source snapshot state.
    pub fn from(&self) -> &NavigationState {
        &self.from
    }

    /// Borrows the prospective target state.
    pub fn to(&self) -> &NavigationState {
        &self.to
    }

    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn prospective_cursor(&self) -> usize {
        self.prospective_cursor
    }
}

/// Structural/history resolution result before application guard consultation.
#[derive(Debug)]
pub enum NavigationResolution {
    /// A host-bound prospective write requiring authorization and preparation.
    Candidate(ResolvedNavigationCandidate),
    /// No mechanically admissible path/history target was available.
    Unavailable,
    /// The requested complete state is unchanged.
    NoOp,
    /// The snapshot belongs to another host or a checked candidate identity could not be allocated.
    Retry,
}

/// Opaque single-use authorization containing an exact candidate and optional guard marker.
///
/// Omitting the marker is permitted only under the existing irrevocable-permission policy.
/// The host later compares supplied marker values, not actual application state. Changing
/// the guard object alone does not revoke this value. Borrowing its candidate grants no
/// independent commit authority.
#[derive(Debug)]
pub struct NavigationGuardAuthorization {
    candidate:                ResolvedNavigationCandidate,
    guard_context_generation: Option<NavigationGuardContextGeneration>,
    redirected:               bool,
}

impl NavigationGuardAuthorization {
    /// Borrows the authorized candidate without transferring or duplicating authorization.
    pub fn candidate(&self) -> &ResolvedNavigationCandidate {
        &self.candidate
    }
}

/// Result of guard consultation or an earlier structural/admission refusal.
///
/// An initial noncandidate resolution returns without guard evaluation. Replacement
/// chains can return terminal structural outcomes after consultation.
#[derive(Debug)]
pub enum NavigationAuthorizationResult {
    /// A single-use authorized candidate ready for preparation checks.
    Authorized(NavigationGuardAuthorization),
    /// Policy denied the candidate or the eighth guard evaluation requested another replacement.
    Denied,
    /// Initial or replacement structural resolution had no target.
    Unavailable,
    /// Initial or replacement resolution required no semantic write.
    NoOp,
    /// Host/snapshot/candidate admission or checked candidate identity allocation failed.
    Retry,
}

// Checked identity lanes stop at exhaustion instead of wrapping.
static NEXT_HOST_IDENTITY: AtomicU64 = AtomicU64::new(1);
static NEXT_CANDIDATE_IDENTITY: AtomicU64 = AtomicU64::new(1);
static NEXT_LEASE_IDENTITY: AtomicU64 = AtomicU64::new(1);

fn allocate_identity(counter: &AtomicU64) -> Option<u64> {
    counter.try_update(Ordering::Relaxed, Ordering::Relaxed, |current| current.checked_add(1)).ok()
}

/// Owner of one semantic path/history cursor, checked generation and exclusive preparation lane.
///
/// It stores an optional application guard and private compound-participation gate. The host
/// supplies semantic mechanics, not widget/surface/focus/frame effects or reactive control
/// updates. Standalone execution cannot bypass participation required by the owning compound
/// application/frame path.
pub struct NavigationHost {
    host_identity:        u64,
    mechanics:            Rc<RefCell<NavigationMechanics>>,
    live_preparation:     Rc<Cell<Option<u64>>>,
    commit_participation: NavigationCommitParticipationGate,
    guard:                Option<Box<dyn NavigationGuard>>,
}

const MAX_GUARD_EVALUATIONS: usize = 8;

impl NavigationHost {
    /// Creates one root history state at cursor zero and generation one, with no guard or live lease.
    ///
    /// The root entry is accepted without route-registry or graph validation.
    ///
    /// # Panics
    /// Panics if the checked host-identity allocator is exhausted.
    pub fn new(root: impl Into<NavigationEntry>) -> Self {
        let root = root.into();
        let root_state = NavigationState::from_valid_path(vec![root]);
        let live_preparation = Rc::new(Cell::new(None));

        Self {
            host_identity: allocate_identity(&NEXT_HOST_IDENTITY).expect("NavigationHost identity space exhausted"),
            mechanics: Rc::new(RefCell::new(NavigationMechanics {
                history:    vec![root_state],
                cursor:     0,
                generation: NavigationMechanicsGeneration(1),
            })),
            commit_participation: NavigationCommitParticipationGate {
                state:                 Rc::new(RefCell::new(NavigationCommitParticipationState::default())),
                live_host_preparation: Rc::clone(&live_preparation),
            },
            live_preparation,
            guard: None,
        }
    }

    pub(crate) fn commit_participation_gate(&self) -> NavigationCommitParticipationGate {
        self.commit_participation.clone()
    }

    /// Replaces the current consultative guard only.
    ///
    /// Does not advance mechanics/context generation, cancel issued authorization or schedule UI.
    /// The caller must preserve the guard-context/irrevocable-permission contract.
    pub fn set_guard(&mut self, guard: Box<dyn NavigationGuard>) {
        self.guard = Some(guard);
    }

    /// Removes the guard only, without advancing generations or revoking issued authorization.
    ///
    /// The caller retains the guard-context/irrevocable-permission obligation.
    pub fn clear_guard(&mut self) {
        self.guard = None;
    }

    /// Borrows mechanics and clones its full history/cursor/generation with this host identity.
    ///
    /// A live prepared lease does not prevent this precommit snapshot. The current lawful path
    /// returns Ok and does not explicitly return Retry; an incompatible RefCell borrow panics
    /// rather than being converted to a snapshot error.
    pub fn snapshot(&self) -> Result<NavigationMechanicsSnapshot, NavigationSnapshotError> {
        let mechanics = self.mechanics.borrow();
        Ok(NavigationMechanicsSnapshot {
            host_identity: self.host_identity,
            history:       mechanics.history.clone(),
            cursor:        mechanics.cursor,
            generation:    mechanics.generation,
        })
    }

    /// Resolves an intent against the supplied snapshot, without consulting the guard or live history.
    ///
    /// A foreign host identity returns Retry. Otherwise complete-entry path/history rules apply
    /// to that snapshot; candidate identity exhaustion also returns Retry. Staleness against live
    /// mechanics is checked during later preparation, not by adopting the newest state here.
    pub fn resolve(&self, snapshot: &NavigationMechanicsSnapshot, intent: NavigationIntent) -> NavigationResolution {
        if snapshot.host_identity != self.host_identity {
            return NavigationResolution::Retry;
        }

        Self::resolve_from_snapshot(snapshot, intent.clone(), intent, None)
    }

    /// Resolves from the supplied snapshot, then authorizes only an actual candidate.
    ///
    /// Unavailable/NoOp/Retry propagate without invoking the guard. Context and its optional
    /// caller-owned generation marker are passed into candidate authorization; no semantic
    /// mechanics are committed.
    pub fn authorize(
        &self,
        snapshot: &NavigationMechanicsSnapshot,
        intent: NavigationIntent,
        context: Option<&dyn Any>,
        guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> NavigationAuthorizationResult {
        match self.resolve(snapshot, intent) {
            NavigationResolution::Candidate(candidate) => self.authorize_candidate(snapshot, candidate, context, guard_context_generation),
            NavigationResolution::Unavailable => NavigationAuthorizationResult::Unavailable,
            NavigationResolution::NoOp => NavigationAuthorizationResult::NoOp,
            NavigationResolution::Retry => NavigationAuthorizationResult::Retry,
        }
    }

    /// One directional intent to a confirmed cursor, including multi-entry
    /// traversals. The caller qualifies the external observation separately.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn authorize_history_cursor(&self, snapshot: &NavigationMechanicsSnapshot, cursor: usize) -> NavigationAuthorizationResult {
        use std::cmp::Ordering::{Equal, Greater, Less};

        if snapshot.host_identity != self.host_identity {
            return NavigationAuthorizationResult::Retry;
        }
        let intent = match cursor.cmp(&snapshot.cursor) {
            Equal => return NavigationAuthorizationResult::NoOp,
            Less => NavigationIntent::HistoryBack,
            Greater => NavigationIntent::HistoryForward,
        };
        match Self::resolve_from_snapshot(snapshot, intent.clone(), intent, Some(cursor)) {
            NavigationResolution::Candidate(candidate) => self.authorize_candidate(snapshot, candidate, None, None),
            NavigationResolution::Unavailable => NavigationAuthorizationResult::Unavailable,
            NavigationResolution::NoOp => NavigationAuthorizationResult::NoOp,
            NavigationResolution::Retry => NavigationAuthorizationResult::Retry,
        }
    }

    /// Admit the initial route against the normal guard before any projection
    /// is published. The root remains the structural ancestor, with one
    /// initial committed history slot.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn authorize_initial_route(&self, snapshot: &NavigationMechanicsSnapshot, entry: NavigationEntry) -> NavigationAuthorizationResult {
        if snapshot.generation != NavigationMechanicsGeneration(1) || snapshot.history.len() != 1 {
            return NavigationAuthorizationResult::Unavailable;
        }
        match self.authorize(snapshot, NavigationIntent::NavigateTo(entry), None, None) {
            NavigationAuthorizationResult::Authorized(mut authorization) => {
                let candidate = &mut authorization.candidate;
                candidate.prospective_history = vec![candidate.to.clone()];
                candidate.prospective_cursor = 0;
                NavigationAuthorizationResult::Authorized(authorization)
            }
            refusal => refusal,
        }
    }

    /// Authorizes an initial candidate with at most eight consultative guard evaluations.
    ///
    /// Host/snapshot/candidate generation mismatch or initially different requested/evaluated
    /// intents returns Retry. Absent guard means Allow. Replacement resolves from the same
    /// snapshot while preserving the original request; Unavailable/NoOp/Retry propagate
    /// immediately. An eighth replacement returns Denied. The redirected flag records any
    /// replacement, not a comparison of final targets.
    ///
    /// The caller must invoke consultation outside guarded domain tokens and preserve policy
    /// context validity. Guard panics propagate; there is no catch or fail-open path.
    pub fn authorize_candidate(
        &self,
        snapshot: &NavigationMechanicsSnapshot,
        mut candidate: ResolvedNavigationCandidate,
        context: Option<&dyn Any>,
        guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> NavigationAuthorizationResult {
        if snapshot.host_identity != self.host_identity
            || candidate.host_identity != self.host_identity
            || candidate.mechanics_generation != snapshot.generation
            || candidate.requested_intent != candidate.evaluated_intent
        {
            return NavigationAuthorizationResult::Retry;
        }

        let requested_intent = candidate.requested_intent.clone();
        let mut redirected = false;

        for evaluation_index in 0..MAX_GUARD_EVALUATIONS {
            let decision = match &self.guard {
                Some(guard) => guard.evaluate(&requested_intent, &candidate.evaluated_intent, &candidate.from, &candidate.to, context),
                None => GuardDecision::Allow,
            };

            match decision {
                GuardDecision::Allow => {
                    return NavigationAuthorizationResult::Authorized(NavigationGuardAuthorization {
                        candidate,
                        guard_context_generation,
                        redirected,
                    });
                }
                GuardDecision::Deny => return NavigationAuthorizationResult::Denied,
                GuardDecision::ReplaceWith(replacement) => {
                    // The eighth replacement is refused before resolving another target.
                    if evaluation_index + 1 == MAX_GUARD_EVALUATIONS {
                        return NavigationAuthorizationResult::Denied;
                    }

                    redirected = true;
                    candidate = match Self::resolve_from_snapshot(snapshot, requested_intent.clone(), replacement, None) {
                        NavigationResolution::Candidate(candidate) => candidate,
                        NavigationResolution::Unavailable => {
                            return NavigationAuthorizationResult::Unavailable;
                        }
                        NavigationResolution::NoOp => {
                            return NavigationAuthorizationResult::NoOp;
                        }
                        NavigationResolution::Retry => {
                            return NavigationAuthorizationResult::Retry;
                        }
                    };
                }
            }
        }

        NavigationAuthorizationResult::Denied
    }

    /// Consumes authorization to prepare an exclusive semantic write, without applying it.
    ///
    /// Checks, in order: host identity, optional guard-context equality, live lease, private
    /// participation, live/candidate expected mechanics generation, checked next generation
    /// and lease identity allocation. No application callback or re-resolution runs here.
    /// The public path supplies no participation credential; an attached compound frame may
    /// therefore require its own owning path instead. Refusal leaves committed mechanics unchanged.
    ///
    /// # Errors
    /// Returns the corresponding [`NavigationPreparationError`] at the first failed admission step.
    pub fn prepare_commit(
        &self,
        authorization: NavigationGuardAuthorization,
        expected_generation: NavigationMechanicsGeneration,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> Result<PreparedNavigationCommit, NavigationPreparationError> {
        self.prepare_commit_inner(authorization, expected_generation, current_guard_context_generation, None)
    }

    pub(crate) fn prepare_commit_guarded(
        &self,
        authorization: NavigationGuardAuthorization,
        expected_generation: NavigationMechanicsGeneration,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
        participation: NavigationCommitParticipationIdentity,
    ) -> Result<PreparedNavigationCommit, NavigationPreparationError> {
        self.prepare_commit_inner(authorization, expected_generation, current_guard_context_generation, Some(participation))
    }

    // Central admission order is shared by direct and compound-owner preparation.
    fn prepare_commit_inner(
        &self,
        authorization: NavigationGuardAuthorization,
        expected_generation: NavigationMechanicsGeneration,
        current_guard_context_generation: Option<NavigationGuardContextGeneration>,
        participation: Option<NavigationCommitParticipationIdentity>,
    ) -> Result<PreparedNavigationCommit, NavigationPreparationError> {
        // Qualify host and guard context before touching the exclusive preparation lane.
        if authorization.candidate.host_identity != self.host_identity {
            return Err(NavigationPreparationError::WrongHost);
        }

        // Compare supplied markers only; application guard state is not reevaluated.
        if authorization.guard_context_generation != current_guard_context_generation {
            return Err(NavigationPreparationError::StaleGuardContext);
        }

        if self.live_preparation.get().is_some() {
            return Err(NavigationPreparationError::Busy);
        }

        // Compound participation admission precedes live mechanics-generation checks.
        self.commit_participation.validate(participation).map_err(|error| match error {
            NavigationCommitParticipationError::GuardRequired => NavigationPreparationError::FrameProjectionGuardRequired,
            NavigationCommitParticipationError::GuardMismatch | NavigationCommitParticipationError::MissingClaim => {
                NavigationPreparationError::FrameProjectionGuardMismatch
            }
            NavigationCommitParticipationError::Busy => NavigationPreparationError::Busy,
            NavigationCommitParticipationError::Exhausted => NavigationPreparationError::Exhausted,
        })?;

        // Only after custody admission, qualify both live and candidate generations.
        let mechanics = self.mechanics.borrow();
        if mechanics.generation != expected_generation || authorization.candidate.mechanics_generation != expected_generation {
            return Err(NavigationPreparationError::StaleGeneration);
        }

        // Compute the checked successor, then end the read borrow before reserving a lease.
        let next_generation = mechanics.generation.checked_next().ok_or(NavigationPreparationError::Exhausted)?;
        drop(mechanics);

        // Publish the checked lease identity only after every refusal gate succeeds.
        let lease_identity = allocate_identity(&NEXT_LEASE_IDENTITY).ok_or(NavigationPreparationError::Exhausted)?;
        self.live_preparation.set(Some(lease_identity));

        let candidate = authorization.candidate;

        Ok(PreparedNavigationCommit {
            mechanics: Rc::clone(&self.mechanics),
            live_preparation: Rc::clone(&self.live_preparation),
            lease_identity,
            expected_generation,
            next_generation,
            candidate_identity: candidate.identity,
            from: candidate.from,
            to: candidate.to,
            prospective_history: Some(candidate.prospective_history),
            prospective_cursor: candidate.prospective_cursor,
            redirected: authorization.redirected,
            completed: false,
        })
    }

    /// Snapshots, authorizes, prepares and commits a standalone semantic request.
    ///
    /// This is not a compound App surface/focus/frame transaction and cannot bypass private
    /// participation requirements. Denied/Unavailable/NoOp remain distinct outcomes. Returned
    /// snapshot errors, authorization Retry and every preparation failure map to
    /// [`NavigationExecutionError::Retry`]; no automatic retry or panic catch is added.
    pub fn execute(
        &self,
        intent: NavigationIntent,
        context: Option<&dyn Any>,
        guard_context_generation: Option<NavigationGuardContextGeneration>,
    ) -> Result<NavigationOutcome, NavigationExecutionError> {
        let snapshot = self.snapshot().map_err(|_| NavigationExecutionError::Retry)?;

        match self.authorize(&snapshot, intent, context, guard_context_generation) {
            NavigationAuthorizationResult::Authorized(authorization) => {
                let prepared = self
                    .prepare_commit(authorization, snapshot.generation(), guard_context_generation)
                    .map_err(|_| NavigationExecutionError::Retry)?;

                Ok(prepared.commit())
            }
            NavigationAuthorizationResult::Denied => Ok(NavigationOutcome::Denied),
            NavigationAuthorizationResult::Unavailable => Ok(NavigationOutcome::Unavailable),
            NavigationAuthorizationResult::NoOp => Ok(NavigationOutcome::NoOp),
            NavigationAuthorizationResult::Retry => Err(NavigationExecutionError::Retry),
        }
    }

    /// Executes the legacy standalone path without opaque context and maps its outcome.
    ///
    /// It can commit semantic mechanics; it is not merely guard consultation. No guard-context
    /// marker is supplied, so the existing irrevocable-permission policy applies. Compound
    /// surface/focus/frame owners must use their prepared path.
    pub fn decide(&mut self, intent: NavigationIntent) -> NavigationDecision {
        self.decide_guarded(intent, None)
    }

    /// Executes the legacy standalone path with caller-owned opaque context.
    ///
    /// No context-generation marker is supplied. The result maps actual semantic execution;
    /// compound application effects and their participation admission remain external.
    pub fn decide_with_context(&mut self, intent: NavigationIntent, context: &dyn Any) -> NavigationDecision {
        self.decide_guarded(intent, Some(context))
    }

    fn decide_guarded(&self, intent: NavigationIntent, context: Option<&dyn Any>) -> NavigationDecision {
        match self.execute(intent, context, None) {
            Ok(NavigationOutcome::Committed { redirected: false }) => NavigationDecision::Allow,
            Ok(NavigationOutcome::Committed { redirected: true }) => NavigationDecision::Redirect,
            Ok(NavigationOutcome::Denied) => NavigationDecision::Deny,
            Ok(NavigationOutcome::Unavailable) => NavigationDecision::Unavailable,
            Ok(NavigationOutcome::NoOp) => NavigationDecision::NoOp,
            Err(NavigationExecutionError::Retry) => NavigationDecision::Retry,
        }
    }

    /// Runs legacy standalone decision/execution and returns the resulting committed state.
    ///
    /// The decision is discarded, so the returned state may be unchanged after denial,
    /// unavailability, no-op or retry. This does not certify successful navigation.
    pub fn apply(&mut self, intent: NavigationIntent) -> NavigationState {
        let _ = self.decide(intent);
        self.state()
    }

    /// Runs legacy standalone execution with opaque context and returns the resulting state.
    ///
    /// The decision is discarded; unchanged state does not distinguish refusal/no-op/retry,
    /// and no compound surface/focus/frame effect is certified.
    pub fn apply_with_context(&mut self, intent: NavigationIntent, context: &dyn Any) -> NavigationState {
        let _ = self.decide_with_context(intent, context);
        self.state()
    }

    /// Clones the current committed semantic state.
    pub fn state(&self) -> NavigationState {
        self.mechanics.borrow().current_state().clone()
    }

    /// Clones the complete current restorable entry.
    pub fn current_entry(&self) -> NavigationEntry {
        self.mechanics.borrow().current_state().current().clone()
    }

    /// Copies only the current route ID, without restoration key or parameters.
    pub fn current(&self) -> NavigationNodeId {
        self.mechanics.borrow().current_state().current().node_id()
    }

    /// Clones the complete committed restorable path.
    pub fn path_entries(&self) -> Vec<NavigationEntry> {
        self.mechanics.borrow().current_state().path().to_vec()
    }

    /// Allocates a route-ID-only path projection, losing restoration keys and parameters.
    pub fn path(&self) -> Vec<NavigationNodeId> {
        self.mechanics.borrow().current_state().path().iter().map(NavigationEntry::node_id).collect()
    }

    /// Copies complete path/current and mechanical up/history bounds from one mechanics borrow.
    ///
    /// Availability does not evaluate application guard policy or grant permission. The caller
    /// delivers/replaces this value coherently; no automatic control notification is performed.
    pub fn control_projection(&self) -> NavigationControlProjection {
        let mechanics = self.mechanics.borrow();
        let state = mechanics.current_state();
        NavigationControlProjection {
            path:                state.path().to_vec(),
            current:             state.current().clone(),
            can_navigate_up:     state.path().len() > 1,
            can_history_back:    mechanics.cursor > 0,
            can_history_forward: mechanics.cursor + 1 < mechanics.history.len(),
        }
    }

    fn resolve_from_snapshot(
        snapshot: &NavigationMechanicsSnapshot,
        requested_intent: NavigationIntent,
        evaluated_intent: NavigationIntent,
        exact_history_cursor: Option<usize>,
    ) -> NavigationResolution {
        // Resolve solely against this snapshot; live history is not changed here.
        let from = snapshot.state().clone();
        let history_cursor = match &evaluated_intent {
            NavigationIntent::HistoryBack => exact_history_cursor.or_else(|| snapshot.cursor.checked_sub(1)),
            NavigationIntent::HistoryForward => exact_history_cursor.or_else(|| snapshot.cursor.checked_add(1)),
            _ => None,
        };

        let to = match &evaluated_intent {
            NavigationIntent::NavigateTo(entry) => {
                if from.current() == entry {
                    return NavigationResolution::NoOp;
                }

                let mut path = from.path().to_vec();

                // Exact restorable equality, not node ID alone, identifies an ancestor.
                if let Some(position) = path.iter().rposition(|candidate| candidate == entry) {
                    path.truncate(position + 1);
                } else {
                    path.push(entry.clone());
                }

                NavigationState::from_valid_path(path)
            }
            NavigationIntent::NavigatePath(path) => {
                // Check path structure only: the same complete root and no repeated complete entry.
                if path.is_empty() || path.first() != snapshot.history[0].path().first() {
                    return NavigationResolution::Unavailable;
                }

                if path.iter().enumerate().any(|(index, entry)| path[..index].contains(entry)) {
                    return NavigationResolution::Unavailable;
                }

                // An unchanged path must not trim live forward history.
                if path.as_slice() == from.path() {
                    return NavigationResolution::NoOp;
                }

                NavigationState::from_valid_path(path.clone())
            }
            NavigationIntent::NavigateUp => {
                if from.path().len() == 1 {
                    return NavigationResolution::Unavailable;
                }

                let mut path = from.path().to_vec();
                path.pop();
                NavigationState::from_valid_path(path)
            }
            #[allow(deprecated)]
            NavigationIntent::NavigateBack => {
                if from.path().len() == 1 {
                    return NavigationResolution::Unavailable;
                }

                let mut path = from.path().to_vec();
                path.pop();
                NavigationState::from_valid_path(path)
            }
            NavigationIntent::HistoryBack | NavigationIntent::HistoryForward => {
                let Some(state) = history_cursor.and_then(|cursor| snapshot.history.get(cursor)) else {
                    return NavigationResolution::Unavailable;
                };

                state.clone()
            }
        };

        // Traversal retains full history; ordinary navigation builds a prospective prefix
        // plus final state. Live forward history changes only at commit.
        let (prospective_history, prospective_cursor) = if let Some(cursor) = history_cursor {
            (snapshot.history.clone(), cursor)
        } else {
            let mut history = snapshot.history[..=snapshot.cursor].to_vec();
            history.push(to.clone());
            let cursor = history.len() - 1;
            (history, cursor)
        };

        // Candidate identity exhaustion returns Retry without publishing a history write.
        let Some(identity) = allocate_identity(&NEXT_CANDIDATE_IDENTITY) else {
            return NavigationResolution::Retry;
        };

        NavigationResolution::Candidate(ResolvedNavigationCandidate {
            identity: NavigationCandidateIdentity(identity),
            host_identity: snapshot.host_identity,
            mechanics_generation: snapshot.generation,
            requested_intent,
            evaluated_intent,
            from,
            to,
            prospective_history,
            prospective_cursor,
        })
    }
}

/// A single-use, non-fallible semantic commit prepared from exact authorization.
///
/// Commit applies the stored history/cursor/next generation without re-resolution or guard
/// callbacks. Abort/drop leaves committed mechanics unchanged and releases only this token's
/// unfinished matching lease. Rc ownership can retain the original mechanics allocation
/// after the host object is dropped; it never retargets another host.
#[derive(Debug)]
pub struct PreparedNavigationCommit {
    mechanics:           Rc<RefCell<NavigationMechanics>>,
    live_preparation:    Rc<Cell<Option<u64>>>,
    lease_identity:      u64,
    expected_generation: NavigationMechanicsGeneration,
    next_generation:     NavigationMechanicsGeneration,
    candidate_identity:  NavigationCandidateIdentity,
    from:                NavigationState,
    to:                  NavigationState,
    prospective_history: Option<Vec<NavigationState>>,
    prospective_cursor:  usize,
    redirected:          bool,
    completed:           bool,
}

impl PreparedNavigationCommit {
    /// Borrows the prepared source state.
    pub fn from(&self) -> &NavigationState {
        &self.from
    }

    /// Borrows the exact prepared target state.
    pub fn to(&self) -> &NavigationState {
        &self.to
    }

    /// Copies the old mechanics generation required by this prepared write.
    pub fn expected_generation(&self) -> NavigationMechanicsGeneration {
        self.expected_generation
    }

    /// Consumes and commits the exact prepared history, cursor and next generation once.
    ///
    /// The mutable mechanics borrow ends before the exclusive lease is cleared. Returns
    /// Committed with the stored redirected flag, without application callbacks, re-resolution
    /// or compound surface/focus/frame work. The prepared commit is non-fallible under its
    /// host/lease/generation contract: all refusal checks were completed during preparation.
    pub fn commit(mut self) -> NavigationOutcome {
        debug_assert_eq!(self.live_preparation.get(), Some(self.lease_identity));
        let mut mechanics = self.mechanics.borrow_mut();
        debug_assert_eq!(mechanics.generation, self.expected_generation);

        // Publish the already resolved history, cursor and generation under one mechanics borrow.
        mechanics.history = self.prospective_history.take().expect("prepared navigation commit is single-use");
        mechanics.cursor = self.prospective_cursor;
        mechanics.generation = self.next_generation;

        drop(mechanics);

        self.live_preparation.set(None);
        self.completed = true;
        let _ = self.candidate_identity;

        NavigationOutcome::Committed { redirected: self.redirected }
    }

    /// Consumes the token without committing; Drop releases its matching unfinished lease.
    pub fn abort(self) {}
}

impl Drop for PreparedNavigationCommit {
    /// Releases only an unfinished lease whose identity still matches this token.
    ///
    /// A completed token or a different live lease is left untouched; no history is committed.
    fn drop(&mut self) {
        if !self.completed && self.live_preparation.get() == Some(self.lease_identity) {
            self.live_preparation.set(None);
        }
    }
}
