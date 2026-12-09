//! Explicit in-memory document/draft owner, independent of mounted widgets.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fmt,
    rc::Rc,
    sync::Arc,
};

pub const TEXT_LIMIT: usize = 16 * 1024;
pub const VIEW_LIMIT: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocumentId {
    A,
    B,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextSchema {
    Editable,
    Published,
}

impl DocumentId {
    pub fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }
}

/// A durable draft location, distinct from every incarnation's session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DraftKey(u8);

impl DraftKey {
    pub fn new(slot: u8) -> Result<Self, DocumentError> {
        if usize::from(slot) < VIEW_LIMIT { Ok(Self(slot)) } else { Err(DocumentError::Capacity) }
    }

    pub fn slot(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(u64);

impl SessionId {
    pub fn serial(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub document: DocumentId,
    pub revision: u64,
    pub text:     Arc<str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub base_revision: u64,
    pub text:          String,
}

#[derive(Clone, Debug)]
pub struct EditorSession {
    pub id:       SessionId,
    pub document: DocumentId,
    pub key:      DraftKey,
    pub snapshot: Snapshot,
    pub draft:    Draft,
}

#[derive(Clone, Debug)]
pub struct DraftOutput {
    pub session:  SessionId,
    pub document: DocumentId,
    pub key:      DraftKey,
    pub text:     String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentError {
    Unavailable,
    Capacity,
    Exhausted,
    Retired,
    WrongSubject,
    SchemaReadOnly,
    TooLarge,
    Conflict { expected: u64, current: u64 },
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for DocumentError {}

/// Construction service. Its calls return owned values and retain no UI borrow.
pub trait DocumentPort {
    fn open(&self, key: DraftKey, document: DocumentId) -> Result<EditorSession, DocumentError>;
    fn retire(&self, session: SessionId);
    fn text_schema(&self, _: DocumentId) -> TextSchema {
        TextSchema::Editable
    }
}

/// An actual unavailable service implementation, usable by an ordinary caller.
/// It exercises the same fallible constructor as the available in-memory port.
pub struct UnavailableDocuments;

impl DocumentPort for UnavailableDocuments {
    fn open(&self, _: DraftKey, _: DocumentId) -> Result<EditorSession, DocumentError> {
        Err(DocumentError::Unavailable)
    }
    fn retire(&self, _: SessionId) {}
}

#[derive(Clone, Copy)]
struct Registration {
    document: DocumentId,
    key:      Option<DraftKey>,
}

struct State {
    documents: [Snapshot; 2],
    schemas:   [TextSchema; 2],
    drafts:    BTreeMap<(DraftKey, DocumentId), Draft>,
    sessions:  BTreeMap<SessionId, Registration>,
    errors:    BTreeMap<SessionId, DocumentError>,
    serial:    u64,
}

/// Clones explicitly share this one document authority; callbacks never own it.
#[derive(Clone)]
pub struct Documents(Rc<RefCell<State>>);

/// One construction attempt for the other document of an exact live editor.
/// Its open reserves owned values and a serial, never a live registration.
pub struct RetargetPort<'a> {
    documents: &'a Documents,
    previous:  SessionId,
    key:       DraftKey,
    document:  DocumentId,
    opened:    Cell<bool>,
    prepared:  RefCell<Option<EditorSession>>,
}

/// Ready only for synchronous publication after the host retires the predecessor.
pub struct PreparedRetarget<'a> {
    documents: &'a Documents,
    previous:  SessionId,
    session:   EditorSession,
}

impl<'a> RetargetPort<'a> {
    pub fn ready(self, candidate: SessionId) -> Result<PreparedRetarget<'a>, DocumentError> {
        let session = self.prepared.into_inner().ok_or(DocumentError::Retired)?;
        if session.id != candidate {
            return Err(DocumentError::WrongSubject);
        }

        let state = self.documents.0.borrow();
        Documents::qualify_retarget(&state, self.previous, self.key, self.document)?;
        let current = Documents::editor_session(&state, session.id, self.key, self.document);
        if current.snapshot != session.snapshot || current.draft != session.draft {
            return Err(DocumentError::WrongSubject);
        }

        Ok(PreparedRetarget {
            documents: self.documents,
            previous: self.previous,
            session,
        })
    }
}

impl DocumentPort for RetargetPort<'_> {
    fn open(&self, key: DraftKey, document: DocumentId) -> Result<EditorSession, DocumentError> {
        if self.opened.replace(true) || key != self.key || document != self.document {
            return Err(DocumentError::WrongSubject);
        }

        let session = {
            let mut state = self.documents.0.borrow_mut();
            Documents::qualify_retarget(&state, self.previous, key, document)?;
            let id = Documents::next_session(&mut state)?;
            Documents::editor_session(&state, id, key, document)
        };
        *self.prepared.borrow_mut() = Some(session.clone());
        Ok(session)
    }

    fn retire(&self, session: SessionId) {
        let mut prepared = self.prepared.borrow_mut();
        if prepared.as_ref().is_some_and(|candidate| candidate.id == session) {
            prepared.take();
        }
    }

    fn text_schema(&self, document: DocumentId) -> TextSchema {
        self.documents.text_schema(document)
    }
}

impl PreparedRetarget<'_> {
    pub fn publish(self) {
        let mut state = self.documents.0.borrow_mut();
        // Readiness, UI retirement and publication share one non-reentrant host
        // settlement. These are protocol invariants, not a second service open.
        assert!(!state.sessions.contains_key(&self.previous), "retire the prepared predecessor before publication");
        assert!(state.sessions.len() < VIEW_LIMIT, "prepared retarget preserves the seven-session bound");
        assert!(
            !state
                .sessions
                .values()
                .any(|entry| entry.document == self.session.document && entry.key == Some(self.session.key))
        );
        state.sessions.insert(
            self.session.id,
            Registration {
                document: self.session.document,
                key:      Some(self.session.key),
            },
        );
        state.drafts.entry((self.session.key, self.session.document)).or_insert(self.session.draft);
    }
}

impl Default for Documents {
    fn default() -> Self {
        Self::new()
    }
}

impl Documents {
    pub fn new() -> Self {
        Self(Rc::new(RefCell::new(State {
            documents: [
                Snapshot {
                    document: DocumentId::A,
                    revision: 1,
                    text:     "Document A: edit either independent draft.".into(),
                },
                Snapshot {
                    document: DocumentId::B,
                    revision: 1,
                    text:     "Document B: a separate committed document.".into(),
                },
            ],
            schemas:   [TextSchema::Editable; 2],
            drafts:    BTreeMap::new(),
            sessions:  BTreeMap::new(),
            errors:    BTreeMap::new(),
            serial:    0,
        })))
    }

    pub fn snapshot(&self, document: DocumentId) -> Snapshot {
        self.0.borrow().documents[document as usize].clone()
    }

    pub fn publish_text_schema(&self, document: DocumentId) -> Result<Snapshot, DocumentError> {
        let mut state = self.0.borrow_mut();
        let index = document as usize;
        if state.schemas[index] == TextSchema::Published {
            return Err(DocumentError::SchemaReadOnly);
        }

        let revision = state.documents[index].revision.checked_add(1).ok_or(DocumentError::Exhausted)?;
        state.documents[index].revision = revision;
        state.schemas[index] = TextSchema::Published;
        Ok(state.documents[index].clone())
    }

    fn register(state: &mut State, document: DocumentId, key: Option<DraftKey>) -> Result<SessionId, DocumentError> {
        if state.sessions.len() >= VIEW_LIMIT {
            return Err(DocumentError::Capacity);
        }
        if key.is_some() && state.sessions.values().any(|entry| entry.document == document && entry.key == key) {
            return Err(DocumentError::Capacity);
        }
        let id = Self::next_session(state)?;
        state.sessions.insert(id, Registration { document, key });
        Ok(id)
    }

    fn next_session(state: &mut State) -> Result<SessionId, DocumentError> {
        let next = state.serial.checked_add(1).ok_or(DocumentError::Exhausted)?;
        state.serial = next;
        Ok(SessionId(next))
    }

    fn editor_session(state: &State, id: SessionId, key: DraftKey, document: DocumentId) -> EditorSession {
        let snapshot = state.documents[document as usize].clone();
        let draft = state.drafts.get(&(key, document)).cloned().unwrap_or_else(|| Draft {
            base_revision: snapshot.revision,
            text:          snapshot.text.to_string(),
        });
        EditorSession {
            id,
            document,
            key,
            snapshot,
            draft,
        }
    }

    fn qualify_retarget(state: &State, previous: SessionId, key: DraftKey, document: DocumentId) -> Result<(), DocumentError> {
        let entry = state.sessions.get(&previous).ok_or(DocumentError::Retired)?;
        if entry.key != Some(key) || entry.document.other() != document {
            return Err(DocumentError::WrongSubject);
        }
        if state.sessions.values().any(|entry| entry.document == document && entry.key == Some(key)) {
            return Err(DocumentError::Capacity);
        }
        Ok(())
    }

    pub fn retarget(&self, previous: SessionId, key: DraftKey, document: DocumentId) -> RetargetPort<'_> {
        RetargetPort {
            documents: self,
            previous,
            key,
            document,
            opened: Cell::new(false),
            prepared: RefCell::new(None),
        }
    }

    pub fn open_summary(&self, document: DocumentId) -> Result<SessionId, DocumentError> {
        Self::register(&mut self.0.borrow_mut(), document, None)
    }

    pub fn registrations(&self) -> usize {
        self.0.borrow().sessions.len()
    }
    pub fn draft_count(&self) -> usize {
        self.0.borrow().drafts.len()
    }
    pub fn current(&self, session: SessionId) -> bool {
        self.0.borrow().sessions.contains_key(&session)
    }
    pub fn input_error(&self, session: SessionId) -> Option<DocumentError> {
        self.0.borrow().errors.get(&session).copied()
    }

    pub fn draft(&self, session: SessionId) -> Result<Draft, DocumentError> {
        let state = self.0.borrow();
        let entry = state.sessions.get(&session).ok_or(DocumentError::Retired)?;
        let key = entry.key.ok_or(DocumentError::WrongSubject)?;
        Ok(state.drafts[&(key, entry.document)].clone())
    }

    pub fn accept(&self, output: DraftOutput) -> Result<(), DocumentError> {
        let mut state = self.0.borrow_mut();
        let entry = state.sessions.get(&output.session).ok_or(DocumentError::Retired)?;
        if entry.document != output.document || entry.key != Some(output.key) {
            return Err(DocumentError::WrongSubject);
        }
        if state.schemas[output.document as usize] == TextSchema::Published {
            return Err(DocumentError::SchemaReadOnly);
        }
        if output.text.len() > TEXT_LIMIT {
            state.errors.insert(output.session, DocumentError::TooLarge);
            return Err(DocumentError::TooLarge);
        }

        state.errors.remove(&output.session);
        state.drafts.get_mut(&(output.key, output.document)).expect("registered draft").text = output.text;
        Ok(())
    }

    pub fn apply(&self, session: SessionId) -> Result<Snapshot, DocumentError> {
        let mut state = self.0.borrow_mut();
        let entry = *state.sessions.get(&session).ok_or(DocumentError::Retired)?;
        let key = entry.key.ok_or(DocumentError::WrongSubject)?;
        if state.schemas[entry.document as usize] == TextSchema::Published {
            return Err(DocumentError::SchemaReadOnly);
        }

        if let Some(error) = state.errors.get(&session) {
            return Err(*error);
        }
        let draft = state.drafts[&(key, entry.document)].clone();
        let current = &state.documents[entry.document as usize];
        if draft.base_revision != current.revision {
            return Err(DocumentError::Conflict {
                expected: draft.base_revision,
                current:  current.revision,
            });
        }

        let revision = if current.text.as_ref() == draft.text {
            current.revision
        } else {
            current.revision.checked_add(1).ok_or(DocumentError::Exhausted)?
        };
        let snapshot = Snapshot {
            document: entry.document,
            revision,
            text: draft.text.into(),
        };
        state.documents[entry.document as usize] = snapshot.clone();
        state.drafts.get_mut(&(key, entry.document)).expect("registered draft").base_revision = revision;
        Ok(snapshot)
    }

    pub fn cancel(&self, session: SessionId) -> Result<(), DocumentError> {
        let mut state = self.0.borrow_mut();
        let entry = *state.sessions.get(&session).ok_or(DocumentError::Retired)?;
        let key = entry.key.ok_or(DocumentError::WrongSubject)?;
        let current = state.documents[entry.document as usize].clone();
        state.drafts.insert(
            (key, entry.document),
            Draft {
                base_revision: current.revision,
                text:          current.text.to_string(),
            },
        );
        state.errors.remove(&session);
        Ok(())
    }
}

impl DocumentPort for Documents {
    fn text_schema(&self, document: DocumentId) -> TextSchema {
        self.0.borrow().schemas[document as usize]
    }

    fn open(&self, key: DraftKey, document: DocumentId) -> Result<EditorSession, DocumentError> {
        let mut state = self.0.borrow_mut();
        let id = Self::register(&mut state, document, Some(key))?;
        let session = Self::editor_session(&state, id, key, document);
        state.drafts.entry((key, document)).or_insert_with(|| session.draft.clone());
        Ok(session)
    }

    fn retire(&self, session: SessionId) {
        let mut state = self.0.borrow_mut();
        state.sessions.remove(&session);
        state.errors.remove(&session);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnalysisStats {
    pub bytes: u32,
    pub lines: u32,
    pub words: u32,
}

impl AnalysisStats {
    pub fn analyze(text: &str) -> Self {
        Self {
            bytes: text.len() as u32,
            lines: text.lines().count() as u32,
            words: text.split_whitespace().count() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retarget_preparation_never_admits_an_eighth_session_or_publishes_abandoned_values() {
        let documents = Documents::new();
        let key = DraftKey::new(0).unwrap();
        let old = documents.open(key, DocumentId::A).unwrap();
        documents
            .accept(DraftOutput {
                session: old.id,
                document: DocumentId::A,
                key,
                text: "retained A draft λ".into(),
            })
            .unwrap();
        assert_eq!(
            documents.accept(DraftOutput {
                session: old.id,
                document: DocumentId::A,
                key,
                text: "x".repeat(TEXT_LIMIT + 1)
            }),
            Err(DocumentError::TooLarge)
        );
        for _ in 1..VIEW_LIMIT {
            documents.open_summary(DocumentId::A).unwrap();
        }
        let original = documents.draft(old.id).unwrap();
        let snapshot = documents.snapshot(DocumentId::B);
        let port = documents.retarget(old.id, key, DocumentId::B);
        let abandoned = port.open(key, DocumentId::B).unwrap();
        assert_eq!(documents.registrations(), VIEW_LIMIT);
        assert!(!documents.current(abandoned.id));
        assert_eq!(documents.draft_count(), 1);
        assert_eq!(documents.0.borrow().drafts.get(&(key, DocumentId::B)), None);
        assert_eq!(documents.draft(old.id).unwrap(), original);
        assert_eq!(documents.input_error(old.id), Some(DocumentError::TooLarge));
        assert_eq!(documents.open(key, DocumentId::B).err(), Some(DocumentError::Capacity));
        assert_eq!(port.open(key, DocumentId::B).err(), Some(DocumentError::WrongSubject));
        port.retire(old.id);
        assert!(documents.current(old.id));
        port.retire(abandoned.id);
        assert_eq!(port.ready(abandoned.id).err(), Some(DocumentError::Retired));
        assert_eq!(documents.registrations(), VIEW_LIMIT);
        assert_eq!(documents.input_error(old.id), Some(DocumentError::TooLarge));

        let port = documents.retarget(old.id, key, DocumentId::B);
        let fresh = port.open(key, DocumentId::B).unwrap();
        assert!(fresh.id.serial() > abandoned.id.serial(), "abandoned serial is never reused");
        let ready = port.ready(fresh.id).unwrap();
        assert!(!documents.current(fresh.id));
        assert_eq!(documents.registrations(), VIEW_LIMIT);
        documents.retire(old.id);
        assert_eq!(documents.registrations(), VIEW_LIMIT - 1);
        ready.publish();
        assert_eq!(documents.registrations(), VIEW_LIMIT);
        assert!(documents.current(fresh.id));
        assert!(!documents.current(old.id));
        assert_eq!(documents.snapshot(DocumentId::B), snapshot);
        assert_eq!(documents.draft(fresh.id).unwrap(), fresh.draft);
        assert_eq!(documents.0.borrow().drafts[&(key, DocumentId::A)], original);
    }

    #[test]
    fn retarget_qualifies_the_original_registration_and_rechecks_target_before_publication() {
        let documents = Documents::new();
        let key = DraftKey::new(0).unwrap();
        let old = documents.open(key, DocumentId::A).unwrap();
        let same = documents.retarget(old.id, key, DocumentId::A);
        assert_eq!(same.open(key, DocumentId::A).err(), Some(DocumentError::WrongSubject));
        let wrong_key = DraftKey::new(1).unwrap();
        assert_eq!(documents.retarget(old.id, wrong_key, DocumentId::B).open(wrong_key, DocumentId::B).err(), Some(DocumentError::WrongSubject));
        let summary = documents.open_summary(DocumentId::A).unwrap();
        assert_eq!(documents.retarget(summary, key, DocumentId::B).open(key, DocumentId::B).err(), Some(DocumentError::WrongSubject));
        let port = documents.retarget(old.id, key, DocumentId::B);
        let candidate = port.open(key, DocumentId::B).unwrap();
        let reservation = documents.open(key, DocumentId::B).unwrap();
        assert_eq!(port.ready(candidate.id).err(), Some(DocumentError::Capacity));
        assert!(documents.current(old.id));
        assert!(documents.current(reservation.id));
        assert!(!documents.current(candidate.id));
        assert_eq!(documents.registrations(), 3);
        documents.retire(reservation.id);
        let port = documents.retarget(old.id, key, DocumentId::B);
        let candidate = port.open(key, DocumentId::B).unwrap();
        documents.retire(old.id);
        assert_eq!(port.ready(candidate.id).err(), Some(DocumentError::Retired));
        assert!(!documents.current(candidate.id));
        assert_eq!(documents.registrations(), 1);
    }

    #[test]
    fn utf8_limit_conflict_retired_output_and_checked_identity_exhaustion_are_ordinary_refusals() {
        let documents = Documents::new();
        let key = DraftKey::new(0).unwrap();
        let session = documents.open(key, DocumentId::A).unwrap();
        let original = documents.snapshot(DocumentId::A);
        let emit = |text| DraftOutput {
            session: session.id,
            document: DocumentId::A,
            key,
            text,
        };
        assert_eq!(documents.accept(emit("é".repeat(TEXT_LIMIT / 2))), Ok(()));
        assert_eq!(documents.draft(session.id).unwrap().text.len(), TEXT_LIMIT);
        assert_eq!(documents.accept(emit("é".repeat(TEXT_LIMIT / 2 + 1))), Err(DocumentError::TooLarge));
        assert_eq!(documents.apply(session.id), Err(DocumentError::TooLarge));
        assert_eq!(documents.snapshot(DocumentId::A), original);
        documents.cancel(session.id).unwrap();
        assert!(documents.input_error(session.id).is_none());
        documents.retire(session.id);
        assert_eq!(documents.accept(emit("late".into())), Err(DocumentError::Retired));
        documents.0.borrow_mut().serial = u64::MAX;
        assert_eq!(documents.open(key, DocumentId::A).err(), Some(DocumentError::Exhausted));
        assert_eq!(documents.registrations(), 0);
    }

    #[test]
    fn unchanged_apply_does_not_increment_revision_and_analysis_semantics_are_exact() {
        let documents = Documents::new();
        let session = documents.open(DraftKey::new(0).unwrap(), DocumentId::A).unwrap();
        assert_eq!(documents.apply(session.id).unwrap().revision, 1);
        assert_eq!(AnalysisStats::analyze(""), AnalysisStats { bytes: 0, lines: 0, words: 0 });
        assert_eq!(AnalysisStats::analyze("é\r\nx\n"), AnalysisStats { bytes: 6, lines: 2, words: 2 });
        assert_eq!(AnalysisStats::analyze("a\rb"), AnalysisStats { bytes: 3, lines: 1, words: 2 });
    }
}
