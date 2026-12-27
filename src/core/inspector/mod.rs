//! Optional retained UI inspection (SPEC-HAL-426).
//!
//! Build with the non-default `inspector` feature. The in-app panel opens
//! with Control+Shift+I. With the panel open, U selects the current hover,
//! J and K move through the active tree, and P toggles the display preview.
//! Each of these keys uses Control+Shift. The panel leaves app focus and
//! pointer routing with their existing owners.
//!
//! A programmatic watch observes one concrete widget installation. It can
//! receive structural records without a panel. Enable the tree explicitly.
//! Move a receiver to a worker to process records away from the UI thread.
//!
//! ```
//! use halcyon::core::inspector::{InspectorObservation, PropertyOutcome};
//! use halcyon::core::widget_tree::WidgetTree;
//! use halcyon::widgets::label::Label;
//!
//! let mut tree = WidgetTree::new();
//! let node = tree.create_root(Box::new(Label::new("0")), None, 0);
//! let label = tree.widget_handle::<Label>(node)?;
//! let mut inspector = tree.inspector();
//! let watch = inspector.watch(&label)?;
//! inspector.set_enabled(true);
//! tree.set_label_text(&label, "1")?;
//!
//! let records: Vec<_> = std::iter::from_fn(|| watch.try_recv().ok()).collect();
//! assert!(records.iter().any(|record| matches!(
//!     record.observation,
//!     InspectorObservation::Property { outcome: PropertyOutcome::Changed, .. }
//! )));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Observation does not grant mutation, routing or presentation authority.
//! Invalidation, completed layout and local paint are separate facts.

mod input;
mod panel;
mod state;

pub(crate) use input::InspectorInput;
pub(crate) use panel::{PanelSnapshot, paint_panel, snapshot_panel};
pub(crate) use state::InspectorState;

use crate::{
    core::{
        layout::{Constraints, LayoutResult},
        math::RectF,
        widget::Widget,
        widget_tree::{NodeId, WidgetAccessError, WidgetHandle, WidgetMountToken, WidgetTree},
    },
    utils::id::TreeWidgetId,
    widgets::{
        label::Label,
        progress_bar::ProgressBar,
        readout::{LabelValueReadout, StatusBadge},
    },
};
use crossbeam_channel::{Receiver, TryRecvError};
use std::{
    fmt,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

/// Number of live external watches admitted per tree.
pub const WATCH_LIMIT: usize = 32;

/// Number of pending records retained independently for each watch.
pub const WATCH_CAPACITY: usize = 128;

/// Maximum number of UTF-8 bytes retained from an opted-in display string.
pub const DISPLAY_TEXT_LIMIT: usize = 96;

/// Owner-local controls for one tree, borrowed from [`WidgetTree::inspector`].
///
/// Controls are synchronous and belong to the thread owning the tree. A watch
/// receiver can outlive this borrow and be moved to another thread.
pub struct Inspector<'a> {
    tree: &'a mut WidgetTree,
}

impl<'a> Inspector<'a> {
    pub(crate) fn new(tree: &'a mut WidgetTree) -> Self {
        Self { tree }
    }

    /// Returns whether this tree currently publishes observations.
    pub fn is_enabled(&self) -> bool {
        self.tree.inspector_state.is_enabled()
    }

    /// Resumes or pauses observation for the live watches in this tree.
    ///
    /// Enabling starts headless observation. Disabling closes the panel and
    /// preserves queued events. A retired watch stays disconnected.
    /// This operation leaves frame scheduling with the application.
    pub fn set_enabled(&mut self, enabled: bool) {
        self.tree.inspector_state.set_enabled(enabled);
    }

    /// Registers a structural watch on the given concrete installation.
    ///
    /// A parent watch observes only the parent. A paused tree can accept
    /// registrations for later recording.
    ///
    /// # Errors
    ///
    /// Returns [`WatchError::Access`] for a stale, foreign or temporarily
    /// leased handle, or [`WatchError::Capacity`] if the registry is full.
    pub fn watch<W: Widget + ?Sized>(&mut self, handle: &WidgetHandle<W>) -> Result<Watch, WatchError> {
        self.register(handle, false)
    }

    /// Registers a watch that also permits bounded, public display output.
    ///
    /// The opt-in covers successful supported checked writes to ordinary
    /// labels, badges, readouts and progress bars. Text fields, images and
    /// rejected inputs carry structural results only. The watch works
    /// independently of any panel selection and other receivers.
    ///
    /// # Errors
    ///
    /// Uses the same handle and registry admission as [`Self::watch`].
    pub fn watch_values<W: Widget + ?Sized>(&mut self, handle: &WidgetHandle<W>) -> Result<Watch, WatchError> {
        self.register(handle, true)
    }

    fn register<W: Widget + ?Sized>(&mut self, handle: &WidgetHandle<W>, values: bool) -> Result<Watch, WatchError> {
        // SPEC-HAL-426 INV-426-WATCH admits the original HAL-407 mount.
        self.tree.resolve_widget(handle).map_err(WatchError::Access)?;
        self.tree.inspector_state.subscribe(handle.inspector_mount().clone(), values)
    }
}

/// Refusal to register a watch. The call leaves existing watches in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchError {
    /// The existing checked widget handle could not be resolved.
    Access(WidgetAccessError),
    /// All [`WATCH_LIMIT`] live external registrations are in use.
    Capacity,
    /// The tree exhausted its observation identities.
    OrderExhausted,
}

impl fmt::Display for WatchError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Access(error) => error.fmt(out),
            Self::Capacity => out.write_str("Inspector watch registry is full"),
            Self::OrderExhausted => out.write_str("Inspector observation identity exhausted"),
        }
    }
}

impl std::error::Error for WatchError {}

/// Nonblocking receive result when no record can be returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchReceiveError {
    /// Queue empty and the live subscription can receive more records.
    Empty,
    /// Queue drained and the concrete installation or its tree has retired.
    Disconnected,
}

#[derive(Default)]
struct DeliveryStatus {
    dropped:          AtomicU64,
    receiver_dropped: AtomicBool,
}

/// Independent bounded FIFO for one mount. The receiver is `Send`.
///
/// Receiving gives no access to the widget or tree. The stream can be drained
/// after retirement. Dropping this receiver releases its subscription capacity
/// at the next registration without affecting other watches.
pub struct Watch {
    receiver: Receiver<InspectorEvent>,
    status:   Arc<DeliveryStatus>,
}

impl Watch {
    /// Takes the oldest queued record or reports empty/disconnected immediately.
    pub fn try_recv(&self) -> Result<InspectorEvent, WatchReceiveError> {
        self.receiver.try_recv().map_err(|error| match error {
            TryRecvError::Empty => WatchReceiveError::Empty,
            TryRecvError::Disconnected => WatchReceiveError::Disconnected,
        })
    }

    /// Returns the cumulative number of new records dropped on this full queue.
    ///
    /// The count is available even when no further events arrive. It saturates
    /// at `u64::MAX`.
    pub fn dropped(&self) -> u64 {
        self.status.dropped.load(Ordering::Relaxed)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.status.receiver_dropped.store(true, Ordering::Release);
    }
}

/// Identity of one installation within its originating tree.
///
/// Observe this together with its tree's stream. Detached records hold only
/// these values. They cannot resolve a widget, even within that tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectorTarget {
    /// Tree-owned widget identity, which can survive widget replacement.
    pub widget_id:        TreeWidgetId,
    /// Concrete mount generation, which changes on replacement and slot reuse.
    pub mount_generation: u64,
}

/// One bounded observation from a framework owner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InspectorEvent {
    /// Tree-local publication order. Gaps are permitted.
    pub sequence:    u64,
    /// The original concrete installation observed.
    pub target:      InspectorTarget,
    /// The observed operation, result or delivered work.
    pub observation: InspectorObservation,
    /// The containing local command callback, if applicable.
    pub work:        Option<InspectorWork>,
    /// Stored display output from a successful supported checked write, if opted in.
    pub display:     Option<DisplayValue>,
}

/// Distinct facts from the actual mutation, command, layout and paint owners.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InspectorObservation {
    /// One attempted checked property write to the watched installation.
    Property {
        /// Checked operation that was called.
        property: InspectorProperty,
        /// The checked result returned to its caller.
        outcome:  PropertyOutcome,
    },
    /// Actual invalidations applied by the common checked update owner.
    Invalidation(InspectorInvalidation),
    /// The containing callback's normal return for a touched watch.
    ///
    /// This describes projection, independently of transaction success.
    WorkFinished(WorkOutcome),
    /// Fresh layout delivery. Cached reuse emits no layout record.
    Layout {
        /// Constraints actually passed to the widget.
        constraints: Constraints,
        /// Result returned by that layout callback.
        result:      LayoutResult,
    },
    /// Fresh retained local painting. This establishes local scene generation.
    LocalPaint {
        /// Paint rectangle supplied to the widget, before enclosing composition.
        rect: RectF,
    },
}

/// The supported checked property operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorProperty {
    /// Label display text.
    LabelText,
    /// Image view content binding.
    ImageViewContent,
    /// Text field document replacement. Contents are private.
    TextFieldText,
    /// Status badge display text.
    StatusBadgeText,
    /// Label portion of a label/value readout.
    ReadoutLabel,
    /// Value portion of a label/value readout.
    ReadoutValue,
    /// Effective determinate progress value.
    ProgressValue,
}

/// Actual completion of the checked property call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropertyOutcome {
    /// The owner accepted and changed the effective property.
    Changed,
    /// The owner accepted an equal effective value.
    Unchanged,
    /// The checked owner refused the attempt.
    Rejected,
}

/// Applied checked invalidations. A layout effect already includes paint in
/// its scope. These flags describe the normalized calls, independent of prior dirtiness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectorInvalidation {
    /// Local paint invalidation.
    pub paint:          bool,
    /// Local layout invalidation with its ordinary upward dependencies.
    pub layout:         bool,
    /// Subtree paint invalidation.
    pub paint_subtree:  bool,
    /// Subtree layout invalidation.
    pub layout_subtree: bool,
}

/// Identification of a local command callback in this tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectorWork {
    /// Tree-local work identifier.
    pub id:     u64,
    /// Whether a command was delivered or only its projection was retried.
    pub kind:   WorkKind,
    /// The actual projection policy in effect.
    pub policy: WorkPolicy,
}

/// Local command work offered by the real checkpoint owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkKind {
    /// Original delivery with an application-owned payload.
    Command,
    /// An outstanding projection retried without reduction.
    ProjectOnly,
}

/// Local command projection policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkPolicy {
    /// Required projection underlying dependent input.
    Required,
    /// Independent presentation readout.
    Readout,
}

/// The normal callback result. A panic produces no such completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkOutcome {
    /// The callback reported a current projection.
    Complete,
    /// The callback reported a refused projection.
    Refused,
}

impl From<crate::model::local_commands::LocalCommandProjection> for WorkOutcome {
    fn from(outcome: crate::model::local_commands::LocalCommandProjection) -> Self {
        use crate::model::local_commands::LocalCommandProjection;
        match outcome {
            LocalCommandProjection::Complete => Self::Complete,
            LocalCommandProjection::Refused => Self::Refused,
        }
    }
}

/// Deliberately opted-in stored display output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DisplayValue {
    /// Bounded UTF-8 text from an ordinary supported display widget.
    Text(DisplayText),
    /// The effective stored progress scalar after owner admission and clamping.
    Progress(f32),
}

/// A bounded UTF-8 prefix. Use [`Self::is_truncated`] to display an omission mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayText {
    bytes:     [u8; DISPLAY_TEXT_LIMIT],
    len:       u8,
    truncated: bool,
}

impl DisplayText {
    fn new(text: &str) -> Self {
        let mut len = text.len().min(DISPLAY_TEXT_LIMIT);
        while !text.is_char_boundary(len) {
            len -= 1;
        }

        let mut bytes = [0; DISPLAY_TEXT_LIMIT];
        bytes[..len].copy_from_slice(&text.as_bytes()[..len]);
        Self {
            bytes,
            len: len as u8,
            truncated: len < text.len(),
        }
    }

    /// Returns the retained valid UTF-8 prefix.
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).expect("Inspector stores only a validated UTF-8 prefix")
    }

    /// Returns whether the source had bytes beyond the retained prefix.
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }
}

// SPEC-HAL-426 INV-426-DATA restricts previews to stored output of these built-in displays.
fn display_for(tree: &WidgetTree, node: NodeId, property: Option<InspectorProperty>) -> Option<DisplayValue> {
    let node = tree.node(node)?;
    if node.composite_editor_child || node.widget_layout_lease {
        return None;
    }

    // Widget's Any supertrait lets this read admitted built-ins without invoking an application downcast hook.
    let widget: &dyn std::any::Any = node.widget.as_ref();
    use InspectorProperty::*;
    let text = match property {
        Some(LabelText) => &widget.downcast_ref::<Label>()?.text,
        Some(StatusBadgeText) => widget.downcast_ref::<StatusBadge>()?.text(),
        Some(ReadoutLabel) => widget.downcast_ref::<LabelValueReadout>()?.label(),
        Some(ReadoutValue) => widget.downcast_ref::<LabelValueReadout>()?.value(),
        Some(ProgressValue) => return Some(DisplayValue::Progress(widget.downcast_ref::<ProgressBar>()?.value())),
        Some(TextFieldText | ImageViewContent) => return None,
        None => {
            if let Some(progress) = widget.downcast_ref::<ProgressBar>() {
                return Some(DisplayValue::Progress(progress.value()));
            }
            if let Some(label) = widget.downcast_ref::<Label>() {
                &label.text
            } else if let Some(badge) = widget.downcast_ref::<StatusBadge>() {
                badge.text()
            } else {
                widget.downcast_ref::<LabelValueReadout>()?.value()
            }
        }
    };

    Some(DisplayValue::Text(DisplayText::new(text)))
}

pub(crate) fn observe_property(tree: &WidgetTree, mount: &WidgetMountToken, property: InspectorProperty, result: &Result<bool, WidgetAccessError>) {
    let inspector = &tree.inspector_state;
    if !inspector.is_enabled() || !tree.owns_mount_tree(mount) || !mount.is_live() {
        return;
    }

    // SPEC-HAL-426 INV-426-PROPERTY reports the checked result without redoing admission or comparison.
    let target = mount.inspector_target();
    let outcome = match result {
        Ok(true) => PropertyOutcome::Changed,
        Ok(false) => PropertyOutcome::Unchanged,
        Err(_) => PropertyOutcome::Rejected,
    };
    let display =
        if result.is_ok() && !matches!(property, InspectorProperty::TextFieldText | InspectorProperty::ImageViewContent) && inspector.wants_display(target) {
            tree.find_node_by_widget_id(mount.owner())
                .and_then(|node| display_for(tree, node, Some(property)))
        } else {
            None
        };

    inspector.record(target, || InspectorObservation::Property { property, outcome }, display);
}
