use super::{
    DeliveryStatus, DisplayText, DisplayValue, InspectorEvent, InspectorInvalidation, InspectorObservation, InspectorProperty, InspectorTarget, InspectorWork,
    PropertyOutcome, WATCH_CAPACITY, WATCH_LIMIT, Watch, WatchError, WorkKind, WorkOutcome, WorkPolicy, input::InspectorPress,
};
use crate::core::{layout::LayoutResult, math::RectF, widget_tree::WidgetMountToken};
use crossbeam_channel::{Sender, TrySendError};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    sync::{Arc, atomic::Ordering},
};

// SPEC-HAL-426 INV-426-SESSION keeps the inactive tree free of recorder allocations.
#[derive(Default)]
pub(crate) struct InspectorState {
    enabled: Cell<bool>,
    data:    RefCell<Option<Rc<RefCell<Recording>>>>,
}

#[derive(Default)]
pub(super) struct Recording {
    last_id:          u64,
    watches:          Vec<Subscription>,
    pub(super) panel: Option<Panel>,
    pub(super) held:  [Option<InspectorPress>; 5],
    active_work:      Option<ActiveWork>,
}

#[derive(Clone)]
pub(super) struct Panel {
    pub(super) root:      WidgetMountToken,
    pub(super) selection: Selection,
}

#[derive(Clone)]
pub(super) struct Selection {
    pub(super) id:      u64,
    pub(super) mount:   WidgetMountToken,
    pub(super) name:    DisplayText,
    pub(super) values:  bool,
    pub(super) display: Option<DisplayValue>,
    pub(super) recent:  Recent,
}

#[derive(Clone, Copy, PartialEq, Default)]
pub(super) struct Recent {
    pub(super) property: Option<(InspectorProperty, PropertyOutcome)>,
    pub(super) effects:  Option<InspectorInvalidation>,
    pub(super) work:     Option<(WorkKind, WorkPolicy, WorkOutcome)>,
    pub(super) layout:   Option<LayoutResult>,
    pub(super) paint:    Option<RectF>,
}

struct Subscription {
    id:     u64,
    mount:  WidgetMountToken,
    values: bool,
    sender: Sender<InspectorEvent>,
    status: Arc<DeliveryStatus>,
}

impl Subscription {
    fn is_live(&self) -> bool {
        self.mount.is_live() && !self.status.receiver_dropped.load(Ordering::Acquire)
    }

    fn matches(&self, target: InspectorTarget) -> bool {
        self.mount.inspector_target() == target && self.is_live()
    }

    fn send(&self, event: InspectorEvent) {
        // SPEC-HAL-426 INV-426-DELIVERY drops the newest record for this reader only.
        if let Err(TrySendError::Full(_)) = self.sender.try_send(event) {
            // Only the tree writes the count. The receiver can read it independently.
            let dropped = &self.status.dropped;
            dropped.store(dropped.load(Ordering::Relaxed).saturating_add(1), Ordering::Relaxed);
        }
    }
}

impl Selection {
    fn matches(&self, target: InspectorTarget) -> bool {
        self.mount.inspector_target() == target && self.mount.is_live()
    }

    fn observe(&mut self, observation: InspectorObservation, display: Option<DisplayValue>) {
        match observation {
            InspectorObservation::Property { property, outcome } => {
                self.recent.property = Some((property, outcome));
                if self.values && display.is_some() {
                    self.display = display;
                }
            }
            InspectorObservation::Invalidation(effects) => self.recent.effects = Some(effects),
            InspectorObservation::Layout { result, .. } => self.recent.layout = Some(result),
            InspectorObservation::LocalPaint { rect } => self.recent.paint = Some(rect),
            InspectorObservation::WorkFinished(_) => {}
        }
    }
}

impl Recording {
    pub(super) fn issue_id(&mut self) -> Option<u64> {
        let next = self.last_id.checked_add(1)?;
        self.last_id = next;
        Some(next)
    }

    fn reap(&mut self) {
        self.watches.retain(Subscription::is_live);
    }

    fn record(&mut self, target: InspectorTarget, observation: impl FnOnce() -> InspectorObservation, display: Option<DisplayValue>) {
        let selected = self
            .panel
            .as_mut()
            .map(|panel| &mut panel.selection)
            .filter(|selection| selection.matches(target));
        if selected.is_none() && !self.watches.iter().any(|watch| watch.matches(target)) {
            return;
        }

        let observation = observation();
        let mut work = None;
        if matches!(observation, InspectorObservation::Property { .. } | InspectorObservation::Invalidation(_))
            && let Some(active) = &mut self.active_work
        {
            // SPEC-HAL-426 INV-426-WORK associates the current callback with the
            // recipients live at the write, including a recipient whose FIFO is full.
            active.recipients.retain(|id| {
                self.watches.iter().any(|watch| watch.id == *id && watch.is_live())
                    || self
                        .panel
                        .as_ref()
                        .is_some_and(|panel| panel.selection.id == *id && panel.selection.mount.is_live())
            });
            for id in self.watches.iter().filter(|watch| watch.matches(target)).map(|watch| watch.id) {
                active.touch(id);
            }
            if let Some(selection) = self.panel.as_ref().map(|panel| &panel.selection).filter(|selection| selection.matches(target)) {
                active.touch(selection.id);
            }
            work = Some(active.work);
        }

        if let Some(sequence) = self.issue_id() {
            for watch in self.watches.iter().filter(|watch| watch.matches(target)) {
                watch.send(InspectorEvent {
                    sequence,
                    target,
                    observation,
                    work,
                    display: if watch.values { display } else { None },
                });
            }
        }

        if let Some(selection) = self
            .panel
            .as_mut()
            .map(|panel| &mut panel.selection)
            .filter(|selection| selection.matches(target))
        {
            selection.observe(observation, display);
        }
    }

    fn complete_work(&mut self, active: ActiveWork, outcome: WorkOutcome) {
        if active.recipients.is_empty() {
            return;
        }

        if let Some(sequence) = self.issue_id() {
            for watch in self.watches.iter().filter(|watch| active.recipients.contains(&watch.id) && watch.is_live()) {
                watch.send(InspectorEvent {
                    sequence,
                    target: watch.mount.inspector_target(),
                    observation: InspectorObservation::WorkFinished(outcome),
                    work: Some(active.work),
                    display: None,
                });
            }
        }

        if let Some(panel) = &mut self.panel
            && active.recipients.contains(&panel.selection.id)
            && panel.selection.mount.is_live()
        {
            panel.selection.recent.work = Some((active.work.kind, active.work.policy, outcome));
        }
    }
}

impl InspectorState {
    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled.get()
    }

    pub(crate) fn set_enabled(&self, enabled: bool) {
        self.enabled.set(enabled);
        self.with_recording(|recording| {
            recording.reap();
            if !enabled {
                recording.panel = None;
                recording.active_work = None;
            }
        });
    }

    pub(super) fn with_recording<R>(&self, use_recording: impl FnOnce(&mut Recording) -> R) -> Option<R> {
        let data = self.data.borrow();
        let recording = data.as_ref()?;
        Some(use_recording(&mut recording.borrow_mut()))
    }

    pub(super) fn ensure_recording<R>(&self, use_recording: impl FnOnce(&mut Recording) -> R) -> R {
        let mut data = self.data.borrow_mut();
        let recording = data.get_or_insert_with(Default::default);
        use_recording(&mut recording.borrow_mut())
    }

    pub(super) fn subscribe(&self, mount: WidgetMountToken, values: bool) -> Result<Watch, WatchError> {
        self.ensure_recording(|recording| {
            // SPEC-HAL-426 INV-426-DELIVERY reclaims closed receivers at admission.
            recording.reap();
            if recording.watches.len() >= WATCH_LIMIT {
                return Err(WatchError::Capacity);
            }

            let id = recording.issue_id().ok_or(WatchError::OrderExhausted)?;
            let (sender, receiver) = crossbeam_channel::bounded(WATCH_CAPACITY);
            let status = Arc::new(DeliveryStatus::default());
            recording.watches.push(Subscription {
                id,
                mount,
                values,
                sender,
                status: Arc::clone(&status),
            });
            Ok(Watch { receiver, status })
        })
    }

    pub(crate) fn retire_mount(&self) {
        // SPEC-HAL-426 INV-426-WATCH disconnects retired senders while paused too.
        self.with_recording(|recording| {
            recording.reap();
            if recording.panel.as_ref().is_some_and(|panel| !panel.root.is_live()) {
                recording.panel = None;
            }

            if let Some(panel) = &mut recording.panel {
                if !panel.selection.mount.is_live() {
                    panel.selection.values = false;
                    panel.selection.display = None;
                }
            }
        });
    }

    pub(crate) fn wants_display(&self, target: InspectorTarget) -> bool {
        self.is_enabled()
            && self.with_recording(|recording| {
                recording.watches.iter().any(|watch| watch.values && watch.matches(target))
                    || recording
                        .panel
                        .as_ref()
                        .is_some_and(|panel| panel.selection.values && panel.selection.matches(target))
            }) == Some(true)
    }

    pub(crate) fn record(&self, target: InspectorTarget, observation: impl FnOnce() -> InspectorObservation, display: Option<DisplayValue>) {
        if self.is_enabled() {
            self.with_recording(|recording| recording.record(target, observation, display));
        }
    }

    pub(crate) fn begin_work(&self, kind: WorkKind, policy: WorkPolicy) -> Option<WorkScope> {
        if !self.is_enabled() {
            return None;
        }

        let mut data = self.data.borrow_mut();
        let owner = data.get_or_insert_with(Default::default);
        let mut recording = owner.borrow_mut();
        let id = recording.issue_id()?;
        let work = InspectorWork { id, kind, policy };
        let previous = recording.active_work.replace(ActiveWork { work, recipients: Vec::new() });
        Some(WorkScope {
            recording: Rc::downgrade(owner),
            id,
            previous,
        })
    }
}

struct ActiveWork {
    work:       InspectorWork,
    recipients: Vec<u64>,
}

impl ActiveWork {
    fn touch(&mut self, id: u64) {
        // The live registry and its one selection bound this list on every write.
        if !self.recipients.contains(&id) {
            self.recipients.push(id);
        }
    }
}

// SPEC-HAL-426 INV-426-WORK keeps nested work independent without borrowing the
// tree across application code. Unwinding restores the enclosing scope only.
pub(crate) struct WorkScope {
    recording: Weak<RefCell<Recording>>,
    id:        u64,
    previous:  Option<ActiveWork>,
}

impl WorkScope {
    fn restore(&mut self, recording: &mut Recording) -> Option<ActiveWork> {
        if recording.active_work.as_ref().is_some_and(|work| work.work.id == self.id) {
            std::mem::replace(&mut recording.active_work, self.previous.take())
        } else {
            None
        }
    }

    pub(crate) fn complete(mut self, outcome: WorkOutcome) {
        if let Some(recording) = self.recording.upgrade() {
            let mut recording = recording.borrow_mut();
            if let Some(work) = self.restore(&mut recording) {
                recording.complete_work(work, outcome);
            }
        }
    }
}

impl Drop for WorkScope {
    fn drop(&mut self) {
        if let Some(recording) = self.recording.upgrade() {
            self.restore(&mut recording.borrow_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::widget_tree::WidgetTree, widgets::label::Label};
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn inspector_disabled_and_unwatched_observation_stays_lazy() {
        let state = InspectorState::default();
        let target = InspectorTarget {
            widget_id:        crate::utils::id::TreeWidgetId(1),
            mount_generation: 1,
        };
        assert!(state.begin_work(WorkKind::Command, WorkPolicy::Required).is_none());
        assert!(!state.wants_display(target));
        state.record(target, || panic!("disabled observation evaluated"), None);
        assert!(state.data.borrow().is_none());
        state.set_enabled(true);
        state.record(target, || panic!("unwatched observation evaluated"), None);
        assert!(state.data.borrow().is_none());
    }

    #[test]
    fn inspector_nested_work_and_unwind_cannot_leak_completion() {
        let mut tree = WidgetTree::new();
        let a = tree.create_root(Box::new(Label::new("a")), None, 0);
        let b = tree.add_child(a, Box::new(Label::new("b")), None, 0);
        let a = tree.widget_handle::<Label>(a).unwrap();
        let b = tree.widget_handle::<Label>(b).unwrap();
        let a_watch = tree.inspector().watch(&a).unwrap();
        let b_watch = tree.inspector().watch(&b).unwrap();
        tree.inspector().set_enabled(true);
        let outer = tree.inspector_state.begin_work(WorkKind::Command, WorkPolicy::Readout).unwrap();
        assert_eq!(tree.set_label_text(&a, "a"), Ok(false));
        let a_work = a_watch.try_recv().unwrap().work.unwrap();
        assert!(
            catch_unwind(AssertUnwindSafe(|| {
                let _inner = tree.inspector_state.begin_work(WorkKind::ProjectOnly, WorkPolicy::Required).unwrap();
                assert_eq!(tree.set_label_text(&b, "b"), Ok(false));
                panic!("projection consumer unwinds");
            }))
            .is_err()
        );
        let b_work = b_watch.try_recv().unwrap().work.unwrap();
        assert_ne!(a_work.id, b_work.id);
        assert_eq!((b_work.kind, b_work.policy), (WorkKind::ProjectOnly, WorkPolicy::Required));
        assert_eq!(tree.set_label_text(&a, "a"), Ok(false));
        assert_eq!(a_watch.try_recv().unwrap().work, Some(a_work));
        outer.complete(WorkOutcome::Complete);
        assert_eq!(a_watch.try_recv().unwrap().observation, InspectorObservation::WorkFinished(WorkOutcome::Complete));
        assert_eq!(b_watch.try_recv(), Err(super::super::WatchReceiveError::Empty));
        assert_eq!(tree.set_label_text(&b, "b"), Ok(false));
        assert_eq!(b_watch.try_recv().unwrap().work, None);
    }
}
