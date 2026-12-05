//! Private fixed analysis transport. Only workers may wait; UI calls use try_lock.

use crate::model::{Completion, Failure, Ticket, Work};
use halcyon_composition_components::AnalysisStats;
use std::{
    collections::VecDeque,
    io,
    sync::{
        Arc, Mutex, OnceLock, TryLockError,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
    thread::{self, JoinHandle, Thread},
};

pub(crate) const WORK_CAPACITY: usize = 8;
pub(crate) const RESULT_CAPACITY: usize = 16;
pub(crate) const DRAIN_BUDGET: usize = 4;

struct Queues {
    work:    VecDeque<Packet>,
    results: VecDeque<Completion>,
}
struct Shared {
    queues:   Mutex<Queues>,
    closed:   AtomicBool,
    notified: AtomicBool,
    results:  AtomicUsize,
    workers:  OnceLock<[Thread; 2]>,
    active:   AtomicUsize,
    started:  AtomicBool,
    wake:     Box<dyn Fn() -> bool + Send + Sync>,
}

impl Shared {
    fn unpark(&self) {
        if let Some(workers) = self.workers.get() {
            for worker in workers {
                worker.unpark();
            }
        }
    }
    fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.unpark();
    }
    fn notify(&self) {
        if !self.notified.swap(true, Ordering::AcqRel) && !(self.wake)() {
            self.close();
        }
    }

    fn publish_envelope(&self, completion: Completion) -> Result<bool, ()> {
        let mut queues = match self.queues.lock() {
            Ok(queues) => queues,
            Err(_) => {
                self.close();
                return Err(());
            }
        };
        if queues.results.len() == RESULT_CAPACITY {
            return Ok(false);
        }
        queues.results.push_back(completion);
        self.results.fetch_add(1, Ordering::Release);
        Ok(true)
    }
}

struct Packet {
    work:      Work,
    cancelled: Arc<AtomicBool>,
    terminal:  Arc<AtomicU8>,
}

pub(crate) struct Lease {
    pub ticket: Ticket,
    cancelled:  Arc<AtomicBool>,
    terminal:   Arc<AtomicU8>,
    route:      Arc<Shared>,
}

impl Lease {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.route.unpark();
    }
    pub fn terminal_ready(&self) -> bool {
        self.terminal.load(Ordering::Acquire) != 0
    }
    pub fn failure(&self) -> Option<Failure> {
        match self.terminal.load(Ordering::Acquire) {
            2 => Some(Failure::Cancelled),
            3 => Some(Failure::RouteClosed),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DispatchError {
    Busy,
    Closed,
}

pub(crate) struct Transport {
    shared:  Arc<Shared>,
    threads: [Option<JoinHandle<()>>; 2],
}

impl Transport {
    pub fn new(wake: impl Fn() -> bool + Send + Sync + 'static) -> io::Result<Self> {
        let route = Self::prepare(wake)?;
        route.start();
        Ok(route)
    }

    pub(crate) fn prepare(wake: impl Fn() -> bool + Send + Sync + 'static) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            queues:   Mutex::new(Queues {
                work:    VecDeque::with_capacity(WORK_CAPACITY),
                results: VecDeque::with_capacity(RESULT_CAPACITY),
            }),
            closed:   AtomicBool::new(false),
            notified: AtomicBool::new(false),
            results:  AtomicUsize::new(0),
            workers:  OnceLock::new(),
            active:   AtomicUsize::new(0),
            started:  AtomicBool::new(false),
            wake:     Box::new(wake),
        });
        let first = thread::Builder::new().name("composition-analysis-1".into()).spawn({
            let shared = Arc::clone(&shared);
            move || worker(shared)
        })?;
        let second = match thread::Builder::new().name("composition-analysis-2".into()).spawn({
            let shared = Arc::clone(&shared);
            move || worker(shared)
        }) {
            Ok(thread) => thread,
            Err(error) => {
                shared.close();
                first.thread().unpark();
                return Err(error);
            }
        };
        // NOTE: This fresh fixed pool publishes its two thread handles once.
        shared
            .workers
            .set([first.thread().clone(), second.thread().clone()])
            .expect("fresh pool thread publication");
        Ok(Self {
            shared,
            threads: [Some(first), Some(second)],
        })
    }

    pub(crate) fn start(&self) {
        self.shared.started.store(true, Ordering::Release);
        self.shared.unpark();
    }

    pub fn closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
    }
    pub fn pending(&self) -> usize {
        self.shared.results.load(Ordering::Acquire)
    }
    pub fn active_workers(&self) -> usize {
        self.shared.active.load(Ordering::Acquire)
    }
    pub fn thread_count(&self) -> usize {
        self.threads.iter().filter(|thread| thread.is_some()).count()
    }

    pub fn submit(&self, work: Work) -> Result<Lease, DispatchError> {
        if self.closed() {
            return Err(DispatchError::Closed);
        }
        let mut queues = match self.shared.queues.try_lock() {
            Ok(queues) => queues,
            Err(TryLockError::WouldBlock) => return Err(DispatchError::Busy),
            Err(TryLockError::Poisoned(_)) => {
                self.shared.close();
                return Err(DispatchError::Closed);
            }
        };
        if self.closed() {
            return Err(DispatchError::Closed);
        }
        if queues.work.len() >= WORK_CAPACITY {
            return Err(DispatchError::Busy);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let terminal = Arc::new(AtomicU8::new(0));
        let ticket = work.ticket;
        queues.work.push_back(Packet {
            work,
            cancelled: Arc::clone(&cancelled),
            terminal: Arc::clone(&terminal),
        });
        drop(queues);
        self.shared.unpark();
        Ok(Lease {
            ticket,
            cancelled,
            terminal,
            route: Arc::clone(&self.shared),
        })
    }

    pub fn drain(&self) -> Vec<Completion> {
        let mut queues = match self.shared.queues.try_lock() {
            Ok(queues) => queues,
            Err(TryLockError::WouldBlock) => return Vec::new(),
            Err(TryLockError::Poisoned(_)) => {
                self.shared.close();
                return Vec::new();
            }
        };
        let count = queues.results.len().min(DRAIN_BUDGET);
        let items = queues.results.drain(..count).collect();
        self.shared.results.fetch_sub(count, Ordering::AcqRel);
        drop(queues);
        self.shared.unpark();
        items
    }

    pub fn finish_drain(&self, terminal_work: impl FnOnce() -> bool) {
        // WARNING: Recheck after disarming; publication may race the prior drain.
        self.shared.notified.store(false, Ordering::Release);
        if self.pending() > 0 || terminal_work() {
            self.shared.notify();
        }
    }

    pub fn close(&self) {
        self.shared.close();
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.close();
    }
}

fn worker(shared: Arc<Shared>) {
    shared.active.fetch_add(1, Ordering::AcqRel);
    // Both thread handles are published before work can enter the running pool.
    while !shared.started.load(Ordering::Acquire) && !shared.closed.load(Ordering::Acquire) {
        thread::park();
    }
    loop {
        let packet = match shared.queues.lock() {
            Ok(mut queues) => queues.work.pop_front(),
            Err(poisoned) => {
                shared.close();
                for packet in poisoned.into_inner().work.drain(..) {
                    packet.terminal.store(3, Ordering::Release);
                }
                shared.notify();
                None
            }
        };
        let Some(packet) = packet else {
            if shared.closed.load(Ordering::Acquire) {
                break;
            }
            thread::park();
            continue;
        };
        if shared.closed.load(Ordering::Acquire) {
            packet.terminal.store(3, Ordering::Release);
            shared.notify();
            continue;
        }
        let completion = Completion {
            ticket: packet.work.ticket,
            result: Ok(AnalysisStats::analyze(&packet.work.input)),
        };
        loop {
            if shared.closed.load(Ordering::Acquire) {
                packet.terminal.store(3, Ordering::Release);
                break;
            }
            if packet.cancelled.load(Ordering::Acquire) {
                packet.terminal.store(2, Ordering::Release);
                break;
            }
            match shared.publish_envelope(completion) {
                Ok(true) => {
                    // NOTE: Receipt and transport termination are distinct lease gates.
                    packet.terminal.store(1, Ordering::Release);
                    break;
                }
                Err(()) => {
                    packet.terminal.store(3, Ordering::Release);
                    break;
                }
                Ok(false) => (),
            }
            // unpark retains a permit, including cancellation/closure before park.
            thread::park();
        }
        shared.notify();
    }
    shared.active.fetch_sub(1, Ordering::AcqRel);
}

#[cfg(test)]
pub(crate) mod tests;
