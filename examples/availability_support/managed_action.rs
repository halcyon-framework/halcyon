//! An ordinary external action presentation and its application-owned example.

use halcyon::{
    core::{
        app::{Screen, ScreenContext, ScreenFrameContext},
        appearance::{AppearanceSurface, ComponentAppearanceFacts, ContentSide},
        composition::{flex, mount, split_pane, widget},
        event::{CancellationReason, Event, EventPhase, PointerId},
        icon::{IconId, IconSize},
        layout::{Alignment, Axis, Constraints, EdgeInsets, FlexParams, LayoutResult, Padding},
        math::{RectF, Size},
        paint::Color,
        widget::{
            DiscreteActivationState, DiscretePointerTransition, EventContext, LayoutContext, PaintContext, UpdateContext, Widget, WidgetDowncast,
            WidgetEnabledState,
        },
        widget_tree::{NodeId, WidgetHandle, WidgetInvalidation},
    },
    prelude::{Button, Flex, Label},
    runtime::actions::{
        ActionAvailability, ActionClaim, ActionDefinition, ActionExposure, ActionId, ActionKey, ActionMark, ActionOutcome, ActionProjection, ActionProviderId,
        ActionRefusal, ActionRequest, ActionSchema, ActionSubject, ActionTarget,
    },
    utils::id::WidgetInternalId,
    widgets::split_pane::SplitPane,
};
use std::{any::Any, cell::RefCell, rc::Rc};

#[path = "managed_action/appearance.rs"]
mod appearance;
pub use appearance::{ControlAppearanceError, ControlSkin, ManagedActionAppearance, ManagedActionAppearanceSnapshot};

/// A painted presentation with no business callback or independent action
/// selection. The existing managed owner supplies the operation and facts.
pub struct ManagedActionControl {
    id:                   WidgetInternalId,
    enabled:              WidgetEnabledState,
    activation:           DiscreteActivationState,
    allocated:            Size,
    requested_appearance: ManagedActionAppearance,
    appearance:           Option<ManagedActionAppearanceSnapshot>,
    appearance_pending:   bool,
    hovered:              bool,
}

impl ManagedActionControl {
    pub fn new(enabled: bool) -> Self {
        Self {
            id:         WidgetInternalId::new(),
            enabled:    WidgetEnabledState::new(enabled),
            activation: DiscreteActivationState::new(),
            allocated:  Size::zero(),
            requested_appearance: ManagedActionAppearance::from_theme(&halcyon::core::theme::Theme::light(), ControlSkin::Solid, Padding::symmetric(12.0, 10.0), 0)
                .expect("authored default solid profile"),
            appearance: None,
            appearance_pending: true,
            hovered: false,
        }
    }

    fn content(projection: Option<&ActionProjection>) -> (&str, Option<IconId>, ActionMark) {
        projection.map_or(("Unavailable", None, ActionMark::None), |p| (p.label.as_str(), p.icon, p.facts.mark))
    }

    fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= 0.0 && y >= 0.0 && x < self.allocated.width && y < self.allocated.height
    }

    pub fn surface_color(&self) -> Color {
        if let Some(appearance) = &self.appearance {
            let AppearanceSurface::Solid(color) = &appearance.body().paint_values().surface else {
                unreachable!("admitted solid")
            };
            return *color;
        }
        if !self.enabled.is_enabled() {
            Color::from_hex(0x59636F)
        } else if self.activation.pointer_eligible() || self.activation.keyboard_armed() {
            Color::from_hex(0x30604D)
        } else {
            Color::from_hex(0x24566A)
        }
    }

    pub fn set_appearance(&mut self, appearance: ManagedActionAppearance) -> Result<(), ControlAppearanceError> {
        appearance.validate()?;
        if self.requested_appearance != appearance {
            self.requested_appearance = appearance;
            self.appearance_pending = true;
        }
        Ok(())
    }

    pub fn appearance_snapshot(&self) -> Option<&ManagedActionAppearanceSnapshot> {
        self.appearance.as_ref()
    }
}

impl WidgetDowncast for ManagedActionControl {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Widget for ManagedActionControl {
    fn theme_change_requires_layout(&self, previous: &halcyon::core::theme::Theme, next: &halcyon::core::theme::Theme) -> bool {
        // Prepared body/part metrics settle and invalidate in Update. Layout
        // additionally reads the current text size and decorative-slot spacing.
        previous.typography.font_size != next.typography.font_size || previous.spacing.s != next.spacing.s
    }

    fn id(&self) -> WidgetInternalId {
        self.id
    }
    fn enabled_state(&self) -> Option<&WidgetEnabledState> {
        Some(&self.enabled)
    }
    fn discrete_activation_state(&self) -> Option<&DiscreteActivationState> {
        Some(&self.activation)
    }
    fn discrete_activation_state_mut(&mut self) -> Option<&mut DiscreteActivationState> {
        Some(&mut self.activation)
    }
    fn supports_managed_action_presentation(&self) -> bool {
        true
    }

    fn on_action_projection_changed(&mut self, previous: Option<&ActionProjection>, effects: &mut WidgetInvalidation) {
        let (old_label, old_icon, old_mark) = Self::content(previous);
        let (label, icon, mark) = Self::content(self.activation.action_projection());
        if old_label != label {
            effects.invalidate_layout();
        } else if old_icon != icon || old_mark != mark {
            effects.invalidate_paint();
        }
    }

    fn layout(&mut self, cx: &mut LayoutContext, constraints: Constraints, _: &[NodeId]) -> LayoutResult {
        let (label, _, _) = Self::content(self.activation.action_projection());
        let glyph = IconSize::S.logical_px();
        let body = self
            .appearance
            .as_ref()
            .map_or_else(|| self.requested_appearance.body().metrics(), |a| *a.body().metrics());
        let marks = self
            .appearance
            .as_ref()
            .map_or_else(|| self.requested_appearance.marks().metrics(), |a| *a.marks()[0].metrics());
        let slot = glyph + marks.padding.horizontal() + cx.theme.spacing.s;
        let (width, height) = cx.text_engine.measure(label, cx.theme.typography.font_size);
        self.allocated = constraints
            .constrain(Size::new(width + slot * 2.0 + body.padding.horizontal(), height.max(glyph + marks.padding.vertical()) + body.padding.vertical()));
        LayoutResult::fit(self.allocated)
    }

    fn paint(&self, cx: &mut PaintContext, rect: RectF, _: &[NodeId]) {
        let Some(appearance) = &self.appearance else { return };
        assert_eq!(cx.appearance_facts(), Some(appearance.body().request().input.framework()), "paint uses the settled Update publication");
        let (label, icon, mark) = Self::content(self.activation.action_projection());
        let glyph = IconSize::S.logical_px();
        cx.scene.begin_clip(rect, None);
        appearance::paint_layers(cx, rect, appearance.body(), ContentSide::BeforeContent, true);
        let mut x = rect.x + appearance.body().metrics().padding.left;
        let mark_icon = match mark {
            ActionMark::On => Some(IconId::CHECK),
            ActionMark::Mixed => Some(IconId::MINUS),
            ActionMark::Off | ActionMark::None => None,
        };
        for (part, icon) in appearance.marks().iter().zip([mark_icon, icon]) {
            let padding = part.metrics().padding;
            let part_rect = RectF::new(x, rect.center().y - (glyph + padding.vertical()) * 0.5, glyph + padding.horizontal(), glyph + padding.vertical());
            appearance::paint_layers(cx, part_rect, part, ContentSide::BeforeContent, false);
            if let Some(definition) = icon.and_then(|id| cx.icon_registry.get(id)) {
                cx.scene
                    .push_icon(definition, x + padding.left, rect.center().y - glyph * 0.5, glyph, part.content_color(), 6);
            }
            appearance::paint_layers(cx, part_rect, part, ContentSide::AfterContent, false);
            x += part_rect.width + cx.theme.spacing.s;
        }
        let run = cx.text_engine.shape(label, cx.theme.typography.font_size);
        cx.text_engine
            .draw(&run, x, rect.center().y - run.height * 0.5, appearance.body().content_color(), 6, cx.scene);
        appearance::paint_layers(cx, rect, appearance.body(), ContentSide::AfterContent, true);
        cx.scene.end_clip();
    }

    fn update(&mut self, _: f32, cx: &mut UpdateContext) {
        let Some(framework) = cx.appearance_facts() else { return };
        let projection = self.activation.action_projection();
        let selected = [
            projection.is_some_and(|p| matches!(p.facts.mark, ActionMark::On | ActionMark::Mixed)),
            projection.is_some_and(|p| p.facts.availability == ActionAvailability::Enabled),
        ];
        let facts = ComponentAppearanceFacts {
            enabled: self.enabled.is_enabled(),
            hovered: self.hovered,
            pressed: self.activation.pointer_eligible() || self.activation.keyboard_armed(),
        };
        let next = self
            .requested_appearance
            .resolve(framework, facts, selected)
            .expect("validated ordinary discrete profile and owned selection facts");
        let layout_changed = self
            .appearance
            .as_ref()
            .is_none_or(|old| old.body().metrics() != next.body().metrics() || old.marks()[0].metrics() != next.marks()[0].metrics());
        let paint_changed = self.appearance.as_ref().is_none_or(|old| !old.same_paint(&next));
        self.appearance = Some(next);
        self.appearance_pending = false;
        if layout_changed {
            cx.invalidate_layout();
        }
        if paint_changed {
            cx.invalidate_paint();
        }
    }

    fn needs_update(&self) -> bool {
        self.appearance_pending
    }

    fn on_hover_enter(&mut self, cx: &mut EventContext) {
        self.hovered = true;
        cx.invalidate_paint();
    }
    fn on_hover_leave(&mut self, cx: &mut EventContext) {
        self.hovered = false;
        cx.invalidate_paint();
    }

    fn focusable(&self) -> bool {
        self.enabled.is_enabled()
    }
    fn accepts_keyboard_activation(&self) -> bool {
        self.enabled.is_enabled()
    }
    fn paints_own_focus_indicator(&self) -> bool {
        true
    }
    fn accepts_touch_pointer_input(&self) -> bool {
        true
    }

    fn handle_event(&mut self, cx: &mut EventContext, event: &Event, phase: EventPhase) -> bool {
        let enabled = self.enabled.is_enabled();
        match event {
            Event::Pointer(pointer) => {
                let inside = self.contains(pointer.local_pos);
                match self.activation.pointer_event(cx, pointer, phase, enabled, inside) {
                    DiscretePointerTransition::Armed | DiscretePointerTransition::Disarmed | DiscretePointerTransition::Released { .. } => {
                        cx.invalidate_paint();
                        true
                    }
                    DiscretePointerTransition::OwnedMotion | DiscretePointerTransition::DisarmedMotion => true,
                    DiscretePointerTransition::Unrelated => false,
                }
            }
            Event::Key(key) => {
                if self.activation.release_keyboard_with_context(cx, key, phase, enabled).is_some() {
                    cx.invalidate_paint();
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn on_keyboard_activate(&mut self, cx: &mut EventContext) {
        if self.activation.arm_keyboard(cx, self.enabled.is_enabled()) {
            cx.invalidate_paint();
        }
    }

    fn on_pointer_capture_cancel(&mut self, cx: &mut EventContext, pointer: PointerId, _: CancellationReason) {
        if self.activation.cancel_pointer(pointer).is_some() {
            cx.invalidate_paint();
        }
    }

    fn on_blur(&mut self, cx: &mut EventContext) {
        if self.activation.retire().changed() {
            cx.invalidate_paint();
        }
    }
}

// The example's existing ordinary Screen is the operation provider. Both
// presentations bind the same immutable typed request and current subject.
pub const ADD_CREDIT: ActionKey<u32> = ActionKey::parameterized(
    ActionId(9650),
    ActionSchema {
        name:    "example.credit.add",
        version: 1,
    },
);
const DEFINITIONS: &[ActionDefinition] = &[ADD_CREDIT.definition("example.credit.add", "Add credit", "Add credit to the current record", "Example")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreditRecord {
    A,
    B,
}

impl CreditRecord {
    fn index(self) -> usize {
        match self {
            Self::A => 0,
            Self::B => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Enabled,
    Disabled,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CreditState {
    pub active:  CreditRecord,
    pub credits: [u32; 2],
    pub offer:   Offer,
}

impl Default for CreditState {
    fn default() -> Self {
        Self {
            active:  CreditRecord::A,
            credits: [0; 2],
            offer:   Offer::Enabled,
        }
    }
}

impl CreditState {
    fn evaluate(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        let Some(&amount) = ADD_CREDIT.arguments(request) else {
            return ActionClaim::Absent;
        };
        if amount == 0 || amount > 4 {
            return ActionClaim::Rejected(ActionRefusal::InvalidRequest);
        }
        if subject.is_some_and(|subject| subject.value::<CreditRecord>() != Some(&self.active)) {
            return ActionClaim::Rejected(ActionRefusal::ObsoleteLifetime);
        }
        let mut facts = match self.offer {
            Offer::Enabled => halcyon::runtime::actions::ActionFacts::enabled(),
            Offer::Disabled => halcyon::runtime::actions::ActionFacts::disabled(Some("Credit entry paused".into())),
            Offer::Hidden => halcyon::runtime::actions::ActionFacts::hidden(),
        };
        facts.mark = if self.credits[self.active.index()] > 0 { ActionMark::On } else { ActionMark::Off };
        facts.label = Some(match self.active {
            CreditRecord::A => format!("Add {amount} to A"),
            CreditRecord::B => format!("Add {amount} to reserve record B"),
        });
        facts.icon = Some(IconId::PLUS);
        ActionClaim::present(ActionSubject::new(self.active), facts)
    }

    fn status(&self) -> String {
        format!("Record A: {} credits   ·   Record B: {} credits   ·   Current: {:?}", self.credits[0], self.credits[1], self.active)
    }
}

#[derive(Clone, Copy)]
pub enum CreditCommand {
    Current(CreditRecord),
    Offer(Offer),
    CustomGate(bool),
    ButtonGate(bool),
    CollapseCustom(bool),
    Skin(ControlSkin),
    Roomier,
    Theme(bool),
    TintTheme,
    LargerText,
}

#[derive(Clone)]
pub struct CreditMounts {
    pub managed:    WidgetHandle<ManagedActionControl>,
    pub button:     WidgetHandle<Button>,
    pub peer:       WidgetHandle<Label>,
    pub status:     WidgetHandle<Label>,
    pub split:      WidgetHandle<SplitPane>,
    pub custom_off: WidgetHandle<Button>,
    pub custom_on:  WidgetHandle<Button>,
}

/// Application-owned state and ordinary command input, shared with the host's
/// observers. It stores only domain values and exact captured handles.
#[derive(Clone, Default)]
pub struct CreditHost {
    state:    Rc<RefCell<CreditState>>,
    commands: Rc<RefCell<Vec<CreditCommand>>>,
    mounts:   Rc<RefCell<Option<CreditMounts>>>,
    provider: Rc<RefCell<Option<ActionProviderId>>>,
}

impl CreditHost {
    pub fn snapshot(&self) -> CreditState {
        self.state.borrow().clone()
    }
    pub fn mounts(&self) -> Option<CreditMounts> {
        self.mounts.borrow().clone()
    }
    pub fn provider(&self) -> Option<ActionProviderId> {
        self.provider.borrow().clone()
    }
    pub fn request(&self, command: CreditCommand) {
        self.commands.borrow_mut().push(command);
    }

    fn button(&self, name: &str, command: CreditCommand) -> Button {
        let host = self.clone();
        Button::with_text(name).on_click(move || host.request(command))
    }
}

pub struct CreditScreen {
    host:             CreditHost,
    bound:            bool,
    skin:             ControlSkin,
    padding:          Padding,
    style_generation: u64,
}

impl CreditScreen {
    pub fn new(host: CreditHost) -> Self {
        Self {
            host,
            bound: false,
            skin: ControlSkin::Solid,
            padding: Padding::symmetric(12.0, 10.0),
            style_generation: 1,
        }
    }
}

impl Screen for CreditScreen {
    fn mount(&mut self, cx: &mut ScreenFrameContext<'_>) {
        let mut managed_control = ManagedActionControl::new(true);
        managed_control
            .set_appearance(
                ManagedActionAppearance::from_theme(&cx.app.theme, self.skin, self.padding, self.style_generation).expect("authored current-theme selection"),
            )
            .expect("ordinary solid profile");
        let (root, ()) = cx
            .mount(
                flex(
                    Flex::column()
                        .with_padding(EdgeInsets::all(14.0))
                        .with_spacing(12.0)
                        .with_align_items(Alignment::Stretch),
                    (),
                )
                .capture(),
            )
            .expect("credit workspace");
        let parent = cx.tree.resolve_widget(&root).expect("current workspace");
        let peer = mount(cx.tree, parent, widget(Label::new("One operation, two independent presentations")).capture()).expect("readout");
        let status = mount(cx.tree, parent, widget(Label::new(self.host.snapshot().status())).capture()).expect("status");
        let row = || Flex::row().with_spacing(8.0).with_wrap();
        mount(
            cx.tree,
            parent,
            flex(
                row(),
                (
                    widget(self.host.button("Record A", CreditCommand::Current(CreditRecord::A))),
                    widget(self.host.button("Record B", CreditCommand::Current(CreditRecord::B))),
                    widget(self.host.button("Pause", CreditCommand::Offer(Offer::Disabled))),
                    widget(self.host.button("Hide action", CreditCommand::Offer(Offer::Hidden))),
                    widget(self.host.button("Restore action", CreditCommand::Offer(Offer::Enabled))),
                ),
            ),
        )
        .expect("owner command row");
        let (custom_off, custom_on, (), (), (), ()) = mount(
            cx.tree,
            parent,
            flex(
                row(),
                (
                    widget(self.host.button("Disable custom", CreditCommand::CustomGate(false))).capture(),
                    widget(self.host.button("Enable custom", CreditCommand::CustomGate(true))).capture(),
                    widget(self.host.button("Disable Button", CreditCommand::ButtonGate(false))),
                    widget(self.host.button("Enable Button", CreditCommand::ButtonGate(true))),
                    widget(self.host.button("Collapse", CreditCommand::CollapseCustom(true))),
                    widget(self.host.button("Expand", CreditCommand::CollapseCustom(false))),
                ),
            ),
        )
        .expect("presentation command row");
        mount(
            cx.tree,
            parent,
            flex(
                row(),
                (
                    widget(self.host.button("Solid style", CreditCommand::Skin(ControlSkin::Solid))),
                    widget(self.host.button("Outlined style", CreditCommand::Skin(ControlSkin::Outline))),
                    widget(self.host.button("Roomier style", CreditCommand::Roomier)),
                    widget(self.host.button("Light", CreditCommand::Theme(false))),
                    widget(self.host.button("Dark", CreditCommand::Theme(true))),
                    widget(self.host.button("Tint theme", CreditCommand::TintTheme)),
                    widget(self.host.button("Larger text", CreditCommand::LargerText)),
                ),
            ),
        )
        .expect("ordinary appearance commands");
        let (split, (((), button), ((), managed))) = mount(
            cx.tree,
            parent,
            split_pane(
                Axis::Horizontal,
                flex(
                    Flex::column().with_spacing(8.0).with_align_items(Alignment::Start),
                    (widget(Label::new("Ordinary Button")), widget(Button::with_text("Add credit")).capture()),
                ),
                flex(
                    Flex::column().with_spacing(8.0).with_align_items(Alignment::Start),
                    (widget(Label::new("Independent control")), widget(managed_control).capture()),
                ),
            )
            .initial_ratio(0.38)
            .leading_min(130.0)
            .trailing_min(200.0)
            .with_flex(FlexParams::flexible(1.0))
            .capture(),
        )
        .expect("ordinary retained presentation panels");
        self.host.mounts.replace(Some(CreditMounts {
            managed,
            button,
            peer,
            status,
            split,
            custom_off,
            custom_on,
        }));
        self.bound = false;
    }

    fn flush_pending_actions(&mut self, cx: &mut ScreenContext<'_>) {
        let Some(mounts) = self.host.mounts() else { return };
        let Some(provider) = cx.action_provider() else { return };
        let Some(tree) = cx.tree.as_deref_mut() else { return };
        if !self.bound {
            let exposure = ActionExposure::new(ADD_CREDIT.request(1), ActionTarget::current_subject(provider.clone()));
            cx.app
                .bind_action_widget_handle(tree, &mounts.managed, exposure.clone())
                .expect("external managed binding");
            cx.app
                .bind_action_button_handle(tree, &mounts.button, exposure)
                .expect("ordinary managed binding");
            self.host.provider.replace(Some(provider));
            self.bound = true;
        }
        let mut changed = false;
        let mut appearance_changed = false;
        for command in self.host.commands.borrow_mut().drain(..) {
            match command {
                CreditCommand::Current(record) => {
                    let mut state = self.host.state.borrow_mut();
                    changed |= state.active != record;
                    state.active = record;
                }
                CreditCommand::Offer(offer) => {
                    let mut state = self.host.state.borrow_mut();
                    changed |= state.offer != offer;
                    state.offer = offer;
                }
                CreditCommand::CustomGate(enabled) => cx.app.set_action_widget_gate_handle(tree, &mounts.managed, enabled).expect("live custom gate"),
                CreditCommand::ButtonGate(enabled) => cx.app.set_action_widget_gate_handle(tree, &mounts.button, enabled).expect("live Button gate"),
                CreditCommand::CollapseCustom(collapsed) => {
                    let mut placement = tree.read_widget(&mounts.split, SplitPane::placement).expect("live split");
                    placement.collapsed = collapsed;
                    tree.request_split_pane_placement(&mounts.split, placement).expect("live pane placement");
                }
                CreditCommand::Skin(skin) => {
                    self.skin = skin;
                    appearance_changed = true;
                }
                CreditCommand::Roomier => {
                    self.padding = Padding::symmetric(22.0, 14.0);
                    appearance_changed = true;
                }
                CreditCommand::Theme(dark) => {
                    cx.app.set_theme(if dark { halcyon::core::theme::Theme::dark() } else { halcyon::core::theme::Theme::light() });
                    appearance_changed = true;
                }
                CreditCommand::TintTheme => {
                    let mut theme = cx.app.theme.clone();
                    theme.colors.typography.primary = if theme.colors.typography.primary == Color::from_hex(0x195C50) {
                        Color::from_hex(0x493E81)
                    } else {
                        Color::from_hex(0x195C50)
                    };
                    cx.app.set_theme(theme);
                    appearance_changed = true;
                }
                CreditCommand::LargerText => {
                    let mut theme = cx.app.theme.clone();
                    theme.typography.font_size += 2.0;
                    cx.app.set_theme(theme);
                    appearance_changed = true;
                }
            }
        }
        if appearance_changed {
            self.style_generation += 1;
            let appearance =
                ManagedActionAppearance::from_theme(&cx.app.theme, self.skin, self.padding, self.style_generation).expect("authored current-theme skin");
            tree.update_widget(&mounts.managed, |widget, _| widget.set_appearance(appearance))
                .expect("live appearance target")
                .expect("solid consumer admission");
        }
        tree.set_label_text(&mounts.status, self.host.snapshot().status()).expect("live credit status");
        if changed {
            cx.invalidate_actions();
        }
    }

    fn action_definitions(&self) -> &[ActionDefinition] {
        DEFINITIONS
    }

    fn default_action_request(&self, id: ActionId) -> Option<ActionRequest> {
        (id == ADD_CREDIT.id()).then(|| ADD_CREDIT.request(1))
    }

    fn evaluate_action(&self, request: &ActionRequest, subject: Option<&ActionSubject>) -> ActionClaim {
        self.host.state.borrow().evaluate(request, subject)
    }

    fn execute_action(&mut self, cx: &mut ScreenContext<'_>, request: &ActionRequest, subject: &ActionSubject) -> ActionOutcome {
        let mut state = self.host.state.borrow_mut();
        match state.evaluate(request, Some(subject)) {
            ActionClaim::Present { facts, .. } if facts.availability == ActionAvailability::Enabled => {
                let record = state.active.index();
                state.credits[record] += *ADD_CREDIT.arguments(request).expect("admitted credit request");
                drop(state);
                cx.invalidate_actions();
                ActionOutcome::Handled
            }
            ActionClaim::Rejected(reason) => ActionOutcome::Rejected(reason),
            ActionClaim::Present { facts, .. } => match facts.availability {
                ActionAvailability::Disabled(reason) => ActionOutcome::Rejected(ActionRefusal::Disabled(reason)),
                ActionAvailability::Hidden => ActionOutcome::Rejected(ActionRefusal::Hidden),
                ActionAvailability::Enabled => unreachable!("handled enabled claim"),
            },
            ActionClaim::Absent => ActionOutcome::Rejected(ActionRefusal::Absent),
        }
    }

    fn take_rebuild_flag(&mut self) -> bool {
        false
    }
}
