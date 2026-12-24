//! Application-owned latest-value transfer under HAL207.
//!
//! [`FormBinder`] stores explicit named primitive emissions and independently coalesced
//! owned values. Writers emit; the application owner consumes at its lawful settlement
//! boundary. Values coalesce to the latest unread emission rather than preserving command
//! or activation history. This store supplies no observer, scheduler or UI mutation.
//!
//! Every named write marks its slot dirty, including equal values. Reads clear only the
//! consumed slot; unread values persist across binding passes. Equality and domain
//! validation remain with the caller.
//!
//! Under HAL207, callbacks/payloads must not carry model guards, UI/context capabilities,
//! cross-surface access or navigation/focus/overlay authority through this value boundary. For typed values, move pending data to locals,
//! leave bind, validate/apply at the application owner, release model guards, then project
//! retained UI. Named sync retains its existing caller-target copy semantics during bind.
//! Arbitrary closure captures and a `'static` payload bound are not semantic-capability
//! proofs.
//!
//! # Borrowed handles
//!
//! Borrowed named handles cannot escape the binding closure:
//! ```compile_fail
//! use halcyon::model::form_binder::FormBinder;
//! use halcyon::core::app::ScreenContext;
//!
//! fn steal(binder: &mut FormBinder, cx: &ScreenContext<'_>) {
//!     let mut stolen = None;
//!     binder.bind(cx, |b| {
//!         stolen = Some(b.bool("x"));
//!     });
//! }
//! ```
//!
//! # Owned values under HAL207 and HAL409
//!
//! The public owned-slot API accepts non-Clone payloads and coalesces each slot separately.
//! Keep its receive capability at the composition owner and give the corresponding writer
//! to the callback. Strong writer capabilities may keep old local storage alive after a
//! form/slot is dropped; they never retarget a successor form or automatically close.
//! Callbacks/payloads must retain the existing capability exclusions; `'static` alone
//! does not enforce them. The example separates consumption, model settlement and UI
//! projection:
//!
//! ```no_run
//! use halcyon::core::app::{App, AppConfig, Screen, ScreenContext, ScreenFrameContext};
//! use halcyon::core::composition::{flex, widget};
//! use halcyon::core::widget_tree::{WidgetHandle, WidgetTree};
//! use halcyon::model::form_binder::{FormBinder, ValueSlot};
//! use halcyon::widgets::{flex::Flex, label::Label, text_field::TextField};
//!
//! struct Title(String); // deliberately not Clone
//! struct Editor {
//!     form: FormBinder,
//!     title: ValueSlot<Title>,
//!     model: String,
//!     summary: Option<WidgetHandle<Label>>,
//!     changed: bool,
//! }
//! impl Editor {
//!     fn new() -> Self {
//!         let form = FormBinder::new();
//!         let title = form.slot();
//!         Self { form, title, model: String::new(), summary: None, changed: false }
//!     }
//! }
//! impl Screen for Editor {
//!     fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
//!         let writer = self.title.writer();
//!         let mut input = TextField::new().with_text(&self.model);
//!         input.set_on_change(move |text| writer.set(Title(text.to_owned())));
//!         let ((), summary) = cx.mount(flex(Flex::column(), (
//!             widget(input), widget(Label::new(&self.model)).capture(),
//!         ))).expect("Editor construction");
//!         self.summary = Some(summary);
//!     }
//!     fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
//!         let mut pending = None;
//!         self.form.bind(cx, |b| pending = b.take(&self.title).expect("same form"));
//!         if let Some(Title(title)) = pending {
//!             self.changed |= self.model != title;
//!             self.model = title; // outside bind, at the model owner
//!         }
//!     }
//!     fn update(&mut self, tree: &mut WidgetTree) {
//!         if self.changed {
//!             tree.update_widget(self.summary.as_ref().expect("mounted"), |label, effects| {
//!                 if label.text != self.model {
//!                     label.set_text(&self.model);
//!                     effects.invalidate_layout();
//!                 }
//!             }).expect("current summary");
//!             self.changed = false;
//!         }
//!     }
//!     fn take_rebuild_flag(&mut self) -> bool { false }
//! }
//! fn main() { App::new(AppConfig::new("Owned values")).run(Editor::new()); }
//! ```
//!
//! The borrowed [`BindingContext`] itself cannot escape the closure either:
//!
//! ```compile_fail
//! use halcyon::model::form_binder::FormBinder;
//! use halcyon::core::app::ScreenContext;
//!
//! fn steal_ctx(binder: &mut FormBinder, cx: &ScreenContext<'_>) {
//!     let mut ctx_ref = None;
//!     binder.bind(cx, |b| {
//!         ctx_ref = Some(b);
//!     });
//! }
//! ```

use crate::core::app::ScreenContext;
use std::{cell::RefCell, collections::HashMap, fmt, rc::Rc};

// Named keys are interned within one concrete store.

/// A store-local interned name identifier with private raw representation.
///
/// Pair it with the store/writer that produced it. It carries no concrete-form proof,
/// global identity or generation credential; one interner supplies separate primitive
/// maps. New keys use the store's ordinary incrementing `u32` counter.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct BindingKey(u32);

// Dirty means an unread emission; primitive value types use independent maps.

struct BoolSlot {
    value: bool,
    dirty: bool,
}

struct SelectionSlot {
    value: Option<u32>,
    dirty: bool,
}

struct TextSlot {
    value: String,
    dirty: bool,
}

struct F32Slot {
    value: f32,
    dirty: bool,
}

// One interner supplies four separate named-value namespaces.

struct ChangeStoreInner {
    bool_slots:      HashMap<BindingKey, BoolSlot>,
    selection_slots: HashMap<BindingKey, SelectionSlot>,
    text_slots:      HashMap<BindingKey, TextSlot>,
    f32_slots:       HashMap<BindingKey, F32Slot>,
    intern_map:      HashMap<String, BindingKey>,
    next_id:         u32,
}

impl ChangeStoreInner {
    fn new() -> Self {
        Self {
            bool_slots:      HashMap::new(),
            selection_slots: HashMap::new(),
            text_slots:      HashMap::new(),
            f32_slots:       HashMap::new(),
            intern_map:      HashMap::new(),
            next_id:         0,
        }
    }

    fn intern(&mut self, key: &str) -> BindingKey {
        if let Some(&existing) = self.intern_map.get(key) {
            return existing;
        }

        // Assign a store-local key only after the same-store name lookup misses.
        let id = BindingKey(self.next_id);
        self.next_id += 1;
        self.intern_map.insert(key.to_owned(), id);

        id
    }
}

// Writers retain this exact store and never retarget a successor form.

/// A cloneable single-threaded emission handle to one concrete form store.
///
/// Every named write replaces that type's pending value and marks it dirty, even for an
/// equal value. Earlier unread emissions coalesce away. All methods, including an
/// idempotent intern, mutably borrow the whole store and panic during a same-form bind.
/// Clones retain the original store's lifetime; they do not retarget a new form.
#[derive(Clone)]
pub struct ChangeWriter {
    inner: Rc<RefCell<ChangeStoreInner>>,
}

/// The application-held receive capability for one owned pending value in one form.
///
/// Allocate through [`FormBinder::slot`]. Storage holds at most one `T`; consumption moves
/// it without cloning or comparing. For optional payloads, empty and emitted `None` differ.
/// Writers share its original owner/pending identities and can keep that storage alive
/// after the form or receive capability is dropped. No automatic closing or retargeting
/// occurs.
pub struct ValueSlot<T: 'static> {
    owner:   Rc<RefCell<ChangeStoreInner>>,
    pending: Rc<RefCell<Option<T>>>,
}

impl<T: 'static> ValueSlot<T> {
    /// Creates a writer sharing this slot's owner and pending storage.
    ///
    /// Clones only the two Rc identities; it neither clones a payload nor allocates another
    /// pending slot. The writer is a strong, single-threaded capability.
    pub fn writer(&self) -> ValueWriter<T> {
        ValueWriter {
            owner:   Rc::clone(&self.owner),
            pending: Rc::clone(&self.pending),
        }
    }
}

/// A single-threaded emission capability for one original owned-value slot.
///
/// Its API exposes no UI/model access or retargeting operation. Strong clones preserve
/// owner/pending storage lifetime, including after the form or receive slot is dropped.
/// Payload/capture capability exclusions remain caller obligations, not a proof supplied
/// by `T: 'static`.
pub struct ValueWriter<T: 'static> {
    owner:   Rc<RefCell<ChangeStoreInner>>,
    pending: Rc<RefCell<Option<T>>>,
}

impl<T: 'static> Clone for ValueWriter<T> {
    /// Shares the original owner and pending Rc identities without cloning `T`.
    ///
    /// Requires no payload Clone bound and creates no new slot or successor-form association.
    fn clone(&self) -> Self {
        Self {
            owner:   Rc::clone(&self.owner),
            pending: Rc::clone(&self.pending),
        }
    }
}

impl<T: 'static> ValueWriter<T> {
    /// Moves a value into this slot, replacing its previous pending value without equality checks.
    ///
    /// The whole form is mutably borrowed before pending storage is borrowed or changed.
    /// Replacement drops the old `T` inside those borrow scopes; its ordinary drop/allocation
    /// costs and reentrant-borrow limits apply. No binding key, payload clone, encoding or
    /// notification is added.
    ///
    /// # Panics
    /// Panics on an incompatible borrow, including any bind on the same form. Whole-form
    /// refusal occurs before pending data is changed; arbitrary payload drop is not made
    /// reentrancy-safe.
    pub fn set(&self, value: T) {
        // Keep the whole-form guard alive through pending replacement and old-payload drop.
        let _form_boundary = self.owner.borrow_mut();
        *self.pending.borrow_mut() = Some(value);
    }
}

/// A typed-slot integration error, distinct from an empty slot and without payload data.
#[derive(Debug, PartialEq, Eq)]
pub enum ValueBindingError {
    /// The receive slot belongs to a different concrete form; its pending payload is not consumed.
    WrongForm,
}

impl fmt::Display for ValueBindingError {
    /// Writes the fixed wrong-form diagnostic without including payload data.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("value slot belongs to a different FormBinder")
    }
}

impl std::error::Error for ValueBindingError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{
        app::{AppContext, ModalStack, ScreenContext, ScreenStack},
        theme::Theme,
    };
    use std::cell::Cell;

    fn with_context(test: impl FnOnce(&ScreenContext<'_>)) {
        let mut app = AppContext::new(Theme::light());
        let mut screens = ScreenStack::new();
        let mut modals = ModalStack::new();
        test(&ScreenContext::new(&mut app, &mut screens, &mut modals, None));
    }

    #[test]
    fn typed_owned_slots_move_coalesce_and_coexist_with_named_access() {
        struct Owned(String);
        with_context(|cx| {
            let mut form = FormBinder::new();
            let title = form.slot::<Owned>();
            let date = form.slot::<Option<(i32, u8, u8)>>();
            let writer = title.writer();
            writer.clone().set(Owned("first".into()));
            writer.set(Owned("last".into()));
            date.writer().set(None);
            form.set_bool("enabled", true);
            form.bind(cx, |values| {
                assert_eq!(values.take(&title).unwrap().unwrap().0, "last");
                assert!(values.take(&title).unwrap().is_none());
                assert_eq!(values.take(&date).unwrap(), Some(None));
                let mut enabled = false;
                values.bool("enabled").sync(&mut enabled);
                assert!(enabled);
            });
            form.bind(cx, |values| assert!(values.take(&date).unwrap().is_none()));
        });
    }

    #[test]
    fn typed_wrong_form_and_retired_writers_never_consume_successor_values() {
        with_context(|cx| {
            let mut first = FormBinder::new();
            let old = first.slot::<String>();
            let old_writer = old.writer();
            old_writer.set("old".into());
            let mut second = FormBinder::new();
            let current = second.slot::<String>();
            current.writer().set("current".into());
            second.bind(cx, |values| {
                assert_eq!(values.take(&old), Err(ValueBindingError::WrongForm));
                assert_eq!(values.take(&current).unwrap().as_deref(), Some("current"));
            });
            first.bind(cx, |values| assert_eq!(values.take(&old).unwrap().as_deref(), Some("old")));
            drop(first);
            old_writer.set("late".into());
            second.bind(cx, |values| assert!(values.take(&current).unwrap().is_none()));
        });
    }

    #[test]
    fn typed_and_named_writers_share_the_entire_form_binding_exclusion() {
        with_context(|cx| {
            let mut form = FormBinder::new();
            let first = form.slot::<u32>();
            let other = form.slot::<u32>();
            let writer = other.writer();
            let named = form.writer();
            let key = named.intern("named");
            writer.set(7);
            for typed in [true, false] {
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    form.bind(cx, |values| {
                        assert!(values.take(&first).unwrap().is_none());
                        if typed {
                            writer.set(9);
                        } else {
                            named.set_bool(key, true);
                        }
                    });
                }));
                assert!(result.is_err());
            }
            form.bind(cx, |values| assert_eq!(values.take(&other).unwrap(), Some(7)));
            writer.set(11);
            named.set_bool(key, true);
            form.bind(cx, |values| assert_eq!(values.take(&other).unwrap(), Some(11)));
        });
    }

    #[test]
    fn typed_payload_storage_is_reclaimed_without_a_form_registry() {
        struct Payload(Rc<Cell<usize>>);
        impl Drop for Payload {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let form = FormBinder::new();
        let drops = Rc::new(Cell::new(0));
        let slot = form.slot();
        let writer = slot.writer();
        writer.set(Payload(drops.clone()));
        writer.set(Payload(drops.clone()));
        assert_eq!(drops.get(), 1);
        drop(slot);
        assert_eq!(drops.get(), 1);
        drop(writer);
        assert_eq!(drops.get(), 2);
        assert!(form.inner.borrow().intern_map.is_empty());
        assert_eq!(Rc::strong_count(&form.inner), 1);
    }
}

impl ChangeWriter {
    /// Interns a name in this writer's store, reusing an existing key for the same string.
    ///
    /// Even an existing-name lookup takes the whole-store mutable borrow. A new name owns
    /// its string and advances the ordinary store-local key counter.
    ///
    /// # Panics
    /// Panics on an incompatible store borrow, including a same-form bind, or on key-counter
    /// overflow when integer overflow checks are enabled.
    pub fn intern(&self, key: &str) -> BindingKey {
        self.inner.borrow_mut().intern(key)
    }

    /// Records the latest bool and marks its bool slot dirty, without comparing values.
    ///
    /// Use a key from this concrete store; type maps remain independent.
    ///
    /// # Panics
    /// Panics if the whole store is incompatibly borrowed, including during a same-form bind.
    pub fn set_bool(&self, key: BindingKey, value: bool) {
        let mut store = self.inner.borrow_mut();
        let slot = store.bool_slots.entry(key).or_insert(BoolSlot { value: false, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Records the latest optional selection and marks it dirty, including an emitted `None`.
    ///
    /// Use a key from this concrete store; type maps remain independent.
    ///
    /// # Panics
    /// Panics if the whole store is incompatibly borrowed, including during a same-form bind.
    pub fn set_selection(&self, key: BindingKey, value: Option<u32>) {
        let mut store = self.inner.borrow_mut();
        let slot = store.selection_slots.entry(key).or_insert(SelectionSlot { value: None, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Moves the latest text into its named slot and marks it dirty, even for equal text.
    ///
    /// Use a key from this concrete store; type maps remain independent.
    ///
    /// # Panics
    /// Panics if the whole store is incompatibly borrowed, including during a same-form bind.
    pub fn set_text(&self, key: BindingKey, value: String) {
        let mut store = self.inner.borrow_mut();
        let slot = store.text_slots.entry(key).or_insert(TextSlot {
            value: String::new(),
            dirty: false,
        });
        slot.value = value;
        slot.dirty = true;
    }

    /// Records the latest raw `f32` and marks it dirty, without equality or finite-value checks.
    ///
    /// Use a key from this concrete store; type maps remain independent.
    ///
    /// # Panics
    /// Panics if the whole store is incompatibly borrowed, including during a same-form bind.
    pub fn set_f32(&self, key: BindingKey, value: f32) {
        let mut store = self.inner.borrow_mut();
        let slot = store.f32_slots.entry(key).or_insert(F32Slot { value: 0.0, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }
}

// Form/session ownership and the explicit consumption boundary.

/// Explicit single-threaded value-transfer storage for one form attachment/session.
///
/// Named primitive slots and independent owned slots coalesce their latest pending data.
/// The facade owns no application model, command history, observer, scheduler or UI phase.
/// Callers retain Binding207 settlement, lock/capability and model/UI ownership obligations.
pub struct FormBinder {
    inner: Rc<RefCell<ChangeStoreInner>>,
}

impl FormBinder {
    /// Creates an empty shared store with four independent primitive maps and a name interner.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(ChangeStoreInner::new())),
        }
    }

    /// Creates an emission handle sharing this exact store, without allocating a new store.
    pub fn writer(&self) -> ChangeWriter {
        ChangeWriter { inner: Rc::clone(&self.inner) }
    }

    /// Allocates an empty independent owned-value slot associated with this concrete form.
    ///
    /// There is no type registry, encoding, downcast or Clone/Default/PartialEq/Send/Sync
    /// payload requirement. `T: 'static` is a lifetime bound, not permission to carry UI,
    /// model-lock or cross-surface capabilities. Keep the receive capability at its application
    /// composition owner and supply only the matching writer to the callback.
    pub fn slot<T: 'static>(&self) -> ValueSlot<T> {
        ValueSlot {
            owner:   Rc::clone(&self.inner),
            pending: Rc::new(RefCell::new(None)),
        }
    }

    /// Holds the whole-store mutable borrow while invoking one scoped binding closure.
    ///
    /// The ScreenContext reference is a soft phase marker; the body does not inspect context
    /// ownership/current phase or enforce the semantics of arbitrary closure captures and
    /// payloads. Callers must observe Binding207's lawful settlement and capability/lock/UI
    /// exclusions. Consume typed values to locals, leave bind, validate/apply at the model
    /// owner, release model guards and then project UI; named sync still copies into its
    /// supplied target during the closure.
    ///
    /// The borrowed context/named handles cannot escape. Only explicitly consumed slots are
    /// cleared; unread values persist. The guard drops normally or on unwinding.
    ///
    /// # Panics
    /// Panics if the store is already incompatibly borrowed; closure panics propagate.
    pub fn bind<F>(&mut self, _cx: &ScreenContext<'_>, f: F)
    where
        F: FnOnce(&mut BindingContext<'_>),
    {
        let mut guard = self.inner.borrow_mut();
        let mut ctx = BindingContext {
            store: &mut *guard,
            owner: &self.inner,
        };

        f(&mut ctx);
    }

    /// Interns the name and records the latest bool, marking its type slot dirty on every call.
    ///
    /// This manual write uses the same store-local type namespace and coalescing semantics
    /// as the corresponding writer; no tree invalidation or model validation is automatic.
    pub fn set_bool(&mut self, key: &str, value: bool) {
        let mut store = self.inner.borrow_mut();
        let binding_key = store.intern(key);
        let slot = store.bool_slots.entry(binding_key).or_insert(BoolSlot { value: false, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Interns the name and records an optional selection, including an emitted `None`.
    ///
    /// This manual write uses the same store-local type namespace and coalescing semantics
    /// as the corresponding writer; no tree invalidation or model validation is automatic.
    pub fn set_selection(&mut self, key: &str, value: Option<u32>) {
        let mut store = self.inner.borrow_mut();
        let binding_key = store.intern(key);
        let slot = store.selection_slots.entry(binding_key).or_insert(SelectionSlot { value: None, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Interns the name and moves text into the named slot, marking it dirty even for equal text.
    ///
    /// This manual write uses the same store-local type namespace and coalescing semantics
    /// as the corresponding writer; no tree invalidation or model validation is automatic.
    pub fn set_text(&mut self, key: &str, value: String) {
        let mut store = self.inner.borrow_mut();
        let binding_key = store.intern(key);
        let slot = store.text_slots.entry(binding_key).or_insert(TextSlot {
            value: String::new(),
            dirty: false,
        });
        slot.value = value;
        slot.dirty = true;
    }

    /// Interns the name and records raw `f32` data without equality, finiteness or range checks.
    ///
    /// This manual write uses the same store-local type namespace and coalescing semantics
    /// as the corresponding writer; no tree invalidation or model validation is automatic.
    pub fn set_f32(&mut self, key: &str, value: f32) {
        let mut store = self.inner.borrow_mut();
        let binding_key = store.intern(key);
        let slot = store.f32_slots.entry(binding_key).or_insert(F32Slot { value: 0.0, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }
}

impl Default for FormBinder {
    /// Creates the same empty shared store as [`Self::new`].
    fn default() -> Self {
        Self::new()
    }
}

// Scoped named handles and owned take share the whole-form borrow.

/// Borrowed consumption context scoped to one [`FormBinder::bind`] closure.
///
/// It exposes neither a RefMut nor a pending-storage reference. Named handles borrow this
/// context and cannot escape it. Taking owned values checks their concrete store identity;
/// application model validation and later UI projection remain caller responsibilities.
pub struct BindingContext<'a> {
    store: &'a mut ChangeStoreInner,
    owner: &'a Rc<RefCell<ChangeStoreInner>>,
}

impl<'a> BindingContext<'a> {
    /// Checks concrete owner identity, then moves this slot's pending value out once.
    ///
    /// A foreign owner returns [`ValueBindingError::WrongForm`] before touching its payload.
    /// Same-form success leaves the slot empty without cloning/comparing/defaulting `T`.
    /// For optional payloads, `Ok(Some(None))` is an emitted clearing, while `Ok(None)` means
    /// no unread emission.
    ///
    /// # Errors
    /// Returns [`ValueBindingError::WrongForm`] for a slot from another concrete form.
    pub fn take<T: 'static>(&mut self, slot: &ValueSlot<T>) -> Result<Option<T>, ValueBindingError> {
        if !Rc::ptr_eq(self.owner, &slot.owner) {
            return Err(ValueBindingError::WrongForm);
        }

        Ok(slot.pending.borrow_mut().take())
    }

    /// Interns the name and borrows its current bool binding handle.
    ///
    /// Name interning may allocate/advance the key counter, but this accessor does not create
    /// an unwritten value slot or a default emission. A clean or absent slot yields no value
    /// when the returned handle is consumed.
    pub fn bool(&mut self, key: &str) -> BoolBinding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.bool_slots.get_mut(&binding_key);
        BoolBinding { slot }
    }

    /// Interns the name and borrows its current optional selection binding handle.
    ///
    /// Name interning may allocate/advance the key counter, but this accessor does not create
    /// an unwritten value slot or a default emission. A clean or absent slot yields no value
    /// when the returned handle is consumed.
    pub fn selection(&mut self, key: &str) -> SelectionBinding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.selection_slots.get_mut(&binding_key);
        SelectionBinding { slot }
    }

    /// Interns the name and borrows its current text binding handle.
    ///
    /// Name interning may allocate/advance the key counter, but this accessor does not create
    /// an unwritten value slot or a default emission. A clean or absent slot yields no value
    /// when the returned handle is consumed.
    pub fn text(&mut self, key: &str) -> TextBinding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.text_slots.get_mut(&binding_key);
        TextBinding { slot }
    }

    /// Interns the name and borrows its current f32 binding handle.
    ///
    /// Name interning may allocate/advance the key counter, but this accessor does not create
    /// an unwritten value slot or a default emission. A clean or absent slot yields no value
    /// when the returned handle is consumed.
    pub fn f32(&mut self, key: &str) -> F32Binding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.f32_slots.get_mut(&binding_key);
        F32Binding { slot }
    }
}

// Named handles consume dirty flags without comparing application values.

/// A borrowed bool slot handle tied to its binding context.
///
/// Dirty means an unread write, not inequality with a model or last target. Every new
/// write can emit again, including an equal value; unconsumed writes persist across passes.
pub struct BoolBinding<'a> {
    slot: Option<&'a mut BoolSlot>,
}

impl<'a> BoolBinding<'a> {
    /// Copies an unread bool into the target, then clears dirty without comparing the target.
    ///
    /// A clean or absent slot is a no-op.
    pub fn sync(&mut self, target: &mut bool) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                *target = slot.value;
                slot.dirty = false;
            }
        }
    }

    /// Clears dirty and copies the unread bool once; returns `None` when clean or never written.
    pub fn take(&mut self) -> Option<bool> {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                slot.dirty = false;
                return Some(slot.value);
            }
        }

        None
    }
}

/// A borrowed optional selection slot handle tied to its binding context.
///
/// Dirty means an unread write, not inequality with a model or last target. Every new
/// write can emit again, including an equal value; unconsumed writes persist across passes.
pub struct SelectionBinding<'a> {
    slot: Option<&'a mut SelectionSlot>,
}

impl<'a> SelectionBinding<'a> {
    /// Copies an unread optional selection into the target, then clears dirty without equality checks.
    ///
    /// A clean or absent slot is a no-op.
    pub fn sync(&mut self, target: &mut Option<u32>) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                *target = slot.value;
                slot.dirty = false;
            }
        }
    }

    /// Clears dirty and copies the unread selection once.
    ///
    /// `Some(None)` is an emitted clearing; outer `None` means clean or never written.
    pub fn take(&mut self) -> Option<Option<u32>> {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                slot.dirty = false;
                return Some(slot.value);
            }
        }

        None
    }
}

/// A borrowed text slot handle tied to its binding context.
///
/// Dirty means an unread write, not inequality with a model or last target. Every new
/// write can emit again, including an equal value; unconsumed writes persist across passes.
pub struct TextBinding<'a> {
    slot: Option<&'a mut TextSlot>,
}

impl<'a> TextBinding<'a> {
    /// Copies unread stored text with `String::clone_from`, then clears dirty.
    ///
    /// It does not compare the old target value. Allocation/reuse depends on string storage
    /// and target capacity; this is not a universal zero-allocation transfer.
    ///
    /// A clean or absent slot is a no-op.
    pub fn sync(&mut self, target: &mut String) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                target.clone_from(&slot.value);
                slot.dirty = false;
            }
        }
    }

    /// Clears dirty and clones the unread String, leaving stored text intact.
    ///
    /// Returns `None` when clean or never written. This named-text path clones; owned-slot
    /// take moves arbitrary `T` instead.
    pub fn take(&mut self) -> Option<String> {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                slot.dirty = false;
                return Some(slot.value.clone());
            }
        }

        None
    }
}

/// A borrowed raw f32 slot handle tied to its binding context.
///
/// Dirty means an unread write, not inequality with a model or last target. Every new
/// write can emit again, including an equal value; unconsumed writes persist across passes.
pub struct F32Binding<'a> {
    slot: Option<&'a mut F32Slot>,
}

impl<'a> F32Binding<'a> {
    /// Copies an unread raw `f32` into the target, then clears dirty without equality/finite checks.
    ///
    /// A clean or absent slot is a no-op.
    pub fn sync(&mut self, target: &mut f32) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                *target = slot.value;
                slot.dirty = false;
            }
        }
    }

    /// Clears dirty and copies the unread raw `f32` once; returns `None` when clean or never written.
    pub fn take(&mut self) -> Option<f32> {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                slot.dirty = false;
                return Some(slot.value);
            }
        }

        None
    }
}
