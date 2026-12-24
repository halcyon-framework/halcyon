//! Temporal source contracts and structural time-positioned projection engines.
//!
//! [`IntervalSource`] supplies row/time descriptors; [`IntervalProjection`] retains the
//! culled identity snapshot. [`TimeGeometryEngine`] and [`LaneLayoutEngine`] resolve their
//! current geometry roles, while [`TemporalSubstrate`] coordinates frame inputs and
//! selection state. Descriptors include existing paint-color value data; actual widget
//! presentation and GPU drawing remain with consumers.
//!
//! The facade preserves the existing containment, emphasis, row, lane, projection,
//! substrate and time-geometry modules and reexports.

pub mod containment;
pub mod descriptors;
pub mod emphasis;
pub mod hts_rows;
pub mod interval_projection;
pub mod lane_layout;
pub mod substrate;
pub mod time_geometry;

pub use containment::{ContainmentPolicy, ContainmentSource, RootedContainmentSource};
pub use descriptors::{
    ArrowDescriptor, IntervalDescriptor, IntervalEdge, IntervalId, IntervalLayer, IntervalSource, IntervalStyle, MarkerDescriptor, MarkerStyle,
    RowBandDescriptor, TemporalDescriptors, TemporalInvalidationEvent,
};
pub use emphasis::{EmphasisRelation, EmphasisRole, EmphasisState};
pub use hts_rows::{RowGeometry, hts_rows};
pub use interval_projection::{IntervalProjection, TemporalFrameSnapshot};
pub use lane_layout::{LaneLayoutEngine, LanePolicy, MAX_LANES};
pub use substrate::{SharedTemporalSubstrate, TemporalIntent, TemporalSubstrate, TimeContext};
pub use time_geometry::{HeaderCell, HeaderTier, TimeGeometryEngine, TimeGeometryResolution, TimeScale, WorkingCalendar};
