//! Internal engine-path tests.
//!
//! This module exists intentionally and is NOT an alternative to `tests/`.
//!
//! - `tests/` contains integration tests and can only access public API.
//! - `src/tests/` contains internal invariants that must exercise
//!   private engine paths without widening visibility.
//!
//! Use this module ONLY when:
//! - The invariant depends on private functions or internal sequencing
//! - Exposing the function publicly would be architectural leakage
//!
//! RFC-HAL-133 Phase 2 engine-path guarantees are validated here.

#![cfg(test)]

mod linked_scroll_engine;
