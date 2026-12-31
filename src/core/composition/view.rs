//! Declarative composition through the existing Screen and local-command owners.

#![deny(missing_docs, rustdoc::broken_intra_doc_links)]

use super::{MountError, check_mount_phase, try_mount_flex, widget};
use crate::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext, local_commands::ProjectionPolicy},
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle},
    },
    model::local_commands::{
        LocalCommandAdmission, LocalCommandBindError, LocalCommandEmitter, LocalCommandProjection, LocalCommandRefusal, LocalCommandReport,
        LocalCommandSettleError, LocalCommands,
    },
    widgets::{button::Button, flex::Flex, label::Label, progress_bar::ProgressBar},
};
use std::{any::Any, borrow::Cow, fmt::Display, mem};

mod form;
pub use form::{ViewFieldError, ViewFormBuilder, ViewTextField};

enum Recipe<M> {
    Standard(Box<dyn Fn(&mut ViewBuilder<M>)>),
    Form(Box<dyn Fn(&mut ViewFormBuilder<M>)>),
}

type Handler<M> = Box<dyn Fn(&mut M)>;
type TextSource<M> = Box<dyn Fn(&M) -> Cow<'static, str>>;
type ProgressSource<M> = Box<dyn Fn(&M) -> f32>;
type ErrorObserver = dyn Fn(&ViewError);
type CommandFailure<M> = dyn Fn(&mut M, &LocalCommandReport);

/// An ordinary Screen or explicitly mounted component with owned state (SPEC-HAL-427).
///
/// The recipe describes a real Flex and its children once per mount. The
/// enclosing Screen settles button and form-submit activations. Forms transfer
/// pending edits before those handlers. Delivered commands, value-only transfers,
/// explicit refresh and offered recovery project the current state to the declared
/// fields and outputs. Output sources are repeatable reads and may run even when
/// their effective values are already current.
///
/// ```no_run
/// use halcyon::prelude::*;
///
/// #[derive(Default)]
/// struct Counter {
///     clicks: u64,
///     full:   bool,
/// }
///
/// impl Counter {
///     fn increment(&mut self) {
///         match self.clicks.checked_add(1) {
///             Some(next) => self.clicks = next,
///             None => self.full = true,
///         }
///     }
///
///     fn text(&self) -> String {
///         if self.full {
///             return format!("Clicks: {} — Count limit reached", self.clicks);
///         }
///
///         format!("Clicks: {}", self.clicks)
///     }
/// }
///
/// fn main() {
///     let counter = View::new(Counter::default(), |view| {
///         view.button("Click me").on_click(Counter::increment);
///         view.label(Counter::text);
///     });
///
///     App::new(AppConfig::new("Counter").with_size(440.0, 260.0)).run(counter);
/// }
/// ```
///
/// Text sources can use a fixed displayable result, a method or owned formatting.
/// The model needs no framework trait or Clone implementation.
///
/// ```
/// use halcyon::prelude::*;
///
/// struct Count { clicks: u64 }
/// impl Count {
///     fn text(&self) -> String { format!("Clicks: {}", self.clicks) }
/// }
///
/// let _view = View::new(Count { clicks: 7 }, |view| {
///     view.label(|vm| vm.clicks);
///     view.label(Count::text);
///     view.label(|vm| format!("Clicks: {}", vm.clicks));
/// });
/// ```
pub struct View<M> {
    model:              M,
    describe:           Recipe<M>,
    policy:             ProjectionPolicy,
    mounted:            Option<InstalledView<M>>,
    on_mount:           Option<Box<dyn Fn(ViewNotifier)>>,
    on_error:           Option<Box<ErrorObserver>>,
    on_command_failure: Option<Box<CommandFailure<M>>>,
}

impl<M: 'static> View<M> {
    /// Creates a view whose dynamic outputs are independent readouts.
    ///
    /// An output refusal leaves the readout awaiting a genuine recovery
    /// opportunity while ordinary input and command delivery can continue.
    pub fn new(model: M, describe: impl Fn(&mut ViewBuilder<M>) + 'static) -> Self {
        Self::with_policy(model, Recipe::Standard(Box::new(describe)), ProjectionPolicy::Readout)
    }

    /// Creates a view whose output is required for subsequent input.
    ///
    /// Use this policy when any output in the view is an input dependency.
    /// A refusal retains the existing required checkpoint fence until recovery.
    pub fn required(model: M, describe: impl Fn(&mut ViewBuilder<M>) + 'static) -> Self {
        Self::with_policy(model, Recipe::Standard(Box::new(describe)), ProjectionPolicy::Required)
    }

    /// Creates an editable form with Required projection (SPEC-HAL-427 §8).
    ///
    /// Declare borrowed field sources and owned edit handlers once. The View
    /// transfers pending edits before delivered commands and projects current
    /// fields and outputs through the existing checked owners. A refusal keeps
    /// the required input fence; recovery does not repeat edits or submission.
    /// The description runs once per construction, not on ordinary edits.
    ///
    /// ```no_run
    /// use halcyon::prelude::*;
    ///
    /// #[derive(Default)]
    /// struct Message {
    ///     draft: String,
    ///     sent:  String,
    /// }
    ///
    /// impl Message {
    ///     fn submit(&mut self) {
    ///         self.sent.clone_from(&self.draft);
    ///     }
    /// }
    ///
    /// fn main() {
    ///     let editor = View::form(Message::default(), |view| {
    ///         view.layout(Flex::column().with_padding(EdgeInsets::all(20.0)).with_spacing(8.0));
    ///         view.text("Message");
    ///         view.text_field(|m| &m.draft, |m, text| m.draft = text).on_submit(Message::submit);
    ///         view.button("Submit").on_click(Message::submit);
    ///         view.button("Clear").on_click(|m| m.draft.clear());
    ///         view.label(|m| format!("Draft: {}", m.draft));
    ///         view.label(|m| format!("Submitted: {}", m.sent));
    ///     });
    ///
    ///     App::new(AppConfig::new("Message").with_size(440.0, 360.0)).run(editor);
    /// }
    /// ```
    ///
    /// An ordinary readout builder cannot acquire an editable field.
    ///
    /// ```compile_fail
    /// use halcyon::prelude::*;
    /// let _readout = View::<String>::new(String::new(), |view| {
    ///     view.text_field(|model| model.as_str(), |model, text| *model = text);
    /// });
    /// ```
    pub fn form(model: M, describe: impl Fn(&mut ViewFormBuilder<M>) + 'static) -> Self {
        Self::with_policy(model, Recipe::Form(Box::new(describe)), ProjectionPolicy::Required)
    }

    fn with_policy(model: M, describe: Recipe<M>, policy: ProjectionPolicy) -> Self {
        Self {
            model,
            describe,
            policy,
            mounted: None,
            on_mount: None,
            on_error: None,
            on_command_failure: None,
        }
    }

    /// Publishes a fresh weak notifier after each successful installation.
    ///
    /// The callback may keep that notifier at the application's UI owner.
    /// Removing the mounted root retires notifications from that installation.
    /// A subsequent construction publishes a different notifier.
    pub fn on_mount(mut self, callback: impl Fn(ViewNotifier) + 'static) -> Self {
        self.on_mount = Some(Box::new(callback));
        self
    }

    /// Observes failures reported as [`ViewError`].
    ///
    /// An installed observer receives each ViewError in place of the default
    /// diagnostic. Otherwise the View emits an enabled tracing warning, or
    /// reports to native stderr or the browser console. Checked field write
    /// failures use [`ViewFormBuilder::on_field_error`]. The observer receives
    /// no model or widget mutation capability.
    pub fn on_error(mut self, observer: impl Fn(&ViewError) + 'static) -> Self {
        self.on_error = Some(Box::new(observer));
        self
    }

    /// Responds to a failing command receipt at live settlement.
    ///
    /// The callback can store feedback in the model for its normal outputs.
    /// A projection refusal alone does not call it. If projection is already
    /// outstanding, feedback is included when ordinary recovery or delivery
    /// can project the view. Receipts are consumed once per settlement.
    pub fn on_command_failure(mut self, handler: impl Fn(&mut M, &LocalCommandReport) + 'static) -> Self {
        self.on_command_failure = Some(Box::new(handler));
        self
    }

    /// Installs this view under a checked Flex in the containing Screen's construction.
    ///
    /// The containing Screen must forward [`flush_pending_actions`](Screen::flush_pending_actions)
    /// once to each participating view. The returned handle identifies the new
    /// Flex. The tree owns its lifetime and subtree removal remains explicit.
    ///
    /// # Errors
    ///
    /// Returns the original phase, parent access, binding or installation
    /// refusal. Mounting the same live instance again returns
    /// [`ViewMountError::AlreadyMounted`]. A returned construction error
    /// cleans up only the candidate.
    pub fn mount_under(&mut self, cx: &mut ScreenFrameContext<'_>, parent: &WidgetHandle<Flex>) -> Result<WidgetHandle<Flex>, ViewMountError> {
        check_mount_phase()?;
        let parent = cx.tree.resolve_widget_for_mutation(parent).map_err(ViewMountError::Access)?;
        self.install(cx, parent)
    }

    fn install(&mut self, cx: &mut ScreenFrameContext<'_>, parent: NodeId) -> Result<WidgetHandle<Flex>, ViewMountError> {
        if self.mounted.as_ref().is_some_and(|mount| !mount.commands.scope().is_retired()) {
            return Err(ViewMountError::AlreadyMounted);
        }

        // SPEC-HAL-427 INV-427-MOUNT admits the actual construction parent
        // before any application recipe or initial source runs.
        cx.validate_view_parent(parent)?;

        let mut builder = ViewBuilder {
            layout:   Flex::column(),
            children: Vec::new(),
        };
        let mut form = match &self.describe {
            Recipe::Standard(describe) => {
                describe(&mut builder);
                None
            }
            Recipe::Form(describe) => {
                let mut form = ViewFormBuilder::new(builder);
                describe(&mut form);
                let (declarations, mounted_form) = form.finish();
                builder = declarations;
                Some(mounted_form)
            }
        };

        let app = &mut *cx.app;
        let model = &self.model;
        let (root, mount, emitter) = try_mount_flex(cx.tree, parent, builder.layout, |scope, root| {
            let mut commands = LocalCommands::new();
            let emitter = ScreenFrameContext {
                app,
                tree: &mut *scope.tree,
                parent_node: parent,
            }
            .bind_local_commands_to(&mut commands, &root)?;
            let mut handlers = Vec::new();
            let mut outputs = Vec::new();

            for child in builder.children {
                match child {
                    Declaration::Text(caption) => scope.mount(widget(Label::new(caption)))?,
                    Declaration::Button(caption, handler) => {
                        // SPEC-HAL-427 INV-427-DELIVERY captures only this weak
                        // intake and a mapping index fixed for the mount.
                        let callback = emitter.callback(ViewCommand::Click(handlers.len()));
                        scope.mount(widget(Button::with_text(caption).on_click(callback)))?;
                        handlers.push(handler);
                    }
                    Declaration::Label(source) => {
                        let handle = scope.mount(widget(Label::new(source(model).into_owned())).capture())?;
                        outputs.push(Output::Label(handle, source));
                    }
                    Declaration::Progress(source) => {
                        let handle = scope.mount(widget(ProgressBar::new().with_value(source(model))).capture())?;
                        outputs.push(Output::Progress(handle, source));
                    }
                    Declaration::Field(declaration) => {
                        let (field, source, index) =
                            form.as_mut()
                                .expect("only a form recipe can declare fields")
                                .prepare(declaration, model, &emitter, &mut handlers);
                        let handle = scope.mount(widget(field).capture())?;
                        outputs.push(Output::Field(handle, source, index));
                    }
                }
            }

            Ok::<_, ViewMountError>((
                root,
                InstalledView {
                    commands,
                    handlers,
                    outputs,
                    form,
                },
                emitter,
            ))
        })?;

        self.mounted = Some(mount);

        if let Some(callback) = &self.on_mount {
            callback(ViewNotifier { emitter });
        }

        Ok(root)
    }
}

impl<M: 'static> Screen for View<M> {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        self.install(cx, cx.parent_node).expect("View Screen must construct one root");
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(mount) = &mut self.mounted else {
            return;
        };

        let on_error = self.on_error.as_deref();
        let scope = mount.commands.scope();

        // SPEC-HAL-427 INV-427-EDIT: an invalid, repeated, suspended or blocked
        // settlement cannot drain values before their original scope is eligible.
        let transferred = if let Some(form) = &mut mount.form {
            if cx.app.local_commands.validate_settlement(&scope).is_ok() && !scope.visited.get() && !scope.is_retired() && !scope.projection_outstanding() {
                form.take_edits(&mut self.model, cx)
            } else {
                false
            }
        } else {
            false
        };

        let mut projected = false;
        let reduce = |model: &mut M, command| {
            if let ViewCommand::Click(index) = command {
                mount.handlers[index](model);
            }
        };
        let project = |model: &mut M, cx: &mut ScreenContext<'_>| {
            projected = true;
            project_outputs(model, &mount.outputs, mount.form.as_ref(), on_error, cx)
        };

        let settled = match self.policy {
            ProjectionPolicy::Readout => mount.commands.settle_readout_with(cx, &mut self.model, reduce, project),
            ProjectionPolicy::Required => mount.commands.settle_with(cx, &mut self.model, reduce, project),
        };

        let receipt = match settled {
            Ok(settlement) => settlement.report,
            Err(LocalCommandSettleError::Suspended) => return,
            Err(error) => {
                diagnose(on_error, ViewError::Settlement(error));
                return;
            }
        };

        let scope = mount.commands.scope();
        let mut feedback_pending = false;
        if receipt.has_failures_other_than_ineligibility() {
            diagnose(on_error, ViewError::CommandReport(receipt));
            if let Some(feedback) = &self.on_command_failure
                && !scope.is_retired()
            {
                feedback(&mut self.model, &receipt);
                feedback_pending = true;
            }
        }

        // SPEC-HAL-427 INV-427-FORM-PROJECTION covers a value-only transfer once, coalescing new receipt feedback.
        // SPEC-HAL-427 INV-427-ERROR leaves outstanding output for ordinary recovery; an eligible pass can present new receipt feedback.
        // SPEC-HAL-427 INV-427-FORM-RECOVERY forbids retrying a refused pass here.
        if ((transferred && !projected) || feedback_pending) && !scope.projection_outstanding() && scope.admission().is_ok() {
            let outcome = project_outputs(&self.model, &mount.outputs, mount.form.as_ref(), on_error, cx);
            scope.record_projection(self.policy, outcome);
        }
    }
}

/// The ordered controls declared during a view's current construction.
///
/// Sources and handlers stay with the view. The installed widgets belong to
/// the tree. Replacing the layout configuration keeps declaration order.
pub struct ViewBuilder<M> {
    layout:   Flex,
    children: Vec<Declaration<M>>,
}

impl<M> ViewBuilder<M> {
    /// Sets the root Flex configuration. The last call wins.
    pub fn layout(&mut self, layout: Flex) {
        self.layout = layout;
    }

    /// Declares a literal Label whose caption has no recurring source.
    pub fn text(&mut self, caption: impl Into<String>) {
        self.children.push(Declaration::Text(caption.into()));
    }

    /// Starts a Button declaration. Complete it with [`ViewButton::on_click`].
    pub fn button(&mut self, caption: impl Into<String>) -> ViewButton<'_, M> {
        ViewButton {
            builder: self,
            caption: caption.into(),
        }
    }

    /// Declares a Label source with one fixed `T: Display + 'static` result type. It runs once at
    /// installation and on eligible passes. Use an owned `String` for borrowed model text or `&'static str` for a fixed choice.
    /// Formatting or derivation can run again before the checked byte comparison, even for equal text.
    /// [`set_label_text`](crate::core::widget_tree::WidgetTree::set_label_text) moves the buffer or copies borrowed text on change.
    /// Share a costly calculation across outputs with [`Memoized::map`](super::Memoized::map).
    pub fn label<T: Display + 'static>(&mut self, source: impl Fn(&M) -> T + 'static) {
        self.children.push(Declaration::Label(Box::new(move |model| display_text(source(model)))));
    }

    /// Declares an `f32` source for a determinate ProgressBar, read at installation and on eligible projection passes.
    /// [`set_progress_value`](crate::core::widget_tree::WidgetTree::set_progress_value) applies the `0..=1` clamp
    /// before comparison. A change invalidates only paint. See [`Memoized::map`](super::Memoized::map) for shared computation.
    pub fn progress(&mut self, source: impl Fn(&M) -> f32 + 'static) {
        self.children.push(Declaration::Progress(Box::new(source)));
    }
}

/// A Button declaration awaiting its click handler.
#[must_use = "call on_click to declare the button"]
pub struct ViewButton<'a, M> {
    builder: &'a mut ViewBuilder<M>,
    caption: String,
}

impl<M> ViewButton<'_, M> {
    /// Declares the Button. Its handler runs on delivery at the ordinary checkpoint.
    pub fn on_click(self, handler: impl Fn(&mut M) + 'static) {
        self.builder.children.push(Declaration::Button(self.caption, Box::new(handler)));
    }
}

/// A cloneable UI-local refresh capability for the original mounted view.
///
/// It holds the weak local-command emitter. It supplies no model access and
/// does not keep the receiving view, App or widget mount alive.
#[derive(Clone)]
pub struct ViewNotifier {
    emitter: LocalCommandEmitter<ViewCommand>,
}

impl ViewNotifier {
    /// Queues a read of the latest state through the existing bounded intake.
    ///
    /// An admitted refresh runs no button handler. A failed owner notification
    /// after admission still returns [`LocalCommandAdmission::QueuedNotificationUnavailable`].
    ///
    /// # Errors
    ///
    /// Returns the original [`LocalCommandRefusal`], including retirement of
    /// this mount. A notifier never follows a remount.
    pub fn refresh(&self) -> Result<LocalCommandAdmission, LocalCommandRefusal> {
        self.emitter.try_emit(ViewCommand::Refresh).map_err(|error| error.reason)
    }
}

/// Why a view failed to mount under its intended construction owner.
#[derive(Debug, thiserror::Error)]
pub enum ViewMountError {
    /// The construction phase does not admit a mount.
    #[error("view mounting requires the containing Screen's construction phase")]
    WrongPhase,

    /// This instance already has a live installation.
    #[error("view already has a live mount")]
    AlreadyMounted,

    /// The checked Flex parent could not be accessed.
    #[error("view parent: {0}")]
    Access(#[source] WidgetAccessError),

    /// The containing owner could not admit the view's local command binding.
    #[error("view command binding: {0}")]
    Binding(#[source] LocalCommandBindError),

    /// The ordinary composition owner could not install this candidate.
    #[error("view installation: {0}")]
    Installation(#[source] MountError),
}

impl From<MountError> for ViewMountError {
    fn from(error: MountError) -> Self {
        match error {
            MountError::WrongPhase => Self::WrongPhase,
            error => Self::Installation(error),
        }
    }
}

impl From<LocalCommandBindError> for ViewMountError {
    fn from(error: LocalCommandBindError) -> Self {
        match error {
            LocalCommandBindError::WrongPhase => Self::WrongPhase,
            error => Self::Binding(error),
        }
    }
}

/// A dynamic output declared by a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewOutputKind {
    /// Ordinary Label text.
    Label,

    /// Determinate ProgressBar value.
    Progress,
}

/// A typed failure observed while settling or projecting a view.
#[derive(Debug, thiserror::Error)]
pub enum ViewError {
    /// The original bounded command receipt contains failures.
    #[error("view command report: {0:?}")]
    CommandReport(LocalCommandReport),

    /// This call did not have the receiver's required settlement authority.
    #[error("view settlement: {0}")]
    Settlement(#[source] LocalCommandSettleError),

    /// This projection call did not supply a live tree.
    #[error("view projection has no live widget tree")]
    TreeUnavailable,

    /// One output's checked write was refused.
    #[error("view {kind:?} output {index}: {cause}")]
    Output {
        /// Zero-based index among Label and Progress outputs in declaration order.
        /// Editable fields have their own [`ViewFieldError::index`].
        index: usize,

        /// The property owner's output kind.
        kind: ViewOutputKind,

        /// The original typed access error.
        #[source]
        cause: WidgetAccessError,
    },
}

#[derive(Clone, Copy)]
enum ViewCommand {
    Click(usize),
    Refresh,
}

enum Declaration<M> {
    Text(String),
    Button(String, Handler<M>),
    Label(TextSource<M>),
    Progress(ProgressSource<M>),
    Field(form::Field<M>),
}

enum Output<M> {
    Label(WidgetHandle<Label>, TextSource<M>),
    Progress(WidgetHandle<ProgressBar>, ProgressSource<M>),
    Field(WidgetHandle<crate::widgets::text_field::TextField>, form::FieldSource<M>, usize),
}

struct InstalledView<M> {
    commands: LocalCommands<ViewCommand>,
    handlers: Vec<Handler<M>>,
    outputs:  Vec<Output<M>>,
    form:     Option<form::FormMount<M>>,
}

fn project_outputs<M>(
    model: &M,
    outputs: &[Output<M>],
    form: Option<&form::FormMount<M>>,
    on_error: Option<&ErrorObserver>,
    cx: &mut ScreenContext<'_>,
) -> LocalCommandProjection {
    let Some(tree) = cx.tree.as_deref_mut() else {
        diagnose(on_error, ViewError::TreeUnavailable);
        return LocalCommandProjection::Refused;
    };

    let mut outcome = LocalCommandProjection::Complete;
    let mut index = 0;

    for output in outputs {
        let (kind, result) = match output {
            Output::Label(handle, source) => (ViewOutputKind::Label, tree.set_label_text(handle, source(model))),
            Output::Progress(handle, source) => (ViewOutputKind::Progress, tree.set_progress_value(handle, source(model))),
            Output::Field(handle, source, field_index) => {
                if let Err(cause) = tree.set_text_field_text(handle, source(model)) {
                    outcome = LocalCommandProjection::Refused;
                    form.expect("a field output belongs to its form installation").diagnose(*field_index, cause);
                }

                // SPEC-HAL-427 §8. Fields use their own indices, so only labels and progress bars advance the shared index.
                continue;
            }
        };

        // SPEC-HAL-427 INV-427-RECOVER preserves both successful effects and
        // another output's original refusal during this pass.
        if let Err(cause) = result {
            outcome = LocalCommandProjection::Refused;
            diagnose(on_error, ViewError::Output { index, kind, cause });
        }

        index += 1;
    }

    outcome
}

fn diagnose(observer: Option<&ErrorObserver>, error: ViewError) {
    if let Some(observer) = observer {
        observer(&error);
    } else {
        report_error(&error);
    }
}

fn report_error(error: &dyn Display) {
    if tracing::enabled!(target: "halcyon::core::composition::view", tracing::Level::WARN) {
        tracing::warn!(target: "halcyon::core::composition::view", %error, "View operation failed");
    } else {
        // SPEC-HAL-427 INV-427-ERROR keeps reports visible when an ordinary
        // application has no tracing subscriber.
        let message = format!("Halcyon View operation failed: {error}");
        #[cfg(target_arch = "wasm32")]
        web_sys::console::warn_1(&message.into());
        #[cfg(not(target_arch = "wasm32"))]
        eprintln!("{message}");
    }
}

fn display_text<T: Display + 'static>(mut value: T) -> Cow<'static, str> {
    // SPEC-HAL-425 INV-425-PERF: preserve owned buffers and static borrows
    // for the checked text setter (SPEC-HAL-407 §§13, 15).
    let erased = &mut value as &mut dyn Any;
    if let Some(text) = erased.downcast_mut::<String>() {
        return Cow::Owned(mem::take(text));
    }

    if let Some(text) = erased.downcast_ref::<&'static str>() {
        return Cow::Borrowed(*text);
    }

    Cow::Owned(value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::widget_tree::WidgetTree;
    use std::cell::RefCell;

    #[test]
    fn view_label_preserves_owned_buffer_and_borrowed_static_text() {
        const CAPTION: &str = "The next caption";
        let text = CAPTION.to_owned();
        let pointer = text.as_ptr();
        let storage = RefCell::new(Some(text));
        let mut builder = ViewBuilder {
            layout:   Flex::column(),
            children: Vec::new(),
        };
        builder.label(move |_: &()| storage.borrow_mut().take().unwrap());
        builder.label(|_| CAPTION);
        let mut sources = builder.children.into_iter();
        let Declaration::Label(owned) = sources.next().unwrap() else {
            panic!("expected an owned label source");
        };
        let Declaration::Label(borrowed) = sources.next().unwrap() else {
            panic!("expected a static label source");
        };

        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Label::new("Previous caption")), None, 0);
        let label = tree.widget_handle::<Label>(root).unwrap();
        let owned = owned(&());
        assert!(matches!(&owned, Cow::Owned(text) if text.as_ptr() == pointer));
        assert_eq!(tree.set_label_text(&label, owned), Ok(true));
        assert_eq!(tree.read_widget(&label, |label| label.text.as_ptr()), Ok(pointer));

        let borrowed = borrowed(&());
        assert!(matches!(borrowed, Cow::Borrowed(CAPTION)));
        assert_eq!(tree.set_label_text(&label, borrowed), Ok(false));
        assert_eq!(tree.read_widget(&label, |label| label.text.as_ptr()), Ok(pointer));
    }
}
