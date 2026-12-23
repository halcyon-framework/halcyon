//! Explicit retained notification-log construction and action settlement under HAL270.
//!
//! [`NotificationLogWidget`] builds ordinary Flex, Label and Button children from
//! a snapshot of [`NotificationManager`]. It is embedded under the caller's parent,
//! not an overlay or a reactive view. Parent Screen code owns construction,
//! ordinary action flush and replacement of a previously returned subtree.

use std::{cell::RefCell, rc::Rc};

use crate::{
    core::{
        layout::{Constraints, EdgeInsets, LayoutResult},
        math::RectF,
        paint::Color,
        widget::{LayoutContext, PaintContext, Widget, WidgetDowncast},
        widget_tree::NodeId,
    },
    model::{
        form_binder::FormBinder,
        notification::{NotificationLevel, NotificationManager},
    },
    utils::id::WidgetInternalId,
    widgets::{button::Button, flex::Flex, flex_spacer::FlexSpacer, label::Label},
};

use crate::core::app::{ScreenContext, ScreenFrameContext};

/// Builder and local action bindings for an explicitly constructed notification-log subtree.
///
/// Mounting this widget alone does not call [`Self::build_into`]. Construction
/// takes a read-only snapshot and retains its dismissal IDs, without subscribing
/// to later manager changes. The generated children paint the view; this object's
/// own Paint is empty.
///
/// The manager supplied to [`Self::new`] is the observation source. Action flush
/// mutates the receiving AppContext's notification manager instead, so supply
/// that application's manager to keep displayed entries and actions aligned.
/// No manager-identity comparison or retargeting is performed.
pub struct NotificationLogWidget {
    /// Stable identity of this widget object, separate from the subtree returned by build_into.
    id: WidgetInternalId,

    /// INV-NLW-OWNER: retained read-side manager used for explicit construction snapshots.
    manager: Rc<RefCell<NotificationManager>>,

    /// Local value bindings shared with the constructed ordinary Buttons.
    binder: FormBinder,

    /// Raw IDs from the latest construction snapshot, used to read its dismissal keys.
    dismiss_ids: Vec<u64>,

    /// Explicit caller-coordination flag; starts true and is consumed only by take_rebuild_flag.
    needs_rebuild: bool,
}

impl NotificationLogWidget {
    /// Retains the observation manager and creates empty local bindings and dismissal IDs.
    /// The rebuild flag starts true; no subtree is constructed or subscription installed.
    pub fn new(manager: Rc<RefCell<NotificationManager>>) -> Self {
        Self {
            id: WidgetInternalId::new(),
            manager,
            binder: FormBinder::new(),
            dismiss_ids: Vec::new(),
            needs_rebuild: true,
        }
    }

    /// Appends a separate ordinary subtree under the supplied parent/slot and returns its root.
    ///
    /// Clones entries newest-first, releases the manager borrow, then records their
    /// raw dismissal IDs and creates rows showing fixed severity indicators, messages
    /// and dismiss Buttons. A nonempty snapshot also gets Clear All; an empty one
    /// shows No notifications. Title, timestamp and action metadata are not displayed.
    ///
    /// This neither replaces an earlier returned subtree nor resets the rebuild flag.
    /// The caller owns removal/replacement and any reconstruction after log changes;
    /// the retained manager does not automatically refresh these children.
    pub fn build_into(&mut self, parent: NodeId, cx: &mut ScreenFrameContext<'_>, slot: i16) -> NodeId {
        let writer = self.binder.writer();

        // INV-NLW-READ-ONLY / INV-NLW-EPHEMERAL: copy entries here and end the borrow before construction.
        let mgr = self.manager.borrow();
        let entries: Vec<_> = mgr.iter().cloned().collect();
        drop(mgr);

        self.dismiss_ids = entries.iter().map(|e| e.id.0).collect();

        // Install this snapshot under the supplied parent without replacing any prior root.
        let root = cx.tree.add_child(parent, Box::new(Flex::column().with_spacing(4.0)), None, slot);

        let mut s: i16 = 0;

        if entries.is_empty() {
            cx.tree.add_child(root, Box::new(Label::new("No notifications")), None, s);
        } else {
            for entry in &entries {
                let row = cx
                    .tree
                    .add_child(root, Box::new(Flex::row().with_spacing(8.0).with_padding(EdgeInsets::symmetric(8.0, 6.0))), None, s);
                s += 1;

                // Choose the fixed severity glyph and color before installing row children.
                let indicator = match entry.level {
                    NotificationLevel::Error => "\u{25cf}",
                    NotificationLevel::Warning => "\u{25b3}",
                    NotificationLevel::Info => "\u{25cb}",
                };
                let level_color = match entry.level {
                    NotificationLevel::Error => Color::from_srgb(0x83 as f32 / 255.0, 0x35 as f32 / 255.0, 0x35 as f32 / 255.0, 1.0),
                    NotificationLevel::Warning => Color::from_srgb(0x79 as f32 / 255.0, 0x63 as f32 / 255.0, 0x21 as f32 / 255.0, 1.0),
                    NotificationLevel::Info => Color::from_srgb(0x38 as f32 / 255.0, 0x58 as f32 / 255.0, 0x7D as f32 / 255.0, 1.0),
                };

                cx.tree.add_child(row, Box::new(Label::new(indicator).with_color(level_color)), None, 0);
                cx.tree.add_child(row, Box::new(Label::new(&entry.message)), None, 1);
                cx.tree.add_child(row, Box::new(FlexSpacer::new()), None, 2);

                // Bind dismissal to the snapshot's immutable raw-ID key through an ordinary Button.
                let key = format!("dismiss_{}", entry.id.0);
                let btn = cx.tree.add_child(row, Box::new(Label::new("")), None, 3);
                let lbl = cx.tree.add_child(btn, Box::new(Label::new("\u{00d7}")), None, 0);
                cx.tree.replace_widget_only(btn, Box::new(Button::new(lbl).with_binding(&key, writer.clone())));
            }

            // Nonempty snapshots expose one ordinary Clear All binding.
            let btn = cx.tree.add_child(root, Box::new(Label::new("")), None, s);
            let lbl = cx.tree.add_child(btn, Box::new(Label::new("Clear All")), None, 0);
            cx.tree
                .replace_widget_only(btn, Box::new(Button::new(lbl).with_binding("nlw_clear_all", writer.clone())));
        }

        root
    }

    /// Consumes this view's Clear All and latest-snapshot dismiss bindings in ordinary Screen flush.
    ///
    /// The binder is drained before mutations: Clear All runs first, then dismissals.
    /// Mutations target `cx.app.notification_manager`, not the manager stored for
    /// observation. Those managers must correspond for intended display/action alignment.
    ///
    /// Returns true when at least one intent was handled, even if the manager was
    /// already empty or an ID was absent. It does not mark the view for rebuilding;
    /// the caller retains that coordination.
    pub fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) -> bool {
        let mut clear_all = false;
        let mut dismiss_list: Vec<u64> = Vec::new();
        let ids = self.dismiss_ids.clone();

        // INV-NLW-DEFERRED: collect binding outcomes before borrowing the AppContext mutation target.
        self.binder.bind(cx, |b| {
            if b.bool("nlw_clear_all").take().is_some() {
                clear_all = true;
            }

            for &id in &ids {
                let key = format!("dismiss_{}", id);
                if b.bool(&key).take().is_some() {
                    dismiss_list.push(id);
                }
            }
        });

        let mut dirty = false;

        if clear_all {
            cx.app.notification_manager.borrow_mut().clear();
            dirty = true;
        }

        for id in dismiss_list {
            cx.app.notification_manager.borrow_mut().remove(crate::model::notification::NotificationId(id));
            dirty = true;
        }

        dirty
    }

    /// Sets the local reconstruction request without constructing or invalidating a subtree.
    pub fn mark_rebuild(&mut self) {
        self.needs_rebuild = true;
    }

    /// Returns and clears the local request, including the initial true value from construction.
    pub fn take_rebuild_flag(&mut self) -> bool {
        std::mem::take(&mut self.needs_rebuild)
    }
}

impl WidgetDowncast for NotificationLogWidget {
    /// Exposes this widget for immutable concrete-type inspection.
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    /// Exposes this widget for a scoped mutable concrete-type downcast.
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl Widget for NotificationLogWidget {
    /// Reports the supplied maximum width and height without laying out children.
    /// Unbounded maxima are passed through; this method adds no finite-size normalization.
    fn layout(&mut self, _cx: &mut LayoutContext, constraints: Constraints, _children: &[NodeId]) -> LayoutResult {
        LayoutResult::fit(crate::core::math::Size::new(constraints.max_width, constraints.max_height))
    }

    /// Emits no primitives; ordinary widgets in the explicitly constructed subtree paint themselves.
    fn paint(&self, _cx: &mut PaintContext, _rect: RectF, _children: &[NodeId]) {}

    /// Returns this widget object's stable internal identity.
    fn id(&self) -> WidgetInternalId {
        self.id
    }

    /// Returns the static diagnostic type name, without entry or manager identity.
    fn debug_type_name(&self) -> &'static str {
        "NotificationLogWidget"
    }
}
