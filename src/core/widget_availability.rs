use crate::core::{
    paint::TrackDisplayStyle,
    widget::Widget,
    widget_tree::{NodeId, WidgetAccessError, WidgetMountToken, WidgetTree},
};
#[cfg(test)]
mod compact_readout_tests;
use crate::{
    utils::id::TreeWidgetId,
    widgets::{
        button::Button,
        checkbox::{AggregateCheckbox, AggregateSummary},
        color_picker_field::ColorPickerField,
        combo_box::ComboBox,
        date_time_picker::DateTimePicker,
        dropdown_menu::DropdownMenu,
        readout::{LabelValueReadout, StatusBadge},
        slider::Slider,
        spin_box::SpinBox,
        tag_input::TagInput,
        text_area::TextArea,
        text_edit::TextEdit,
        text_field::TextField,
    },
};
use std::cell::Cell;

/// Widget-local effective availability for an ordinary enabled-only participant
/// (HAL-425A). Store this value in the widget and return a reference to it from
/// `Widget::enabled_state` for the whole concrete mount lifetime.
///
/// Construction selects the initial state. Mounted changes are requested
/// through the existing availability lane and published by its engine owner.
/// The getter always reads the effective state, including during old-role
/// cancellation before publication.
pub struct WidgetEnabledState {
    enabled: Cell<bool>,
}

impl WidgetEnabledState {
    pub fn new(enabled: bool) -> Self {
        Self { enabled: Cell::new(enabled) }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.get()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetAvailabilityError {
    TreeUnavailable,
    TargetUnavailable,
    UnsupportedWidget,
    ReadOnlyUnsupported,
    ObsoleteMount,
}

impl std::fmt::Display for WidgetAvailabilityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "widget availability request rejected: {self:?}")
    }
}

impl std::error::Error for WidgetAvailabilityError {}

/// Failure to enqueue an enabled policy through a concrete widget handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetAvailabilityRequestError {
    /// Ordered mutation access failed before the availability request.
    Access(WidgetAccessError),
    /// The existing availability owner refused the request.
    Refused(WidgetAvailabilityError),
}

impl std::fmt::Display for WidgetAvailabilityRequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Access(error) => write!(f, "cannot access the widget for an availability request ({error})"),
            Self::Refused(error) => std::fmt::Display::fmt(error, f),
        }
    }
}

impl std::error::Error for WidgetAvailabilityRequestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Access(error) => Some(error),
            Self::Refused(error) => Some(error),
        }
    }
}

#[derive(Clone)]
pub(crate) struct PendingWidgetAvailability {
    pub mount:             WidgetMountToken,
    pub enabled:           Option<bool>,
    pub read_only:         Option<bool>,
    pub aggregate_summary: Option<AggregateSummary>,
}

impl PendingWidgetAvailability {
    pub(crate) fn owner(&self) -> TreeWidgetId {
        self.mount.owner()
    }

    fn resolve_for_settlement(&self, tree: &WidgetTree, result: &mut AvailabilitySettlement) -> Option<NodeId> {
        let owner = self.owner();
        if tree.owns_mount_tree(&self.mount)
            && self.mount.is_live()
            && let Some(node) = tree.find_node_by_widget_id(owner)
            && tree.concrete_mount(owner).as_ref() == Some(&self.mount)
        {
            return Some(node);
        }
        result.rejected.push((owner, WidgetAvailabilityError::ObsoleteMount));
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EffectiveWidgetAvailability {
    pub enabled:   bool,
    pub read_only: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct AggregateInputs {
    enabled: bool,
    summary: AggregateSummary,
}

impl AggregateInputs {
    fn published(widget: &dyn Widget) -> Option<Self> {
        let aggregate = widget.as_any().downcast_ref::<AggregateCheckbox>()?;
        Some(Self {
            enabled: aggregate.explicit_enabled(),
            summary: aggregate.summary(),
        })
    }

    fn effective(self) -> EffectiveWidgetAvailability {
        EffectiveWidgetAvailability {
            enabled:   AggregateCheckbox::effective_enabled(self.summary, self.enabled),
            read_only: None,
        }
    }
}

pub(crate) fn effective(widget: &dyn Widget) -> Option<EffectiveWidgetAvailability> {
    if let Some(inputs) = AggregateInputs::published(widget) {
        return Some(inputs.effective());
    }
    let any = widget.as_any();
    if let Some(slider) = any.downcast_ref::<Slider>()
        && slider.display_style() == TrackDisplayStyle::Track
    {
        return Some(EffectiveWidgetAvailability {
            enabled:   !slider.state().disabled,
            read_only: None,
        });
    }
    if let Some(spin) = any.downcast_ref::<SpinBox>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   spin.is_enabled(),
            read_only: None,
        });
    }
    if let Some(tags) = any.downcast_ref::<TagInput>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   tags.is_enabled(),
            read_only: None,
        });
    }
    if let Some(color) = any.downcast_ref::<ColorPickerField>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   color.is_enabled(),
            read_only: None,
        });
    }
    if let Some(picker) = any.downcast_ref::<DateTimePicker>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   picker.is_enabled(),
            read_only: None,
        });
    }
    if let Some(menu) = any.downcast_ref::<DropdownMenu>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   !menu.is_disabled(),
            read_only: None,
        });
    }
    if let Some(value) = any.downcast_ref::<LabelValueReadout>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   value.is_enabled(),
            read_only: None,
        });
    }
    if let Some(value) = any.downcast_ref::<StatusBadge>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   value.is_enabled(),
            read_only: None,
        });
    }
    if let Some(button) = any.downcast_ref::<Button>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   button.is_enabled(),
            read_only: None,
        });
    }
    if let Some(combo) = any.downcast_ref::<ComboBox>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   combo.is_enabled(),
            read_only: None,
        });
    }
    if let Some(field) = any.downcast_ref::<TextField>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   field.is_enabled(),
            read_only: Some(field.is_read_only()),
        });
    }
    if let Some(area) = any.downcast_ref::<TextArea>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   area.is_enabled(),
            read_only: Some(area.is_read_only()),
        });
    }
    if let Some(edit) = any.downcast_ref::<TextEdit>() {
        return Some(EffectiveWidgetAvailability {
            enabled:   edit.is_enabled(),
            read_only: Some(edit.is_read_only()),
        });
    }
    // INV-425A-ENROLL: ordinary enabled-only opt-in shares the existing adapter.
    widget.enabled_state().map(|state| EffectiveWidgetAvailability {
        enabled:   state.is_enabled(),
        read_only: None,
    })
}

pub(crate) fn publish(widget: &mut dyn Widget, policy: EffectiveWidgetAvailability) {
    // INV-425B-A1: the existing executor has retired router-owned roles before
    // publication. Retire any remaining local activation under the old policy.
    // INV-425C-I2: a restored effective gate never revives a queued delivery.
    let changed_bound_gate =
        widget.discrete_activation_state().is_some_and(|state| state.is_bound()) && effective(widget).is_some_and(|old| old.enabled != policy.enabled);
    if (changed_bound_gate || !policy.enabled)
        && let Some(state) = widget.discrete_activation_state_mut()
    {
        if changed_bound_gate {
            state.advance_bound_gate_revision();
        }
        if !policy.enabled {
            let retired = state.retire();
            if retired.changed() {
                widget.on_discrete_activation_retired(retired);
            }
        }
    }
    if let Some(spin) = widget.as_any_mut().downcast_mut::<SpinBox>() {
        spin.apply_availability_policy(policy.enabled);
    } else if let Some(slider) = widget.as_any_mut().downcast_mut::<Slider>() {
        slider.apply_availability_policy(policy.enabled);
    } else if let Some(tags) = widget.as_any_mut().downcast_mut::<TagInput>() {
        tags.apply_availability_policy(policy.enabled);
    } else if let Some(color) = widget.as_any_mut().downcast_mut::<ColorPickerField>() {
        color.apply_availability_policy(policy.enabled);
    } else if let Some(picker) = widget.as_any_mut().downcast_mut::<DateTimePicker>() {
        picker.apply_availability_policy(policy.enabled);
    } else if let Some(menu) = widget.as_any_mut().downcast_mut::<DropdownMenu>() {
        menu.apply_availability_policy(policy.enabled);
    } else if let Some(value) = widget.as_any_mut().downcast_mut::<LabelValueReadout>() {
        value.apply_availability_policy(policy.enabled);
    } else if let Some(value) = widget.as_any_mut().downcast_mut::<StatusBadge>() {
        value.apply_availability_policy(policy.enabled);
    } else if let Some(button) = widget.as_any_mut().downcast_mut::<Button>() {
        button.apply_availability_policy(policy.enabled);
    } else if let Some(combo) = widget.as_any_mut().downcast_mut::<ComboBox>() {
        combo.apply_availability_policy(policy.enabled);
    } else if let Some(field) = widget.as_any_mut().downcast_mut::<TextField>() {
        field.apply_availability_policy(policy.enabled, policy.read_only.unwrap());
    } else if let Some(area) = widget.as_any_mut().downcast_mut::<TextArea>() {
        area.apply_availability_policy(policy.enabled, policy.read_only.unwrap());
    } else if let Some(edit) = widget.as_any_mut().downcast_mut::<TextEdit>() {
        edit.apply_availability_policy(policy.enabled, policy.read_only.unwrap());
    } else if let Some(state) = widget.enabled_state() {
        // INV-425A-STATE/SETTLE: this owner holds exclusive widget access.
        debug_assert!(policy.read_only.is_none());
        state.enabled.set(policy.enabled);
    } else {
        unreachable!("availability target prevalidated by engine");
    }
}

pub(crate) fn observe_keyboard_boundary(
    tree: &mut crate::core::widget_tree::WidgetTree,
    state: &crate::core::event::InteractionDomainState,
    event: &crate::core::event::FusedInputEvent,
    suppressed: bool,
) {
    let Some(key) = event.key_event() else {
        return;
    };
    let Some(id) = state.focus_manager.focused().and_then(|owner| tree.find_node_by_widget_id(owner)) else {
        return;
    };
    let Some(node) = tree.node_mut(id) else {
        return;
    };
    // INV-425B-K3: the raw boundary is local bookkeeping for the current
    // focused participant, even when its ordinary key delivery is suppressed.
    if node
        .widget
        .discrete_activation_state_mut()
        .is_some_and(|activation| activation.observe_keyboard_boundary(&key, suppressed))
    {
        node.widget.on_discrete_activation_retired(crate::core::widget::DiscreteActivationRetirement {
            pointer:  false,
            keyboard: true,
        });
        tree.mark_paint_dirty(id);
    }
}

#[derive(Default)]
pub(crate) struct AvailabilitySettlement {
    pub changed:  Vec<TreeWidgetId>,
    pub rejected: Vec<(TreeWidgetId, WidgetAvailabilityError)>,
}

/// One frozen deferred batch. Lifecycle requests stay in the tree for the next boundary.
pub(crate) fn apply_pending_widget_availability(
    tree: &mut crate::core::widget_tree::WidgetTree,
    router: &mut crate::core::event_router::EventRouter,
    fusion: &mut crate::core::input_fusion::InputFusion,
    state: &mut crate::core::event::InteractionDomainState,
    _bindings: &mut crate::runtime::binding_registry::BindingRegistry,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
) -> AvailabilitySettlement {
    apply_pending_widget_availability_scoped(tree, router, fusion, state, text_engine, None, true)
}

pub(crate) fn apply_pending_widget_availability_in_root(
    tree: &mut crate::core::widget_tree::WidgetTree,
    router: &mut crate::core::event_router::EventRouter,
    fusion: &mut crate::core::input_fusion::InputFusion,
    state: &mut crate::core::event::InteractionDomainState,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    root: crate::core::widget_tree::NodeId,
    active: bool,
) -> AvailabilitySettlement {
    apply_pending_widget_availability_scoped(tree, router, fusion, state, text_engine, Some(root), active)
}

fn apply_pending_widget_availability_scoped(
    tree: &mut crate::core::widget_tree::WidgetTree,
    router: &mut crate::core::event_router::EventRouter,
    fusion: &mut crate::core::input_fusion::InputFusion,
    state: &mut crate::core::event::InteractionDomainState,
    text_engine: &mut dyn crate::core::text_engine::TextEngine,
    root: Option<crate::core::widget_tree::NodeId>,
    reconcile_ingress: bool,
) -> AvailabilitySettlement {
    use crate::core::event::KeyboardAuthorityMode;
    let requests = match root {
        Some(root) => tree.take_pending_widget_availability_in_root(root),
        None => tree.take_pending_widget_availability(),
    };
    let placements = tree.take_pending_split_pane_placements(root);
    let mut result = AvailabilitySettlement::default();
    let mut prepared = Vec::new();
    for request in requests {
        let Some(node) = request.resolve_for_settlement(tree, &mut result) else {
            continue;
        };
        let Some(old) = effective(tree.node(node).unwrap().widget.as_ref()) else {
            result.rejected.push((request.owner(), WidgetAvailabilityError::UnsupportedWidget));
            continue;
        };
        if request.read_only.is_some() && old.read_only.is_none() {
            result.rejected.push((request.owner(), WidgetAvailabilityError::ReadOnlyUnsupported));
            continue;
        }
        let published = AggregateInputs::published(tree.node(node).unwrap().widget.as_ref());
        let aggregate = published.map(|inputs| AggregateInputs {
            enabled: request.enabled.unwrap_or(inputs.enabled),
            summary: request.aggregate_summary.unwrap_or(inputs.summary),
        });
        if request.aggregate_summary.is_some() && aggregate.is_none() {
            result.rejected.push((request.owner(), WidgetAvailabilityError::UnsupportedWidget));
            continue;
        }
        let next = aggregate.map(AggregateInputs::effective).unwrap_or_else(|| EffectiveWidgetAvailability {
            enabled:   request.enabled.unwrap_or(old.enabled),
            read_only: request.read_only.or(old.read_only),
        });
        if next != old || aggregate != published {
            prepared.push((request, old, next, aggregate));
        }
    }
    let old_focus = state.focus_manager.focused();
    let mut disabled_focus = None;
    for (request, old, next, aggregate) in prepared {
        let owner = request.owner();
        let Some(mut node) = request.resolve_for_settlement(tree, &mut result) else {
            continue;
        };
        let disabling = old.enabled && !next.enabled;
        if disabling {
            router.cancel_widget_interaction_for_availability(tree, owner, state);
            let Some(current) = request.resolve_for_settlement(tree, &mut result) else {
                continue;
            };
            node = current;
            if state.focus_manager.focused() == Some(owner) && state.keyboard_mode == KeyboardAuthorityMode::Capture {
                state.keyboard_mode = KeyboardAuthorityMode::Navigation;
                router.notify_capture_leave_with_availability(tree, state, text_engine, true);
                let Some(current) = request.resolve_for_settlement(tree, &mut result) else {
                    continue;
                };
                node = current;
            }
        }
        let repaint = if let Some(inputs) = aggregate {
            tree.node_mut(node)
                .unwrap()
                .widget
                .as_any_mut()
                .downcast_mut::<AggregateCheckbox>()
                .expect("the same qualified aggregate mount")
                .publish_inputs(inputs.enabled, inputs.summary)
        } else {
            publish(tree.node_mut(node).unwrap().widget.as_mut(), next);
            true
        };
        // An editable ComboBox displays its mounted child even without a text session.
        if let Some(combo) = tree.node(node).unwrap().widget.as_any().downcast_ref::<ComboBox>()
            && combo.composite_visible()
            && let Some(child) = combo.composite_id().and_then(|id| tree.composite_child(id))
        {
            let policy = combo.composite_policy();
            let child_policy = EffectiveWidgetAvailability {
                enabled:   policy.enabled,
                read_only: Some(policy.read_only),
            };
            let widget = tree.node_mut(child).unwrap().widget.as_mut();
            if effective(widget) != Some(child_policy) {
                publish(widget, child_policy);
                tree.mark_paint_dirty(child);
            }
        }
        if repaint {
            tree.mark_paint_dirty(node);
        }
        result.changed.push(owner);
        if disabling && old_focus == Some(owner) {
            disabled_focus = Some(request.mount);
        }
    }
    if let Some(mount) = disabled_focus
        && tree.concrete_mount(mount.owner()).as_ref() == Some(&mount)
    {
        let owner = mount.owner();
        let next_focus = root
            .or(tree.root)
            .and_then(|root| state.focus_manager.next_after_availability_change(tree, root, owner));
        if let Some(next) = next_focus {
            router.request_focus_with_text_engine(tree, next, state, Some(text_engine));
        } else {
            router.clear_focus_with_text_engine(tree, state, Some(text_engine));
            state.focus_manager.retain_availability_focus_clear();
        }
        if let Some(root) = root.or(tree.root) {
            state.focus_manager.rebuild_focus_chain(tree, root);
        }
    }
    tree.settle_split_pane_placements(root, placements, router, state, text_engine);
    let gate = crate::core::event_router::EventRouter::relative_ingress_gate(state);
    if reconcile_ingress {
        fusion.reconcile_relative_ingress(gate.as_ref());
    }
    result
}
