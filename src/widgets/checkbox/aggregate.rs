//! Application-projected aggregate selection over the ordinary indicator owner.

use super::{
    control::{ControlValue, reduce_interaction},
    visual::CheckMark,
    *,
};

/// Immutable counts for one explicit eligible membership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AggregateSummary {
    selected: usize,
    total:    usize,
}

/// Rejected aggregate counts; the previous projection remains intact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AggregateSummaryError {
    /// Attempted number of selected eligible members.
    pub selected: usize,
    /// Attempted total eligible membership.
    pub total:    usize,
}

impl std::fmt::Display for AggregateSummaryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "selected count {} exceeds membership {}", self.selected, self.total)
    }
}
impl std::error::Error for AggregateSummaryError {}

impl AggregateSummary {
    /// Validate counts without observing any widgets or members.
    pub fn new(selected: usize, total: usize) -> Result<Self, AggregateSummaryError> {
        if selected > total {
            Err(AggregateSummaryError { selected, total })
        } else {
            Ok(Self { selected, total })
        }
    }
    /// Number of selected eligible members.
    pub fn selected(self) -> usize {
        self.selected
    }
    /// Number of eligible members, including hidden or collapsed members.
    pub fn total(self) -> usize {
        self.total
    }
    /// Whether every member of a nonempty group is selected.
    pub fn is_all(self) -> bool {
        self.total > 0 && self.selected == self.total
    }
}

/// Private value policy for the shared ordinary control; not a Bool editor value.
pub(super) struct AggregateState {
    summary:          AggregateSummary,
    explicit_enabled: bool,
    focused:          bool,
    active:           bool,
    // Existing local key-pair qualification only; never enrolled or action-bound.
    keyboard:         crate::core::widget::DiscreteActivationState,
    on_request:       Option<Box<dyn FnMut(bool)>>,
}

impl ControlValue for AggregateState {
    const TYPE_NAME: &'static str = "AggregateCheckbox";
    fn disabled(&self) -> bool {
        !AggregateCheckbox::effective_enabled(self.summary, self.explicit_enabled)
    }
    fn active(&self) -> bool {
        self.active
    }
    fn set_active(&mut self, active: bool) {
        self.active = active;
    }
    fn mark(&self) -> CheckMark {
        if self.summary.selected == 0 {
            CheckMark::Empty
        } else if self.summary.is_all() {
            CheckMark::Checked
        } else {
            CheckMark::Partial
        }
    }
    fn begin_keyboard_press(&mut self, cx: &EventContext) -> bool {
        let available = !self.disabled();
        self.keyboard.arm_keyboard(cx, available)
    }
    fn keyboard_press_active(&self) -> bool {
        self.keyboard.keyboard_armed()
    }
    fn release_keyboard_press(&mut self, key: &KeyEvent) -> bool {
        let available = !self.disabled();
        self.keyboard.release_keyboard(key, EventPhase::Target, available).is_some()
    }
    fn retire_keyboard_press(&mut self) {
        self.keyboard.retire();
    }
    fn apply(&mut self, event: CheckboxEvent) -> Option<bool> {
        let unavailable = self.disabled();
        let result = reduce_interaction(unavailable, &mut self.focused, &mut self.active, event).then(|| !self.summary.is_all());
        if let Some(target) = result {
            if let Some(request) = &mut self.on_request {
                request(target);
            }
        }
        result
    }
}

/// One ordinary group-selection target whose value is owned by the application.
///
/// A qualified activation requests select-all for an empty/partial selection and
/// clear-all for a full group. It never changes the supplied summary. The group
/// owner validates and publishes any accepted operation, including its undo.
/// Empty membership is unavailable independently of the explicit disabled gate.
///
/// ```
/// use halcyon::widgets::checkbox::{AggregateCheckbox, AggregateSummary};
/// use std::{cell::RefCell, rc::Rc};
/// let choices = Rc::new(RefCell::new(vec![true, false, false]));
/// let owner = choices.clone();
/// let mut aggregate = AggregateCheckbox::new(AggregateSummary::new(1, 3)?)
///     .with_label("Include every destination")
///     .on_request(move |target| owner.borrow_mut().fill(target));
/// // Mount this control normally. Publish accepted membership with
/// // tree.request_aggregate_summary(&handle, AggregateSummary::new(3, 3)?).
/// // The published getter changes only at the ordinary availability cutoff.
/// assert_eq!(aggregate.summary().selected(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
/// The unmanaged two-argument Checkbox adapter is intentionally absent.
///
/// ```compile_fail,E0599
/// use halcyon::{core::{event::Event, math::RectF}, widgets::checkbox::AggregateCheckbox};
/// fn unmanaged(group: &mut AggregateCheckbox, event: &Event, rect: RectF) {
///     group.handle_event(event, rect);
/// }
/// ```
pub struct AggregateCheckbox {
    control: control::Control<AggregateState>,
}
control::forward_check_widget!(AggregateCheckbox);

#[cfg(test)]
#[path = "aggregate_tests.rs"]
mod tests;

impl AggregateCheckbox {
    pub(crate) fn effective_enabled(summary: AggregateSummary, explicit_enabled: bool) -> bool {
        explicit_enabled && summary.total() > 0
    }

    /// Construct a group control with one validated, copied summary.
    pub fn new(summary: AggregateSummary) -> Self {
        Self {
            control: control::Control::new(AggregateState {
                summary,
                explicit_enabled: true,
                focused: false,
                active: false,
                keyboard: crate::core::widget::DiscreteActivationState::new(),
                on_request: None,
            }),
        }
    }
    /// Supply the integrated label of this same input target at construction.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.control.label = Some(label.into());
        self
    }
    /// Read the currently accepted immutable projection.
    pub fn summary(&self) -> AggregateSummary {
        self.control.value.summary
    }
    /// Replace the single owner request callback.
    pub fn set_on_request(&mut self, request: impl FnMut(bool) + 'static) {
        self.control.value.on_request = Some(Box::new(request));
    }
    /// Install the owner request callback at construction.
    pub fn on_request(mut self, request: impl FnMut(bool) + 'static) -> Self {
        self.set_on_request(request);
        self
    }
    /// Read effective availability, including empty membership.
    pub fn is_disabled(&self) -> bool {
        self.control.value.disabled()
    }
    /// Configure initial explicit availability before mounting.
    /// Mounted policy changes use WidgetTree's enabled request operations.
    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.control.value.explicit_enabled = !disabled;
        self
    }

    pub(crate) fn explicit_enabled(&self) -> bool {
        self.control.value.explicit_enabled
    }

    // Called only by the mount-qualified HAL-108 owner after old-role retirement.
    pub(crate) fn publish_inputs(&mut self, enabled: bool, summary: AggregateSummary) -> bool {
        let old_enabled = !self.is_disabled();
        let summary_changed = self.summary() != summary;
        self.control.value.explicit_enabled = enabled;
        self.control.value.summary = summary;
        let gate_changed = old_enabled != !self.is_disabled();
        if summary_changed {
            self.control.project_mark();
        }
        if gate_changed && self.is_disabled() {
            self.retire_unavailable();
        }
        if gate_changed {
            self.control.paint_dirty = true;
        }
        summary_changed || gate_changed
    }
    fn retire_unavailable(&mut self) {
        self.control.value.retire_keyboard_press();
        self.control.value.focused = false;
        self.control.value.active = false;
        self.control.retire_unavailable_presentation();
    }
}
