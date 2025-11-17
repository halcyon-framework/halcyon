use std::sync::atomic::{AtomicU64, Ordering};

/// Unique identifier for widgets
/// Uses u64 to ensure no rollover on long-running trading applications
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(pub u64);

impl WidgetId {
    /// Create a new unique WidgetId
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        WidgetId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }

    /// Create a WidgetId from an explicit value (for testing/debugging)
    pub const fn from_raw(id: u64) -> Self {
        WidgetId(id)
    }

    /// Get the raw u64 value
    pub const fn raw(&self) -> u64 {
        self.0
    }
}

impl Default for WidgetId {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_widget_id_uniqueness() {
        let id1 = WidgetId::new();
        let id2 = WidgetId::new();
        assert_ne!(id1, id2);
    }
}
