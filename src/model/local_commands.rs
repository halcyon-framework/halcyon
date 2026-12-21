//! Bounded, UI-local command intake for ordinary Screens (HAL-425F).
//!
//! An emitter owns neither a model nor a widget. The containing Screen settles
//! owned commands and required checked projections at the existing post-route
//! checkpoint. Enqueueing is not execution or domain success.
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

use crate::core::app::{ScreenContext, local_commands::CommandScope};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fmt,
    rc::{Rc, Weak},
};

/// Immutable item, retained-resource and per-checkpoint bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCommandLimits {
    queue_items:      usize,
    payload_bytes:    usize,
    queued_bytes:     usize,
    settlement_items: usize,
}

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

    pub fn queue_items(&self) -> usize {
        self.queue_items
    }

    pub fn payload_bytes(&self) -> usize {
        self.payload_bytes
    }

    pub fn queued_bytes(&self) -> usize {
        self.queued_bytes
    }

    pub fn settlement_items(&self) -> usize {
        self.settlement_items
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandLimitsError {
    #[error("local command item capacity must be nonzero")]
    ZeroQueueItems,

    #[error("local command payload capacity must be nonzero")]
    ZeroPayloadBytes,

    #[error("local command aggregate capacity must be nonzero")]
    ZeroQueuedBytes,

    #[error("local command settlement capacity {requested} is outside 1..=64")]
    InvalidSettlementItems { requested: usize },

    #[error("local command payload capacity {payload_bytes} exceeds aggregate capacity {queued_bytes}")]
    PayloadExceedsQueue { payload_bytes: usize, queued_bytes: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandAdmission {
    Queued,
    QueuedNotificationUnavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandRefusal {
    #[error("local command scope is retired")]
    Retired,

    #[error("local command scope is suspended")]
    Suspended,

    #[error("local command checkpoint awaits required projection")]
    CheckpointBlocked,

    #[error("local command item capacity is full")]
    ItemLimit,

    #[error("local command payload exceeds its resource capacity")]
    PayloadLimit,

    #[error("local command aggregate resource capacity is full")]
    QueuedResourceLimit,

    #[error("local command payload cost is unavailable")]
    PayloadCostUnavailable,

    #[error("local command payload cost overflowed")]
    PayloadCostOverflow,
}

impl LocalCommandRefusal {
    fn index(self) -> usize {
        self as usize
    }
}

/// A refused direct emission retains its original payload without a Debug bound.
pub struct LocalCommandSendError<C> {
    pub command: C,
    pub reason:  LocalCommandRefusal,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandCount {
    Exact(u64),
    AtLeast(u64),
}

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

/// A bounded receipt. Reading it never schedules, executes or acknowledges work.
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
    pub fn accepted(&self) -> LocalCommandCount {
        self.accepted
    }

    pub fn delivered(&self) -> LocalCommandCount {
        self.delivered
    }

    pub fn cancelled(&self) -> LocalCommandCount {
        self.cancelled
    }

    pub fn notification_failures(&self) -> LocalCommandCount {
        self.notification_failures
    }

    pub fn settlement_not_forwarded(&self) -> LocalCommandCount {
        self.settlement_not_forwarded
    }

    pub fn refused(&self, reason: LocalCommandRefusal) -> LocalCommandCount {
        self.refused[reason.index()]
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn has_failures(&self) -> bool {
        self.notification_failures.nonzero() || self.settlement_not_forwarded.nonzero() || self.refused.iter().any(|count| count.nonzero())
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

pub enum LocalCommandWork<C> {
    Command(C),
    ProjectOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandProjection {
    Complete,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalCommandSettlementState {
    Complete,
    Pending,
    ProjectionRefused,
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCommandSettlement {
    pub delivered: usize,
    pub state:     LocalCommandSettlementState,
    pub report:    LocalCommandReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalCommandRetirement {
    pub cancelled: usize,
    pub report:    LocalCommandReport,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandBindError {
    #[error("local commands require an actual containing Screen owner")]
    NoOwner,

    #[error("local command binding is not permitted in this phase")]
    WrongPhase,

    #[error("the containing Screen mount is unavailable")]
    MountUnavailable,

    #[error("local commands already have a live binding")]
    AlreadyBound,

    #[error("local command anchor belongs to another containing owner")]
    WrongOwner,

    #[error("local command anchor: {0}")]
    Anchor(crate::core::widget_tree::WidgetAccessError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LocalCommandSettleError {
    #[error("local commands require the actual containing settlement owner")]
    NoSettlementOwner,

    #[error("local command settlement is not permitted in this phase")]
    WrongPhase,

    #[error("local commands belong to another settlement owner")]
    WrongOwner,

    #[error("local command construction has not supplied its concrete mount")]
    MountPending,

    #[error("local command owner is suspended")]
    Suspended,
}

struct Queue<C> {
    scope:  Rc<CommandScope>,
    items:  RefCell<VecDeque<(C, usize)>>,
    bytes:  Cell<usize>,
    limits: LocalCommandLimits,
    cost:   Option<fn(&C) -> Option<usize>>,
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

/// One application-owned, bounded receiver. Constructing it has no scheduling effect.
pub struct LocalCommands<C: 'static> {
    queue: Rc<Queue<C>>,
}

impl<C: Copy + 'static> Default for LocalCommands<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Copy + 'static> LocalCommands<C> {
    pub fn new() -> Self {
        Self::with_limits(LocalCommandLimits::default())
    }

    pub fn with_limits(limits: LocalCommandLimits) -> Self {
        Self::construct(limits, None)
    }
}

impl<C: 'static> LocalCommands<C> {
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

    pub fn take_report(&mut self) -> LocalCommandReport {
        std::mem::take(&mut *self.queue.scope.report.borrow_mut())
    }

    pub fn retire(&mut self) -> LocalCommandRetirement {
        let cancelled = self.queue.cancel();

        LocalCommandRetirement {
            cancelled,
            report: self.take_report(),
        }
    }

    pub fn settle(
        &mut self,
        cx: &mut ScreenContext<'_>,
        mut reduce: impl FnMut(LocalCommandWork<C>, &mut ScreenContext<'_>) -> LocalCommandProjection,
    ) -> Result<LocalCommandSettlement, LocalCommandSettleError> {
        let scope = self.queue.scope.clone();
        cx.app.local_commands.validate_settlement(&scope)?;

        if scope.is_retired() {
            self.queue.cancel();

            return Ok(LocalCommandSettlement {
                delivered: 0,
                state:     LocalCommandSettlementState::Retired,
                report:    self.take_report(),
            });
        }

        // Once-only forwarding also prevents a nested component from recursively draining.
        if scope.visited.replace(true) {
            let state = if scope.blocked.get() {
                LocalCommandSettlementState::ProjectionRefused
            } else if scope.queued.get() != 0 {
                LocalCommandSettlementState::Pending
            } else {
                LocalCommandSettlementState::Complete
            };

            return Ok(LocalCommandSettlement {
                delivered: 0,
                state,
                report: self.take_report(),
            });
        }

        if scope.blocked.get() {
            if !scope.may_retry_projection() {
                return Ok(LocalCommandSettlement {
                    delivered: 0,
                    state:     LocalCommandSettlementState::ProjectionRefused,
                    report:    self.take_report(),
                });
            }

            let projection = reduce(LocalCommandWork::ProjectOnly, cx);
            if projection == LocalCommandProjection::Refused {
                scope.refuse_projection();
            } else {
                scope.blocked.set(false);
            }

            if scope.blocked.get() {
                return Ok(LocalCommandSettlement {
                    delivered: 0,
                    state:     LocalCommandSettlementState::ProjectionRefused,
                    report:    self.take_report(),
                });
            }
        }

        let mut delivered = 0;
        while scope.take_permit() {
            let next = self.queue.items.borrow_mut().pop_front();
            let Some((command, charge)) = next else {
                break;
            };

            self.queue.bytes.set(self.queue.bytes.get() - charge);
            scope.queued.set(scope.queued.get() - 1);
            scope.report.borrow_mut().delivered_one();
            delivered += 1;

            let projection = reduce(LocalCommandWork::Command(command), cx);
            if projection == LocalCommandProjection::Refused {
                scope.refuse_projection();
                break;
            }

            if scope.is_retired() {
                self.queue.cancel();
                break;
            }
        }

        let state = if scope.is_retired() {
            LocalCommandSettlementState::Retired
        } else if scope.blocked.get() {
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
}

/// Weak, UI-local emission capability for one original scope only.
pub struct LocalCommandEmitter<C: 'static> {
    queue: Weak<Queue<C>>,
}

impl<C: 'static> Clone for LocalCommandEmitter<C> {
    fn clone(&self) -> Self {
        Self { queue: self.queue.clone() }
    }
}

impl<C: 'static> LocalCommandEmitter<C> {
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

    pub fn emit(&self, command: C) {
        // The direct path records every refusal before returning the original C.
        // Dispose it only after that path released all internal borrows.
        match self.try_emit(command) {
            Ok(_) => {}
            Err(refused) => drop(refused),
        }
    }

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
