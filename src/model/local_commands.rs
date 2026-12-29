//! Bounded, UI-local command intake for ordinary Screens under SPEC-HAL-425F §9.
//!
//! Construct a [`LocalCommands`] receiver, then bind it through
//! [`ScreenContext::bind_local_commands`] or the corresponding
//! [`ScreenFrameContext`](crate::core::app::ScreenFrameContext) method during
//! framework-owned construction or settlement. Construction alone neither binds
//! the receiver nor schedules work. Component bindings use a checked retained
//! anchor within the same containing Screen entry.
//!
//! Callbacks hold a weak [`LocalCommandEmitter`], not model or widget access.
//! The containing Screen explicitly forwards settlement from
//! [`Screen::flush_pending_actions`](crate::core::app::Screen::flush_pending_actions),
//! applies application rules and projects their results through checked writes.
//! Use required settlement for views that govern later input and
//! [`LocalCommands::settle_readout_with`] for independent output. Inspect the
//! returned [`LocalCommandReport`] for admission and integration failures.
//! Admission, reducer delivery and a completed projection are separate facts;
//! none certifies domain success, rendering or presentation.
//!
//! Each emitter keeps its original scope identity. Application subject changes
//! require explicit settlement or cancellation, retirement and fresh binding;
//! they are not inferred from a model key or Screen navigation hook. Neither
//! emitters nor the framework's weak participation keep a receiving mount or
//! application model alive. Emitter cloning requires no `C: Clone`.
//!
//! Receivers and emitters cannot cross threads or clone the receiving owner:
//! ```compile_fail
//! use halcyon::model::local_commands::LocalCommands;
//! let commands = LocalCommands::<u8>::new();
//! std::thread::spawn(move || drop(commands));
//! ```
//! ```compile_fail
//! use halcyon::model::local_commands::LocalCommandEmitter;
//! fn send<T: Send>() {}
//! send::<LocalCommandEmitter<u8>>();
//! ```
//! ```compile_fail
//! use halcyon::model::local_commands::LocalCommands;
//! fn sync<T: Sync>() {}
//! sync::<LocalCommands<u8>>();
//! ```
//! ```compile_fail
//! use halcyon::model::local_commands::LocalCommandEmitter;
//! fn sync<T: Sync>() {}
//! sync::<LocalCommandEmitter<u8>>();
//! ```
//! ```compile_fail
//! use halcyon::model::local_commands::LocalCommands;
//! let second = LocalCommands::<u8>::new().clone();
//! ```
//! The independent native wake remains transferable:
//! ```
//! use halcyon::core::app::UiWakeHandle;
//! fn transferable<T: Clone + Send + Sync>() {}
//! transferable::<UiWakeHandle>();
//! ```

#![deny(missing_docs, rustdoc::broken_intra_doc_links)]

use crate::core::{
    app::{
        ScreenContext,
        local_commands::{CommandScope, ProjectionPolicy},
    },
    widget_tree::{WidgetAccessError, WidgetTree},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fmt,
    rc::{Rc, Weak},
};

/// Immutable queue capacity, charged-resource bounds and receiver settlement cap.
///
/// [`Default`] allows 256 queued commands, 65,536 charged bytes per command,
/// 262,144 aggregate queued charged bytes and 64 deliveries per checkpoint.
/// Charges bound declared retained resources, not exact allocator usage or RSS.
/// The App also shares one 64-command budget across all intakes and checkpoints
/// in a receiving window's attempt; another callback or queue does not reset it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCommandLimits {
    /// Maximum commands retained inside the queue, excluding a delivered payload.
    queue_items: usize,

    /// Maximum inline plus declared additional retained-resource bytes per command.
    payload_bytes: usize,

    /// Maximum aggregate charge of commands still retained in the queue.
    queued_bytes: usize,

    /// Per-receiver checkpoint delivery cap, within the shared window budget.
    settlement_items: usize,
}

/// Supplies the ordinary bounded capacities without application configuration.
impl Default for LocalCommandLimits {
    fn default() -> Self {
        Self {
            queue_items:      256,
            payload_bytes:    65_536,
            queued_bytes:     262_144,
            settlement_items: 64,
        }
    }
}

impl LocalCommandLimits {
    /// Validate item capacity, per-command/aggregate byte charges and delivery cap.
    ///
    /// All capacities must be nonzero, `payload_bytes <= queued_bytes`, and
    /// `settlement_items` must be in `1..=64`. The last bound can lower, but
    /// cannot replace or reset, the shared receiving-window attempt budget.
    ///
    /// # Errors
    ///
    /// Returns [`LocalCommandLimitsError`] identifying the invalid capacity or
    /// relationship. Byte limits apply to the charge selected by the receiver's
    /// constructor, not a measurement of total process memory.
    pub fn new(queue_items: usize, payload_bytes: usize, queued_bytes: usize, settlement_items: usize) -> Result<Self, LocalCommandLimitsError> {
        // INV-425F-BOUNDED: validate positive storage capacities, a settlement
        // budget within the shared ceiling, and a payload bound that fits the
        // aggregate queue capacity.
        if queue_items == 0 {
            return Err(LocalCommandLimitsError::ZeroQueueItems);
        }

        if payload_bytes == 0 {
            return Err(LocalCommandLimitsError::ZeroPayloadBytes);
        }

        if queued_bytes == 0 {
            return Err(LocalCommandLimitsError::ZeroQueuedBytes);
        }

        if !(1..=64).contains(&settlement_items) {
            return Err(LocalCommandLimitsError::InvalidSettlementItems { requested: settlement_items });
        }

        if payload_bytes > queued_bytes {
            return Err(LocalCommandLimitsError::PayloadExceedsQueue { payload_bytes, queued_bytes });
        }

        Ok(Self {
            queue_items,
            payload_bytes,
            queued_bytes,
            settlement_items,
        })
    }

    /// Maximum number of commands retained in the queue at once.
    ///
    /// A command already delivered to the reducer has left this count; settlement
    /// holds at most one such in-flight payload per drain outside the queue.
    pub fn queue_items(&self) -> usize {
        self.queue_items
    }

    /// Maximum charged bytes for one command, including its inline value.
    pub fn payload_bytes(&self) -> usize {
        self.payload_bytes
    }

    /// Maximum sum of the recorded charges of commands still queued.
    pub fn queued_bytes(&self) -> usize {
        self.queued_bytes
    }

    /// Maximum deliveries allocated to this receiver at one checkpoint.
    ///
    /// Eligible frozen prefixes share the receiving window's remaining
    /// 64-command App-attempt budget, so this is a ceiling, not a promised grant.
    pub fn settlement_items(&self) -> usize {
        self.settlement_items
    }
}

/// A rejected limit configuration; no receiver capacities have been installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandLimitsError {
    /// The queue would admit no items because its requested item capacity is zero.
    #[error("local command item capacity must be nonzero")]
    ZeroQueueItems,

    /// The requested per-command charged-byte capacity is zero.
    #[error("local command payload capacity must be nonzero")]
    ZeroPayloadBytes,

    /// The requested aggregate queued charged-byte capacity is zero.
    #[error("local command aggregate capacity must be nonzero")]
    ZeroQueuedBytes,

    /// The receiver checkpoint delivery cap is zero or exceeds 64 commands.
    #[error("local command settlement capacity {requested} is outside 1..=64")]
    InvalidSettlementItems {
        /// Rejected number of deliveries per receiver checkpoint.
        requested: usize,
    },

    /// The per-command charge could exceed the entire queue's byte capacity.
    #[error("local command payload capacity {payload_bytes} exceeds aggregate capacity {queued_bytes}")]
    PayloadExceedsQueue {
        /// Requested maximum charged bytes for one command.
        payload_bytes: usize,

        /// Requested maximum aggregate queued charged bytes.
        queued_bytes: usize,
    },
}

/// Successful admission to the original receiving scope, not reducer execution.
///
/// Both variants mean the receiver owns the command. Neither permits retrying
/// the same operation as though its payload had been returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandAdmission {
    /// The command is queued and ordinary notification handling did not fail.
    ///
    /// A notice may be coalesced or unnecessary while the owner observes work;
    /// this does not assert that a native event was posted or already consumed.
    Queued,

    /// The command is queued, but its attempted owner notification failed.
    ///
    /// The failure is included in the live receiver's report. Delivery awaits a
    /// lawful owner opportunity; the accepted command must not be sent again.
    QueuedNotificationUnavailable,
}

/// Why an emission was not admitted; the direct path returns its original value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandRefusal {
    /// The original scope is unbound, retired, destroyed or has lost its owner/mount.
    /// An emitter cannot redirect this command to a replacement scope.
    #[error("local command scope is retired")]
    Retired,

    /// The containing entry is currently ineligible, such as a covered modal.
    /// Previously queued work stays in that scope; this new command was refused.
    #[error("local command scope is suspended")]
    Suspended,

    /// Required projection or missing settlement forwarding has blocked the scope.
    /// New commands cannot pass the unresolved causal checkpoint.
    #[error("local command checkpoint awaits required projection")]
    CheckpointBlocked,

    /// The queue already contains its configured maximum number of commands.
    #[error("local command item capacity is full")]
    ItemLimit,

    /// This command's inline plus declared resource charge exceeds its byte limit.
    #[error("local command payload exceeds its resource capacity")]
    PayloadLimit,

    /// Adding this command's charge would exceed the aggregate queued-byte limit.
    #[error("local command aggregate resource capacity is full")]
    QueuedResourceLimit,

    /// The configured resource-cost function returned `None` for this value.
    #[error("local command payload cost is unavailable")]
    PayloadCostUnavailable,

    /// Checked addition overflowed while computing the command or aggregate charge.
    #[error("local command payload cost overflowed")]
    PayloadCostOverflow,
}

impl LocalCommandRefusal {
    fn index(self) -> usize {
        self as usize
    }
}

/// A refused direct emission, carrying the original owned command and its reason.
///
/// `Debug` and `Display` expose the reason without formatting the payload or
/// requiring `C: Debug`. The [`std::error::Error`] implementation supplies no
/// chained source; inspect [`Self::reason`] for the typed refusal.
pub struct LocalCommandSendError<C> {
    /// Original unadmitted value, available for explicit retry or disposal.
    pub command: C,

    /// Admission boundary that refused this value.
    pub reason: LocalCommandRefusal,
}

impl<C> fmt::Debug for LocalCommandSendError<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalCommandSendError").field("reason", &self.reason).finish_non_exhaustive()
    }
}

impl<C> fmt::Display for LocalCommandSendError<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.reason.fmt(f)
    }
}

impl<C> std::error::Error for LocalCommandSendError<C> {}

/// Receipt-counter precision, independent of domain arithmetic or acknowledgments.
///
/// Checked accumulation changes an exhausted exact count to `AtLeast(u64::MAX)`;
/// it never wraps, panics or presents a saturated value as exact. [`Default`]
/// is `Exact(0)`. Observing precision loss schedules no work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandCount {
    /// Every observed increment is represented without precision loss.
    Exact(
        /// Exact number of observations in this receipt counter.
        u64,
    ),

    /// The count is only a lower bound after checked precision exhaustion.
    AtLeast(
        /// Minimum number of observations known to have occurred.
        u64,
    ),
}

/// Starts an empty, exact observation interval.
impl Default for LocalCommandCount {
    fn default() -> Self {
        Self::Exact(0)
    }
}

impl LocalCommandCount {
    pub(crate) fn add(&mut self, n: usize) {
        let Ok(n) = u64::try_from(n) else {
            *self = Self::AtLeast(u64::MAX);
            return;
        };

        *self = match *self {
            Self::Exact(value) => value.checked_add(n).map(Self::Exact).unwrap_or(Self::AtLeast(u64::MAX)),
            Self::AtLeast(value) => Self::AtLeast(value.checked_add(n).unwrap_or(u64::MAX)),
        };
    }

    fn nonzero(self) -> bool {
        self != Self::Exact(0)
    }
}

/// Fixed-size observations since the receiver's previous report consumption.
///
/// [`LocalCommands::take_report`], successful settlement and retirement consume
/// the accumulated receipt once. Later observations remain available in the
/// receiver. Copying this snapshot neither consumes commands nor acknowledges
/// domain effects. Reading it never schedules work, retries projection or clears
/// a causal block. [`Default`] contains only [`LocalCommandCount::Exact`] zeros.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalCommandReport {
    accepted:                 LocalCommandCount,
    delivered:                LocalCommandCount,
    cancelled:                LocalCommandCount,
    notification_failures:    LocalCommandCount,
    settlement_not_forwarded: LocalCommandCount,
    refused:                  [LocalCommandCount; 8],
}

impl LocalCommandReport {
    /// Commands admitted to the queue, including those whose notification failed.
    /// This is not a count of successful domain operations.
    pub fn accepted(&self) -> LocalCommandCount {
        self.accepted
    }

    /// Calls that transferred a [`LocalCommandWork::Command`] to application code.
    /// Delivery does not imply domain acceptance or successful view projection.
    pub fn delivered(&self) -> LocalCommandCount {
        self.delivered
    }

    /// Accepted queued commands discarded by their original scope's retirement.
    /// Ordinary intentional cancellation alone is not a report failure.
    pub fn cancelled(&self) -> LocalCommandCount {
        self.cancelled
    }

    /// Failed owner-notification attempts after commands had already been accepted.
    /// These observations do not mean those commands were refused or returned.
    pub fn notification_failures(&self) -> LocalCommandCount {
        self.notification_failures
    }

    /// Eligible checkpoints whose containing hook omitted a forwarding call
    /// with a permitted command prefix or an offered projection-only recovery.
    pub fn settlement_not_forwarded(&self) -> LocalCommandCount {
        self.settlement_not_forwarded
    }

    /// Refused emissions in one category while the original queue still existed.
    /// A dead weak emitter has no surviving receiver in which to record a receipt.
    pub fn refused(&self, reason: LocalCommandRefusal) -> LocalCommandCount {
        self.refused[reason.index()]
    }

    /// Whether every observation counter is exactly zero.
    /// A lower-bound counter is not treated as an empty receipt.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// True for refused emissions, failed notifications or missing forwarding. Acceptance, delivery and intentional cancellation alone are informational.
    /// A refused write alone leaves this flag false. Inspect [`LocalCommandSettlement::state`] for outstanding projection.
    pub fn has_failures(&self) -> bool {
        self.notification_failures.nonzero() || self.settlement_not_forwarded.nonzero() || self.refused.iter().any(|count| count.nonzero())
    }

    pub(crate) fn has_failures_other_than_ineligibility(&self) -> bool {
        self.notification_failures.nonzero()
            || self.settlement_not_forwarded.nonzero()
            || self
                .refused
                .iter()
                .enumerate()
                .any(|(index, count)| index != LocalCommandRefusal::Retired.index() && index != LocalCommandRefusal::Suspended.index() && count.nonzero())
    }

    pub(crate) fn accepted_one(&mut self) {
        self.accepted.add(1);
    }

    pub(crate) fn delivered_one(&mut self) {
        self.delivered.add(1);
    }

    pub(crate) fn cancelled_items(&mut self, n: usize) {
        self.cancelled.add(n);
    }

    pub(crate) fn notification_failed(&mut self) {
        self.notification_failures.add(1);
    }

    pub(crate) fn not_forwarded(&mut self) {
        self.settlement_not_forwarded.add(1);
    }

    pub(crate) fn refused_one(&mut self, reason: LocalCommandRefusal) {
        self.refused[reason.index()].add(1);
    }
}

/// One settlement callback request from the containing owner's frozen checkpoint.
pub enum LocalCommandWork<C> {
    /// Transfer one accepted command to the reducer at most once.
    Command(
        /// Owned command removed from its original queue before the callback.
        C,
    ),

    /// Retry the outstanding projection without reapplying a command.
    /// This is offered only on a genuine later eligible recovery/input opportunity.
    ProjectOnly,
}

/// Whether the projection callback brought the checkpoint's output in sync with the current model.
///
/// The application owns validation. Successfully projecting a rejection message can return [`Self::Complete`].
/// The settlement method determines how a refusal affects input. Rendering and presentation are separate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandProjection {
    /// The projected output reflects current application state at this checkpoint.
    Complete,

    /// Output remains outstanding. Settlement leaves earlier command effects in place.
    /// Required settlement fences dependent input. An independent readout waits
    /// for recovery while delivery and input continue under the ordinary budget.
    Refused,
}

impl LocalCommandProjection {
    /// Report one ordinary checked widget write as a projection outcome (HAL-425F §9.1.2).
    ///
    /// Borrows the supplied context for this call. Without a tree, returns
    /// [`Self::Refused`] and skips both callbacks. With a tree, calls
    /// `write` once. Either `Ok(false)` (already current) or `Ok(true)` (changed)
    /// returns [`Self::Complete`]. On error, ends the tree reborrow,
    /// passes the original [`WidgetAccessError`] to `on_error` once, and returns
    /// `Refused`. The caller decides how to handle the error.
    ///
    /// The adapter allocates and retains nothing. The checked write owns access
    /// validation, mutation and invalidation. For multiple required writes, the
    /// caller propagates refusal and keeps any needed progress. Earlier writes
    /// survive a later refusal. Return the outcome through [`LocalCommands::settle`],
    /// [`LocalCommands::settle_with`] or [`LocalCommands::settle_readout_with`] to
    /// apply that method's policy. The adapter does no settlement, scheduling or retry.
    #[must_use]
    pub fn checked(
        cx: &mut ScreenContext<'_>,
        write: impl FnOnce(&mut WidgetTree) -> Result<bool, WidgetAccessError>,
        on_error: impl FnOnce(WidgetAccessError),
    ) -> Self {
        let result = {
            let Some(tree) = cx.tree.as_deref_mut() else {
                return Self::Refused;
            };

            write(tree)
        };

        match result {
            Ok(_) => Self::Complete,
            Err(error) => {
                on_error(error);

                Self::Refused
            }
        }
    }
}

/// Work remaining for the receiving scope. The application owns the outcome of each command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandSettlementState {
    /// No queued command or outstanding projection remains. A successfully projected application rejection can reach this state.
    Complete,

    /// The frozen prefix, available permits or per-settlement cap left commands queued.
    /// The owner preserves valid dependent input for ordinary paced continuation.
    Pending,

    /// A required projection or independent readout remains outstanding.
    ///
    /// For a live scope this takes precedence over [`Self::Pending`], even without a
    /// recovery opportunity. Only a required refusal fences dependent input.
    /// Queued commands for an independent readout can still run under the ordinary budget.
    ProjectionRefused,

    /// Retirement takes precedence and cancels the original scope's remaining queued work.
    Retired,
}

/// One settlement call's delivery count, [`LocalCommandSettlementState`] and consumed [`LocalCommandReport`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCommandSettlement {
    /// Commands transferred by this call, excluding projection-only callbacks.
    /// Domain commits and presented frames are separate from this count.
    pub delivered: usize,

    /// Remaining work. `Ok(settlement)` can contain [`LocalCommandSettlementState::ProjectionRefused`].
    pub state: LocalCommandSettlementState,

    /// Observations consumed at this return, including prior emissions. Check [`LocalCommandReport::has_failures`] alongside [`Self::state`].
    /// An entry `Err` carries a [`LocalCommandSettleError`], delivers nothing and leaves this receipt intact.
    pub report: LocalCommandReport,
}

/// Explicit retirement's newly cancelled work and consumed observation receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCommandRetirement {
    /// Queued commands cancelled by this retirement, not previously delivered work.
    pub cancelled: usize,

    /// Accumulated receipt consumed after retirement, including cancellation counts.
    pub report: LocalCommandReport,
}

/// Failure to bind a receiver to the actual containing entry and concrete mount.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandBindError {
    /// No framework-issued containing Screen call supplies owner evidence.
    #[error("local commands require an actual containing Screen owner")]
    NoOwner,

    /// Binding was attempted during Layout or Paint rather than a lawful owner call.
    #[error("local command binding is not permitted in this phase")]
    WrongPhase,

    /// The live tree or required concrete containing/anchor mount is unavailable.
    #[error("the containing Screen mount is unavailable")]
    MountUnavailable,

    /// This receiver already has a live binding to the same App and entry.
    /// Obtain emitter clones rather than rebinding the live receiver.
    #[error("local commands already have a live binding")]
    AlreadyBound,

    /// The tree, anchor subtree or live receiver binding belongs to another owner.
    #[error("local command anchor belongs to another containing owner")]
    WrongOwner,

    /// Checked access to the supplied component anchor failed.
    /// Inspect the contained error; it is not exposed as an Error::source chain.
    #[error("local command anchor: {0}")]
    Anchor(
        /// Original typed access failure for the supplied component handle.
        crate::core::widget_tree::WidgetAccessError,
    ),
}

/// Failure to enter settlement; no command is delivered by the refused call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandSettleError {
    /// The context has no actual containing call, or the receiver is unbound.
    #[error("local commands require the actual containing settlement owner")]
    NoSettlementOwner,

    /// Layout/Paint is active or this is not the framework's settlement checkpoint.
    #[error("local command settlement is not permitted in this phase")]
    WrongPhase,

    /// The receiver's original entry or window differs from the current call owner.
    #[error("local commands belong to another settlement owner")]
    WrongOwner,

    /// Construction accepted a binding, but its concrete mount is not finalized.
    #[error("local command construction has not supplied its concrete mount")]
    MountPending,

    /// The original entry is currently suspended and cannot execute commands.
    #[error("local command owner is suspended")]
    Suspended,
}

struct Queue<C> {
    /// Original scope identity shared with framework participation, not a model.
    scope: Rc<CommandScope>,

    /// Pending owned values paired with their immutable admission-time charges.
    items: RefCell<VecDeque<(C, usize)>>,

    /// Aggregate charge still inside the queue; an in-flight command is excluded.
    bytes: Cell<usize>,

    /// Immutable storage capacities and receiver checkpoint cap.
    limits: LocalCommandLimits,

    /// Optional noncapturing charge function, invoked outside internal borrows.
    cost: Option<fn(&C) -> Option<usize>>,
}

impl<C> Queue<C> {
    fn cancel(&self) -> usize {
        self.scope.retire();
        let items = std::mem::take(&mut *self.items.borrow_mut());
        let cancelled = items.len();
        self.bytes.set(0);
        self.scope.queued.set(0);
        self.scope.report.borrow_mut().cancelled_items(cancelled);
        // INV-425F-OWNER: payload Drop may call an emitter; no internal borrow survives.
        drop(items);

        cancelled
    }
}

impl<C> Drop for Queue<C> {
    fn drop(&mut self) {
        self.scope.retire();
        let items = std::mem::take(self.items.get_mut());
        drop(items);
    }
}

/// One application-owned bounded receiver for an explicitly bound original scope.
///
/// This type is non-`Clone`, non-`Send` and non-`Sync`. Construction does not bind
/// or schedule it. Obtain a weak [`LocalCommandEmitter`] from an actual
/// [`ScreenContext`] or [`ScreenFrameContext`](crate::core::app::ScreenFrameContext)
/// binding method, and forward [`Self::settle`] from the containing Screen's
/// ordinary action flush. Application state, reduction and projection remain
/// explicit; the receiver is not a model store or managed-operation authority.
///
/// A retired or replaced mount never redirects old emitters. Applications own
/// subject retargeting: settle or intentionally cancel old work, retire the old
/// scope, then bind freshly after the necessary editor/callback replacement.
pub struct LocalCommands<C: 'static> {
    /// Sole public receiving owner; emitters retain only a weak queue reference.
    queue: Rc<Queue<C>>,
}

/// Creates the same unbound fixed-command receiver as [`LocalCommands::new`].
impl<C: Copy + 'static> Default for LocalCommands<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Copy + 'static> LocalCommands<C> {
    /// Construct an unbound fixed-command receiver with ordinary default limits.
    ///
    /// Each value is charged `size_of::<C>()`; an ordinary Copy counter needs no
    /// cost function. This operation emits no wake and grants no owner identity.
    pub fn new() -> Self {
        Self::with_limits(LocalCommandLimits::default())
    }

    /// Construct an unbound Copy-command receiver with validated custom limits.
    ///
    /// The fixed path charges only `size_of::<C>()`. Use
    /// [`Self::with_payload_cost`] when the payload retains additional resources.
    /// Limits are enforced at admission; this constructor does not bind or wake.
    pub fn with_limits(limits: LocalCommandLimits) -> Self {
        Self::construct(limits, None)
    }
}

impl<C: 'static> LocalCommands<C> {
    /// Construct an unbound receiver with an additional retained-resource charge.
    ///
    /// `cost` is a function pointer: a function or noncapturing closure, not a
    /// closure holding application state. It runs without internal queue/registry
    /// borrows. Admission charges `size_of::<C>() + cost(&command)` with checked
    /// arithmetic before enforcing per-payload, item and aggregate limits.
    /// `None` refuses as [`LocalCommandRefusal::PayloadCostUnavailable`]; charge
    /// arithmetic overflow refuses as [`LocalCommandRefusal::PayloadCostOverflow`].
    ///
    /// The additional charge must conservatively cover retained allocation
    /// capacities and shared resources attributable to the payload throughout
    /// its queued lifetime. Mutable aliases must not grow beyond that upper
    /// bound while queued. This is a declared resource contract, not universal
    /// memory introspection or exact RSS accounting. No `Clone`, `Debug`,
    /// `Default` or framework command trait is required of `C`.
    ///
    /// Construction alone neither binds the receiver nor schedules work.
    pub fn with_payload_cost(limits: LocalCommandLimits, cost: fn(&C) -> Option<usize>) -> Self {
        Self::construct(limits, Some(cost))
    }

    fn construct(limits: LocalCommandLimits, cost: Option<fn(&C) -> Option<usize>>) -> Self {
        Self {
            queue: Rc::new(Queue {
                scope: CommandScope::new(limits.settlement_items),
                items: RefCell::new(VecDeque::new()),
                bytes: Cell::new(0),
                limits,
                cost,
            }),
        }
    }

    pub(crate) fn scope(&self) -> &Rc<CommandScope> {
        &self.queue.scope
    }

    pub(crate) fn fresh_scope(&mut self) {
        self.queue.cancel();
        let report = self.take_report();
        let replacement = Self::construct(self.queue.limits, self.queue.cost);
        *replacement.queue.scope.report.borrow_mut() = report;
        self.queue = replacement.queue;
    }

    pub(crate) fn emitter(&self) -> LocalCommandEmitter<C> {
        LocalCommandEmitter {
            queue: Rc::downgrade(&self.queue),
        }
    }

    /// Consume accumulated observations and reset their counters to exact zero.
    ///
    /// Commands, outstanding projection and scope eligibility are unchanged. Reading
    /// a receipt does not schedule another checkpoint or acknowledge domain work.
    /// Later emissions/deliveries accumulate in the next report interval.
    pub fn take_report(&mut self) -> LocalCommandReport {
        std::mem::take(&mut *self.queue.scope.report.borrow_mut())
    }

    /// Retire the original scope, cancel its queued values and consume its receipt.
    ///
    /// Retirement is visible before payloads are dropped, and those drops run
    /// after internal borrows end. Already delivered domain work is not undone.
    /// Repeating retirement does not cancel the same work again, though it can
    /// consume observations made since the preceding report. No widget or
    /// navigation state is mutated.
    ///
    /// A later lawful context binding creates a fresh scope; it never revives or
    /// redirects an old emitter. Retirement alone does not perform application
    /// subject, editor or callback cleanup.
    pub fn retire(&mut self) -> LocalCommandRetirement {
        let cancelled = self.queue.cancel();

        LocalCommandRetirement {
            cancelled,
            report: self.take_report(),
        }
    }

    /// Deliver eligible frozen work and its required projection at the owner checkpoint.
    ///
    /// Call from the containing ordinary Screen's action flush, forwarding once
    /// to each participating component with the supplied live [`ScreenContext`].
    /// Apply preceding owned value-slot output and end its storage borrow first.
    /// The framework validates the original entry/window/mount and settlement
    /// phase; this is not an update, paint or arbitrary callback drain.
    ///
    /// Each [`LocalCommandWork::Command`] is removed and delivered at most once.
    /// Internal borrows and its queue charge are released before `reduce` runs.
    /// The receiver cap and the shared receiving-window 64-command App-attempt
    /// budget bound delivery. Reentrant emissions stay outside the checkpoint's
    /// frozen prefixes, including emissions into another intake; changing queues
    /// or forwarding again does not create another budget.
    ///
    /// `reduce` applies application rules and performs required checked retained
    /// or qualified editor projection. A refused projection keeps already
    /// delivered commands delivered, blocks later dependent input and stops this
    /// stream. A genuine later input/recovery/reconstruction opportunity may
    /// offer [`LocalCommandWork::ProjectOnly`] before new commands; idle,
    /// repaint and animation opportunities alone do not retry it. Never replay a
    /// domain command to repair its view. Budget exhaustion instead preserves
    /// undelivered dependent input for ordinary paced continuation.
    ///
    /// A successful call consumes the accumulated receipt into its result;
    /// inspect it even when the state is projection-blocked. A legitimately
    /// retired bound receiver cancels remaining original work and returns
    /// [`LocalCommandSettlementState::Retired`]. Repeated forwarding within one
    /// checkpoint delivers no command twice.
    ///
    /// # Errors
    ///
    /// [`LocalCommandSettleError::NoSettlementOwner`] identifies an unbound
    /// receiver or absent containing call. [`LocalCommandSettleError::WrongOwner`]
    /// identifies a different entry/window, [`LocalCommandSettleError::MountPending`]
    /// unfinished construction, and [`LocalCommandSettleError::Suspended`] an
    /// ineligible original entry. [`LocalCommandSettleError::WrongPhase`] rejects
    /// Layout/Paint or a call outside the actual settlement checkpoint. These
    /// errors neither deliver a command nor consume the receiver's report.
    pub fn settle(
        &mut self,
        cx: &mut ScreenContext<'_>,
        reduce: impl FnMut(LocalCommandWork<C>, &mut ScreenContext<'_>) -> LocalCommandProjection,
    ) -> Result<LocalCommandSettlement, LocalCommandSettleError> {
        self.settle_at_checkpoint(cx, ProjectionPolicy::Required, reduce)
    }

    fn settle_at_checkpoint(
        &mut self,
        cx: &mut ScreenContext<'_>,
        policy: ProjectionPolicy,
        mut work: impl FnMut(LocalCommandWork<C>, &mut ScreenContext<'_>) -> LocalCommandProjection,
    ) -> Result<LocalCommandSettlement, LocalCommandSettleError> {
        let scope = self.queue.scope.clone();
        cx.app.local_commands.validate_settlement(&scope)?;

        #[cfg(feature = "inspector")]
        use crate::core::inspector::{WorkKind, WorkPolicy};
        #[cfg(feature = "inspector")]
        let inspection_policy = match policy {
            ProjectionPolicy::Required => WorkPolicy::Required,
            ProjectionPolicy::Readout => WorkPolicy::Readout,
        };

        let mut delivered = 0;
        // Each scope gets one forwarding pass through this frozen checkpoint.
        if !scope.is_retired() && !scope.visited.replace(true) {
            if scope.projection_outstanding() && scope.may_retry_projection() {
                #[cfg(feature = "inspector")]
                let inspection = cx.tree.as_deref().and_then(|tree| tree.inspector_state.begin_work(WorkKind::ProjectOnly, inspection_policy));
                let outcome = work(LocalCommandWork::ProjectOnly, cx);
                #[cfg(feature = "inspector")]
                if let Some(inspection) = inspection {
                    inspection.complete(outcome.into());
                }
                scope.record_projection(policy, outcome);
            }

            while scope.take_permit() {
                let next = self.queue.items.borrow_mut().pop_front();
                let Some((command, charge)) = next else {
                    break;
                };

                self.queue.bytes.set(self.queue.bytes.get() - charge);
                scope.queued.set(scope.queued.get() - 1);
                scope.report.borrow_mut().delivered_one();
                delivered += 1;

                #[cfg(feature = "inspector")]
                let inspection = cx.tree.as_deref().and_then(|tree| tree.inspector_state.begin_work(WorkKind::Command, inspection_policy));
                let outcome = work(LocalCommandWork::Command(command), cx);
                #[cfg(feature = "inspector")]
                if let Some(inspection) = inspection {
                    inspection.complete(outcome.into());
                }
                scope.record_projection(policy, outcome);
            }
        }

        let state = if scope.is_retired() {
            self.queue.cancel();
            LocalCommandSettlementState::Retired
        } else if scope.projection_outstanding() {
            LocalCommandSettlementState::ProjectionRefused
        } else if scope.queued.get() != 0 {
            LocalCommandSettlementState::Pending
        } else {
            LocalCommandSettlementState::Complete
        };

        Ok(LocalCommandSettlement {
            delivered,
            state,
            report: self.take_report(),
        })
    }

    /// Settle with separate application-state reduction and required projection callbacks.
    ///
    /// Uses the required checkpoint policy of [`Self::settle`]. Each delivered command calls `reduce` once.
    /// After it returns normally, `project` reads the resulting state and reports a [`LocalCommandProjection`].
    /// A projection-only recovery calls `project` alone. Empty, ineligible or already-forwarded
    /// checkpoints add no callback. The original owner, frozen-prefix, budget and refusal rules apply.
    ///
    /// The call borrows `state` only for its duration and requires no `'static`, framework
    /// trait, `Clone`, `Debug` or `Default` bound. The application owns command meaning,
    /// validation and projection bookkeeping. [`LocalCommandProjection::Complete`] can show a domain rejection.
    /// Inspect the [`LocalCommandSettlement`] for remaining work and receipt failures. Rendering is separate.
    /// Refused projection leaves prior application changes and writes in place.
    ///
    /// # Errors
    ///
    /// Returns the full result of [`Self::settle`], including blocked or retired states
    /// and the consumed receipt. An entry error delivers nothing and leaves the
    /// receipt intact. The adapter neither replays a reduced command nor schedules
    /// a projection retry.
    pub fn settle_with<S>(
        &mut self,
        cx: &mut ScreenContext<'_>,
        state: &mut S,
        reduce: impl FnMut(&mut S, C),
        project: impl FnMut(&mut S, &mut ScreenContext<'_>) -> LocalCommandProjection,
    ) -> Result<LocalCommandSettlement, LocalCommandSettleError> {
        self.settle_with_policy(cx, state, ProjectionPolicy::Required, reduce, project)
    }

    /// Settle commands whose entire projection is an independent readout (HAL-425F §9.1.3).
    ///
    /// Forward once from the actual containing Screen's action flush with its supplied context.
    /// Apply preceding owned values first and keep one policy for the receiving scope.
    /// Use [`Self::settle_with`] or [`Self::settle`] for any input dependency, such as editor
    /// contents, focus or availability.
    ///
    /// Each command delivered from the frozen prefix calls `reduce` once. When it returns normally,
    /// `project` reads the resulting state. In an independent counter, a click takes the count from 7 to 8.
    /// If [`WidgetTree::set_label_text`] fails, the count stays at 8 and the readout remains outstanding.
    /// When a genuine recovery opportunity is offered, `project` runs once before further delivery.
    /// It reads the current count without running `reduce` again. If the readout is still outstanding,
    /// a second click's command can be accepted and delivered under the ordinary budget, taking the count to 9.
    /// If that write also fails, a later recovery can project 9. An equal or changed success clears
    /// the outstanding projection.
    ///
    /// A readout refusal keeps admission, budget continuation and independent input available. It requests no frame.
    /// Idle traversal, repaint and animation alone do not request retries.
    /// An outstanding readout returns [`LocalCommandSettlementState::ProjectionRefused`] ahead of [`LocalCommandSettlementState::Pending`].
    /// Each delivered command is counted. Retirement takes precedence and cancels remaining original work.
    /// An outstanding required refusal retains its input fence through failed retries. This call borrows `state` and retains neither callback.
    ///
    /// # Errors
    ///
    /// Uses the owner, phase, mount and suspension checks of [`Self::settle`].
    /// Entry errors deliver no command and leave the accumulated receipt intact.
    pub fn settle_readout_with<S>(
        &mut self,
        cx: &mut ScreenContext<'_>,
        state: &mut S,
        reduce: impl FnMut(&mut S, C),
        project: impl FnMut(&mut S, &mut ScreenContext<'_>) -> LocalCommandProjection,
    ) -> Result<LocalCommandSettlement, LocalCommandSettleError> {
        self.settle_with_policy(cx, state, ProjectionPolicy::Readout, reduce, project)
    }

    fn settle_with_policy<S>(
        &mut self,
        cx: &mut ScreenContext<'_>,
        state: &mut S,
        policy: ProjectionPolicy,
        mut reduce: impl FnMut(&mut S, C),
        mut project: impl FnMut(&mut S, &mut ScreenContext<'_>) -> LocalCommandProjection,
    ) -> Result<LocalCommandSettlement, LocalCommandSettleError> {
        self.settle_at_checkpoint(cx, policy, |work, cx| {
            // SPEC-HAL-425F §9.1.1. ProjectOnly writes current state without reducing another command.
            if let LocalCommandWork::Command(command) = work {
                reduce(state, command);
            }

            project(state, cx)
        })
    }
}

/// Weak UI-local emission capability for one original receiving scope only.
///
/// Cloning requires no `C: Clone` and prolongs neither the receiver nor its
/// mount, App or application model. This type is non-`Send` and non-`Sync` even
/// for a transferable command. It grants no model/tree mutation, managed-action
/// execution or rendering authority. Retirement/replacement never redirects a
/// clone to a successor; choose the direct or owner-reported admission path below.
pub struct LocalCommandEmitter<C: 'static> {
    /// Weak original queue identity, never ownership of a replacement receiver.
    queue: Weak<Queue<C>>,
}

/// Duplicates only the weak original-scope capability, without cloning a command.
impl<C: 'static> Clone for LocalCommandEmitter<C> {
    fn clone(&self) -> Self {
        Self { queue: self.queue.clone() }
    }
}

impl<C: 'static> LocalCommandEmitter<C> {
    /// Try to transfer one owned command into this original scope's bounded queue.
    ///
    /// Success means admission, including
    /// [`LocalCommandAdmission::QueuedNotificationUnavailable`]; it does not mean
    /// reducer execution, domain success or presentation. Never duplicate accepted
    /// work just because its notification failed.
    ///
    /// # Errors
    ///
    /// Returns [`LocalCommandSendError`] with the original unadmitted value and
    /// typed lifetime, eligibility, projection or resource refusal. Refusals and
    /// notification failures are recorded while the original queue exists. If
    /// that receiver has been destroyed, there is no owner-readable receipt to
    /// retain. Diagnostics impose no `C: Debug` bound and do not print the value.
    pub fn try_emit(&self, command: C) -> Result<LocalCommandAdmission, LocalCommandSendError<C>> {
        let Some(queue) = self.queue.upgrade() else {
            return Err(LocalCommandSendError {
                command,
                reason: LocalCommandRefusal::Retired,
            });
        };
        let attempt = || {
            queue.scope.admission()?;
            // The application cost function runs without queue/registry borrows.
            let extra = match queue.cost {
                Some(cost) => cost(&command).ok_or(LocalCommandRefusal::PayloadCostUnavailable)?,
                None => 0,
            };
            let charge = std::mem::size_of::<C>().checked_add(extra).ok_or(LocalCommandRefusal::PayloadCostOverflow)?;
            queue.scope.admission()?;

            if charge > queue.limits.payload_bytes {
                return Err(LocalCommandRefusal::PayloadLimit);
            }

            if queue.scope.queued.get() >= queue.limits.queue_items {
                return Err(LocalCommandRefusal::ItemLimit);
            }

            let total = queue.bytes.get().checked_add(charge).ok_or(LocalCommandRefusal::PayloadCostOverflow)?;
            if total > queue.limits.queued_bytes {
                return Err(LocalCommandRefusal::QueuedResourceLimit);
            }

            Ok((charge, total))
        };

        let (charge, total) = match attempt() {
            Ok(value) => value,
            Err(reason) => {
                queue.scope.report.borrow_mut().refused_one(reason);
                queue.scope.receipt_notice();

                return Err(LocalCommandSendError { command, reason });
            }
        };
        queue.items.borrow_mut().push_back((command, charge));
        queue.bytes.set(total);
        queue.scope.queued.set(queue.scope.queued.get() + 1);
        queue.scope.report.borrow_mut().accepted_one();

        if queue.scope.notify() {
            Ok(LocalCommandAdmission::Queued)
        } else {
            queue.scope.report.borrow_mut().notification_failed();

            Ok(LocalCommandAdmission::QueuedNotificationUnavailable)
        }
    }

    /// Emit through the ordinary bounded owner-reporting callback path.
    ///
    /// Admission/refusal and failed notification are observed in the live
    /// receiver's report. A refused payload is disposed only after internal
    /// borrows end. When the original receiver is gone, retired callback emission
    /// is intentionally disposed with no successor receipt. Use [`Self::try_emit`]
    /// when the caller must retain a refused payload for explicit handling.
    /// This operation promises neither unconditional delivery nor domain success.
    pub fn emit(&self, command: C) {
        // The direct path records every refusal before returning the original C.
        // Dispose it only after that path released all internal borrows.
        match self.try_emit(command) {
            Ok(_) => {}
            Err(refused) => drop(refused),
        }
    }

    /// Map an ordinary activation callback to one fixed Copy command per invocation.
    ///
    /// The returned closure captures only a weak emitter clone and the immutable
    /// command value, delegating each call to [`Self::emit`]. It captures no live
    /// application model, widget or context, and its outcomes remain owner-readable
    /// while the original receiver exists. Repeated activations are not coalesced
    /// into a last-value slot or a success acknowledgment.
    pub fn callback(&self, command: C) -> impl FnMut() + 'static
    where
        C: Copy,
    {
        let emitter = self.clone();

        move || emitter.emit(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_validate_all_storage_and_settlement_bounds() {
        assert_eq!(LocalCommandLimits::new(0, 1, 1, 1), Err(LocalCommandLimitsError::ZeroQueueItems));
        assert_eq!(LocalCommandLimits::new(1, 0, 1, 1), Err(LocalCommandLimitsError::ZeroPayloadBytes));
        assert_eq!(LocalCommandLimits::new(1, 1, 0, 1), Err(LocalCommandLimitsError::ZeroQueuedBytes));
        assert!(matches!(LocalCommandLimits::new(1, 1, 1, 65), Err(LocalCommandLimitsError::InvalidSettlementItems { requested: 65 })));
        assert!(matches!(LocalCommandLimits::new(1, 2, 1, 1), Err(LocalCommandLimitsError::PayloadExceedsQueue { .. })));
        let limits = LocalCommandLimits::default();
        assert_eq!((limits.queue_items(), limits.payload_bytes(), limits.queued_bytes(), limits.settlement_items()), (256, 65_536, 262_144, 64));
    }

    #[test]
    fn receipt_exhaustion_remains_a_lower_bound_and_normal_cancellation_is_not_failure() {
        let mut report = LocalCommandReport::default();
        report.accepted_one();
        report.delivered_one();
        report.cancelled_items(3);
        assert!(!report.is_empty());
        assert!(!report.has_failures());
        report.refused[LocalCommandRefusal::ItemLimit.index()] = LocalCommandCount::Exact(u64::MAX);
        report.refused_one(LocalCommandRefusal::ItemLimit);
        assert_eq!(report.refused(LocalCommandRefusal::ItemLimit), LocalCommandCount::AtLeast(u64::MAX));
        report.refused_one(LocalCommandRefusal::ItemLimit);
        assert_eq!(report.refused(LocalCommandRefusal::ItemLimit), LocalCommandCount::AtLeast(u64::MAX));
        assert!(report.has_failures());
    }

    #[test]
    fn owned_payload_needs_no_clone_or_debug_and_unbound_emission_preserves_it() {
        struct Owned(String);
        let receiver = LocalCommands::with_payload_cost(LocalCommandLimits::default(), |value: &Owned| Some(value.0.capacity()));
        let error = receiver.emitter().try_emit(Owned("original".into())).err().unwrap();
        assert_eq!(error.reason, LocalCommandRefusal::Retired);
        assert_eq!(error.command.0, "original");
        assert!(!format!("{error:?}").contains("original"));
    }
}
