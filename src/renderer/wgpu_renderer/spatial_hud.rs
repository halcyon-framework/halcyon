//! HAL375's optional Compile candidate and the GPU gate for its ordinary draws.

use std::sync::{Arc, Weak};

use bytemuck::Zeroable;
use wgpu::util::DeviceExt;

use crate::{
    core::{
        math::{Point, RectF},
        paint::LAYER_OVERLAY,
        scene::{RoundedCorners, TextQuad},
    },
    renderer::{
        batcher::{FlatPrimitive, PipelineId, PrimitiveData},
        compiled_draw_plan::SurfaceDrawCommand,
        custom_render_pass::HdrFrontReadLease,
        path::{Path, StrokeCap, StrokeJoin, StrokeParams},
        pipelines::path_pipeline::{PathInstance, PathVertex},
        render_graph::executor::{FrameConstants, RenderResources},
        text_realization::SurfaceTextDemand,
    },
    three_d::{
        PbrSourceError3D, PbrSourceResult3D,
        spatial_hud::{
            FONT_SIZE, HudCompileCharge, HudDepth3D, HudProgram3D, HudVisibilityInput, MAX_GLYPHS,
            MAX_LABELS, MAX_PIXEL_CENTERS, PADDING_X, PADDING_Y, PreparedHud3D, STROKE_WIDTH,
            place, refused,
        },
    },
};

use super::WgpuRenderer;

pub(super) struct HudTextCandidate {
    prepared: Arc<PreparedHud3D>,
    image: FlatPrimitive,
    inputs: Vec<FlatPrimitive>,
    demand: SurfaceTextDemand,
}

impl WgpuRenderer {
    /// Runs after all ordinary surface demands have been admitted and protected.
    pub(super) fn admit_spatial_hud_text(
        &mut self,
        prepared: &Arc<PreparedHud3D>,
        image: &FlatPrimitive,
        scale: f32,
        protected: &mut std::collections::HashSet<crate::renderer::glyph_atlas::GlyphKey>,
    ) -> PbrSourceResult3D<HudTextCandidate> {
        if !matches!(image.data, PrimitiveData::Image { texture_id, rect, .. }
            if texture_id == prepared.texture_id && rect == prepared.metrics.final_logical_rect)
            || image.key.pipeline != PipelineId::Image
            || image.key.z_layer >= LAYER_OVERLAY - 2
            || scale != prepared.metrics.scale_factor
            || prepared.front.registered().ok().flatten().is_none()
        {
            return Err(refused(
                "HUD and registered current viewport Image do not match",
            ));
        }
        let mut key = image.key.clone();
        key.pipeline = PipelineId::Text;
        key.z_layer += 2;
        let inputs: Vec<_> = prepared
            .source
            .anchors()
            .iter()
            .enumerate()
            .map(|(slot, anchor)| FlatPrimitive {
                key: key.clone(),
                data: PrimitiveData::Text {
                    binding: Some(prepared.typography.binding.clone()),
                    position: Point::new(0.0, 0.0),
                    text: anchor.text.to_string(),
                    font_size: FONT_SIZE,
                    color: prepared.typography.color,
                    backgrounds: Vec::new(),
                },
                clip_state: image.clip_state,
                order_key: slot as u32,
            })
            .collect();
        let mut demand = SurfaceTextDemand::gather(&inputs, &mut self.text_engine, scale);
        if !demand.outcome().is_complete()
            || demand.runs.iter().any(|run| run.keys.len() > MAX_GLYPHS)
            || demand.runs.iter().map(|run| run.keys.len()).sum::<usize>() > MAX_LABELS * MAX_GLYPHS
        {
            return Err(refused("HUD shaping unavailable or exceeds glyph limit"));
        }
        let rasterizations = demand.admit(
            &mut self.text_engine,
            scale,
            &mut self.glyph_atlas,
            protected,
            &self.device,
            &self.queue,
            &mut self.gpu_arena,
            self.frame_epoch,
        );
        #[cfg(debug_assertions)]
        self.rasterization_count.set(
            self.rasterization_count
                .get()
                .saturating_add(rasterizations),
        );
        #[cfg(not(debug_assertions))]
        let _ = rasterizations;
        if !demand.outcome().is_complete() {
            return Err(refused(
                "complete optional HUD glyph working set unavailable",
            ));
        }
        Ok(HudTextCandidate {
            prepared: prepared.clone(),
            image: image.clone(),
            inputs,
            demand,
        })
    }

    /// Lower actual shaped ink once the shared atlas is final. Only a complete
    /// candidate gets a resource lease and commands in the visible schedule.
    pub(super) fn compile_spatial_hud(
        &self,
        candidate: HudTextCandidate,
        physical_size: (u32, u32),
        scale: f32,
    ) -> PbrSourceResult3D<Option<[SurfaceDrawCommand; 2]>> {
        let HudTextCandidate {
            prepared,
            image,
            inputs,
            demand,
        } = candidate;
        let labels = inputs.len();
        let quads = demand.runs.iter().map(|run| run.keys.len()).sum::<usize>() + labels;
        let quad_bytes = 2 * std::mem::size_of::<TextQuad>()
            + 4 * std::mem::size_of::<crate::renderer::text_vertex::TextVertex>()
            + 6 * std::mem::size_of::<u32>();
        let line_bytes = 2
            * (4 * std::mem::size_of::<PathVertex>() + 6 * std::mem::size_of::<u32>())
            + std::mem::size_of::<HudVisibilityInput>()
            + std::mem::size_of::<PathInstance>();
        let _scratch = prepared.reserve_cpu((quads * quad_bytes + labels * line_bytes) as u64)?;
        let (glyphs, _) = self
            .build_text_quads_from_surface_primitives(&inputs, &demand, scale)
            .map_err(|_| refused("HUD atlas lowering unavailable"))?;
        if (
            prepared.metrics.target_physical_extent.width,
            prepared.metrics.target_physical_extent.height,
        ) != physical_size
        {
            return Err(refused("compiled HUD target extent changed"));
        }
        let rect = prepared.metrics.final_logical_rect;
        let Some(mut crop) = rect
            .intersection(&prepared.metrics.final_logical_viewport)
            .and_then(|r| {
                r.intersection(&RectF::new(
                    0.0,
                    0.0,
                    prepared.metrics.target_logical_extent.width,
                    prepared.metrics.target_logical_extent.height,
                ))
            })
        else {
            return Ok(None);
        };
        let clip = image.clip_state;
        if !clip.is_none() {
            let Some(clipped) = crop.intersection(&clip.rect) else {
                return Ok(None);
            };
            crop = clipped;
        }
        let safe_crop = crop.shrink(6.0);
        if safe_crop.width <= 0.0 || safe_crop.height <= 0.0 {
            return Ok(None);
        }
        let mut jobs = [HudVisibilityInput::zeroed(); MAX_LABELS];
        let mut boxes = Vec::with_capacity(MAX_LABELS);
        let mut text = Vec::with_capacity(quads);
        let mut leader_vertices = Vec::with_capacity(4 * labels);
        let mut leader_indices = Vec::with_capacity(6 * labels);
        let mut leader_instances = [PathInstance::zeroed(); MAX_LABELS];
        let mut glyph_start = 0;
        let mut work = 0u32;
        let mut placed = false;
        for run in &demand.runs {
            let slot = run.primitive_index;
            let count = run
                .keys
                .iter()
                .filter(|k| !demand.no_ink.contains(k))
                .count();
            let ink = &glyphs[glyph_start..glyph_start + count];
            glyph_start += count;
            let ink_rect = ink_bounds(ink)?;
            let line_height = prepared.typography.line_height.max(ink_rect.height);
            if ink_rect.width > 240.0 || line_height > 28.0 {
                return Err(refused(
                    "measured label ink does not fit the one-line envelope",
                ));
            }
            let Some(anchor) = prepared.points[slot].filter(|p| {
                crop.contains(p.logical) && inside_clip(p.logical, clip.rect, clip.rounded)
            }) else {
                continue;
            };
            let Some((label, end)) = place(
                anchor.logical,
                ink_rect.width + 2.0 * PADDING_X,
                line_height + 2.0 * PADDING_Y,
                safe_crop,
                &boxes,
                |candidate| {
                    corners(candidate)
                        .into_iter()
                        .all(|p| inside_clip(p, clip.rect, clip.rounded))
                },
            ) else {
                continue;
            };

            let mut path = Path::new();
            path.move_to(anchor.logical.x, anchor.logical.y);
            path.line_to(end.x, end.y);
            let stroke = path
                .build_stroke_mesh(StrokeParams {
                    width: STROKE_WIDTH,
                    join: StrokeJoin::Miter,
                    cap: StrokeCap::Butt,
                    miter_limit: 4.0,
                })
                .ok_or_else(|| refused("leader stroke cannot be lowered"))?;
            if stroke.vertices.len() != 4 || stroke.indices.len() != 6 {
                return Err(refused("ordinary straight butt-stroke topology changed"));
            }
            // The existing path/glyph pipelines have rectangular scissoring.
            // Keep the entire actual footprint inside any inherited rounded arc.
            if !stroke
                .vertices
                .iter()
                .all(|p| inside_clip(Point::new(p[0], p[1]), clip.rect, clip.rounded))
            {
                continue;
            }
            let Some(leader_crop) = stroke.bounds.intersection(&crop) else {
                continue;
            };
            let label_bounds = centers(label, physical_size, scale);
            let leader_bounds = centers(leader_crop, physical_size, scale);
            work = work
                .checked_add(1)
                .and_then(|n| n.checked_add(area(label_bounds)?))
                .and_then(|n| n.checked_add(area(leader_bounds)?))
                .filter(|n| *n <= MAX_PIXEL_CENTERS)
                .ok_or_else(|| refused("physical pixel center work limit"))?;

            let vertex_start = leader_vertices.len() as u32;
            let leader_start = leader_indices.len() as u32;
            leader_vertices.extend(stroke.vertices.iter().map(|p| PathVertex { position: *p }));
            leader_indices.extend(stroke.indices.iter().map(|i| i + vertex_start));
            let color = prepared.typography.color;
            leader_instances[slot] = PathInstance {
                color: [color.r, color.g, color.b, color.a],
                transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                clip_id: 0,
                stroke_flag: 0,
            };
            let text_start = text.len() as u32 * 6;
            text.push(super::text_background_quad(
                label,
                prepared.typography.background,
                Some(crop),
            ));
            let dx = label.x + PADDING_X - ink_rect.x;
            let dy = label.y + PADDING_Y + (line_height - ink_rect.height) / 2.0 - ink_rect.y;
            let dy = (dy * scale).round() / scale;
            text.extend(ink.iter().map(|q| TextQuad {
                pos: RectF::new(q.pos.x + dx, q.pos.y + dy, q.pos.width, q.pos.height),
                clip_rect: Some(crop),
                ..*q
            }));
            jobs[slot] = HudVisibilityInput {
                anchor: [anchor.pixel[0], anchor.pixel[1], 1, 0],
                label_bounds,
                leader_bounds,
                segment: [anchor.logical.x, anchor.logical.y, end.x, end.y],
                viewport_rect: [rect.x, rect.y, rect.width, rect.height],
                depth_and_width: [
                    anchor.depth,
                    (STROKE_WIDTH / 2.0).powi(2),
                    scale.recip(),
                    0.0,
                ],
                draws: [
                    leader_start,
                    stroke.indices.len() as u32,
                    text_start,
                    (ink.len() as u32 + 1) * 6,
                ],
            };
            boxes.push(label);
            placed = true;
        }
        if !placed {
            return Ok(None);
        }
        let (text_vertices, text_indices) =
            Self::build_text_buffers(&text, scale, physical_size.0, physical_size.1);
        let data = [
            (
                bytemuck::cast_slice(&leader_vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            (
                bytemuck::cast_slice(&leader_indices),
                wgpu::BufferUsages::INDEX,
            ),
            (
                bytemuck::cast_slice(&leader_instances),
                wgpu::BufferUsages::VERTEX,
            ),
            (
                bytemuck::cast_slice(&text_vertices),
                wgpu::BufferUsages::VERTEX,
            ),
            (
                bytemuck::cast_slice(&text_indices),
                wgpu::BufferUsages::INDEX,
            ),
            (
                bytemuck::cast_slice(&jobs[..inputs.len()]),
                wgpu::BufferUsages::STORAGE,
            ),
        ];
        let work = Arc::new(SpatialHudWork::new(
            &self.gpu_resources(),
            &prepared,
            &data,
            crop,
            inputs.len() as u32,
        )?);
        let mut key = image.key;
        key.z_layer += 1;
        let leader = SurfaceDrawCommand::SpatialHud {
            order: key.effective_order(),
            z_index: key.z_layer,
            leader: true,
            work: work.clone(),
        };
        key.z_layer += 1;
        Ok(Some([
            leader,
            SurfaceDrawCommand::SpatialHud {
                order: key.effective_order(),
                z_index: key.z_layer,
                leader: false,
                work,
            },
        ]))
    }
}

fn ink_bounds(quads: &[TextQuad]) -> PbrSourceResult3D<RectF> {
    let Some(first) = quads.first() else {
        return Ok(RectF::zero());
    };
    let mut bounds = first.pos;
    for quad in quads {
        let r = quad.pos;
        if ![r.x, r.y, r.width, r.height].iter().all(|v| v.is_finite()) {
            return Err(refused("nonfinite glyph ink"));
        }
        let left = bounds.x.min(r.x);
        let top = bounds.y.min(r.y);
        let right = (bounds.x + bounds.width).max(r.x + r.width);
        let bottom = (bounds.y + bounds.height).max(r.y + r.height);
        bounds = RectF::new(left, top, right - left, bottom - top);
    }
    Ok(bounds)
}

fn corners(rect: RectF) -> [Point; 4] {
    [
        Point::new(rect.x, rect.y),
        Point::new(rect.x + rect.width, rect.y),
        Point::new(rect.x, rect.y + rect.height),
        Point::new(rect.x + rect.width, rect.y + rect.height),
    ]
}

fn inside_clip(p: Point, rect: RectF, rounded: Option<RoundedCorners>) -> bool {
    let Some(r) = rounded else {
        return true;
    };
    if !rect.contains(p) {
        return false;
    }
    let x = p.x - rect.x;
    let y = p.y - rect.y;
    let left = x <= rect.width / 2.0;
    let top = y <= rect.height / 2.0;
    let radius = match (left, top) {
        (true, true) => r.tl,
        (false, true) => r.tr,
        (true, false) => r.bl,
        (false, false) => r.br,
    }
    .clamp(0.0, rect.width.min(rect.height) / 2.0);
    let x = if left { x } else { rect.width - x };
    let y = if top { y } else { rect.height - y };
    (radius - x).max(0.0).hypot((radius - y).max(0.0)) <= radius
}

fn centers(rect: RectF, extent: (u32, u32), scale: f32) -> [u32; 4] {
    let edge = |p: f32, size: u32| {
        (f64::from(p) * f64::from(scale) - 0.5)
            .ceil()
            .clamp(0.0, f64::from(size)) as u32
    };
    [
        edge(rect.x, extent.0),
        edge(rect.y, extent.1),
        edge(rect.x + rect.width, extent.0),
        edge(rect.y + rect.height, extent.1),
    ]
}

fn area(rect: [u32; 4]) -> Option<u32> {
    rect[2]
        .checked_sub(rect[0])?
        .checked_mul(rect[3].checked_sub(rect[1])?)
}

// Storage and indexed indirect records share one nonaliasing result buffer.
const RESULT_STRIDE: u64 = 44;
const LEADER_INDIRECT: u64 = 4;
const TEXT_INDIRECT: u64 = 24;

struct HudBuffers {
    buffers: [wgpu::Buffer; 6],
    visibility: wgpu::Buffer,
    binding: wgpu::BindGroup,
    program: Arc<HudProgram3D>,
    _depth: Arc<HudDepth3D>,
    _front: Arc<HdrFrontReadLease>,
    _charge: HudCompileCharge,
}

pub(crate) struct SpatialHudWork {
    storage: Option<HudBuffers>,
    queue: Weak<wgpu::Queue>,
    crop: RectF,
    count: u32,
}

impl std::fmt::Debug for SpatialHudWork {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpatialHudWork")
            .field("count", &self.count)
            .finish_non_exhaustive()
    }
}

impl PartialEq for SpatialHudWork {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}
impl Eq for SpatialHudWork {}

impl SpatialHudWork {
    fn new(
        gpu: &super::GpuResources,
        prepared: &PreparedHud3D,
        inputs: &[(&[u8], wgpu::BufferUsages); 6],
        crop: RectF,
        count: u32,
    ) -> PbrSourceResult3D<Self> {
        if !prepared.context.matches_gpu_resources(gpu) {
            return Err(refused("HUD depth belongs to another Device or Queue"));
        }
        let upload = inputs
            .iter()
            .map(|(bytes, _)| bytes.len() as u64)
            .sum::<u64>();
        let result_bytes = RESULT_STRIDE * u64::from(count);
        let charge = prepared.reserve_compile(
            upload + result_bytes,
            upload,
            (std::mem::size_of::<Self>() + 2 * std::mem::size_of::<usize>()) as u64,
        )?;
        gpu.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let buffers = std::array::from_fn(|i| {
            gpu.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("HAL375 bounded prepared draw/input"),
                    contents: inputs[i].0,
                    usage: inputs[i].1,
                })
        });
        let visibility = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HAL375 flags and gated draw ranges"),
            size: result_bytes,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | if cfg!(any(test, feature = "test-harness")) {
                    wgpu::BufferUsages::COPY_SRC
                } else {
                    wgpu::BufferUsages::empty()
                },
            mapped_at_creation: false,
        });
        let binding = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("HAL375 exact depth generation and visibility output"),
            layout: &prepared.program.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(prepared.depth.view()),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: buffers[5].as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: visibility.as_entire_binding(),
                },
            ],
        });
        let validation = pollster::block_on(gpu.device.pop_error_scope());
        let memory = pollster::block_on(gpu.device.pop_error_scope());
        if let Some(error) = validation.or(memory) {
            return Err(PbrSourceError3D::Gpu(error.to_string()));
        }
        Ok(Self {
            storage: Some(HudBuffers {
                buffers,
                visibility,
                binding,
                program: prepared.program.clone(),
                _depth: prepared.depth.clone(),
                _front: prepared.front.read_lease(),
                _charge: charge,
            }),
            queue: Arc::downgrade(&gpu.queue),
            crop,
            count,
        })
    }

    pub(crate) fn encode_visibility(&self, encoder: &mut wgpu::CommandEncoder) {
        let work = self.storage.as_ref().expect("compiled HUD storage");
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("HAL375 current viewport depth tests"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&work.program.pipeline);
        pass.set_bind_group(0, &work.binding, &[]);
        pass.dispatch_workgroups(self.count, 1, 1);
    }

    #[cfg(any(test, feature = "test-harness"))]
    pub(crate) fn read_visibility_for_test(&self, gpu: &super::GpuResources) -> Vec<u32> {
        let bytes = u64::from(self.count) * RESULT_STRIDE;
        let copy = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("HAL375 test-only visibility readback"),
            size: bytes,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(
            &self.storage.as_ref().unwrap().visibility,
            0,
            &copy,
            0,
            bytes,
        );
        gpu.queue.submit([encoder.finish()]);
        let (send, receive) = std::sync::mpsc::channel();
        copy.slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                send.send(result).unwrap()
            });
        gpu.device.poll(wgpu::PollType::Wait).unwrap();
        receive.recv().unwrap().unwrap();
        let data = copy.slice(..).get_mapped_range();
        let flags = data
            .chunks_exact(RESULT_STRIDE as usize)
            .map(|record| u32::from_ne_bytes(record[..4].try_into().unwrap()))
            .collect();
        drop(data);
        copy.unmap();
        flags
    }

    pub(crate) fn encode_draw<'a>(
        &'a self,
        pass: &mut wgpu::RenderPass<'a>,
        constants: FrameConstants,
        resources: RenderResources<'a>,
        globals_offset: u32,
        path_clips_offset: u32,
        leader: bool,
    ) {
        let work = self.storage.as_ref().expect("compiled HUD storage");
        let (x, y, w, h) = constants.clip_rect_to_scissor(Some(&self.crop));
        if w == 0 || h == 0 {
            return;
        }
        pass.set_scissor_rect(x, y, w, h);
        if leader {
            pass.set_pipeline(resources.path_renderer.pipeline().render_pipeline());
            pass.set_bind_group(0, resources.path_globals_bind_group, &[globals_offset]);
            pass.set_bind_group(1, resources.path_clips_bind_group, &[path_clips_offset]);
            pass.set_vertex_buffer(0, work.buffers[0].slice(..));
            pass.set_index_buffer(work.buffers[1].slice(..), wgpu::IndexFormat::Uint32);
            for i in 0..u64::from(self.count) {
                let start = i * std::mem::size_of::<PathInstance>() as u64;
                pass.set_vertex_buffer(1, work.buffers[2].slice(start..));
                pass.draw_indexed_indirect(&work.visibility, i * RESULT_STRIDE + LEADER_INDIRECT);
            }
        } else {
            pass.set_pipeline(&resources.text_pipeline.pipeline);
            pass.set_bind_group(0, resources.rect_globals_bind_group, &[globals_offset]);
            pass.set_bind_group(1, resources.text_bind_group, &[]);
            pass.set_vertex_buffer(0, work.buffers[3].slice(..));
            pass.set_index_buffer(work.buffers[4].slice(..), wgpu::IndexFormat::Uint32);
            for i in 0..u64::from(self.count) {
                pass.draw_indexed_indirect(&work.visibility, i * RESULT_STRIDE + TEXT_INDIRECT);
            }
        }
    }
}

impl Drop for SpatialHudWork {
    fn drop(&mut self) {
        if let (Some(queue), Some(work)) = (self.queue.upgrade(), self.storage.take()) {
            queue.on_submitted_work_done(move || drop(work));
        }
    }
}
