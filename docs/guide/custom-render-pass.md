---
doc-id: halcyon-guide-custom-render-pass
class: first-class
authority: explanatory-non-binding
halcyon-revision: b6945ecbf40837cd08723d8a7588f087657851c2
verified-at: 2026-12-27
governing-specs:
  - SPEC-HAL-040
  - SPEC-HAL-263A
  - SPEC-HAL-266A
  - SPEC-HAL-295A
  - SPEC-HAL-355
---

# Draw a triangle and prove the UI can sample it

You have a renderer that can draw into a texture. Can Halcyon use
its output as an ordinary image? We will write a tiny renderer, give
it a target and check the colors **through Halcyon's Image pipeline**.
We will also check what happens when we try too soon and after the
image has been removed.

This is a native headless integration test. It opens no window. You
need a usable GPU adapter and the `0.292.0-beta` source at the revision
in this chapter's header. The test uses the optional `test-harness`
feature for readback. The renderer that draws the triangle does not
need the diagnostic feature.

See [the GPU vocabulary](rendering-and-compositor.md#read-a-gpu-trace-in-terms-of-one-triangle)
if you are new to command encoders, texture views or render pipelines.

## Create the test project

Start at the root of a checkout named `halcyon`. Create a sibling
directory for the test. Stop if that directory already exists.

~~~sh
cd .. && mkdir halcyon-image-proof && cd halcyon-image-proof && mkdir tests
~~~

Save the following as `Cargo.toml`. Using the same wgpu version as
Halcyon lets the test pass the borrowed encoder and view straight
into the drawing function.

~~~toml
[package]
name = "halcyon-image-proof"
version = "0.1.0"
edition = "2024"
publish = false

[workspace]

[dev-dependencies]
halcyon = { package = "halcyon-rs", path = "../halcyon", features = ["test-harness"] }
pollster = "=0.4.0"
wgpu = "=31.0.1"
~~~

## Decide what the two probes should see

Save this as `tests/triangle.wgsl`. The vertex shader chooses one
of three clip-space positions by index. The fragment shader returns
opaque red. The center of the image lies inside the triangle. A
point five percent in from the top left lies outside it.

~~~wgsl
@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let points = array<vec2f, 3>(
        vec2f(-0.75, -0.75),
        vec2f( 0.75, -0.75),
        vec2f( 0.00,  0.75),
    );
    return vec4f(points[i], 0.0, 1.0);
}

@fragment
fn fragment() -> @location(0) vec4f {
    return vec4f(1.0, 0.0, 0.0, 1.0);
}
~~~

The corner probe matters. If we accidentally cleared the entire
texture to red and drew nothing, checking the center alone would pass.

## Record into a borrowed target

Save the following as the first part of `tests/front.rs`. The pipeline
has no vertex buffers and no resource bindings. It takes the target
format from the producer. The recording function is the boundary you
could give to a compatible external renderer. Its inputs are ordinary
wgpu types. It owns neither the queue nor the window.

~~~rust
use halcyon::renderer::{
    CustomRenderPass, PhysicalRect,
    wgpu_renderer::{TestHarnessImageProofError, WgpuRenderer},
};

const IMAGE: u64 = 70_001;

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("triangle"),
        source: wgpu::ShaderSource::Wgsl(include_str!("triangle.wgsl").into()),
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("triangle"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn record(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, pipeline: &wgpu::RenderPipeline) {
    let mut draw = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("red triangle on black"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        multiview_mask: None,
        occlusion_query_set: None,
        timestamp_writes: None,
    });
    draw.set_pipeline(pipeline);
    draw.draw(0..3, 0..1);
}

fn sample(renderer: &WgpuRenderer, uv: [f32; 2]) -> Result<[u8; 4], TestHarnessImageProofError> {
    renderer.registered_image_pixel_for_test_harness(IMAGE, uv, [1.0; 4], [0.0; 4])
}
~~~

`record` ends the short-lived wgpu render pass when it returns.
The surrounding Halcyon producer still owns the frame and texture
pair. `sample` is a test-only observation with a white tint and a
transparent background. It returns RGBA bytes after the Image draw.

## Publish the front and test its lifetime

Append this second part to `tests/front.rs`. This test owns one
renderer with one image producer and reserves `IMAGE` for it. In an
application, keep identifiers distinct across live producers.

~~~rust
#[test]
fn registered_front_contains_the_triangle() {
    use TestHarnessImageProofError::{MissingImage, RegistrationPending};

    let mut renderer = pollster::block_on(WgpuRenderer::new_headless())
        .expect("this test requires a working GPU adapter and device");
    let gpu = renderer.gpu_resources();
    let mut pass = CustomRenderPass::new(IMAGE, gpu.clone(), PhysicalRect::new(0, 0, 64, 64))
        .expect("create the texture pair");
    renderer.drain_pending_image_registrations();

    let triangle = pipeline(&gpu.device, pass.texture_format());
    let mut frame = pass.begin_frame(Some("triangle frame")).expect("acquire the back");
    let (encoder, view) = frame.encoder_and_view();
    record(encoder, view, &triangle);
    pass.submit_and_swap(frame).expect("submit the triangle");

    let center = [0.5, 0.5];
    assert_eq!(pass.swap_count(), 1);
    assert_eq!(sample(&renderer, center), Err(RegistrationPending(IMAGE)));

    renderer.drain_pending_image_registrations();
    let inside = sample(&renderer, center).expect("sample the center");
    let outside = sample(&renderer, [0.05, 0.05]).expect("sample a corner");
    println!("center {inside:?}, corner {outside:?}");
    assert_eq!(inside, [255, 0, 0, 255]);
    assert_eq!(outside, [0, 0, 0, 255]);

    pass.destroy(&mut renderer);
    assert_eq!(sample(&renderer, center), Err(MissingImage(IMAGE)));
}
~~~

Run these commands from `halcyon-image-proof`. Start with the
checkout's dependency versions. The first compilation adds this
test package to its own lockfile.

~~~sh
cp ../halcyon/Cargo.lock Cargo.lock
cargo test --test front --no-run
cargo test --locked --test front -- --nocapture
~~~

The expected line is `center [255, 0, 0, 255], corner [0, 0, 0, 255]`.
A missing adapter or failed device request fails the test at startup.
This is intentional. A machine that cannot draw the triangle cannot
verify its color.

### Why does the registration check fail first?

| Point in the test | What is true | What the check establishes |
| --- | --- | --- |
| After creation and the first drain | The initial front is registered. | We have removed any pending setup work before testing the swap. |
| After `record` | The encoder contains a draw to the back. | There is no new published image yet. |
| After `submit_and_swap` | Submission and exchange succeeded. The new front awaits registration. | The probe refuses with `RegistrationPending`. A swap count cannot confirm sampling. |
| After the second drain | The image ID resolves to the new front. | The Image pipeline samples the red center and black corner. |
| After `destroy` | This isolated renderer has no registration for that ID. | The same query now returns `MissingImage`. |

Registration and GPU completion answer different questions.
Draining registrations makes the correct view available to the
renderer. The diagnostic draw and readback do the additional work
needed to inspect a pixel on the CPU. A production view normally
keeps the result on the GPU.

### Change one output and check your prediction

In the WGSL fragment function return `vec4f(0.0, 1.0, 0.0, 1.0)`
and change the expected `inside` value to `[0, 255, 0, 255]`.
You can also change the pass label to `green triangle on black`.
Rerun the last command. The corner and both lifetime checks should
remain unchanged. If you see the old center color, first check which
shader file was compiled and which texture generation was registered.

## Move the drawing code into an application

Keep the recording function. In a real widget, let the existing
application supply compatible GPU resources, the [target preparation
step](https://github.com/halcyon-framework/halcyon/blob/16744cc7ecc744a5da053e101624b4beac06ad2e/src/renderer/custom_render_prepare.rs#L456-L469) supply
current metrics, and the engine own registration processing and
presentation. A widget must not create another headless renderer to
sample its own output. See [the complete viewport integration](shared-depth-viewport.md#follow-one-frame-onto-the-gpu)
for final size, partial visibility and target-specific bindings.

This test uses opaque endpoints so that interpreting the result
requires no transfer-function approximation. For translucent content,
the [image contract](../specs/SPEC-HAL-263A-Image-Alpha-Contract-Correction.md)
requires premultiplied linear samples. The test covers no display
color calibration, physical presentation, window input or frame rate.

## Verification

Both shader variants were compiled and executed on macOS arm64 with a
headless GPU. Both color pairs and the two typed refusals matched.
The public [producer](https://github.com/halcyon-framework/halcyon/blob/c20ed51eb13e789db5087a7d47970740800a6e9e/src/renderer/custom_render_pass.rs#L682-L736)
and [diagnostic](../../src/renderer/wgpu_renderer.rs#L5235-L5300)
are implemented. HAL-263A, HAL-266A and HAL-295A govern the respective
image, preparation and publication boundaries. The test layout and
choice of triangle belong to this example.
