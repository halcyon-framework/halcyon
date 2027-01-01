//! Checked, opt-in unlinked material-source ingress (HAL-370/R-024–028).
//!
//! Descriptors are producer facts in ORIGINAL mesh-local / HAL WORLD space.
//! Admission freezes them through the existing Context3D resource owners; this
//! module neither imports assets nor creates tangents, mips, lights or shaders.
//! This engineering surface is a candidate for separately qualified S3 use.
//!
//! Admit immutable geometry and each present texture/sampler first, then a
//! material, flat packet snapshot, matching model, and complete certified scene.
//! `Viewport3D::new_pbr` or `request_pbr_scene` consumes that scene through the
//! original unlinked writer. A new complete scene requires an advancing stable
//! HDR identity/revision; D, E, G, structural and model generations remain
//! independently captured. Missing optional sources stay absent.
//!
//! Returned handles are same-context generations, not raw GPU resources. Retiring
//! a handle prevents new source admission from it; snapshots and committed or
//! in-flight fronts retain their original leases until the existing owner releases
//! them. Descriptor mutation after admission cannot change an admitted generation.

use std::sync::Arc;

use super::{
    Context3D, Context3DError, GeometryIndices, Math3DError, ModelPlacement3, ModelRevision, Orientation3, RasterMode, SamplerAddressMode, SamplerFilterMode,
    SamplerHandle, StructuralRevision, TextureFormat3D, TextureHandle, WorldPoint3, context, direct_shadow as d, geometry as g, hdr, indirect as i,
    mip_sampling as m, pbr as p, snapshot as s,
};

/// Role of an original material texture in checked PBR source admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrTextureRole3D {
    /// Straight sRGB base color with independent linear numeric alpha.
    Base,

    /// Numeric tangent-space normal in the original OpenGL +Y convention.
    Normal,

    /// Numeric channels: G carries roughness and B carries metallic.
    MetallicRoughness,

    /// Numeric occlusion read from the R channel.
    Occlusion,

    /// sRGB emissive color; alpha has no downstream material role.
    Emissive,
}

impl From<p::PbrRole3D> for PbrTextureRole3D {
    fn from(v: p::PbrRole3D) -> Self {
        match v {
            p::PbrRole3D::Base => Self::Base,
            p::PbrRole3D::Normal => Self::Normal,
            p::PbrRole3D::MetallicRoughness => Self::MetallicRoughness,
            p::PbrRole3D::Occlusion => Self::Occlusion,
            p::PbrRole3D::Emissive => Self::Emissive,
        }
    }
}

/// Attributable failure from checked PBR source operations and scene setup.
///
/// Each variant retains the cause reported by its source, Context, checked-math,
/// output or controlled GPU owner. Numeric diagnostics are validation records,
/// not observations of hidden GPU arithmetic.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PbrSourceError3D {
    /// The Context owner rejected the resource operation or lifetime.
    #[error(transparent)]
    Context(#[from] Context3DError),

    /// Checked 3D math rejected a source or derived value.
    #[error(transparent)]
    Math(#[from] Math3DError),

    /// The viewport owner rejected the requested target or scene operation.
    #[error(transparent)]
    Viewport(#[from] super::Viewport3DError),

    /// HDR output reported the supplied cause.
    #[error("HDR output: {0}")]
    Output(&'static str),

    /// A material-required texture role was not supplied.
    #[error("required {0:?} source role is absent")]
    RequiredRole(PbrTextureRole3D),

    /// One material role failed its source validation.
    #[error("{role:?}: {cause}")]
    Role {
        /// Material role whose source was rejected.
        role: PbrTextureRole3D,

        /// Cause supplied by the role validator.
        cause: &'static str,
    },

    /// An original source field failed checked admission.
    #[error("source {field}: {cause}")]
    Source {
        /// Source field named by the validator.
        field: &'static str,

        /// Cause supplied for that source field.
        cause: &'static str,
    },

    /// Texture-chain or sampler admission reported a sampling failure.
    #[error("R028 {field}: {cause}")]
    Sampling {
        /// Texture-chain or sampler field named by the validator.
        field: &'static str,

        /// Cause supplied for that sampling field.
        cause: &'static str,
    },

    /// Attributable R028 numeric refusal. None for `shadow_face` denotes the main
    /// scene; Some identifies the actual R025 face. Triangle is original when a
    /// certified source exists, otherwise the original legacy-input element
    /// triangle. Missing endpoints mean that stage did not establish a bound.
    /// All *_bits endpoints are exact IEEE binary64; packed inputs are binary32.
    #[error("R028 UV/gradient packet {packet} ordinal {ordinal} original {original:?} triangle {triangle:?} render {render_triangle:?} shadow_face {shadow_face:?}: {operation}; bounds={} determinant={} helper_q_min={}", p::uv_bound_text(.bounds_bits), p::uv_bound_text(.determinant_bits), p::uv_bound_text(.helper_q_min_bits))]
    UvGradient {
        /// Packet index recorded for the failed validation.
        packet: usize,

        /// Occurrence ordinal captured for this failure.
        ordinal: u64,

        /// Original source identity, when established by the validator.
        original: Option<PbrOriginalIdentity3D>,

        /// Original source triangle, or the legacy input triangle when no certified source exists.
        triangle: Option<usize>,

        /// Render-triangle index, when established.
        render_triangle: Option<usize>,

        /// Reported R025 shadow face; absence identifies the main scene.
        shadow_face: Option<u32>,

        /// Validation operation that reported the failure.
        operation: &'static str,

        /// Reported corner index, when established.
        corner: Option<u8>,

        /// Reported coordinate axis, when established.
        axis: Option<u8>,

        /// Reported interval endpoints as exact binary64 bits, when available.
        bounds_bits: Option<[u64; 2]>,

        /// Reported determinant interval endpoints as exact binary64 bits.
        determinant_bits: Option<[u64; 2]>,

        /// Reported helper reciprocal-w interval endpoints as exact binary64 bits.
        helper_q_min_bits: Option<[u64; 2]>,

        /// Target extent captured by the validation record.
        extent: [u32; 2],

        /// Material-role texture extent captured by the validation record.
        role_extent: [u32; 2],

        /// Captured object-matrix entries as binary32 bits.
        object_bits: [[u32; 4]; 4],

        /// Captured projection-matrix entries as binary32 bits.
        projection_bits: [[u32; 4]; 4],

        /// Per-corner packed positions as binary32 bits, where captured.
        position_bits: [Option<[u32; 3]>; 3],

        /// Per-corner packed texture coordinates as binary32 bits, where captured.
        uv_bits: [Option<[u32; 2]>; 3],

        /// Per-corner clip-coordinate interval endpoints, when established.
        clip_bits: [Option<[[u64; 2]; 4]>; 3],

        /// Reported reciprocal-w plane coefficient intervals.
        q_plane_bits: Option<[[u64; 2]; 3]>,

        /// Reported texture-coordinate plane coefficient intervals.
        uv_plane_bits: Option<[[u64; 2]; 3]>,
    },

    /// Direct-light or shadow-source validation reported a failure.
    #[error("R025 {field}: {cause}")]
    Direct {
        /// Direct-light or shadow-source field named by the validator.
        field: &'static str,

        /// Cause supplied for that direct-source field.
        cause: &'static str,
    },

    /// Environment or baked indirect-source validation reported a failure.
    #[error("R026 {field}: {cause}")]
    Indirect {
        /// Environment or baked indirect-source field named by the validator.
        field: &'static str,

        /// Cause supplied for that indirect-source field.
        cause: &'static str,
    },

    /// Geometry validation rejected the reported triangle.
    #[error("triangle {triangle}: {cause}")]
    Geometry {
        /// Triangle index reported by the geometry validator.
        triangle: usize,

        /// Cause supplied for that triangle.
        cause: &'static str,
    },

    /// Normal/tangent frame validation rejected the reported triangle or corner.
    #[error("triangle {triangle} N{normal_corner:?}/T{tangent_corner:?}: {cause}")]
    Frame {
        /// Triangle index reported by the frame validator.
        triangle: usize,

        /// Reported source-normal corner, when established.
        normal_corner: Option<u8>,

        /// Reported tangent corner, when established.
        tangent_corner: Option<u8>,

        /// Cause supplied by the frame validator.
        cause: &'static str,
    },

    /// A normal certificate failed its recorded domain-cell check.
    #[error("normal domain {levels:?} cell{cell:?} MAG{mag}: {cause}")]
    NormalDomain {
        /// Lower and upper mip levels of the reported branch.
        levels: [u32; 2],

        /// Joint U/V cell indices followed by their address-choice indices.
        cell: [u32; 4],

        /// Whether the reported branch uses the authored magnification filter.
        mag: bool,

        /// Cause supplied by the normal-domain verifier.
        cause: &'static str,
    },

    /// A source operation or captured association could not be completed.
    #[error("source association: {0}")]
    Association(&'static str),

    /// The resource slot and generation do not identify a live source.
    #[error("resource slot {slot} generation {generation} is stale")]
    Stale {
        /// Resource slot reported as stale.
        slot: u32,

        /// Generation requested from that slot.
        generation: u64,
    },

    /// The resource kind or retained payload did not match the typed source.
    #[error("resource kind/payload does not match the typed source")]
    ResourceKind,

    /// Controlled shader or GPU preparation reported the supplied diagnostic.
    #[error("controlled GPU: {0}")]
    Gpu(String),

    /// An owner lock could not be acquired.
    #[error("owner lock: {0}")]
    Lock(&'static str),
}

impl From<p::PbrError3D> for PbrSourceError3D {
    fn from(v: p::PbrError3D) -> Self {
        match v {
            p::PbrError3D::GeometryCpuCancelled => Self::Association("geometry CPU operation cancelled"),
            p::PbrError3D::UvGradient(e) => Self::UvGradient {
                packet:            e.packet,
                ordinal:           e.ordinal,
                original:          e.original.map(|v| PbrOriginalIdentity3D {
                    source:    v.source,
                    revision:  v.revision,
                    node:      v.node,
                    mesh:      v.mesh,
                    primitive: v.primitive,
                }),
                triangle:          e.triangle,
                render_triangle:   e.render_triangle,
                shadow_face:       e.shadow_face,
                operation:         e.operation,
                corner:            e.corner,
                axis:              e.axis,
                bounds_bits:       e.bounds_bits,
                determinant_bits:  e.determinant_bits,
                helper_q_min_bits: e.helper_q_min_bits,
                extent:            e.extent,
                role_extent:       e.role_extent,
                object_bits:       e.object_bits,
                projection_bits:   e.projection_bits,
                position_bits:     e.position_bits,
                uv_bits:           e.uv_bits,
                clip_bits:         e.clip_bits,
                q_plane_bits:      e.q_plane_bits,
                uv_plane_bits:     e.uv_plane_bits,
            },
            p::PbrError3D::Context(e) => Self::Context(e),
            p::PbrError3D::Math(e) => Self::Math(e),
            p::PbrError3D::Resource(e) => match e {
                context::ControlledResourceError3D::Context(e) => Self::Context(e),
                context::ControlledResourceError3D::Stale { slot, generation } => Self::Stale { slot, generation },
                _ => Self::ResourceKind,
            },
            p::PbrError3D::Sampling { field, cause } => Self::Sampling { field, cause },
            p::PbrError3D::NormalCertificate { levels, cell, mag, cause } => Self::NormalDomain { levels, cell, mag, cause },
            p::PbrError3D::Indirect { field, cause } => Self::Indirect { field, cause },
            p::PbrError3D::Source { field, cause } => Self::Source { field, cause },
            p::PbrError3D::RequiredRole(r) => Self::RequiredRole(r.into()),
            p::PbrError3D::Role { role, cause } => Self::Role { role: role.into(), cause },
            p::PbrError3D::Geometry { triangle, cause } => Self::Geometry { triangle, cause },
            p::PbrError3D::FrameCertificate {
                triangle,
                normal_corner,
                tangent_corner,
                cause,
            } => Self::Frame {
                triangle,
                normal_corner,
                tangent_corner,
                cause,
            },
            p::PbrError3D::Association(e) => Self::Association(e),
            p::PbrError3D::Shader(e) => Self::Gpu(e),
            p::PbrError3D::Lock(e) => Self::Lock(e),
            p::PbrError3D::Direct { field, cause } => Self::Direct { field, cause },
        }
    }
}

/// Result of a checked PBR source operation.
pub type PbrSourceResult3D<T> = Result<T, PbrSourceError3D>;

fn conversion_bytes(parts: &[(usize, usize)]) -> PbrSourceResult3D<u64> {
    parts.iter().try_fold(256u64, |bytes, &(count, size)| {
        (count as u64)
            .checked_mul(size as u64)
            .and_then(|v| bytes.checked_add(v))
            .ok_or(PbrSourceError3D::Association("source adapter storage size overflow"))
    })
}

fn convert_slice<T, U>(input: &[T], convert: impl FnMut(&T) -> U) -> PbrSourceResult3D<Vec<U>> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| PbrSourceError3D::Association("bounded source adapter storage unavailable"))?;

    output.extend(input.iter().map(convert));
    Ok(output)
}

/// Producer-authored render storage. Checked against the original source before
/// registration; this is the existing 52-byte input, not a new GPU ABI.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PbrVertex3D {
    /// Packed mesh-local position, checked against original source correspondence.
    pub position: [f32; 3],

    /// Packed mesh-local shading normal, checked under the selected frame contract.
    pub normal: [f32; 3],

    /// Packed UV0 coordinates, checked against the captured original attributes.
    pub uv0: [f32; 2],

    /// Linear vertex color stored as RGBA8 bytes.
    pub color: [u8; 4],

    /// Packed shading tangent in XYZ and its handedness in W.
    pub tangent: [f32; 4],
}

const _: [(); 52] = [(); std::mem::size_of::<PbrVertex3D>()];

/// Producer-assigned identity of one original geometry primitive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PbrOriginalIdentity3D {
    /// Stable identity assigned to the original source by its producer.
    pub source: u64,

    /// Revision of that original source.
    pub revision: u64,

    /// Producer's original node identifier.
    pub node: u32,

    /// Producer's original mesh identifier.
    pub mesh: u32,

    /// Producer's original primitive identifier.
    pub primitive: u32,
}

impl From<PbrOriginalIdentity3D> for g::PbrOriginalIdentity3D {
    fn from(v: PbrOriginalIdentity3D) -> Self {
        Self {
            source:    v.source,
            revision:  v.revision,
            node:      v.node,
            mesh:      v.mesh,
            primitive: v.primitive,
        }
    }
}

/// Original mesh-local vertex attributes supplied by the source producer.
#[derive(Debug, Clone)]
pub struct PbrOriginalVertex3D {
    /// Original mesh-local position.
    pub position: [f32; 3],

    /// Original mesh-local smooth normal.
    pub normal: [f32; 3],

    /// Original UV0 coordinates, when supplied.
    pub uv0: Option<[f32; 2]>,

    /// Original linear vertex-color bytes, when supplied.
    pub color: Option<[u8; 4]>,
}

/// Producer-declared origin of the original signed tangent data.
#[derive(Debug, Clone)]
pub enum PbrTangentProvenance3D {
    /// The source producer supplied authored signed tangents.
    Authored,

    /// The producer reports tangents generated by its default MikkTSpace route.
    DefaultMikk {
        /// Identity of the tangent producer.
        producer: u64,

        /// Revision of the tangent producer.
        revision: u64,

        /// Generator version triple declared by that producer.
        version: [u32; 3],
    },
}

/// Original producer geometry, element order and per-corner tangent facts.
#[derive(Debug, Clone)]
pub struct PbrOriginalGeometry3D {
    /// Identity and revision of this original geometry primitive.
    pub identity: PbrOriginalIdentity3D,

    /// Original mesh-local vertex attributes.
    pub vertices: Arc<[PbrOriginalVertex3D]>,

    /// Original element/index order used by source correspondence checks.
    pub indices: GeometryIndices,

    /// Exactly one original signed tangent per ORIGINAL element/corner.
    pub signed_tangents: Arc<[[f32; 4]]>,

    /// Producer-declared origin of the original signed tangents.
    pub tangent_provenance: PbrTangentProvenance3D,
}

/// Producer-supplied witness of an original smooth-frame singularity.
/// Used only by the explicit source-geometric certificate route.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrSmoothSingularity3D {
    /// One original ray lies in the cone of selected opposite-family rays.
    VertexInCone {
        /// Select an original normal when true, or an original tangent when false.
        normal_vertex: bool,

        /// Selected corner index in the chosen family, from 0 through 2.
        vertex: u8,

        /// Opposite-family corner indices; only the first count entries participate.
        basis: [u8; 3],

        /// Number of distinct opposite-family basis rays, from 1 through 3.
        count: u8,

        /// Negate the opposite-family basis rays before testing cone membership.
        antiparallel: bool,
    },

    /// A nonzero common ray of the selected normal and tangent edge cones.
    EdgePlanes {
        /// Two distinct original normal-corner indices, each from 0 through 2.
        normals: [u8; 2],

        /// Two distinct original tangent-corner indices, each from 0 through 2.
        tangents: [u8; 2],

        /// Reverse the common ray obtained from the two edge-plane normals.
        reverse_ray: bool,

        /// Negate the selected tangent rays before testing the common edge ray.
        antiparallel: bool,
    },

    /// Indices0..2 select original NORMAL;3..5 select original tangent corners.
    /// Strictly positive exact alternating cofactors prove the mixed dependence.
    MixedCone {
        /// Four distinct ray indices spanning both original normal and tangent families.
        generators: [u8; 4],

        /// Reverse all alternating cofactor signs in the exact dependence witness.
        reverse_coefficients: bool,

        /// Use original tangent rays when true, or their negatives when false.
        antiparallel: bool,
    },
}

impl From<PbrSmoothSingularity3D> for g::PbrSmoothSingularity3D {
    fn from(v: PbrSmoothSingularity3D) -> Self {
        match v {
            PbrSmoothSingularity3D::VertexInCone {
                normal_vertex,
                vertex,
                basis,
                count,
                antiparallel,
            } => Self::VertexInCone {
                normal_vertex,
                vertex,
                basis,
                count,
                antiparallel,
            },
            PbrSmoothSingularity3D::EdgePlanes {
                normals,
                tangents,
                reverse_ray,
                antiparallel,
            } => Self::EdgePlanes {
                normals,
                tangents,
                reverse_ray,
                antiparallel,
            },
            PbrSmoothSingularity3D::MixedCone {
                generators,
                reverse_coefficients,
                antiparallel,
            } => Self::MixedCone {
                generators,
                reverse_coefficients,
                antiparallel,
            },
        }
    }
}

/// Producer-supplied proof route for one triangle's render shading frame.
/// The owner checks the declared route against original and packed source data.
#[derive(Debug, Clone)]
pub enum PbrFrameCertificate3D {
    /// Use the existing normal/tangent cone bounds of frame mode A.
    OldCone,

    /// Row-major lower[3*i+j] encloses b dot(N_i cross T_j) for the actual
    /// packed render directions; all nine must remain at least1/16. The owner
    /// independently checks original normalization, packing and correspondence.
    AuthoredSmooth {
        /// Finite separator direction for the nine packed normal/tangent cross products.
        separator: [f64; 3],

        /// Conservative separator-projection lower bounds in row-major corner order.
        lower: [f64; 9],
    },

    /// Use frame mode C after the supplied witness proves original smooth-frame singularity.
    /// The same witness is checked against raw originals and their normalized binary32 candidate.
    SourceGeometric {
        /// Producer-supplied witness checked before deriving the geometric frame.
        singularity: PbrSmoothSingularity3D,

        /// Separator for the source-derived packed frame's nine normal/tangent cross products.
        separator: [f64; 3],

        /// Conservative separator-projection lower bounds in row-major corner order.
        lower: [f64; 9],
    },

    /// Certify the three packed normals when the normal-map role is genuinely absent.
    NormalOnly {
        /// Finite separator direction for the three packed normal directions.
        separator: [f64; 3],

        /// Conservative separator-projection lower bounds for the three normal corners.
        lower: [f64; 3],
    },
}

/// Source identity, original triangle ordinal and producer-declared frame certificate.
#[derive(Debug, Clone)]
pub struct PbrTriangleCertificate3D {
    /// Original geometry primitive and revision covered by this certificate.
    pub original: PbrOriginalIdentity3D,

    /// Zero-based triangle ordinal in the original element order.
    pub triangle: usize,

    /// Nonzero identity assigned to this certificate by its producer.
    pub certificate_identity: u64,

    /// Nonzero revision of this producer certificate.
    pub certificate_revision: u64,

    /// Explicit frame proof route and its supplied evidence.
    pub frame: PbrFrameCertificate3D,
}

/// Complete original geometry, packed render data and bounded source-certificate capture.
#[derive(Debug, Clone)]
pub struct PbrGeometryDescriptor3D {
    /// Producer's original mesh-local geometry and tangent facts.
    pub original: PbrOriginalGeometry3D,

    /// Packed render vertices whose attributes are checked against the original source.
    pub render: Arc<[PbrVertex3D]>,

    /// Render element order, checked against original triangle and corner correspondence.
    pub render_indices: GeometryIndices,

    /// ORIGINAL vertex index for each render vertex. Ordered triangle elements
    /// and original positions/UVs must agree, including duplicated seam corners.
    pub render_vertex_sources: Arc<[u32]>,

    /// Certificates in original triangle order, exactly one per original triangle.
    pub triangles: Arc<[PbrTriangleCertificate3D]>,

    /// Select the mapped frame contract; false requires genuine normal-role absence.
    pub mapped: bool,

    /// Maximum bytes allowed for the complete original/certificate capture.
    pub maximum_certificate_bytes: u64,

    /// Maximum finite source-verification items allowed for this capture.
    /// Items include original vertices, original/render elements, render vertices and triangle records.
    pub maximum_verification_items: u64,
}

/// Context-admitted geometry handle with the existing resource-generation identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PbrGeometry3D(pub(crate) p::PbrGeometryHandle3D);

impl PbrGeometry3D {
    /// Return the admitted resource's generation key.
    pub fn resource_generation(&self) -> (u32, u64) {
        self.0.0.slot_generation()
    }
}

impl Context3D {
    /// Validate and register certified geometry through this Context.
    /// An optional previous handle is passed to the existing successor-registration owner;
    /// bounded source conversion does not generate or repair input geometry.
    pub fn admit_pbr_geometry(&self, input: PbrGeometryDescriptor3D, previous: Option<&PbrGeometry3D>) -> PbrSourceResult3D<PbrGeometry3D> {
        p::budget(self, super::PolicyBudget3D::MeshVertices, input.render.len() as u64, u64::from(self.limits().policy.max_vertices_per_mesh))?;

        // Reserve adapter storage before allocating any converted source vector.
        let temporary = conversion_bytes(&[
            (input.original.vertices.len(), std::mem::size_of::<g::PbrOriginalVertex3D>()),
            (input.triangles.len(), std::mem::size_of::<g::PbrTriangleCertificate3D>()),
            (input.render.len(), std::mem::size_of::<g::PbrVertex52>() + std::mem::size_of::<g::PbrVertexSource3D>()),
        ])?;
        let _conversion = self.reserve_dynamic_storage(0, 0, 0, temporary)?;

        // Validate the captured original/certificate input before registering a successor.
        let (render, indices, source) = convert_geometry_input(input, &mut || Ok(()))?;
        let source = g::PbrGeometrySource3D::try_new_certified(render, indices, source)?;

        Ok(PbrGeometry3D(self.register_pbr_geometry(source, previous.map(|h| &h.0))?))
    }

    /// Retire the captured geometry source through its owning Context.
    pub fn retire_pbr_geometry_source(&self, handle: &PbrGeometry3D) -> PbrSourceResult3D<()> {
        Ok(self.retire_pbr_geometry(&handle.0)?)
    }
}

// Both public paths use these exact conversions. The synchronous checkpoint is
// a statically inlined no-op; CPU cancellation cannot alter source arithmetic.
fn convert_geometry_slice<T, U, F: FnMut() -> Result<(), p::PbrError3D>>(
    input: &[T],
    mut convert: impl FnMut(&T) -> U,
    check: &mut F,
) -> PbrSourceResult3D<Vec<U>> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| PbrSourceError3D::Association("bounded source adapter storage unavailable"))?;

    // Preserve the caller's cancellation checkpoint for every converted item.
    for value in input {
        check()?;
        output.push(convert(value));
    }

    Ok(output)
}

pub(super) fn convert_geometry_input<F: FnMut() -> Result<(), p::PbrError3D>>(
    input: PbrGeometryDescriptor3D,
    check: &mut F,
) -> PbrSourceResult3D<(Vec<g::PbrVertex52>, GeometryIndices, g::PbrCertifiedInput3D)> {
    check()?;

    // Retain original source and correspondence facts without reconstructing geometry.
    let original = input.original;
    let source = g::PbrCertifiedInput3D {
        original:                   g::PbrOriginalGeometry3D {
            identity:        original.identity.into(),
            vertices:        convert_geometry_slice(
                &original.vertices,
                |v| g::PbrOriginalVertex3D {
                    position: v.position,
                    normal:   v.normal,
                    uv0:      v.uv0,
                    color:    v.color,
                },
                check,
            )?
            .into(),
            indices:         original.indices,
            signed_tangents: original.signed_tangents,
            tangent_origin:  match original.tangent_provenance {
                PbrTangentProvenance3D::Authored => g::PbrTangentOrigin3D::Authored,
                PbrTangentProvenance3D::DefaultMikk { producer, revision, version } => g::PbrTangentOrigin3D::DefaultMikk { producer, revision, version },
            },
        },
        render_vertex_sources:      input.render_vertex_sources,
        triangles:                  convert_geometry_slice(
            &input.triangles,
            |t| g::PbrTriangleCertificate3D {
                original:             t.original.into(),
                triangle:             t.triangle,
                certificate_identity: t.certificate_identity,
                certificate_revision: t.certificate_revision,
                frame:                match &t.frame {
                    PbrFrameCertificate3D::OldCone => g::PbrFrameCertificate3D::OldCone,
                    PbrFrameCertificate3D::AuthoredSmooth { separator, lower } => g::PbrFrameCertificate3D::AuthoredSmooth {
                        separator: *separator,
                        lower:     *lower,
                    },
                    PbrFrameCertificate3D::SourceGeometric { singularity, separator, lower } => g::PbrFrameCertificate3D::SourceGeometric {
                        singularity: (*singularity).into(),
                        separator:   *separator,
                        lower:       *lower,
                    },
                    PbrFrameCertificate3D::NormalOnly { separator, lower } => g::PbrFrameCertificate3D::NormalOnly {
                        separator: *separator,
                        lower:     *lower,
                    },
                },
            },
            check,
        )?
        .into(),
        mapped:                     input.mapped,
        maximum_certificate_bytes:  input.maximum_certificate_bytes,
        maximum_verification_items: input.maximum_verification_items,
    };

    // Convert packed render values under the same caller-owned checkpoint.
    let render = convert_geometry_slice(
        &input.render,
        |v| g::PbrVertex52 {
            position: v.position,
            normal:   v.normal,
            uv0:      v.uv0,
            color:    v.color,
            tangent:  v.tangent,
        },
        check,
    )?;

    Ok((render, input.render_indices, source))
}

/// Explicit material sampling family; selection does not change the PBR evaluator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrSamplingFamily3D {
    /// Original single-level material sampling.
    V1,

    /// Source-selected mip sampling with independent MAG, MIN and address policy.
    V2,
}

/// Authored minification policy, independent of the magnification filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrMipMin3D {
    /// Nearest filtering within the base level, without mip selection.
    Nearest,

    /// Linear filtering within the base level, without mip selection.
    Linear,

    /// Nearest texel filtering within the nearest selected mip level.
    NearestMipNearest,

    /// Linear texel filtering within the nearest selected mip level.
    LinearMipNearest,

    /// Nearest texel filtering with linear blending of adjacent mip levels.
    NearestMipLinear,

    /// Linear texel filtering with linear blending of adjacent mip levels.
    LinearMipLinear,
}

impl From<PbrMipMin3D> for m::MipMin3D {
    fn from(v: PbrMipMin3D) -> Self {
        match v {
            PbrMipMin3D::Nearest => Self::Nearest,
            PbrMipMin3D::Linear => Self::Linear,
            PbrMipMin3D::NearestMipNearest => Self::NearestMipNearest,
            PbrMipMin3D::LinearMipNearest => Self::LinearMipNearest,
            PbrMipMin3D::NearestMipLinear => Self::NearestMipLinear,
            PbrMipMin3D::LinearMipLinear => Self::LinearMipLinear,
        }
    }
}

/// Producer-declared channel and filtering meaning of a material mip chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrMipRole3D {
    /// Opaque base RGB filtered in linear light, with numeric alpha averaged separately.
    OpaqueBase,

    /// Mask base with alpha-weighted straight RGB and independently averaged alpha.
    MaskBase,

    /// Numeric normal first moments, without normalization or source-scale baking.
    Normal,

    /// Numeric metallic-roughness channels, preserving G roughness and B metallic.
    MetallicRoughness,

    /// Numeric occlusion, preserving the R-channel meaning.
    Occlusion,

    /// Emissive RGB filtered in linear light; alpha remains unused downstream.
    Emissive,

    /// Compatible packed numeric content shared by metallic-roughness and occlusion roles.
    NumericMrAo,
}

impl From<PbrMipRole3D> for m::MipRole3D {
    fn from(v: PbrMipRole3D) -> Self {
        match v {
            PbrMipRole3D::OpaqueBase => Self::OpaqueBase,
            PbrMipRole3D::MaskBase => Self::MaskBase,
            PbrMipRole3D::Normal => Self::Normal,
            PbrMipRole3D::MetallicRoughness => Self::MetallicRoughness,
            PbrMipRole3D::Occlusion => Self::Occlusion,
            PbrMipRole3D::Emissive => Self::Emissive,
            PbrMipRole3D::NumericMrAo => Self::NumericMrAo,
        }
    }
}

/// Original image orientation declared by the producer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrImageOrigin3D {
    /// Rows follow the original top-left image convention.
    TopLeft,
}

/// Producer-declared mip derivation rule; admission consumes already-finished bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrMipGenerator3D {
    /// Recursive role-correct area filtering of each previous stored level.
    RecursiveStoredAreaR028V1,
}

/// One stored RGBA8 level in an immutable producer-supplied chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PbrMipLevel3D {
    /// Stored level width in texels.
    pub width: u32,

    /// Stored level height in texels.
    pub height: u32,

    /// Byte offset of this level in the captured texel buffer.
    pub offset: u64,

    /// Exact logical RGBA8 byte length of this level.
    pub bytes: u64,
}

/// Original source and derivation facts captured with an immutable mip chain.
///
/// These facts identify finished producer output; they do not request runtime
/// image decoding or mip generation.
#[derive(Debug, Clone)]
pub struct PbrMipProvenance3D {
    /// Nonzero identity of the original image.
    pub image_identity: u64,

    /// Nonzero revision of the original image content.
    pub content_revision: u64,

    /// Nonzero identity of the source producer.
    pub producer_identity: u64,

    /// Nonzero revision of the source producer.
    pub producer_revision: u64,

    /// Nonzero identity of the derivation generator.
    pub generator_identity: u64,

    /// Nonzero revision of the derivation generator.
    pub generator_revision: u64,

    /// Declared stored-parent derivation rule.
    pub generator: PbrMipGenerator3D,

    /// Original image orientation.
    pub origin: PbrImageOrigin3D,

    /// Original texture-coordinate set; the admitted family uses UV0.
    pub uv_set: u32,

    /// Producer-declared nonzero derivation work.
    pub work: u64,

    /// Finite nonnegative error enclosure for one stored-parent derivation step.
    /// This is not a whole-chain or temporal quality bound.
    pub error_bound: f64,

    /// Original role bytes corresponding to the chain's base level.
    pub original: Arc<[u8]>,

    /// The actual finished producer buffer; pointer identity must match texels.
    pub derived: std::sync::Weak<[u8]>,
}

/// Finished material mip content with its original role and producer provenance.
///
/// Mip-using MIN policies require every recursive level through the terminal
/// one-by-one level. Authored no-mip policies may use a single level.
#[derive(Debug, Clone)]
pub struct PbrMipChainDescriptor3D {
    /// Original role-specific channel and derivation meaning.
    pub role: PbrMipRole3D,

    /// Stored texture format compatible with that role.
    pub format: TextureFormat3D,

    /// Contiguous stored level descriptors in base-to-smallest order.
    pub levels: Arc<[PbrMipLevel3D]>,

    /// Complete immutable byte buffer addressed by the level descriptors.
    pub texels: Arc<[u8]>,

    /// Original source and producer-derivation record.
    pub provenance: PbrMipProvenance3D,
}

impl PbrMipChainDescriptor3D {
    fn private_reusing(&self, prior: Option<&m::MipChainSource3D>) -> PbrSourceResult3D<m::MipChainSource3D> {
        self.private_reusing_cpu(prior, &m::NormalCpuControl3D::synchronous())
            .map_err(|e| e.synchronous().into())
    }

    pub(super) fn private_reusing_cpu(
        &self,
        prior: Option<&m::MipChainSource3D>,
        control: &m::NormalCpuControl3D<'_>,
    ) -> Result<m::MipChainSource3D, m::NormalCpuFailure3D> {
        control.checkpoint()?;
        if let Some(old) = prior {
            let a = &self.provenance;
            let b = &old.provenance;
            let mut same_levels = old.role == self.role.into()
                && old.format == self.format
                && Arc::ptr_eq(&old.texels, &self.texels)
                && Arc::ptr_eq(&b.original, &a.original)
                && std::sync::Weak::ptr_eq(&b.derived, &a.derived)
                && old.levels.len() == self.levels.len();
            if same_levels {
                for (x, y) in old.levels.iter().zip(self.levels.iter()) {
                    control.checkpoint()?;
                    if (x.width, x.height, x.offset, x.bytes) != (y.width, y.height, y.offset, y.bytes) {
                        same_levels = false;
                        break;
                    }
                }
            }
            if same_levels
                && (
                    a.image_identity,
                    a.content_revision,
                    a.producer_identity,
                    a.producer_revision,
                    a.generator_identity,
                    a.generator_revision,
                    a.uv_set,
                    a.work,
                    a.error_bound.to_bits(),
                ) == (
                    b.image_identity,
                    b.content_revision,
                    b.producer_identity,
                    b.producer_revision,
                    b.generator_identity,
                    b.generator_revision,
                    b.uv_set,
                    b.work,
                    b.error_bound.to_bits(),
                )
                && b.generator == Some(m::ChainGenerator3D::RecursiveStoredAreaR028V1)
                && b.origin == Some(m::ImageOrigin3D::TopLeft)
            {
                // An unchanged ORIGINAL capture may get a new certificate,
                // sampler or scale. Preserve that referent only after exact
                // provenance/buffer/level equality; never relabel changed bytes.
                return Ok(old.clone());
            }
        }
        self.private_cpu(control)
    }

    fn private(&self) -> PbrSourceResult3D<m::MipChainSource3D> {
        self.private_cpu(&m::NormalCpuControl3D::synchronous()).map_err(|e| e.synchronous().into())
    }

    fn private_cpu(&self, control: &m::NormalCpuControl3D<'_>) -> Result<m::MipChainSource3D, m::NormalCpuFailure3D> {
        let mut levels = Vec::new();
        levels
            .try_reserve_exact(self.levels.len())
            .map_err(|_| p::PbrError3D::Association("bounded source adapter storage unavailable"))?;
        for l in self.levels.iter() {
            control.checkpoint()?;
            levels.push(m::MipLevel3D {
                width:  l.width,
                height: l.height,
                offset: l.offset,
                bytes:  l.bytes,
            });
        }
        let p = &self.provenance;
        Ok(m::MipChainSource3D {
            role:       self.role.into(),
            format:     self.format,
            texels:     self.texels.clone(),
            levels:     levels.into(),
            provenance: Arc::new(m::ChainProvenance3D {
                image_identity:     p.image_identity,
                content_revision:   p.content_revision,
                producer_identity:  p.producer_identity,
                producer_revision:  p.producer_revision,
                generator_identity: p.generator_identity,
                generator_revision: p.generator_revision,
                generator:          Some(match p.generator {
                    PbrMipGenerator3D::RecursiveStoredAreaR028V1 => m::ChainGenerator3D::RecursiveStoredAreaR028V1,
                }),
                origin:             Some(match p.origin {
                    PbrImageOrigin3D::TopLeft => m::ImageOrigin3D::TopLeft,
                }),
                uv_set:             p.uv_set,
                work:               p.work,
                error_bound:        p.error_bound,
                original:           p.original.clone(),
                derived:            p.derived.clone(),
            }),
        })
    }
}

/// Authored sampler policy bound to an original image generation and extent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PbrMipSamplerDescriptor3D {
    /// Nonzero stable identity of the authored sampler policy.
    pub identity: u64,

    /// Nonzero revision of that policy.
    pub revision: u64,

    /// Original image identity to which the policy applies.
    pub image_identity: u64,

    /// Original image-content revision to which the policy applies.
    pub image_revision: u64,

    /// Authored U-axis address mode.
    pub u: SamplerAddressMode,

    /// Authored V-axis address mode.
    pub v: SamplerAddressMode,

    /// Authored magnification filter.
    pub mag: SamplerFilterMode,

    /// Authored within-level and between-level minification policy.
    pub min: PbrMipMin3D,

    /// Original base-level width and height in texels.
    pub extent: [u32; 2],
}

impl From<PbrMipSamplerDescriptor3D> for m::MipSamplerSource3D {
    fn from(v: PbrMipSamplerDescriptor3D) -> Self {
        Self {
            identity:       v.identity,
            revision:       v.revision,
            image_identity: v.image_identity,
            image_revision: v.image_revision,
            u:              v.u,
            v:              v.v,
            mag:            v.mag,
            min:            v.min.into(),
            extent:         v.extent,
        }
    }
}

/// Same-Context generation of an admitted immutable material mip chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PbrMipChain3D(pub(super) m::MipChainHandle3D);

/// Same-Context generation of an admitted authored material mip sampler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PbrMipSampler3D(pub(super) m::MipSamplerHandle3D);

impl PbrMipChain3D {
    /// Returns the captured resource slot and generation.
    ///
    /// This observation does not revalidate liveness or transfer resource ownership.
    pub fn resource_generation(&self) -> (u32, u64) {
        self.0.0.slot_generation()
    }
}

impl PbrMipSampler3D {
    /// Returns the captured resource slot and generation.
    ///
    /// This observation does not revalidate liveness or transfer resource ownership.
    pub fn resource_generation(&self) -> (u32, u64) {
        self.0.0.slot_generation()
    }
}

/// Canonical common-UV domain key, ordered lexicographically by its declared
/// fields. A branch is MAG at level0, no-mip MIN at level0, a nearest-mip MIN
/// level, or each adjacent pair for linear mip blending. `linear` is the
/// within-level filter, independent of interlevel blending.
///
/// For each axis, sort/deduplicate 0,1 and both levels' texel-center fractions
/// `(2*j+1)/(2*extent)` for linear filtering, or internal j/extent for nearest.
/// Linear `u`/`v` index consecutive grid intervals. Nearest indices alternate
/// grid points at even indices and open intervals at odd indices. At a nearest
/// tie, independently enumerate addressed lower/upper-level texel choices in
/// ascending texel-index order; `u_choice`/`v_choice` select those combinations.
/// Equal levels use the same choice. Clamp, Repeat and MirrorRepeat use the
/// captured sampler policy, including seam/tie alternatives. No source texel
/// from a different UV location may be assigned independent blending weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PbrNormalCell3D {
    /// Whether this is the authored magnification branch.
    pub mag: bool,

    /// Whether filtering within each level is linear.
    pub linear: bool,

    /// Lower mip level of this branch.
    pub lower: u32,

    /// Upper mip level; equal to the lower level for a single-level branch.
    pub upper: u32,

    /// Canonical U-axis grid state within the joint level partition.
    pub u: u32,

    /// Canonical V-axis grid state within the joint level partition.
    pub v: u32,

    /// Addressed U-axis tie-choice index for a nearest boundary.
    pub u_choice: u8,

    /// Addressed V-axis tie-choice index for a nearest boundary.
    pub v_choice: u8,
}

/// Producer-supplied direction and positive projection claim for a source-domain region.
#[derive(Debug, Clone, Copy)]
pub struct PbrNormalWitness3D {
    /// Finite nonzero separator; its mathematical unit interpretation is
    /// independently outward-enclosed by the existing source checker.
    pub direction: [f64; 3],

    /// Claimed projection bound on every real response corner, strictly above
    /// binary64 1/510 by at least its next representable value.
    pub lower: f64,
}

/// One dyadic subdivision leaf and its supplied normal-domain witness.
#[derive(Debug, Clone, Copy)]
pub struct PbrNormalBox3D {
    /// At most20 octree levels. Each successive3-bit octant uses bit0 for u,
    /// bit1 for v, bit2 for fractional LOD, with the root octant most significant.
    /// The depth0 whole-domain box has path0. Coordinates are dyadic subdivisions
    /// of this SAME cell, not independent per-mip UV coordinates.
    pub path: u64,

    /// Morton-prefix depth, with at most twenty subdivision levels.
    pub depth: u8,

    /// Witness checked for every real response corner of this leaf.
    pub witness: PbrNormalWitness3D,
}

/// Explicit witness subdivision for one named common-UV cell.
#[derive(Debug, Clone)]
pub struct PbrNormalException3D {
    /// Canonical common-UV cell covered by the explicit leaf partition.
    pub cell: PbrNormalCell3D,

    /// Sorted, prefix-free leaves covering the entire cell. At depth d, each
    /// leaf occupies `[path << (60-3*d), (path+1) << (60-3*d))` in Morton order;
    /// these intervals must partition [0,2^60) exactly without gaps/overlap.
    pub leaves: Arc<[PbrNormalBox3D]>,
}

/// Complete SOURCE proof; no Boolean badge, callback or generated witness.
/// Unlisted cells use `default`; exceptions are strictly increasing by cell
/// key. `cells` is the complete reachable count, including nearest ties and MAG,
/// not the exception count. The existing verifier enumerates the entire domain,
/// checks original stored-parent first moments and all real response corners,
/// and refuses exhausted work/metadata bounds. The captured source Arc, sampler
/// generation, policy and exact material scale bits must all agree.
#[derive(Debug, Clone)]
pub struct PbrNormalCertificate3D {
    /// Nonzero identity of this source certificate.
    pub identity: u64,

    /// Nonzero revision of this source certificate.
    pub revision: u64,

    /// Exact source descriptor referent captured by this proof.
    pub source: Arc<PbrMipChainDescriptor3D>,

    /// Captured sampler generation used by the source-domain proof.
    pub sampler: PbrMipSampler3D,

    /// Authored sampler policy that must match the captured generation.
    pub policy: PbrMipSamplerDescriptor3D,

    /// Original material normal-scale value as exact binary32 bits.
    pub normal_scale_bits: u32,

    /// Declared complete reachable-cell count, including MAG and nearest ties.
    pub cells: u64,

    /// Finite bound on the verifier's cumulative work charges.
    pub maximum_work: u64,

    /// Finite retained certificate and exception-metadata allowance in bytes.
    pub maximum_metadata_bytes: u64,

    /// Witness used for every cell without an explicit exception.
    pub default: PbrNormalWitness3D,

    /// Strictly ordered explicit cell partitions overriding the default witness.
    pub exceptions: Arc<[PbrNormalException3D]>,
}

impl From<PbrNormalWitness3D> for m::NormalWitness3D {
    fn from(v: PbrNormalWitness3D) -> Self {
        Self {
            direction: v.direction,
            lower:     v.lower,
        }
    }
}

impl Context3D {
    /// Admits an authored sampler policy, or its checked successor.
    ///
    /// A successor preserves sampler identity and advances its revision. No address,
    /// MAG or MIN choice is supplied implicitly here.
    pub fn admit_pbr_mip_sampler(&self, input: PbrMipSamplerDescriptor3D, previous: Option<&PbrMipSampler3D>) -> PbrSourceResult3D<PbrMipSampler3D> {
        Ok(PbrMipSampler3D(self.register_mip_sampler(input.into(), previous.map(|h| &h.0))?))
    }

    /// Admits an already-finished role chain, or its checked successor.
    ///
    /// A successor preserves image identity and role and advances content revision.
    /// Normal chains use the sufficient all-level BLUE bound in this entry; chains
    /// requiring a correlated-domain certificate use certified-normal admission.
    pub fn admit_pbr_mip_chain(&self, input: Arc<PbrMipChainDescriptor3D>, previous: Option<&PbrMipChain3D>) -> PbrSourceResult3D<PbrMipChain3D> {
        let temporary = conversion_bytes(&[(input.levels.len(), std::mem::size_of::<m::MipLevel3D>())])?;
        let _conversion = self.reserve_dynamic_storage(0, 0, 0, temporary)?;
        Ok(PbrMipChain3D(self.register_mip_chain(input.private()?, previous.map(|h| &h.0))?))
    }

    /// Admits an original normal chain with its complete producer-supplied domain proof.
    ///
    /// The proof must capture the exact supplied descriptor, sampler generation,
    /// policy and original scale. The existing source owner checks stored-parent
    /// moments, every reachable cell and corner, and finite work/metadata bounds.
    /// A previous handle requests a checked successor with preserved source identity.
    pub fn admit_pbr_certified_normal_chain(
        &self,
        input: Arc<PbrMipChainDescriptor3D>,
        sampler: &PbrMipSampler3D,
        normal_scale: f32,
        proof: PbrNormalCertificate3D,
        previous: Option<&PbrMipChain3D>,
    ) -> PbrSourceResult3D<PbrMipChain3D> {
        // Require the exact public source referent captured by the supplied certificate.
        if !Arc::ptr_eq(&input, &proof.source) {
            return Err(PbrSourceError3D::Association("normal proof does not capture the supplied source referent"));
        }

        // Reserve the complete descriptor and explicit-leaf conversion storage first.
        let mut temporary = conversion_bytes(&[
            (input.levels.len(), std::mem::size_of::<m::MipLevel3D>()),
            (proof.exceptions.len(), std::mem::size_of::<m::NormalException3D>()),
        ])?;
        for e in proof.exceptions.iter() {
            temporary = temporary
                .checked_add(conversion_bytes(&[(e.leaves.len(), std::mem::size_of::<m::NormalBox3D>())])?)
                .ok_or(PbrSourceError3D::Association("normal adapter storage overflow"))?;
        }
        let _conversion = self.reserve_dynamic_storage(0, 0, 0, temporary)?;

        // Reuse a prior source referent only through the existing exact-capture adapter.
        let prior = previous.map(|h| self.lease_mip_chain(&h.0)).transpose()?;
        let source = input.private_reusing(prior.as_ref().map(|p| p.source.as_ref()))?;

        // Convert the supplied cell keys and complete leaf partitions without reinterpretation.
        let mut exceptions = Vec::new();
        exceptions
            .try_reserve_exact(proof.exceptions.len())
            .map_err(|_| PbrSourceError3D::Association("bounded normal adapter storage unavailable"))?;
        for e in proof.exceptions.iter() {
            exceptions.push(m::NormalException3D {
                cell:   m::NormalCell3D {
                    mag:      e.cell.mag,
                    linear:   e.cell.linear,
                    lower:    e.cell.lower,
                    upper:    e.cell.upper,
                    u:        e.cell.u,
                    v:        e.cell.v,
                    u_choice: e.cell.u_choice,
                    v_choice: e.cell.v_choice,
                },
                leaves: convert_slice(&e.leaves, |l| m::NormalBox3D {
                    path:    l.path,
                    depth:   l.depth,
                    witness: l.witness.into(),
                })?
                .into(),
            });
        }

        // Capture the same sampler, scale and source-domain claims for private verification.
        let mut certificate = m::NormalDomainCertificate3D {
            identity:               proof.identity,
            revision:               proof.revision,
            source:                 Arc::new(source.clone()),
            sampler:                proof.sampler.0,
            policy:                 proof.policy.into(),
            normal_scale_bits:      proof.normal_scale_bits,
            cells:                  proof.cells,
            maximum_work:           proof.maximum_work,
            maximum_metadata_bytes: proof.maximum_metadata_bytes,
            default:                proof.default.into(),
            exceptions:             exceptions.into(),
            digest:                 [0; 32],
        };

        // This is the private owner's canonical body checksum, not a proof or
        // preintegrator. Every supplied corner inequality is independently checked.
        certificate.digest = certificate.computed_digest();

        Ok(PbrMipChain3D(self.register_certified_normal_chain(source, &sampler.0, normal_scale, Arc::new(certificate), previous.map(|h| &h.0))?))
    }

    /// Retires this chain handle from future admission.
    ///
    /// Existing leases retain their original source under Context ownership.
    pub fn retire_pbr_mip_chain(&self, h: &PbrMipChain3D) -> PbrSourceResult3D<()> {
        Ok(self.retire_mip_chain(&h.0)?)
    }

    /// Retires this sampler handle from future admission.
    ///
    /// Existing leases retain their original source under Context ownership.
    pub fn retire_pbr_mip_sampler(&self, h: &PbrMipSampler3D) -> PbrSourceResult3D<()> {
        Ok(self.retire_mip_sampler(&h.0)?)
    }
}

/// Alpha treatment selected for an admitted PBR material.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrAlphaMode3D {
    /// Use the opaque material path.
    Opaque,

    /// Use the alpha-cutoff Mask path.
    Mask,
}

/// One texture/sampler binding from the material's declared sampling family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PbrRoleBinding3D {
    /// Bind an existing V1 single-level texture and its sampler.
    V1 {
        /// Existing V1 single-level texture source.
        texture: TextureHandle,

        /// Existing V1 sampler for this role.
        sampler: SamplerHandle,
    },

    /// Bind an existing V2 mip-chain source and its sampler.
    V2 {
        /// Existing V2 complete mip-chain source.
        texture: PbrMipChain3D,

        /// Existing V2 sampler for this role.
        sampler: PbrMipSampler3D,
    },
}

/// Optional texture roles with independent presence in the material source.
#[derive(Debug, Clone, Default)]
pub struct PbrMaterialRoles3D {
    /// Optional straight base-color RGB and numeric alpha source.
    pub base: Option<PbrRoleBinding3D>,

    /// Optional numeric OpenGL-convention tangent-space normal source.
    pub normal: Option<PbrRoleBinding3D>,

    /// Optional numeric source with roughness in G and metallic value in B.
    pub metallic_roughness: Option<PbrRoleBinding3D>,

    /// Optional numeric occlusion source read from R.
    pub occlusion: Option<PbrRoleBinding3D>,

    /// Optional sRGB emissive source.
    pub emissive: Option<PbrRoleBinding3D>,
}

/// Role bindings that the producer requires to be present.
#[derive(Debug, Clone, Copy, Default)]
pub struct PbrRequiredRoles3D {
    /// Require a base-role binding instead of accepting genuine absence.
    pub base: bool,

    /// Require a normal-role binding instead of accepting genuine absence.
    pub normal: bool,

    /// Require a metallic/roughness binding instead of accepting genuine absence.
    pub metallic_roughness: bool,

    /// Require an occlusion-role binding instead of accepting genuine absence.
    pub occlusion: bool,

    /// Require an emissive-role binding instead of accepting genuine absence.
    pub emissive: bool,
}

/// Producer-identified material factors, role bindings and sampling-family declaration.
#[derive(Debug, Clone)]
pub struct PbrMaterialDescriptor3D {
    /// Nonzero producer identity retained by material successors.
    pub identity: u64,

    /// Nonzero source revision; successors must advance it.
    pub revision: u64,

    /// Finite linear RGBA base factor, each component from 0 through 1.
    pub base_rgba: [f32; 4],

    /// Finite linear emissive RGB factor, each component from 0 through 1.
    pub emissive_rgb: [f32; 3],

    /// Finite signed scale applied to normal-map X and Y, from -1024 through 1024.
    pub normal_scale: f32,

    /// Finite metallic factor from 0 through 1.
    pub metallic: f32,

    /// Finite roughness factor from 0 through 1.
    pub roughness: f32,

    /// Finite occlusion strength from 0 through 1.
    pub occlusion_strength: f32,

    /// Finite nonnegative Mask alpha cutoff, without an upper clamp.
    pub cutoff: f32,

    /// Opaque or alpha-cutoff Mask treatment.
    pub alpha_mode: PbrAlphaMode3D,

    /// Whether this material is double-sided under the existing shading contract.
    pub double_sided: bool,

    /// Optional role bindings; every present source is validated even for a zero factor.
    pub roles: PbrMaterialRoles3D,

    /// Role-presence requirements checked before missing-role defaults are admitted.
    pub required: PbrRequiredRoles3D,

    /// Explicit sampling family that every present role binding must match.
    pub sampling: PbrSamplingFamily3D,
}

impl PbrMaterialDescriptor3D {
    /// R-024's exact genuinely absent-role factors; no light/source is invented.
    pub fn new(identity: u64, revision: u64, sampling: PbrSamplingFamily3D) -> Self {
        Self {
            identity,
            revision,
            base_rgba: [1.0; 4],
            emissive_rgb: [0.0; 3],
            normal_scale: 1.0,
            metallic: 1.0,
            roughness: 1.0,
            occlusion_strength: 1.0,
            cutoff: 0.5,
            alpha_mode: PbrAlphaMode3D::Opaque,
            double_sided: false,
            roles: Default::default(),
            required: Default::default(),
            sampling,
        }
    }
}

/// Context-admitted material handle with the existing resource-generation identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PbrMaterial3D(p::PbrMaterialHandle3D);

impl PbrMaterial3D {
    /// Return the admitted resource's generation key.
    pub fn resource_generation(&self) -> (u32, u64) {
        self.0.0.slot_generation()
    }
}

impl Context3D {
    /// Validate and register the complete material source through this Context.
    /// A successor retains its source identity and advances its revision;
    /// all present role bindings are checked before missing-role defaults are captured.
    pub fn admit_pbr_material(&self, input: PbrMaterialDescriptor3D, previous: Option<&PbrMaterial3D>) -> PbrSourceResult3D<PbrMaterial3D> {
        let roles = input.roles;
        let req = input.required;

        // Preserve the factors and each independent role/presence entry in the private source.
        let source = p::PbrMaterialSource3D {
            identity:           input.identity,
            revision:           input.revision,
            base_rgba:          input.base_rgba,
            emissive_rgb:       input.emissive_rgb,
            normal_scale:       input.normal_scale,
            metallic:           input.metallic,
            roughness:          input.roughness,
            occlusion_strength: input.occlusion_strength,
            cutoff:             input.cutoff,
            double_sided:       input.double_sided,
            alpha_mode:         match input.alpha_mode {
                PbrAlphaMode3D::Opaque => p::PbrAlphaMode3D::Opaque,
                PbrAlphaMode3D::Mask => p::PbrAlphaMode3D::Mask,
            },
            sampling:           match input.sampling {
                PbrSamplingFamily3D::V1 => m::SamplingFamily3D::V1,
                PbrSamplingFamily3D::V2 => m::SamplingFamily3D::V2,
            },
            required:           [req.base, req.normal, req.metallic_roughness, req.occlusion, req.emissive],
            roles:              [roles.base, roles.normal, roles.metallic_roughness, roles.occlusion, roles.emissive].map(|r| {
                r.map(|r| match r {
                    PbrRoleBinding3D::V1 { texture, sampler } => p::PbrRoleBinding3D::V1 { texture, sampler },
                    PbrRoleBinding3D::V2 { texture, sampler } => p::PbrRoleBinding3D::V2 {
                        texture: texture.0,
                        sampler: sampler.0,
                    },
                })
            }),
        };

        Ok(PbrMaterial3D(self.register_pbr_material(source, previous.map(|h| &h.0))?))
    }

    /// Retire the captured material source through its owning Context.
    pub fn retire_pbr_material_source(&self, h: &PbrMaterial3D) -> PbrSourceResult3D<()> {
        Ok(self.retire_pbr_material(&h.0)?)
    }
}

/// One admitted geometry/material pair and its retained draw configuration.
#[derive(Debug, Clone)]
pub struct PbrDrawPacket3D {
    /// Admitted geometry source used by this packet.
    pub geometry: PbrGeometry3D,

    /// Admitted material source used by this packet.
    pub material: PbrMaterial3D,

    /// Raster mode requested for the checked geometry/material packet.
    pub raster: RasterMode,

    /// Stable ordering key retained with this draw packet.
    pub stable_ordinal: u64,
}

/// Context-admitted immutable sequence of checked PBR draw packets.
#[derive(Clone)]
pub struct PbrSnapshot3D(pub(crate) Arc<s::MaterialSnapshot3D>);

/// Context-admitted placement state bound to one exact PBR snapshot.
#[derive(Clone)]
pub struct PbrModelState3D(pub(crate) Arc<s::MaterialModelState3D>);

impl std::fmt::Debug for PbrSnapshot3D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PbrSnapshot3D")
            .field("revision", &self.0.revision)
            .field("packets", &self.0.packets.len())
            .finish()
    }
}

impl std::fmt::Debug for PbrModelState3D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PbrModelState3D")
            .field("revision", &self.0.revision)
            .field("snapshot", &self.0.snapshot.revision)
            .finish()
    }
}

impl PbrSnapshot3D {
    /// Return this snapshot's structural revision.
    pub fn revision(&self) -> StructuralRevision {
        self.0.revision
    }

    /// Return the number of captured draw packets.
    pub fn packet_count(&self) -> usize {
        self.0.packets.len()
    }

    /// Return whether both handles refer to the same snapshot allocation.
    pub fn same_identity(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl PbrModelState3D {
    /// Return this placement state's model revision.
    pub fn revision(&self) -> ModelRevision {
        self.0.revision
    }

    /// Return whether this model captures the same snapshot allocation.
    pub fn matches_snapshot(&self, snapshot: &PbrSnapshot3D) -> bool {
        Arc::ptr_eq(&self.0.snapshot, &snapshot.0)
    }

    /// Return whether both handles refer to the same model-state allocation.
    pub fn same_identity(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Context3D {
    /// Validate and admit ordered packets at the supplied structural revision.
    /// Conversion is bounded by the Context's packet and dynamic-storage limits.
    pub fn admit_pbr_snapshot(&self, revision: StructuralRevision, packets: Vec<PbrDrawPacket3D>) -> PbrSourceResult3D<PbrSnapshot3D> {
        p::budget(self, super::PolicyBudget3D::DrawPacketsPerSnapshot, packets.len() as u64, u64::from(self.limits().policy.max_draw_packets_per_snapshot))?;

        // Reserve the complete adapter before copying the ordered packet records.
        let _conversion = self.reserve_dynamic_storage(0, 0, 0, conversion_bytes(&[(packets.len(), std::mem::size_of::<s::MaterialPacketSource3D>())])?)?;

        let packets = convert_slice(&packets, |p| s::MaterialPacketSource3D::PbrMaterial {
            geometry:       p.geometry.0.clone(),
            material:       p.material.0.clone(),
            raster:         p.raster,
            stable_ordinal: p.stable_ordinal,
        })?;

        Ok(PbrSnapshot3D(self.admit_material_snapshot(revision, packets)?))
    }

    /// Validate and admit placements for the exact captured snapshot and model revision.
    pub fn admit_pbr_model(&self, snapshot: &PbrSnapshot3D, revision: ModelRevision, placements: Vec<ModelPlacement3>) -> PbrSourceResult3D<PbrModelState3D> {
        Ok(PbrModelState3D(self.admit_material_model(snapshot.0.clone(), revision, placements)?))
    }
}

/// World-space directional-light input for the existing direct-light contract.
#[derive(Debug, Clone, Copy)]
pub struct PbrDirectionalLight3D {
    /// World-space direction from the surface toward the directional source.
    pub surface_to_source: [f64; 3],

    /// Linear RGB irradiance of the directional source.
    pub irradiance: [f32; 3],

    /// Directional shadow distance in meters.
    pub shadow_far_m: f64,
}

/// World-space point-light input with physical radius and range in meters.
#[derive(Debug, Clone, Copy)]
pub struct PbrPointLight3D {
    /// World-space position of the point source.
    pub position: WorldPoint3,

    /// Linear RGB intensity of the point source.
    pub intensity: [f32; 3],

    /// Source radius in meters used by the existing attenuation contract.
    pub radius_m: f64,

    /// Finite source range in meters.
    pub range_m: f64,
}

/// Point-light source with a world-space spot direction and angular cone.
#[derive(Debug, Clone, Copy)]
pub struct PbrSpotLight3D {
    /// Point-source position, intensity, radius and range of this spot.
    pub point: PbrPointLight3D,

    /// World-space direction from the spot emitter into the scene.
    pub emitter_to_scene: [f64; 3],

    /// Inner cone angle in radians.
    pub inner_radians: f64,

    /// Outer cone angle in radians.
    pub outer_radians: f64,
}

impl From<PbrPointLight3D> for d::PointLight3D {
    fn from(v: PbrPointLight3D) -> Self {
        Self {
            position:  v.position,
            intensity: v.intensity,
            radius_m:  v.radius_m,
            range_m:   v.range_m,
        }
    }
}

/// Producer-identified inputs for one direct-light capture.
#[derive(Debug, Clone)]
pub struct PbrDirectDescriptor3D {
    /// Producer identity of the complete direct-light source.
    pub identity: u64,

    /// Revision of the captured direct-light source.
    pub revision: u64,

    /// Physical meters represented by one scene-space unit.
    pub meters_per_scene_unit: f64,

    /// Optional directional source; absence remains distinct from zero irradiance.
    pub directional: Option<PbrDirectionalLight3D>,

    /// Ordered point sources, with at most four admitted slots.
    pub points: Arc<[PbrPointLight3D]>,

    /// Ordered spot sources, with at most four admitted slots.
    pub spots: Arc<[PbrSpotLight3D]>,
}

/// Immutable captured direct input. Complete scene admission performs the R-025
/// validation against the exact captured geometry/model and complete HDR bound.
#[derive(Clone)]
pub struct PbrDirectSource3D(Arc<d::DirectSource3D>);

impl PbrDirectSource3D {
    /// Capture immutable light inputs and their exact snapshot/model associations.
    /// This bounds point/spot counts and converts inputs; complete R-025 and HDR
    /// qualification remains with scene admission.
    pub fn capture(input: PbrDirectDescriptor3D, snapshot: &PbrSnapshot3D, model: &PbrModelState3D) -> PbrSourceResult3D<Self> {
        if input.points.len() > 4 || input.spots.len() > 4 {
            return Err(PbrSourceError3D::Direct {
                field: "source slots",
                cause: "more than four point/spot sources",
            });
        }

        // Capture the exact scene associations after the finite source-count check.
        Ok(Self(Arc::new(d::DirectSource3D {
            identity:              input.identity,
            revision:              input.revision,
            meters_per_scene_unit: input.meters_per_scene_unit,
            directional:           input.directional.map(|v| d::Directional3D {
                surface_to_source: v.surface_to_source,
                irradiance:        v.irradiance,
                shadow_far_m:      v.shadow_far_m,
            }),
            points:                convert_slice(&input.points, |v| (*v).into())?.into(),
            spots:                 convert_slice(&input.spots, |v| d::SpotLight3D {
                point:            v.point.into(),
                emitter_to_scene: v.emitter_to_scene,
                inner_radians:    v.inner_radians,
                outer_radians:    v.outer_radians,
            })?
            .into(),
            snapshot:              snapshot.0.clone(),
            model:                 model.0.clone(),
        })))
    }

    /// Return the captured direct-source identity and revision.
    pub fn identity(&self) -> (u64, u64) {
        (self.0.identity, self.0.revision)
    }

    /// Return whether both handles refer to the same direct-source allocation.
    pub fn same_identity(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Producer-identified HDR exposure and complete scene radiance bound.
#[derive(Debug, Clone, Copy)]
pub struct PbrHdrSource3D {
    /// Producer identity of the captured HDR source.
    pub identity: u64,

    /// Revision of the captured HDR source.
    pub revision: u64,

    /// Finite exposure in EV, from -16 through 16.
    pub exposure_ev: f32,

    /// Producer's complete material+direct+emission+E/G nonnegative RGB envelope.
    pub maximum_rgb: [f32; 3],
}

/// Complete PBR scene inputs with independent direct, environment and GI presence.
#[derive(Clone)]
pub struct PbrSceneDescriptor3D {
    /// Exact structural snapshot captured by this scene.
    pub snapshot: PbrSnapshot3D,

    /// Placement state associated with the captured snapshot.
    pub model: PbrModelState3D,

    /// Exposure and complete nonnegative RGB envelope for this scene.
    pub hdr: PbrHdrSource3D,

    /// Requested supported sample count.
    pub samples: super::SampleCount3D,

    /// Optional direct-light source with the same captured scene associations.
    pub direct: Option<PbrDirectSource3D>,

    /// Optional indirect source whose environment and GI inputs have independent presence.
    pub indirect: Option<PbrIndirectSource3D>,
}

/// Context-validated PBR scene with captured geometry, placement, lighting and HDR inputs.
#[derive(Debug, Clone)]
pub struct PbrScene3D(pub(crate) Arc<p::MaterialSceneSource3D>);

impl PbrScene3D {
    /// Return the HDR source values captured by this scene.
    pub fn hdr(&self) -> PbrHdrSource3D {
        PbrHdrSource3D {
            identity:    self.0.hdr.identity,
            revision:    self.0.hdr.revision,
            exposure_ev: self.0.hdr.exposure_ev,
            maximum_rgb: self.0.hdr.maximum_rgb,
        }
    }

    /// Return the captured direct-light source when present.
    pub fn direct(&self) -> Option<PbrDirectSource3D> {
        self.0.direct.as_ref().map(|s| PbrDirectSource3D(s.clone()))
    }

    /// Return the captured indirect source when present.
    pub fn indirect(&self) -> Option<PbrIndirectSource3D> {
        self.0.indirect.as_ref().map(|s| PbrIndirectSource3D(s.clone()))
    }

    /// Return the identity and revision of this scene's captured HDR source.
    pub fn identity(&self) -> (u64, u64) {
        (self.0.hdr.identity, self.0.hdr.revision)
    }

    /// Return a handle to this scene's exact captured snapshot.
    pub fn snapshot(&self) -> PbrSnapshot3D {
        PbrSnapshot3D(self.0.snapshot.clone())
    }

    /// Return a handle to this scene's exact captured model state.
    pub fn model(&self) -> PbrModelState3D {
        PbrModelState3D(self.0.model.clone())
    }

    /// Return whether both handles refer to the same scene allocation.
    pub fn same_identity(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Return direct-light, environment and GI presence, in that order.
    pub fn presence(&self) -> (bool, bool, bool) {
        (self.0.direct.is_some(), self.0.indirect.as_ref().is_some_and(|i| i.environment.is_some()), self.0.indirect.as_ref().is_some_and(|i| i.gi.is_some()))
    }

    /// Return the admitted per-pixel sample count.
    pub fn samples(&self) -> u32 {
        self.0.samples
    }
}

impl Context3D {
    /// Validate complete scene associations, source inputs and the HDR bound through this Context.
    pub fn admit_pbr_scene(&self, input: PbrSceneDescriptor3D) -> PbrSourceResult3D<PbrScene3D> {
        let source = p::MaterialSceneSource3D {
            snapshot:             input.snapshot.0,
            model:                input.model.0,
            hdr:                  hdr::HdrSource3D {
                identity:    input.hdr.identity,
                revision:    input.hdr.revision,
                exposure_ev: input.hdr.exposure_ev,
                maximum_rgb: input.hdr.maximum_rgb,
            },
            samples:              input.samples.value(),
            direct:               input.direct.map(|v| v.0),
            indirect:             input.indirect.map(|v| v.0),
            #[cfg(test)]
            observe:              false,
        };
        source.validate(self)?;
        Ok(PbrScene3D(Arc::new(source)))
    }
}

/// Handedness of the producer's original source coordinate system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrOriginalHandedness3D {
    /// The original source uses right-handed coordinates.
    Right,

    /// The original source uses left-handed coordinates.
    Left,
}

/// Producer-declared source reflection axis for handedness correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrSourceReflectionAxis3D {
    /// Reflect the source X axis.
    X,

    /// Reflect the source Y axis.
    Y,

    /// Reflect the source Z axis.
    Z,
}

/// Producer attribution and original coordinate facts for an indirect-light derivation.
#[derive(Debug, Clone)]
pub struct PbrProducerEvidence3D {
    /// Identity of the original source field.
    pub original_identity: u64,

    /// Revision of the original source field.
    pub original_revision: u64,

    /// Identity of the source derivation producer.
    pub producer_identity: u64,

    /// Revision of the source derivation producer.
    pub producer_revision: u64,

    /// Identity of the captured derivation evidence.
    pub evidence_identity: u64,

    /// World identity to which the derived inputs are attributed.
    pub world_identity: u64,

    /// Original source handedness, when supplied by the producer.
    pub original_handedness: Option<PbrOriginalHandedness3D>,

    /// Producer-declared source reflection axis, when supplied.
    pub handedness_correction: Option<PbrSourceReflectionAxis3D>,

    /// Producer-declared original-to-world orientation, when supplied.
    pub original_to_world: Option<Orientation3>,

    /// Producer-declared integration work for this derivation.
    pub integration_work: u64,

    /// Producer-declared absolute error bound for this derivation.
    pub absolute_error_bound: f64,
}

impl PbrProducerEvidence3D {
    fn private(self, derivation: i::SourceDerivation3D) -> Arc<i::ProducerEvidence3D> {
        Arc::new(i::ProducerEvidence3D {
            original_identity:     self.original_identity,
            original_revision:     self.original_revision,
            producer_identity:     self.producer_identity,
            producer_revision:     self.producer_revision,
            evidence_identity:     self.evidence_identity,
            world_identity:        self.world_identity,
            original_handedness:   self.original_handedness.map(|h| match h {
                PbrOriginalHandedness3D::Right => i::OriginalHandedness3D::Right,
                PbrOriginalHandedness3D::Left => i::OriginalHandedness3D::Left,
            }),
            handedness_correction: self.handedness_correction.map(|h| match h {
                PbrSourceReflectionAxis3D::X => i::SourceReflectionAxis3D::X,
                PbrSourceReflectionAxis3D::Y => i::SourceReflectionAxis3D::Y,
                PbrSourceReflectionAxis3D::Z => i::SourceReflectionAxis3D::Z,
            }),
            original_to_world:     self.original_to_world,
            integration_work:      self.integration_work,
            absolute_error_bound:  self.absolute_error_bound,
            derivation:            Arc::new(derivation),
        })
    }
}

/// Unverified producer capture. Qualification occurs only at asset/scene
/// admission. All three derived buffers retain their actual common attribution.
#[derive(Clone)]
pub struct PbrEnvironmentInput3D {
    evidence: Arc<i::ProducerEvidence3D>,
    bits:     [Arc<[u16]>; 3],
}

impl PbrEnvironmentInput3D {
    /// Capture the original field, reference observations and three producer-derived buffers.
    /// Capturing retains their common attribution; asset/scene admission performs qualification.
    pub fn capture(
        evidence: PbrProducerEvidence3D,
        method: Arc<str>,
        original_field: Arc<[f64]>,
        reference_observations: Arc<[f64]>,
        derived: [Arc<[u16]>; 3],
    ) -> Self {
        let evidence = evidence.private(i::SourceDerivation3D::Environment {
            method,
            original_field,
            reference_observations,
            derived: derived.each_ref().map(Arc::downgrade),
        });
        Self { evidence, bits: derived }
    }
}

/// Role of one producer-derived environment asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbrEnvironmentRole3D {
    /// Producer-derived diffuse environment input.
    Diffuse,

    /// Producer-derived specular environment input.
    Specular,

    /// Producer-derived BRDF lookup input.
    BrdfLut,
}

impl From<PbrEnvironmentRole3D> for i::EnvironmentRole3D {
    fn from(v: PbrEnvironmentRole3D) -> Self {
        match v {
            PbrEnvironmentRole3D::Diffuse => Self::Diffuse,
            PbrEnvironmentRole3D::Specular => Self::Specular,
            PbrEnvironmentRole3D::BrdfLut => Self::BrdfLut,
        }
    }
}

/// Context-admitted environment asset with the existing resource identity.
#[derive(Debug, Clone)]
pub struct PbrEnvironmentAsset3D(i::EnvironmentHandle3D);

/// Environment source assembled from captured asset handles and common producer attribution.
#[derive(Clone)]
pub struct PbrEnvironment3D(Arc<i::EnvironmentSource3D>);

impl PbrEnvironment3D {
    /// Return whether both handles refer to the same environment-source allocation.
    pub fn same_identity(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Context3D {
    /// Validate and register the selected producer-derived environment asset through this Context.
    pub fn admit_pbr_environment_asset(
        &self,
        input: &PbrEnvironmentInput3D,
        identity: u64,
        revision: u64,
        role: PbrEnvironmentRole3D,
        previous: Option<&PbrEnvironmentAsset3D>,
    ) -> PbrSourceResult3D<PbrEnvironmentAsset3D> {
        let index = match role {
            PbrEnvironmentRole3D::Diffuse => 0,
            PbrEnvironmentRole3D::Specular => 1,
            PbrEnvironmentRole3D::BrdfLut => 2,
        };
        Ok(PbrEnvironmentAsset3D(self.register_environment_asset(
            identity,
            revision,
            role.into(),
            input.evidence.clone(),
            input.bits[index].clone(),
            previous.map(|h| &h.0),
        )?))
    }

    /// Assemble the three environment roles and sampler from their captured handles.
    /// The original producer evidence is retained with the resulting environment source.
    pub fn admit_pbr_environment(
        &self,
        input: &PbrEnvironmentInput3D,
        assets: [Option<PbrEnvironmentAsset3D>; 3],
        sampler: Option<SamplerHandle>,
    ) -> PbrSourceResult3D<PbrEnvironment3D> {
        Ok(PbrEnvironment3D(Arc::new(i::EnvironmentSource3D::from_handles(self, input.evidence.clone(), assets.map(|v| v.map(|v| v.0)), sampler)?)))
    }

    /// Retire the captured environment asset through its owning Context.
    pub fn retire_pbr_environment_asset(&self, h: &PbrEnvironmentAsset3D) -> PbrSourceResult3D<()> {
        Ok(self.retire_environment_asset(&h.0)?)
    }
}

/// Original static transport field and exactly two producer-owned applications;
/// the library never bakes, rotates, or relabels the WORLD lobes.
#[derive(Clone)]
pub struct PbrTransportInput3D(Arc<i::ProducerEvidence3D>);

impl PbrTransportInput3D {
    /// Capture the original static transport field and the producer's two applications.
    /// This capture performs no transport integration or world-lobe transformation.
    pub fn capture(
        evidence: PbrProducerEvidence3D,
        method: Arc<str>,
        original_transport_field: Arc<[f64]>,
        first: [[f64; 3]; 6],
        second: [[f64; 3]; 6],
    ) -> Self {
        Self(evidence.private(i::SourceDerivation3D::StaticTransport {
            method,
            original_transport_field,
            first,
            second,
        }))
    }
}

/// Exact retained scene dependencies used to qualify one GI source.
#[derive(Clone)]
pub struct PbrGiDependencies3D {
    /// Exact structural snapshot captured by this GI source.
    pub snapshot: PbrSnapshot3D,

    /// Exact model state captured by this GI source.
    pub model: PbrModelState3D,

    /// Optional direct source included in the captured dependencies.
    pub direct: Option<PbrDirectSource3D>,

    /// Optional environment source included in the captured dependencies.
    pub environment: Option<PbrEnvironment3D>,

    /// Visibility revision included in the captured dependencies.
    pub visibility_revision: u64,
}

/// Producer-identified GI source, two-step transport evidence and exact captured dependencies.
#[derive(Clone)]
pub struct PbrGiDescriptor3D {
    /// Producer identity of the GI source.
    pub identity: u64,

    /// Revision of this GI source.
    pub revision: u64,

    /// Packet key covered by this GI source.
    pub packet: u64,

    /// Producer's surface-patch identity.
    pub patch: u64,

    /// Captured original static transport field and two producer-owned applications.
    pub evidence: PbrTransportInput3D,

    /// Exact scene dependencies captured with this GI source.
    pub dependencies: PbrGiDependencies3D,

    /// Identity of the original transport record.
    pub transport_source: u64,

    /// Identity of the first transport-application record.
    pub first_transport: u64,

    /// Identity of the second transport-application record.
    pub second_transport: u64,

    /// WORLD +X,-X,+Y,-Y,+Z,-Z RGB, excluding L0.
    pub lobes: [[f32; 3]; 6],
}

/// Context-admitted GI source with the existing resource-generation identity.
#[derive(Debug, Clone)]
pub struct PbrGi3D(i::GiHandle3D);

/// Captured independent environment and GI sources for later complete scene admission.
#[derive(Clone)]
pub struct PbrIndirectSource3D(Arc<i::IndirectSource3D>);

/// Producer-identified indirect input with independent environment and per-packet GI presence.
#[derive(Clone)]
pub struct PbrIndirectDescriptor3D {
    /// Producer identity of the complete indirect source.
    pub identity: u64,

    /// Revision of the captured indirect source.
    pub revision: u64,

    /// World identity shared by the supplied indirect inputs.
    pub world_identity: u64,

    /// Optional environment source, independent of GI presence.
    pub environment: Option<PbrEnvironment3D>,

    /// Optional per-packet GI array, retaining independent absence for each entry.
    pub gi: Option<Arc<[Option<PbrGi3D>]>>,

    /// Visibility revision captured by the complete indirect source.
    pub visibility_revision: u64,
}

impl PbrIndirectSource3D {
    /// Return the captured indirect source's world identity.
    pub fn world_identity(&self) -> u64 {
        self.0.world_identity
    }

    /// Return the captured visibility revision.
    pub fn visibility_revision(&self) -> u64 {
        self.0.visibility_revision
    }

    /// Return the captured environment source when present.
    pub fn environment(&self) -> Option<PbrEnvironment3D> {
        self.0.environment.as_ref().map(|s| PbrEnvironment3D(s.clone()))
    }

    /// Return the captured indirect-source identity and revision.
    pub fn identity(&self) -> (u64, u64) {
        (self.0.identity, self.0.revision)
    }

    /// Return whether both handles refer to the same indirect-source allocation.
    pub fn same_identity(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Context3D {
    /// Validate and register the supplied GI source and two-step transport evidence through this Context.
    pub fn admit_pbr_gi(&self, input: PbrGiDescriptor3D, previous: Option<&PbrGi3D>) -> PbrSourceResult3D<PbrGi3D> {
        let deps = input.dependencies;
        let source = i::GiSource3D {
            identity:         input.identity,
            revision:         input.revision,
            packet:           input.packet,
            patch:            input.patch,
            evidence:         input.evidence.0,
            dependencies:     i::GiDependencies3D {
                snapshot:            deps.snapshot.0,
                model:               deps.model.0,
                direct:              deps.direct.map(|v| v.0),
                environment:         deps.environment.map(|v| v.0),
                visibility_revision: deps.visibility_revision,
            },
            transport_source: input.transport_source,
            first_transport:  input.first_transport,
            second_transport: input.second_transport,
            lobes:            input.lobes,
        };
        Ok(PbrGi3D(self.register_gi_source(source, previous.map(|h| &h.0))?))
    }

    /// Captures concrete leases; complete scene admission checks all independent
    /// geometry/material/model/light/E/visibility dependencies and the full bound.
    pub fn capture_pbr_indirect(&self, input: PbrIndirectDescriptor3D) -> PbrSourceResult3D<PbrIndirectSource3D> {
        let gi = input
            .gi
            .map(|items| {
                p::budget(
                    self,
                    super::PolicyBudget3D::DrawPacketsPerSnapshot,
                    items.len() as u64,
                    u64::from(self.limits().policy.max_draw_packets_per_snapshot),
                )?;

                // Reserve the complete optional lease array before acquiring its entries.
                let _conversion = self.reserve_dynamic_storage(0, 0, 0, conversion_bytes(&[(items.len(), std::mem::size_of::<Option<i::GiLease3D>>())])?)?;
                let mut leases = Vec::new();
                leases
                    .try_reserve_exact(items.len())
                    .map_err(|_| PbrSourceError3D::Association("bounded indirect adapter storage unavailable"))?;

                // Retain each packet's own optional GI source.
                for item in items.iter() {
                    leases.push(item.as_ref().map(|v| self.lease_gi_source(&v.0)).transpose()?);
                }

                Ok::<Arc<[_]>, PbrSourceError3D>(leases.into())
            })
            .transpose()?;

        Ok(PbrIndirectSource3D(Arc::new(i::IndirectSource3D {
            identity: input.identity,
            revision: input.revision,
            world_identity: input.world_identity,
            environment: input.environment.map(|v| v.0),
            gi,
            visibility_revision: input.visibility_revision,
        })))
    }

    /// Retire the captured GI source through its owning Context.
    pub fn retire_pbr_gi(&self, h: &PbrGi3D) -> PbrSourceResult3D<()> {
        Ok(self.retire_gi_source(&h.0)?)
    }
}

/// Read-only truthful source-family projection of an actual retained target.
#[derive(Clone, Copy)]
pub struct PbrViewportTuple3D<'a>(pub(crate) &'a super::viewport::MaterialViewport3DTuple);

impl PbrViewportTuple3D<'_> {
    /// Return a scene handle for this tuple's exact captured source.
    pub fn source(&self) -> PbrScene3D {
        PbrScene3D(self.0.source().clone())
    }

    /// Return the request serial retained in this tuple.
    pub fn request_serial(&self) -> super::Viewport3DRequestSerial {
        self.0.request_serial()
    }

    /// Return the target compatibility key retained in this tuple.
    pub fn target_key(&self) -> super::Viewport3DTargetCompatibilityKey {
        self.0.target_key()
    }

    /// Return the view revision retained in this tuple.
    pub fn view_revision(&self) -> super::Viewport3DViewRevision {
        self.0.view_revision()
    }

    /// Return the captured view descriptor.
    pub fn view(&self) -> super::ViewDescriptor3 {
        self.0.view()
    }

    /// Return the captured snapshot's structural revision.
    pub fn structural_revision(&self) -> StructuralRevision {
        self.0.structural_revision()
    }

    /// Return the captured model-state revision.
    pub fn model_revision(&self) -> ModelRevision {
        self.0.model_revision()
    }
}

impl super::Viewport3DStatus {
    /// Return the PBR-family projection of the requested material tuple, when present.
    pub fn pbr_requested(&self) -> Option<PbrViewportTuple3D<'_>> {
        self.requested_material().map(PbrViewportTuple3D)
    }

    /// Return the PBR-family projection of the committed material tuple, when present.
    pub fn pbr_committed(&self) -> Option<PbrViewportTuple3D<'_>> {
        self.committed_material().map(PbrViewportTuple3D)
    }
}
