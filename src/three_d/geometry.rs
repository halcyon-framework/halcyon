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

/// Producer-supplied unit direction. The interval is formed from outward-rounded
/// IEEE operations, rather than an invented unit-length epsilon or normalization
/// of invalid supplied content. GPU packing error is retained for qualification.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PbrUnitDirection3D(pub(super) [f64; 3]);

fn round_down(v: f64) -> f64 {
    if v == 0.0 {
        return -f64::from_bits(1);
    }
    f64::from_bits(if v > 0.0 {
        v.to_bits() - 1
    } else {
        v.to_bits() + 1
    })
}
fn round_up(v: f64) -> f64 {
    if v == 0.0 {
        return f64::from_bits(1);
    }
    f64::from_bits(if v > 0.0 {
        v.to_bits() + 1
    } else {
        v.to_bits() - 1
    })
}

impl PbrUnitDirection3D {
    pub(crate) fn try_new(value: [f64; 3]) -> Result<Self, super::pbr::PbrError3D> {
        let mut lo = 0.0;
        let mut hi = 0.0;
        for v in value {
            if !v.is_finite() || v.abs() > 1.0 {
                return Err(super::pbr::PbrError3D::Source {
                    field: "unit source direction",
                    cause: "nonfinite/outside unit domain",
                });
            }
            let q = v * v;
            lo = round_down(lo + round_down(q));
            hi = round_up(hi + round_up(q));
        }
        if lo > 1.0 || hi < 1.0 {
            return Err(super::pbr::PbrError3D::Source {
                field: "unit source direction",
                cause: "unit length not qualified by outward-rounded source operations",
            });
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PbrVertexSource3D {
    pub(crate) position: super::LocalPoint3,
    pub(crate) normal: PbrUnitDirection3D,
    pub(crate) uv0: Option<super::TextureCoordinate2>,
    pub(crate) color: Option<super::LinearVertexColorRgba8>,
    pub(crate) tangent: Option<(PbrUnitDirection3D, f32)>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrVertex52 {
    pub(crate) position: [f32; 3],
    pub(crate) normal: [f32; 3],
    pub(crate) uv0: [f32; 2],
    pub(crate) color: [u8; 4],
    pub(crate) tangent: [f32; 4],
}
const _: [(); 52] = [(); std::mem::size_of::<PbrVertex52>()];

/// R-025's supplemental stream. All three corners of an expanded source
/// triangle carry exactly the same qualified local winding normal.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct PbrFaceNormal12(pub(crate) [f32; 3]);
const _: [(); 12] = [(); std::mem::size_of::<PbrFaceNormal12>()];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PbrGeometrySource3D {
    pub(super) vertices: std::sync::Arc<[PbrVertexSource3D]>,
    pub(super) indices: GeometryIndices,
}

fn pbr_dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn pbr_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn pbr_sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn pbr_unit(v: [f64; 3]) -> Option<[f64; 3]> {
    let m = v.iter().copied().map(f64::abs).fold(0.0, f64::max);
    if !m.is_finite() || m == 0.0 {
        return None;
    }
    let a = v.map(|x| x / m);
    let l = pbr_dot(a, a).sqrt();
    Some(a.map(|x| x / l))
}

impl PbrGeometrySource3D {
    pub(crate) fn try_new(
        vertices: Vec<PbrVertexSource3D>,
        indices: GeometryIndices,
    ) -> Result<Self, super::pbr::PbrError3D> {
        let source = Self {
            vertices: vertices.into(),
            indices,
        };
        if source.vertices.is_empty()
            || source.element_count() == 0
            || source.element_count() % 3 != 0
        {
            return Err(super::pbr::PbrError3D::Source {
                field: "triangle list",
                cause: "empty/incomplete",
            });
        }
        for v in source.vertices.iter() {
            PbrUnitDirection3D::try_new(v.normal.0)?;
            if let Some((t, s)) = v.tangent {
                PbrUnitDirection3D::try_new(t.0)?;
                if s != 1.0 && s != -1.0 {
                    return Err(super::pbr::PbrError3D::Source {
                        field: "source tangent sign",
                        cause: "not exact +/-1",
                    });
                }
            }
        }
        source.validate_triangles(false)?;
        Ok(source)
    }

    pub(crate) fn element_count(&self) -> usize {
        match &self.indices {
            GeometryIndices::Unindexed => self.vertices.len(),
            GeometryIndices::U16(v) => v.len(),
            GeometryIndices::U32(v) => v.len(),
        }
    }

    pub(crate) fn triangle_positions(
        &self,
        triangle: usize,
    ) -> Result<[[f64; 3]; 3], super::pbr::PbrError3D> {
        let mut p = [[0.0; 3]; 3];
        for corner in 0..3 {
            let v = &self.vertices[self.index(3 * triangle + corner)?];
            p[corner] = [
                f64::from(v.position.x()),
                f64::from(v.position.y()),
                f64::from(v.position.z()),
            ];
        }
        Ok(p)
    }

    fn index(&self, i: usize) -> Result<usize, super::pbr::PbrError3D> {
        let index = match &self.indices {
            GeometryIndices::Unindexed => i,
            GeometryIndices::U16(v) => usize::from(v[i]),
            GeometryIndices::U32(v) => {
                usize::try_from(v[i]).map_err(|_| super::pbr::PbrError3D::Source {
                    field: "index",
                    cause: "not addressable",
                })?
            }
        };
        if index >= self.vertices.len() {
            return Err(super::pbr::PbrError3D::Source {
                field: "index",
                cause: "outside vertex source",
            });
        }
        Ok(index)
    }

    pub(crate) fn validate_roles(
        &self,
        material: &super::pbr::PbrMaterialSource3D,
    ) -> Result<(), super::pbr::PbrError3D> {
        if material.roles.iter().any(Option::is_some)
            && self.vertices.iter().any(|v| v.uv0.is_none())
        {
            return Err(super::pbr::PbrError3D::Source {
                field: "UV0",
                cause: "present role requires actual source coordinates",
            });
        }
        self.validate_triangles(material.roles[super::pbr::PbrRole3D::Normal as usize].is_some())
    }

    fn validate_triangles(&self, mapped: bool) -> Result<(), super::pbr::PbrError3D> {
        use super::pbr::PbrError3D;
        for triangle in 0..self.element_count() / 3 {
            let i = [
                self.index(triangle * 3)?,
                self.index(triangle * 3 + 1)?,
                self.index(triangle * 3 + 2)?,
            ];
            let v = i.map(|j| &self.vertices[j]);
            let p = v.map(|v| {
                [
                    f64::from(v.position.x()),
                    f64::from(v.position.y()),
                    f64::from(v.position.z()),
                ]
            });
            let a = pbr_sub(p[1], p[0]);
            let b = pbr_sub(p[2], p[0]);
            let face = pbr_unit(pbr_cross(a, b)).ok_or(PbrError3D::Geometry {
                triangle,
                cause: "degenerate source triangle",
            })?;
            if v.iter().any(|v| pbr_dot(v.normal.0, face) < 0.75) {
                return Err(PbrError3D::Geometry {
                    triangle,
                    cause: "normal cone below0.75",
                });
            }
            if mapped {
                let uv = v.map(|v| v.uv0.map(|u| [f64::from(u.u()), f64::from(u.v())]));
                let [Some(u0), Some(u1), Some(u2)] = uv else {
                    return Err(PbrError3D::Geometry {
                        triangle,
                        cause: "normal role missing UV0",
                    });
                };
                let du1 = u1[0] - u0[0];
                let dv1 = u1[1] - u0[1];
                let du2 = u2[0] - u0[0];
                let dv2 = u2[1] - u0[1];
                let det = du1 * dv2 - du2 * dv1;
                if !det.is_finite() || det == 0.0 {
                    return Err(PbrError3D::Geometry {
                        triangle,
                        cause: "zero/nonfinite UV Jacobian",
                    });
                }
                let raw = std::array::from_fn(|k| (a[k] * dv2 - b[k] * dv1) / det);
                let projected = pbr_sub(raw, face.map(|x| x * pbr_dot(face, raw)));
                let tuv = pbr_unit(projected).ok_or(PbrError3D::Geometry {
                    triangle,
                    cause: "undefined geometric UV tangent",
                })?;
                let mut sign = None;
                for v in v {
                    let (t, s) = v.tangent.ok_or(PbrError3D::Geometry {
                        triangle,
                        cause: "normal role missing source tangent",
                    })?;
                    if pbr_dot(t.0, tuv) < 0.75 {
                        return Err(PbrError3D::Geometry {
                            triangle,
                            cause: "tangent cone below0.75",
                        });
                    }
                    if sign.is_some_and(|prior| prior != s) {
                        return Err(PbrError3D::Geometry {
                            triangle,
                            cause: "tangent sign seam not split",
                        });
                    }
                    sign = Some(s);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn pack(&self) -> Result<Vec<PbrVertex52>, super::pbr::PbrError3D> {
        let mut vertices = Vec::new();
        vertices
            .try_reserve_exact(self.vertices.len())
            .map_err(|_| super::pbr::PbrError3D::Association("PBR packing storage unavailable"))?;
        vertices.extend(self.vertices.iter().map(|v| {
            let uv = v.uv0.map_or([0.0; 2], |u| [u.u(), u.v()]);
            let tangent = v.tangent.map_or([1.0, 0.0, 0.0, 1.0], |(t, s)| {
                [t.0[0] as f32, t.0[1] as f32, t.0[2] as f32, s]
            });
            PbrVertex52 {
                position: [v.position.x(), v.position.y(), v.position.z()],
                normal: v.normal.0.map(|n| n as f32),
                uv0: uv,
                color: v.color.unwrap_or(DEFAULT_LINEAR_VERTEX_COLOR).to_array(),
                tangent,
            }
        }));
        Ok(vertices)
    }

    pub(crate) fn pack_direct(
        &self,
    ) -> Result<(Vec<PbrVertex52>, Vec<PbrFaceNormal12>), super::pbr::PbrError3D> {
        use super::pbr::PbrError3D;
        let canonical = self.pack()?;
        let count = self.element_count();
        let mut primary = Vec::new();
        let mut faces = Vec::new();
        primary
            .try_reserve_exact(count)
            .map_err(|_| PbrError3D::Association("D primary storage unavailable"))?;
        faces
            .try_reserve_exact(count)
            .map_err(|_| PbrError3D::Association("D face storage unavailable"))?;
        for triangle in 0..count / 3 {
            let i = [
                self.index(3 * triangle)?,
                self.index(3 * triangle + 1)?,
                self.index(3 * triangle + 2)?,
            ];
            let p = i.map(|j| canonical[j].position.map(f64::from));
            let n = pbr_unit(pbr_cross(pbr_sub(p[1], p[0]), pbr_sub(p[2], p[0]))).ok_or(
                PbrError3D::Geometry {
                    triangle,
                    cause: "undefined source winding face",
                },
            )?;
            let n = n.map(|v| v as f32);
            if !n.iter().all(|v| v.is_finite()) || n.iter().all(|v| *v == 0.0) {
                return Err(PbrError3D::Geometry {
                    triangle,
                    cause: "face normal is not usable in f32",
                });
            }
            for index in i {
                primary.push(canonical[index]);
                faces.push(PbrFaceNormal12(n));
            }
        }
        Ok((primary, faces))
    }
}
