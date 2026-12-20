//! HAL-425B: local lifetimes of an ordinary discrete activation participant.

use super::EventContext;
use crate::core::event::{EventPhase, KeyCode, KeyEvent, PhysicalKeyCode, PointerButton, PointerEvent, PointerEventKind, PointerId};

/// Result of an already routed pointer event. An activated release authorizes
/// the widget's local response; it does not confer any action-owner authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscretePointerTransition {
    Unrelated,
    Armed,
    OwnedMotion,
    Disarmed,
    DisarmedMotion,
    Released { activated: bool },
}

/// Local lifetimes cleared by an ordinary owner retirement. An exit-disarmed
/// pointer still counts as an owned pointer until its terminal.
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
    Armed(KeyboardPress),
    Retired(KeyboardPress),
}

/// The ordinary discrete press/release state, owned by value by one Widget
/// mount (HAL-425B). It consumes routed facts and requests capture through
/// the existing EventContext. Hit geometry, enabledness, presentation and
/// the action performed on activation remain the widget's responsibilities.
#[derive(Default)]
pub struct DiscreteActivationState {
    pointer:  Option<PointerPress>,
    keyboard: KeyboardLifetime,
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
        matches!(self.keyboard, KeyboardLifetime::Armed(_))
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
                    Transition::Disarmed
                }
            }
            PointerEventKind::Up if event.button == Some(PointerButton::Primary) => {
                let Some(armed) = self.cancel_pointer(event.id) else {
                    return Transition::Unrelated;
                };
                Transition::Released {
                    activated: armed && eligible && inside,
                }
            }
            _ => Transition::Unrelated,
        }
    }

    /// Clear a matching capture lifetime. Returns its previous eligibility,
    /// or None when this state did not own the pointer.
    pub fn cancel_pointer(&mut self, pointer: PointerId) -> Option<bool> {
        self.owns_pointer(pointer).then(|| self.pointer.take().expect("owned pointer").eligible)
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
        self.keyboard = KeyboardLifetime::Armed(press);
        true
    }

    /// Consume an admitted matching key release. Some(true) is an activation,
    /// Some(false) is a live lifetime retired without activation, and None is
    /// unrelated input or a terminal of an already retired lifetime.
    pub fn release_keyboard(&mut self, key: &KeyEvent, phase: EventPhase, eligible: bool) -> Option<bool> {
        if phase != EventPhase::Target || key.is_down {
            return None;
        }
        match self.keyboard {
            KeyboardLifetime::Armed(press) => {
                let pairing = press.pairing(key);
                if pairing == KeyPairing::Unrelated {
                    return None;
                }
                self.keyboard = KeyboardLifetime::Idle;
                Some(eligible && pairing == KeyPairing::Matching)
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
        }
    }

    pub(crate) fn retire_keyboard(&mut self) -> bool {
        if let KeyboardLifetime::Armed(press) = self.keyboard {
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
            KeyboardLifetime::Armed(press) if !key.is_down && suppressed && press.pairing(key) != KeyPairing::Unrelated => {
                self.keyboard = KeyboardLifetime::Idle;
                true
            }
            _ => false,
        }
    }
}
