use super::{
    CANONICAL_VERTEX_STRIDE, DEFAULT_LINEAR_VERTEX_COLOR, Geometry3DError, GeometryIndices,
    GeometrySourceDescriptor,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CanonicalIndexFormat {
    Unindexed,
    Uint16,
    Uint32,
}

pub(crate) struct CanonicalGeometryBytes {
    vertex_bytes: Vec<u8>,
    index_bytes: Vec<u8>,
    vertex_count: u32,
    index_count: u32,
    index_format: CanonicalIndexFormat,
    index_buffer_size: u64,
}

impl CanonicalGeometryBytes {
    pub(crate) fn pack(descriptor: &GeometrySourceDescriptor) -> Result<Self, Geometry3DError> {
        let vertex_capacity = usize::try_from(descriptor.canonical_vertex_bytes())
            .map_err(|_| Geometry3DError::SizeOverflow)?;
        let mut vertex_bytes = Vec::new();
        vertex_bytes
            .try_reserve_exact(vertex_capacity)
            .map_err(|_| Geometry3DError::SizeOverflow)?;

        let normals = descriptor.normals();
        let uvs = descriptor.uvs();
        let colors = descriptor.colors();
        for (vertex, position) in descriptor.positions().iter().copied().enumerate() {
            push_f32(&mut vertex_bytes, position.x());
            push_f32(&mut vertex_bytes, position.y());
            push_f32(&mut vertex_bytes, position.z());

            if let Some(normal) = normals
                .map(|normals| {
                    normals
                        .get(vertex)
                        .copied()
                        .ok_or(Geometry3DError::SizeOverflow)
                })
                .transpose()?
            {
                push_f32(&mut vertex_bytes, normal.x());
                push_f32(&mut vertex_bytes, normal.y());
                push_f32(&mut vertex_bytes, normal.z());
            } else {
                push_f32(&mut vertex_bytes, 0.0);
                push_f32(&mut vertex_bytes, 0.0);
                push_f32(&mut vertex_bytes, 1.0);
            }

            if let Some(uv) = uvs
                .map(|uvs| {
                    uvs.get(vertex)
                        .copied()
                        .ok_or(Geometry3DError::SizeOverflow)
                })
                .transpose()?
            {
                push_f32(&mut vertex_bytes, uv.u());
                push_f32(&mut vertex_bytes, uv.v());
            } else {
                push_f32(&mut vertex_bytes, 0.0);
                push_f32(&mut vertex_bytes, 0.0);
            }

            let color = colors
                .map(|colors| {
                    colors
                        .get(vertex)
                        .copied()
                        .ok_or(Geometry3DError::SizeOverflow)
                })
                .transpose()?
                .unwrap_or(DEFAULT_LINEAR_VERTEX_COLOR);
            vertex_bytes.extend_from_slice(&color.to_array());
        }

        let actual_vertex_bytes =
            u64::try_from(vertex_bytes.len()).map_err(|_| Geometry3DError::SizeOverflow)?;
        if actual_vertex_bytes != descriptor.canonical_vertex_bytes()
            || actual_vertex_bytes
                != descriptor
                    .vertex_count()
                    .checked_mul(CANONICAL_VERTEX_STRIDE)
                    .ok_or(Geometry3DError::SizeOverflow)?
        {
            return Err(Geometry3DError::SizeOverflow);
        }

        let index_capacity = usize::try_from(descriptor.canonical_index_bytes())
            .map_err(|_| Geometry3DError::SizeOverflow)?;
        let mut index_bytes = Vec::new();
        index_bytes
            .try_reserve_exact(index_capacity)
            .map_err(|_| Geometry3DError::SizeOverflow)?;
        let index_format = match descriptor.indices() {
            GeometryIndices::Unindexed => CanonicalIndexFormat::Unindexed,
            GeometryIndices::U16(indices) => {
                for index in indices.iter().copied() {
                    index_bytes.extend_from_slice(&index.to_le_bytes());
                }
                CanonicalIndexFormat::Uint16
            }
            GeometryIndices::U32(indices) => {
                for index in indices.iter().copied() {
                    index_bytes.extend_from_slice(&index.to_le_bytes());
                }
                CanonicalIndexFormat::Uint32
            }
        };
        let actual_index_bytes =
            u64::try_from(index_bytes.len()).map_err(|_| Geometry3DError::SizeOverflow)?;
        if actual_index_bytes != descriptor.canonical_index_bytes() {
            return Err(Geometry3DError::SizeOverflow);
        }

        let index_buffer_size = aligned_buffer_size(actual_index_bytes)?;
        Ok(Self {
            vertex_bytes,
            index_bytes,
            vertex_count: u32::try_from(descriptor.vertex_count())
                .map_err(|_| Geometry3DError::SizeOverflow)?,
            index_count: u32::try_from(descriptor.index_count())
                .map_err(|_| Geometry3DError::SizeOverflow)?,
            index_format,
            index_buffer_size,
        })
    }

    pub(crate) fn vertex_bytes(&self) -> &[u8] {
        &self.vertex_bytes
    }

    pub(crate) fn index_bytes(&self) -> &[u8] {
        &self.index_bytes
    }

    pub(crate) const fn vertex_count(&self) -> u32 {
        self.vertex_count
    }

    pub(crate) const fn index_count(&self) -> u32 {
        self.index_count
    }

    pub(crate) const fn index_format(&self) -> CanonicalIndexFormat {
        self.index_format
    }

    pub(crate) const fn index_buffer_size(&self) -> u64 {
        self.index_buffer_size
    }

    pub(crate) fn upload_bytes(&self) -> Result<u64, Geometry3DError> {
        u64::try_from(self.vertex_bytes.len())
            .ok()
            .and_then(|vertex| {
                u64::try_from(self.index_bytes.len())
                    .ok()
                    .and_then(|index| vertex.checked_add(index))
            })
            .ok_or(Geometry3DError::SizeOverflow)
    }

    pub(crate) fn gpu_resident_bytes(&self) -> Result<u64, Geometry3DError> {
        u64::try_from(self.vertex_bytes.len())
            .ok()
            .and_then(|vertex| vertex.checked_add(self.index_buffer_size))
            .ok_or(Geometry3DError::SizeOverflow)
    }
}

fn push_f32(bytes: &mut Vec<u8>, value: f32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}

fn aligned_buffer_size(size: u64) -> Result<u64, Geometry3DError> {
    if size == 0 {
        return Ok(0);
    }
    let alignment = wgpu::COPY_BUFFER_ALIGNMENT;
    size.checked_add(alignment - 1)
        .map(|value| value / alignment * alignment)
        .ok_or(Geometry3DError::SizeOverflow)
}
