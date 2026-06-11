// =============================================================================
// SPEC-HAL-335: TemporalSubstrate — Engine Modules
// =============================================================================
//
// Structural engines for time-positioned projection. Engines own invariants
// and resolve logic; they have no widget, layout, or rendering dependencies.
// =============================================================================

pub mod time_geometry;

pub use time_geometry::{
    HeaderCell, HeaderTier, TimeGeometryEngine, TimeGeometryResolution, TimeScale,
    WorkingCalendar,
};
