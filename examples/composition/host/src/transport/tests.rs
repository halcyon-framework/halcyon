use super::*;
use crate::model::Ledger;
use halcyon_composition_components::{DocumentId, DocumentPort, Documents, DraftKey};
use std::{sync::mpsc, time::Duration};

/// A private producer fixture pauses the actual dequeued packet after analysis
/// and its cancellation check, before envelope/terminal publication.
pub(crate) struct Held {
    packet:         Packet,
    shared:         Arc<Shared>,
    pub completion: Completion,
}

pub(crate) fn take(route: &Transport) -> Held {
    let packet = route.shared.queues.lock().unwrap().work.pop_front().unwrap();
    let completion = Completion {
        ticket: packet.work.ticket,
        result: Ok(AnalysisStats::analyze(&packet.work.input)),
    };
    assert!(!packet.cancelled.load(Ordering::Acquire));
    Held {
        packet,
        shared: Arc::clone(&route.shared),
        completion,
    }
}

impl Held {
    pub fn publish(&self) {
        assert_eq!(self.shared.publish_envelope(self.completion), Ok(true));
    }
    pub fn finish(self) {
        self.packet.terminal.store(1, Ordering::Release);
        self.shared.notify();
    }
}

pub(crate) fn stop(mut route: Transport) {
    route.close();
    for thread in &mut route.threads {
        thread.take().unwrap().join().unwrap();
    }
    assert_eq!(route.shared.active.load(Ordering::Acquire), 0);
}

pub(crate) fn closed_probe(route: &Transport) -> impl Fn() -> bool + use<> {
    let shared = Arc::clone(&route.shared);
    move || shared.closed.load(Ordering::Acquire)
}

pub(crate) fn take_join_handles(route: &mut Transport) -> Vec<std::thread::JoinHandle<()>> {
    route.threads.iter_mut().filter_map(Option::take).collect()
}

#[test]
fn actual_ingress_capacity_four_item_budget_backpressure_cancel_and_empty_rearm() {
    let (wake, notified) = mpsc::channel();
    let route = Transport::prepare(move || wake.send(()).is_ok()).unwrap();
    let documents = Documents::new();
    let session = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap().id;
    let mut ledger = Ledger::new();
    ledger.attach(session, DocumentId::A);
    let work = ledger.preview(session, documents.snapshot(DocumentId::A)).unwrap();
    let lease = route.submit(work).unwrap();
    let held = take(&route);
    for _ in 0..RESULT_CAPACITY {
        assert_eq!(route.shared.publish_envelope(held.completion), Ok(true));
    }
    assert_eq!(route.shared.publish_envelope(held.completion), Ok(false));
    assert_eq!(route.pending(), 16);
    route.shared.notify();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(route.drain().len(), DRAIN_BUDGET);
    route.finish_drain(|| false);
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    assert_eq!(route.pending(), 12);
    while route.pending() > 0 {
        assert!(route.drain().len() <= DRAIN_BUDGET);
    }
    route.finish_drain(|| false);
    while notified.try_recv().is_ok() {}
    route.finish_drain(|| false);
    assert!(notified.try_recv().is_err());
    lease.cancel();
    held.finish();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(lease.terminal_ready());
    stop(route);
}

#[test]
fn failed_wake_closes_route_and_two_actual_threads_terminate_without_ui_join() {
    let route = Transport::prepare(|| false).unwrap();
    assert_eq!(route.thread_count(), 2);
    assert_ne!(route.threads[0].as_ref().unwrap().thread().id(), route.threads[1].as_ref().unwrap().thread().id());
    let documents = Documents::new();
    let session = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap().id;
    let mut ledger = Ledger::new();
    ledger.attach(session, DocumentId::A);
    let lease = route.submit(ledger.preview(session, documents.snapshot(DocumentId::A)).unwrap()).unwrap();
    let held = take(&route);
    held.publish();
    held.finish();
    assert!(route.closed());
    assert_eq!(route.submit(ledger.preview(session, documents.snapshot(DocumentId::A)).unwrap()).err(), Some(DispatchError::Closed));
    assert!(lease.terminal_ready());
    stop(route);
}

#[test]
fn full_result_queue_cancel_and_shutdown_do_not_strand_the_producer() {
    let (wake, notified) = mpsc::channel();
    let route = Transport::prepare(move || wake.send(()).is_ok()).unwrap();
    let documents = Documents::new();
    let session = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap().id;
    let mut ledger = Ledger::new();
    ledger.attach(session, DocumentId::A);
    let first = route.submit(ledger.preview(session, documents.snapshot(DocumentId::A)).unwrap()).unwrap();
    let held = take(&route);
    for _ in 0..RESULT_CAPACITY {
        assert_eq!(route.shared.publish_envelope(held.completion), Ok(true));
    }
    let blocked = route.submit(ledger.preview(session, documents.snapshot(DocumentId::A)).unwrap()).unwrap();
    route.start();
    // Cancellation is safe even before the producer reaches park: unpark stores a permit.
    blocked.cancel();
    notified.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(blocked.terminal_ready());
    route.close();
    held.finish();
    assert!(first.terminal_ready());
    stop(route);
}
