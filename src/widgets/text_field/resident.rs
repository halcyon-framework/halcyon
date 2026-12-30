//! Silent direct-cell projection at the qualified HAL391 resident boundary.

use super::*;
use crate::engines::cell_source::{TextCellEditorSpec, TextCellEditorSync};

impl TextField {
    pub(crate) fn sync_text_cell_editor(&mut self, spec: &TextCellEditorSpec) -> Option<TextCellEditorSync> {
        if spec.max_len_bytes.is_some_and(|limit| spec.text.len() > limit) {
            return None;
        }

        let alignment_changed = self.text_align != spec.alignment;
        self.text_align = spec.alignment;
        self.config.max_len_bytes = spec.max_len_bytes;
        self.select_all_on_capture = spec.select_all_on_capture;
        let text_changed = self.set_text_if_changed(&spec.text);
        let feedback_changed = self.set_feedback(spec.validation, spec.pending);

        Some(TextCellEditorSync {
            layout: text_changed || alignment_changed,
            paint:  text_changed || alignment_changed || feedback_changed,
        })
    }
}
