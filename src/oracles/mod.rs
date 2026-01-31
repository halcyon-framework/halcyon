//! RFC-HAL-188 Data Oracles
//!
//! This module contains canonical oracle implementations for the RFC-HAL-188
//! data adapter contract. These oracles serve as behavior references for testing
//! and as drop-in data sources for simple use cases.
//!
//! ## Available Oracles
//!
//! - `BaselineDataOracle`: RFC-188 §15.1 baseline oracle — synchronous, in-memory,
//!   no permissions barriers, no failures, `Exact` extent, `Live` mode.

mod baseline_data_oracle;

pub use baseline_data_oracle::*;
