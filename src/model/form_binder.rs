//! SPEC-HAL-207: Application-layer value binding.
//!
//! FormBinder mediates between widget-produced changes and application model fields.
//! Widgets write via ChangeWriter; application code reads via FormBinder::bind().
//!
//! All binding is:
//! - explicit (named accessors or allocated owned-value slots)
//! - exactly-once per sync pass (dirty flag cleared on read)
//! - lock-free at the API surface (no guards exposed)
//! - lifetime-enforced (borrowed named handles cannot escape the bind closure)
//!
//! # Compile-time safety
//!
//! Binding handles are lifetime-tied to the `bind()` closure and cannot be stored:
//!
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
//! # Current-source owned values (HAL-207 / HAL-409)
//!
//! This additive API is unreleased, absent from published `0.274.0-beta`.
//! Slots transfer owned data, including non-Clone values, through the same form
//! boundary. Callbacks retain only their writer, never model/tree/context
//! capabilities. A `'static` payload bound does not authorize carrying those
//! capabilities inside a value. Consume first, leave `bind`, then change the
//! application model and project retained widgets.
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
//! BindingContext itself cannot escape the closure either:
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

// ============================================================================
// BindingKey
// ============================================================================

/// Interned identifier for a binding slot. Opaque to application code.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct BindingKey(u32);

// ============================================================================
// Internal Slot Types
// ============================================================================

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

// ============================================================================
// ChangeStoreInner
// ============================================================================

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
        let id = BindingKey(self.next_id);
        self.next_id += 1;
        self.intern_map.insert(key.to_owned(), id);
        id
    }
}

// ============================================================================
// ChangeWriter
// ============================================================================

/// Write-side handle to the change store. Cloneable. Given to widgets for emission.
///
/// All writes mark the target slot dirty. Final value wins if written multiple times per frame.
#[derive(Clone)]
pub struct ChangeWriter {
    inner: Rc<RefCell<ChangeStoreInner>>,
}

/// A receive capability for one owned pending value in one concrete form.
///
/// Allocate with [`FormBinder::slot`]. Empty and emitted `None` are distinct
/// for optional payloads. Storage retains at most one `T`; consumption moves
/// it without cloning or comparing it. Dropping all slot/writer capabilities
/// reclaims it; an old writer never targets a successor form.
pub struct ValueSlot<T: 'static> {
    owner:   Rc<RefCell<ChangeStoreInner>>,
    pending: Rc<RefCell<Option<T>>>,
}

impl<T: 'static> ValueSlot<T> {
    /// Share this slot's limited, single-threaded emission capability.
    pub fn writer(&self) -> ValueWriter<T> {
        ValueWriter {
            owner:   Rc::clone(&self.owner),
            pending: Rc::clone(&self.pending),
        }
    }
}

/// An owned-value emission sink, with no UI/model access or retargeting API.
pub struct ValueWriter<T: 'static> {
    owner:   Rc<RefCell<ChangeStoreInner>>,
    pending: Rc<RefCell<Option<T>>>,
}

impl<T: 'static> Clone for ValueWriter<T> {
    fn clone(&self) -> Self {
        Self {
            owner:   Rc::clone(&self.owner),
            pending: Rc::clone(&self.pending),
        }
    }
}

impl<T: 'static> ValueWriter<T> {
    /// Move a value into this slot, replacing its previous pending value.
    ///
    /// As with named writers, writing any slot while this form is binding
    /// panics before changing pending data. No binding key or payload clone
    /// is allocated by this operation; payload replacement has `T`'s cost.
    pub fn set(&self, value: T) {
        let _form_boundary = self.owner.borrow_mut();
        *self.pending.borrow_mut() = Some(value);
    }
}

/// Integration error, distinct from an empty slot and without payload data.
#[derive(Debug, PartialEq, Eq)]
pub enum ValueBindingError {
    WrongForm,
}

impl fmt::Display for ValueBindingError {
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
    /// Intern a string key into a BindingKey. Idempotent.
    pub fn intern(&self, key: &str) -> BindingKey {
        self.inner.borrow_mut().intern(key)
    }

    /// Write a bool change. Marks slot dirty.
    pub fn set_bool(&self, key: BindingKey, value: bool) {
        let mut store = self.inner.borrow_mut();
        let slot = store.bool_slots.entry(key).or_insert(BoolSlot { value: false, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Write a selection change. Marks slot dirty.
    pub fn set_selection(&self, key: BindingKey, value: Option<u32>) {
        let mut store = self.inner.borrow_mut();
        let slot = store.selection_slots.entry(key).or_insert(SelectionSlot { value: None, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Write a text change. Marks slot dirty.
    pub fn set_text(&self, key: BindingKey, value: String) {
        let mut store = self.inner.borrow_mut();
        let slot = store.text_slots.entry(key).or_insert(TextSlot {
            value: String::new(),
            dirty: false,
        });
        slot.value = value;
        slot.dirty = true;
    }

    /// Write an f32 change. Marks slot dirty.
    pub fn set_f32(&self, key: BindingKey, value: f32) {
        let mut store = self.inner.borrow_mut();
        let slot = store.f32_slots.entry(key).or_insert(F32Slot { value: 0.0, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }
}

// ============================================================================
// FormBinder
// ============================================================================

/// Application-layer binding facade. Owns the shared change store.
///
/// Owned by a form attachment/session. Used in `flush_pending_actions` to
/// transfer widget changes before mutating application model fields.
pub struct FormBinder {
    inner: Rc<RefCell<ChangeStoreInner>>,
}

impl FormBinder {
    /// Create a new empty FormBinder.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(ChangeStoreInner::new())),
        }
    }

    /// Create a ChangeWriter handle for widget emission.
    pub fn writer(&self) -> ChangeWriter {
        ChangeWriter { inner: Rc::clone(&self.inner) }
    }

    /// Allocate an empty, independently coalesced owned-value slot (HAL-207).
    ///
    /// No type registry, encoding, or `Clone` bound is involved. Keep this
    /// receive capability at the composition owner and give only its writer
    /// to the corresponding widget callback.
    pub fn slot<T: 'static>(&self) -> ValueSlot<T> {
        ValueSlot {
            owner:   Rc::clone(&self.inner),
            pending: Rc::new(RefCell::new(None)),
        }
    }

    /// Execute a binding pass. All sync/take operations occur inside the closure.
    ///
    /// `_cx` serves as a phase marker — proves caller has ScreenContext access.
    /// The closure receives a `BindingContext` whose lifetime prevents handles from escaping.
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

    /// Manual write: set a bool value by string key. For testing and stubbing.
    pub fn set_bool(&mut self, key: &str, value: bool) {
        let mut store = self.inner.borrow_mut();
        let binding_key = store.intern(key);
        let slot = store.bool_slots.entry(binding_key).or_insert(BoolSlot { value: false, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Manual write: set a selection value by string key.
    pub fn set_selection(&mut self, key: &str, value: Option<u32>) {
        let mut store = self.inner.borrow_mut();
        let binding_key = store.intern(key);
        let slot = store.selection_slots.entry(binding_key).or_insert(SelectionSlot { value: None, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }

    /// Manual write: set a text value by string key.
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

    /// Manual write: set an f32 value by string key.
    pub fn set_f32(&mut self, key: &str, value: f32) {
        let mut store = self.inner.borrow_mut();
        let binding_key = store.intern(key);
        let slot = store.f32_slots.entry(binding_key).or_insert(F32Slot { value: 0.0, dirty: false });
        slot.value = value;
        slot.dirty = true;
    }
}

impl Default for FormBinder {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// BindingContext
// ============================================================================

/// Scoped context passed into `bind()` closure.
///
/// Lifetime `'a` is tied to the RefCell borrow inside `bind()`.
/// Typed accessors return handles that borrow from this context,
/// preventing them from escaping the closure.
pub struct BindingContext<'a> {
    store: &'a mut ChangeStoreInner,
    owner: &'a Rc<RefCell<ChangeStoreInner>>,
}

impl<'a> BindingContext<'a> {
    /// Move this form's pending owned value out once, leaving the slot empty.
    /// A foreign slot is refused before accessing or consuming its payload.
    pub fn take<T: 'static>(&mut self, slot: &ValueSlot<T>) -> Result<Option<T>, ValueBindingError> {
        if !Rc::ptr_eq(self.owner, &slot.owner) {
            return Err(ValueBindingError::WrongForm);
        }
        Ok(slot.pending.borrow_mut().take())
    }
    /// Access a bool binding by string key.
    pub fn bool(&mut self, key: &str) -> BoolBinding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.bool_slots.get_mut(&binding_key);
        BoolBinding { slot }
    }

    /// Access a selection binding by string key.
    pub fn selection(&mut self, key: &str) -> SelectionBinding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.selection_slots.get_mut(&binding_key);
        SelectionBinding { slot }
    }

    /// Access a text binding by string key.
    pub fn text(&mut self, key: &str) -> TextBinding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.text_slots.get_mut(&binding_key);
        TextBinding { slot }
    }

    /// Access an f32 binding by string key.
    pub fn f32(&mut self, key: &str) -> F32Binding<'_> {
        let binding_key = self.store.intern(key);
        let slot = self.store.f32_slots.get_mut(&binding_key);
        F32Binding { slot }
    }
}

// ============================================================================
// Typed Binding Handles
// ============================================================================

/// Bool binding handle. Lifetime-tied to BindingContext.
pub struct BoolBinding<'a> {
    slot: Option<&'a mut BoolSlot>,
}

impl<'a> BoolBinding<'a> {
    /// If changed since last sync, copy value into target and clear dirty flag.
    /// No-op if unchanged or key never written.
    pub fn sync(&mut self, target: &mut bool) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                *target = slot.value;
                slot.dirty = false;
            }
        }
    }

    /// If changed since last sync, return value and clear dirty flag.
    /// Returns None if unchanged or key never written.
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

/// Selection binding handle. Lifetime-tied to BindingContext.
pub struct SelectionBinding<'a> {
    slot: Option<&'a mut SelectionSlot>,
}

impl<'a> SelectionBinding<'a> {
    /// If changed since last sync, copy value into target and clear dirty flag.
    pub fn sync(&mut self, target: &mut Option<u32>) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                *target = slot.value;
                slot.dirty = false;
            }
        }
    }

    /// If changed since last sync, return value and clear dirty flag.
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

/// Text binding handle. Lifetime-tied to BindingContext.
pub struct TextBinding<'a> {
    slot: Option<&'a mut TextSlot>,
}

impl<'a> TextBinding<'a> {
    /// If changed since last sync, copy value into target and clear dirty flag.
    pub fn sync(&mut self, target: &mut String) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                target.clone_from(&slot.value);
                slot.dirty = false;
            }
        }
    }

    /// If changed since last sync, return value and clear dirty flag.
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

/// F32 binding handle. Lifetime-tied to BindingContext.
pub struct F32Binding<'a> {
    slot: Option<&'a mut F32Slot>,
}

impl<'a> F32Binding<'a> {
    /// If changed since last sync, copy value into target and clear dirty flag.
    pub fn sync(&mut self, target: &mut f32) {
        if let Some(slot) = &mut self.slot {
            if slot.dirty {
                *target = slot.value;
                slot.dirty = false;
            }
        }
    }

    /// If changed since last sync, return value and clear dirty flag.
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
