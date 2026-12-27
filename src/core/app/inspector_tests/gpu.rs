use super::*;
use crate::{
    core::appearance::ButtonMaterialPolicy,
    renderer::{DrawPlanBuilder, mesh_cache::MeshCache, wgpu_renderer::GpuResources},
};
use std::{
    hash::{DefaultHasher, Hasher},
    sync::Mutex,
    time::Duration,
};

fn poll_gpu(device: &wgpu::Device, ready: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !ready() {
        assert!(Instant::now() < deadline, "Inspector offscreen GPU completion timed out");
        device.poll(wgpu::PollType::Poll).unwrap();
        std::thread::yield_now();
    }
}

fn read_rgb(gpu: &GpuResources, texture: &wgpu::Texture, size: wgpu::Extent3d) -> Vec<u8> {
    let stride = (size.width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label:              Some("Inspector offscreen readback"),
        size:               u64::from(stride * size.height),
        usage:              wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut copy = gpu.device.create_command_encoder(&Default::default());
    copy.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset:         0,
                bytes_per_row:  Some(stride),
                rows_per_image: Some(size.height),
            },
        },
        size,
    );
    gpu.queue.submit([copy.finish()]);
    let mapped = Arc::new(Mutex::new(None));
    let ready = mapped.clone();
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, move |result| *ready.lock().unwrap() = Some(result));
    poll_gpu(&gpu.device, || mapped.lock().unwrap().is_some());
    mapped.lock().unwrap().take().unwrap().unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap();
    bytes
        .chunks_exact(stride as usize)
        .flat_map(|row| row[..size.width as usize * 4].chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]))
        .collect()
}

fn frame(f: &mut AppFixture, renderer: &mut WgpuRenderer, surface: SurfaceId) -> SceneBuildOutcome {
    test_begin_frame_layout_tracking();
    let target = renderer.custom_render_target_snapshot(surface).unwrap();
    let strip_input_root = tab_strip_input_root(&f.app, &f.tree);
    let pending_focus_reveal = f.router.take_pending_focus_reveal();
    build_canonical_scene_reusing(
        &mut f.tree,
        f.root,
        f.constraints,
        &f.app.context.theme,
        renderer,
        &crate::core::icons::builtin_registry(),
        0,
        0.0,
        &mut f.timeline,
        &mut f.transitions,
        pending_focus_reveal,
        1.0,
        Some(target),
        &mut f.retained.custom_render_presentation_bindings,
        None,
        None,
        false,
        &mut Vec::new(),
        TooltipSceneInput::Explicit(None),
        None,
        KeyboardAuthorityMode::Navigation,
        None,
        false,
        &mut f.retained.recycled_scene,
        &mut f.retained.cache,
        Some(GestureSceneAccess {
            domains: &mut f.domains,
            window: WindowId::PRIMARY,
            router: &mut f.router,
            fusion: &mut f.fusion,
            strip_input_root,
        }),
        Some(prepare_canonical_sdf_materials),
        None,
    )
}

fn pixel(bytes: &[u8], width: u32, x: usize, y: usize) -> [u8; 3] {
    let offset = (y * width as usize + x) * 3;
    bytes[offset..offset + 3].try_into().unwrap()
}

fn region(rect: RectF) -> impl Iterator<Item = (usize, usize)> {
    (rect.y.ceil() as usize..rect.bottom().floor() as usize).flat_map(move |y| (rect.x.ceil() as usize..rect.right().floor() as usize).map(move |x| (x, y)))
}

fn pixel_hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

#[test]
fn inspector_offscreen_renders_retained_counter_panel() {
    let mut f = AppFixture::mount(hello_world::HelloWorld::default(), SIZE);
    let button = f.find::<Button>(|_| true);
    let count = f.find::<Label>(|label| label.text == "Clicks: 0");
    let node = f.tree.resolve_widget(&button).unwrap();
    let owner = f.tree.widget_id_for_node(node).unwrap();
    let mount = f.tree.concrete_mount(owner).unwrap();
    let mut renderer = pollster::block_on(WgpuRenderer::new_headless()).expect("real GPU required for Inspector pixel proof");
    let gpu = renderer.gpu_resources();
    assert_eq!(gpu.format, wgpu::TextureFormat::Bgra8UnormSrgb);
    let size = wgpu::Extent3d {
        width:                 SIZE.width as u32,
        height:                SIZE.height as u32,
        depth_or_array_layers: 1,
    };
    let mut compositor = Compositor::new(VIEWPORT);
    let surface = compositor.create_surface(0, VIEWPORT, SceneKey::BASE);
    renderer.register_headless_render_target(surface, (size.width, size.height), 1.0).unwrap();
    let output = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Inspector retained counter witness"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let render = |renderer: &mut WgpuRenderer, scene: SceneGraph| {
        let plan = DrawPlanBuilder::new()
            .build_multi(&HashMap::from([(surface, scene)]), compositor.snapshot_multi(), &mut MeshCache::new(), |_| 1.0, 0)
            .unwrap();
        let compiled = renderer.compile_multi(&plan).unwrap().expect_ready("offscreen surface Compile");
        let command = renderer
            .encode_compiled_target_for_test(&compiled, surface, &output.create_view(&Default::default()))
            .unwrap();
        renderer.submit_compiled_target_for_test(command);
        read_rgb(&gpu, &output, size)
    };

    // The real mount first lays out and paints on the same renderer used for both readbacks.
    let mounted = frame(&mut f, &mut renderer, surface).scene.unwrap();
    assert!(scene_text(&mounted.root).any(|line| line == "Click me"));
    assert_eq!(f.app.context.theme.button_material_policy, ButtonMaterialPolicy::Standard);
    assert!(
        f.tree
            .read_widget(&button, |button| button.resolved_appearance().is_ok() && button.sdf_request_snapshot().is_none())
            .unwrap()
    );

    f.hover(&button);
    f.chord('i', PhysicalKeyCode::KeyI);
    f.chord('j', PhysicalKeyCode::KeyJ);
    f.chord('p', PhysicalKeyCode::KeyP);
    f.click(&button);
    assert_eq!(f.tree.read_widget(&count, |label| label.text.clone()).unwrap(), "Clicks: 1");
    let opened = frame(&mut f, &mut renderer, surface).scene.unwrap();
    let lines: Vec<_> = scene_text(&opened.root).collect();
    assert!(lines.contains(&"Click me") && lines.contains(&"Halcyon Inspector"));
    assert!(lines.iter().any(|line| line.contains("Display") && line.contains("Clicks: 1")));
    assert!(lines.iter().any(|line| line.contains("Ctrl+Shift+P Preview")));
    let button_fragment = f.retained.local_fragment(owner).unwrap();
    let caption = button_fragment
        .iter()
        .find_map(|node| match node {
            SceneNode::Text(text) if text.text == "Click me" => Some(text),
            _ => None,
        })
        .expect("retained Button caption");
    let run = renderer.text_engine_mut().shape(&caption.text, caption.font_size);
    let caption_box = RectF::new(caption.position.x, caption.position.y, run.width, run.height);
    let face = f.tree.get_absolute_paint_rect(node).unwrap();
    assert!(caption_box.x >= face.x && caption_box.y >= face.y && caption_box.right() <= face.right() && caption_box.bottom() <= face.bottom());
    // The unchanged example chooses Standard and takes the ordinary submission path.
    assert!(f.retained.cache.qualified_sdf_requests.is_none() && f.retained.cache.sdf_scene_custody.references().is_empty());
    let opened = render(&mut renderer, opened);

    f.chord('i', PhysicalKeyCode::KeyI);
    let closed = frame(&mut f, &mut renderer, surface).scene.unwrap();
    assert!(scene_text(&closed.root).any(|line| line == "Click me"));
    assert!(!scene_text(&closed.root).any(|line| line == "Halcyon Inspector"));
    assert_eq!(f.tree.resolve_widget(&button), Ok(node));
    assert_eq!(f.tree.concrete_mount(owner).as_ref(), Some(&mount));
    assert!(Arc::ptr_eq(&button_fragment, &f.retained.local_fragment(owner).unwrap()));
    assert_eq!(f.tree.get_absolute_paint_rect(node), Some(face));
    assert!(f.retained.cache.qualified_sdf_requests.is_none() && f.retained.cache.sdf_scene_custody.references().is_empty());
    let closed = render(&mut renderer, closed);

    let changed = opened.chunks_exact(3).zip(closed.chunks_exact(3)).filter(|(on, off)| on != off).count();
    assert!(changed > 2_500, "only {changed} pixels attributed to panel and outline");
    assert_eq!(&opened[..3], &closed[..3], "panel stays inside the viewport margins");
    // Sample the face above the caption so the reference cannot pick up glyph ink.
    let face_x = face.center().x as usize;
    let face_y = ((face.y + caption_box.y) * 0.5) as usize;
    let face_color = pixel(&closed, size.width, face_x, face_y);
    assert_ne!(face_color, pixel(&closed, size.width, 0, 0), "the Button face must differ from the background");
    let ink = region(caption_box)
        .filter(|&(x, y)| pixel(&closed, size.width, x, y)[0] < face_color[0].saturating_sub(40))
        .count();
    assert!(ink >= 30, "the caption must have contrasting ink pixels, got {ink}");
    let covered = region(face)
        .filter(|&(x, y)| pixel(&opened, size.width, x, y) != pixel(&closed, size.width, x, y))
        .count();
    assert_eq!(covered, 0, "panel changes the Button crop {face:?}");
    println!(
        "Inspector retained panel verified by GPU readback, {}×{}, {changed} changed pixels; Standard Button {face:?} face sample ({face_x}, {face_y}) {face_color:?}, caption {caption_box:?} with {ink} ink pixels, {covered} changed Button pixels, no SDF request or custody",
        size.width, size.height,
    );
    println!("Inspector RGB witness hashes {:016x} {:016x}", pixel_hash(&opened), pixel_hash(&closed));
}
