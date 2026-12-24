//! Engine modules for row/column geometry, topology, temporal data and cell mechanics.
//!
//! [`hierarchical`](mod@crate::engines::hierarchical) publishes hierarchical row/window data;
//! [`column_geometry`](mod@crate::engines::column_geometry) supplies column resolution.
//! [`cell_mechanics`](mod@crate::engines::cell_mechanics) also works through existing layout,
//! paint and retained-widget owners. Each module's contract specifies its actual
//! data flow, dependencies and consumer responsibilities.

pub mod cell_mechanics;
pub mod cell_source;
pub mod column_geometry;
pub mod hierarchical;
pub mod route_geometry;
pub mod row_topology;
pub mod temporal;
pub mod virtualization;
