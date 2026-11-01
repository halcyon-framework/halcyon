//! Private R028 V2 content and sampler owner. Producers supply finished bytes;
//! preparation validates, retains and uploads them, and never generates levels.
use super::context::{
    ControlledResourceKey3D, ControlledResourceKind3D, ControlledResourceLease3D,
    DynamicStorageLease3D, PreparationUploadBudget3D, SamplerGpuLease, SamplerLease,
    TextureGpuLease, TextureGpuResidency, TextureLease,
};
use super::pbr::{PbrAlphaMode3D, PbrError3D, PbrRole3D};
use super::{Context3D, SamplerAddressMode, SamplerFilterMode, TextureFormat3D};
use std::sync::{Arc, Mutex, Once, Weak};

fn error(field: &'static str, cause: &'static str) -> PbrError3D {
    PbrError3D::Sampling { field, cause }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum SamplingFamily3D {
    V1,
    V2,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MipMin3D {
    Nearest,
    Linear,
    NearestMipNearest,
    LinearMipNearest,
    NearestMipLinear,
    LinearMipLinear,
}
impl MipMin3D {
    pub(crate) fn uses_mips(self) -> bool {
        !matches!(self, Self::Nearest | Self::Linear)
    }
    fn within(self) -> wgpu::FilterMode {
        if matches!(
            self,
            Self::Nearest | Self::NearestMipNearest | Self::NearestMipLinear
        ) {
            wgpu::FilterMode::Nearest
        } else {
            wgpu::FilterMode::Linear
        }
    }
    fn between(self) -> wgpu::FilterMode {
        if matches!(self, Self::NearestMipLinear | Self::LinearMipLinear) {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MipRole3D {
    OpaqueBase,
    MaskBase,
    Normal,
    MetallicRoughness,
    Occlusion,
    Emissive,
    NumericMrAo,
}
impl MipRole3D {
    pub(crate) fn format(self) -> TextureFormat3D {
        if matches!(self, Self::OpaqueBase | Self::MaskBase | Self::Emissive) {
            TextureFormat3D::Rgba8UnormSrgb
        } else {
            TextureFormat3D::Rgba8Unorm
        }
    }
    fn gpu_format(self) -> wgpu::TextureFormat {
        if self.format() == TextureFormat3D::Rgba8UnormSrgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        }
    }
    pub(crate) fn matches(self, r: PbrRole3D, a: PbrAlphaMode3D) -> bool {
        match r {
            PbrRole3D::Base => {
                self == if a == PbrAlphaMode3D::Opaque {
                    Self::OpaqueBase
                } else {
                    Self::MaskBase
                }
            }
            PbrRole3D::Normal => self == Self::Normal,
            PbrRole3D::MetallicRoughness => {
                matches!(self, Self::MetallicRoughness | Self::NumericMrAo)
            }
            PbrRole3D::Occlusion => matches!(self, Self::Occlusion | Self::NumericMrAo),
            PbrRole3D::Emissive => self == Self::Emissive,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageOrigin3D {
    TopLeft,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChainGenerator3D {
    RecursiveStoredAreaR028V1,
}
#[derive(Debug, Clone)]
pub(crate) struct ChainProvenance3D {
    pub(crate) image_identity: u64,
    pub(crate) content_revision: u64,
    pub(crate) producer_identity: u64,
    pub(crate) producer_revision: u64,
    pub(crate) generator_identity: u64,
    pub(crate) generator_revision: u64,
    pub(crate) generator: Option<ChainGenerator3D>,
    pub(crate) origin: Option<ImageOrigin3D>,
    pub(crate) uv_set: u32,
    pub(crate) work: u64,
    /// Producer's encoded-byte component rounding bound per stored-level step;
    /// this is not a temporal, full-chain or real-asset quality certificate.
    pub(crate) error_bound: f64,
    /// Actual original role bytes, not a validity Boolean or inferred picture.
    pub(crate) original: Arc<[u8]>,
    /// Exact immutable producer output associated with the derivation record.
    pub(crate) derived: Weak<[u8]>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MipLevel3D {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) offset: u64,
    pub(crate) bytes: u64,
}
#[derive(Debug, Clone)]
pub(crate) struct MipChainSource3D {
    pub(crate) role: MipRole3D,
    pub(crate) format: TextureFormat3D,
    pub(crate) levels: Arc<[MipLevel3D]>,
    pub(crate) texels: Arc<[u8]>,
    pub(crate) provenance: Arc<ChainProvenance3D>,
}
impl MipChainSource3D {
    pub(crate) fn complete(&self) -> bool {
        self.levels
            .last()
            .is_some_and(|l| l.width == 1 && l.height == 1)
    }
    pub(crate) fn validate(&self) -> Result<(), PbrError3D> {
        let p = &self.provenance;
        if [
            p.image_identity,
            p.content_revision,
            p.producer_identity,
            p.producer_revision,
            p.generator_identity,
            p.generator_revision,
            p.work,
        ]
        .contains(&0)
            || p.generator != Some(ChainGenerator3D::RecursiveStoredAreaR028V1)
            || p.origin != Some(ImageOrigin3D::TopLeft)
            || p.uv_set != 0
            || !p.error_bound.is_finite()
            || p.error_bound < 0.0
            || self.format != self.role.format()
        {
            return Err(error(
                "chain provenance",
                "missing/inconsistent original role/encoding/UV/generator record",
            ));
        }
        if !Weak::ptr_eq(&p.derived, &Arc::downgrade(&self.texels)) {
            return Err(error(
                "chain provenance",
                "bytes are not the exact captured producer derivation",
            ));
        }
        let first = self
            .levels
            .first()
            .ok_or(error("chain levels", "missing base level"))?;
        if first.width == 0 || first.height == 0 {
            return Err(error("chain extent", "zero extent"));
        }
        let (mut w, mut h, mut at) = (first.width, first.height, 0u64);
        for (i, l) in self.levels.iter().enumerate() {
            let bytes = u64::from(w)
                .checked_mul(u64::from(h))
                .and_then(|x| x.checked_mul(4))
                .ok_or(error("chain bytes", "extent overflow"))?;
            if l.width != w || l.height != h || l.offset != at || l.bytes != bytes {
                return Err(error(
                    "chain levels",
                    "wrong dimensions/offset/complete level bytes",
                ));
            }
            at = at
                .checked_add(bytes)
                .ok_or(error("chain bytes", "sum overflow"))?;
            if i + 1 < self.levels.len() && w == 1 && h == 1 {
                return Err(error("chain levels", "duplicate terminal level"));
            }
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
        if at != self.texels.len() as u64 || (self.levels.len() != 1 && !self.complete()) {
            return Err(error(
                "chain levels",
                "partial/missing/trailing level content",
            ));
        }
        if p.original.as_ref() != self.level_bytes(0)? {
            return Err(error(
                "chain original",
                "base bytes disagree with original role source",
            ));
        }
        if self.role == MipRole3D::Normal && self.texels.chunks_exact(4).any(|x| x[2] < 128) {
            return Err(error("normal chain", "blue below128 in supplied level"));
        }
        Ok(())
    }
    pub(crate) fn level_bytes(&self, i: usize) -> Result<&[u8], PbrError3D> {
        let l = self
            .levels
            .get(i)
            .ok_or(error("chain level", "level out of range"))?;
        let end = l
            .offset
            .checked_add(l.bytes)
            .and_then(|v| usize::try_from(v).ok())
            .ok_or(error("chain bytes", "range overflow"))?;
        self.texels
            .get(l.offset as usize..end)
            .ok_or(error("chain bytes", "level outside source bytes"))
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MipChainHandle3D(pub(super) ControlledResourceKey3D);
struct ChainData3D {
    source: Arc<MipChainSource3D>,
    gpu: Mutex<Weak<MipGpu3D>>,
}
#[derive(Clone)]
pub(crate) struct MipChainLease3D {
    pub(crate) source: Arc<MipChainSource3D>,
    handle: MipChainHandle3D,
    data: Arc<ChainData3D>,
    _ownership: ControlledResourceLease3D,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MipSamplerSource3D {
    pub(crate) identity: u64,
    pub(crate) revision: u64,
    pub(crate) image_identity: u64,
    pub(crate) image_revision: u64,
    pub(crate) u: SamplerAddressMode,
    pub(crate) v: SamplerAddressMode,
    pub(crate) mag: SamplerFilterMode,
    pub(crate) min: MipMin3D,
    pub(crate) extent: [u32; 2],
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MipSamplerHandle3D(pub(super) ControlledResourceKey3D);
struct SamplerData3D {
    source: MipSamplerSource3D,
    gpu: Mutex<Weak<MipSamplerGpu3D>>,
}
#[derive(Clone)]
pub(crate) struct MipSamplerLease3D {
    pub(crate) source: MipSamplerSource3D,
    handle: MipSamplerHandle3D,
    data: Arc<SamplerData3D>,
    _ownership: ControlledResourceLease3D,
}
pub(super) struct MipGpu3D {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    source: MipChainLease3D,
    uploaded: Once,
    _texture_charge: TextureGpuResidency,
    _metadata: DynamicStorageLease3D,
    // Conservatively retain the complete aligned upload capacity with this
    // actual generation through its Queue-safe last-use custody.
    _upload_capacity: DynamicStorageLease3D,
}
pub(super) struct MipSamplerGpu3D {
    sampler: wgpu::Sampler,
    _source: MipSamplerLease3D,
    _metadata: DynamicStorageLease3D,
}
pub(super) struct MipUpload3D {
    pub(super) gpu: Arc<MipGpu3D>,
}
impl MipUpload3D {
    pub(super) fn commit(self, queue: &wgpu::Queue) {
        self.gpu.uploaded.call_once(|| {
            let source = &self.gpu.source.source;
            for (i, l) in source.levels.iter().enumerate() {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.gpu.texture,
                        mip_level: i as u32,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    source.level_bytes(i).expect("qualified full chain"),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(l.width * 4),
                        rows_per_image: Some(l.height),
                    },
                    wgpu::Extent3d {
                        width: l.width,
                        height: l.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        });
    }
}
impl Context3D {
    pub(crate) fn register_mip_chain(
        &self,
        source: MipChainSource3D,
        previous: Option<&MipChainHandle3D>,
    ) -> Result<MipChainHandle3D, PbrError3D> {
        source.validate()?;
        let l = source.levels[0];
        if l.width > self.limits().hard.max_texture_dimension_2d
            || l.height > self.limits().hard.max_texture_dimension_2d
        {
            return Err(error(
                "chain Device extent",
                "exceeds actual Device dimensions",
            ));
        }
        super::pbr::budget(
            self,
            super::PolicyBudget3D::TextureDimension2D,
            u64::from(l.width.max(l.height)),
            u64::from(self.limits().policy.max_texture_dimension_2d),
        )?;
        super::pbr::budget(
            self,
            super::PolicyBudget3D::TextureBytes,
            source.texels.len() as u64,
            self.limits().policy.max_texture_bytes,
        )?;
        if let Some(old) = previous {
            let old = self.lease_mip_chain(old)?;
            if old.source.provenance.image_identity != source.provenance.image_identity
                || source.provenance.content_revision <= old.source.provenance.content_revision
                || source.role != old.source.role
            {
                return Err(error(
                    "chain successor",
                    "original image/role must persist and content revision advance",
                ));
            }
        }
        let bytes = (source.texels.len() as u64)
            .checked_add(source.provenance.original.len() as u64)
            .and_then(|b| {
                b.checked_add(
                    (source.levels.len() as u64) * std::mem::size_of::<MipLevel3D>() as u64,
                )
            })
            .and_then(|b| {
                b.checked_add(
                    (std::mem::size_of::<ChainData3D>()
                        + std::mem::size_of::<ChainProvenance3D>()
                        + std::mem::size_of::<MipChainSource3D>()
                        + std::mem::size_of::<MipGpu3D>()) as u64,
                )
            })
            .ok_or(error("chain bytes", "CPU descriptor overflow"))?;
        Ok(MipChainHandle3D(self.register_controlled_source(
            ControlledResourceKind3D::MaterialMipChain,
            Arc::new(ChainData3D {
                source: Arc::new(source),
                gpu: Mutex::new(Weak::new()),
            }),
            bytes,
            previous.map(|p| &p.0),
        )?))
    }
    pub(crate) fn lease_mip_chain(
        &self,
        h: &MipChainHandle3D,
    ) -> Result<MipChainLease3D, PbrError3D> {
        let ownership =
            self.lease_controlled_source(&h.0, ControlledResourceKind3D::MaterialMipChain)?;
        let data = ownership.source::<ChainData3D>()?;
        Ok(MipChainLease3D {
            source: data.source.clone(),
            handle: h.clone(),
            data,
            _ownership: ownership,
        })
    }
    pub(crate) fn retire_mip_chain(&self, h: &MipChainHandle3D) -> Result<(), PbrError3D> {
        self.retire_controlled_source(&h.0, ControlledResourceKind3D::MaterialMipChain)?;
        Ok(())
    }
    pub(crate) fn register_mip_sampler(
        &self,
        source: MipSamplerSource3D,
        previous: Option<&MipSamplerHandle3D>,
    ) -> Result<MipSamplerHandle3D, PbrError3D> {
        if [
            source.identity,
            source.revision,
            source.image_identity,
            source.image_revision,
        ]
        .contains(&0)
            || source.extent.contains(&0)
        {
            return Err(error(
                "sampler provenance",
                "missing authored policy/image generation",
            ));
        }
        if let Some(old) = previous {
            let old = self.lease_mip_sampler(old)?;
            if source.identity != old.source.identity || source.revision <= old.source.revision {
                return Err(error(
                    "sampler successor",
                    "identity must persist and revision advance",
                ));
            }
        }
        Ok(MipSamplerHandle3D(self.register_controlled_source(
            ControlledResourceKind3D::MaterialMipSampler,
            Arc::new(SamplerData3D {
                source,
                gpu: Mutex::new(Weak::new()),
            }),
            std::mem::size_of::<SamplerData3D>() as u64,
            previous.map(|p| &p.0),
        )?))
    }
    pub(crate) fn lease_mip_sampler(
        &self,
        h: &MipSamplerHandle3D,
    ) -> Result<MipSamplerLease3D, PbrError3D> {
        let ownership =
            self.lease_controlled_source(&h.0, ControlledResourceKind3D::MaterialMipSampler)?;
        let data = ownership.source::<SamplerData3D>()?;
        Ok(MipSamplerLease3D {
            source: data.source,
            handle: h.clone(),
            data,
            _ownership: ownership,
        })
    }
    pub(crate) fn retire_mip_sampler(&self, h: &MipSamplerHandle3D) -> Result<(), PbrError3D> {
        self.retire_controlled_source(&h.0, ControlledResourceKind3D::MaterialMipSampler)?;
        Ok(())
    }
    pub(super) fn prepare_mip_chain(
        &self,
        source: &MipChainLease3D,
        upload: &mut PreparationUploadBudget3D,
    ) -> Result<(Arc<MipGpu3D>, Option<MipUpload3D>), PbrError3D> {
        if !source._ownership.belongs_to(self) {
            return Err(super::Context3DError::ContextMismatch.into());
        }
        let mut cache = source
            .data
            .gpu
            .lock()
            .map_err(|_| PbrError3D::Lock("mip GPU generation"))?;
        let bytes = source.source.texels.len() as u64;
        let padded = source
            .source
            .levels
            .iter()
            .try_fold(0u64, |sum, l| {
                u64::from(l.width)
                    .checked_mul(4)
                    .and_then(|n| n.checked_add(255))
                    .map(|n| n / 256 * 256)
                    .and_then(|n| n.checked_mul(u64::from(l.height)))
                    .and_then(|n| sum.checked_add(n))
            })
            .ok_or(error("mip upload", "aligned source extent overflow"))?;
        let pending = |gpu: Arc<MipGpu3D>,
                       upload: &mut PreparationUploadBudget3D|
         -> Result<Option<MipUpload3D>, PbrError3D> {
            if gpu.uploaded.is_completed() {
                return Ok(None);
            }
            upload.consume(padded)?;
            Ok(Some(MipUpload3D { gpu }))
        };
        if let Some(gpu) = cache.upgrade() {
            let upload = pending(gpu.clone(), upload)?;
            return Ok((gpu, upload));
        }
        let gpu = self.gpu_resources()?;
        let base = source.source.levels[0];
        let format = source.source.role.gpu_format();
        let features = format.guaranteed_format_features(gpu.device.features());
        if !features
            .allowed_usages
            .contains(wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)
            || !features
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::FILTERABLE)
        {
            return Err(error(
                "mip Device format",
                "exact filterable material format unsupported",
            ));
        }
        let charge = self.reserve_shadow_texture_bytes(bytes)?;
        let metadata =
            self.reserve_dynamic_storage(0, 0, 0, std::mem::size_of::<MipGpu3D>() as u64)?;
        let upload_capacity = self.reserve_dynamic_storage(0, 0, 0, padded)?;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("R028 complete immutable role mip chain"),
            size: wgpu::Extent3d {
                width: base.width,
                height: base.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: source.source.levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        #[cfg(test)]
        super::audit::record_gpu_texture();
        let resident = Arc::new(MipGpu3D {
            texture,
            view,
            source: source.clone(),
            uploaded: Once::new(),
            _texture_charge: charge,
            _metadata: metadata,
            _upload_capacity: upload_capacity,
        });
        let upload = pending(resident.clone(), upload)?;
        *cache = Arc::downgrade(&resident);
        Ok((resident, upload))
    }
    pub(super) fn prepare_mip_sampler(
        &self,
        source: &MipSamplerLease3D,
        chain: &MipChainLease3D,
    ) -> Result<Arc<MipSamplerGpu3D>, PbrError3D> {
        if !source._ownership.belongs_to(self) || !chain._ownership.belongs_to(self) {
            return Err(super::Context3DError::ContextMismatch.into());
        }
        validate_pair(chain, source)?;
        // maxLOD depends on the chain's finite complete extent. The sampler
        // source is image-generation-bound, so all uses have that same extent.
        let mut cache = source
            .data
            .gpu
            .lock()
            .map_err(|_| PbrError3D::Lock("V2 sampler generation"))?;
        if let Some(gpu) = cache.upgrade() {
            return Ok(gpu);
        }
        let s = source.source;
        let address = |x| match x {
            SamplerAddressMode::ClampToEdge => wgpu::AddressMode::ClampToEdge,
            SamplerAddressMode::Repeat => wgpu::AddressMode::Repeat,
            SamplerAddressMode::MirrorRepeat => wgpu::AddressMode::MirrorRepeat,
        };
        let mag = if s.mag == SamplerFilterMode::Nearest {
            wgpu::FilterMode::Nearest
        } else {
            wgpu::FilterMode::Linear
        };
        let gpu = self.gpu_resources()?;
        let metadata =
            self.reserve_dynamic_storage(0, 0, 0, std::mem::size_of::<MipSamplerGpu3D>() as u64)?;
        let sampler = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("R028 independently authored MAG/MIN/U/V"),
            address_mode_u: address(s.u),
            address_mode_v: address(s.v),
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: mag,
            min_filter: s.min.within(),
            mipmap_filter: s.min.between(),
            lod_min_clamp: 0.0,
            lod_max_clamp: if s.min.uses_mips() {
                (chain.source.levels.len() - 1) as f32
            } else {
                // Native LOD clamping precedes min/MAG selection: max=0
                // incorrectly forces MAG even for a minifying footprint.
                // With NEAREST mip selection, every LOD in [0,1/4] selects
                // exactly authored level0; positive LOD still selects MIN.
                // This is the native GL_NEAREST/GL_LINEAR mapping, not an
                // authored bias, changed footprint, mip fallback or epsilon.
                // https://github.khronos.org/Vulkan-Site/spec/latest/chapters/samplers.html
                0.25
            },
            anisotropy_clamp: 1,
            compare: None,
            ..Default::default()
        });
        let resident = Arc::new(MipSamplerGpu3D {
            sampler,
            _source: source.clone(),
            _metadata: metadata,
        });
        *cache = Arc::downgrade(&resident);
        Ok(resident)
    }
}
pub(crate) fn validate_pair(t: &MipChainLease3D, s: &MipSamplerLease3D) -> Result<(), PbrError3D> {
    if t.source.provenance.image_identity != s.source.image_identity
        || t.source.provenance.content_revision != s.source.image_revision
    {
        return Err(error(
            "role source/sampler",
            "authored image/content generation mismatch",
        ));
    }
    if s.source.extent != [t.source.levels[0].width, t.source.levels[0].height] {
        return Err(error(
            "role source/sampler",
            "authored original extent mismatch",
        ));
    }
    if s.source.min.uses_mips() && !t.source.complete() {
        return Err(error("role sampler chain", "mip MIN requires every level"));
    }
    Ok(())
}

/// Closed material-resource sum: V1 handles never become V2 chain handles.
#[derive(Clone)]
pub(crate) enum MaterialTextureLease3D {
    V1(TextureLease),
    V2(MipChainLease3D),
}
#[derive(Clone)]
pub(crate) enum MaterialSamplerLease3D {
    V1(SamplerLease),
    V2(MipSamplerLease3D),
}
pub(crate) enum MaterialTextureDescriptor3D<'a> {
    V1(&'a super::Texture3D),
    V2(&'a MipChainSource3D),
}
impl MaterialTextureDescriptor3D<'_> {
    pub(crate) fn texels(&self) -> &[u8] {
        match self {
            Self::V1(t) => t.texels(),
            Self::V2(t) => &t.texels,
        }
    }
    pub(crate) fn format(&self) -> TextureFormat3D {
        match self {
            Self::V1(t) => t.format(),
            Self::V2(t) => t.format,
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct MaterialResourceKey3D(u32, u64);
impl MaterialResourceKey3D {
    pub(crate) fn slot(self) -> u32 {
        self.0
    }
    pub(crate) fn generation(self) -> u64 {
        self.1
    }
}
impl MaterialTextureLease3D {
    pub(crate) fn descriptor(&self) -> MaterialTextureDescriptor3D<'_> {
        match self {
            Self::V1(t) => MaterialTextureDescriptor3D::V1(t.descriptor()),
            Self::V2(t) => MaterialTextureDescriptor3D::V2(&t.source),
        }
    }
    pub(crate) fn handle(&self) -> MaterialResourceKey3D {
        match self {
            Self::V1(t) => MaterialResourceKey3D(t.handle().slot(), t.handle().generation()),
            Self::V2(t) => {
                let (s, g) = t.handle.0.slot_generation();
                MaterialResourceKey3D(s, g)
            }
        }
    }
}
impl MaterialSamplerLease3D {
    pub(crate) fn handle(&self) -> MaterialResourceKey3D {
        match self {
            Self::V1(t) => MaterialResourceKey3D(t.handle().slot(), t.handle().generation()),
            Self::V2(t) => {
                let (s, g) = t.handle.0.slot_generation();
                MaterialResourceKey3D(s, g)
            }
        }
    }
}
pub(super) enum MaterialTextureGpu3D {
    V1(TextureGpuLease),
    V2(Arc<MipGpu3D>),
}
pub(super) enum MaterialSamplerGpu3D {
    V1(SamplerGpuLease),
    V2(Arc<MipSamplerGpu3D>),
}
impl MaterialTextureGpu3D {
    pub(super) fn view(&self) -> &wgpu::TextureView {
        match self {
            Self::V1(t) => t.view(),
            Self::V2(t) => &t.view,
        }
    }
    pub(super) fn retained_clone(&self) -> Self {
        match self {
            Self::V1(t) => Self::V1(t.retained_clone()),
            Self::V2(t) => Self::V2(t.clone()),
        }
    }
}
impl MaterialSamplerGpu3D {
    pub(super) fn sampler(&self) -> &wgpu::Sampler {
        match self {
            Self::V1(t) => t.sampler(),
            Self::V2(t) => &t.sampler,
        }
    }
    pub(super) fn retained_clone(&self) -> Self {
        match self {
            Self::V1(t) => Self::V1(t.retained_clone()),
            Self::V2(t) => Self::V2(t.clone()),
        }
    }
}

/// Only sampling changes. The original Surface factors, Mask, local-first
/// frame, exact BRDF, interfaces and bindings remain in the fixed V1 program.
pub(crate) fn shader_source() -> String {
    let source = super::pbr::PBR_WGSL;
    let begin = source
        .find("fn surface(i:FragmentIn)->Surface {")
        .expect("fixed surface seam");
    let end = source[begin..].find("fn reflected_brdf(").unwrap() + begin;
    format!("{}{}{}", &source[..begin], SURFACE_V2, &source[end..])
}

// Outward intervals are used only for admission, never to supply UVs or
// derivatives to a shader. There is no numerical repair on the rendering path.
#[derive(Clone, Copy)]
struct Interval {
    lo: f64,
    hi: f64,
}
impl Interval {
    fn point(x: f64) -> Self {
        Self { lo: x, hi: x }
    }
    fn add(self, b: Self) -> Self {
        Self {
            lo: (self.lo + b.lo).next_down(),
            hi: (self.hi + b.hi).next_up(),
        }
    }
    fn neg(self) -> Self {
        Self {
            lo: -self.hi,
            hi: -self.lo,
        }
    }
    fn sub(self, b: Self) -> Self {
        self.add(b.neg())
    }
    fn mul(self, b: Self) -> Self {
        let p = [
            self.lo * b.lo,
            self.lo * b.hi,
            self.hi * b.lo,
            self.hi * b.hi,
        ];
        Self {
            lo: p.into_iter().fold(f64::INFINITY, f64::min).next_down(),
            hi: p.into_iter().fold(f64::NEG_INFINITY, f64::max).next_up(),
        }
    }
    fn div(self, b: Self) -> Option<Self> {
        if b.lo <= 0.0 && b.hi >= 0.0 {
            return None;
        }
        Some(self.mul(Self {
            lo: (1.0 / b.hi).next_down(),
            hi: (1.0 / b.lo).next_up(),
        }))
    }
    fn abs(self) -> f64 {
        self.lo.abs().max(self.hi.abs()).next_up()
    }
    fn finite(self) -> bool {
        self.lo.is_finite() && self.hi.is_finite()
    }
    fn expand(self, e: f64) -> Self {
        Self {
            lo: (self.lo - e).next_down(),
            hi: (self.hi + e).next_up(),
        }
    }
}
fn determinant(m: [[Interval; 3]; 3]) -> Interval {
    m[0][0]
        .mul(m[1][1].mul(m[2][2]).sub(m[1][2].mul(m[2][1])))
        .sub(m[0][1].mul(m[1][0].mul(m[2][2]).sub(m[1][2].mul(m[2][0]))))
        .add(m[0][2].mul(m[1][0].mul(m[2][1]).sub(m[1][1].mul(m[2][0]))))
}
fn plane(m: [[Interval; 3]; 3], v: [f32; 3]) -> Option<[Interval; 3]> {
    let d = determinant(m);
    let mut p = [Interval::point(0.0); 3];
    for j in 0..3 {
        let mut replaced = m;
        for i in 0..3 {
            replaced[i][j] = Interval::point(f64::from(v[i]));
        }
        p[j] = determinant(replaced).div(d)?;
        if !p[j].finite() {
            return None;
        }
    }
    Some(p)
}
fn packed_dot(row: [f32; 4], x: [Interval; 4]) -> Option<Interval> {
    let possible_flush = |a: Interval| {
        let normal = f64::from(f32::MIN_POSITIVE);
        if a.lo < normal && a.hi > -normal {
            Interval {
                lo: a.lo.min(0.0),
                hi: a.hi.max(0.0),
            }
        } else {
            a
        }
    };
    let mut value = Interval::point(0.0);
    let mut magnitude = Interval::point(0.0);
    for j in 0..4 {
        let term = possible_flush(Interval::point(f64::from(row[j]))).mul(possible_flush(x[j]));
        value = value.add(term);
        magnitude = magnitude.add(Interval::point(term.abs()));
    }
    // Seven rounded operations enclose both fused and separate four-term dots.
    // The absolute term also encloses implementations that flush subnormals.
    let u = 2.0_f64.powi(-24);
    let gamma7 = ((7.0 * u) / (1.0 - 7.0 * u)).next_up();
    let roundoff = Interval::point(gamma7)
        .mul(magnitude)
        .add(Interval::point(7.0 * f64::from(f32::MIN_POSITIVE)))
        .hi;
    let result = value.expand(roundoff);
    (result.finite() && result.abs() <= f64::from(f32::MAX)).then_some(result)
}

/// Certify that covered-center and helper-lane UV interpolation, its finite
/// differences, and the largest selected role's texel footprint are representable.
/// The same packed matrices are subsequently submitted. Clipping/raster precision
/// and actual sampling remain pinned Device proof obligations, not host claims.
pub(super) fn qualify_uv_domain(
    geometry: &super::geometry::PbrGeometrySource3D,
    object: [[f32; 4]; 4],
    projection: [[f32; 4]; 4],
    extent: (u32, u32),
    role_extent: [u32; 2],
) -> Result<(), PbrError3D> {
    let invalid = || {
        error(
            "UV/gradient numeric domain",
            "finite covered/helper interpolation and texel footprint not certified",
        )
    };
    if extent.0 == 0 || extent.1 == 0 {
        return Err(invalid());
    }
    let dot = |m: [[f32; 4]; 4], x: [Interval; 4]| -> Option<[Interval; 4]> {
        let mut out = [Interval::point(0.0); 4];
        for i in 0..4 {
            out[i] = packed_dot(std::array::from_fn(|j| m[j][i]), x)?;
        }
        Some(out)
    };
    for triangle in 0..geometry.element_count() / 3 {
        let mut clip = [[Interval::point(0.0); 4]; 3];
        let mut uv = [[0.0f32; 2]; 3];
        for i in 0..3 {
            let e = 3 * triangle + i;
            let index = match &geometry.indices {
                super::GeometryIndices::Unindexed => e,
                super::GeometryIndices::U16(v) => usize::from(v[e]),
                super::GeometryIndices::U32(v) => usize::try_from(v[e]).map_err(|_| invalid())?,
            };
            let vertex = &geometry.vertices[index];
            let p = [
                vertex.position.x(),
                vertex.position.y(),
                vertex.position.z(),
                1.0,
            ];
            let relative =
                dot(object, p.map(|v| Interval::point(f64::from(v)))).ok_or_else(invalid)?;
            clip[i] = dot(projection, relative).ok_or_else(invalid)?;
            let source_uv = vertex.uv0.ok_or_else(invalid)?;
            uv[i] = [source_uv.u(), source_uv.v()];
        }
        // Only a complete, certain homogeneous half-space exclusion can skip a
        // primitive. A clipped/partial primitive still receives the full proof.
        let outside = (0..7).any(|plane| {
            clip.iter().all(|p| match plane {
                0 => p[0].sub(p[3]).lo > 0.0,
                1 => p[0].neg().sub(p[3]).lo > 0.0,
                2 => p[1].sub(p[3]).lo > 0.0,
                3 => p[1].neg().sub(p[3]).lo > 0.0,
                4 => p[2].hi < 0.0,
                5 => p[2].sub(p[3]).lo > 0.0,
                _ => p[3].hi <= 0.0,
            })
        });
        if outside {
            continue;
        }
        let m = clip.map(|p| [p[0], p[1], p[3]]);
        let q = plane(m, [1.0; 3]).ok_or_else(invalid)?;
        let max_w = clip.iter().map(|p| p[3].hi).fold(0.0, f64::max).next_up();
        if max_w <= 0.0 {
            return Err(invalid());
        }
        // Every lane in a derivative quad is less than two physical pixels from
        // a covered sample. UV stays center-interpolated, including at silhouettes.
        let delta = [extent.0, extent.1].map(|n| {
            Interval::point(4.0)
                .div(Interval::point(f64::from(n)))
                .expect("positive extent")
                .hi
        });
        let q_step = Interval::point(q[0].abs())
            .mul(Interval::point(delta[0]))
            .add(Interval::point(q[1].abs()).mul(Interval::point(delta[1])))
            .hi;
        let q_sum = Interval::point(q[0].abs())
            .mul(Interval::point(1.0).add(Interval::point(delta[0])))
            .add(
                Interval::point(q[1].abs())
                    .mul(Interval::point(1.0).add(Interval::point(delta[1]))),
            )
            .add(Interval::point(q[2].abs()))
            .hi;
        let u = 2.0_f64.powi(-24);
        let gamma7 = ((7.0 * u) / (1.0 - 7.0 * u)).next_up();
        let q_min = Interval::point(1.0)
            .div(Interval::point(max_w))
            .ok_or_else(invalid)?
            .sub(Interval::point(q_step))
            .sub(Interval::point(gamma7).mul(Interval::point(q_sum)))
            .sub(Interval::point(7.0 * f64::from(f32::MIN_POSITIVE)))
            .lo;
        if !q_min.is_finite() || q_min <= 0.0 {
            return Err(invalid());
        }
        let mut footprint = [0.0; 2];
        let rounding_factor = Interval::point(1.0)
            .div(Interval::point(1.0 - u))
            .expect("positive unit-roundoff complement");
        let rounded_upper = |value: Interval| {
            // Also enclose the final f32 divide/difference/product and possible
            // flush, rather than checking only their ideal f64 magnitudes.
            value
                .mul(rounding_factor)
                .add(Interval::point(f64::from(f32::MIN_POSITIVE)))
        };
        for axis in 0..2 {
            let p = plane(m, uv.map(|v| v[axis])).ok_or_else(invalid)?;
            let max_uv = uv
                .iter()
                .map(|v| f64::from(v[axis]).abs())
                .fold(0.0, f64::max)
                .next_up();
            let numerator_step = Interval::point(p[0].abs())
                .add(Interval::point(max_uv).mul(Interval::point(q[0].abs())))
                .mul(Interval::point(delta[0]))
                .add(
                    Interval::point(p[1].abs())
                        .add(Interval::point(max_uv).mul(Interval::point(q[1].abs())))
                        .mul(Interval::point(delta[1])),
                )
                .hi;
            let numerator_round = Interval::point(p[0].abs())
                .mul(Interval::point(1.0).add(Interval::point(delta[0])))
                .add(
                    Interval::point(p[1].abs())
                        .mul(Interval::point(1.0).add(Interval::point(delta[1]))),
                )
                .add(Interval::point(p[2].abs()))
                .mul(Interval::point(gamma7))
                .add(Interval::point(7.0 * f64::from(f32::MIN_POSITIVE)));
            let uv_bound = Interval::point(max_uv)
                .add(
                    Interval::point(numerator_step)
                        .add(numerator_round)
                        .add(
                            Interval::point(max_uv)
                                .mul(Interval::point(gamma7))
                                .mul(Interval::point(q_sum)),
                        )
                        .div(Interval::point(q_min))
                        .ok_or_else(invalid)?,
                )
                .hi;
            let stored_uv = rounded_upper(Interval::point(uv_bound));
            let difference = rounded_upper(Interval::point(2.0).mul(stored_uv));
            footprint[axis] =
                rounded_upper(difference.mul(Interval::point(f64::from(role_extent[axis])))).hi;
            if !stored_uv.finite() || stored_uv.hi >= f64::from(f32::MAX) {
                return Err(invalid());
            }
        }
        let squared = rounded_upper(
            rounded_upper(Interval::point(footprint[0]).mul(Interval::point(footprint[0]))).add(
                rounded_upper(Interval::point(footprint[1]).mul(Interval::point(footprint[1]))),
            ),
        )
        .hi;
        if !squared.is_finite() || squared >= f64::from(f32::MAX) {
            return Err(invalid());
        }
    }
    Ok(())
}
const SURFACE_V2: &str = r#"
struct SampledSurface {value:Surface,dx:vec2<f32>,dy:vec2<f32>}
fn sample_surface(i:FragmentIn)->SampledSurface {
 let uv_dx=dpdx(i.uv0); let uv_dy=dpdy(i.uv0);
 var b=vec4(1.0);if present(0u){b=textureSampleGrad(base_tex,base_sampler,i.uv0,uv_dx,uv_dy);}
 var q=vec3(0.0,0.0,1.0);if present(1u){q=2.0*textureSampleGrad(normal_tex,normal_sampler,i.uv0,uv_dx,uv_dy).rgb-vec3(1.0);}
 var mr=vec2(1.0);if present(2u){mr=textureSampleGrad(mr_tex,mr_sampler,i.uv0,uv_dx,uv_dy).gb;}
 var a=1.0;if present(3u){a=textureSampleGrad(ao_tex,ao_sampler,i.uv0,uv_dx,uv_dy).r;}
 var e=vec3(1.0);if present(4u){e=textureSampleGrad(emissive_tex,emissive_sampler,i.uv0,uv_dx,uv_dy).rgb;}
 return SampledSurface(Surface(b.rgb*material.base_rgba.rgb*i.color.rgb,b.a*material.base_rgba.a*i.color.a,
  mr.y*material.mr_ao_cutoff.x,mr.x*material.mr_ao_cutoff.y,1.0+material.mr_ao_cutoff.z*(a-1.0),e*material.emissive_normal.xyz,q),uv_dx,uv_dy);
}
fn surface(i:FragmentIn)->Surface {return sample_surface(i).value;}
"#;

/// Fixed test-only source-stage sampling observation. It uses actual admitted
/// chain uploads and the authored sampler. Production gradient evidence instead
/// comes from the geometry-driven `sample_surface` fragment, never this probe.
#[cfg(test)]
pub(crate) fn sample_probe_for_test(
    context: &Context3D,
    chain: &MipChainLease3D,
    sampler: &MipSamplerLease3D,
    queries: &[[[f32; 4]; 2]],
) -> Result<Vec<[f32; 4]>, PbrError3D> {
    const SHADER: &str = r#"
    struct Query {uv_lod_mode:vec4<f32>,gradients:vec4<f32>}
    @group(0) @binding(0) var image:texture_2d<f32>;
    @group(0) @binding(1) var authored:sampler;
    @group(0) @binding(2) var<storage,read> queries:array<Query>;
    @group(0) @binding(3) var<storage,read_write> output:array<vec4<f32>>;
    @compute @workgroup_size(1) fn observe(@builtin(global_invocation_id) id:vec3<u32>) {
      let q=queries[id.x];
      if q.uv_lod_mode.w==0.0 {
        output[id.x]=textureSampleLevel(image,authored,q.uv_lod_mode.xy,q.uv_lod_mode.z);
      } else {
        output[id.x]=textureSampleGrad(image,authored,q.uv_lod_mode.xy,q.gradients.xy,q.gradients.zw);
      }
    }
    "#;
    let gpu = context.gpu_resources()?;
    let n = queries.len() as u64;
    let input_bytes = bytemuck::cast_slice(queries);
    let out_size = n
        .checked_mul(16)
        .ok_or(error("sampling probe", "size overflow"))?;
    if n == 0
        || n > u64::from(gpu.device.limits().max_compute_workgroups_per_dimension)
        || input_bytes.len() as u64 > u64::from(gpu.device.limits().max_storage_buffer_binding_size)
        || out_size > u64::from(gpu.device.limits().max_storage_buffer_binding_size)
        || !queries.iter().flatten().flatten().all(|x| x.is_finite())
    {
        return Err(error(
            "sampling probe",
            "unqualified bounded numeric operands",
        ));
    }
    let storage = context.reserve_dynamic_storage(
        input_bytes.len() as u64 + 2 * out_size,
        0,
        1,
        input_bytes.len() as u64 + out_size,
    )?;
    let mut upload = context.begin_preparation_upload_budget();
    upload.consume(input_bytes.len() as u64)?;
    let (texture, pending) = context.prepare_mip_chain(chain, &mut upload)?;
    let sampler = context.prepare_mip_sampler(sampler, chain)?;
    let reservation = context.reserve_controlled_shader_module()?;
    let parsed = naga::front::wgsl::parse_str(SHADER)
        .map_err(|e| PbrError3D::Shader(e.emit_to_string(SHADER)))?;
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::empty(),
    )
    .validate(&parsed)
    .map_err(|e| PbrError3D::Shader(e.to_string()))?;
    let mut pipeline_charge = context
        .raster_gpu()?
        .reserve_controlled_pipeline(context.limits().policy.max_pipeline_variants)?;
    gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("R028 fixed test-only explicit-level/gradient source observer"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("R028 actual authored sampler source-stage observation"),
            layout: None,
            module: &module,
            entry_point: Some("observe"),
            compilation_options: Default::default(),
            cache: None,
        });
    let buffer = |label, size, usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let input = buffer(
        "R028 qualified sampling operands",
        input_bytes.len() as u64,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    );
    let output = buffer(
        "R028 actual source-stage samples",
        out_size,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    );
    let readback = buffer(
        "R028 numeric source-stage readback",
        out_size,
        wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
    );
    let binding = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("R028 held actual chain/sampler generations"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&texture.view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: output.as_entire_binding(),
            },
        ],
    });
    if let Some(e) = pollster::block_on(gpu.device.pop_error_scope()) {
        return Err(PbrError3D::Shader(e.to_string()));
    }
    let module_charge = reservation.commit_one();
    pipeline_charge.commit();
    if let Some(pending) = pending {
        pending.commit(&gpu.queue);
    }
    gpu.queue.write_buffer(&input, 0, input_bytes);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &binding, &[]);
        pass.dispatch_workgroups(n as u32, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, out_size);
    gpu.queue.submit([encoder.finish()]);
    let (send, receive) = std::sync::mpsc::channel();
    readback
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |v| send.send(v).unwrap());
    gpu.device
        .poll(wgpu::PollType::Wait)
        .map_err(|e| PbrError3D::Shader(e.to_string()))?;
    receive
        .recv()
        .map_err(|e| PbrError3D::Shader(e.to_string()))?
        .map_err(|e| PbrError3D::Shader(e.to_string()))?;
    let data = readback.slice(..).get_mapped_range();
    let result = data
        .chunks_exact(16)
        .map(bytemuck::pod_read_unaligned)
        .collect();
    drop(data);
    readback.unmap();
    // Retire the actual objects before releasing their shared reservations.
    // Completion has been observed above, so none of these handles is in flight.
    drop(binding);
    drop(pipeline);
    drop(module);
    drop(input);
    drop(output);
    drop(readback);
    drop(texture);
    drop(sampler);
    drop((storage, module_charge, pipeline_charge));
    Ok(result)
}
