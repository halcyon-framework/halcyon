use crate::renderer::wgpu_renderer::{
    GpuResources, PendingImageRegistration, PendingImageUnregistration, WgpuRenderer,
};

/// Rectangle in physical pixels for custom offscreen rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl PhysicalRect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub const fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomRenderPassError {
    ZeroSizedTexture { width: u32, height: u32 },
    Destroyed,
}

impl std::fmt::Display for CustomRenderPassError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ZeroSizedTexture { width, height } => write!(
                f,
                "custom render pass texture size must be non-zero, got {}x{}",
                width, height
            ),
            Self::Destroyed => write!(f, "custom render pass has been destroyed"),
        }
    }
}

impl std::error::Error for CustomRenderPassError {}

pub type CustomRenderPassResult<T> = Result<T, CustomRenderPassError>;

pub trait CustomRenderLifecycle {
    fn texture_id(&self) -> u64;
    fn physical_rect(&self) -> PhysicalRect;
    fn queue_front_registration(&self) -> CustomRenderPassResult<()>;
    fn register_front_now(&self, renderer: &mut WgpuRenderer) -> CustomRenderPassResult<()>;
    fn begin_frame(&self, label: Option<&str>) -> CustomRenderPassResult<CustomRenderFrame>;
    fn submit_and_swap(&mut self, frame: CustomRenderFrame) -> CustomRenderPassResult<()>;
    fn resize(&mut self, rect: PhysicalRect) -> CustomRenderPassResult<()>;
    fn resize_registered(
        &mut self,
        renderer: &mut WgpuRenderer,
        rect: PhysicalRect,
    ) -> CustomRenderPassResult<()>;
    fn destroy(self, renderer: &mut WgpuRenderer)
    where
        Self: Sized;
    fn destroy_deferred(self) -> CustomRenderPassResult<()>
    where
        Self: Sized;
}

#[must_use = "call destroy(renderer) before dropping a CustomRenderPass"]
pub struct CustomRenderPass {
    texture_id: u64,
    gpu: GpuResources,
    rect: PhysicalRect,
    nearest: bool,
    front_texture: Option<wgpu::Texture>,
    back_texture: Option<wgpu::Texture>,
    swap_count: u64,
    destroyed: bool,
}

impl CustomRenderPass {
    pub fn new(
        texture_id: u64,
        gpu: GpuResources,
        rect: PhysicalRect,
    ) -> CustomRenderPassResult<Self> {
        Self::new_with_filter(texture_id, gpu, rect, true)
    }

    pub fn new_with_filter(
        texture_id: u64,
        gpu: GpuResources,
        rect: PhysicalRect,
        nearest: bool,
    ) -> CustomRenderPassResult<Self> {
        Self::validate_rect(rect)?;

        let front_texture = Some(Self::create_offscreen_texture(
            &gpu,
            rect,
            "CustomRenderPass Front Texture",
        ));
        let back_texture = Some(Self::create_offscreen_texture(
            &gpu,
            rect,
            "CustomRenderPass Back Texture",
        ));

        let pass = Self {
            texture_id,
            gpu,
            rect,
            nearest,
            front_texture,
            back_texture,
            swap_count: 0,
            destroyed: false,
        };
        pass.queue_front_registration()?;
        Ok(pass)
    }

    pub fn texture_id(&self) -> u64 {
        self.texture_id
    }

    pub fn physical_rect(&self) -> PhysicalRect {
        self.rect
    }

    pub fn physical_size(&self) -> (u32, u32) {
        self.rect.size()
    }

    pub fn texture_format(&self) -> wgpu::TextureFormat {
        self.gpu.format
    }

    #[cfg(test)]
    pub(crate) fn front_texture_for_test(&self) -> CustomRenderPassResult<&wgpu::Texture> {
        self.front_texture
            .as_ref()
            .ok_or(CustomRenderPassError::Destroyed)
    }

    pub fn swap_count(&self) -> u64 {
        self.swap_count
    }

    pub fn queue_front_registration(&self) -> CustomRenderPassResult<()> {
        let registration = self.front_registration()?;
        let mut pending = self
            .gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        pending.push(registration);
        Ok(())
    }

    pub fn queue_front_unregistration(&self) -> CustomRenderPassResult<()> {
        self.queue_unregistration(Vec::new())
    }

    fn queue_unregistration(
        &self,
        retained_textures: Vec<wgpu::Texture>,
    ) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        self.discard_pending_registrations();
        let mut pending = self
            .gpu
            .pending_unregistrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        pending.push(PendingImageUnregistration {
            texture_id: self.texture_id,
            retained_textures,
        });
        Ok(())
    }

    pub fn register_front_now(&self, renderer: &mut WgpuRenderer) -> CustomRenderPassResult<()> {
        self.discard_pending_registrations();
        let registration = self.front_registration()?;
        if registration.nearest {
            renderer.register_image_from_view_nearest(registration.texture_id, registration.view);
        } else {
            renderer.register_image_from_view(registration.texture_id, registration.view);
        }
        Ok(())
    }

    pub fn begin_frame(&self, label: Option<&str>) -> CustomRenderPassResult<CustomRenderFrame> {
        let back_texture = self
            .back_texture
            .as_ref()
            .ok_or(CustomRenderPassError::Destroyed)?;
        let back_view = back_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label });

        Ok(CustomRenderFrame {
            encoder: Some(encoder),
            back_view,
        })
    }

    pub fn submit_and_swap(&mut self, frame: CustomRenderFrame) -> CustomRenderPassResult<()> {
        self.submit_and_swap_deferred_registration(frame)?;
        self.queue_front_registration()
    }

    pub(crate) fn submit_and_swap_deferred_registration(
        &mut self,
        frame: CustomRenderFrame,
    ) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        self.gpu.queue.submit(std::iter::once(frame.finish()));
        std::mem::swap(&mut self.front_texture, &mut self.back_texture);
        self.swap_count += 1;
        Ok(())
    }

    pub fn resize(&mut self, rect: PhysicalRect) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        Self::validate_rect(rect)?;
        let retained_textures = self.take_textures();
        self.queue_unregistration(retained_textures)?;
        self.recreate_textures(rect);
        self.queue_front_registration()
    }

    pub fn resize_registered(
        &mut self,
        renderer: &mut WgpuRenderer,
        rect: PhysicalRect,
    ) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        Self::validate_rect(rect)?;
        self.discard_pending_registrations();
        renderer.unregister_image(self.texture_id);
        self.recreate_textures(rect);
        self.register_front_now(renderer)
    }

    pub fn destroy(mut self, renderer: &mut WgpuRenderer) {
        self.discard_pending_registrations();
        renderer.unregister_image(self.texture_id);
        self.release_textures();
    }

    pub fn destroy_deferred(mut self) -> CustomRenderPassResult<()> {
        self.ensure_live()?;
        let retained_textures = self.take_textures();
        self.queue_unregistration(retained_textures)?;
        self.destroyed = true;
        Ok(())
    }

    fn ensure_live(&self) -> CustomRenderPassResult<()> {
        if self.destroyed {
            Err(CustomRenderPassError::Destroyed)
        } else {
            Ok(())
        }
    }

    fn validate_rect(rect: PhysicalRect) -> CustomRenderPassResult<()> {
        if rect.is_empty() {
            Err(CustomRenderPassError::ZeroSizedTexture {
                width: rect.width,
                height: rect.height,
            })
        } else {
            Ok(())
        }
    }

    fn create_offscreen_texture(
        gpu: &GpuResources,
        rect: PhysicalRect,
        label: &'static str,
    ) -> wgpu::Texture {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: rect.width,
                height: rect.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    fn recreate_textures(&mut self, rect: PhysicalRect) {
        self.front_texture = Some(Self::create_offscreen_texture(
            &self.gpu,
            rect,
            "CustomRenderPass Front Texture",
        ));
        self.back_texture = Some(Self::create_offscreen_texture(
            &self.gpu,
            rect,
            "CustomRenderPass Back Texture",
        ));
        self.rect = rect;
        self.swap_count = 0;
    }

    fn release_textures(&mut self) {
        self.take_textures();
        self.destroyed = true;
    }

    fn take_textures(&mut self) -> Vec<wgpu::Texture> {
        let mut textures = Vec::with_capacity(2);
        if let Some(texture) = self.front_texture.take() {
            textures.push(texture);
        }
        if let Some(texture) = self.back_texture.take() {
            textures.push(texture);
        }
        textures
    }

    fn discard_pending_registrations(&self) {
        let mut pending = self
            .gpu
            .pending_registrations
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        pending.retain(|entry| entry.texture_id != self.texture_id);
    }

    fn front_registration(&self) -> CustomRenderPassResult<PendingImageRegistration> {
        let front_texture = self
            .front_texture
            .as_ref()
            .ok_or(CustomRenderPassError::Destroyed)?;
        let view = front_texture.create_view(&wgpu::TextureViewDescriptor::default());
        Ok(PendingImageRegistration {
            texture_id: self.texture_id,
            view,
            nearest: self.nearest,
        })
    }
}

impl CustomRenderLifecycle for CustomRenderPass {
    fn texture_id(&self) -> u64 {
        self.texture_id()
    }

    fn physical_rect(&self) -> PhysicalRect {
        self.physical_rect()
    }

    fn queue_front_registration(&self) -> CustomRenderPassResult<()> {
        self.queue_front_registration()
    }

    fn register_front_now(&self, renderer: &mut WgpuRenderer) -> CustomRenderPassResult<()> {
        self.register_front_now(renderer)
    }

    fn begin_frame(&self, label: Option<&str>) -> CustomRenderPassResult<CustomRenderFrame> {
        self.begin_frame(label)
    }

    fn submit_and_swap(&mut self, frame: CustomRenderFrame) -> CustomRenderPassResult<()> {
        self.submit_and_swap(frame)
    }

    fn resize(&mut self, rect: PhysicalRect) -> CustomRenderPassResult<()> {
        self.resize(rect)
    }

    fn resize_registered(
        &mut self,
        renderer: &mut WgpuRenderer,
        rect: PhysicalRect,
    ) -> CustomRenderPassResult<()> {
        self.resize_registered(renderer, rect)
    }

    fn destroy(self, renderer: &mut WgpuRenderer) {
        self.destroy(renderer);
    }

    fn destroy_deferred(self) -> CustomRenderPassResult<()> {
        self.destroy_deferred()
    }
}

impl Drop for CustomRenderPass {
    fn drop(&mut self) {
        debug_assert!(
            self.destroyed,
            "INV-295-6: CustomRenderPass must be destroyed before widget-owned textures are dropped"
        );
    }
}

pub struct CustomRenderFrame {
    encoder: Option<wgpu::CommandEncoder>,
    back_view: wgpu::TextureView,
}

impl CustomRenderFrame {
    pub fn encoder_and_view(&mut self) -> (&mut wgpu::CommandEncoder, &wgpu::TextureView) {
        let encoder = self
            .encoder
            .as_mut()
            .expect("CustomRenderFrame encoder already finished");
        (encoder, &self.back_view)
    }

    fn finish(mut self) -> wgpu::CommandBuffer {
        self.encoder
            .take()
            .expect("CustomRenderFrame encoder already finished")
            .finish()
    }
}
