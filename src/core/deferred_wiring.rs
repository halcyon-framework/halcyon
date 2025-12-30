// ============================================================================
// Deferred Wiring Pattern (Internal)
// ============================================================================
//
// Reusable mechanism for composite widgets that require NodeIds wired after
// tree mount but before first layout.
//
// Lifecycle:
//   1. Widget constructed with placeholders (Deferred::new())
//   2. NodeIds wired exactly once after tree mount (Deferred::set())
//   3. Sealed before first layout (Deferred::seal())
//
// After sealing:
//   - Wiring MUST NOT change (hard panic in all builds)
//   - Widget is immutable w.r.t. structural topology
//
// RFC-HAL-154: Enforcement MUST be hard failures in release builds.
// FORBID-SEAL-1: Debug-only enforcement is forbidden.
//
// This is NOT convenience. This is architectural pressure to prevent:
//   - Partial trees
//   - Dynamic re-parenting
//   - "Just set it later" hacks

use std::fmt;

/// Deferred value holder with seal-after-layout semantics.
///
/// Avoids repeating "placeholder NodeId + sealed flag" everywhere.
/// This is the reusable primitive for composite widget wiring.
pub(crate) struct Deferred<T> {
    value: Option<T>,
    sealed: bool,
}

impl<T> Deferred<T> {
    /// Create a new deferred value holder (empty, unsealed).
    pub fn new() -> Self {
        Self {
            value: None,
            sealed: false,
        }
    }

    /// Set the deferred value.
    ///
    /// # Panics
    /// Panics if called after seal() (RFC-HAL-154).
    pub fn set(&mut self, v: T) {
        assert!(
            !self.sealed,
            "Deferred::set called after seal (RFC-HAL-154: wiring phase violation)"
        );
        self.value = Some(v);
    }

    /// Get the deferred value (copy).
    ///
    /// # Panics
    /// Panics if value was never set (wiring incomplete).
    pub fn get(&self) -> T
    where
        T: Copy,
    {
        self.value
            .expect("Deferred::get called before value set (wiring incomplete)")
    }

    /// Check if a value has been set.
    pub fn is_set(&self) -> bool {
        self.value.is_some()
    }

    /// Seal the deferred value, making it immutable.
    ///
    /// # Panics
    /// Panics if called without a value set (RFC-HAL-154).
    pub fn seal(&mut self) {
        assert!(
            self.value.is_some(),
            "Deferred::seal called before value set (RFC-HAL-154: wiring incomplete)"
        );
        self.sealed = true;
    }

    /// Check if this deferred value has been sealed.
    pub fn is_sealed(&self) -> bool {
        self.sealed
    }
}

impl<T> Default for Deferred<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for Deferred<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Deferred")
            .field("value", &self.value)
            .field("sealed", &self.sealed)
            .finish()
    }
}

impl<T: Clone> Clone for Deferred<T> {
    fn clone(&self) -> Self {
        Self {
            value: self.value.clone(),
            sealed: self.sealed,
        }
    }
}

/// INTERNAL: Trait for widgets that require NodeIds wired after tree mount
/// but before layout.
///
/// Lifecycle:
///   1. Constructed with placeholders
///   2. Wired exactly once
///   3. Sealed before first layout
///
/// After sealing:
///   - Wiring MUST NOT change
///   - Mutation is illegal (hard panic in all builds per RFC-HAL-154)
///
/// This trait is NOT public API and never exposed to users.
pub(crate) trait DeferredWiring {
    /// Returns true if all required references are present.
    fn is_fully_wired(&self) -> bool;

    /// Seal the widget.
    ///
    /// Must be called:
    ///   - Exactly once
    ///   - Before first layout
    ///
    /// After sealing:
    ///   - All setters must panic (release-mode enforcement)
    ///   - Widget is immutable w.r.t. wiring
    fn seal(&mut self);

    /// Returns true if seal() has been called.
    fn is_sealed(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deferred_basic_lifecycle() {
        let mut d: Deferred<u32> = Deferred::new();

        // Initially not set, not sealed
        assert!(!d.is_set());
        assert!(!d.is_sealed());

        // Set value
        d.set(42);
        assert!(d.is_set());
        assert!(!d.is_sealed());
        assert_eq!(d.get(), 42);

        // Seal
        d.seal();
        assert!(d.is_sealed());
        assert_eq!(d.get(), 42);
    }

    #[test]
    #[should_panic(expected = "Deferred::get called before value set")]
    fn test_deferred_get_before_set_panics() {
        let d: Deferred<u32> = Deferred::new();
        let _ = d.get();
    }

    #[test]
    #[should_panic(expected = "Deferred::seal called before value set")]
    fn test_deferred_seal_without_value_panics() {
        let mut d: Deferred<u32> = Deferred::new();
        d.seal();
    }

    #[test]
    #[should_panic(expected = "Deferred::set called after seal")]
    fn test_deferred_set_after_seal_panics() {
        let mut d: Deferred<u32> = Deferred::new();
        d.set(42);
        d.seal();
        d.set(100); // Should panic
    }
}
