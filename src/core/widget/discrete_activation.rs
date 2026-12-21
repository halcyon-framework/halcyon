//! HAL-425B: local lifetimes of an ordinary discrete activation participant.

use super::EventContext;
use crate::{
    core::event::{EventPhase, KeyCode, KeyEvent, PhysicalKeyCode, PointerButton, PointerEvent, PointerEventKind, PointerId},
    runtime::actions::{ActionActivationToken, ActionAvailability, ActionProjection},
};

/// Result of an already routed pointer event. An activated release authorizes
/// the widget's local response. Bound releases consume their original payload
/// internally and return `activated: false`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscretePointerTransition {
    Unrelated,
    Armed,
    OwnedMotion,
    Disarmed,
    DisarmedMotion,
    Released { activated: bool },
}

/// Local activation retired by an ordinary owner operation. An exit-disarmed
/// or enrollment-disarmed pointer may retain ownership until its terminal.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DiscreteActivationRetirement {
    pub pointer:  bool,
    pub keyboard: bool,
}

impl DiscreteActivationRetirement {
    pub fn changed(self) -> bool {
        self.pointer || self.keyboard
    }
}

struct PointerPress {
    pointer:  PointerId,
    eligible: bool,
    token:    Option<ActionActivationToken>,
}

#[derive(Clone, Copy)]
enum KeyboardPress {
    Raw { logical: KeyCode, physical: PhysicalKeyCode },
    Legacy,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyPairing {
    Unrelated,
    Matching,
    Incomparable,
}

impl KeyboardPress {
    fn pairing(self, key: &KeyEvent) -> KeyPairing {
        match self {
            Self::Raw { logical, physical } => match (physical == PhysicalKeyCode::Unknown, key.physical_key == PhysicalKeyCode::Unknown) {
                (false, false) if physical == key.physical_key => KeyPairing::Matching,
                (false, false) => KeyPairing::Unrelated,
                (true, true) if logical == key.key_code => KeyPairing::Matching,
                (true, true) => KeyPairing::Unrelated,
                _ if logical == key.key_code => KeyPairing::Incomparable,
                _ => KeyPairing::Unrelated,
            },
            Self::Legacy if matches!(key.key_code, KeyCode::Enter | KeyCode::Space | KeyCode::Character('i')) => KeyPairing::Matching,
            Self::Legacy => KeyPairing::Unrelated,
        }
    }
}

#[derive(Default, Clone, Copy)]
enum KeyboardLifetime {
    #[default]
    Idle,
    Armed(KeyboardPress, Option<ActionActivationToken>),
    Retired(KeyboardPress),
}

#[derive(Default)]
struct ManagedPresentation {
    projection:    Option<ActionProjection>,
    gate_revision: u64,
}

enum ActivationBinding {
    Managed(ManagedPresentation),
    Owner { activation: ActionActivationToken, gate_revision: u64 },
}

/// The ordinary discrete press/release state, owned by value by one Widget
/// mount (HAL-425B/C). It consumes routed facts and requests capture through
/// the existing EventContext. Hit geometry, enabledness and presentation
/// remain the widget's responsibilities. Only the existing action owner may
/// enroll and publish a managed presentation.
#[derive(Default)]
pub struct DiscreteActivationState {
    pointer:  Option<PointerPress>,
    keyboard: KeyboardLifetime,
    binding:  Option<Box<ActivationBinding>>,
}

impl DiscreteActivationState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pointer_eligible(&self) -> bool {
        self.pointer.as_ref().is_some_and(|press| press.eligible)
    }

    pub fn unfinished_pointer(&self) -> Option<PointerId> {
        self.pointer.as_ref().map(|press| press.pointer)
    }

    pub fn owns_pointer(&self, pointer: PointerId) -> bool {
        self.unfinished_pointer() == Some(pointer)
    }

    pub fn keyboard_armed(&self) -> bool {
        matches!(self.keyboard, KeyboardLifetime::Armed(..))
    }

    /// Read the original arm's pairing without consuming its ordinary terminal.
    pub(crate) fn matches_keyboard_release(&self, key: &KeyEvent) -> bool {
        !key.is_down && matches!(self.keyboard, KeyboardLifetime::Armed(press, _) if press.pairing(key) == KeyPairing::Matching)
    }

    /// Current owner-published presentation facts for ordinary layout and paint.
    /// The projection is observational. A copied token is not an activation.
    pub fn action_projection(&self) -> Option<&ActionProjection> {
        match self.binding.as_deref()? {
            ActivationBinding::Managed(managed) => managed.projection.as_ref(),
            ActivationBinding::Owner { .. } => None,
        }
    }

    pub(crate) fn is_managed(&self) -> bool {
        matches!(self.binding.as_deref(), Some(ActivationBinding::Managed(_)))
    }

    pub(crate) fn managed_gate_revision(&self) -> Option<u64> {
        match self.binding.as_deref()? {
            ActivationBinding::Managed(managed) => Some(managed.gate_revision),
            ActivationBinding::Owner { .. } => None,
        }
    }

    pub(crate) fn is_owner_bound(&self) -> bool {
        matches!(self.binding.as_deref(), Some(ActivationBinding::Owner { .. }))
    }

    pub(crate) fn is_bound(&self) -> bool {
        self.binding.is_some()
    }

    pub(crate) fn owner_gate_revision(&self) -> Option<u64> {
        match self.binding.as_deref()? {
            ActivationBinding::Owner { gate_revision, .. } => Some(*gate_revision),
            ActivationBinding::Managed(_) => None,
        }
    }

    fn binding_gate_revision(&self) -> Option<u64> {
        match self.binding.as_deref()? {
            ActivationBinding::Managed(managed) => Some(managed.gate_revision),
            ActivationBinding::Owner { gate_revision, .. } => Some(*gate_revision),
        }
    }

    pub(crate) fn advance_bound_gate_revision(&mut self) {
        let revision = match self.binding.as_deref_mut() {
            Some(ActivationBinding::Managed(managed)) => &mut managed.gate_revision,
            Some(ActivationBinding::Owner { gate_revision, .. }) => gate_revision,
            None => return,
        };
        *revision = revision.checked_add(1).expect("action gate revision exhausted");
    }

    /// INV-425C-I1: enrollment cannot convert a local arm into a managed one.
    pub(crate) fn enroll_managed(&mut self) -> DiscreteActivationRetirement {
        self.enroll_binding(ActivationBinding::Managed(ManagedPresentation::default()))
            .unwrap_or_default()
    }

    pub(crate) fn enroll_owner_activation(&mut self, activation: ActionActivationToken) -> Option<DiscreteActivationRetirement> {
        self.enroll_binding(ActivationBinding::Owner { activation, gate_revision: 0 })
    }

    fn enroll_binding(&mut self, binding: ActivationBinding) -> Option<DiscreteActivationRetirement> {
        if self.is_bound() {
            return None;
        }
        let pointer = self.pointer_eligible();
        self.disarm_pointer();
        let keyboard = self.retire_keyboard();
        self.binding = Some(Box::new(binding));
        Some(DiscreteActivationRetirement { pointer, keyboard })
    }

    /// Return the previous snapshot only for an actual projection change.
    pub(crate) fn replace_action_projection(&mut self, projection: Option<ActionProjection>) -> Option<Option<ActionProjection>> {
        let ActivationBinding::Managed(managed) = self.binding.as_deref_mut()? else {
            return None;
        };
        if managed.projection == projection {
            return None;
        }
        let token_changed = managed.projection.as_ref().map(|p| p.activation) != projection.as_ref().map(|p| p.activation);
        let previous = std::mem::replace(&mut managed.projection, projection);
        if token_changed {
            if let Some(press) = self.pointer.as_mut() {
                press.token = None;
            }
            if let KeyboardLifetime::Armed(_, token) = &mut self.keyboard {
                *token = None;
            }
        }
        Some(previous)
    }

    fn current_activation_token(&self) -> Option<ActionActivationToken> {
        match self.binding.as_deref()? {
            ActivationBinding::Managed(managed) => managed
                .projection
                .as_ref()
                .filter(|projection| projection.facts.availability == ActionAvailability::Enabled)
                .map(|projection| projection.activation),
            ActivationBinding::Owner { activation, .. } => Some(*activation),
        }
    }

    fn finish_activation(&self, cx: Option<&mut EventContext<'_>>, eligible: bool, token: Option<ActionActivationToken>) -> bool {
        let Some(revision) = self.binding_gate_revision() else {
            return eligible;
        };
        if eligible
            && let Some(token) = token
            && self.current_activation_token() == Some(token)
            && let Some(cx) = cx
        {
            // The common state's surviving original arm alone supplies this
            // private emission. AppRoot still qualifies the queued delivery.
            cx.emit_action_activation(token, revision);
        }
        false
    }

    /// Use the widget's actual containment/admission fact for this routed
    /// event. For Down, this is its existing press-admission geometry; for
    /// Move and Up, it is containment in its current allocated hit bounds.
    pub fn pointer_event(
        &mut self,
        cx: &mut EventContext<'_>,
        event: &PointerEvent,
        phase: EventPhase,
        eligible: bool,
        inside: bool,
    ) -> DiscretePointerTransition {
        use DiscretePointerTransition as Transition;

        if phase != EventPhase::Target {
            return Transition::Unrelated;
        }
        match event.kind {
            PointerEventKind::Down | PointerEventKind::DoubleClick | PointerEventKind::TripleClick => {
                if event.button != Some(PointerButton::Primary) || !eligible || !inside || self.pointer.is_some() {
                    return Transition::Unrelated;
                }
                self.pointer = Some(PointerPress {
                    pointer:  event.id,
                    eligible: true,
                    token:    self.current_activation_token(),
                });
                cx.capture_pointer(PointerButton::Primary);
                Transition::Armed
            }
            PointerEventKind::Move => {
                let Some(press) = self.pointer.as_mut().filter(|press| press.pointer == event.id) else {
                    return Transition::Unrelated;
                };
                if !press.eligible {
                    Transition::DisarmedMotion
                } else if eligible && inside {
                    Transition::OwnedMotion
                } else {
                    press.eligible = false;
                    press.token = None;
                    Transition::Disarmed
                }
            }
            PointerEventKind::Up if event.button == Some(PointerButton::Primary) => {
                let Some(press) = self.take_pointer(event.id) else {
                    return Transition::Unrelated;
                };
                Transition::Released {
                    activated: self.finish_activation(Some(cx), press.eligible && eligible && inside, press.token),
                }
            }
            _ => Transition::Unrelated,
        }
    }

    /// Clear a matching capture lifetime. Returns its previous eligibility,
    /// or None when this state did not own the pointer.
    pub fn cancel_pointer(&mut self, pointer: PointerId) -> Option<bool> {
        self.take_pointer(pointer).map(|press| press.eligible)
    }

    fn take_pointer(&mut self, pointer: PointerId) -> Option<PointerPress> {
        if self.owns_pointer(pointer) { self.pointer.take() } else { None }
    }

    /// Process the existing semantic keyboard activation callback. A raw key
    /// identity comes only from the actual admitted nonrepeat Down context.
    /// A legacy non-key invocation never becomes a physical pair.
    pub fn arm_keyboard(&mut self, cx: &EventContext<'_>, eligible: bool) -> bool {
        if !eligible || self.keyboard_armed() {
            return false;
        }
        let press = match cx.keyboard_activation_key() {
            Some(key) if key.is_down && !key.is_repeat => KeyboardPress::Raw {
                logical:  key.key_code,
                physical: key.physical_key,
            },
            Some(_) => return false,
            None if matches!(self.keyboard, KeyboardLifetime::Idle) => KeyboardPress::Legacy,
            None => return false,
        };
        self.keyboard = KeyboardLifetime::Armed(press, self.current_activation_token());
        true
    }

    /// Consume an admitted matching key release for local activation.
    /// Some(true) authorizes a local response, Some(false) consumes a lifetime
    /// without that permission, and None is unrelated or already retired.
    /// A managed terminal is consumed here without emitting an action.
    pub fn release_keyboard(&mut self, key: &KeyEvent, phase: EventPhase, eligible: bool) -> Option<bool> {
        self.release_keyboard_inner(None, key, phase, eligible)
    }

    /// Consume the same terminal with its ordinary routed context. A managed
    /// release emits its surviving original token internally and authorizes
    /// no local response. Local participants retain the ordinary result.
    pub fn release_keyboard_with_context(&mut self, cx: &mut EventContext<'_>, key: &KeyEvent, phase: EventPhase, eligible: bool) -> Option<bool> {
        self.release_keyboard_inner(Some(cx), key, phase, eligible)
    }

    fn release_keyboard_inner(&mut self, cx: Option<&mut EventContext<'_>>, key: &KeyEvent, phase: EventPhase, eligible: bool) -> Option<bool> {
        if phase != EventPhase::Target || key.is_down {
            return None;
        }
        match self.keyboard {
            KeyboardLifetime::Armed(press, token) => {
                let pairing = press.pairing(key);
                if pairing == KeyPairing::Unrelated {
                    return None;
                }
                self.keyboard = KeyboardLifetime::Idle;
                Some(self.finish_activation(cx, eligible && pairing == KeyPairing::Matching, token))
            }
            KeyboardLifetime::Retired(press) if press.pairing(key) != KeyPairing::Unrelated => {
                self.keyboard = KeyboardLifetime::Idle;
                None
            }
            _ => None,
        }
    }

    /// Retire local ownership on blur or owner retirement without activation.
    pub fn retire(&mut self) -> DiscreteActivationRetirement {
        DiscreteActivationRetirement {
            pointer:  self.pointer.take().is_some(),
            keyboard: self.retire_keyboard(),
        }
    }

    pub(crate) fn disarm_pointer(&mut self) {
        if let Some(press) = &mut self.pointer {
            press.eligible = false;
            press.token = None;
        }
    }

    pub(crate) fn retire_keyboard(&mut self) -> bool {
        if let KeyboardLifetime::Armed(press, _) = self.keyboard {
            self.keyboard = KeyboardLifetime::Retired(press);
            true
        } else {
            false
        }
    }

    /// The focused raw boundary owner may retire a suppressed terminal. A
    /// boundary never arms an interaction and ordinary Up is left for routing.
    pub(crate) fn observe_keyboard_boundary(&mut self, key: &KeyEvent, suppressed: bool) -> bool {
        match self.keyboard {
            KeyboardLifetime::Retired(press) if !key.is_repeat && press.pairing(key) != KeyPairing::Unrelated => {
                self.keyboard = KeyboardLifetime::Idle;
                false
            }
            KeyboardLifetime::Armed(press, _) if !key.is_down && suppressed && press.pairing(key) != KeyPairing::Unrelated => {
                self.keyboard = KeyboardLifetime::Idle;
                true
            }
            _ => false,
        }
    }
}
