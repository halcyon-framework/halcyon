mod appearance;
mod content;
mod context;
mod geometry;
pub(crate) mod math;
mod raster;
mod snapshot;
mod viewport;

pub use appearance::{
    APPEARANCE_BLOCK_SIZE, AbiLayout3D, Appearance3DAdmissionError, AppearanceAdmissionBudget,
    AppearanceFallbackBindingContract, AppearanceSourceDiagnostic, AppearanceSourceDiagnosticLabel,
    AppearanceSourceLocation, AppearanceSourceRule, NAGA_ADAPTER_VERSION, OBJECT_BLOCK_SIZE,
    VIEW_BLOCK_SIZE, WGPU_ADAPTER_VERSION,
};
pub use content::{
    Appearance3DError, AppearanceMode, AppearanceSourceDescriptor, CANONICAL_COLOR_OFFSET,
    CANONICAL_NORMAL_OFFSET, CANONICAL_POSITION_OFFSET, CANONICAL_UV_OFFSET,
    CANONICAL_VERTEX_STRIDE, DEFAULT_LINEAR_VERTEX_COLOR, Geometry3DError, GeometryIndices,
    GeometrySemantics, GeometrySourceDescriptor, LinearVertexColorRgba8, TextureCoordinate2,
};
pub use context::{
    AppearanceHandle, AppearanceLease, Context3D, Context3DError, DeviceLimits3D,
    EffectiveLimits3D, GeometryHandle, GeometryLease, HardLimit3D, LimitProfile3D, PolicyBudget3D,
    PolicyLimits3D, ResourceKind3D, ResourceUsage3D,
};
pub(crate) use geometry::{CanonicalGeometryBytes, CanonicalIndexFormat};
pub use math::{
    LocalPoint3, LocalRay3, LocalVector3, Math3DError, ModelPlacement3, Orientation3,
    OrthographicProjection, PerspectiveFar, PerspectiveProjection, PositiveScale3, Projection3,
    Ray3, RayHit3, RayIntervalHit3, RenderRelativeTranslation3, RigidPose3, TriangleHit3,
    ViewDescriptor3, WorldPoint3, WorldVector3,
};
#[cfg(test)]
pub(crate) use raster::{HeadlessRaster3DError, HeadlessRasterOutput};
pub use snapshot::{
    DrawPacketDescriptor, ModelRevision, RasterMode, RenderSnapshot, RenderSnapshot3DError,
    RenderSnapshotChange, RenderSnapshotDescriptor,
};
#[cfg(test)]
pub(crate) use viewport::audit as viewport_audit;
pub use viewport::{
    SampleCount3D, Viewport3D, Viewport3DError, Viewport3DFailure, Viewport3DLifecycleState,
    Viewport3DRequestSerial, Viewport3DStatus, Viewport3DTargetCompatibilityKey, Viewport3DTuple,
    Viewport3DViewRevision,
};
