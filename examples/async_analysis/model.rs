//! UI-owned document and request policy. No widget or worker lives in this model.

use std::{collections::VecDeque, fmt, sync::Arc};

pub const INPUT_LIMIT: usize = 64 * 1024;
pub const WORKER_LIMIT: usize = 8;
const HISTORY_LIMIT: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DocumentId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Revision(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewLifetime(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestOwner {
    Preview(ViewLifetime),
    DocumentJob(JobId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RequestTicket {
    pub document: DocumentId,
    pub revision: Revision,
    pub request:  RequestId,
    pub owner:    RequestOwner,
}

#[derive(Clone)]
pub struct Work {
    pub ticket: RequestTicket,
    pub input:  Arc<str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalysisStats {
    pub bytes: u32,
    pub lines: u32,
    pub words: u32,
}

impl fmt::Display for AnalysisStats {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} bytes · {} lines · {} words", self.bytes, self.lines, self.words)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalysisFailure {
    Canceled,
    WorkQueueFull,
    DeliveryClosed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completion {
    pub ticket: RequestTicket,
    pub result: Result<AnalysisStats, AnalysisFailure>,
}

pub fn analyze(input: &str) -> AnalysisStats {
    // NOTE: Issued snapshots are at most 64 KiB, so every count fits in u32.
    AnalysisStats {
        bytes: input.len() as u32,
        lines: input.lines().count() as u32,
        words: input.split_whitespace().count() as u32,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    InputTooLarge,
    IdentityExhausted,
    RetiredView,
    Busy,
    JobsAlreadyRunning,
    RouteClosed,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputTooLarge => "Source exceeds 64 KiB; input was not truncated or committed",
            Self::IdentityExhausted => "Identity or document revision exhausted",
            Self::RetiredView => "This analysis view has retired",
            Self::Busy => "Busy: wait for an outstanding worker/result to retire (limit 8)",
            Self::JobsAlreadyRunning => "The two document jobs are still running",
            Self::RouteClosed => "Native analysis route is unavailable or closed",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Accepted,
    Superseded,
    StaleRevision,
    Duplicate,
    RetiredOwner,
    WrongDocument,
    WrongOwner,
    WrongRevision,
    UnknownRequest,
    Canceled,
    Failed(AnalysisFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RequestState {
    Pending,
    Superseded,
    Canceled,
}

#[derive(Clone, Copy)]
struct RequestRecord {
    ticket: RequestTicket,
    state:  RequestState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalysisResult {
    pub ticket: RequestTicket,
    pub stats:  AnalysisStats,
}

pub struct View {
    pub lifetime: ViewLifetime,
    pub pending:  Option<RequestTicket>,
    pub preview:  Option<AnalysisResult>,
    pub last:     Option<Admission>,
}

#[derive(Default)]
pub struct JobSlot {
    pub pending: Option<RequestTicket>,
    pub last:    Option<Completion>,
}

pub struct Model {
    pub document:       DocumentId,
    pub revision:       Revision,
    pub source:         Arc<str>,
    pub input_error:    Option<Refusal>,
    pub jobs:           [JobSlot; 2],
    pub last_admission: Option<(RequestTicket, Admission)>,
    views:              Vec<View>,
    active:             Vec<RequestRecord>,
    history:            VecDeque<RequestTicket>,
    next_view:          u64,
    next_request:       u64,
    next_job:           u64,
}

impl Model {
    pub fn new() -> Self {
        Self {
            document:       DocumentId(1),
            revision:       Revision(1),
            source:         Arc::from("Halcyon keeps UI ownership on the UI thread.\nWorkers analyze immutable document snapshots.\n"),
            input_error:    None,
            jobs:           Default::default(),
            last_admission: None,
            views:          Vec::with_capacity(2),
            active:         Vec::with_capacity(WORKER_LIMIT),
            history:        VecDeque::with_capacity(HISTORY_LIMIT),
            next_view:      0,
            next_request:   0,
            next_job:       0,
        }
    }

    pub fn open_view(&mut self) -> Result<ViewLifetime, Refusal> {
        if self.views.len() == 2 {
            return Err(Refusal::Busy);
        }
        let next = self.next_view.checked_add(1).ok_or(Refusal::IdentityExhausted)?;
        let lifetime = ViewLifetime(next);
        self.next_view = next;
        self.views.push(View {
            lifetime,
            pending: None,
            preview: None,
            last: None,
        });
        Ok(lifetime)
    }

    pub fn view(&self, lifetime: ViewLifetime) -> Option<&View> {
        self.views.iter().find(|view| view.lifetime == lifetime)
    }

    pub fn retire_view(&mut self, lifetime: ViewLifetime) {
        self.views.retain(|view| view.lifetime != lifetime);
    }

    fn reject_source(&mut self, reason: Refusal) -> Refusal {
        self.input_error = Some(reason);
        for view in &mut self.views {
            view.preview = None;
        }

        // A queued reply can arrive after the editor returns to the same bytes.
        for record in &mut self.active {
            if matches!(record.ticket.owner, RequestOwner::Preview(_)) && record.state == RequestState::Pending {
                record.state = RequestState::Canceled;
            }
        }

        reason
    }

    pub fn edit_source(&mut self, source: String) -> Result<bool, Refusal> {
        if source.len() > INPUT_LIMIT {
            return Err(self.reject_source(Refusal::InputTooLarge));
        }

        if source == self.source.as_ref() {
            self.input_error = None;
            return Ok(false);
        }

        let Some(next) = self.revision.0.checked_add(1) else {
            return Err(self.reject_source(Refusal::IdentityExhausted));
        };
        self.source = Arc::from(source);
        self.revision = Revision(next);
        self.input_error = None;
        for view in &mut self.views {
            view.preview = None;
        }
        Ok(true)
    }

    fn admit_request(&self, count: usize) -> Result<(), Refusal> {
        if let Some(error) = self.input_error {
            return Err(error);
        }
        if self.active.len() + count > WORKER_LIMIT {
            return Err(Refusal::Busy);
        }
        Ok(())
    }

    fn work(&self, request: u64, owner: RequestOwner) -> Work {
        Work {
            ticket: RequestTicket {
                document: self.document,
                revision: self.revision,
                request: RequestId(request),
                owner,
            },
            input:  Arc::clone(&self.source),
        }
    }

    pub fn preview(&mut self, lifetime: ViewLifetime) -> Result<Work, Refusal> {
        let index = self.views.iter().position(|view| view.lifetime == lifetime).ok_or(Refusal::RetiredView)?;
        self.preview_available(lifetime)?;
        let next = self.next_request.checked_add(1).ok_or(Refusal::IdentityExhausted)?;
        let work = self.work(next, RequestOwner::Preview(lifetime));

        if let Some(previous) = self.views[index].pending
            && let Some(record) = self.active.iter_mut().find(|record| record.ticket == previous)
        {
            record.state = RequestState::Superseded;
        }
        self.next_request = next;
        self.views[index].pending = Some(work.ticket);
        self.views[index].last = None;
        self.active.push(RequestRecord {
            ticket: work.ticket,
            state:  RequestState::Pending,
        });
        Ok(work)
    }

    pub fn cancel_preview(&mut self, lifetime: ViewLifetime) -> bool {
        let Some(ticket) = self.view(lifetime).and_then(|view| view.pending) else {
            return false;
        };
        if let Some(record) = self.active.iter_mut().find(|record| record.ticket == ticket) {
            record.state = RequestState::Canceled;
            return true;
        }
        false
    }

    pub fn start_jobs(&mut self) -> Result<[Work; 2], Refusal> {
        self.jobs_available()?;
        let last_request = self.next_request.checked_add(2).ok_or(Refusal::IdentityExhausted)?;
        let last_job = self.next_job.checked_add(2).ok_or(Refusal::IdentityExhausted)?;
        let work = [
            self.work(last_request - 1, RequestOwner::DocumentJob(JobId(last_job - 1))),
            self.work(last_request, RequestOwner::DocumentJob(JobId(last_job))),
        ];

        self.next_request = last_request;
        self.next_job = last_job;
        for (slot, work) in self.jobs.iter_mut().zip(&work) {
            slot.pending = Some(work.ticket);
            self.active.push(RequestRecord {
                ticket: work.ticket,
                state:  RequestState::Pending,
            });
        }
        Ok(work)
    }

    fn validate_ticket(expected: RequestTicket, actual: RequestTicket) -> Option<Admission> {
        if actual.document != expected.document {
            Some(Admission::WrongDocument)
        } else if actual.owner != expected.owner {
            Some(Admission::WrongOwner)
        } else if actual.revision != expected.revision {
            Some(Admission::WrongRevision)
        } else {
            None
        }
    }

    fn disposition(&self, record: &RequestRecord) -> Option<Admission> {
        if let RequestOwner::Preview(view) = record.ticket.owner {
            if self.view(view).is_none() {
                return Some(Admission::RetiredOwner);
            }
            if record.state == RequestState::Superseded {
                return Some(Admission::Superseded);
            }
            if record.state == RequestState::Canceled {
                return Some(Admission::Canceled);
            }
            if record.ticket.revision != self.revision {
                return Some(Admission::StaleRevision);
            }
        }
        None
    }

    pub fn should_cancel(&self, ticket: RequestTicket) -> bool {
        self.active
            .iter()
            .find(|record| record.ticket == ticket)
            .is_none_or(|record| self.disposition(record).is_some())
    }

    pub fn admit(&mut self, completion: Completion) -> Admission {
        let ticket = completion.ticket;
        let Some(index) = self.active.iter().position(|record| record.ticket.request == ticket.request) else {
            let outcome = self
                .history
                .iter()
                .find(|old| old.request == ticket.request)
                .map_or(Admission::UnknownRequest, |old| Self::validate_ticket(*old, ticket).unwrap_or(Admission::Duplicate));
            self.last_admission = Some((ticket, outcome));
            return outcome;
        };
        let record = self.active[index];
        if let Some(error) = Self::validate_ticket(record.ticket, ticket) {
            self.last_admission = Some((ticket, error));
            return error;
        }
        let outcome = self.disposition(&record).unwrap_or(match completion.result {
            Ok(_) => Admission::Accepted,
            Err(AnalysisFailure::Canceled) => Admission::Canceled,
            Err(failure) => Admission::Failed(failure),
        });

        match ticket.owner {
            RequestOwner::Preview(lifetime) => {
                if let Some(view) = self.views.iter_mut().find(|view| view.lifetime == lifetime)
                    && view.pending == Some(ticket)
                {
                    view.pending = None;
                    view.last = Some(outcome);
                    if outcome == Admission::Accepted
                        && let Ok(stats) = completion.result
                    {
                        view.preview = Some(AnalysisResult { ticket, stats });
                    }
                }
            }
            RequestOwner::DocumentJob(_) => {
                if let Some(slot) = self.jobs.iter_mut().find(|slot| slot.pending == Some(ticket)) {
                    slot.pending = None;
                    slot.last = Some(completion);
                }
            }
        }

        self.active.remove(index);
        if self.history.len() == HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.history.push_back(ticket);
        self.last_admission = Some((ticket, outcome));
        outcome
    }

    pub fn outstanding(&self) -> usize {
        self.active.len()
    }

    pub fn is_outstanding(&self, ticket: RequestTicket) -> bool {
        self.active.iter().any(|record| record.ticket == ticket)
    }

    pub fn preview_available(&self, lifetime: ViewLifetime) -> Result<(), Refusal> {
        self.view(lifetime).ok_or(Refusal::RetiredView)?;
        self.admit_request(1)?;
        self.next_request.checked_add(1).ok_or(Refusal::IdentityExhausted)?;
        Ok(())
    }

    pub fn jobs_available(&self) -> Result<(), Refusal> {
        self.admit_request(2)?;
        if self.jobs.iter().any(|slot| slot.pending.is_some()) {
            return Err(Refusal::JobsAlreadyRunning);
        }
        self.next_request.checked_add(2).ok_or(Refusal::IdentityExhausted)?;
        self.next_job.checked_add(2).ok_or(Refusal::IdentityExhausted)?;
        Ok(())
    }

    pub fn live_views(&self) -> usize {
        self.views.len()
    }

    pub fn remembered(&self) -> usize {
        self.history.len()
    }
}

#[cfg(test)]
mod identity_tests {
    use super::*;

    #[test]
    fn exhausted_identity_and_revision_counters_refuse_without_partial_admission() {
        let mut model = Model::new();
        model.next_view = u64::MAX;
        assert_eq!(model.open_view(), Err(Refusal::IdentityExhausted));
        assert_eq!(model.live_views(), 0);
        model.next_view = 0;
        let view = model.open_view().unwrap();

        model.next_request = u64::MAX;
        assert!(matches!(model.preview(view), Err(Refusal::IdentityExhausted)));
        assert_eq!(model.outstanding(), 0);
        assert!(model.view(view).unwrap().pending.is_none());
        model.next_request = u64::MAX - 1;
        assert!(matches!(model.start_jobs(), Err(Refusal::IdentityExhausted)));
        assert!(model.jobs.iter().all(|slot| slot.pending.is_none()));

        model.next_request = 0;
        model.next_job = u64::MAX - 1;
        assert!(matches!(model.start_jobs(), Err(Refusal::IdentityExhausted)));
        assert_eq!(model.outstanding(), 0);

        let source = Arc::clone(&model.source);
        model.revision = Revision(u64::MAX);
        let success = |work: &Work| Completion {
            ticket: work.ticket,
            result: Ok(analyze(&work.input)),
        };
        let visible = model.preview(view).unwrap();
        assert_eq!(model.admit(success(&visible)), Admission::Accepted);
        let pending = model.preview(view).unwrap();
        assert_eq!(model.view(view).unwrap().preview.unwrap().ticket, visible.ticket);

        assert_eq!(model.edit_source("different".into()), Err(Refusal::IdentityExhausted));
        assert_eq!(model.source, source);
        assert_eq!(model.revision, Revision(u64::MAX));
        assert!(model.view(view).unwrap().preview.is_none());
        assert_eq!(model.view(view).unwrap().pending, Some(pending.ticket));
        assert!(model.should_cancel(pending.ticket));
        assert!(matches!(model.preview(view), Err(Refusal::IdentityExhausted)));

        assert_eq!(model.edit_source(source.to_string()), Ok(false));
        assert_eq!(model.input_error, None);
        assert_eq!(model.revision, Revision(u64::MAX));
        assert!(Arc::ptr_eq(&model.source, &source));
        assert!(model.should_cancel(pending.ticket));

        assert_eq!(model.admit(success(&pending)), Admission::Canceled);
        assert!(model.view(view).unwrap().preview.is_none());
        assert!(model.view(view).unwrap().pending.is_none());
        assert_eq!(model.outstanding(), 0);
    }
}
