// Composite widgets can fill deferred node references after mount. The
// layout helper checks completeness and seals the wiring for initial layout.

use std::fmt;

// Single-assignment storage for a reference that is wired after mount.
pub(crate) struct Deferred<T> {
    value:  Option<T>,
    sealed: bool,
}

impl<T> Deferred<T> {
    pub fn new() -> Self {
        Self::new_unset()
    }

    pub fn new_unset() -> Self {
        Self { value: None, sealed: false }
    }

    // Panics on a write after sealing or after a value was assigned.
    pub fn set(&mut self, v: T) {
        // SPEC-HAL-154 INV-SEAL-2 refuses a structural write after sealing.
        assert!(!self.is_sealed(), "Deferred::set called after seal (SPEC-HAL-154: wiring phase violation)");
        assert!(self.value.is_none(), "Deferred::set called twice (SPEC-HAL-154: single-assignment violation)");
        self.value = Some(v);
    }

    // Reads the assigned value by copy, even before sealing. Panics while unset.
    pub fn get(&self) -> T
    where
        T: Copy,
    {
        self.value.expect("Deferred::get called before value set (wiring incomplete)")
    }

    pub fn is_set(&self) -> bool {
        self.value.is_some()
    }

    // Panics if the holder is already sealed or the value is still unset.
    pub fn seal(&mut self) {
        assert!(!self.is_sealed(), "Deferred::seal called twice (SPEC-HAL-154: double-seal violation)");
        assert!(self.value.is_some(), "Deferred::seal called before value set (SPEC-HAL-154: wiring incomplete)");
        self.sealed = true;
    }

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
        f.debug_struct("Deferred").field("value", &self.value).field("sealed", &self.sealed).finish()
    }
}

impl<T: Clone> Clone for Deferred<T> {
    fn clone(&self) -> Self {
        Self {
            value:  self.value.clone(),
            sealed: self.sealed,
        }
    }
}

/// Hooks for wiring a widget's structural `NodeId` references after mount.
///
/// Under HAL-154, required references must be assigned before initial layout.
/// The engine uses these hooks to check completeness and seal the wiring
/// before the first successful layout.
pub trait DeferredWiring {
    /// Returns true if all required references are present.
    fn is_fully_wired(&self) -> bool;

    /// Seals the widget's completed wiring.
    ///
    /// The engine calls this once before the first successful layout. After
    /// sealing, a write through a wiring setter must panic in every build.
    fn seal(&mut self);

    /// Returns true if seal() has been called.
    fn is_sealed(&self) -> bool;
}

// Check completeness in all builds and call the seal hook when the
// widget reports unsealed wiring.
#[inline]
pub(crate) fn enforce_deferred_wiring(dw: &mut dyn DeferredWiring) {
    // SPEC-HAL-154 FORBID-SEAL-1 requires this completeness check in every build.
    assert!(dw.is_fully_wired(), "Layout called before deferred wiring complete (SPEC-HAL-154: INV-SEAL-ENG-1)");

    // SPEC-HAL-154 INV-SEAL-1 seals completed wiring at the live layout boundary.
    if !dw.is_sealed() {
        dw.seal();
    }
}

// Debug-only check of the seal flag for widgets exposing deferred wiring.
// The caller supplies the phase name for the diagnostic.
#[inline]
pub(crate) fn assert_sealed_for_phase(_widget: &dyn crate::core::widget::Widget, _phase: &'static str) {
    #[cfg(debug_assertions)]
    if let Some(dw) = _widget.deferred_wiring() {
        debug_assert!(dw.is_sealed(), "SPEC-HAL-154 VIOLATION: {} before seal. Widget has DeferredWiring but is not sealed.", _phase);
    }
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

    #[test]
    #[should_panic(expected = "Deferred::set called twice (SPEC-HAL-154: single-assignment violation)")]
    fn test_deferred_set_twice_panics() {
        let mut d: Deferred<u32> = Deferred::new();
        d.set(42);
        d.set(100); // Should panic - single-assignment
    }

    #[test]
    #[should_panic(expected = "Deferred::seal called twice (SPEC-HAL-154: double-seal violation)")]
    fn test_deferred_seal_twice_panics() {
        let mut d: Deferred<u32> = Deferred::new();
        d.set(42);
        d.seal();
        d.seal(); // Should panic - double-seal
    }
}
