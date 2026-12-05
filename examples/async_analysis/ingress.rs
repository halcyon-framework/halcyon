//! Fixed native analysis transport. Results and terminal records are separate from SignalBus.

use super::model::{self, AnalysisFailure, Completion, RequestTicket, WORKER_LIMIT, Work};
use crossbeam_channel::{Receiver, Sender, TryRecvError, TrySendError, bounded, select_biased};
use std::{
    fmt, io,
    sync::{
        Arc, Mutex, TryLockError,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    thread::{self, JoinHandle},
};

pub const CAPACITY: usize = 16;
pub const DRAIN_BUDGET: usize = 4;
pub const POOL_SIZE: usize = 2;

pub struct Cancellation {
    sender: Option<Sender<()>>,
}

#[derive(Clone)]
pub struct CancellationToken(Receiver<()>);

impl Cancellation {
    pub fn new() -> (Self, CancellationToken) {
        let (sender, receiver) = bounded(0);
        (Self { sender: Some(sender) }, CancellationToken(receiver))
    }

    pub fn cancel(&mut self) {
        self.sender.take();
    }
}

impl CancellationToken {
    pub fn is_canceled(&self) -> bool {
        matches!(self.0.try_recv(), Err(TryRecvError::Disconnected))
    }
}

struct Notification {
    wake:   Box<dyn Fn() -> bool + Send + Sync>,
    armed:  AtomicBool,
    dirty:  AtomicBool,
    closed: AtomicBool,
    stop:   Mutex<Option<Sender<()>>>,
}

impl Notification {
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);

        // NOTE: Only a closer holds this disposal guard; that closer always drops the stop sender.
        match self.stop.try_lock() {
            Ok(mut endpoint) => {
                endpoint.take();
            }
            Err(TryLockError::Poisoned(error)) => {
                error.into_inner().take();
            }
            Err(TryLockError::WouldBlock) => {}
        }
    }

    fn notify(&self) {
        self.dirty.store(true, Ordering::SeqCst);
        if !self.closed.load(Ordering::SeqCst) && !self.armed.swap(true, Ordering::SeqCst) && !(self.wake)() {
            self.close();
        }
    }
}

#[derive(Clone)]
pub struct Producer {
    sender:       Sender<Completion>,
    stopped:      Receiver<()>,
    notification: Arc<Notification>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Publication {
    Published = 1,
    Canceled = 2,
    Closed = 3,
}

impl Producer {
    fn publish(&self, completion: Completion, cancellation: &CancellationToken, terminal: &AtomicU8) -> Publication {
        let publication = if self.closed() {
            Publication::Closed
        } else {
            select_biased! {
                recv(self.stopped) -> _ => Publication::Closed,
                recv(cancellation.0) -> _ => Publication::Canceled,
                send(self.sender, completion) -> result => {
                    if result.is_ok() { Publication::Published } else { Publication::Closed }
                }
            }
        };

        // NOTE: Analysis has ended and the envelope or terminal record is visible before wake.
        terminal.store(publication as u8, Ordering::Release);
        self.notification.notify();
        publication
    }

    fn closed(&self) -> bool {
        self.notification.closed.load(Ordering::SeqCst)
    }
}

/// One of eight UI-owned leases; cancellation does not free it before terminal settlement.
pub struct Lease {
    pub ticket:   RequestTicket,
    cancellation: Cancellation,
    terminal:     Arc<AtomicU8>,
}

impl Lease {
    pub fn cancel(&mut self) {
        self.cancellation.cancel();
    }

    pub fn terminal_ready(&self) -> bool {
        self.terminal.load(Ordering::Acquire) != 0
    }

    pub fn terminal_failure(&self) -> Option<AnalysisFailure> {
        match self.terminal.load(Ordering::Acquire) {
            2 => Some(AnalysisFailure::Canceled),
            3 => Some(AnalysisFailure::DeliveryClosed),
            _ => None,
        }
    }
}

struct Retirement {
    terminal: Arc<AtomicU8>,
    producer: Producer,
}

impl Drop for Retirement {
    fn drop(&mut self) {
        // A stopped queue also retires packets that no worker started.
        if self
            .terminal
            .compare_exchange(0, Publication::Closed as u8, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.producer.notification.notify();
        }
    }
}

struct Packet {
    work:         Work,
    cancellation: CancellationToken,
    retirement:   Retirement,
}

impl Packet {
    fn run(self) {
        let Self {
            work,
            cancellation,
            retirement,
        } = self;
        let result = if cancellation.is_canceled() {
            Err(AnalysisFailure::Canceled)
        } else {
            Ok(model::analyze(&work.input))
        };
        let ticket = work.ticket;
        drop(work.input);

        retirement.producer.publish(Completion { ticket, result }, &cancellation, &retirement.terminal);
    }

    fn refuse(self) {
        // try_send did not transfer ownership: there is no worker terminal notification to publish.
        self.retirement.terminal.store(Publication::Closed as u8, Ordering::Release);
    }
}

/// Exactly two persistent threads, created once with the primary native application.
pub struct WorkerPool {
    sender:   Option<Sender<Packet>>,
    producer: Producer,
    threads:  Vec<JoinHandle<()>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchFailure {
    Busy,
    Closed,
}

impl fmt::Display for DispatchFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Busy => "Busy: analysis work queue is full",
            Self::Closed => "Analysis work route is closed",
        })
    }
}

impl WorkerPool {
    pub fn new(producer: Producer) -> io::Result<Self> {
        let (sender, receiver) = bounded::<Packet>(WORKER_LIMIT);
        let mut pool = Self {
            sender: Some(sender),
            producer,
            threads: Vec::with_capacity(POOL_SIZE),
        };

        for index in 0..POOL_SIZE {
            let receiver = receiver.clone();
            let producer = pool.producer.clone();
            let thread = thread::Builder::new().name(format!("analysis-worker-{}", index + 1)).spawn(move || {
                loop {
                    select_biased! {
                        recv(producer.stopped) -> _ => break,
                        recv(receiver) -> packet => match packet {
                            Ok(packet) if !producer.closed() => packet.run(),
                            _ => break,
                        },
                    }
                }
            })?;
            pool.threads.push(thread);
        }

        Ok(pool)
    }

    pub fn submit(&self, work: Work) -> Result<Lease, DispatchFailure> {
        if self.producer.closed() {
            return Err(DispatchFailure::Closed);
        }
        let (cancellation, token) = Cancellation::new();
        let terminal = Arc::new(AtomicU8::new(0));
        let lease = Lease {
            ticket: work.ticket,
            cancellation,
            terminal: Arc::clone(&terminal),
        };
        let packet = Packet {
            work,
            cancellation: token,
            retirement: Retirement {
                terminal,
                producer: self.producer.clone(),
            },
        };
        let Some(sender) = &self.sender else {
            packet.refuse();
            return Err(DispatchFailure::Closed);
        };

        match sender.try_send(packet) {
            Ok(()) => Ok(lease),
            Err(error) => {
                let refusal = if matches!(error, TrySendError::Full(_)) { DispatchFailure::Busy } else { DispatchFailure::Closed };
                error.into_inner().refuse();
                Err(refusal)
            }
        }
    }

    pub fn thread_count(&self) -> usize {
        self.threads.len()
    }
}

impl Drop for WorkerPool {
    fn drop(&mut self) {
        self.producer.notification.close();
        self.sender.take();
        // NOTE: Shutdown disconnects work/publication; dropping handles never joins unfinished workers on UI.
        self.threads.clear();
    }
}

pub struct Ingress {
    receiver: Receiver<Completion>,
    producer: Producer,
}

impl Ingress {
    pub fn new(wake: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        let (sender, receiver) = bounded(CAPACITY);
        let (stop, stopped) = bounded(0);
        let notification = Arc::new(Notification {
            wake:   Box::new(wake),
            armed:  AtomicBool::new(false),
            dirty:  AtomicBool::new(false),
            closed: AtomicBool::new(false),
            stop:   Mutex::new(Some(stop)),
        });
        Self {
            receiver,
            producer: Producer { sender, stopped, notification },
        }
    }

    pub fn producer(&self) -> Producer {
        self.producer.clone()
    }

    pub fn drain(&self) -> Vec<Completion> {
        self.producer.notification.dirty.swap(false, Ordering::SeqCst);
        self.receiver.try_iter().take(DRAIN_BUDGET).collect()
    }

    /// The caller has ended its model/UI borrow before this potentially waking handshake.
    pub fn finish_drain(&self, pending_terminals: bool) {
        let notification = &self.producer.notification;
        notification.armed.store(false, Ordering::SeqCst);
        if pending_terminals || !self.receiver.is_empty() || notification.dirty.swap(false, Ordering::SeqCst) {
            notification.notify();
        }
    }

    pub fn pending(&self) -> usize {
        self.receiver.len()
    }

    pub fn closed(&self) -> bool {
        self.producer.closed()
    }

    pub fn close(&self) {
        self.producer.notification.close();
    }
}

impl Drop for Ingress {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            AnalysisScreen, Application, Transport,
            model::{DocumentId, Refusal, RequestId, RequestOwner, Revision, ViewLifetime},
        },
        *,
    };
    use std::{
        cell::RefCell,
        collections::HashSet,
        rc::Rc,
        sync::{atomic::AtomicUsize, mpsc},
        time::Duration,
    };

    fn leased_fixture() -> (Application, Rc<Ingress>, ViewLifetime, Vec<Work>, Vec<Arc<AtomicU8>>, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&wakes);
        let transport = Transport::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
            true
        })
        .unwrap();
        let ingress = Rc::clone(&transport.ingress);
        let mut app = Application::new();
        app.transport = Some(transport);
        let view = app.model.open_view().unwrap();
        let mut work = Vec::new();
        let mut markers = Vec::new();
        for _ in 0..WORKER_LIMIT {
            let item = app.model.preview(view).unwrap();
            let (cancellation, _token) = Cancellation::new();
            let terminal = Arc::new(AtomicU8::new(0));
            app.leases.push(Lease {
                ticket: item.ticket,
                cancellation,
                terminal: Arc::clone(&terminal),
            });
            work.push(item);
            markers.push(terminal);
        }
        (app, ingress, view, work, markers, wakes)
    }

    #[test]
    fn regression_envelope_before_terminal_keeps_the_eighth_lease_until_owner_retirement() {
        let (mut app, ingress, view, work, markers, wakes) = leased_fixture();
        let completion = Completion {
            ticket: work[7].ticket,
            result: Ok(model::analyze(&work[7].input)),
        };
        ingress.producer.sender.try_send(completion).unwrap();
        assert_eq!(markers[7].load(Ordering::Acquire), 0);
        let pending = app.admit(ingress.drain());
        assert_eq!(app.model.view(view).unwrap().preview.unwrap().ticket, completion.ticket);
        assert_eq!(app.capacity(1), Err(Refusal::Busy), "receipt alone must not release the eighth transport lease");
        assert_eq!(app.leases.len(), 8);
        let admission = app.model.last_admission;
        let history = app.model.remembered();

        ingress.finish_drain(pending);
        assert_eq!(wakes.load(Ordering::SeqCst), 0, "waiting for terminal publication is not continuing wake demand");
        markers[7].store(Publication::Published as u8, Ordering::Release);
        ingress.producer.notification.notify();
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        let pending = app.admit(ingress.drain());
        ingress.finish_drain(pending);
        assert_eq!(app.capacity(1), Ok(()));
        assert_eq!(app.leases.len(), 7);
        assert_eq!(app.model.last_admission, admission);
        assert_eq!(app.model.remembered(), history, "terminal cleanup must not replay model admission");

        // Terminal publication between empty drain and disarm must also reach ordinary settlement.
        let completion = Completion {
            ticket: work[6].ticket,
            result: Ok(model::analyze(&work[6].input)),
        };
        ingress.producer.sender.try_send(completion).unwrap();
        let pending = app.admit(ingress.drain());
        assert_eq!(app.leases.len(), 7);
        markers[6].store(Publication::Published as u8, Ordering::Release);
        ingress.producer.notification.notify();
        ingress.finish_drain(pending);
        let admission = app.model.last_admission;
        let pending = app.admit(ingress.drain());
        ingress.finish_drain(pending);
        assert_eq!(app.leases.len(), 6);
        assert_eq!(app.model.last_admission, admission);
        let count = wakes.load(Ordering::SeqCst);
        assert!(!app.admit(ingress.drain()));
        ingress.finish_drain(false);
        assert_eq!(wakes.load(Ordering::SeqCst), count);
    }

    #[test]
    fn regression_late_success_retirements_share_the_four_record_budget_without_replay() {
        let (mut app, ingress, _view, work, markers, _wakes) = leased_fixture();
        for item in &work {
            ingress
                .producer
                .sender
                .try_send(Completion {
                    ticket: item.ticket,
                    result: Ok(model::analyze(&item.input)),
                })
                .unwrap();
        }
        assert!(!app.admit(ingress.drain()));
        assert!(!app.admit(ingress.drain()));
        assert_eq!(app.model.outstanding(), 0);
        assert_eq!(app.leases.len(), 8);
        let admission = app.model.last_admission;
        let history = app.model.remembered();

        for marker in &markers {
            marker.store(Publication::Published as u8, Ordering::Release);
        }
        ingress.producer.notification.notify();
        let pending = app.admit(ingress.drain());
        assert_eq!(app.leases.len(), 4);
        assert!(pending);
        ingress.finish_drain(pending);
        let pending = app.admit(ingress.drain());
        assert_eq!(app.leases.len(), 0);
        assert!(!pending);
        ingress.finish_drain(pending);
        assert_eq!(app.model.last_admission, admission);
        assert_eq!(app.model.remembered(), history);
    }

    #[test]
    fn regression_dispatch_after_registration_is_handled_and_keeps_each_terminal_result() {
        use super::super::{JOBS, PREVIEW};
        use halcyon::{
            core::{
                app::{AppContext, ModalStack, Screen, ScreenContext, ScreenStack},
                theme::Theme,
            },
            runtime::actions::{ActionOutcome, ActionRefusal, ActionSubject},
        };

        // Private fault fixture: a one-packet endpoint forces the second actual try_send to refuse.
        // Production still constructs and separately proves its eight-packet/two-thread pool.
        let ingress = Rc::new(Ingress::new(|| true));
        let (sender, receiver) = bounded(1);
        let pool = WorkerPool {
            sender:   Some(sender),
            producer: ingress.producer(),
            threads:  Vec::new(),
        };
        let shared = Rc::new(RefCell::new(Application::new()));
        shared.borrow_mut().transport = Some(Transport {
            ingress: Rc::clone(&ingress),
            pool,
        });
        let view = shared.borrow_mut().model.open_view().unwrap();
        let mut screen = AnalysisScreen::new(Rc::clone(&shared), view, true);
        let mut ui = AppContext::new(Theme::light());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        let mut cx = ScreenContext::new(&mut ui, &mut screens, &mut modals, None);
        let document = shared.borrow().model.document;

        let outcome = screen.execute_action(&mut cx, &JOBS.request(()), &ActionSubject::new(document));
        assert_eq!(outcome, ActionOutcome::Handled, "the owner already registered both independent requests");
        let first = receiver.try_recv().unwrap();
        let first_ticket = first.work.ticket;
        let failed = shared.borrow().model.jobs[1].last.unwrap();
        assert_ne!(first_ticket, failed.ticket);
        assert_eq!(failed.result, Err(AnalysisFailure::WorkQueueFull));
        assert_ne!(failed.result, Err(AnalysisFailure::DeliveryClosed), "a live full queue is not a closed route");
        assert_ne!(failed.result, Err(AnalysisFailure::Canceled));
        assert!(failed.result.is_err());
        assert!(shared.borrow().notice.contains("Busy"));
        first.run();
        screen.settle();
        assert_eq!(shared.borrow().model.jobs[0].last.unwrap().ticket, first_ticket);
        assert!(shared.borrow().model.jobs[0].last.unwrap().result.is_ok());
        assert_eq!(shared.borrow().model.jobs[1].last, Some(failed));
        assert_eq!(shared.borrow().model.outstanding(), 0);
        assert_eq!(shared.borrow().model.remembered(), 2);

        let subject = ActionSubject::new(view);
        assert_eq!(screen.execute_action(&mut cx, &PREVIEW.request(()), &subject), ActionOutcome::Handled);
        assert_eq!(screen.execute_action(&mut cx, &PREVIEW.request(()), &subject), ActionOutcome::Handled);
        receiver.try_recv().unwrap().run();
        screen.settle();
        assert_eq!(shared.borrow().model.outstanding(), 0);
        assert_eq!(shared.borrow().model.remembered(), 4);

        let work = shared.borrow_mut().model.preview(view).unwrap();
        let ticket = work.ticket;
        ingress.close();
        let _ = shared.borrow_mut().launch(work);
        assert_eq!(shared.borrow().model.last_admission, Some((ticket, model::Admission::Failed(AnalysisFailure::DeliveryClosed))));
        let before = shared.borrow().model.remembered();
        assert!(matches!(screen.execute_action(&mut cx, &PREVIEW.request(()), &subject), ActionOutcome::Rejected(ActionRefusal::Disabled(_))));
        assert_eq!(shared.borrow().model.remembered(), before, "pre-registration refusal creates no accepted request");
        assert_eq!(shared.borrow().model.outstanding(), 0);
    }
    fn completion(id: u64) -> Completion {
        Completion {
            ticket: RequestTicket {
                document: DocumentId(1),
                revision: Revision(1),
                request:  RequestId(id),
                owner:    RequestOwner::Preview(ViewLifetime(1)),
            },
            result: Ok(model::analyze("one two\n")),
        }
    }

    fn fill(ingress: &Ingress, token: &CancellationToken) {
        for id in 0..CAPACITY {
            assert_eq!(ingress.producer.publish(completion(id as u64), token, &AtomicU8::new(0)), Publication::Published);
        }
        assert_eq!(ingress.pending(), CAPACITY);
    }

    #[test]
    fn completion_capacity_backpressure_budget_cancellation_and_disconnect_are_real() {
        let ingress = Ingress::new(|| true);
        let (mut cancellation, token) = Cancellation::new();
        fill(&ingress, &token);
        let producer = ingress.producer();
        let (entered, waiting) = mpsc::channel();
        let (done, result) = mpsc::channel();
        let thread = thread::spawn(move || {
            entered.send(()).unwrap();
            done.send(producer.publish(completion(100), &token, &AtomicU8::new(0))).unwrap();
        });
        waiting.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(result.try_recv(), Err(mpsc::TryRecvError::Empty)));
        cancellation.cancel();
        assert_eq!(result.recv_timeout(Duration::from_secs(5)).unwrap(), Publication::Canceled);
        thread.join().unwrap();
        assert_eq!(ingress.pending(), 16);

        assert_eq!(ingress.drain().len(), DRAIN_BUDGET);
        ingress.finish_drain(false);
        assert_eq!(ingress.pending(), 12);
        let (keep_alive, token) = Cancellation::new();
        for id in 100..104 {
            assert_eq!(ingress.producer.publish(completion(id), &token, &AtomicU8::new(0)), Publication::Published);
        }
        let producer = ingress.producer();
        let (started, waiting) = mpsc::channel();
        let (done, result) = mpsc::channel();
        let thread = thread::spawn(move || {
            started.send(()).unwrap();
            done.send(producer.publish(completion(105), &token, &AtomicU8::new(0))).unwrap();
        });
        waiting.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(result.try_recv().is_err());
        ingress.close();
        assert_eq!(result.recv_timeout(Duration::from_secs(5)).unwrap(), Publication::Closed);
        thread.join().unwrap();
        drop(keep_alive);
    }

    #[test]
    fn disarm_recheck_covers_publication_on_both_sides_and_empty_ingress_stays_idle() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&wakes);
        let ingress = Ingress::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
            true
        });
        let (_cancellation, token) = Cancellation::new();
        let terminal = AtomicU8::new(0);
        ingress.producer.publish(completion(1), &token, &terminal);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert_eq!(ingress.drain(), [completion(1)]);

        // The producer sees an armed consumer after its empty observation but before disarm.
        ingress.producer.publish(completion(2), &token, &terminal);
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        ingress.finish_drain(false);
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        assert_eq!(ingress.drain(), [completion(2)]);
        ingress.finish_drain(false);
        for _ in 0..8 {
            assert!(ingress.drain().is_empty());
            ingress.finish_drain(false);
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 2);

        ingress.producer.publish(completion(3), &token, &terminal);
        assert_eq!(wakes.load(Ordering::SeqCst), 3);
        assert_eq!(ingress.drain(), [completion(3)]);
        ingress.finish_drain(false);
        assert_eq!(wakes.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn actual_screen_teardown_does_not_wait_for_the_contending_endpoint_disposer() {
        let shared = Rc::new(RefCell::new(Application::new()));
        let view = shared.borrow_mut().model.open_view().unwrap();
        let transport = Transport::new(|| true).unwrap();
        let notification = Arc::clone(&transport.ingress.producer.notification);
        let handles: Vec<_> = transport.pool.threads.iter().map(|thread| thread.thread().id()).collect();
        assert_eq!(handles.iter().collect::<HashSet<_>>().len(), 2);
        shared.borrow_mut().transport = Some(transport);
        let mut screen = AnalysisScreen::new(Rc::clone(&shared), view, true);
        let (held, locked) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let other = Arc::clone(&notification);

        let disposer = thread::spawn(move || {
            let mut guard = other.stop.lock().unwrap();
            held.send(()).unwrap();
            released.recv_timeout(Duration::from_secs(5)).unwrap();
            guard.take();
        });
        locked.recv_timeout(Duration::from_secs(5)).unwrap();
        screen.dispose();
        assert!(notification.closed.load(Ordering::SeqCst));
        assert!(shared.try_borrow_mut().is_ok());
        assert!(shared.borrow().transport.is_none());
        release.send(()).unwrap();
        disposer.join().unwrap();
    }

    #[test]
    fn failed_wake_retires_route_and_two_persistent_workers_stop_without_ui_join() {
        let ingress = Ingress::new(|| false);
        let mut pool = WorkerPool::new(ingress.producer()).unwrap();
        let (mut model, view) = {
            let mut model = model::Model::new();
            let view = model.open_view().unwrap();
            (model, view)
        };
        let work = model.preview(view).unwrap();
        let _lease = pool.submit(work).unwrap();
        let handles = std::mem::take(&mut pool.threads);
        for handle in handles {
            handle.join().unwrap();
        }
        assert!(ingress.closed());
        assert_eq!(ingress.pending(), 1, "failed notification is not claimed as result application");
        assert!(matches!(pool.submit(model.preview(view).unwrap()), Err(DispatchFailure::Closed)));
    }

    #[test]
    fn fixed_pool_retains_exact_thread_identities_across_many_requests_and_stops_when_idle() {
        let (wake, notified) = mpsc::channel();
        let ingress = Ingress::new(move || wake.send(()).is_ok());
        let mut pool = WorkerPool::new(ingress.producer()).unwrap();
        assert_eq!(pool.sender.as_ref().unwrap().capacity(), Some(8));
        let ids: Vec<_> = pool.threads.iter().map(|thread| thread.thread().id()).collect();
        assert_eq!(ids.iter().collect::<HashSet<_>>().len(), POOL_SIZE);
        let mut model = model::Model::new();
        let view = model.open_view().unwrap();

        for _ in 0..32 {
            let work = model.preview(view).unwrap();
            let _lease = pool.submit(work).unwrap();
            loop {
                notified.recv_timeout(Duration::from_secs(5)).unwrap();
                let completions = ingress.drain();
                let done = !completions.is_empty();
                for completion in completions {
                    assert_eq!(model.admit(completion), model::Admission::Accepted);
                }
                ingress.finish_drain(false);
                if done {
                    break;
                }
            }
            assert_eq!(pool.threads.iter().map(|thread| thread.thread().id()).collect::<Vec<_>>(), ids);
        }

        let handles = std::mem::take(&mut pool.threads);
        drop(pool);
        for handle in handles {
            handle.join().unwrap();
        }
    }

    #[test]
    fn poisoned_endpoint_disposal_still_closes_without_a_panic_or_retry() {
        let ingress = Ingress::new(|| true);
        let notification = Arc::clone(&ingress.producer.notification);
        assert!(
            thread::spawn(move || {
                let _guard = notification.stop.lock().unwrap();
                panic!("intentional endpoint-disposer poison");
            })
            .join()
            .is_err()
        );

        ingress.close();
        assert!(ingress.closed());
        assert!(matches!(ingress.producer.stopped.try_recv(), Err(TryRecvError::Disconnected)));
    }
}
