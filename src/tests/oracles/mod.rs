//! Test oracles for RFC-HAL-188 data contract verification.
//!
//! This module provides canonical in-memory implementations used as semantic
//! references for testing. Production code MUST NOT depend on these oracles.
//!
//! ## Oracle Types
//!
//! - `BaselineDataOracle`: RFC-188 §15.1 baseline oracle — synchronous, in-memory,
//!   all-permissive, no failures, `Exact` extent, `Live` mode.

#![cfg(test)]

mod baseline_data_oracle;

pub use baseline_data_oracle::*;
