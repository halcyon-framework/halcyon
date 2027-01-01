use std::sync::Arc;

use thiserror::Error;

use super::{
    LocalPoint3, LocalVector3,
    context::{SamplerHandle, TextureHandle},
};

/// Byte offset of local position in the canonical interleaved vertex stream: zero.
pub const CANONICAL_POSITION_OFFSET: u64 = 0;

/// Byte offset of the three-component normal in the canonical vertex stream: twelve.
pub const CANONICAL_NORMAL_OFFSET: u64 = 12;

/// Byte offset of the two-component UV in the canonical vertex stream: twenty-four.
pub const CANONICAL_UV_OFFSET: u64 = 24;

/// Byte offset of linear UNORM8 RGBA color in the canonical vertex stream: thirty-two.
pub const CANONICAL_COLOR_OFFSET: u64 = 32;

/// Byte stride of one canonical position/normal/UV/color vertex: thirty-six.
pub const CANONICAL_VERTEX_STRIDE: u64 = 36;

/// Rejection from checked geometry streams, triangle counts, indices, or canonical byte sizes.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Geometry3DError {
    /// The geometry source is empty.
    #[error("geometry must contain at least one complete triangle")]
    EmptyGeometry,

    /// A supplied optional stream has a different element count from positions.
    #[error("{semantic} stream length {actual} does not match position count {positions}")]
    SemanticLengthMismatch {
        /// Name of the mismatched optional stream.
        semantic: &'static str,

        /// Element count of the mandatory position stream.
        positions: usize,

        /// Element count of the supplied optional stream.
        actual: usize,
    },

    /// A supplied normal cannot be normalized to a finite nonzero vector.
    #[error("normal at vertex {vertex} must be finite and non-zero")]
    InvalidNormal {
        /// Zero-based vertex whose supplied normal was rejected.
        vertex: usize,
    },

    /// At least one supplied UV component is non-finite.
    #[error("texture coordinate components must be finite")]
    NonFiniteTextureCoordinate,

    /// The selected draw count is zero or is not divisible by three.
    #[error("draw count {count} is not a non-zero triangle-list count")]
    InvalidTriangleListCount {
        /// Index count for indexed geometry, or position count for unindexed geometry.
        count: usize,
    },

    /// An indexed draw references a vertex outside the position stream.
    #[error("index {index} at element {element} is outside vertex count {vertices}")]
    IndexOutOfRange {
        /// Zero-based element in the index stream.
        element: usize,

        /// Index value stored at that element.
        index: u32,

        /// Number of available positions.
        vertices: usize,
    },

    /// Geometry count, byte-size arithmetic, or a packing allocation failed.
    #[error("geometry count or canonical byte size is not representable")]
    SizeOverflow,
}

/// Rejection while retaining appearance source; shader admission has a separate error contract.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Appearance3DError {
    /// The supplied WGSL source is empty or consists entirely of whitespace.
    #[error("appearance WGSL source must not be empty")]
    EmptySource,

    /// The retained source's UTF-8 byte length cannot be represented.
    #[error("appearance source byte length is not representable")]
    SizeOverflow,
}

/// Rejection from a 2D texture source's dimensions or exact texel byte count.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum Texture3DError {
    /// At least one texture dimension is zero.
    #[error("texture extent must be non-zero, got {width}x{height}")]
    EmptyExtent {
        /// Supplied texture width in texels.
        width: u32,

        /// Supplied texture height in texels.
        height: u32,
    },

    /// The checked texture byte count cannot be represented.
    #[error("texture extent byte size is not representable")]
    SizeOverflow,

    /// Supplied texel bytes do not match dimensions and format.
    #[error("texture texel byte length mismatch: expected {expected}, got {actual}")]
    TexelByteLengthMismatch {
        /// Required byte count for the supplied dimensions and format.
        expected: u64,

        /// Byte count of the supplied texel stream.
        actual: u64,
    },
}

/// RGBA byte formats accepted by the 3D substrate's 2D appearance textures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureFormat3D {
    /// Four UNORM8 channels sampled without sRGB decoding.
    Rgba8Unorm,

    /// Four UNORM8 storage channels with sRGB decoding of RGB during sampling.
    Rgba8UnormSrgb,
}

impl TextureFormat3D {
    /// Returns the fixed four-byte texel size of either supported RGBA format.
    pub const fn bytes_per_texel(self) -> u64 {
        match self {
            Self::Rgba8Unorm | Self::Rgba8UnormSrgb => 4,
        }
    }

    pub(crate) const fn as_wgpu(self) -> wgpu::TextureFormat {
        match self {
            Self::Rgba8Unorm => wgpu::TextureFormat::Rgba8Unorm,
            Self::Rgba8UnormSrgb => wgpu::TextureFormat::Rgba8UnormSrgb,
        }
    }
}

/// Immutable, tightly packed 2D RGBA texels retained in shared CPU storage.
///
/// Construction checks dimensions and byte length. It creates no GPU texture and
/// does not replace context-specific resource or Device-limit admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture3D {
    width:          u32,
    height:         u32,
    format:         TextureFormat3D,
    texels:         Arc<[u8]>,
    texel_byte_len: u64,
}

impl Texture3D {
    /// Retains tightly packed texels after checking nonzero dimensions and exact byte length.
    ///
    /// The required byte count is width times height times the format's bytes per texel.
    /// Context budgets and live Device limits are checked separately from this CPU descriptor.
    pub fn try_new(width: u32, height: u32, format: TextureFormat3D, texels: Vec<u8>) -> Result<Self, Texture3DError> {
        if width == 0 || height == 0 {
            return Err(Texture3DError::EmptyExtent { width, height });
        }
        let expected = u64::from(width)
            .checked_mul(u64::from(height))
            .and_then(|texels| texels.checked_mul(format.bytes_per_texel()))
            .ok_or(Texture3DError::SizeOverflow)?;
        let actual = u64::try_from(texels.len()).map_err(|_| Texture3DError::SizeOverflow)?;
        if actual != expected {
            return Err(Texture3DError::TexelByteLengthMismatch { expected, actual });
        }
        Ok(Self {
            width,
            height,
            format,
            texels: texels.into(),
            texel_byte_len: actual,
        })
    }

    /// Returns width in texels.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Returns height in texels.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Returns the storage format that determines sampling conversion.
    pub const fn format(&self) -> TextureFormat3D {
        self.format
    }

    /// Borrows the retained tightly packed RGBA texel bytes.
    pub fn texels(&self) -> &[u8] {
        &self.texels
    }

    /// Returns the exact retained texel byte count.
    pub const fn texel_byte_len(&self) -> u64 {
        self.texel_byte_len
    }
}

/// Addressing policy for one texture-coordinate axis outside the texture's unit interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SamplerAddressMode {
    /// Clamp out-of-range coordinates to the texture edge.
    ClampToEdge,

    /// Repeat the texture once per coordinate interval.
    Repeat,

    /// Repeat the texture with alternating direction in successive intervals.
    MirrorRepeat,
}

impl SamplerAddressMode {
    pub(crate) const fn as_wgpu(self) -> wgpu::AddressMode {
        match self {
            Self::ClampToEdge => wgpu::AddressMode::ClampToEdge,
            Self::Repeat => wgpu::AddressMode::Repeat,
            Self::MirrorRepeat => wgpu::AddressMode::MirrorRepeat,
        }
    }
}

/// Texel filtering policy for texture magnification or minification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SamplerFilterMode {
    /// Choose the nearest texel when sampling.
    Nearest,

    /// Interpolate neighboring texels when sampling.
    Linear,
}

impl SamplerFilterMode {
    pub(crate) const fn as_wgpu(self) -> wgpu::FilterMode {
        match self {
            Self::Nearest => wgpu::FilterMode::Nearest,
            Self::Linear => wgpu::FilterMode::Linear,
        }
    }
}

/// Immutable U/V addressing and magnification/minification policy; defaults to linear clamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sampler3D {
    address_mode_u: SamplerAddressMode,
    address_mode_v: SamplerAddressMode,
    mag_filter:     SamplerFilterMode,
    min_filter:     SamplerFilterMode,
}

impl Sampler3D {
    /// Linear magnification/minification with both texture axes clamped to their edges.
    pub const LINEAR_CLAMP: Self =
        Self::new(SamplerAddressMode::ClampToEdge, SamplerAddressMode::ClampToEdge, SamplerFilterMode::Linear, SamplerFilterMode::Linear);

    /// Stores the selected U/V addressing and magnification/minification filters.
    pub const fn new(
        address_mode_u: SamplerAddressMode,
        address_mode_v: SamplerAddressMode,
        mag_filter: SamplerFilterMode,
        min_filter: SamplerFilterMode,
    ) -> Self {
        Self {
            address_mode_u,
            address_mode_v,
            mag_filter,
            min_filter,
        }
    }

    /// Returns addressing policy for the U coordinate.
    pub const fn address_mode_u(self) -> SamplerAddressMode {
        self.address_mode_u
    }

    /// Returns addressing policy for the V coordinate.
    pub const fn address_mode_v(self) -> SamplerAddressMode {
        self.address_mode_v
    }

    /// Returns the magnification filter.
    pub const fn mag_filter(self) -> SamplerFilterMode {
        self.mag_filter
    }

    /// Returns the minification filter.
    pub const fn min_filter(self) -> SamplerFilterMode {
        self.min_filter
    }
}

impl Default for Sampler3D {
    fn default() -> Self {
        Self::LINEAR_CLAMP
    }
}

/// Retained typed texture/sampler pair for one appearance.
///
/// Pairing handles here performs no context or compatibility validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppearanceTextureBinding {
    texture: TextureHandle,
    sampler: SamplerHandle,
}

impl AppearanceTextureBinding {
    /// Retains the supplied typed handles without performing context or compatibility checks.
    pub fn new(texture: TextureHandle, sampler: SamplerHandle) -> Self {
        Self { texture, sampler }
    }

    /// Borrows the retained texture handle.
    pub const fn texture(&self) -> &TextureHandle {
        &self.texture
    }

    /// Borrows the retained sampler handle.
    pub const fn sampler(&self) -> &SamplerHandle {
        &self.sampler
    }
}

/// Opaque or discard-based alpha-mask classification for the controlled appearance path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppearanceMode {
    /// Draw surviving samples as opaque; this is the default classification.
    #[default]
    Opaque,

    /// Allow discard-based cutouts while surviving samples remain opaque.
    AlphaMask,
}

/// Finite UV coordinates; values outside the unit interval are permitted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextureCoordinate2 {
    u: f32,
    v: f32,
}

impl TextureCoordinate2 {
    /// Checks that both UV components are finite; coordinates are not clamped to the unit interval.
    pub fn try_new(u: f32, v: f32) -> Result<Self, Geometry3DError> {
        if !(u.is_finite() && v.is_finite()) {
            return Err(Geometry3DError::NonFiniteTextureCoordinate);
        }
        Ok(Self { u, v })
    }

    /// Returns the U coordinate.
    pub const fn u(self) -> f32 {
        self.u
    }

    /// Returns the V coordinate.
    pub const fn v(self) -> f32 {
        self.v
    }
}

/// Straight-linear RGBA modulation encoded as linear-quantized UNORM8 bytes.
///
/// The RGB bytes are not sRGB-encoded and alpha is not premultiplied. Construction
/// performs no transfer-function conversion or premultiplication.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinearVertexColorRgba8([u8; 4]);

impl LinearVertexColorRgba8 {
    /// Opaque linear white with all four UNORM8 channel bytes equal to 255.
    pub const OPAQUE_WHITE: Self = Self::from_linear_unorm8(255, 255, 255, 255);

    /// Retains already linear-quantized UNORM8 channel bytes exactly as supplied.
    pub const fn from_linear_unorm8(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self([red, green, blue, alpha])
    }

    /// Returns the stored straight-linear RGBA bytes without conversion or premultiplication.
    pub const fn to_array(self) -> [u8; 4] {
        self.0
    }
}

/// Opaque linear white used when the geometry source supplies no vertex-color stream.
pub const DEFAULT_LINEAR_VERTEX_COLOR: LinearVertexColorRgba8 = LinearVertexColorRgba8::OPAQUE_WHITE;

/// Fixed Normal/UV/Color flags describing supplied streams or required appearance inputs.
///
/// Fallback vertex values do not mark an absent source semantic as supplied.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GeometrySemantics {
    normal: bool,
    uv:     bool,
    color:  bool,
}

impl GeometrySemantics {
    /// Empty semantic set: no normal, UV, or color flag is present.
    pub const NONE: Self = Self {
        normal: false,
        uv:     false,
        color:  false,
    };

    /// Stores exactly the supplied Normal, UV, and Color flags.
    pub const fn new(normal: bool, uv: bool, color: bool) -> Self {
        Self { normal, uv, color }
    }

    /// Returns whether the Normal flag is present.
    pub const fn has_normal(self) -> bool {
        self.normal
    }

    /// Returns whether the UV flag is present.
    pub const fn has_uv(self) -> bool {
        self.uv
    }

    /// Returns whether the Color flag is present.
    pub const fn has_color(self) -> bool {
        self.color
    }

    /// Returns whether this set includes every flag in the required set.
    pub const fn contains(self, required: Self) -> bool {
        (!required.normal || self.normal) && (!required.uv || self.uv) && (!required.color || self.color)
    }
}

/// Immutable source indices, or an unindexed draw; the geometry descriptor checks triangle counts and ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GeometryIndices {
    /// Draw the position stream directly, with no index elements.
    Unindexed,

    /// Retain shared immutable sixteen-bit index elements.
    U16(Arc<[u16]>),

    /// Retain shared immutable thirty-two-bit index elements.
    U32(Arc<[u32]>),
}

impl GeometryIndices {
    /// Moves sixteen-bit indices into shared immutable storage; range checks belong to the geometry descriptor.
    pub fn from_u16(indices: Vec<u16>) -> Self {
        Self::U16(indices.into())
    }

    /// Moves thirty-two-bit indices into shared immutable storage; range checks belong to the geometry descriptor.
    pub fn from_u32(indices: Vec<u32>) -> Self {
        Self::U32(indices.into())
    }

    /// Returns the number of index elements, or zero for an unindexed draw.
    pub fn len(&self) -> usize {
        match self {
            Self::Unindexed => 0,
            Self::U16(indices) => indices.len(),
            Self::U32(indices) => indices.len(),
        }
    }

    /// Returns whether this value carries an index stream, including an empty indexed stream.
    pub const fn is_indexed(&self) -> bool {
        !matches!(self, Self::Unindexed)
    }

    /// Returns bytes per index element: zero for unindexed, two for U16, or four for U32.
    pub const fn element_size(&self) -> u64 {
        match self {
            Self::Unindexed => 0,
            Self::U16(_) => 2,
            Self::U32(_) => 4,
        }
    }
}

/// Checked immutable triangle-list source with shared streams and canonical byte counts.
///
/// Absent optional streams retain their absence; canonical packing supplies fixed
/// default values without adding semantic-presence flags. Construction creates no GPU resource.
#[derive(Debug, Clone, PartialEq)]
pub struct GeometrySourceDescriptor {
    positions:              Arc<[LocalPoint3]>,
    normals:                Option<Arc<[LocalVector3]>>,
    uvs:                    Option<Arc<[TextureCoordinate2]>>,
    colors:                 Option<Arc<[LinearVertexColorRgba8]>>,
    indices:                GeometryIndices,
    semantics:              GeometrySemantics,
    vertex_count:           u64,
    index_count:            u64,
    canonical_vertex_bytes: u64,
    canonical_index_bytes:  u64,
    canonical_total_bytes:  u64,
}

impl GeometrySourceDescriptor {
    /// Checks complete triangle-list geometry and retains the admitted streams.
    ///
    /// Positions must be nonempty; each supplied optional stream must match their count.
    /// Supplied normals are normalized and must be finite and nonzero. The draw count
    /// must be nonzero and divisible by three, and every index must address a position.
    /// Canonical byte counts use checked arithmetic; context budgets and GPU creation remain separate.
    pub fn try_new(
        positions: Vec<LocalPoint3>,
        normals: Option<Vec<LocalVector3>>,
        uvs: Option<Vec<TextureCoordinate2>>,
        colors: Option<Vec<LinearVertexColorRgba8>>,
        indices: GeometryIndices,
    ) -> Result<Self, Geometry3DError> {
        // Reject an empty vertex domain before checking optional attributes.
        if positions.is_empty() {
            return Err(Geometry3DError::EmptyGeometry);
        }

        // Every supplied attribute stream must match position cardinality.
        validate_stream_length("normal", positions.len(), normals.as_deref())?;
        validate_stream_length("uv", positions.len(), uvs.as_deref())?;
        validate_stream_length("color", positions.len(), colors.as_deref())?;

        // Normalize supplied normals before capturing immutable attribute arrays.
        let normals = normals
            .map(|normals| {
                normals
                    .into_iter()
                    .enumerate()
                    .map(|(vertex, normal)| normalize_normal(vertex, normal))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;

        // Validate whole triangles against the indexed or unindexed draw count.
        let draw_count = if indices.is_indexed() { indices.len() } else { positions.len() };
        if draw_count == 0 || draw_count % 3 != 0 {
            return Err(Geometry3DError::InvalidTriangleListCount { count: draw_count });
        }

        // Every index must address the source position stream.
        validate_indices(&indices, positions.len())?;

        // Derive exact canonical payload sizes with checked arithmetic.
        let vertex_count = u64::try_from(positions.len()).map_err(|_| Geometry3DError::SizeOverflow)?;
        let index_count = u64::try_from(indices.len()).map_err(|_| Geometry3DError::SizeOverflow)?;
        let canonical_vertex_bytes = vertex_count.checked_mul(CANONICAL_VERTEX_STRIDE).ok_or(Geometry3DError::SizeOverflow)?;
        let canonical_index_bytes = index_count.checked_mul(indices.element_size()).ok_or(Geometry3DError::SizeOverflow)?;
        let canonical_total_bytes = canonical_vertex_bytes.checked_add(canonical_index_bytes).ok_or(Geometry3DError::SizeOverflow)?;

        let semantics = GeometrySemantics::new(normals.is_some(), uvs.is_some(), colors.is_some());

        Ok(Self {
            positions: positions.into(),
            normals: normals.map(Into::into),
            uvs: uvs.map(Into::into),
            colors: colors.map(Into::into),
            indices,
            semantics,
            vertex_count,
            index_count,
            canonical_vertex_bytes,
            canonical_index_bytes,
            canonical_total_bytes,
        })
    }

    /// Borrows the mandatory local-space position stream.
    pub fn positions(&self) -> &[LocalPoint3] {
        &self.positions
    }

    /// Borrows normalized supplied normals, or returns `None` when the source omitted them.
    pub fn normals(&self) -> Option<&[LocalVector3]> {
        self.normals.as_deref()
    }

    /// Borrows supplied UVs, or returns `None` when the source omitted them.
    pub fn uvs(&self) -> Option<&[TextureCoordinate2]> {
        self.uvs.as_deref()
    }

    /// Borrows supplied straight-linear RGBA bytes, or returns `None` when the source omitted them.
    pub fn colors(&self) -> Option<&[LinearVertexColorRgba8]> {
        self.colors.as_deref()
    }

    /// Borrows the checked index representation or unindexed marker.
    pub const fn indices(&self) -> &GeometryIndices {
        &self.indices
    }

    /// Returns which optional streams were actually supplied, independently of packing defaults.
    pub const fn semantics(&self) -> GeometrySemantics {
        self.semantics
    }

    /// Returns the number of positions.
    pub fn vertex_count(&self) -> u64 {
        self.vertex_count
    }

    /// Returns index-element count, or zero for unindexed geometry.
    pub fn index_count(&self) -> u64 {
        self.index_count
    }

    /// Returns the checked vertex count times the fixed 36-byte canonical stride.
    pub const fn canonical_vertex_bytes(&self) -> u64 {
        self.canonical_vertex_bytes
    }

    /// Returns the checked index count times its element width; unindexed geometry uses zero bytes.
    pub const fn canonical_index_bytes(&self) -> u64 {
        self.canonical_index_bytes
    }

    /// Returns vertex plus index payload bytes, excluding GPU buffer-alignment padding.
    pub const fn canonical_total_bytes(&self) -> u64 {
        self.canonical_total_bytes
    }
}

/// Immutable WGSL library source, declared semantics, and optional typed texture binding.
///
/// Construction retains source and metadata. It neither performs Naga admission
/// nor makes the appearance executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppearanceSourceDescriptor {
    source:             Arc<str>,
    source_byte_len:    u64,
    required_semantics: GeometrySemantics,
    mode:               AppearanceMode,
    texture_binding:    Option<AppearanceTextureBinding>,
}

impl AppearanceSourceDescriptor {
    /// Retains nonempty WGSL and declared semantics with opaque classification.
    ///
    /// Whitespace-only source is rejected. Shader parsing, ABI validation, and GPU
    /// materialization are not performed by this constructor.
    pub fn try_new(source: impl Into<String>, required_semantics: GeometrySemantics) -> Result<Self, Appearance3DError> {
        Self::try_new_with_mode(source, required_semantics, AppearanceMode::Opaque)
    }

    /// Retains nonempty WGSL, declared semantics, and the selected raster classification.
    ///
    /// The original source text is preserved. This checks only nonempty content and
    /// representable byte length; it performs no Naga or GPU admission.
    pub fn try_new_with_mode(source: impl Into<String>, required_semantics: GeometrySemantics, mode: AppearanceMode) -> Result<Self, Appearance3DError> {
        let source = source.into();

        // Reject whitespace-only source while retaining its original text.
        if source.trim().is_empty() {
            return Err(Appearance3DError::EmptySource);
        }

        // Count original UTF-8 bytes before capturing the immutable source descriptor.
        let source_byte_len = u64::try_from(source.len()).map_err(|_| Appearance3DError::SizeOverflow)?;

        Ok(Self {
            source: source.into(),
            source_byte_len,
            required_semantics,
            mode,
            texture_binding: None,
        })
    }

    /// Returns retained source only. Registration does not perform Naga admission
    /// and does not make this descriptor executable.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Returns the retained source's exact UTF-8 byte length.
    pub fn source_byte_len(&self) -> u64 {
        self.source_byte_len
    }

    /// Returns the optional geometry inputs declared as required by this appearance.
    pub const fn required_semantics(&self) -> GeometrySemantics {
        self.required_semantics
    }

    /// Returns opaque or alpha-mask classification.
    pub const fn mode(&self) -> AppearanceMode {
        self.mode
    }

    /// Retains the supplied typed texture/sampler pair, replacing any previous binding.
    ///
    /// This builder performs no context or compatibility validation.
    pub fn with_texture(mut self, texture: TextureHandle, sampler: SamplerHandle) -> Self {
        self.texture_binding = Some(AppearanceTextureBinding::new(texture, sampler));
        self
    }

    /// Borrows the explicit texture/sampler pair, or returns `None` when none was supplied.
    pub const fn texture_binding(&self) -> Option<&AppearanceTextureBinding> {
        self.texture_binding.as_ref()
    }
}

fn validate_stream_length<T>(semantic: &'static str, positions: usize, stream: Option<&[T]>) -> Result<(), Geometry3DError> {
    if let Some(stream) = stream
        && stream.len() != positions
    {
        return Err(Geometry3DError::SemanticLengthMismatch {
            semantic,
            positions,
            actual: stream.len(),
        });
    }
    Ok(())
}

fn normalize_normal(vertex: usize, normal: LocalVector3) -> Result<LocalVector3, Geometry3DError> {
    let length = normal.try_length().map_err(|_| Geometry3DError::InvalidNormal { vertex })?;
    if !length.is_finite() || length <= 0.0 {
        return Err(Geometry3DError::InvalidNormal { vertex });
    }
    LocalVector3::try_new(normal.x() / length, normal.y() / length, normal.z() / length).map_err(|_| Geometry3DError::InvalidNormal { vertex })
}

fn validate_indices(indices: &GeometryIndices, vertex_count: usize) -> Result<(), Geometry3DError> {
    match indices {
        GeometryIndices::Unindexed => Ok(()),
        GeometryIndices::U16(indices) => indices
            .iter()
            .enumerate()
            .try_for_each(|(element, index)| validate_index(element, u32::from(*index), vertex_count)),
        GeometryIndices::U32(indices) => indices
            .iter()
            .enumerate()
            .try_for_each(|(element, index)| validate_index(element, *index, vertex_count)),
    }
}

fn validate_index(element: usize, index: u32, vertex_count: usize) -> Result<(), Geometry3DError> {
    let in_range = usize::try_from(index).ok().is_some_and(|index| index < vertex_count);
    if !in_range {
        return Err(Geometry3DError::IndexOutOfRange {
            element,
            index,
            vertices: vertex_count,
        });
    }
    Ok(())
}
