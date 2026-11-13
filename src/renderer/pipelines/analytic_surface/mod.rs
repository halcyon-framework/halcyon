//! HAL386/389 face and HAL387 texture: HAL085A 416-byte ABI, unchanged 384-byte prefix.
use crate::core::math::RectF;
use crate::core::paint::{RoundedCorners, SurfaceAnalytic};
use crate::renderer::draw_plan::GradientVertex;
use crate::renderer::wgpu_renderer::RoundedClipUniform;
use bytemuck::{Pod, Zeroable};

pub(crate) const CAPACITY: usize = 512;
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct AnalyticSurfaceParams {
    pub rect: [f32; 4],
    pub gradient: [f32; 4],
    pub base: [[f32; 4]; 3],
    pub rim: [f32; 4],
    pub corners: [f32; 4],
    pub shape: [f32; 4],
    pub optics: [f32; 4],
    pub limits: [f32; 4],
    pub lights: [[[f32; 4]; 4]; 2],
    pub clip_control: [u32; 4],
    pub clip: RoundedClipUniform,
    pub micrograin: [f32; 4],
    pub micrograin_seed: [u32; 4],
}
impl AnalyticSurfaceParams {
    pub(crate) fn new(
        rect: RectF,
        corners: RoundedCorners,
        material: &SurfaceAnalytic,
        ancestor: Option<(RectF, [f32; 4])>,
        aa: f32,
    ) -> Self {
        let mut value = Self::zeroed();
        let base = material.base().definition();
        let p = material.parameters();
        value.rect = [rect.x, rect.y, rect.width, rect.height];
        value.gradient = [base.p0.0, base.p0.1, base.p1.0, base.p1.1];
        for (output, stop) in value.base.iter_mut().zip(&base.stops) {
            *output = [stop.color.r, stop.color.g, stop.color.b, stop.color.a];
        }
        value.corners = [corners.tl, corners.tr, corners.bl, corners.br];
        value.shape = [p.bevel_width, p.bevel_slope, p.roughness, 0.0];
        value.optics = [
            p.diffuse_strength,
            p.specular_strength,
            0.0,
            p.ambient_strength,
        ];
        value.limits = [p.max_interior_uplift, p.opacity, 0.0, 0.0];
        if let Some(rim) = material.rim() {
            let c = rim.color();
            value.rim = [c.r, c.g, c.b, c.a];
            value.optics[2] = rim.strength();
        }
        for (output, light) in value.lights.iter_mut().zip(material.lights()) {
            let d = light.direction();
            let c = light.color();
            let center = light.center_uv();
            let radii = light.radii_uv();
            let rotation = light.rotation_cos_sin();
            *output = [
                [d[0], d[1], d[2], light.strength()],
                [c.r, c.g, c.b, 0.0],
                [center.x, center.y, radii.x, radii.y],
                [rotation.x, rotation.y, 0.0, 0.0],
            ];
        }
        if let Some((r, radii)) = ancestor {
            value.clip_control[0] = 1;
            value.clip = RoundedClipUniform::new([r.x, r.y, r.width, r.height], radii, aa);
        }
        if let Some(grain) = material.micrograin() {
            value.micrograin = [grain.scale_px(), grain.amplitude_srgb(), 0.0, 0.0];
            value.micrograin_seed = [grain.seed(), 0, 0, 0];
        }
        value
    }
}

pub(crate) struct AnalyticSurfacePipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub bind_group: wgpu::BindGroup,
    pub params: wgpu::Buffer,
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub stride: u32,
}
impl AnalyticSurfacePipeline {
    pub fn try_new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals: &wgpu::BindGroupLayout,
    ) -> Result<Self, wgpu::SurfaceError> {
        let limits = device.limits();
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment).max(1);
        let stride = 512u64.div_ceil(alignment) * alignment;
        if limits.max_uniform_buffer_binding_size < 416
            || stride * CAPACITY as u64 > limits.max_buffer_size
            || stride * CAPACITY as u64 > u64::from(u32::MAX)
        {
            return Err(wgpu::SurfaceError::OutOfMemory);
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HAL386 analytic params"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: std::num::NonZeroU64::new(416),
                },
                count: None,
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("HAL386 analytic surface"),
            source: wgpu::ShaderSource::Wgsl(
                format!("{}\n{}",include_str!("../../shaders/micrograin.wgsl"),include_str!("../../shaders/analytic_surface.wgsl")).into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HAL386 analytic surface"),
            bind_group_layouts: &[globals, &layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("HAL386 analytic surface"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[GradientVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent::OVER,
                        alpha: wgpu::BlendComponent::OVER,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let params = buffer(
            "HAL386 parameters",
            stride * CAPACITY as u64,
            wgpu::BufferUsages::UNIFORM,
        );
        let vertices = buffer("HAL386 vertices", 2048 * 8, wgpu::BufferUsages::VERTEX);
        let indices = buffer("HAL386 indices", 3072 * 2, wgpu::BufferUsages::INDEX);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HAL386 parameters"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &params,
                    offset: 0,
                    size: std::num::NonZeroU64::new(416),
                }),
            }],
        });
        Ok(Self {
            pipeline,
            bind_group,
            params,
            vertices,
            indices,
            stride: stride as u32,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::core::math::Point;
    use crate::core::paint::analytic_surface_tests::fixture;

    #[test]
    fn analytic_surface_uniform_abi_is_exact_and_reserved_lanes_zero() {
        assert_eq!(std::mem::size_of::<AnalyticSurfaceParams>(), 416);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, gradient), 16);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, base), 32);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, rim), 80);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, corners), 96);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, shape), 112);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, optics), 128);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, limits), 144);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, lights), 160);
        assert_eq!(
            std::mem::offset_of!(AnalyticSurfaceParams, clip_control),
            288
        );
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, clip), 304);
        assert_eq!(std::mem::offset_of!(AnalyticSurfaceParams, micrograin), 384);
        assert_eq!(
            std::mem::offset_of!(AnalyticSurfaceParams, micrograin_seed),
            400
        );
        let p = AnalyticSurfaceParams::new(
            RectF::new(1.0, 2.0, 80.0, 60.0),
            RoundedCorners::uniform(12.0),
            &fixture(0.5, 0.2, 0.6),
            None,
            1.0,
        );
        assert_eq!(p.shape[3], 0.0);
        assert_eq!(p.limits, [0.25, 0.5, 0.0, 0.0]);
        assert_eq!(p.clip_control, [0; 4]);
        assert_eq!(p.micrograin, [0.0; 4]);
        assert_eq!(p.micrograin_seed, [0; 4]);
        assert!(bytemuck::bytes_of(&p.clip).iter().all(|b| *b == 0));
        for l in p.lights {
            assert_eq!(l[1][3], 0.0);
            assert_eq!(&l[3][2..], &[0.0, 0.0]);
        }
    }

    pub(crate) fn distance(rect: RectF, c: RoundedCorners, p: Point) -> (f64, [f64; 2]) {
        let q = [
            f64::from(p.x - rect.x - rect.width * 0.5),
            f64::from(p.y - rect.y - rect.height * 0.5),
        ];
        let r = f64::from(match (q[0] < 0.0, q[1] < 0.0) {
            (true, true) => c.tl,
            (false, true) => c.tr,
            (true, false) => c.bl,
            _ => c.br,
        });
        let v = [
            q[0].abs() - f64::from(rect.width) * 0.5 + r,
            q[1].abs() - f64::from(rect.height) * 0.5 + r,
        ];
        let vp = [v[0].max(0.0), v[1].max(0.0)];
        let len = vp[0].hypot(vp[1]);
        let sign = |x: f64| if x == 0.0 { 0.0 } else { x.signum() };
        let g = if len > 0.0 {
            [sign(q[0]) * vp[0] / len, sign(q[1]) * vp[1] / len]
        } else if v[0] >= v[1] {
            [sign(q[0]), 0.0]
        } else {
            [0.0, sign(q[1])]
        };
        (len + v[0].max(v[1]).min(0.0) - r, g)
    }
    /// Independent f64 oracle from the public values, not the packed GPU record.
    pub(crate) fn reference(
        m: &SurfaceAnalytic,
        rect: RectF,
        c: RoundedCorners,
        p: Point,
        aa: f64,
    ) -> [f64; 4] {
        reference_at_scale(m, rect, c, p, aa, 1.0)
    }

    pub(crate) fn reference_at_scale(
        m: &SurfaceAnalytic,
        rect: RectF,
        c: RoundedCorners,
        p: Point,
        aa: f64,
        scale: f64,
    ) -> [f64; 4] {
        let f = m.parameters();
        let base = m.base().definition();
        let uv = [
            f64::from(p.x - rect.x) / f64::from(rect.width),
            f64::from(p.y - rect.y) / f64::from(rect.height),
        ];
        let axis = [
            f64::from(base.p1.0 - base.p0.0),
            f64::from(base.p1.1 - base.p0.1),
        ];
        let t = (((uv[0] - f64::from(base.p0.0)) * axis[0]
            + (uv[1] - f64::from(base.p0.1)) * axis[1])
            / (axis[0] * axis[0] + axis[1] * axis[1]))
            .clamp(0.0, 1.0);
        let (a, b, u) = if t <= f64::from(0.30_f32) {
            (0, 1, t / f64::from(0.30_f32))
        } else {
            (
                1,
                2,
                (t - f64::from(0.30_f32)) / (1.0 - f64::from(0.30_f32)),
            )
        };
        let rgb = |c: crate::core::paint::Color| [f64::from(c.r), f64::from(c.g), f64::from(c.b)];
        let ca = rgb(base.stops[a].color);
        let cb = rgb(base.stops[b].color);
        let b = [
            ca[0] + (cb[0] - ca[0]) * u,
            ca[1] + (cb[1] - ca[1]) * u,
            ca[2] + (cb[2] - ca[2]) * u,
        ];
        let (d, gradient) = distance(rect, c, p);
        let edge = if f.bevel_width > 0.0 {
            (1.0 - (-d).max(0.0) / f64::from(f.bevel_width)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let length = gradient[0].hypot(gradient[1]);
        let k = f64::from(f.bevel_slope) * edge;
        let n = if edge > 0.0 && length > 0.0 {
            [
                k * gradient[0] / length,
                k * gradient[1] / length,
                (1.0 - k * k).max(0.0).sqrt(),
            ]
        } else {
            [0.0, 0.0, 1.0]
        };
        let y = |v: [f64; 3]| v[0] * 0.2126 + v[1] * 0.7152 + v[2] * 0.0722;
        let mut r = b.map(|x| x * (1.0 + f64::from(f.ambient_strength)));
        let mut gate = 0.0;
        for light in m.lights() {
            let delta = [
                uv[0] - f64::from(light.center_uv().x),
                uv[1] - f64::from(light.center_uv().y),
            ];
            let rot = light.rotation_cos_sin();
            let radii = light.radii_uv();
            let ex =
                (f64::from(rot.x) * delta[0] + f64::from(rot.y) * delta[1]) / f64::from(radii.x);
            let ey =
                (-f64::from(rot.y) * delta[0] + f64::from(rot.x) * delta[1]) / f64::from(radii.y);
            let energy = (-0.5 * (ex * ex + ey * ey)).exp() * f64::from(light.strength());
            let l = light.direction().map(f64::from);
            let h = [l[0], l[1], l[2] + 1.0];
            let hl = (h.iter().map(|x| x * x).sum::<f64>()).sqrt();
            let h = h.map(|x| x / hl);
            let dot = |a: [f64; 3], b: [f64; 3]| {
                a.into_iter()
                    .zip(b)
                    .map(|(a, b)| a * b)
                    .sum::<f64>()
                    .clamp(0.0, 1.0)
            };
            let diffuse = dot(n, l);
            let spec = dot(n, h).powf(4.0 + 60.0 * (1.0 - f64::from(f.roughness)).powi(2));
            let fresnel = 0.04 + 0.96 * (1.0 - h[2].clamp(0.0, 1.0)).powi(5);
            let color = rgb(light.color());
            for i in 0..3 {
                r[i] += energy
                    * color[i]
                    * (b[i] * f64::from(f.diffuse_strength) * diffuse
                        + fresnel * f64::from(f.specular_strength) * spec);
            }
            gate += energy * y(color) * diffuse * spec;
        }
        let allowed = y(b) * (1.0 + f64::from(f.max_interior_uplift)) + 0.008 * edge;
        let yr = y(r);
        let mut s = if yr == 0.0 {
            [0.0; 3]
        } else if yr <= allowed {
            r
        } else {
            r.map(|v| v * (allowed / yr))
        };
        let gamut = s.into_iter().fold(1.0_f64, f64::max);
        s = s.map(|v| v / gamut);
        if let Some(grain) = m.micrograin() {
            s = micrograin_color(
                s,
                grain,
                [
                    f64::from(p.x - rect.x) * scale,
                    f64::from(p.y - rect.y) * scale,
                ],
            );
        }
        if let Some(rim) = m.rim() {
            let w = edge * f64::from(rim.strength() * rim.color().a) * gate.clamp(0.0, 1.0);
            if w > 0.0 {
                let c = rgb(rim.color());
                for i in 0..3 {
                    s[i] += (c[i] - s[i]) * w;
                }
            }
        }
        let t = ((d + aa) / (2.0 * aa)).clamp(0.0, 1.0);
        let alpha = f64::from(f.opacity) * (1.0 - t * t * (3.0 - 2.0 * t));
        [s[0] * alpha, s[1] * alpha, s[2] * alpha, alpha]
    }

    pub(crate) fn encode(x: f64) -> f64 {
        if x <= 0.0031308 {
            12.92 * x
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        }
    }
    pub(crate) fn decode(x: f64) -> f64 {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    }
    pub(crate) fn luminance(c: [f64; 3]) -> f64 {
        c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
    }

    /// Independent integral: integrate each linear half of the triangle by
    /// trapezoid area, rather than copying the shader's piecewise CDF.
    fn triangle_integral(lo: f64, hi: f64) -> f64 {
        [(-1.0_f64, 0.0_f64), (0.0, 1.0)]
            .into_iter()
            .map(|(a, b)| {
                let left = lo.max(a);
                let right = hi.min(b);
                if right <= left {
                    0.0
                } else {
                    let triangle = |x: f64| 1.0 - x.abs();
                    (right - left) * (triangle(left) + triangle(right)) * 0.5
                }
            })
            .sum()
    }
    pub(crate) fn micrograin_field(
        local: [f64; 2],
        grain: crate::core::paint::SurfaceMicrograin,
    ) -> f64 {
        let scale = f64::from(grain.scale_px());
        let q = local.map(|v| v / scale);
        let base = q.map(|v| v.floor() as i32);
        let fraction = [q[0] - q[0].floor(), q[1] - q[1].floor()];
        let weights = fraction.map(|f| {
            [-1, 0, 1, 2].map(|j| {
                scale
                    * triangle_integral(
                        f - 0.5 / scale - f64::from(j),
                        f + 0.5 / scale - f64::from(j),
                    )
            })
        });
        let mut total = 0.0;
        for j in 0..4 {
            for k in 0..4 {
                let x = (base[0] + j as i32 - 1) as u32;
                let y = (base[1] + k as i32 - 1) as u32;
                let mut h = x.wrapping_mul(0x9e3779b9) ^ y.wrapping_mul(0x85ebca6b) ^ grain.seed();
                h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
                h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
                h ^= h >> 16;
                let value = f64::from(h >> 8) * (2.0 / 16777215.0) - 1.0;
                total += weights[0][j] * weights[1][k] * value;
            }
        }
        let norm = weights[0].iter().sum::<f64>() * weights[1].iter().sum::<f64>();
        assert!(norm.is_finite() && norm > 0.0);
        (total / norm).clamp(-1.0, 1.0)
    }
    pub(crate) fn micrograin_color(
        s: [f64; 3],
        grain: crate::core::paint::SurfaceMicrograin,
        local: [f64; 2],
    ) -> [f64; 3] {
        let maximum = s.into_iter().fold(0.0_f64, f64::max);
        let y = luminance(s);
        if grain.amplitude_srgb() == 0.0 || maximum == 0.0 || y <= 0.0 {
            return s;
        }
        let noise = micrograin_field(local, grain);
        let y2 = decode((encode(y) + noise * f64::from(grain.amplitude_srgb())).clamp(0.0, 1.0));
        let n = s.map(|v| v / maximum);
        let q = n.map(|v| v * (y2 / luminance(n)));
        let gamut = q.into_iter().fold(1.0_f64, f64::max);
        q.map(|v| v / gamut)
    }

    // Shared by CPU and real GPU spatial controls; the field is not demeaned
    // before checking the required finite-crop mean.
    pub(crate) fn spatial_statistics(field: &[f64], side: usize) -> [f64; 8] {
        assert_eq!(field.len(), side * side);
        let mean = field.iter().sum::<f64>() / field.len() as f64;
        let variance = field.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / field.len() as f64;
        let sd = variance.sqrt();
        let rows: Vec<f64> = field
            .chunks_exact(side)
            .map(|r| r.iter().sum::<f64>() / side as f64)
            .collect();
        let cols: Vec<f64> = (0..side)
            .map(|x| (0..side).map(|y| field[y * side + x]).sum::<f64>() / side as f64)
            .collect();
        let ratio = |values: &[f64]| {
            (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / side as f64).sqrt() / sd
        };
        let corr = |lag: usize, vertical: bool| {
            let mut sum = 0.0;
            for y in 0..side {
                for x in 0..side {
                    if (if vertical { y } else { x }) + lag < side {
                        let other = if vertical {
                            (y + lag) * side + x
                        } else {
                            y * side + x + lag
                        };
                        sum += (field[y * side + x] - mean) * (field[other] - mean);
                    }
                }
            }
            sum / (side * (side - lag)) as f64 / variance
        };
        [
            mean,
            sd,
            ratio(&rows),
            ratio(&cols),
            corr(16, false),
            corr(16, true),
            corr(32, false),
            corr(32, true),
        ]
    }
    pub(crate) fn assert_spatial_statistics(stats: [f64; 8]) {
        assert!(stats[0].abs() <= 0.02, "mean {stats:?}");
        assert!(stats[1] > 0.0 && stats.iter().all(|v| v.is_finite()));
        assert!(stats[2] <= 0.15 && stats[3] <= 0.15, "axes {stats:?}");
        assert!(
            stats[4..].iter().all(|v| v.abs() <= 0.05),
            "correlation {stats:?}"
        );
    }

    #[test]
    fn analytic_surface_micrograin_prefix_tail_and_zero_equivalence() {
        use crate::core::paint::SurfaceMicrograin;
        let m = fixture(0.5, 0.2, 0.6);
        let rect = RectF::new(0.0, 0.0, 100.0, 60.0);
        let params = |m: &SurfaceAnalytic| {
            AnalyticSurfaceParams::new(rect, RoundedCorners::uniform(12.0), m, None, 1.0)
        };
        let old = params(&m);
        let grain = SurfaceMicrograin::try_new(1.5, 2.0 / 255.0, 387).unwrap();
        let textured = params(&m.clone().with_micrograin(Some(grain)));
        assert_eq!(
            &bytemuck::bytes_of(&old)[..384],
            &bytemuck::bytes_of(&textured)[..384]
        );
        assert_eq!(textured.micrograin, [1.5, 2.0 / 255.0, 0.0, 0.0]);
        assert_eq!(textured.micrograin_seed, [387, 0, 0, 0]);
        let zero = params(&m.with_micrograin(Some(
            SurfaceMicrograin::try_new(3.0, 0.0, u32::MAX).unwrap(),
        )));
        assert_eq!(bytemuck::bytes_of(&zero), bytemuck::bytes_of(&old));
    }

    #[test]
    fn analytic_surface_micrograin_reference_finite_hue_and_budget() {
        use crate::core::paint::SurfaceMicrograin;
        let grain = SurfaceMicrograin::try_new(0.75, 2.0 / 255.0, 387).unwrap();
        let mut state = 0x12345678u32;
        let mut next = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            f64::from(state) / f64::from(u32::MAX)
        };
        for i in 0..100_008 {
            let s = match i {
                0 => [0.0; 3],
                1 => [1.0e-40; 3],
                2 => [1.0; 3],
                3 => [1.0, 0.0, 0.0],
                4 => [0.0, 1.0, 0.0],
                5 => [0.0, 0.0, 1.0],
                6 => [0.003; 3],
                7 => [0.9, 0.2, 0.03],
                _ => [next(), next(), next()],
            };
            let q = micrograin_color(s, grain, [next() * 1024.0 - 512.0, next() * 1024.0 - 512.0]);
            assert!(q.iter().all(|v| v.is_finite() && (0.0..=1.0).contains(v)));
            assert!(
                (encode(luminance(q)) - encode(luminance(s))).abs()
                    <= f64::from(grain.amplitude_srgb()) + 1e-12
            );
            let a = s.into_iter().fold(0.0_f64, f64::max);
            let b = q.into_iter().fold(0.0_f64, f64::max);
            if a > 0.0 && b > 0.0 {
                for channel in 0..3 {
                    assert!((s[channel] / a - q[channel] / b).abs() < 1e-12);
                }
            }
            if a == 0.0 {
                assert_eq!(q, s);
            }
        }
        for opacity in [0.0, 0.5, 1.0] {
            let m = fixture(opacity, 0.2, 0.6);
            let rect = RectF::new(-3.25, 2.75, 100.0, 60.0);
            let c = RoundedCorners::uniform(12.0);
            for p in [
                Point::new(-2.75, 30.0),
                Point::new(40.0, 32.0),
                Point::new(96.0, 30.0),
            ] {
                let old = reference(&m, rect, c, p, 1.0);
                let new = reference_at_scale(
                    &m.clone().with_micrograin(Some(grain)),
                    rect,
                    c,
                    p,
                    1.0,
                    2.0,
                );
                assert_eq!(old[3], new[3]);
                assert!(new[..3].iter().all(|v| *v >= 0.0 && *v <= new[3]));
            }
        }
    }

    #[test]
    fn analytic_surface_micrograin_footprint_stationarity_and_spatial_controls() {
        use crate::core::paint::SurfaceMicrograin;
        for seed in [387, 305419896] {
            for scale in [0.75, 1.5, 3.0] {
                let g = SurfaceMicrograin::try_new(scale, 2.0 / 255.0, seed).unwrap();
                let field: Vec<f64> = (0..512 * 512)
                    .map(|i| micrograin_field([(i % 512) as f64 + 0.5, (i / 512) as f64 + 0.5], g))
                    .collect();
                let stats = spatial_statistics(&field, 512);
                println!(
                    "HAL387 CPU seed={seed} scale={scale} [mean,sd,row,col,corrX16,corrY16,corrX32,corrY32]={stats:?}"
                );
                assert_spatial_statistics(stats);
                for local in [[-0.5, -0.5], [0.5, 0.5], [1048576.25, -1048576.75]] {
                    let n = micrograin_field(local, g);
                    assert_eq!(n, micrograin_field(local, g));
                    assert!((-1.0..=1.0).contains(&n));
                    assert!((n - micrograin_field([local[0] + 1e-6, local[1]], g)).abs() < 1e-5);
                }
            }
        }
    }
    #[test]
    fn reflective_rim_light_zero_preserves_lit_face_and_direction_changes_edge() {
        let rect = RectF::new(0.0, 0.0, 100.0, 60.0);
        let c = RoundedCorners::uniform(12.0);
        let m = fixture(1.0, 0.0, 0.6);
        let none =
            SurfaceAnalytic::try_smoked_glass(m.base().clone(), m.lights(), m.parameters(), None)
                .unwrap();
        for p in [
            Point::new(50.0, 30.0),
            Point::new(0.5, 30.0),
            Point::new(99.5, 30.0),
        ] {
            assert_eq!(
                reference(&m, rect, c, p, 1.0),
                reference(&none, rect, c, p, 1.0)
            );
        }
        let a = fixture(1.0, 0.2, 0.6);
        let b = fixture(1.0, 0.2, -0.6);
        assert_ne!(
            reference(&a, rect, c, Point::new(0.5, 30.0), 1.0),
            reference(&b, rect, c, Point::new(0.5, 30.0), 1.0)
        );
        for value in [0.0, 1.0e-40, 0.0001, 1.0] {
            let mut d = m.base().definition().clone();
            for s in &mut d.stops {
                s.color = crate::core::paint::Color::from_linear(value, value, value, 1.0);
            }
            let m = SurfaceAnalytic::try_smoked_glass(
                crate::core::paint::SurfaceGradient::new(d).unwrap(),
                a.lights(),
                a.parameters(),
                a.rim(),
            )
            .unwrap();
            for p in [
                Point::new(50.0, 30.0),
                Point::new(0.0, 30.0),
                Point::new(0.0, 0.0),
            ] {
                let v = reference(&m, rect, c, p, 1.0);
                assert!(
                    v.into_iter()
                        .all(|v| v.is_finite() && (0.0..=1.0).contains(&v))
                );
                assert!(v[..3].iter().all(|x| *x <= v[3]));
            }
        }
    }
}
