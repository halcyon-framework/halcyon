//! SPEC-HAL-188 Data Oracles
//!
//! These fixtures provide predictable data for tests and examples. SPEC-HAL-188
//! supplies their design context.
//!
//! ## Architectural Boundary
//!
//! Keep concrete oracle use at the application edge. Preserve the adapter
//! boundary and widget snapshot consumption described in SPEC-HAL-188A.
//!
//! **Allowed consumers:**
//! - Tests (`src/tests/**`, `tests/**`)
//! - Examples (`examples/**`)
//! - Simple/demo applications
//! - Top-level application glue (e.g., `main.rs`)
//!
//! **Forbidden consumers:**
//! - UI widgets (`src/widgets/**`) — MUST depend only on contracts, never concrete oracles
//! - Runtime (`src/runtime/**`) — MUST remain oracle-agnostic
//! - Compositor (`src/compositor/**`) — MUST remain oracle-agnostic
//!
//! Violating this boundary causes the UI layer to optimize for "nice data" and
//! breaks virtualized, remote, denied, or partial data scenarios.
//!
//! ## Available Oracles
//!
//! - [`BaselineDataOracle`] is the synchronous, in-memory reference for
//!   SPEC-HAL-188 §15.1. It reports `Exact` extent and `Live` mode. Capabilities
//!   are permissive. Checked operations still examine row membership or token activity.

mod baseline_data_oracle;

pub use baseline_data_oracle::*;
