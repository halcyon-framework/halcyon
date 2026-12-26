//! HAL381's private single-texture writer and frame read custody. This is a
//! viewport presentation resource, never a PBR front or a public Image producer.
use super::*;
use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};

pub(super) struct PresenceImageLayout {
    pub(super) globals: wgpu::BindGroupLayout,
    pub(super) image:   wgpu::BindGroupLayout,
    pub(super) format:  wgpu::TextureFormat,
}

pub(crate) struct PresenceTerminalPipeline {
    pub(crate) pipeline: wgpu::RenderPipeline,
    _module:             wgpu::ShaderModule,
    _charge:             Box<crate::renderer::gpu_custody::GpuCharge>,
}

pub(crate) struct PresenceGeneration {
    users:           AtomicUsize,
    pub(super) view: wgpu::TextureView,
    _retained:       Arc<crate::renderer::gpu_custody::GpuCharge>,
    wake:            crate::renderer::image_binding::ImageAdmissionMailbox,
}

struct PresenceUseInner(Arc<PresenceGeneration>);

impl Drop for PresenceUseInner {
    fn drop(&mut self) {
        self.0.users.fetch_sub(1, Ordering::AcqRel);
        self.0.wake.notify();
    }
}

// A frame use retains the exact view and its original charge. Clones share
// one reader count, which the final shared drop releases.
#[derive(Clone)]
pub(crate) struct PresenceFrameUse(#[allow(dead_code, reason = "Retains the sampled generation until cancellation or queue completion")] Arc<PresenceUseInner>);

impl PresenceFrameUse {
    fn new(generation: Arc<PresenceGeneration>) -> Self {
        generation.users.fetch_add(1, Ordering::AcqRel);
        Self(Arc::new(PresenceUseInner(generation)))
    }
}

struct PresenceWrite {
    command:  wgpu::CommandBuffer,
    retained: Arc<crate::renderer::gpu_custody::GpuCharge>,
}

struct PresenceEntry {
    generation:    Arc<PresenceGeneration>,
    write:         Option<PresenceWrite>,
    retired:       Arc<AtomicBool>,
    writable:      bool,
    terminal:      Option<Arc<PresenceTerminalPipeline>>,
    register_only: bool,
}

#[derive(Default)]
pub(super) struct PresenceIngress {
    entries: std::collections::HashMap<u64, PresenceEntry>,
}

// UI-owned handle for a writable output or a read-only front alias.
pub(crate) struct PresenceOutput {
    id:         u64,
    gpu:        GpuResources,
    generation: Arc<PresenceGeneration>,
    retired:    Arc<AtomicBool>,
}

impl PresenceOutput {
    pub(crate) fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn can_write(&self) -> bool {
        let state = self.gpu.presence_ingress().lock().unwrap_or_else(|e| e.into_inner());
        state
            .entries
            .get(&self.id)
            .is_some_and(|e| e.writable && e.write.is_none() && !e.retired.load(Ordering::Acquire) && e.generation.users.load(Ordering::Acquire) == 0)
    }

    pub(crate) fn queue(&self, command: wgpu::CommandBuffer, retained: Arc<crate::renderer::gpu_custody::GpuCharge>) -> Result<bool, &'static str> {
        if self.retired.load(Ordering::Acquire) || !self.gpu.private_hdr_owner_live() {
            return Err("HAL381 presentation owner retired");
        }

        let mut state = self.gpu.presence_ingress().lock().unwrap_or_else(|e| e.into_inner());
        let entry = state.entries.get_mut(&self.id).ok_or("HAL381 output retired")?;

        // A front alias refuses writes. A pending command or an active reader
        // makes a writable entry temporarily busy.
        if !entry.writable {
            return Err("HAL381 canonical front alias is read-only");
        }

        if entry.write.is_some() || self.generation.users.load(Ordering::Acquire) != 0 {
            return Ok(false);
        }

        // Pass the original command and charge to the drain as a pair.
        entry.write = Some(PresenceWrite { command, retained });
        self.gpu.image_admission.notify();

        Ok(true)
    }

    pub(crate) fn view(&self) -> &wgpu::TextureView {
        &self.generation.view
    }
}

// Mark retirement here. The drain removes the registry entry.
impl Drop for PresenceOutput {
    fn drop(&mut self) {
        self.retired.store(true, Ordering::Release);
        self.gpu.image_admission.notify();
    }
}

impl GpuResources {
    // Fixed host bookkeeping charge for one presence handle and its Image entry.
    pub(crate) fn loading_presence_metadata_bytes() -> u64 {
        (std::mem::size_of::<PresenceEntry>()
            + std::mem::size_of::<PresenceGeneration>()
            + std::mem::size_of::<PresenceOutput>()
            + std::mem::size_of::<PresenceUseInner>()
            + std::mem::size_of::<ImageTextureEntry>()
            + 8 * std::mem::size_of::<usize>()) as u64
    }

    fn presence_ingress(&self) -> &std::sync::Mutex<PresenceIngress> {
        self.pending_rgba8_registrations.presence.get_or_init(Default::default)
    }

    pub(crate) fn loading_presence_output(
        &self,
        id: u64,
        view: wgpu::TextureView,
        retained: Arc<crate::renderer::gpu_custody::GpuCharge>,
        terminal: Option<Arc<PresenceTerminalPipeline>>,
    ) -> Result<PresenceOutput, &'static str> {
        if !self.private_hdr_owner_live() {
            return Err("renderer retired");
        }

        let mut state = self.presence_ingress().lock().unwrap_or_else(|e| e.into_inner());
        if state.entries.contains_key(&id) {
            return Err("duplicate HAL381 presentation");
        }

        // Reserve the registry slot before constructing the shared view state.
        state.entries.try_reserve(1).map_err(|_| "HAL381 presentation custody capacity")?;

        let generation = Arc::new(PresenceGeneration {
            users: AtomicUsize::new(0),
            view,
            _retained: retained,
            wake: self.image_admission.clone(),
        });
        let retired = Arc::new(AtomicBool::new(false));

        // A terminal pipeline makes this a read-only alias for the drain to register.
        let writable = terminal.is_none();
        state.entries.insert(
            id,
            PresenceEntry {
                generation: generation.clone(),
                retired: retired.clone(),
                writable,
                register_only: terminal.is_some(),
                terminal,
                write: None,
            },
        );

        Ok(PresenceOutput {
            id,
            gpu: self.clone(),
            generation,
            retired,
        })
    }

    pub(crate) fn loading_presence_terminal_pipeline(
        &self,
        charge: impl FnOnce() -> Box<crate::renderer::gpu_custody::GpuCharge>,
    ) -> Result<PresenceTerminalPipeline, &'static str> {
        let layout = self
            .pending_rgba8_registrations
            .presence_layout
            .get()
            .ok_or("missing renderer presentation layout")?;

        // Check the combined WGSL before constructing its device objects.
        let text = format!("{}\n{}", include_str!("shaders/image.wgsl"), TERMINAL_FRAGMENT);
        let module = naga::front::wgsl::parse_str(&text).map_err(|_| "HAL381 terminal shader parse")?;
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .map_err(|_| "HAL381 terminal shader validation")?;

        let validation_scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = self.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label:  Some("HAL381 viewport-only CanonicalOverNeutral"),
            source: wgpu::ShaderSource::Wgsl(text.into()),
        });
        let pipeline_layout = self.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label:              Some("HAL381 private one-clip terminal"),
            bind_group_layouts: &[Some(&layout.globals), Some(&layout.image)],
            immediate_size:     0,
        });

        let pipeline = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label:          Some("HAL381 CanonicalOverNeutral"),
            layout:         Some(&pipeline_layout),
            vertex:         wgpu::VertexState {
                module:              &shader,
                entry_point:         Some("vs_main"),
                buffers:             &[Some(ImageVertex::desc())],
                compilation_options: Default::default(),
            },
            fragment:       Some(wgpu::FragmentState {
                module:              &shader,
                entry_point:         Some("fs_canonical_over_neutral"),
                targets:             &[Some(wgpu::ColorTargetState {
                    format:     layout.format,
                    blend:      Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive:      Default::default(),
            depth_stencil:  None,
            multisample:    Default::default(),
            multiview_mask: None,
            cache:          None,
        });

        // Wait for the device validation result before taking the charge.
        if pollster::block_on(validation_scope.pop()).is_some() {
            return Err("HAL381 terminal pipeline Device refusal");
        }

        Ok(PresenceTerminalPipeline {
            pipeline,
            _module: shader,
            _charge: charge(),
        })
    }
}

pub(crate) const TERMINAL_FRAGMENT: &str = r#"
@fragment fn fs_canonical_over_neutral(input: VertexOutput) -> @location(0) vec4<f32> {
 let f=textureSample(image_tex,image_sampler,input.uv);
 let h=f.rgb+(1.0-f.a)*vec3<f32>(0.025,0.031,0.040);
 let c=compute_rounded_clip_coverage(input.position);
 if(c<=0.0){discard;}
 return vec4<f32>(h,1.0)*c;
}
"#;

impl WgpuRenderer {
    pub(super) fn close_loading_presence(&mut self) {
        if let Some(state) = self.pending_rgba8_registrations.get().and_then(|p| p.presence.get()) {
            let entries = std::mem::take(&mut state.lock().unwrap_or_else(|e| e.into_inner()).entries);

            for entry in entries.values() {
                entry.retired.store(true, Ordering::Release);
            }

            // Keep the retired map and its charges in this queue's completion callback.
            crate::renderer::on_submitted_work_done(&self.queue, move || drop(entries));
        }
    }

    pub(super) fn loading_presence_terminal_pipelines(&self) -> HashMap<u64, Arc<PresenceTerminalPipeline>> {
        self.pending_rgba8_registrations
            .get()
            .and_then(|p| p.presence.get())
            .map(|s| {
                s.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .entries
                    .iter()
                    .filter_map(|(id, e)| {
                        (!e.retired.load(Ordering::Acquire))
                            .then(|| e.terminal.as_ref().map(|p| (*id, p.clone())))
                            .flatten()
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    // Drain presence writes and read aliases at the pre-Compile boundary.
    pub(super) fn drain_loading_presence(&mut self) {
        let Some(shared) = self.pending_rgba8_registrations.get().cloned() else {
            return;
        };

        let Some(ingress) = shared.presence.get() else {
            return;
        };

        let mut state = ingress.lock().unwrap_or_else(|e| e.into_inner());
        state.entries.retain(|id, entry| {
            if entry.retired.load(Ordering::Acquire) {
                // Frame uses hold the view and its charge independently of the registry.
                self.unregister_image(*id);
                return false;
            }

            if entry.generation.users.load(Ordering::Acquire) == 0 {
                if entry.register_only {
                    // Register the same front view under the read alias.
                    self.register_image_from_view(*id, entry.generation.view.clone());
                    entry.register_only = false;
                }

                if let Some(write) = entry.write.take() {
                    // Remove the current sampling registration before submitting the write.
                    self.unregister_image(*id);
                    let submission = self.queue.submit([write.command]);

                    if !cfg!(target_arch = "wasm32") && submission.is_none() {
                        tracing::error!(image = *id, "Loading presence submission rejected");
                        return true;
                    }

                    // The callback holds the original write charge through queue completion.
                    let retained = write.retained;
                    crate::renderer::on_submitted_work_done(&self.queue, move || drop(retained));

                    // Register the view for later reads ordered after this same-queue write.
                    self.register_image_from_view(*id, entry.generation.view.clone());
                }
            }

            true
        });
    }

    pub(super) fn loading_presence_frame_uses(
        &self,
        data: &HashMap<SurfaceId, crate::renderer::compiled_draw_plan::SurfaceCompiledData>,
    ) -> HashMap<SurfaceId, Vec<PresenceFrameUse>> {
        let Some(ingress) = self.pending_rgba8_registrations.get().and_then(|p| p.presence.get()) else {
            return HashMap::new();
        };

        let state = ingress.lock().unwrap_or_else(|e| e.into_inner());

        // Batch texture IDs select candidates. Retain each matching live view
        // once per ID on each surface.
        data.iter()
            .filter_map(|(surface, data)| {
                let mut uses = Vec::new();
                let mut seen = std::collections::HashSet::new();

                for batch in &data.frame_batches.batches {
                    if let Some(id) = batch.key.texture_id {
                        if let Some(entry) = state.entries.get(&id).filter(|e| {
                            !e.retired.load(Ordering::Acquire) && self.image_textures.get(&id).is_some_and(|registered| registered.view == e.generation.view)
                        }) {
                            if seen.insert(id) {
                                uses.push(PresenceFrameUse::new(entry.generation.clone()));
                            }
                        }
                    }
                }

                (!uses.is_empty()).then_some((*surface, uses))
            })
            .collect()
    }

    // A tracked presence ID must be live and match the exact supplied view.
    // IDs outside the presence registry pass through.
    pub(super) fn loading_presence_view_matches(&self, id: u64, view: &wgpu::TextureView) -> bool {
        self.pending_rgba8_registrations.get().and_then(|p| p.presence.get()).is_none_or(|state| {
            state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .entries
                .get(&id)
                .is_none_or(|e| !e.retired.load(Ordering::Acquire) && e.generation.view == *view)
        })
    }
}
