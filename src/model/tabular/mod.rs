//! Shared column configuration, row-height queries and row-expansion state.
//!
//! [`column`](mod@column) stores column identities, raw configuration and model order;
//! [`row_heights`] tracks row counts and heights; [`row_expansion`] tracks
//! expansion membership and policy. Engines and retained widgets consume these
//! values through their existing geometry, layout and input owners. Mutating a
//! model does not itself invalidate a widget tree or schedule a frame.

pub mod column;
pub mod row_expansion;
pub mod row_heights;
