//! Shared local result observations for the HAL137 [`Dialog`](crate::widgets::dialog::Dialog) Screen.
//!
//! The Screen's ordinary action settlement stores a configured result key and
//! marks this record closed before requesting modal close. Engine modal membership,
//! input and lifecycle remain separate owners; reading a handle does not schedule work.

use std::{cell::RefCell, rc::Rc};

/// Local result record shared by clones, without modal identity or membership authority.
struct DialogState {
    /// Latest stored action key, retained when closed without another result.
    pressed_key: Option<String>,

    /// Observation flag initialized true, then marked false by result settlement or Screen Drop.
    is_open: bool,
}

/// UI-local shared observation of a Dialog's result and closed flag.
///
/// Cloning shares the same record; it does not create an independent dialog lifetime.
/// [`Self::new`] and Default start with is_open true before any mount exists.
/// [`Self::is_open`] therefore does not prove live modal membership, and can become
/// false before the close request is applied. Result reads are nonconsuming.
///
/// Dialog construction does not reset a reused handle. Closing or dropping a Dialog
/// retains a previously stored key; use a fresh handle when an independent result
/// record is required.
#[derive(Clone)]
pub struct DialogHandle {
    /// Shared UI-local observation record; no AppRoot entry, mount or navigation capability is retained.
    inner: Rc<RefCell<DialogState>>,
}

impl DialogHandle {
    /// Creates an independent record with is_open true and no pressed key.
    /// This neither constructs nor opens a Dialog or registers a modal.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(DialogState {
                pressed_key: None,
                is_open:     true,
            })),
        }
    }

    /// Copies the local observation flag without querying actual modal membership.
    pub fn is_open(&self) -> bool {
        self.inner.borrow().is_open
    }

    /// Clones the stored action key, if any, without consuming or clearing it.
    /// A retained key may predate a Dialog constructed with a reused handle.
    pub fn pressed_key(&self) -> Option<String> {
        self.inner.borrow().pressed_key.clone()
    }

    /// Stores the result key and marks the record closed before the Screen requests modal close.
    pub(crate) fn set_pressed(&self, key: String) {
        let mut state = self.inner.borrow_mut();
        state.pressed_key = Some(key);
        state.is_open = false;
    }

    /// Marks the record closed without clearing an existing result key.
    pub(crate) fn set_closed(&self) {
        self.inner.borrow_mut().is_open = false;
    }
}

impl Default for DialogHandle {
    /// Creates a fresh observation record with the same initial values as Self::new.
    fn default() -> Self {
        Self::new()
    }
}
