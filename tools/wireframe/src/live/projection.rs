//! Property projection distinguishes retained writes from construction inputs.

use halcyon::{
    core::{
        composition::set_child_flex,
        widget::Widget,
        widget_tree::{WidgetHandle, WidgetInvalidation, WidgetTree},
    },
    prelude::{Flex, Label, TextField},
    widgets::{
        auxiliary_text::AuxiliaryText, checkbox::Checkbox, color_picker_field::ColorPickerField, container::Container, gauge::Gauge, linear_gauge::LinearGauge,
        progress_bar::ProgressBar, radio_group::RadioGroupEvent, radio_group_widget::RadioGroup, range_slider::RangeSlider,
        segmented_control::SegmentedControl, slider::Slider, sparkline::Sparkline, spin_box::SpinBox, switch::Switch, text_area::TextArea,
        time_picker::TimePicker,
    },
};

use super::{LiveError, controls, install::MountedNode, params};
use crate::{catalog::WidgetSpec, document::Node};

pub(super) fn retains(old: &WidgetSpec, new: &WidgetSpec) -> bool {
    if old == new {
        return true;
    }

    match (old, new) {
        (WidgetSpec::Flex(a), WidgetSpec::Flex(b)) => a.direction == b.direction && a.align_items == b.align_items,
        (WidgetSpec::Container(_), WidgetSpec::Container(_)) => true,
        (WidgetSpec::Card(a), WidgetSpec::Card(b)) => a.title == b.title,
        (WidgetSpec::WindowRegion(a), WidgetSpec::WindowRegion(b)) => a.title == b.title,
        (WidgetSpec::TabLayout(a), WidgetSpec::TabLayout(b)) => a.panels == b.panels,
        (WidgetSpec::TextField(_), WidgetSpec::TextField(_)) | (WidgetSpec::TextArea(_), WidgetSpec::TextArea(_)) => true,
        (WidgetSpec::Label(a), WidgetSpec::Label(b)) => a.size == b.size && a.color == b.color && a.target == b.target,
        (WidgetSpec::Switch(a), WidgetSpec::Switch(b)) => a.on == b.on,
        (WidgetSpec::Slider(a), WidgetSpec::Slider(b)) => (a.min, a.max, a.show_value, a.value_side) == (b.min, b.max, b.show_value, b.value_side),
        (WidgetSpec::SpinBox(a), WidgetSpec::SpinBox(b)) => (a.min, a.max, a.step, &a.label) == (b.min, b.max, b.step, &b.label),
        (WidgetSpec::RadioGroup(a), WidgetSpec::RadioGroup(b)) => a.options == b.options && b.selected.is_some(),
        (WidgetSpec::TimePicker(a), WidgetSpec::TimePicker(b)) => a.show_seconds == b.show_seconds,
        (WidgetSpec::SegmentedControl(a), WidgetSpec::SegmentedControl(b)) => a.options == b.options,
        (WidgetSpec::RangeSlider(a), WidgetSpec::RangeSlider(b)) => (a.min, a.max, &a.label) == (b.min, b.max, &b.label),
        (WidgetSpec::Gauge(a), WidgetSpec::Gauge(b)) => (a.min, a.max, &a.label) == (b.min, b.max, &b.label),
        (WidgetSpec::LinearGauge(a), WidgetSpec::LinearGauge(b)) => (a.min, a.max, &a.label) == (b.min, b.max, &b.label),
        (WidgetSpec::ProgressBar(_), WidgetSpec::ProgressBar(_))
        | (WidgetSpec::Checkbox(_), WidgetSpec::Checkbox(_))
        | (WidgetSpec::ColorPickerField(_), WidgetSpec::ColorPickerField(_))
        | (WidgetSpec::AuxiliaryText(_), WidgetSpec::AuxiliaryText(_))
        | (WidgetSpec::Sparkline(_), WidgetSpec::Sparkline(_)) => true,
        _ => false,
    }
}

pub(super) fn update(tree: &mut WidgetTree, parent: &WidgetHandle<Flex>, mounted: &MountedNode, old: &Node, new: &Node) -> Result<(), LiveError> {
    tree.resolve_widget(&mounted.control)?;
    let layout_changed = old.placement() != new.placement();
    if layout_changed {
        set_child_flex(tree, parent, &mounted.root, params(new))?;
    }

    let result = if old.widget == new.widget { Ok(()) } else { project(tree, mounted, &old.widget, &new.widget) };
    if result.is_err() && layout_changed {
        set_child_flex(tree, parent, &mounted.root, params(old)).expect("original layout remains admitted during rollback");
    }

    result
}

fn write<W: Widget>(tree: &mut WidgetTree, mounted: &MountedNode, apply: impl FnOnce(&mut W, &mut WidgetInvalidation)) -> Result<(), LiveError> {
    let checked = tree.typed_widget_handle(&mounted.control)?;
    tree.update_widget(&checked, apply)?;

    Ok(())
}

fn project(tree: &mut WidgetTree, mounted: &MountedNode, old: &WidgetSpec, new: &WidgetSpec) -> Result<(), LiveError> {
    match (old, new) {
        (WidgetSpec::Flex(_), WidgetSpec::Flex(p)) => write(tree, mounted, |widget: &mut Flex, effects| {
            widget.set_spacing(p.spacing);
            effects.invalidate_layout();
        }),
        (WidgetSpec::Container(_), WidgetSpec::Container(p)) => dimensions(tree, mounted, p.width, p.height),
        (WidgetSpec::WindowRegion(_), WidgetSpec::WindowRegion(p)) => dimensions(tree, mounted, p.width, p.height),
        (WidgetSpec::Card(_), WidgetSpec::Card(p)) => write(tree, mounted, |widget: &mut controls::CardSurface, effects| {
            widget.radius = p.radius;
            effects.invalidate_paint();
        }),
        (WidgetSpec::TabLayout(_), WidgetSpec::TabLayout(p)) => {
            let tabs = mounted.tabs.as_ref().expect("installed TabLayout");
            let index = p.panels.iter().position(|panel| panel.key == p.selected).expect("validated selection");
            tree.read_widget(&tabs.switcher, |_| ())?;
            tree.update_widget(&tabs.selector, |selector, effects| {
                selector.set_selected(index);
                effects.invalidate_paint();
            })?;
            tree.update_widget(&tabs.switcher, |_, effects| {
                tabs.active.set(index);
                effects.invalidate_layout();
            })?;

            Ok(())
        }
        (WidgetSpec::TextField(before), WidgetSpec::TextField(after)) => {
            // Updating a placeholder never writes the user's current preview text.
            let field = tree.typed_widget_handle::<TextField>(&mounted.control)?;
            if before.placeholder != after.placeholder {
                tree.update_widget(&field, |field, effects| {
                    field.set_placeholder(&after.placeholder);
                    effects.invalidate_layout();
                })?;
            }
            if before.initial != after.initial {
                tree.set_text_field_text(&field, &after.initial)?;
            }

            Ok(())
        }
        (WidgetSpec::TextArea(_), WidgetSpec::TextArea(p)) => write(tree, mounted, |widget: &mut TextArea, effects| {
            widget.replace_text(&p.initial, effects);
        }),
        (WidgetSpec::Label(_), WidgetSpec::Label(p)) => {
            let label = tree.typed_widget_handle::<Label>(&mounted.control)?;
            tree.set_label_text(&label, p.text.as_str())?;

            Ok(())
        }
        (WidgetSpec::ProgressBar(_), WidgetSpec::ProgressBar(p)) => {
            let progress = tree.typed_widget_handle::<ProgressBar>(&mounted.control)?;
            tree.set_progress_value(&progress, p.value)?;

            Ok(())
        }
        (WidgetSpec::Checkbox(a), WidgetSpec::Checkbox(b)) => write(tree, mounted, |widget: &mut Checkbox, effects| {
            if a.checked != b.checked {
                widget.set_checked(b.checked);
                effects.invalidate_paint();
            }
            if a.label != b.label {
                widget.set_label(&b.label);
                effects.invalidate_layout();
            }
        }),
        (WidgetSpec::Switch(_), WidgetSpec::Switch(p)) => write(tree, mounted, |widget: &mut Switch, effects| {
            widget.set_label(&p.label);
            effects.invalidate_layout();
        }),
        (WidgetSpec::Slider(a), WidgetSpec::Slider(b)) => write(tree, mounted, |widget: &mut Slider, effects| {
            if a.value != b.value {
                widget.set_value(b.value);
                effects.invalidate_paint();
            }
            if a.style != b.style {
                widget.set_display_style(controls::track(b.style));
                effects.invalidate_layout();
            }
        }),
        (WidgetSpec::SpinBox(_), WidgetSpec::SpinBox(p)) => write(tree, mounted, |widget: &mut SpinBox, effects| {
            widget.set_value(p.value);
            effects.invalidate_layout();
        }),
        (WidgetSpec::RadioGroup(_), WidgetSpec::RadioGroup(p)) => write(tree, mounted, |widget: &mut RadioGroup, effects| {
            let selected = controls::radio_index(p).expect("validated selection for retained radio update");
            widget.on_semantic_event(RadioGroupEvent::Select(selected));
            effects.invalidate_paint();
        }),
        (WidgetSpec::TimePicker(_), WidgetSpec::TimePicker(p)) => write(tree, mounted, |widget: &mut TimePicker, effects| {
            widget.set_value(controls::time(p.hour, p.minute, p.second));
            effects.invalidate_layout();
        }),
        (WidgetSpec::ColorPickerField(_), WidgetSpec::ColorPickerField(p)) => write(tree, mounted, |widget: &mut ColorPickerField, effects| {
            widget.set_color(p.color.map_or_else(|| ColorPickerField::new().color(), controls::color));
            effects.invalidate_paint();
        }),
        (WidgetSpec::SegmentedControl(_), WidgetSpec::SegmentedControl(p)) => write(tree, mounted, |widget: &mut SegmentedControl, effects| {
            widget.set_selected(p.selected);
            effects.invalidate_paint();
        }),
        (WidgetSpec::RangeSlider(_), WidgetSpec::RangeSlider(p)) => write(tree, mounted, |widget: &mut RangeSlider, effects| {
            widget.set_value(p.low, p.high);
            effects.invalidate_paint();
        }),
        (WidgetSpec::AuxiliaryText(_), WidgetSpec::AuxiliaryText(p)) => write(tree, mounted, |widget: &mut AuxiliaryText, effects| {
            widget.set_text(&p.text);
            effects.invalidate_layout();
        }),
        (WidgetSpec::Gauge(_), WidgetSpec::Gauge(p)) => write(tree, mounted, |widget: &mut Gauge, effects| {
            widget.set_value(p.value);
            effects.invalidate_paint();
        }),
        (WidgetSpec::LinearGauge(_), WidgetSpec::LinearGauge(p)) => write(tree, mounted, |widget: &mut LinearGauge, effects| {
            widget.set_value(p.value);
            effects.invalidate_paint();
        }),
        (WidgetSpec::Sparkline(_), WidgetSpec::Sparkline(p)) => write(tree, mounted, |widget: &mut Sparkline, effects| {
            widget.set_data(p.data.clone());
            effects.invalidate_paint();
        }),
        _ => unreachable!("only retained properties reach checked projection"),
    }
}

fn dimensions(tree: &mut WidgetTree, mounted: &MountedNode, width: Option<f32>, height: Option<f32>) -> Result<(), LiveError> {
    write(tree, mounted, |widget: &mut Container, effects| {
        widget.fixed_width = width;
        widget.fixed_height = height;
        effects.invalidate_layout();
    })
}
