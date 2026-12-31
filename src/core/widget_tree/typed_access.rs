//! HAL-407: scoped application access to the existing concrete mount owner.
//! Handles retain identity metadata only; WidgetTree still owns every Widget.
//!
//! Checked retained-property projections (HAL-407 sections 15–16) admit the exact
//! mount before conversion, compare the effective property and collect its effect.
//! The application owns formatting and projection time; these operations neither
//! fabricate input nor request a frame.
//!
//! Existing [`WidgetTree::set_label_text`], [`WidgetTree::set_text_field_text`] and
//! [`WidgetTree::set_image_view_content`] keep their property policies. Compact
//! readouts add [`WidgetTree::set_status_badge_text`], [`WidgetTree::set_readout_label`]
//! and [`WidgetTree::set_readout_value`]; [`WidgetTree::set_progress_value`] handles
//! determinate progress. Their effect table is public on [`WidgetTree`].

use super::{NodeId, WidgetMountToken, WidgetNode, WidgetTree};
use crate::{
    core::widget::Widget,
    widgets::{
        image_view::{ContentChange, ImageContent, ImageView},
        label::Label,
        progress_bar::ProgressBar,
        readout::{LabelValueReadout, StatusBadge},
        split_pane::{SplitPane, SplitPanePlacement, SplitPanePlacementError},
        text_field::TextField,
    },
};
use std::{
    any::{TypeId, type_name},
    borrow::Cow,
    fmt,
    hash::{Hash, Hasher},
    marker::PhantomData,
    sync::Arc,
};

/// Identity of one concrete tree-owned widget installation (HAL-407).
///
/// Capture immediately after installation with [`WidgetTree::widget_handle`].
/// Cloning or dropping this metadata neither owns nor keeps a widget alive.
/// Removal, tree destruction and genuine replacement permanently retire it,
/// including replacement with the same Rust type. Reflow and an exact engine
/// layout lease/restore preserve it. There is no implicit successor lookup.
///
/// Handles are invariant in `W`, not `Copy`, and implement Clone/Eq/Hash and
/// Send/Sync independently of `W`. Sending identity to a worker grants no tree
/// access; apply owned results at the UI owner's lawful settlement boundary,
/// after also checking application request/session relevance.
///
/// Use [`WidgetTree::set_label_text`] for ordinary label text. An admitted equal write adds no invalidation.
/// For a custom change, use [`WidgetTree::update_widget`] to report effects explicitly, as in this example.
///
/// ```
/// use halcyon::core::widget_tree::{WidgetAccessError, WidgetTree};
/// use halcyon::widgets::label::Label;
/// let mut tree = WidgetTree::new();
/// let node = tree.create_root(Box::new(Label::new("Before")), None, 0);
/// let status = tree.widget_handle::<Label>(node)?;
/// tree.update_widget(&status, |label, effects| {
///     effects.invalidate_layout();
///     label.set_text("After");
/// })?;
/// assert_eq!(tree.read_widget(&status, |label| label.text.clone())?, "After");
/// # Ok::<(), WidgetAccessError>(())
/// ```
///
/// A concrete handle cannot be substituted for another widget type:
///
/// ```compile_fail
/// use halcyon::core::widget_tree::WidgetHandle;
/// use halcyon::widgets::{button::Button, label::Label};
/// fn hal407_wrong_type(label: WidgetHandle<Label>) -> WidgetHandle<Button> {
///     label
/// }
/// ```
///
/// A recyclable node slot cannot manufacture a handle:
///
/// ```compile_fail
/// use halcyon::core::widget_tree::{NodeId, WidgetHandle};
/// use halcyon::widgets::label::Label;
/// let handle = WidgetHandle::<Label>::from(NodeId(0));
/// ```
///
/// A read cannot return a borrow into the widget:
///
/// ```compile_fail
/// use halcyon::core::widget_tree::{WidgetHandle, WidgetTree};
/// use halcyon::widgets::label::Label;
/// fn hal407_escape_read(tree: &WidgetTree, handle: &WidgetHandle<Label>) {
///     let escaped = tree.read_widget(handle, |label| &label.text);
/// }
/// ```
///
/// Neither the mutable widget borrow nor the effect collector can escape:
///
/// ```compile_fail
/// use halcyon::core::widget_tree::{WidgetHandle, WidgetTree};
/// use halcyon::widgets::label::Label;
/// fn hal407_escape_update(tree: &mut WidgetTree, handle: &WidgetHandle<Label>) {
///     let escaped = tree.update_widget(handle, |label, _effects| label);
/// }
/// ```
///
/// ```compile_fail
/// use halcyon::core::widget_tree::{WidgetHandle, WidgetTree};
/// use halcyon::widgets::label::Label;
/// fn hal407_escape_effects(tree: &mut WidgetTree, handle: &WidgetHandle<Label>) {
///     let escaped = tree.update_widget(handle, |_label, effects| effects);
/// }
/// ```
///
/// Function-pointer subtyping cannot change a handle's widget parameter:
///
/// ```compile_fail
/// use halcyon::core::widget::{Widget, WidgetDowncast, LayoutContext, PaintContext};
/// use halcyon::core::widget_tree::{NodeId, WidgetHandle};
/// use halcyon::core::layout::{Constraints, LayoutResult};
/// use halcyon::core::math::RectF;
/// use halcyon::utils::id::WidgetInternalId;
/// use std::any::Any;
/// struct Probe<F: 'static>(F);
/// impl<F: 'static> WidgetDowncast for Probe<F> {
///     fn as_any(&self) -> &dyn Any { self }
///     fn as_any_mut(&mut self) -> &mut dyn Any { self }
/// }
/// impl<F: 'static> Widget for Probe<F> {
///     fn id(&self) -> WidgetInternalId { WidgetInternalId(0) }
///     fn layout(&mut self, _: &mut LayoutContext, _: Constraints, _: &[NodeId]) -> LayoutResult {
///         LayoutResult::zero()
///     }
///     fn paint(&self, _: &mut PaintContext, _: RectF, _: &[NodeId]) {}
/// }
/// fn hal407_invariant(handle: WidgetHandle<Probe<fn(&())>>)
///     -> WidgetHandle<Probe<fn(&'static ())>> { handle }
/// ```
///
/// Handles deliberately are not Copy:
///
/// ```compile_fail
/// use halcyon::core::widget_tree::WidgetHandle;
/// use halcyon::widgets::label::Label;
/// fn hal407_copy<T: Copy>() {}
/// hal407_copy::<WidgetHandle<Label>>();
/// ```
pub struct WidgetHandle<W: Widget + ?Sized> {
    mount: WidgetMountToken,

    // INV-407-MOUNT: invariant, without inheriting W's Send/Sync requirements.
    widget_type: PhantomData<fn(*mut W) -> *mut W>,
}

impl<W: Widget + ?Sized> WidgetHandle<W> {
    #[cfg(feature = "inspector")]
    pub(crate) fn inspector_mount(&self) -> &WidgetMountToken {
        &self.mount
    }

    /// Retain the same mount for heterogeneous storage, without a widget borrow.
    /// Recover a concrete type with [`WidgetTree::typed_widget_handle`]. Erasure
    /// changes neither mount validation nor operation-owner restrictions.
    pub fn erase(&self) -> WidgetHandle<dyn Widget> {
        WidgetHandle {
            mount:       self.mount.clone(),
            widget_type: PhantomData,
        }
    }
}

impl<W: Widget + ?Sized> Clone for WidgetHandle<W> {
    fn clone(&self) -> Self {
        Self {
            mount:       self.mount.clone(),
            widget_type: PhantomData,
        }
    }
}

impl<W: Widget + ?Sized> fmt::Debug for WidgetHandle<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WidgetHandle")
            .field("widget_type", &type_name::<W>())
            .field("owner", &self.mount.owner())
            .field("mount_generation", &self.mount.generation)
            .finish_non_exhaustive()
    }
}

impl<W: Widget + ?Sized> PartialEq for WidgetHandle<W> {
    fn eq(&self, other: &Self) -> bool {
        self.mount == other.mount
    }
}
impl<W: Widget + ?Sized> Eq for WidgetHandle<W> {}
impl<W: Widget + ?Sized> Hash for WidgetHandle<W> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // The lifetime token already owns tree identity; no widget address is used.
        Arc::as_ptr(&self.mount.tree_lifetime.0).hash(state);
        self.mount.owner.hash(state);
        self.mount.generation.hash(state);
    }
}

/// Checked access failure, distinct from an application's operation result.
///
/// Dynamic retirement is an expected typed outcome. Wrong tree/type/owner is an
/// integration error, not a reason to silently target a successor. No failed
/// access invokes the supplied closure or changes invalidation/cache state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetAccessError {
    /// Capture received an unoccupied or out-of-range slot.
    NodeMissing,

    /// The handle was captured from a different tree lifetime.
    WrongTree,

    /// The original concrete installation was removed or replaced.
    RetiredMount,

    /// The engine temporarily holds the exact widget in a layout lease.
    TemporarilyUnavailable,

    /// Checked concrete identity or WidgetDowncast recovery failed.
    /// These names are diagnostic, never type or mount authority.
    TypeMismatch { expected: &'static str, actual: &'static str },

    /// A registered internal editor requires CompositeEditorOwnerContext.
    OwnerContextRequired,

    /// Mutable application access was attempted during Layout or Paint.
    WrongPhase,
}

impl fmt::Display for WidgetAccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeMissing => f.write_str("widget capture requires a currently occupied node"),
            Self::WrongTree => f.write_str("widget handle belongs to another WidgetTree lifetime"),
            Self::RetiredMount => f.write_str("widget handle names a retired concrete mount; capture a new handle only after deliberate installation"),
            Self::TemporarilyUnavailable => f.write_str("widget access is unavailable during the engine's temporary layout lease"),
            Self::TypeMismatch { expected, actual } => {
                write!(f, "widget access expected {expected}, found {actual}; WidgetDowncast must return the actual widget")
            }
            Self::OwnerContextRequired => f.write_str("internal editor state requires CompositeEditorOwnerContext"),
            Self::WrongPhase => f.write_str("widget mutation requires construction, deferred settlement or retained update, outside Layout and Paint"),
        }
    }
}
impl std::error::Error for WidgetAccessError {}

/// Effects of one [`WidgetTree::update_widget`] operation (HAL-354, PM-018).
///
/// Starts empty; repeated reports coalesce. The tree applies their union after
/// the widget borrow ends, including effects recorded before an inner `Err` or
/// an unwind. There is no rollback, inferred setter effect, immediate render or
/// frame demand. Report only the dependencies actually changed by this owner.
/// This collector has no public constructor and cannot be retained or cloned.
pub struct WidgetInvalidation {
    paint:          bool,
    layout:         bool,
    paint_subtree:  bool,
    layout_subtree: bool,
}

impl WidgetInvalidation {
    fn empty() -> Self {
        Self {
            paint:          false,
            layout:         false,
            paint_subtree:  false,
            layout_subtree: false,
        }
    }

    /// Regenerate only this widget's paint and necessary ancestor composition.
    pub fn invalidate_paint(&mut self) {
        self.paint = true;
    }
    /// Recompute this widget's geometry through existing upward propagation;
    /// includes local paint, without claiming an inherited subtree dependency.
    pub fn invalidate_layout(&mut self) {
        self.layout = true;
    }
    /// Regenerate paint for this widget and its actual dependent descendants.
    pub fn invalidate_paint_subtree(&mut self) {
        self.paint_subtree = true;
    }
    /// Recompute layout and paint for this widget and its dependent descendants.
    pub fn invalidate_layout_subtree(&mut self) {
        self.layout_subtree = true;
    }
}

/// Owns bookkeeping across normal return and unwind without catching user code.
struct WidgetUpdate<'a> {
    tree:    &'a mut WidgetTree,
    node:    NodeId,
    effects: WidgetInvalidation,
}

impl Drop for WidgetUpdate<'_> {
    fn drop(&mut self) {
        // INV-407-EFFECT: the selected widget borrow has ended before these calls.
        // Subtree layout takes precedence. Local layout can pair with subtree paint.
        if self.effects.layout_subtree {
            self.tree.mark_subtree_dirty(self.node);
        } else {
            if self.effects.layout {
                self.tree.mark_layout_dirty(self.node);
            }

            if self.effects.paint_subtree {
                self.tree.mark_subtree_paint_dirty(self.node);
            } else if self.effects.paint && !self.effects.layout {
                self.tree.mark_paint_dirty(self.node);
            }
        }

        #[cfg(feature = "inspector")]
        if self.effects.layout_subtree || self.effects.layout || self.effects.paint_subtree || self.effects.paint {
            // SPEC-HAL-426 INV-426-PROPERTY mirrors the applied calls, including during unwind.
            use crate::core::inspector::{InspectorInvalidation, InspectorObservation};
            self.tree.observe_inspector_node(self.node, || {
                let effects = &self.effects;
                InspectorObservation::Invalidation(InspectorInvalidation {
                    layout_subtree: effects.layout_subtree,
                    layout:         effects.layout && !effects.layout_subtree,
                    paint_subtree:  effects.paint_subtree && !effects.layout_subtree,
                    paint:          effects.paint && !effects.layout && !effects.layout_subtree && !effects.paint_subtree,
                })
            });
        }
    }
}

pub(crate) struct PendingSplitPanePlacement {
    pub(super) split:     WidgetHandle<SplitPane>,
    primary:              WidgetHandle<dyn Widget>,
    auxiliary:            WidgetHandle<dyn Widget>,
    pub(super) placement: SplitPanePlacement,
}

impl PendingSplitPanePlacement {
    pub(super) fn owner(&self) -> crate::utils::id::TreeWidgetId {
        self.split.mount.owner()
    }

    pub(super) fn resolve(&self, tree: &WidgetTree, root: Option<NodeId>) -> Option<(NodeId, NodeId, SplitPanePlacement)> {
        let split = tree.resolve_widget(&self.split).ok()?;
        if root.is_some_and(|root| !tree.is_descendant_or_same(split, root)) {
            return None;
        }

        // Read the current roles and placement, then check the captured child mounts.
        let (primary, auxiliary, placement) = tree.read_widget(&self.split, |pane| (pane.leading, pane.trailing, pane.placement())).ok()?;
        if tree.resolve_widget(&self.primary).ok()? != primary || tree.resolve_widget(&self.auxiliary).ok()? != auxiliary {
            return None;
        }

        (tree.parent(primary) == Some(split) && tree.parent(auxiliary) == Some(split)).then_some((split, auxiliary, placement))
    }
}

/// Property-specific retained projections compare effective values after checked
/// admission (HAL-407 sections 15–16). Other scoped access methods retain their
/// own explicit-effect contracts.
///
/// | Property | Checked operation | Changed-value effect |
/// | --- | --- | --- |
/// | Label text | [`Self::set_label_text`] | Local layout |
/// | TextField document | [`Self::set_text_field_text`] | Local layout |
/// | ImageView content | [`Self::set_image_view_content`] | Resource/intrinsic-size classification |
/// | StatusBadge text | [`Self::set_status_badge_text`] | Local layout |
/// | Readout label/value | [`Self::set_readout_label`], [`Self::set_readout_value`] | Local layout |
/// | ProgressBar scalar | [`Self::set_progress_value`] | Local paint |
impl WidgetTree {
    /// Request a new placement for the same two mounted panes (HAL-267 §18).
    ///
    /// The scoped widget availability phase applies valid requests in order.
    /// Submission does not change the current layout, input or placement. A
    /// request cannot follow a child or the SplitPane to a replacement mount.
    pub fn request_split_pane_placement(&mut self, handle: &WidgetHandle<SplitPane>, placement: SplitPanePlacement) -> Result<(), SplitPanePlacementError> {
        use SplitPanePlacementError::{Access, InvalidChildren};

        if crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active() {
            return Err(Access(WidgetAccessError::WrongPhase));
        }

        let split = self.resolve_widget(handle).map_err(Access)?;
        let (primary, auxiliary) = self.read_widget(handle, |pane| (pane.leading, pane.trailing)).map_err(Access)?;
        if primary == auxiliary || self.parent(primary) != Some(split) || self.parent(auxiliary) != Some(split) {
            return Err(InvalidChildren);
        }

        // Queue the request with the exact child mounts seen at submission.
        let primary = self.any_widget_handle(primary).map_err(Access)?;
        let auxiliary = self.any_widget_handle(auxiliary).map_err(Access)?;
        self.pending_split_pane_placements.push(PendingSplitPanePlacement {
            split: handle.clone(),
            primary,
            auxiliary,
            placement,
        });
        Ok(())
    }

    /// Capture the concrete widget currently installed at `node` (HAL-407).
    ///
    /// Call immediately after ordinary tree installation. A stale NodeId would
    /// capture its current occupant, not recover an earlier widget. Capture may
    /// initialize the existing mount's small lazy identity record; it neither
    /// installs a widget nor invalidates any cached output.
    ///
    /// Returns NodeMissing, TemporarilyUnavailable or TypeMismatch, in that
    /// order. Capturing identity does not grant internal-editor state access.
    pub fn widget_handle<W: Widget>(&self, node: NodeId) -> Result<WidgetHandle<W>, WidgetAccessError> {
        let current = self.capture_widget_node(node)?;
        Self::check_widget_type::<W>(current)?;
        self.any_widget_handle(node).map(|handle| WidgetHandle {
            mount:       handle.mount,
            widget_type: PhantomData,
        })
    }

    /// Capture the current installation without a requested concrete type.
    /// Intended for heterogeneous identities, not unqualified state access.
    /// Has the same mount/lease and allocation contract as `widget_handle`.
    pub fn any_widget_handle(&self, node: NodeId) -> Result<WidgetHandle<dyn Widget>, WidgetAccessError> {
        let current = self.capture_widget_node(node)?;
        let mount = self.concrete_mount(current.id).ok_or(WidgetAccessError::RetiredMount)?;
        Ok(WidgetHandle {
            mount,
            widget_type: PhantomData,
        })
    }

    /// Recover a concrete type from the same erased mount, using checked Any.
    /// Never searches by type/key or rebinds a retired handle. Validates tree,
    /// mount and lease before type; identity recovery grants no editor access.
    pub fn typed_widget_handle<W: Widget>(&self, handle: &WidgetHandle<dyn Widget>) -> Result<WidgetHandle<W>, WidgetAccessError> {
        let node = self.resolve_widget(handle)?;
        Self::check_widget_type::<W>(self.node(node).expect("validated widget node"))?;
        Ok(WidgetHandle {
            mount:       handle.mount.clone(),
            widget_type: PhantomData,
        })
    }

    /// Resolve a current mount for immediate interoperation with a node API.
    ///
    /// This uses the existing identity index, never a tree scan. It validates
    /// tree lifetime, captured liveness/current mount, then temporary lease.
    /// Keep the handle, not this recyclable slot, across structural changes,
    /// callback reentry or asynchronous work. Receiving legacy owners retain
    /// their own phase, role and authorization checks.
    pub fn resolve_widget<W: Widget + ?Sized>(&self, handle: &WidgetHandle<W>) -> Result<NodeId, WidgetAccessError> {
        let mount = &handle.mount;
        if !self.owns_mount_tree(mount) {
            return Err(WidgetAccessError::WrongTree);
        }

        if !mount.is_live() {
            return Err(WidgetAccessError::RetiredMount);
        }

        // Match the indexed installation to the captured mount before testing its lease.
        let node = self.find_by_id(mount.owner()).ok_or(WidgetAccessError::RetiredMount)?;
        if self.concrete_mount(mount.owner()).as_ref() != Some(mount) {
            return Err(WidgetAccessError::RetiredMount);
        }

        if self.node(node).expect("validated concrete mount").widget_layout_lease {
            return Err(WidgetAccessError::TemporarilyUnavailable);
        }

        Ok(node)
    }

    /// Borrow one ordinary widget for a read, exactly once on success.
    ///
    /// No widget-derived borrow can escape in `R`. Errors call `read` zero
    /// times; reads and refusals leave layout, paint and hit-test caches alone.
    /// After mount/lease validation, registered internal editors refuse with
    /// OwnerContextRequired before the concrete type is checked. Use their
    /// normal qualified CompositeEditorOwnerContext instead.
    pub fn read_widget<W: Widget, R>(&self, handle: &WidgetHandle<W>, read: impl FnOnce(&W) -> R) -> Result<R, WidgetAccessError> {
        let node = self.resolve_widget(handle)?;
        let current = self.node(node).expect("validated widget node");
        Self::check_widget_access::<W>(current)?;

        let widget = current
            .widget
            .as_any()
            .downcast_ref::<W>()
            .ok_or_else(|| Self::widget_type_error::<W>(current))?;
        Ok(read(widget))
    }

    pub(crate) fn resolve_widget_for_mutation<W: Widget>(&self, handle: &WidgetHandle<W>) -> Result<NodeId, WidgetAccessError> {
        if crate::core::rect_authority::is_layout_authority_active() || crate::core::rect_authority::is_paint_phase_active() {
            return Err(WidgetAccessError::WrongPhase);
        }

        let node = self.resolve_widget(handle)?;
        let current = self.node(node).expect("validated widget node");
        Self::check_widget_access::<W>(current)?;
        Ok(node)
    }

    /// Mutate one ordinary widget at a lawful application settlement boundary.
    ///
    /// Rejects Layout/Paint first, then validates tree, mount, lease, role and
    /// concrete type before user code. The closure runs once, without tree or
    /// node ownership; it may update state/props but must not replace the whole
    /// widget, mutate sealed wiring or bypass a host's owner-context methods.
    ///
    /// Report actual effects through the empty collector. They apply after the
    /// borrow ends, also on an inner application Err or an unwind. No mutation
    /// is rolled back or retried. A no-op with no reports changes no caches.
    /// The outer Result describes access; an inner Result remains application
    /// policy. Validate fallible input first if atomic failure is required.
    pub fn update_widget<W: Widget, R>(
        &mut self,
        handle: &WidgetHandle<W>,
        update: impl FnOnce(&mut W, &mut WidgetInvalidation) -> R,
    ) -> Result<R, WidgetAccessError> {
        let node = self.resolve_widget_for_mutation(handle)?;
        let current = self.node(node).expect("validated widget node");
        let mismatch = Self::widget_type_error::<W>(current);

        self.update_widget_with_effects(node, |widget, effects| {
            let widget = widget.as_any_mut().downcast_mut::<W>().ok_or(mismatch)?;
            Ok(update(widget, effects))
        })
    }

    /// Apply reports after the same concrete widget borrow as typed access.
    /// Internal owners must already have qualified the phase and exact node.
    pub(crate) fn update_widget_with_effects<R>(&mut self, node: NodeId, update: impl FnOnce(&mut dyn Widget, &mut WidgetInvalidation) -> R) -> R {
        let mut operation = WidgetUpdate {
            tree: self,
            node,
            effects: WidgetInvalidation::empty(),
        };

        // Direct owner access avoids node_mut's unconditional hit-test eviction.
        let current = operation.tree.nodes[node.0].as_mut().expect("validated widget node");
        let result = update(current.widget.as_mut(), &mut operation.effects);

        // Apply the reported effects before returning the callback result.
        drop(operation);
        result
    }

    /// Project text into this exact mounted Label (HAL-407 section 13).
    ///
    /// Uses the ordinary checked update: Layout/Paint, tree, concrete lifetime,
    /// temporary lease, owner role and type are validated even for equal text.
    /// A handle grants no extra phase or ownership; retirement never targets a
    /// successor. Refusal leaves the Label, selection and caches unchanged.
    ///
    /// Converts the input once after admission. Equal UTF-8 bytes return false
    /// without calling the setter, replacing text or reporting effects, retaining
    /// selection/drag and dirtiness. Changed bytes return true after the existing
    /// setter clears selection/drag and local layout (including paint and upward
    /// geometry dependencies) is invalidated. No frame or subtree is requested.
    ///
    /// Ordinary borrowed text is copied only on change; an owned String moves
    /// into the setter without a second copy. The setter retains its existing
    /// selection-text costs. Custom input conversions may have their own costs.
    pub fn set_label_text<'a>(&mut self, handle: &WidgetHandle<Label>, text: impl Into<Cow<'a, str>>) -> Result<bool, WidgetAccessError> {
        let result = self.update_widget(handle, |label, effects| {
            let text = text.into();

            if label.text.as_str() == text.as_ref() {
                return false;
            }

            label.set_text(text.into_owned());
            effects.invalidate_layout();
            true
        });
        #[cfg(feature = "inspector")]
        crate::core::inspector::observe_property(self, handle.inspector_mount(), crate::core::inspector::InspectorProperty::LabelText, &result);
        result
    }

    /// Project still-image content into the exact ordinary ImageView (HAL-416).
    ///
    /// All normal phase, tree, concrete lifetime, lease, role and type guards
    /// apply even for equal or revoked content. Equal values return false without
    /// effects. A distinct binding with the same intrinsic size paints only;
    /// changed size or empty/nonempty transition uses ordinary local layout.
    /// Resource admission/revocation remains independent. This neither uploads
    /// pixels nor requests a frame, callback, focus or subtree invalidation.
    pub fn set_image_view_content(&mut self, handle: &WidgetHandle<ImageView>, content: Option<ImageContent>) -> Result<bool, WidgetAccessError> {
        let result = self.update_widget(handle, |view, effects| {
            let change = view.project_content(content);
            match change {
                ContentChange::Unchanged => false,
                ContentChange::Paint => {
                    effects.invalidate_paint();
                    true
                }
                ContentChange::Layout => {
                    effects.invalidate_layout();
                    true
                }
            }
        });
        #[cfg(feature = "inspector")]
        crate::core::inspector::observe_property(self, handle.inspector_mount(), crate::core::inspector::InspectorProperty::ImageViewContent, &result);
        result
    }

    /// Projects a value into this exact ordinary TextField (HAL-407 section 14).
    ///
    /// The normal checked update checks the exact mount even for equal text.
    /// After admission it compares the borrowed UTF-8 prefix within the
    /// field's byte limit.
    ///
    /// `Ok(false)` preserves the document, caret, selection, editing state,
    /// caches and existing dirty work without adding invalidation. `Ok(true)`
    /// installs the changed prefix once through the same replacement as
    /// [`TextField::set_text`] and requests local layout. The direct setter
    /// replaces even equal text.
    ///
    /// Neither result emits user-edit callbacks, requests a frame or grants
    /// focus or interaction authority. Disabled, read-only and unfocused
    /// ordinary fields remain eligible for programmatic updates.
    ///
    /// # Errors
    ///
    /// Returns [`WidgetAccessError`] if the phase, tree, mount, lease, owner-role
    /// or type check refuses access. Refusal precedes comparison, mutation and
    /// invalidation. Protected composite editors require their owning context
    /// ([`WidgetAccessError::OwnerContextRequired`]).
    ///
    /// # Example
    ///
    /// A three-byte cap admits the first two-byte scalar and cannot split the
    /// second. Read-only handoff snapshots let the example observe selection.
    ///
    /// ```
    /// use halcyon::core::widget_tree::{WidgetAccessError, WidgetTree};
    /// use halcyon::widgets::text_field::TextField;
    ///
    /// let mut field = TextField::new().with_max_len(Some(3)).with_text("é");
    /// field.select_all();
    /// field.set_text("éλ");
    /// let replaced = field.capture_edit_handoff().expect("no active composition");
    /// assert_eq!(replaced.text(), "é");
    /// assert_eq!((replaced.selection_anchor_byte(), replaced.selection_head_byte()), (2, 2));
    ///
    /// field.select_all();
    /// let mut tree = WidgetTree::new();
    /// let node = tree.create_root(Box::new(field), None, 0);
    /// let handle = tree.widget_handle::<TextField>(node)?;
    ///
    /// assert!(!tree.set_text_field_text(&handle, "éλ")?);
    /// let kept = tree.read_widget(&handle, TextField::capture_edit_handoff)?.expect("no active composition");
    /// assert_eq!((kept.selection_anchor_byte(), kept.selection_head_byte()), (0, 2));
    ///
    /// assert!(tree.set_text_field_text(&handle, "Ωλ")?);
    /// let changed = tree.read_widget(&handle, TextField::capture_edit_handoff)?.expect("no active composition");
    /// assert_eq!(changed.text(), "Ω");
    /// assert_eq!((changed.selection_anchor_byte(), changed.selection_head_byte()), (2, 2));
    /// # Ok::<(), WidgetAccessError>(())
    /// ```
    pub fn set_text_field_text(&mut self, handle: &WidgetHandle<TextField>, text: &str) -> Result<bool, WidgetAccessError> {
        // SPEC-HAL-407 INV-407-PROPERTY-ADMISSION. Check the exact mount before touching the document.
        let result = self.update_widget(handle, |field, effects| {
            let changed = field.set_text_if_changed(text);

            // SPEC-HAL-407 INV-407-PROPERTY-EFFECT. Only changed text makes local measurement stale.
            if changed {
                effects.invalidate_layout();
            }

            changed
        });
        #[cfg(feature = "inspector")]
        crate::core::inspector::observe_property(self, handle.inspector_mount(), crate::core::inspector::InspectorProperty::TextFieldText, &result);
        result
    }

    /// Projects exact UTF-8 bytes into one mounted StatusBadge (HAL-407 §16).
    ///
    /// Converts borrowed or owned input once after checked admission. Equal bytes
    /// return `Ok(false)` without replacing storage or reporting effects. Changed
    /// bytes move owned text through the ordinary setter, report local layout
    /// (including paint/upward geometry dependencies) and return `Ok(true)`.
    /// No action, selection, availability or appearance is changed; no frame request is produced.
    ///
    /// # Errors
    ///
    /// Uses [`Self::update_widget`]'s phase, tree, concrete mount, temporary lease,
    /// owner-role and type checks before conversion, including for equal input.
    /// Refusal performs no conversion, mutation or invalidation.
    pub fn set_status_badge_text<'a>(&mut self, handle: &WidgetHandle<StatusBadge>, text: impl Into<Cow<'a, str>>) -> Result<bool, WidgetAccessError> {
        let result = self.update_widget(handle, |badge, effects| {
            let text = text.into();

            if badge.text() == text.as_ref() {
                return false;
            }

            badge.set_text(text.into_owned());
            effects.invalidate_layout();
            true
        });
        #[cfg(feature = "inspector")]
        crate::core::inspector::observe_property(self, handle.inspector_mount(), crate::core::inspector::InspectorProperty::StatusBadgeText, &result);
        result
    }

    /// Projects exact UTF-8 label bytes into one mounted LabelValueReadout (HAL-407 §16).
    ///
    /// Converts borrowed or owned input once after admission. Equal bytes return
    /// `Ok(false)` without replacement or effects; changed text uses the ordinary
    /// setter once and returns `Ok(true)` with local layout, paint and upward
    /// geometry dependencies. Borrowed text is copied only on change; owned text
    /// moves without a second copy. An empty label retains the label region.
    /// No input/action callback, selection, availability, appearance or frame
    /// request is produced.
    ///
    /// # Errors
    ///
    /// Returns [`Self::update_widget`]'s checked phase/tree/mount/lease/role/type
    /// refusal before input conversion or property access, even for equal text.
    pub fn set_readout_label<'a>(&mut self, handle: &WidgetHandle<LabelValueReadout>, label: impl Into<Cow<'a, str>>) -> Result<bool, WidgetAccessError> {
        let result = self.update_widget(handle, |readout, effects| {
            let label = label.into();

            if readout.label() == label.as_ref() {
                return false;
            }

            readout.set_label(label.into_owned());
            effects.invalidate_layout();
            true
        });
        #[cfg(feature = "inspector")]
        crate::core::inspector::observe_property(self, handle.inspector_mount(), crate::core::inspector::InspectorProperty::ReadoutLabel, &result);
        result
    }

    /// Projects exact UTF-8 value bytes into one mounted LabelValueReadout (HAL-407 §16).
    ///
    /// Converts borrowed or owned input once after admission. Equal bytes return
    /// `Ok(false)` without replacing storage or reporting effects. Changed text
    /// moves through the ordinary setter once and returns `Ok(true)` with local
    /// layout, paint and upward geometry dependencies. Ordinary borrowed text is
    /// copied only on change; owned text moves without a second copy.
    /// No parsing, action, selection, availability, appearance or frame request
    /// is introduced; existing dirty work is retained on either path.
    ///
    /// # Errors
    ///
    /// Uses [`Self::update_widget`]'s existing phase/tree/mount/lease/role/type
    /// admission before conversion, including when the supplied value is equal.
    pub fn set_readout_value<'a>(&mut self, handle: &WidgetHandle<LabelValueReadout>, value: impl Into<Cow<'a, str>>) -> Result<bool, WidgetAccessError> {
        let result = self.update_widget(handle, |readout, effects| {
            let value = value.into();

            if readout.value() == value.as_ref() {
                return false;
            }

            readout.set_value(value.into_owned());
            effects.invalidate_layout();
            true
        });
        #[cfg(feature = "inspector")]
        crate::core::inspector::observe_property(self, handle.inspector_mount(), crate::core::inspector::InspectorProperty::ReadoutValue, &result);
        result
    }

    /// Projects a determinate value using the ProgressBar owner's clamp (HAL-407 §16).
    ///
    /// After admission, compares `value.clamp(0.0, 1.0)` with the stored scalar
    /// using `f32 ==`. Equal effective values, including signed zeros and equal
    /// clamped endpoints, return `Ok(false)` without effects. NaN compares unequal;
    /// no finiteness validation or altered legacy NaN behavior is added.
    /// A replacement returns `Ok(true)` and reports local paint only, preserving
    /// layout, label, style and availability. No callback, task/completion
    /// inference, smoothing, input or frame request is produced.
    ///
    /// # Errors
    ///
    /// Uses [`Self::update_widget`]'s existing phase/tree/mount/lease/role/type
    /// admission before comparing or mutating the scalar, even for equal input.
    pub fn set_progress_value(&mut self, handle: &WidgetHandle<ProgressBar>, value: f32) -> Result<bool, WidgetAccessError> {
        let result = self.update_widget(handle, |progress, effects| {
            let changed = progress.set_value_if_changed(value);
            if changed {
                effects.invalidate_paint();
            }
            changed
        });
        #[cfg(feature = "inspector")]
        crate::core::inspector::observe_property(self, handle.inspector_mount(), crate::core::inspector::InspectorProperty::ProgressValue, &result);
        result
    }

    fn capture_widget_node(&self, node: NodeId) -> Result<&WidgetNode, WidgetAccessError> {
        let node = self.node(node).ok_or(WidgetAccessError::NodeMissing)?;
        if node.widget_layout_lease {
            return Err(WidgetAccessError::TemporarilyUnavailable);
        }
        Ok(node)
    }

    fn widget_type_error<W: Widget>(node: &WidgetNode) -> WidgetAccessError {
        WidgetAccessError::TypeMismatch {
            expected: type_name::<W>(),
            actual:   node.widget.debug_type_name(),
        }
    }

    fn check_widget_type<W: Widget>(node: &WidgetNode) -> Result<(), WidgetAccessError> {
        // Check actual concrete identity as well as a potentially custom adapter.
        if node.widget.as_ref().type_id() != TypeId::of::<W>() || node.widget.as_any().downcast_ref::<W>().is_none() {
            return Err(Self::widget_type_error::<W>(node));
        }
        Ok(())
    }

    fn check_widget_access<W: Widget>(node: &WidgetNode) -> Result<(), WidgetAccessError> {
        if node.composite_editor_child {
            return Err(WidgetAccessError::OwnerContextRequired);
        }
        Self::check_widget_type::<W>(node)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod image_view_projection_tests {
    use super::*;
    use crate::{
        core::rect_authority::{LayoutAuthorityGuard, PaintAuthorityGuard},
        widgets::{combo_box::ComboBox, flex::Flex},
    };

    #[test]
    fn image_view_checked_empty_projection_keeps_shared_admission_and_exact_lifetime() {
        let mut tree = WidgetTree::new();
        let root = tree.create_root(Box::new(Flex::column()), None, 0);
        let node = tree.add_child(root, Box::new(ImageView::new()), None, 0);
        let handle = tree.widget_handle::<ImageView>(node).unwrap();
        let (widget, _, rect) = tree.take_widget(node).unwrap();
        assert_eq!(tree.set_image_view_content(&handle, None), Err(WidgetAccessError::TemporarilyUnavailable));
        let mut other = WidgetTree::new();
        {
            let _layout = LayoutAuthorityGuard::enter();
            assert_eq!(tree.set_image_view_content(&handle, None), Err(WidgetAccessError::WrongPhase));
            assert_eq!(other.set_image_view_content(&handle, None), Err(WidgetAccessError::WrongPhase));
            tree.restore_widget(node, widget, rect);
        }
        {
            let _paint = PaintAuthorityGuard::enter();
            assert_eq!(tree.set_image_view_content(&handle, None), Err(WidgetAccessError::WrongPhase));
        }
        assert_eq!(other.set_image_view_content(&handle, None), Err(WidgetAccessError::WrongTree));
        assert_eq!(tree.set_image_view_content(&handle, None), Ok(false));
        let label = tree.add_child(root, Box::new(Label::new("peer")), None, 0);
        let wrong = WidgetHandle::<ImageView> {
            mount:       tree.widget_handle::<Label>(label).unwrap().mount,
            widget_type: PhantomData,
        };
        assert!(matches!(tree.set_image_view_content(&wrong, None), Err(WidgetAccessError::TypeMismatch { .. })));
        let combo = tree.add_child(root, Box::new(ComboBox::simple(vec!["one".into()])), None, 0);
        let id = tree.composite_editor_id(tree.widget_id_for_node(combo).unwrap()).unwrap();
        let child = tree.composite_child(&id).unwrap();
        let protected = WidgetHandle::<ImageView> {
            mount:       tree.widget_handle::<TextField>(child).unwrap().mount,
            widget_type: PhantomData,
        };
        assert_eq!(tree.set_image_view_content(&protected, None), Err(WidgetAccessError::OwnerContextRequired));
        tree.remove_node(node);
        let successor = tree.add_child(root, Box::new(ImageView::new()), None, 0);
        let next = tree.widget_handle::<ImageView>(successor).unwrap();
        assert_eq!(tree.set_image_view_content(&handle, None), Err(WidgetAccessError::RetiredMount));
        assert_eq!(tree.set_image_view_content(&next, None), Ok(false));
    }
}
