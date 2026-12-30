//! Mounted display-selection synchronization through the existing owner relation.

use super::*;
use crate::model::selection_resolver::OptionId;

impl CompositeEditorOwnerContext<'_> {
    /// Synchronize a mounted selection-only ComboBox by its actual offered ID.
    ///
    /// Preserves the offer and popup metadata. Equal captions reuse the current
    /// editor observation, including when a different ID has that same caption.
    /// No resolver call, commit callback, focus or Capture change occurs.
    /// The outer error keeps HAL-407's mutation-access validation order; a
    /// missing/ambiguous ID or editable host returns an inner `Unavailable`.
    pub fn sync_combo_box_selection_handle(&mut self, handle: &WidgetHandle<ComboBox>, selected: OptionId) -> Result<CompositeEditReply, WidgetAccessError> {
        let host = self.tree.resolve_widget_for_mutation(handle)?;
        let owner = self.tree.node(host).expect("validated selection host").id();
        let id = match self.resolve(owner) {
            Ok(id) => id,
            Err(error) => return Ok(CompositeEditReply::failure(error)),
        };
        if let Err(error) = self.tree.validate_composite_editor(&id) {
            return Ok(CompositeEditReply::failure_for(&id, error));
        }
        let caption = match crate::widgets::composite_edit_host::combo_selection_caption(self.tree.node(host).unwrap().widget.as_ref(), selected) {
            Ok(caption) => caption,
            Err(error) => return Ok(CompositeEditReply::failure_for(&id, error)),
        };
        let before = self.unchanged(&id);
        if !before.applied() {
            return Ok(before);
        }
        let mut reply = if before.snapshot.as_ref().is_some_and(|snapshot| snapshot.text == caption) {
            before
        } else {
            self.router.run_composite_owner_operation(
                self.tree,
                &id,
                CompositeEditOperation::ResetAfterResolverCommit {
                    text:       caption,
                    select_all: false,
                },
                self.domain,
                self.text_engine,
                self.frame_time_ms,
            )
        };
        if !reply.applied() {
            return Ok(reply);
        }
        if let Err(error) = self.tree.validate_composite_editor(&id) {
            return Ok(CompositeEditReply::failure_for(&id, error));
        }
        let changed = match crate::widgets::composite_edit_host::bind_combo_selection(self.tree.node_mut(host).unwrap().widget.as_mut(), selected, &reply) {
            Ok(changed) => changed,
            Err(error) => return Ok(CompositeEditReply::failure_for(&id, error)),
        };
        if changed || reply.outcome == CompositeEditOutcome::Applied {
            self.tree.mark_layout_dirty(host);
            reply.outcome = CompositeEditOutcome::Applied;
        }
        Ok(reply)
    }
}
