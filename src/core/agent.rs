// SPEC-HAL-317: Agent Integration Architecture
//
// Event channel for agent observation of Halcyon applications.
// Fire-and-forget: if no agent is listening, events are dropped.
// INV-317-3: Channel is bounded, never blocks the render loop.

use std::time::Instant;

/// A structured event emitted by the Halcyon engine for agent observation.
#[derive(Debug, Clone)]
pub struct AgentEvent {
    pub timestamp: Instant,
    pub kind: AgentEventKind,
}

impl AgentEvent {
    pub fn new(kind: AgentEventKind) -> Self {
        Self {
            timestamp: Instant::now(),
            kind,
        }
    }
}

/// Categories of observable events.
#[derive(Debug, Clone)]
pub enum AgentEventKind {
    // -- Focus --
    /// Keyboard focus moved from one widget to another.
    FocusChanged { old: Option<u64>, new: Option<u64> },

    // -- Input (what the user did) --
    /// Pointer button pressed on a widget.
    PointerDown {
        widget_id: u64,
        button: u8,
        x: f32,
        y: f32,
    },

    /// Key pressed while a widget has focus.
    KeyDown { widget_id: u64, key: String },

    /// Text input received by a widget.
    TextInput { widget_id: u64, text: String },

    // -- Frame --
    /// A frame was rendered.
    FrameRendered { frame_number: u64, duration_us: u64 },

    // -- Custom (consumer-defined) --
    /// Application-level event emitted by the consumer.
    Custom { tag: String, payload: String },
}

/// Default channel capacity.
const AGENT_CHANNEL_CAPACITY: usize = 10_000;

/// The sending half, held by the engine. Cloneable for distribution
/// to subsystems that need to emit events.
pub type AgentEventSender = crossbeam_channel::Sender<AgentEvent>;

/// The receiving half, given to agents.
pub type AgentEventReceiver = crossbeam_channel::Receiver<AgentEvent>;

/// Create a bounded agent event channel.
/// Returns (sender_for_engine, receiver_for_agent).
pub fn agent_event_channel() -> (AgentEventSender, AgentEventReceiver) {
    crossbeam_channel::bounded(AGENT_CHANNEL_CAPACITY)
}

/// Non-blocking emit helper. Drops the event if channel is full or
/// no receiver exists. FORBID-317-3: never blocks.
#[inline]
pub fn emit(sender: &AgentEventSender, kind: AgentEventKind) {
    let _ = sender.try_send(AgentEvent::new(kind));
}
