use std::sync::LazyLock;
use std::{
    collections::HashMap,
    fmt,
    sync::{
        atomic::{AtomicU32, Ordering},
        Mutex,
    },
};

/// Smart ID system for directive hierarchy
/// 64-bit layout: [Directive:40][Task:8][Operation:8][Instruction:8]
///
/// This allows:
/// - 1.1 trillion unique directives
/// - 256 tasks per directive
/// - 256 operations per task
/// - 256 instructions per operation
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CompositeId(pub u64);

// Global directive counter (directives are top-level, so this can be global)
static DIRECTIVE_COUNTER: AtomicU32 = AtomicU32::new(1);

// Parent-aware counter registry for hierarchical ID generation
struct CounterRegistry {
    // Map from directive_id to task counter
    task_counters: Mutex<HashMap<u64, u8>>,

    // Map from (directive_id, task_id) to operation counter
    operation_counters: Mutex<HashMap<(u64, u8), u8>>,

    // Map from (directive_id, task_id, operation_id) to instruction counter
    instruction_counters: Mutex<HashMap<(u64, u8, u8), u8>>,
}

impl CounterRegistry {
    fn new() -> Self {
        Self {
            task_counters: Mutex::new(HashMap::new()),
            operation_counters: Mutex::new(HashMap::new()),
            instruction_counters: Mutex::new(HashMap::new()),
        }
    }

    fn next_task_id(&self, directive_id: u64) -> u8 {
        let mut counters = self.task_counters.lock().unwrap();
        let counter = counters.entry(directive_id).or_insert(0);
        *counter = counter.saturating_add(1);
        *counter
    }

    fn next_operation_id(&self, directive_id: u64, task_id: u8) -> u8 {
        let mut counters = self.operation_counters.lock().unwrap();
        let counter = counters.entry((directive_id, task_id)).or_insert(0);
        *counter = counter.saturating_add(1);
        *counter
    }

    fn next_instruction_id(&self, directive_id: u64, task_id: u8, operation_id: u8) -> u8 {
        let mut counters = self.instruction_counters.lock().unwrap();
        let counter = counters
            .entry((directive_id, task_id, operation_id))
            .or_insert(0);
        *counter = counter.saturating_add(1);
        *counter
    }
}

static COUNTER_REGISTRY: LazyLock<CounterRegistry> = LazyLock::new(CounterRegistry::new);

// Bit layout constants
const DIRECTIVE_BITS: u32 = 40;
const TASK_BITS: u32 = 8;
const OPERATION_BITS: u32 = 8;
const INSTRUCTION_BITS: u32 = 8;

const DIRECTIVE_SHIFT: u32 = TASK_BITS + OPERATION_BITS + INSTRUCTION_BITS;
const TASK_SHIFT: u32 = OPERATION_BITS + INSTRUCTION_BITS;
const OPERATION_SHIFT: u32 = INSTRUCTION_BITS;

const DIRECTIVE_MASK: u64 = ((1u64 << DIRECTIVE_BITS) - 1) << DIRECTIVE_SHIFT;
const TASK_MASK: u64 = ((1u64 << TASK_BITS) - 1) << TASK_SHIFT;
const OPERATION_MASK: u64 = ((1u64 << OPERATION_BITS) - 1) << OPERATION_SHIFT;
const INSTRUCTION_MASK: u64 = (1u64 << INSTRUCTION_BITS) - 1;

impl CompositeId {
    /// Create a new directive ID (top-level)
    pub fn new_directive() -> Self {
        let id = DIRECTIVE_COUNTER.fetch_add(1, Ordering::SeqCst);
        Self::from_parts(id as u64, 0, 0, 0)
    }

    /// Create a task ID within a directive
    pub fn new_task(directive_id: u64) -> Self {
        let task_id = COUNTER_REGISTRY.next_task_id(directive_id);
        Self::from_parts(directive_id, task_id, 0, 0)
    }

    /// Create an operation ID within a task
    pub fn new_operation(directive_id: u64, task_id: u8) -> Self {
        let op_id = COUNTER_REGISTRY.next_operation_id(directive_id, task_id);
        Self::from_parts(directive_id, task_id, op_id, 0)
    }

    /// Create an instruction ID within an operation
    pub fn new_instruction(directive_id: u64, task_id: u8, operation_id: u8) -> Self {
        let instruction_id =
            COUNTER_REGISTRY.next_instruction_id(directive_id, task_id, operation_id);
        Self::from_parts(directive_id, task_id, operation_id, instruction_id)
    }

    /// Create an ID from components
    pub fn from_parts(directive: u64, task: u8, operation: u8, instruction: u8) -> Self {
        let id = ((directive & ((1 << DIRECTIVE_BITS) - 1)) << DIRECTIVE_SHIFT)
            | ((task as u64 & ((1 << TASK_BITS) - 1)) << TASK_SHIFT)
            | ((operation as u64 & ((1 << OPERATION_BITS) - 1)) << OPERATION_SHIFT)
            | (instruction as u64 & ((1 << INSTRUCTION_BITS) - 1));
        Self(id)
    }

    /// Decode into components
    pub fn components(&self) -> (u64, u8, u8, u8) {
        let directive = (self.0 & DIRECTIVE_MASK) >> DIRECTIVE_SHIFT;
        let task = ((self.0 & TASK_MASK) >> TASK_SHIFT) as u8;
        let operation = ((self.0 & OPERATION_MASK) >> OPERATION_SHIFT) as u8;
        let instruction = (self.0 & INSTRUCTION_MASK) as u8;
        (directive, task, operation, instruction)
    }

    /// Get just the directive ID portion
    pub fn directive_id(&self) -> u64 {
        (self.0 & DIRECTIVE_MASK) >> DIRECTIVE_SHIFT
    }

    /// Get just the task ID portion
    pub fn task_id(&self) -> u8 {
        ((self.0 & TASK_MASK) >> TASK_SHIFT) as u8
    }

    /// Get just the operation ID portion
    pub fn operation_id(&self) -> u8 {
        ((self.0 & OPERATION_MASK) >> OPERATION_SHIFT) as u8
    }

    /// Get the instruction ID portion
    pub fn instruction_id(&self) -> u8 {
        (self.0 & INSTRUCTION_MASK) as u8
    }

    /// Check if this ID belongs to a specific directive
    pub fn is_child_of_directive(&self, directive_id: u64) -> bool {
        self.directive_id() == directive_id
    }

    /// Check if this ID belongs to a specific task
    pub fn is_child_of_task(&self, directive_id: u64, task_id: u8) -> bool {
        self.directive_id() == directive_id && self.task_id() == task_id
    }

}

impl From<u64> for CompositeId {
    fn from(id: u64) -> Self {
        Self(id)
    }
}

impl From<CompositeId> for u64 {
    fn from(id: CompositeId) -> u64 {
        id.0
    }
}

impl fmt::Display for CompositeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (d, t, o, i) = self.components();
        write!(f, "CompositeId(d:{},t:{},o:{},i:{})", d, t, o, i)
    }
}
