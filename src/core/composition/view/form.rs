//! Form-only declarations and owned value transfer for a View.

use super::{Declaration, Handler, ViewBuilder, ViewButton, ViewCommand, report_error};
use crate::{
    core::{app::ScreenContext, widget_tree::WidgetAccessError},
    model::{
        form_binder::{FormBinder, ValueSlot},
        local_commands::LocalCommandEmitter,
    },
    widgets::{flex::Flex, text_field::TextField},
};
use std::fmt::Display;

pub(super) type FieldSource<M> = Box<dyn for<'a> Fn(&'a M) -> &'a str>;
type Edit<M> = Box<dyn Fn(&mut M, String)>;
type FieldObserver = dyn Fn(&ViewFieldError);

/// A refused checked field projection, without model or document contents.
#[derive(Debug, thiserror::Error)]
#[error("view field {index}: {cause}")]
pub struct ViewFieldError {
    /// Zero-based index among editable fields in declaration order.
    pub index: usize,

    /// The original checked access failure.
    #[source]
    pub cause: WidgetAccessError,
}

/// The ordered controls of a [`View::form`](super::View::form) construction.
///
/// The model remains with the View. A field callback emits an owned value;
/// the edit handler receives it at eligible settlement, before commands.
/// Ordinary readout builders cannot declare fields (SPEC-HAL-427 §8).
/// The two builder capabilities cannot be exchanged by moving their contents.
///
/// ```compile_fail
/// use halcyon::core::composition::{ViewBuilder, ViewFormBuilder};
/// fn exchange(readout: &mut ViewBuilder<String>, form: &mut ViewFormBuilder<String>) {
///     std::mem::swap(readout, form);
/// }
/// ```
pub struct ViewFormBuilder<M> {
    inner:          ViewBuilder<M>,
    on_field_error: Option<Box<FieldObserver>>,
}

impl<M> ViewFormBuilder<M> {
    pub(super) fn new(inner: ViewBuilder<M>) -> Self {
        Self { inner, on_field_error: None }
    }

    pub(super) fn finish(self) -> (ViewBuilder<M>, FormMount<M>) {
        (
            self.inner,
            FormMount {
                binder:         FormBinder::new(),
                inputs:         Vec::new(),
                on_field_error: self.on_field_error,
            },
        )
    }

    /// Sets this construction's real root Flex. The last call wins.
    pub fn layout(&mut self, layout: Flex) {
        self.inner.layout(layout);
    }

    /// Declares literal Label text without a recurring source.
    pub fn text(&mut self, caption: impl Into<String>) {
        self.inner.text(caption);
    }

    /// Starts a real Button declaration, completed by [`ViewButton::on_click`].
    pub fn button(&mut self, caption: impl Into<String>) -> ViewButton<'_, M> {
        self.inner.button(caption)
    }

    /// Declares a Label using [`ViewBuilder::label`] for the form's required projection.
    ///
    /// The source reads the current model and has one fixed `T: Display + 'static` result type.
    /// Use an owned `String` for text borrowed from that model call.
    /// Formatting precedes checked equality. Share a calculation with a progress source
    /// using [`Memoized::map`](super::super::Memoized::map).
    pub fn label<T: Display + 'static>(&mut self, source: impl Fn(&M) -> T + 'static) {
        self.inner.label(source);
    }

    /// Declares a determinate ProgressBar using [`ViewBuilder::progress`] for required projection.
    ///
    /// The setter applies the existing `0..=1` clamp to the `f32` value before comparison.
    /// Share a calculation with a label source using [`Memoized::map`](super::super::Memoized::map).
    pub fn progress(&mut self, source: impl Fn(&M) -> f32 + 'static) {
        self.inner.progress(source);
    }

    /// Declares a single-line TextField immediately, with optional submit handling.
    ///
    /// `source` borrows the model once for initialization and again on projection.
    /// `edit` receives the last pending owned value at lawful settlement, including
    /// an empty string. Several edits to one field can coalesce. Edits to distinct
    /// fields apply in declaration order before delivered button/submit handlers.
    /// No application handler runs inside a widget callback.
    /// The edit handler owns validation and may retain the prior draft instead.
    ///
    /// Required projection reads the model's current draft after a rejected edit
    /// or a value-only transfer as well as after a command. It uses
    /// [`WidgetTree::set_text_field_text`](crate::core::widget_tree::WidgetTree::set_text_field_text)
    /// to preserve caret and selection when the effective bytes match and
    /// silently replace changed text.
    ///
    /// Use [`ViewTextField::on_submit`] to attach a submit command and
    /// [`Self::on_field_error()`] to observe refused field writes.
    pub fn text_field(&mut self, source: impl for<'a> Fn(&'a M) -> &'a str + 'static, edit: impl Fn(&mut M, String) + 'static) -> ViewTextField<'_, M> {
        self.inner.children.push(Declaration::Field(Field {
            source: Box::new(source),
            edit:   Box::new(edit),
            submit: None,
        }));
        let Some(Declaration::Field(field)) = self.inner.children.last_mut() else {
            unreachable!("a field declaration was just installed");
        };
        ViewTextField { field }
    }

    /// Observes each refused field write instead of its default diagnostic.
    ///
    /// The last registration wins. The observer receives a reference to the [`ViewFieldError`]
    /// without mutable model or UI access.
    ///
    /// Field indices count only editable fields from zero in declaration order.
    /// [`ViewError::Output`](super::ViewError::Output) uses one separate zero-based
    /// sequence for dynamic labels and progress bars together, also in declaration order.
    /// With an editable field, dynamic label and progress bar declared in that order,
    /// failures use field 0, output 0 and output 1 respectively.
    ///
    /// A missing tree and other View failures still follow the
    /// [`View::on_error`](super::View::on_error) policy.
    pub fn on_field_error(&mut self, observer: impl Fn(&ViewFieldError) + 'static) {
        self.on_field_error = Some(Box::new(observer));
    }
}

/// Optional customization of an already declared ordinary TextField.
///
/// Dropping this token keeps the field. It is not a widget handle and grants
/// no mounted access or model authority.
pub struct ViewTextField<'a, M> {
    field: &'a mut Field<M>,
}

impl<M> ViewTextField<'_, M> {
    /// Maps the TextField's ordinary submit hook to a deferred application handler.
    ///
    /// Captured Enter retains the existing single-line editing policy. Pending
    /// owned edits settle before this handler. The submit hook forwards command
    /// intent without sending its text as another edit. Recovery from a refused
    /// write projects the current draft without replaying the submit handler.
    /// Omitting this mapping retains ordinary field behavior.
    pub fn on_submit(self, handler: impl Fn(&mut M) + 'static) {
        self.field.submit = Some(Box::new(handler));
    }
}

pub(super) struct Field<M> {
    source: FieldSource<M>,
    edit:   Edit<M>,
    submit: Option<Handler<M>>,
}

struct Input<M> {
    slot: ValueSlot<String>,
    edit: Edit<M>,
}

pub(super) struct FormMount<M> {
    binder:         FormBinder,
    inputs:         Vec<Input<M>>,
    on_field_error: Option<Box<FieldObserver>>,
}

impl<M> FormMount<M> {
    pub(super) fn prepare(
        &mut self,
        declaration: Field<M>,
        model: &M,
        emitter: &LocalCommandEmitter<ViewCommand>,
        handlers: &mut Vec<Handler<M>>,
    ) -> (TextField, FieldSource<M>, usize) {
        let Field { source, edit, submit } = declaration;
        let mut field = TextField::new();
        field.set_text(source(model));

        let slot = self.binder.slot::<String>();
        let writer = slot.writer();
        // SPEC-HAL-427 INV-427-EDIT: only the owned value sink crosses this
        // callback; application edit and submit handlers stay with the View.
        field.set_on_change(move |text| writer.set(text.to_owned()));

        if let Some(handler) = submit {
            let mut callback = emitter.callback(ViewCommand::Click(handlers.len()));
            field.set_on_submit(move |_| callback());
            handlers.push(handler);
        }

        let index = self.inputs.len();
        self.inputs.push(Input { slot, edit });

        (field, source, index)
    }

    pub(super) fn take_edits(&mut self, model: &mut M, cx: &ScreenContext<'_>) -> bool {
        let mut pending = Vec::new();
        self.binder.bind(cx, |binding| {
            for (index, input) in self.inputs.iter().enumerate() {
                // SPEC-HAL-427 INV-427-EDIT: these private slots are allocated
                // by this inseparable binder. WrongForm is not an empty slot.
                if let Some(value) = binding.take(&input.slot).expect("View field slot belongs to its installation's FormBinder") {
                    pending.push((index, value));
                }
            }
        });
        let transferred = !pending.is_empty();

        // End the binding borrow before invoking any application code.
        for (index, value) in pending {
            (self.inputs[index].edit)(model, value);
        }

        transferred
    }

    pub(super) fn diagnose(&self, index: usize, cause: WidgetAccessError) {
        let error = ViewFieldError { index, cause };
        if let Some(observer) = &self.on_field_error {
            observer(&error);
        } else {
            report_error(&error);
        }
    }
}
