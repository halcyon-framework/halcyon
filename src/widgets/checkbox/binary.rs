//! Binary-only value publication and integrated-cell presentation policy.

use super::{
    control::{ControlValue, ordinary_pointer_inside},
    *,
};

pub(super) struct BinaryPolicy {
    pub(super) state:             CheckboxState,
    pub(super) on_toggle_changed: Option<Box<dyn FnMut(bool)>>,
    pub(super) binding:           Option<(BindingKey, ChangeWriter)>,
}

impl BinaryPolicy {
    pub(super) fn new(checked: bool) -> Self {
        Self {
            state:             CheckboxState { checked, ..Default::default() },
            on_toggle_changed: None,
            binding:           None,
        }
    }
}

impl ControlValue for BinaryPolicy {
    const TYPE_NAME: &'static str = "Checkbox";
    fn disabled(&self) -> bool {
        self.state.disabled
    }
    fn active(&self) -> bool {
        self.state.active
    }
    fn set_active(&mut self, active: bool) {
        self.state.active = active;
    }
    fn mark(&self) -> visual::CheckMark {
        if self.state.checked { visual::CheckMark::Checked } else { visual::CheckMark::Empty }
    }
    fn apply(&mut self, event: CheckboxEvent) -> Option<bool> {
        let result = reduce_checkbox(&mut self.state, event);
        if let Some(checked) = result {
            if let Some(callback) = &mut self.on_toggle_changed {
                callback(checked);
            }
            if let Some((key, writer)) = &self.binding {
                writer.set_bool(*key, checked);
            }
        }
        result
    }
    fn cell_integrated(&self, labelled: bool, cx: &PaintContext) -> bool {
        !labelled && cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::CellIntegrated
    }
    fn pointer_inside(&self, cx: &EventContext, event: &PointerEvent, bounds: Size, content_width: f32, labelled: bool) -> bool {
        if !labelled && cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::CellIntegrated {
            let (x, y) = event.local_pos;
            x >= 0.0 && y >= 0.0 && x < bounds.width && y < bounds.height
        } else {
            ordinary_pointer_inside(event, bounds, content_width)
        }
    }
}
