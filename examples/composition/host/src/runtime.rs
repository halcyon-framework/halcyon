//! One application-owned document/job transport, shared explicitly by retained Screens.

use super::{Kind, Role};
use crate::{
    model::{self, Completion, Failure, Ledger, Refusal, Work},
    transport::{DRAIN_BUDGET, DispatchError, Lease, Transport},
};
use halcyon_composition_components::{DocumentId, DocumentPort, Documents, SessionId};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub(super) struct Runtime {
    pub documents: Documents,
    pub ledger:    RefCell<Ledger>,
    pub transport: RefCell<Option<Rc<Transport>>>,
    pub leases:    RefCell<Vec<Lease>>,
    selections:    RefCell<[Option<Vec<(u8, Kind)>>; 3]>,
    changed:       Cell<[bool; 3]>,
}

impl Runtime {
    pub fn new() -> Self {
        Self {
            documents:  Documents::new(),
            ledger:     RefCell::new(Ledger::new()),
            transport:  RefCell::new(None),
            leases:     RefCell::new(Vec::with_capacity(model::REQUEST_LIMIT)),
            selections: RefCell::new([None, None, None]),
            changed:    Cell::new([true; 3]),
        }
    }

    pub fn changed(&self) {
        self.changed.set([true; 3]);
    }

    pub fn take_change(&self, role: Role) -> bool {
        let mut changed = self.changed.get();
        let result = std::mem::replace(&mut changed[role as usize], false);
        self.changed.set(changed);
        result
    }

    pub fn selection(&self, role: Role) -> Vec<(u8, Kind)> {
        self.selections.borrow()[role as usize].clone().unwrap_or_else(|| role.initial())
    }

    pub fn save_selection(&self, role: Role, selection: Vec<(u8, Kind)>) {
        self.selections.borrow_mut()[role as usize] = Some(selection);
    }

    pub fn route(&self) -> Option<Rc<Transport>> {
        self.transport.borrow().clone()
    }

    pub fn ensure_transport(&self, wake: Option<halcyon::core::app::UiWakeHandle>) -> Option<String> {
        if self.transport.borrow().is_some() {
            return None;
        }
        let Some(wake) = wake else {
            return Some("Native wake unavailable; async commands are refused".into());
        };
        // NOTE: Neither a model nor a UI borrow spans worker creation or wake.
        match Transport::new(move || wake.wake().is_ok()) {
            Ok(route) => {
                *self.transport.borrow_mut() = Some(Rc::new(route));
                self.changed();
                None
            }
            Err(error) => Some(format!("Worker startup refused: {error}")),
        }
    }

    pub fn attach(&self, view: SessionId, document: DocumentId) {
        self.ledger.borrow_mut().attach(view, document);
        self.changed();
    }

    pub fn retire(&self, view: SessionId) {
        self.ledger.borrow_mut().retire(view);
        self.documents.retire(view);
        self.sync_cancellation();
        self.changed();
    }

    pub fn capacity(&self) -> Result<(), Refusal> {
        let route = self.route();
        if route.as_ref().is_none_or(|route| route.closed()) {
            return Err(Refusal::RouteClosed);
        }
        if self.leases.borrow().len() >= model::REQUEST_LIMIT {
            return Err(Refusal::Busy);
        }
        Ok(())
    }

    pub fn launch(&self, work: Work) -> Option<String> {
        let ticket = work.ticket;
        let route = self.route();
        let dispatched = route.ok_or(DispatchError::Closed).and_then(|route| route.submit(work));
        let notice = match dispatched {
            Ok(lease) => {
                self.leases.borrow_mut().push(lease);
                None
            }
            Err(error) => {
                let failure = match error {
                    DispatchError::Busy => Failure::DispatchBusy,
                    DispatchError::Closed => Failure::RouteClosed,
                };
                self.ledger.borrow_mut().admit(Completion { ticket, result: Err(failure) }, &self.documents);
                Some(format!("Request {} accepted; dispatch failed: {failure:?}", ticket.serial))
            }
        };
        self.changed();
        notice
    }

    pub fn preview(&self, view: SessionId, document: DocumentId) -> Result<Option<String>, Refusal> {
        self.capacity()?;
        let work = self.ledger.borrow_mut().preview(view, self.documents.snapshot(document))?;
        self.sync_cancellation();
        Ok(self.launch(work))
    }

    pub fn job(&self, document: DocumentId) -> Result<Option<String>, Refusal> {
        self.capacity()?;
        let work = self.ledger.borrow_mut().job(self.documents.snapshot(document))?;
        Ok(self.launch(work))
    }

    pub fn sync_cancellation(&self) {
        let leases = std::mem::take(&mut *self.leases.borrow_mut());
        for lease in &leases {
            let cancel = self.ledger.borrow().should_cancel(lease.ticket);
            if cancel {
                lease.cancel();
            }
        }
        *self.leases.borrow_mut() = leases;
    }

    pub fn settle(&self) -> Option<String> {
        let route = self.route()?;
        let completions = route.drain();
        let mut changed = !completions.is_empty();
        let mut budget = DRAIN_BUDGET - completions.len();
        let mut leases = std::mem::take(&mut *self.leases.borrow_mut());
        let mut notice = None;
        for completion in completions {
            let admission = self.ledger.borrow_mut().admit(completion, &self.documents);
            notice = Some(format!("Request {}: {admission:?}", completion.ticket.serial));
            if let Some(index) = leases
                .iter()
                .position(|lease| lease.ticket == completion.ticket && lease.terminal_ready() && !self.ledger.borrow().is_pending(lease.ticket))
            {
                leases.remove(index);
            }
        }
        let mut index = 0;
        while index < leases.len() && budget > 0 {
            let lease = &leases[index];
            let pending = self.ledger.borrow().is_pending(lease.ticket);
            if lease.terminal_ready() && !pending {
                leases.remove(index);
                budget -= 1;
                changed = true;
            } else if let Some(failure) = lease.failure() {
                let completion = Completion {
                    ticket: lease.ticket,
                    result: Err(failure),
                };
                let admission = self.ledger.borrow_mut().admit(completion, &self.documents);
                notice = Some(format!("Request {}: {admission:?}", lease.ticket.serial));
                leases.remove(index);
                budget -= 1;
                changed = true;
            } else {
                index += 1;
            }
        }
        *self.leases.borrow_mut() = leases;
        if changed {
            self.changed();
        }
        route.finish_drain(|| {
            self.leases
                .borrow()
                .iter()
                .any(|lease| lease.failure().is_some() || (lease.terminal_ready() && !self.ledger.borrow().is_pending(lease.ticket)))
        });
        notice
    }

    pub fn metrics(&self, local: usize, capacity: usize, current: usize) -> String {
        let route = self.route();
        let outstanding = self.ledger.borrow().outstanding();
        let remembered = self.ledger.borrow().remembered();
        let leases = self.leases.borrow().len();
        format!(
            "Views {local}/{capacity} · global {}/7 · current {current} · requests {outstanding} · leases {leases}/8 · results {}/16 · history {remembered}/16 · workers {}/{}",
            self.documents.registrations(),
            route.as_ref().map_or(0, |route| route.pending()),
            route.as_ref().map_or(0, |route| route.active_workers()),
            route.as_ref().map_or(0, |route| route.thread_count()),
        )
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let route = self.transport.get_mut().take();
        let leases = std::mem::take(self.leases.get_mut());
        for lease in leases {
            lease.cancel();
        }
        if let Some(route) = route {
            route.close();
        }
    }
}

#[cfg(test)]
mod tests;
