use halcyon_composition_components::{AnalysisStats, DocumentId, Documents, SessionId, Snapshot, TEXT_LIMIT};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

pub(crate) const REQUEST_LIMIT: usize = 8;
pub(crate) const HISTORY_LIMIT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    Preview(SessionId),
    Document(DocumentId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ticket {
    pub serial:   u64,
    pub owner:    Owner,
    pub document: DocumentId,
    pub revision: u64,
}

#[derive(Clone)]
pub(crate) struct Work {
    pub ticket: Ticket,
    pub input:  Arc<str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    Cancelled,
    DispatchBusy,
    RouteClosed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Completion {
    pub ticket: Ticket,
    pub result: Result<AnalysisStats, Failure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Admission {
    Accepted,
    Failed(Failure),
    Superseded,
    Retired,
    StaleRevision,
    Duplicate,
    WrongDocument,
    WrongOwner,
    WrongRevision,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Busy,
    Retired,
    Exhausted,
    RouteClosed,
    InvalidInput,
}

#[derive(Clone, Copy)]
struct Pending {
    ticket:  Ticket,
    refusal: Option<Admission>,
}

#[derive(Default)]
struct Preview {
    pending: Option<u64>,
    last:    Option<Completion>,
}

pub(crate) struct Ledger {
    serial:   u64,
    views:    BTreeMap<SessionId, (DocumentId, Preview)>,
    pending:  Vec<Pending>,
    history:  VecDeque<(Ticket, Admission)>,
    pub jobs: [Option<Completion>; 2],
}

impl Ledger {
    pub fn new() -> Self {
        Self {
            serial:  0,
            views:   BTreeMap::new(),
            pending: Vec::with_capacity(REQUEST_LIMIT),
            history: VecDeque::with_capacity(HISTORY_LIMIT),
            jobs:    [None, None],
        }
    }

    pub fn attach(&mut self, view: SessionId, document: DocumentId) {
        self.views.insert(view, (document, Preview::default()));
    }

    pub fn retire(&mut self, view: SessionId) {
        self.views.remove(&view);
        for request in &mut self.pending {
            if request.ticket.owner == Owner::Preview(view) {
                request.refusal = Some(Admission::Retired);
            }
        }
    }

    fn register(&mut self, owner: Owner, snapshot: Snapshot) -> Result<Work, Refusal> {
        if self.pending.len() >= REQUEST_LIMIT {
            return Err(Refusal::Busy);
        }
        if snapshot.text.len() > TEXT_LIMIT {
            return Err(Refusal::InvalidInput);
        }
        let serial = self.serial.checked_add(1).ok_or(Refusal::Exhausted)?;
        let ticket = Ticket {
            serial,
            owner,
            document: snapshot.document,
            revision: snapshot.revision,
        };
        self.serial = serial;
        self.pending.push(Pending { ticket, refusal: None });
        Ok(Work { ticket, input: snapshot.text })
    }

    pub fn preview(&mut self, view: SessionId, snapshot: Snapshot) -> Result<Work, Refusal> {
        if self.views.get(&view).is_none_or(|(document, _)| *document != snapshot.document) {
            return Err(Refusal::Retired);
        }
        let work = self.register(Owner::Preview(view), snapshot)?;
        for old in &mut self.pending {
            if old.ticket.owner == Owner::Preview(view) && old.ticket != work.ticket && old.refusal.is_none() {
                old.refusal = Some(Admission::Superseded);
            }
        }
        self.views.get_mut(&view).expect("registered view").1.pending = Some(work.ticket.serial);
        Ok(work)
    }

    pub fn job_available(&self, document: DocumentId) -> bool {
        !self.pending.iter().any(|request| request.ticket.owner == Owner::Document(document))
    }

    pub fn job(&mut self, snapshot: Snapshot) -> Result<Work, Refusal> {
        if !self.job_available(snapshot.document) {
            return Err(Refusal::Busy);
        }
        self.register(Owner::Document(snapshot.document), snapshot)
    }

    pub fn outstanding(&self) -> usize {
        self.pending.len()
    }
    pub fn remembered(&self) -> usize {
        self.history.len()
    }
    pub fn is_pending(&self, ticket: Ticket) -> bool {
        self.pending.iter().any(|p| p.ticket == ticket)
    }
    pub fn should_cancel(&self, ticket: Ticket) -> bool {
        self.pending.iter().find(|p| p.ticket == ticket).is_none_or(|p| p.refusal.is_some())
    }

    pub fn admit(&mut self, completion: Completion, documents: &Documents) -> Admission {
        let ticket = completion.ticket;
        let Some(index) = self.pending.iter().position(|p| p.ticket.serial == ticket.serial) else {
            return if self.history.iter().any(|(old, _)| *old == ticket) {
                Admission::Duplicate
            } else {
                Admission::Unknown
            };
        };
        let actual = self.pending[index];
        if actual.ticket.document != ticket.document {
            return Admission::WrongDocument;
        }
        if actual.ticket.owner != ticket.owner {
            return Admission::WrongOwner;
        }
        if actual.ticket.revision != ticket.revision {
            return Admission::WrongRevision;
        }

        let admission = if let Some(reason) = actual.refusal {
            reason
        } else if let Owner::Preview(view) = ticket.owner {
            if !self.views.contains_key(&view) || !documents.current(view) {
                Admission::Retired
            } else if documents.snapshot(ticket.document).revision != ticket.revision {
                Admission::StaleRevision
            } else if self.views[&view].1.pending != Some(ticket.serial) {
                Admission::Superseded
            } else {
                completion.result.map_or_else(Admission::Failed, |_| Admission::Accepted)
            }
        } else {
            completion.result.map_or_else(Admission::Failed, |_| Admission::Accepted)
        };

        self.pending.remove(index);
        if matches!(admission, Admission::Accepted | Admission::Failed(_)) {
            match ticket.owner {
                Owner::Preview(view) => {
                    let preview = &mut self.views.get_mut(&view).expect("admitted live view").1;
                    preview.last = Some(completion);
                    preview.pending = None;
                }
                Owner::Document(document) => self.jobs[document as usize] = Some(completion),
            }
        } else if let Owner::Preview(view) = ticket.owner
            && let Some((_, preview)) = self.views.get_mut(&view)
            && preview.pending == Some(ticket.serial)
        {
            preview.pending = None;
        }
        if self.history.len() == HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back((ticket, admission));
        admission
    }

    pub fn describe(&self, view: SessionId, document: DocumentId) -> String {
        let describe = |completion: Completion| match completion.result {
            Ok(stats) => {
                format!("#{} @r{}: {} B / {} lines / {} words", completion.ticket.serial, completion.ticket.revision, stats.bytes, stats.lines, stats.words)
            }
            Err(error) => format!("#{} @r{}: {error:?}", completion.ticket.serial, completion.ticket.revision),
        };
        let preview = self
            .views
            .get(&view)
            .map(|(_, p)| {
                if let Some(id) = p.pending {
                    format!("pending #{id}")
                } else {
                    p.last.map_or_else(|| "none".into(), describe)
                }
            })
            .unwrap_or_else(|| "retired".into());
        let job = self.jobs[document as usize].map_or_else(|| "none".into(), describe);
        format!("Preview {preview} · Document job {job}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halcyon_composition_components::{DocumentPort, DraftKey};

    #[test]
    fn malformed_ticket_fields_duplicate_and_exhaustion_never_mutate_an_unrelated_owner() {
        let documents = Documents::new();
        let a = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap().id;
        let b = documents.open(DraftKey::new(1).unwrap(), DocumentId::B).unwrap().id;
        let mut ledger = Ledger::new();
        ledger.attach(a, DocumentId::A);
        ledger.attach(b, DocumentId::B);
        let work = ledger.preview(a, documents.snapshot(DocumentId::A)).unwrap();
        let completion = Completion {
            ticket: work.ticket,
            result: Ok(AnalysisStats::analyze(&work.input)),
        };
        for (ticket, expected) in [
            (
                Ticket {
                    document: DocumentId::B,
                    ..work.ticket
                },
                Admission::WrongDocument,
            ),
            (
                Ticket {
                    owner: Owner::Preview(b),
                    ..work.ticket
                },
                Admission::WrongOwner,
            ),
            (Ticket { revision: 99, ..work.ticket }, Admission::WrongRevision),
            (Ticket { serial: 999, ..work.ticket }, Admission::Unknown),
        ] {
            assert_eq!(ledger.admit(Completion { ticket, ..completion }, &documents), expected);
            assert_eq!(ledger.outstanding(), 1);
        }
        ledger.retire(a);
        documents.retire(a);
        assert_eq!(ledger.admit(completion, &documents), Admission::Retired);
        assert_eq!(ledger.admit(completion, &documents), Admission::Duplicate);
        ledger.serial = u64::MAX;
        assert_eq!(ledger.preview(b, documents.snapshot(DocumentId::B)).err(), Some(Refusal::Exhausted));
        assert_eq!(ledger.outstanding(), 0);
    }
}
