//! Engine-internal tests (NOT integration tests).
//!
//! This module is **exceptional, deliberate, and limited**.
//!
//! ## Test Placement Rules
//!
//! - `tests/` (project root) = **integration tests**
//!   - Black-box testing through public API only
//!   - Compiles as a separate crate
//!   - Cannot access `pub(crate)` or private internals
//!
//! - `src/tests/` = **engine-internal tests**
//!   - White-box testing of internal mechanisms
//!   - Allowed to access `pub(crate)` and internal helpers
//!   - Used ONLY when integration tests are structurally impossible
//!
//! ## When to Use This Module
//!
//! - The invariant depends on private functions or internal sequencing
//! - Exposing the function publicly would be architectural leakage
//! - Testing requires `pub(crate)` accessors that should not be public API
//!
//! ## Current Tests
//!
//! - `focus_scroll_neutrality`: RFC-HAL-038 INV-FOCUS-ENTRY-SCROLL-NEUTRALITY
//!   (tests that first focus does not trigger scroll reveal)
//! - `linked_scroll_engine`: RFC-HAL-133 Phase 2 engine-path verification
//!   (tests private `process_linked_scroll_intents()`)
//! - `list_item_rebind`: RFC-HAL-134 Phase 8 transient state clearing
//!   (tests `pub(crate)` accessors for on_rebind() verification)
//! - `interaction_domain_isolation`: RFC-HAL-151 per-window domain isolation
//!   (tests active-window gate and focus-loss teardown)
//! - `tabular_substrate`: RFC-HAL-164 substrate invariant verification
//!   (10k-row scroll/hit-test/navigation/selection invariants)
//! - `list_view_smoke`: RFC-HAL-187/188 ListView skeleton + selection authority tests
//!   (tests skeleton rendering, invalidation, no index leakage, substrate authority)
//! - `rfc_hal_189_enforcement`: RFC-HAL-189 row/cell reuse + dirty flag enforcement
//!   (tests reuse on reorder/scroll/invalidation, recreation ONLY on identity death)
//! - `rfc_hal_188_contract`: RFC-HAL-188 contract wiring verification
//!   (tests ListView depends on DataSource trait, invalidation→dirty mapping)

#![cfg(test)]

mod focus_scroll_neutrality;
mod interaction_domain_isolation;
mod linked_scroll_engine;
mod list_item_rebind;
mod list_view_smoke;
pub mod oracles;
mod rfc_hal_188_contract;
mod rfc_hal_189_enforcement;
mod tabular_substrate;
