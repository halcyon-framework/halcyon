//! Binary-only value publication and ListView presentation policy.

use super::{
    control::{ControlValue, IndicatorPresentation, ordinary_pointer_inside},
    *,
};

pub(super) struct BinaryPolicy {
    pub(super) state:                      CheckboxState,
    pub(super) on_toggle_changed:          Option<Box<dyn FnMut(bool)>>,
    pub(super) binding:                    Option<(BindingKey, ChangeWriter)>,
    pub(super) listview_full_cell_surface: bool,
}

impl BinaryPolicy {
    pub(super) fn new(checked: bool) -> Self {
        Self {
            state:                      CheckboxState { checked, ..Default::default() },
            on_toggle_changed:          None,
            binding:                    None,
            listview_full_cell_surface: false,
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
    fn presentation(&self, labelled: bool, cx: &PaintContext) -> IndicatorPresentation {
        IndicatorPresentation {
            integrated:   !labelled && cx.cell_editor_presentation() == crate::core::appearance::CellEditorPresentation::CellIntegrated,
            full_surface: self.listview_full_cell_surface,
        }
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
