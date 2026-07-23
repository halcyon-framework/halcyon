// SPEC-HAL-317: Agent Integration Architecture
//
// Event channel for agent observation of Halcyon applications.
// Fire-and-forget: if no agent is listening, events are dropped.
// INV-317-3: Channel is bounded, never blocks the render loop.

use serde::{Deserialize, Serialize};
use std::time::Instant;

/// A structured event emitted by the Halcyon engine for agent observation.
#[derive(Debug, Clone, Serialize)]
pub struct AgentEvent {
    #[serde(skip)]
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
#[derive(Debug, Clone, Serialize)]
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

    /// Response to a Query action.
    QueryResult {
        query: String,
        data: serde_json::Value,
    },

    /// Response to a composition action.
    CompositionResult {
        action: String,
        success: bool,
        widget_id: Option<u64>,
        message: String,
    },

    /// Blueprint snapshot data.
    BlueprintSnapshot {
        name: String,
        data: serde_json::Value,
    },

    /// SPEC-HAL-319: Compact diff text emitted after a batch of composition
    /// commands has been applied. Reports added/removed/modified widgets so
    /// the agent does not have to re-read the entire compact tree.
    CompositionDiff { diff: String },

    /// SPEC-HAL-321: Assembly composition result with multiple IDs.
    AssemblyResult {
        action: String,
        success: bool,
        assembly_id: u64,
        ids: serde_json::Value,
        message: String,
    },
}

/// Default channel capacity.
const AGENT_CHANNEL_CAPACITY: usize = 10_000;

/// Default result bound for targeted external widget discovery.
pub const DEFAULT_AGENT_FIND_LIMIT: usize = 32;

/// Hard result bound admitted by the development UI-control profile.
pub const MAX_AGENT_FIND_LIMIT: usize = 64;

/// Maximum child IDs returned by one bounded widget-state record.
pub const MAX_AGENT_WIDGET_CHILDREN: usize = 64;

/// Maximum UTF-8 bytes returned for one text or hint field.
pub const MAX_AGENT_WIDGET_TEXT_BYTES: usize = 4_096;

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

// ============================================================================
// SPEC-HAL-317 Phase 2: Agent Action Channel
// ============================================================================

/// An action the agent wants to perform on the UI.
/// Converted to FusedInputEvent and processed through the normal
/// dispatch pipeline. INV-317-1: same path as OS events.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentAction {
    /// Click a widget (pointer down + up at widget center).
    Click { widget_id: u64 },

    /// Double-click a widget.
    DoubleClick { widget_id: u64 },

    /// Type text into the focused widget.
    TypeText { text: String },

    /// Press a key.
    KeyPress {
        key: KeyCode,
        modifiers: AgentModifiers,
    },

    /// Focus a specific widget (Tab-equivalent).
    Focus { widget_id: u64 },

    /// Scroll a widget.
    Scroll { widget_id: u64, delta_y: f32 },

    /// A sequence of actions executed with inter-action delays.
    /// Processed by Tower — expanded into individual actions.
    /// The engine never sees this variant directly.
    Sequence(Vec<AgentAction>),

    /// SPEC-HAL-319: Add a widget to the tree.
    AddWidget {
        parent_id: u64,
        widget_type: String,
        index: Option<usize>,
        config: serde_json::Value,
        hint: Option<String>,
    },

    /// SPEC-HAL-319: Remove a widget and its subtree.
    RemoveWidget { widget_id: u64 },

    /// SPEC-HAL-319: Remove all children of a container.
    ClearChildren { widget_id: u64 },

    /// SPEC-HAL-319: Reparent a widget under a new parent.
    MoveWidget {
        widget_id: u64,
        new_parent_id: u64,
        index: Option<usize>,
    },

    /// SPEC-HAL-319: Update widget configuration.
    ConfigureWidget {
        widget_id: u64,
        config: serde_json::Value,
    },

    /// SPEC-HAL-319: Set agent hint on a node.
    SetHint { widget_id: u64, hint: String },

    /// SPEC-HAL-319: Capture the widget tree.
    /// `format = None` → full JSON blueprint (default).
    /// `format = Some("compact")` → compact text tree (~200 tokens for 100 widgets).
    Snapshot {
        name: String,
        #[serde(default)]
        format: Option<String>,
    },

    /// SPEC-HAL-321: Create a tabbed layout with N content regions.
    CreateTabLayout {
        parent_id: u64,
        tabs: Vec<String>,
        #[serde(default)]
        index: Option<usize>,
    },

    /// SPEC-HAL-321: Create a resizable two-region split layout.
    CreateSplitLayout {
        parent_id: u64,
        orientation: String,
        #[serde(default)]
        ratio: Option<f32>,
        #[serde(default)]
        index: Option<usize>,
    },

    /// SPEC-HAL-321: Create a labeled form section with content area.
    CreateFormSection {
        parent_id: u64,
        title: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        index: Option<usize>,
    },

    /// SPEC-HAL-321: Create a window region (wireframe — GroupBox representing a window).
    CreateWindowRegion {
        parent_id: u64,
        title: String,
        #[serde(default)]
        width: Option<f32>,
        #[serde(default)]
        height: Option<f32>,
        #[serde(default)]
        index: Option<usize>,
    },

    /// SPEC-HAL-321: Attach a design-intent annotation to a widget.
    Annotate { widget_id: u64, note: String },

    /// Set the window inner size.
    SetWindowSize { width: f32, height: f32 },

    /// Get the current window inner size.
    GetWindowSize {},

    /// Set whether the window is resizable.
    SetResizable { resizable: bool },

    /// Measure text width at theme font size.
    MeasureText { text: String, size: Option<f32> },

    /// Query the current UI state. Response arrives as AgentEventKind::QueryResult.
    Query(AgentQuery),
}

/// Read-only queries about the current UI state.
/// INV-317-2: Strictly read-only. No mutations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "query")]
pub enum AgentQuery {
    /// All widgets with basic info (type, bounds, focusable, visible).
    #[serde(rename = "visible_widgets")]
    VisibleWidgets,

    /// Current focus state (focused widget, capture mode, keyboard mode).
    #[serde(rename = "focus_state")]
    FocusState,

    /// Tab order — sequence of focusable widget IDs.
    #[serde(rename = "tab_order")]
    TabOrder,

    /// Full widget tree structure (IDs, types, parent/child).
    #[serde(rename = "widget_tree")]
    WidgetTree,

    /// Detailed state of a specific widget.
    #[serde(rename = "widget_state")]
    WidgetState { widget_id: u64 },

    /// Find widgets by type and/or label content.
    #[serde(rename = "find_widgets")]
    FindWidgets {
        widget_type: Option<String>,
        label_contains: Option<String>,
        #[serde(default)]
        limit: Option<usize>,
    },
}

/// Info about a single widget, returned by queries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentWidgetInfo {
    pub id: u64,
    pub widget_type: String,
    pub bounds: Option<[f32; 4]>,
    pub focusable: bool,
    pub focused: bool,
    pub hit_testable: bool,
    pub parent_id: Option<u64>,
    pub children: Vec<u64>,
    pub children_truncated: bool,
    pub label: Option<String>,
    pub hint: String,
}

/// Simplified modifier set for agent actions.
/// Avoids requiring the agent to construct internal Modifiers struct.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentModifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// Key codes exposed to agents. Mirrors the internal KeyCode enum
/// but only the commonly needed keys. Agents use string names
/// that are parsed into these.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum KeyCode {
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    Space,
    /// A printable character key.
    Char(char),
    /// Function key (F1-F12).
    F(u8),
}

/// The sending half for agents (agent → engine).
pub type AgentActionSender = crossbeam_channel::Sender<AgentAction>;

/// The receiving half for the engine (drains agent actions).
pub type AgentActionReceiver = crossbeam_channel::Receiver<AgentAction>;

/// Create a bounded agent action channel.
pub fn agent_action_channel() -> (AgentActionSender, AgentActionReceiver) {
    crossbeam_channel::bounded(1_000)
}
